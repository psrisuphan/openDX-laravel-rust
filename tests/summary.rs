mod common;

use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::Deserialize;

use common::{cleanup_user, create_test_user};

#[derive(Deserialize)]
struct BreakdownSlice {
    category_id: String,
    category_key: Option<String>,
    category_color: String,
    category_is_hidden: bool,
    total: String,
    transaction_count: i64,
}

async fn category_id_by_key(user_id: Uuid, key: &str) -> Uuid {
    db::query!("SELECT id FROM categories WHERE user_id = {user_id} AND key = {key}")
        .scalar::<Uuid>()
        .await
        .unwrap()
        .expect("default category should exist")
}

#[laravel::test]
async fn summary_returns_eager_paid_and_pending_totals_and_defers_category_breakdown(app: Application) {
    let user_a = create_test_user("suma").await;
    let user_b = create_test_user("sumb").await;

    let food_a = category_id_by_key(user_a.id, "food").await;
    let transport_a = category_id_by_key(user_a.id, "transport").await;
    let shopping_a = category_id_by_key(user_a.id, "shopping").await;
    let food_b = category_id_by_key(user_b.id, "food").await;

    // Hide `shopping` after creating an expense so historical breakdown still sums to 100% of Paid (BR-08 + FR-RP-04)
    db::query!("UPDATE categories SET is_hidden = true WHERE id = {shopping_a}")
        .update()
        .await
        .unwrap();

    // Paid transactions in Dec 2026 (Asia/Bangkok):
    // - Food: 120.00 + 80.50 = 200.50 (2 items)
    // - Transport (auto-Paid via past due_at <= now(), spent_at IS NULL, BR-02, FR-RP-02): 50.00 (1 item)
    // - Hidden Shopping: 75.00 (1 item)
    // Total Paid in Dec 2026 = 325.50 (4 items)
    for (cat, title, amount, spent_at) in [
        (food_a, "Lunch", "120.00", "2026-12-05T05:00:00Z"),
        (food_a, "Dinner", "80.50", "2026-12-10T12:00:00Z"),
        (shopping_a, "Hidden Cat Jacket", "75.00", "2026-12-11T08:00:00Z"),
        // Out of range (Nov 2026) — must be excluded
        (food_a, "Nov Meal", "500.00", "2026-11-20T05:00:00Z"),
    ] {
        let id = laravel::str::uuid7();
        db::query!(
            "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
            VALUES ({id}, {user_a.id}, {cat}, {title}, ({amount}::text)::numeric(9, 2), ({spent_at}::text)::timestamptz, now(), now())"
        )
        .insert()
        .await
        .unwrap();
    }

    // Auto-Paid item: spent_at IS NULL, due_at in the past within Dec 2026 (2026-12-01T16:59:59Z = 2026-12-01 23:59:59+07:00)
    let auto_paid_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, created_at, updated_at)
        VALUES ({auto_paid_id}, {user_a.id}, {transport_a}, 'Auto Paid Pass', 50.00, '2026-12-01T16:59:59Z'::timestamptz, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // Trashed Paid item in Dec 2026 — must be excluded from totals and breakdown (BR-08)
    let trashed_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, deleted_at, created_at, updated_at)
        VALUES ({trashed_id}, {user_a.id}, {food_a}, 'Deleted Meal', 999.00, '2026-12-08T05:00:00Z'::timestamptz, now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // Pending items (spent_at IS NULL AND due_at > now()):
    // Use a future year 2099-05 to test FR-RP-03 deterministically regardless of current clock.
    let pending_in_range = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, created_at, updated_at)
        VALUES ({pending_in_range}, {user_a.id}, {food_a}, 'Future Bill 1', 150.25, '2099-05-10T16:59:59Z'::timestamptz, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    let pending_out_of_range = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, created_at, updated_at)
        VALUES ({pending_out_of_range}, {user_a.id}, {food_a}, 'Future Bill 2', 300.00, '2099-06-10T16:59:59Z'::timestamptz, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // User B data in Dec 2026 — must not leak to User A (BR-07)
    let other_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
        VALUES ({other_id}, {user_b.id}, {food_b}, 'Other User Expense', 888.00, '2026-12-08T05:00:00Z'::timestamptz, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // 1. Initial load: totals arrive immediately; categoryBreakdown is deferred (design-notes §4)
    let response = app
        .get("/summary?period=month&date=2026-12-01")
        .acting_as(&user_a)
        .await;
    response.assert_ok();
    let page = response.assert_inertia();
    page.component("Summary")
        .equals("filters.period", "month")
        .equals("filters.start_date", "2026-12-01")
        .equals("filters.end_date", "2026-12-31")
        .equals("totals.paid_total", "325.50")
        .equals("totals.paid_count", 4)
        .equals("totals.pending_total", "0.00")
        .equals("totals.pending_count", 0)
        .missing("categoryBreakdown")
        .deferred("default", &["categoryBreakdown"]);

    // 2. Deferred partial reload resolves categoryBreakdown with category colors & hidden category included
    let version = page.page().version.clone();
    let deferred_resp = app
        .get("/summary?period=month&date=2026-12-01")
        .acting_as(&user_a)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", &version)
        .header("X-Inertia-Partial-Component", "Summary")
        .header("X-Inertia-Partial-Data", "categoryBreakdown")
        .await;
    deferred_resp.assert_ok();
    deferred_resp
        .assert_inertia()
        .has_count("categoryBreakdown", 3)
        .satisfies("categoryBreakdown", |slices: Vec<BreakdownSlice>| {
            assert_eq!(slices.len(), 3);
            // Ordered by total DESC: Food (200.50), Shopping/hidden (75.00), Transport/auto-paid (50.00)
            assert_eq!(slices[0].category_id, food_a.to_string());
            assert_eq!(slices[0].category_key.as_deref(), Some("food"));
            assert_eq!(slices[0].category_color, "amber");
            assert_eq!(slices[0].total, "200.50");
            assert_eq!(slices[0].transaction_count, 2);

            assert_eq!(slices[1].category_id, shopping_a.to_string());
            assert_eq!(slices[1].category_color, "rose");
            assert!(slices[1].category_is_hidden);
            assert_eq!(slices[1].total, "75.00");
            assert_eq!(slices[1].transaction_count, 1);

            assert_eq!(slices[2].category_id, transport_a.to_string());
            assert_eq!(slices[2].category_color, "blue");
            assert_eq!(slices[2].total, "50.00");
            assert_eq!(slices[2].transaction_count, 1);
            true
        });

    // 3. Pending total in future range (FR-RP-03): counts ONLY due_at inside 2099-05, Paid remains 0.00
    let future_resp = app
        .get("/summary?period=month&date=2099-05-01")
        .acting_as(&user_a)
        .await;
    future_resp.assert_ok();
    future_resp
        .assert_inertia()
        .equals("totals.paid_total", "0.00")
        .equals("totals.paid_count", 0)
        .equals("totals.pending_total", "150.25")
        .equals("totals.pending_count", 1);

    // 4. Custom date range (valid + inverted error) works on /summary (FR-RP-01)
    let custom_resp = app
        .get("/summary?period=custom&from=2026-12-06&to=2026-12-11")
        .acting_as(&user_a)
        .await;
    custom_resp.assert_ok();
    custom_resp
        .assert_inertia()
        .equals("filters.period", "custom")
        .equals("totals.paid_total", "155.50")
        .equals("totals.paid_count", 2);

    let bad_custom_resp = app
        .get("/summary?period=custom&from=2026-12-20&to=2026-12-10")
        .acting_as(&user_a)
        .await;
    bad_custom_resp.assert_ok();
    bad_custom_resp
        .assert_inertia()
        .satisfies("filterError", |err: Option<String>| err.is_some());

    // 5. Guests cannot access /summary (BR-07)
    app.get("/summary").await.assert_redirect_to("/login");

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}
