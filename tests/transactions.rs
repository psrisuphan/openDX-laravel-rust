use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::Serialize;

const DEMO_USER_ID: Uuid = Uuid::from_u128(0x019b_0000_0000_7000_8000_0000_0000_0001);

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

async fn ensure_demo_and_category() -> Uuid {
    db::query!(
        "INSERT INTO users (id, username, email, normalized_email, password_hash, created_at, updated_at)
        VALUES ({DEMO_USER_ID}, 'demo', 'demo@opendx.invalid', 'demo@opendx.invalid', 'disabled', now(), now())
        ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await
    .unwrap();

    if let Some(id) =
        db::query!("SELECT id FROM categories WHERE user_id = {DEMO_USER_ID} AND NOT is_hidden ORDER BY id LIMIT 1")
            .scalar::<Uuid>()
            .await
            .unwrap()
    {
        return id;
    }

    let id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO categories (id, user_id, key, icon, color, created_at, updated_at)
        VALUES ({id}, {DEMO_USER_ID}, 'food', 'food', 'amber', now(), now())
        ON CONFLICT DO NOTHING"
    )
    .insert()
    .await
    .unwrap();

    db::query!("SELECT id FROM categories WHERE user_id = {DEMO_USER_ID} AND NOT is_hidden ORDER BY id LIMIT 1")
        .scalar::<Uuid>()
        .await
        .unwrap()
        .expect("demo user must have an active category")
}

async fn cleanup_transaction(id: Uuid) {
    db::query!("DELETE FROM transactions WHERE id = {id}")
        .delete()
        .await
        .unwrap();
}

#[laravel::test]
async fn transaction_crud_validation_and_optimistic_concurrency(app: Application) {
    let category_id = ensure_demo_and_category().await;
    let title = "Integration Test Noodle Bowl";

    // Invalid inputs rejected (FR-VA-01, FR-VA-02, FR-VA-03)
    app.post("/transactions")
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
        "SELECT id FROM transactions WHERE user_id = {DEMO_USER_ID} AND title = {title} ORDER BY created_at DESC LIMIT 1"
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
    let list_page = app.get("/transactions").await;
    list_page.assert_ok();
    assert!(list_page.text().contains(title));

    let detail_page = app.get(format!("/transactions/{tx_id}")).await;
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

    cleanup_transaction(tx_id).await;
}

#[laravel::test]
async fn impossible_spent_at_values_are_validation_errors(app: Application) {
    let category_id = ensure_demo_and_category().await;

    for spent_at in [
        "2026-02-31T10:00:00Z",
        "2026-04-31T10:00:00Z",
        "0000-01-01T00:00:00Z",
        "2026-12-08T05:30:00+99:99",
    ] {
        app.post("/transactions")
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

    let leaked: i64 = db::query!(
        "SELECT count(*) FROM transactions WHERE user_id = {DEMO_USER_ID} AND title = 'Impossible Date Check'"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    assert_eq!(leaked, 0);
}
