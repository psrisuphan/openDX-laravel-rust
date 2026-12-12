mod common;

use std::cell::RefCell;

use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::{Deserialize, Serialize};

use common::{build_test_jpeg, cleanup_user, create_test_user};

#[derive(Serialize)]
struct CreatePayload<'a> {
    title: &'a str,
    amount: &'a str,
    category_id: String,
    spent_at: &'a str,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

#[derive(Serialize)]
struct UpdatePayload<'a> {
    version: &'a str,
    title: &'a str,
    amount: &'a str,
    category_id: String,
    spent_at: &'a str,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

#[derive(Deserialize)]
struct DetailProp {
    id: Uuid,
    version: String,
    payment_method: Option<String>,
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct ListItemProp {
    id: Uuid,
    title: String,
    day_total: String,
    payment_method: Option<String>,
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct TotalsProp {
    paid_total: String,
    paid_count: i64,
}

async fn first_active_category(user_id: Uuid) -> Uuid {
    db::query!("SELECT id FROM categories WHERE user_id = {user_id} AND NOT is_hidden ORDER BY id LIMIT 1")
        .scalar::<Uuid>()
        .await
        .unwrap()
        .expect("user must have an active default category")
}

async fn fetch_detail(app: &Application, user: &app::auth::model::User, tx_id: Uuid) -> DetailProp {
    let captured = RefCell::new(None);
    let response = app.get(format!("/transactions/{tx_id}")).acting_as(user).await;
    response.assert_ok();
    response
        .assert_inertia()
        .satisfies::<DetailProp>("transaction", |detail| {
            *captured.borrow_mut() = Some(DetailProp {
                id: detail.id,
                version: detail.version.clone(),
                payment_method: detail.payment_method.clone(),
                tags: detail.tags.clone(),
            });
            true
        });
    captured.into_inner().expect("transaction prop must be present")
}

#[laravel::test]
async fn payment_method_and_tags_crud_validation_and_concurrency(app: Application) {
    let user = create_test_user("pmtags").await;
    let category_id = first_active_category(user.id).await;

    // Invalid payment_method (>50 chars or control chars incl. NUL) rejected (FR-VA-04)
    let long_pm = "ก".repeat(51);
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: &long_pm,
            tags: vec![],
        })
        .await
        .assert_invalid(&["payment_method"]);

    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "Cash\0Card",
            tags: vec![],
        })
        .await
        .assert_invalid(&["payment_method"]);

    // Blank tag, control char (NUL), >50 char tag, >10 tags, case-insensitive duplicates rejected
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec!["   "],
        })
        .await
        .assert_invalid(&["tags"]);

    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec!["bad\0tag"],
        })
        .await
        .assert_invalid(&["tags"]);

    let long_tag = "ข".repeat(51);
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec![&long_tag],
        })
        .await
        .assert_invalid(&["tags"]);

    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec!["Work", "work"],
        })
        .await
        .assert_invalid(&["tags"]);

    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec!["t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8", "t9", "t10", "t11"],
        })
        .await
        .assert_invalid(&["tags"]);

    // Create with special chars, Thai, exact 10 tags, and trimmed payment_method
    let exact_50 = "ค".repeat(50);
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Latte & Pastry",
            amount: "180.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "  PromptPay  ",
            tags: vec![
                "  Starbucks ",
                "อาหาร,เช้า",
                "\"quoted\" \\ {braces}",
                &exact_50,
                "t5",
                "t6",
                "t7",
                "t8",
                "t9",
                "t10",
            ],
        })
        .await
        .assert_redirect_to("/transactions");

    let tx_id: Uuid =
        db::query!("SELECT id FROM transactions WHERE user_id = {user.id} ORDER BY created_at DESC LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .expect("transaction should exist");

    // Verify detail props preserve casing, order, and trimmed payment_method
    let detail = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(detail.id, tx_id);
    assert_eq!(detail.payment_method.as_deref(), Some("PromptPay"));
    assert_eq!(
        detail.tags,
        vec![
            "Starbucks",
            "อาหาร,เช้า",
            "\"quoted\" \\ {braces}",
            exact_50.as_str(),
            "t5",
            "t6",
            "t7",
            "t8",
            "t9",
            "t10",
        ]
    );

    // Verify list props also expose payment_method and tags
    let list_page = app
        .get("/transactions?period=day&date=2026-12-08")
        .acting_as(&user)
        .await;
    list_page.assert_ok();
    list_page
        .assert_inertia()
        .satisfies::<Vec<ListItemProp>>("transactions.data", |items| {
            items.len() == 1
                && items[0].id == tx_id
                && items[0].payment_method.as_deref() == Some("PromptPay")
                && items[0].tags.len() == 10
        });

    // Update payment_method and tags with valid xmin
    let old_version = detail.version.clone();
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdatePayload {
            version: &old_version,
            title: "Latte & Pastry",
            amount: "180.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "Credit Card",
            tags: vec!["Cafe", "Meeting"],
        })
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    // Stale version rejected (NFR-09)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdatePayload {
            version: &old_version,
            title: "Latte & Pastry",
            amount: "180.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "Cash",
            tags: vec!["Stale"],
        })
        .await
        .assert_invalid(&["version"]);

    let updated = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(updated.payment_method.as_deref(), Some("Credit Card"));
    assert_eq!(updated.tags, vec!["Cafe", "Meeting"]);

    // Clear payment_method (blank -> NULL) and clear all tags ([] -> '{}')
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdatePayload {
            version: &updated.version,
            title: "Latte & Pastry",
            amount: "180.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "   ",
            tags: vec![],
        })
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    let cleared = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(cleared.payment_method, None);
    assert!(cleared.tags.is_empty());

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn multipart_upload_handles_single_tag_multiple_tags_and_clearing_all_tags(app: Application) {
    let _disk = laravel::storage::fake("local");
    let user = create_test_user("pmtagmp").await;
    let category_id = first_active_category(user.id).await;
    let category_str = category_id.to_string();
    let jpeg = build_test_jpeg(64, 64, &[]);

    // 1. Multipart create with a single tag (`tags[]=SingleTag`) + attachment
    app.post("/transactions")
        .acting_as(&user)
        .form([
            ("title", "Single Tag Receipt"),
            ("amount", "120.00"),
            ("category_id", category_str.as_str()),
            ("spent_at", "2026-12-09T04:00:00Z"),
            ("note", ""),
            ("payment_method", "Cash"),
            ("tags[]", "SingleTag"),
        ])
        .attach("attachment", Attachment::from_data(jpeg.clone(), "receipt1.jpg"))
        .await
        .assert_redirect_to("/transactions");

    let tx_id: Uuid =
        db::query!("SELECT id FROM transactions WHERE user_id = {user.id} ORDER BY created_at DESC LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .expect("transaction should exist");

    let after_single = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(after_single.payment_method.as_deref(), Some("Cash"));
    assert_eq!(after_single.tags, vec!["SingleTag"]);

    // 2. Multipart update with multiple tags in order (`tags[]=Alpha`, `tags[]=Beta`, `tags[]=Gamma`)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form([
            ("version", after_single.version.as_str()),
            ("title", "Multi Tag Receipt"),
            ("amount", "120.00"),
            ("category_id", category_str.as_str()),
            ("spent_at", "2026-12-09T04:00:00Z"),
            ("note", ""),
            ("payment_method", "PromptPay"),
            ("tags[]", "Alpha"),
            ("tags[]", "Beta"),
            ("tags[]", "Gamma"),
            ("remove_attachment", "0"),
        ])
        .attach("attachment", Attachment::from_data(jpeg.clone(), "receipt2.jpg"))
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    let after_multi = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(after_multi.payment_method.as_deref(), Some("PromptPay"));
    assert_eq!(after_multi.tags, vec!["Alpha", "Beta", "Gamma"]);

    // 3. Multipart update clearing every tag (Inertia omits `tags` key entirely when `tags: []`)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form([
            ("version", after_multi.version.as_str()),
            ("title", "No Tag Receipt"),
            ("amount", "120.00"),
            ("category_id", category_str.as_str()),
            ("spent_at", "2026-12-09T04:00:00Z"),
            ("note", ""),
            ("payment_method", ""),
            ("remove_attachment", "0"),
        ])
        .attach("attachment", Attachment::from_data(jpeg, "receipt3.jpg"))
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    let after_clear = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(after_clear.payment_method, None);
    assert!(after_clear.tags.is_empty());

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn tag_search_tag_filter_combined_totals_isolation_and_summary_exclusion(app: Application) {
    let user_a = create_test_user("tagflt_a").await;
    let user_b = create_test_user("tagflt_b").await;
    let cat_a = first_active_category(user_a.id).await;
    let cat_b = first_active_category(user_b.id).await;

    let create_tx = |user: &app::auth::model::User,
                     cat: Uuid,
                     title: &'static str,
                     amount: &'static str,
                     spent_at: &'static str,
                     tags: Vec<&'static str>| {
        app.post("/transactions").acting_as(user).json(&CreatePayload {
            title,
            amount,
            category_id: cat.to_string(),
            spent_at,
            note: "",
            payment_method: "",
            tags,
        })
    };

    // Dec 8 (same local day): two "Work" expenses + one "Workout" + one untagged
    create_tx(
        &user_a,
        cat_a,
        "Morning Coffee",
        "100.00",
        "2026-12-08T02:00:00Z",
        vec!["Work", "Starbucks"],
    )
    .await
    .assert_redirect_to("/transactions");
    create_tx(
        &user_a,
        cat_a,
        "Team Lunch",
        "250.00",
        "2026-12-08T05:00:00Z",
        vec!["work"],
    )
    .await
    .assert_redirect_to("/transactions");
    create_tx(
        &user_a,
        cat_a,
        "Gym Shake",
        "80.00",
        "2026-12-08T10:00:00Z",
        vec!["Workout"],
    )
    .await
    .assert_redirect_to("/transactions");
    create_tx(
        &user_a,
        cat_a,
        "Wildcard Exact",
        "50.00",
        "2026-12-08T11:00:00Z",
        vec!["100% Arabica", "a_b"],
    )
    .await
    .assert_redirect_to("/transactions");
    create_tx(
        &user_a,
        cat_a,
        "Wildcard Noise",
        "40.00",
        "2026-12-08T12:00:00Z",
        vec!["1000 Arabica", "axb"],
    )
    .await
    .assert_redirect_to("/transactions");

    // Previous month (Nov 15): "Work" coffee expense (must appear in combined search+tag, not Dec period)
    create_tx(
        &user_a,
        cat_a,
        "Airport Coffee",
        "150.00",
        "2026-11-15T03:00:00Z",
        vec!["WORK"],
    )
    .await
    .assert_redirect_to("/transactions");

    // Trashed "Work" coffee expense (BR-08: must never appear)
    create_tx(
        &user_a,
        cat_a,
        "Trashed Coffee",
        "99.00",
        "2026-12-08T06:00:00Z",
        vec!["Work"],
    )
    .await
    .assert_redirect_to("/transactions");
    let trashed_id: Uuid =
        db::query!("SELECT id FROM transactions WHERE user_id = {user_a.id} AND title = 'Trashed Coffee' LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .unwrap();
    app.delete(format!("/transactions/{trashed_id}"))
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/transactions");

    // Other user's "Work" coffee expense (BR-07: must never leak to user_a)
    create_tx(
        &user_b,
        cat_b,
        "Other User Coffee",
        "500.00",
        "2026-12-08T04:00:00Z",
        vec!["Work", "Starbucks"],
    )
    .await
    .assert_redirect_to("/transactions");

    // 1. Search matches tags partially and case-insensitively (FR-RP-05, FR-RP-08)
    let search_tag = app.get("/transactions?q=star").acting_as(&user_a).await;
    search_tag.assert_ok();
    search_tag
        .assert_inertia()
        .satisfies::<bool>("isSearching", |v| v)
        .satisfies::<Vec<ListItemProp>>("transactions.data", |items| {
            items.len() == 1 && items[0].title == "Morning Coffee"
        })
        .satisfies::<TotalsProp>("totals", |totals| {
            totals.paid_total == "100.00" && totals.paid_count == 1
        });

    // 2. Search escapes LIKE wildcards (`%` and `_`) inside tag search
    let pct_search = app.get("/transactions?q=100%25").acting_as(&user_a).await;
    pct_search.assert_ok();
    pct_search
        .assert_inertia()
        .satisfies::<Vec<ListItemProp>>("transactions.data", |items| {
            items.len() == 1 && items[0].title == "Wildcard Exact"
        });

    let underscore_search = app.get("/transactions?q=a_b").acting_as(&user_a).await;
    underscore_search.assert_ok();
    underscore_search
        .assert_inertia()
        .satisfies::<Vec<ListItemProp>>("transactions.data", |items| {
            items.len() == 1 && items[0].title == "Wildcard Exact"
        });

    // 3. Exact case-insensitive tag filter within period (FR-RP-07): excludes "Workout", Nov "WORK", Trash, user_b
    let period_tag = app
        .get("/transactions?period=month&date=2026-12-08&tag=WORK")
        .acting_as(&user_a)
        .await;
    period_tag.assert_ok();
    period_tag
        .assert_inertia()
        .satisfies::<bool>("isSearching", |v| !v)
        .satisfies::<String>("activeTag", |v| v == "WORK")
        .satisfies::<Vec<ListItemProp>>("transactions.data", |items| {
            items.len() == 2
                && items
                    .iter()
                    .any(|i| i.title == "Morning Coffee" && i.day_total == "350.00")
                && items.iter().any(|i| i.title == "Team Lunch" && i.day_total == "350.00")
        })
        .satisfies::<TotalsProp>("totals", |totals| {
            totals.paid_total == "350.00" && totals.paid_count == 2
        });

    // 4. Combined search + tag filter spans ALL dates (FR-RP-09) and updates totals
    let combined = app
        .get("/transactions?period=day&date=2026-12-08&q=coffee&tag=work")
        .acting_as(&user_a)
        .await;
    combined.assert_ok();
    combined
        .assert_inertia()
        .satisfies::<bool>("isSearching", |v| v)
        .satisfies::<String>("activeTag", |v| v == "work")
        .satisfies::<Vec<ListItemProp>>("transactions.data", |items| {
            items.len() == 2
                && items
                    .iter()
                    .any(|i| i.title == "Morning Coffee" && i.day_total == "100.00")
                && items
                    .iter()
                    .any(|i| i.title == "Airport Coffee" && i.day_total == "150.00")
        })
        .satisfies::<TotalsProp>("totals", |totals| {
            totals.paid_total == "250.00" && totals.paid_count == 2
        });

    // 5. Invalid ?tag (>50 chars or NUL control char) surfaces tagError instead of 500
    let long_tag = "z".repeat(51);
    let invalid_tag = app
        .get(format!("/transactions?period=month&date=2026-12-08&tag={long_tag}"))
        .acting_as(&user_a)
        .await;
    invalid_tag.assert_ok();
    invalid_tag
        .assert_inertia()
        .satisfies::<String>("tagError", |v| v == "Tag filter must be up to 50 characters.")
        .satisfies::<TotalsProp>("totals", |totals| {
            totals.paid_total == "520.00" && totals.paid_count == 5
        });

    let nul_tag = app
        .get("/transactions?period=month&date=2026-12-08&tag=work%00bad")
        .acting_as(&user_a)
        .await;
    nul_tag.assert_ok();
    nul_tag
        .assert_inertia()
        .satisfies::<String>("tagError", |v| v == "Tag filter cannot contain control characters.")
        .satisfies::<TotalsProp>("totals", |totals| {
            totals.paid_total == "520.00" && totals.paid_count == 5
        });

    // 6. SCR-04 Summary is unaffected by tags (FR-TG-03)
    let summary = app
        .get("/summary?period=month&date=2026-12-08&tag=work")
        .acting_as(&user_a)
        .await;
    summary.assert_ok();
    summary.assert_inertia().satisfies::<TotalsProp>("totals", |totals| {
        totals.paid_total == "520.00" && totals.paid_count == 5
    });

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}
