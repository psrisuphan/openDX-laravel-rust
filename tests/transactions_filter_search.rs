mod common;

use std::collections::HashSet;

use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::Deserialize;

use common::{cleanup_user, create_test_user};

#[derive(Deserialize)]
struct TxItem {
    id: String,
    title: String,
    local_date: String,
    day_total: String,
}

async fn first_active_category(user_id: Uuid) -> Uuid {
    db::query!("SELECT id FROM categories WHERE user_id = {user_id} AND NOT is_hidden ORDER BY id LIMIT 1")
        .scalar::<Uuid>()
        .await
        .unwrap()
        .expect("user must have an active default category")
}

async fn insert_paid(
    user_id: Uuid,
    category_id: Uuid,
    title: &str,
    amount: &str,
    spent_at: &str,
    note: Option<&str>,
) -> Uuid {
    let id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, note, spent_at, created_at, updated_at)
        VALUES ({id}, {user_id}, {category_id}, {title}, ({amount}::text)::numeric(9, 2), {note}, ({spent_at}::text)::timestamptz, now(), now())"
    )
    .insert()
    .await
    .unwrap();
    id
}

#[laravel::test]
async fn period_filtering_respects_timezone_sunday_week_custom_range_and_excludes_trash_and_pending(app: Application) {
    let user = create_test_user("txfilt").await;
    let cat = first_active_category(user.id).await;

    // 2026-12-06 is Sunday, 2026-12-12 is Saturday (Asia/Bangkok = UTC+7).
    // 2026-12-05 23:59:59+07:00 = 2026-12-05T16:59:59Z (Saturday before the week)
    insert_paid(user.id, cat, "Before Week Sat", "10.00", "2026-12-05T16:59:59Z", None).await;
    // 2026-12-06 00:00:00+07:00 = 2026-12-05T17:00:00Z (Sunday start of week)
    insert_paid(user.id, cat, "Week Start Sun", "25.00", "2026-12-05T17:00:00Z", None).await;
    // 2026-12-11 23:59:59+07:00 = 2026-12-11T16:59:59Z (Dec 11 Bangkok)
    insert_paid(user.id, cat, "Dec 11 Late", "30.00", "2026-12-11T16:59:59Z", None).await;
    // 2026-12-12 00:00:00+07:00 = 2026-12-11T17:00:00Z (Dec 12 Bangkok)
    insert_paid(user.id, cat, "Dec 12 Midnight", "45.50", "2026-12-11T17:00:00Z", None).await;
    // 2026-12-13 00:00:00+07:00 = 2026-12-12T17:00:00Z (Sunday of next week)
    insert_paid(user.id, cat, "Next Week Sun", "50.00", "2026-12-12T17:00:00Z", None).await;

    // Soft-deleted item in Dec 12 must be excluded (BR-08)
    let trashed_id = insert_paid(user.id, cat, "Trashed Dec 12", "99.00", "2026-12-12T04:00:00Z", None).await;
    db::query!("UPDATE transactions SET deleted_at = now() WHERE id = {trashed_id}")
        .update()
        .await
        .unwrap();

    // Future pending item (spent_at IS NULL, due_at > now()) must be excluded from Paid list & totals (BR-02)
    let pending_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, created_at, updated_at)
        VALUES ({pending_id}, {user.id}, {cat}, 'Future Pending', 200.00, '2099-12-12T16:59:59Z'::timestamptz, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // Day filter: 2026-12-12 Bangkok should include ONLY "Dec 12 Midnight"
    let day = app
        .get("/transactions?period=day&date=2026-12-12")
        .acting_as(&user)
        .await;
    day.assert_ok();
    day.assert_inertia()
        .component("Transactions")
        .equals("filters.period", "day")
        .equals("filters.start_date", "2026-12-12")
        .equals("filters.end_date", "2026-12-12")
        .equals("totals.paid_total", "45.50")
        .equals("totals.paid_count", 1)
        .has_count("transactions.data", 1)
        .equals("transactions.data.0.title", "Dec 12 Midnight");

    // Week filter (Sunday start, FR-RP-01) anchored on Wednesday 2026-12-09 -> 2026-12-06..2026-12-12
    let week = app
        .get("/transactions?period=week&date=2026-12-09")
        .acting_as(&user)
        .await;
    week.assert_ok();
    week.assert_inertia()
        .equals("filters.period", "week")
        .equals("filters.start_date", "2026-12-06")
        .equals("filters.end_date", "2026-12-12")
        .equals("totals.paid_total", "100.50")
        .equals("totals.paid_count", 3)
        .has_count("transactions.data", 3);

    // Month filter: 2026-12 includes all 5 active paid rows in Dec 2026
    let month = app
        .get("/transactions?period=month&date=2026-12-01")
        .acting_as(&user)
        .await;
    month.assert_ok();
    month
        .assert_inertia()
        .equals("filters.period", "month")
        .equals("totals.paid_total", "160.50")
        .equals("totals.paid_count", 5)
        .has_count("transactions.data", 5);

    // Custom filter: 2026-12-11..2026-12-12 -> "Dec 11 Late" + "Dec 12 Midnight"
    let custom = app
        .get("/transactions?period=custom&from=2026-12-11&to=2026-12-12")
        .acting_as(&user)
        .await;
    custom.assert_ok();
    custom
        .assert_inertia()
        .equals("filters.period", "custom")
        .equals("totals.paid_total", "75.50")
        .equals("totals.paid_count", 2)
        .has_count("transactions.data", 2);

    // Invalid custom range (from > to) surfaces filterError without failing
    let bad_custom = app
        .get("/transactions?period=custom&from=2026-12-20&to=2026-12-10")
        .acting_as(&user)
        .await;
    bad_custom.assert_ok();
    bad_custom
        .assert_inertia()
        .satisfies("filterError", |err: Option<String>| err.is_some());

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn cursor_infinite_scroll_paginates_30_per_page_with_equal_timestamps_and_full_day_totals(app: Application) {
    let user = create_test_user("txpage").await;
    let cat = first_active_category(user.id).await;

    // Create 35 paid items on 2026-12-10 Bangkok:
    // - 20 items at 12:00:00Z
    // - 15 items at 11:00:00Z (so the 30/31 boundary splits right through identical timestamps!)
    let mut inserted_ids = HashSet::new();
    for i in 0..20 {
        let id = insert_paid(
            user.id,
            cat,
            &format!("Noon {i:02}"),
            "10.00",
            "2026-12-10T12:00:00Z",
            None,
        )
        .await;
        inserted_ids.insert(id.to_string());
    }
    for i in 0..15 {
        let id = insert_paid(
            user.id,
            cat,
            &format!("Morning {i:02}"),
            "10.00",
            "2026-12-10T11:00:00Z",
            None,
        )
        .await;
        inserted_ids.insert(id.to_string());
    }

    // Page 1: 30 items, next_cursor present, day_total reflects ALL 35 items (350.00, FR-TX-09 + FR-TX-10)
    let page1_resp = app
        .get("/transactions?period=day&date=2026-12-10")
        .acting_as(&user)
        .await;
    page1_resp.assert_ok();
    let page1 = page1_resp.assert_inertia();
    page1
        .has_count("transactions.data", 30)
        .equals("totals.paid_total", "350.00")
        .equals("totals.paid_count", 35);

    let scroll1 = page1
        .page()
        .metadata
        .scroll_props
        .get("transactions")
        .expect("transactions must carry scrollProps metadata");
    assert_eq!(scroll1.metadata.page_name, "cursor");
    assert!(scroll1.metadata.previous_page.is_none());
    let next_cursor = scroll1
        .metadata
        .next_page
        .as_ref()
        .and_then(|v| v.as_str())
        .expect("page 1 of 35 items must expose a next cursor")
        .to_owned();

    let mut seen_ids = HashSet::new();
    page1.satisfies("transactions.data", |items: Vec<TxItem>| {
        for item in &items {
            assert_eq!(item.local_date, "2026-12-10");
            assert_eq!(item.day_total, "350.00");
            assert!(seen_ids.insert(item.id.clone()), "duplicate id on page 1");
        }
        items.len() == 30
    });

    // Page 2 via partial reload requesting only `transactions` (matching <InfiniteScroll>)
    let version = page1.page().version.clone();
    let page2_resp = app
        .get(format!("/transactions?period=day&date=2026-12-10&cursor={next_cursor}"))
        .acting_as(&user)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", &version)
        .header("X-Inertia-Partial-Component", "Transactions")
        .header("X-Inertia-Partial-Data", "transactions")
        .await;
    page2_resp.assert_ok();
    let page2 = page2_resp.assert_inertia();
    page2.has_count("transactions.data", 5).missing("totals");

    let scroll2 = page2
        .page()
        .metadata
        .scroll_props
        .get("transactions")
        .expect("page 2 must carry scrollProps metadata");
    assert!(scroll2.metadata.next_page.is_none());

    page2.satisfies("transactions.data", |items: Vec<TxItem>| {
        for item in &items {
            assert_eq!(item.day_total, "350.00");
            assert!(
                seen_ids.insert(item.id.clone()),
                "duplicate id across equal-timestamp page boundary"
            );
        }
        items.len() == 5
    });
    assert_eq!(seen_ids, inserted_ids, "every inserted row must appear exactly once");

    // Malformed cursor gracefully falls back to page 1
    let bad_cursor = app
        .get("/transactions?period=day&date=2026-12-10&cursor=not-a-valid-cursor")
        .acting_as(&user)
        .await;
    bad_cursor.assert_ok();
    bad_cursor.assert_inertia().has_count("transactions.data", 30);

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn search_matches_title_and_note_case_insensitively_across_all_dates_and_validates_length(app: Application) {
    let user_a = create_test_user("txsrcha").await;
    let user_b = create_test_user("txsrchb").await;
    let cat_a = first_active_category(user_a.id).await;
    let cat_b = first_active_category(user_b.id).await;

    // Historical item in 2025 (outside current Dec 2026 date filter) matching title
    insert_paid(
        user_a.id,
        cat_a,
        "Starbucks Iced Latte",
        "145.00",
        "2025-01-15T03:00:00Z",
        None,
    )
    .await;
    // Item matching note case-insensitively on 2026-12-10
    insert_paid(
        user_a.id,
        cat_a,
        "Morning Drink",
        "60.00",
        "2026-12-10T02:00:00Z",
        Some("Bought near STARLIGHT plaza"),
    )
    .await;
    // Non-matching item on the same day 2026-12-10 (must NOT be counted in search-mode day_total!)
    insert_paid(user_a.id, cat_a, "Bus Fare", "25.00", "2026-12-10T05:00:00Z", None).await;
    // Literal wildcard characters `%` and `_`
    insert_paid(
        user_a.id,
        cat_a,
        "Discount 50% promo",
        "50.00",
        "2026-12-10T06:00:00Z",
        None,
    )
    .await;
    insert_paid(
        user_a.id,
        cat_a,
        "Discount 500 promo",
        "50.00",
        "2026-12-10T07:00:00Z",
        None,
    )
    .await;
    insert_paid(user_a.id, cat_a, "Code a_b_c", "15.00", "2026-12-10T07:10:00Z", None).await;
    insert_paid(user_a.id, cat_a, "Code axbxc", "15.00", "2026-12-10T07:20:00Z", None).await;
    // Trashed matching item must NOT appear (BR-08)
    let trashed = insert_paid(
        user_a.id,
        cat_a,
        "Starbucks Trashed",
        "120.00",
        "2026-12-10T08:00:00Z",
        None,
    )
    .await;
    db::query!("UPDATE transactions SET deleted_at = now() WHERE id = {trashed}")
        .update()
        .await
        .unwrap();
    // User B's matching item must NOT leak to User A (BR-07)
    insert_paid(
        user_b.id,
        cat_b,
        "Starbucks Other User",
        "190.00",
        "2026-12-10T09:00:00Z",
        None,
    )
    .await;

    // Active search ignores date filter (period=day&date=2026-12-12) and finds both 2025 title + 2026 note
    let search = app
        .get("/transactions?period=day&date=2026-12-12&q=star")
        .acting_as(&user_a)
        .await;
    search.assert_ok();
    let search_page = search.assert_inertia();
    search_page
        .equals("isSearching", true)
        .equals("totals.paid_total", "205.00")
        .equals("totals.paid_count", 2)
        .has_count("transactions.data", 2);

    search_page.satisfies("transactions.data", |items: Vec<TxItem>| {
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Morning Drink");
        // Search-mode day_total is matching items on 2026-12-10 only (60.00), excluding Bus Fare (25.00)
        assert_eq!(items[0].day_total, "60.00");
        assert_eq!(items[1].title, "Starbucks Iced Latte");
        assert_eq!(items[1].day_total, "145.00");
        true
    });

    assert!(
        search_page.page().metadata.scroll_props.contains_key("transactions"),
        "search results must support infinite scroll (FR-RP-09)"
    );

    // Literal `%` and `_` do not act as SQL wildcards
    let wildcard = app.get("/transactions?q=50%25").acting_as(&user_a).await;
    wildcard.assert_ok();
    wildcard
        .assert_inertia()
        .equals("isSearching", true)
        .has_count("transactions.data", 1)
        .equals("transactions.data.0.title", "Discount 50% promo");

    let underscore = app.get("/transactions?q=a_b").acting_as(&user_a).await;
    underscore.assert_ok();
    underscore
        .assert_inertia()
        .equals("isSearching", true)
        .has_count("transactions.data", 1)
        .equals("transactions.data.0.title", "Code a_b_c");

    // Too short (< 3 trimmed chars, FR-RP-10, FR-VA-09) returns searchError and stays in period mode
    let too_short = app
        .get("/transactions?period=day&date=2026-12-12&q=%20st%20")
        .acting_as(&user_a)
        .await;
    too_short.assert_ok();
    too_short
        .assert_inertia()
        .equals("isSearching", false)
        .satisfies("searchError", |err: Option<String>| err.is_some())
        .has_count("transactions.data", 0);

    // Too long (> 100 trimmed chars, FR-VA-09) returns searchError and stays in period mode
    let over_limit = "a".repeat(101);
    let too_long = app
        .get(format!("/transactions?period=day&date=2026-12-12&q={over_limit}"))
        .acting_as(&user_a)
        .await;
    too_long.assert_ok();
    too_long
        .assert_inertia()
        .equals("isSearching", false)
        .satisfies("searchError", |err: Option<String>| err.is_some());

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}

#[laravel::test]
async fn search_day_totals_stay_exact_when_a_page_holds_out_of_range_years(app: Application) {
    let user = create_test_user("txsrchyr").await;
    let category = first_active_category(user.id).await;

    // Two matching items on 2026-12-10 (Asia/Bangkok) and one far-future item stored with year 2500.
    insert_paid(user.id, category, "Stardust A", "10.00", "2026-12-10T01:00:00Z", None).await;
    insert_paid(user.id, category, "Stardust B", "15.00", "2026-12-10T03:00:00Z", None).await;
    insert_paid(
        user.id,
        category,
        "Stardust future",
        "7.00",
        "2500-06-01T00:00:00Z",
        None,
    )
    .await;

    let response = app.get("/transactions?q=stardust").acting_as(&user).await;
    response.assert_ok();
    response
        .assert_inertia()
        .equals("isSearching", true)
        .has_count("transactions.data", 3)
        .satisfies("transactions.data", |items: Vec<TxItem>| {
            assert_eq!(items[0].title, "Stardust future");
            assert_eq!(items[0].local_date, "2500-06-01");
            assert_eq!(items[0].day_total, "7.00");
            // FR-TX-09: both 2026-12-10 rows show the full matching day total, not their own amount.
            assert_eq!(items[1].day_total, "25.00");
            assert_eq!(items[2].day_total, "25.00");
            true
        });

    cleanup_user(user.id).await;
}
