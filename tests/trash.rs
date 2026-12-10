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

async fn ensure_demo_user() {
    db::query!(
        "INSERT INTO users (id, username, email, normalized_email, password_hash, created_at, updated_at)
        VALUES ({DEMO_USER_ID}, 'demo', 'demo@opendx.invalid', 'demo@opendx.invalid', 'disabled', now(), now())
        ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await
    .unwrap();
}

#[laravel::test]
async fn trash_soft_delete_restore_with_hidden_category_and_lazy_purge(app: Application) {
    ensure_demo_user().await;

    // Create a temporary category we can safely hide (FR-TR-02, BR-08)
    let temp_cat_id = laravel::str::uuid7();
    let temp_cat_name = format!("TempTrashCat-{temp_cat_id}");
    let temp_cat_norm = temp_cat_name.to_lowercase();
    db::query!(
        "INSERT INTO categories (id, user_id, name, normalized_name, icon, color, created_at, updated_at)
        VALUES ({temp_cat_id}, {DEMO_USER_ID}, {temp_cat_name}, {temp_cat_norm}, 'other', 'slate', now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // Create a transaction in temp category
    let tx_id = laravel::str::uuid7();
    let tx_title = "Trash Restore Test Item";
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
        VALUES ({tx_id}, {DEMO_USER_ID}, {temp_cat_id}, {tx_title}, 120.00, now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // Create an already-expired trash item (deleted 8 days ago) for lazy purge (BR-01, BR-06, FR-TX-07)
    let expired_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, deleted_at, created_at, updated_at)
        VALUES ({expired_id}, {DEMO_USER_ID}, {temp_cat_id}, 'Expired Trash Item', 45.00, now() - interval '9 days', now() - interval '8 days', now() - interval '9 days', now() - interval '8 days')"
    )
    .insert()
    .await
    .unwrap();

    // Soft delete active transaction (FR-TX-06)
    app.delete(format!("/transactions/{tx_id}"))
        .await
        .assert_redirect_to("/transactions");

    // Hide the category while the transaction is in Trash
    db::query!("UPDATE categories SET is_hidden = true WHERE id = {temp_cat_id}")
        .update()
        .await
        .unwrap();

    // Creating a NEW transaction with a hidden category must be rejected (BR-08)
    app.post("/transactions")
        .json(&CreateTransactionPayload {
            title: "Should Fail Hidden Cat",
            amount: "10.00",
            category_id: temp_cat_id.to_string(),
            spent_at: "2026-12-09T05:00:00Z",
            note: "",
        })
        .await
        .assert_invalid(&["category_id"]);

    // Opening /trash lazily purges expired_id and keeps tx_id (FR-TX-07, FR-TX-08, BR-06)
    let trash_page = app.get("/trash").await;
    trash_page.assert_ok();
    assert!(trash_page.text().contains(tx_title));
    assert!(!trash_page.text().contains("Expired Trash Item"));

    let expired_exists: bool = db::query!("SELECT EXISTS (SELECT 1 FROM transactions WHERE id = {expired_id})")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert!(!expired_exists, "expired trash item must be hard-deleted lazily");

    // Restore tx_id even though its category is hidden (FR-TR-02)
    app.post(format!("/trash/{tx_id}/restore"))
        .await
        .assert_redirect_to("/trash");

    let restored_deleted_at_is_null: bool =
        db::query!("SELECT deleted_at IS NULL FROM transactions WHERE id = {tx_id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
    assert!(restored_deleted_at_is_null);

    // Soft delete again, then permanently delete single item (FR-TR-01)
    app.delete(format!("/transactions/{tx_id}"))
        .await
        .assert_redirect_to("/transactions");
    app.delete(format!("/trash/{tx_id}")).await.assert_redirect_to("/trash");

    let permanently_gone: bool = db::query!("SELECT NOT EXISTS (SELECT 1 FROM transactions WHERE id = {tx_id})")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert!(permanently_gone);

    // Cleanup temp category
    db::query!("DELETE FROM categories WHERE id = {temp_cat_id}")
        .delete()
        .await
        .unwrap();
}
