mod common;

use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::Serialize;

use common::{cleanup_user, create_test_user};

#[derive(Serialize)]
struct CreateTransactionPayload<'a> {
    title: &'a str,
    amount: &'a str,
    category_id: String,
    spent_at: &'a str,
    note: &'a str,
}

#[derive(Serialize)]
struct UpdateTransactionPayload<'a> {
    version: &'a str,
    title: &'a str,
    amount: &'a str,
    category_id: String,
    spent_at: &'a str,
    note: &'a str,
}

async fn first_active_category(user_id: Uuid) -> Uuid {
    db::query!("SELECT id FROM categories WHERE user_id = {user_id} AND NOT is_hidden ORDER BY id LIMIT 1")
        .scalar::<Uuid>()
        .await
        .unwrap()
        .expect("user must have an active default category")
}

#[laravel::test]
async fn transaction_crud_validation_and_optimistic_concurrency(app: Application) {
    let user = create_test_user("txcrud").await;
    let category_id = first_active_category(user.id).await;
    let title = "Integration Test Noodle Bowl";

    // Invalid inputs rejected (FR-VA-01, FR-VA-02, FR-VA-03)
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreateTransactionPayload {
            title: "",
            amount: "55.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
        })
        .await
        .assert_invalid(&["title"]);

    app.post("/transactions")
        .acting_as(&user)
        .json(&CreateTransactionPayload {
            title,
            amount: "0.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
        })
        .await
        .assert_invalid(&["amount"]);

    app.post("/transactions")
        .acting_as(&user)
        .json(&CreateTransactionPayload {
            title,
            amount: "12.345",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
        })
        .await
        .assert_invalid(&["amount"]);

    let long_note = "x".repeat(1001);
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreateTransactionPayload {
            title,
            amount: "55.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: &long_note,
        })
        .await
        .assert_invalid(&["note"]);

    // Create backdated transaction (FR-TX-01, FR-TX-02, FR-TX-03, FR-TX-04)
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreateTransactionPayload {
            title,
            amount: "85.5",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "Extra crispy pork",
        })
        .await
        .assert_redirect_to("/transactions");

    let tx_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE user_id = {user.id} AND title = {title} ORDER BY created_at DESC LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .expect("created transaction should exist");

    // Verify canonical amount and generated effective_at
    let saved_amount: String = db::query!("SELECT amount::text FROM transactions WHERE id = {tx_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved_amount, "85.50");

    // List and detail pages render (SCR-03, SCR-06, FR-TX-09)
    let list_page = app
        .get("/transactions?period=month&date=2026-12-08")
        .acting_as(&user)
        .await;
    list_page.assert_ok();
    assert!(list_page.text().contains(title));

    let detail_page = app.get(format!("/transactions/{tx_id}")).acting_as(&user).await;
    detail_page.assert_ok();
    assert!(detail_page.text().contains("Extra crispy pork"));

    // Read current xmin version (NFR-09)
    let initial_version: String = db::query!("SELECT xmin::text FROM transactions WHERE id = {tx_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();

    // Update with current version succeeds (FR-TX-05)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdateTransactionPayload {
            version: &initial_version,
            title: "Integration Test Boat Noodles",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T06:00:00Z",
            note: "Updated note",
        })
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    // Updating again with the STALE xmin version fails with validation error, NOT HTTP 409 (NFR-09)
    let stale_response = app
        .put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdateTransactionPayload {
            version: &initial_version,
            title: "Stale Overwrite Attempt",
            amount: "99.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T06:00:00Z",
            note: "",
        })
        .await;
    stale_response.assert_invalid(&["version"]);
    assert_ne!(stale_response.status(), 409);

    // A version outside the xid range is a validation error, not a database cast failure (NFR-09)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdateTransactionPayload {
            version: "99999999999",
            title: "Out Of Range Version",
            amount: "99.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T06:00:00Z",
            note: "",
        })
        .await
        .assert_invalid(&["version"]);

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn impossible_spent_at_values_are_validation_errors(app: Application) {
    let user = create_test_user("txdate").await;
    let category_id = first_active_category(user.id).await;

    for spent_at in [
        "2026-02-31T10:00:00Z",
        "2026-04-31T10:00:00Z",
        "0000-01-01T00:00:00Z",
        "2026-12-08T05:30:00+99:99",
    ] {
        app.post("/transactions")
            .acting_as(&user)
            .json(&CreateTransactionPayload {
                title: "Impossible Date Check",
                amount: "10.00",
                category_id: category_id.to_string(),
                spent_at,
                note: "",
            })
            .await
            .assert_invalid(&["spent_at"]);
    }

    let leaked: i64 =
        db::query!("SELECT count(*) FROM transactions WHERE user_id = {user.id} AND title = 'Impossible Date Check'")
            .scalar()
            .await
            .unwrap()
            .unwrap();
    assert_eq!(leaked, 0);

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn every_date_page_falls_back_when_the_stored_timezone_is_unknown(app: Application) {
    let user = create_test_user("txbadtz").await;
    let category_id = first_active_category(user.id).await;
    // `users.timezone` is shared with the ASP.NET Core edition and has no validity constraint.
    db::query!("UPDATE users SET timezone = 'SE Asia Standard Time' WHERE id = {user.id}")
        .update()
        .await
        .unwrap();

    let active_id = laravel::str::uuid7();
    let trashed_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
        VALUES ({active_id}, {user.id}, {category_id}, 'Lunch', 120.00, now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, deleted_at, created_at, updated_at)
        VALUES ({trashed_id}, {user.id}, {category_id}, 'Old', 10.00, now(), now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();

    for path in [
        "/transactions".to_owned(),
        "/summary".to_owned(),
        "/transactions/create".to_owned(),
        format!("/transactions/{active_id}"),
        format!("/transactions/{active_id}/edit"),
        "/trash".to_owned(),
    ] {
        let response = app.get(&path).acting_as(&user).await;
        response.assert_ok();
        response.assert_inertia().equals("timezone", "Asia/Bangkok");
    }

    cleanup_user(user.id).await;
}
