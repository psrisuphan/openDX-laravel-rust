mod common;

use app::attachments::repository as attachments_repo;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;

use common::{cleanup_user, create_test_user};

#[laravel::test]
async fn attachments_repository_enforces_user_isolation_replacement_and_cascade(_app: Application) {
    let user_a = create_test_user("att_repo_a").await;
    let user_b = create_test_user("att_repo_b").await;

    let cat_a: Uuid = db::query!("SELECT id FROM categories WHERE user_id = {user_a.id} LIMIT 1")
        .scalar()
        .await
        .unwrap()
        .unwrap();

    let tx_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
        VALUES ({tx_id}, {user_a.id}, {cat_a}, 'Repo Attachment Test', 125.00, now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // User B cannot attach to User A's transaction (BR-07)
    let key_b = format!("{}/{}.jpg", user_b.id, laravel::str::uuid());
    let cross_upsert = attachments_repo::upsert(user_b.id, tx_id, &key_b, 800, 600)
        .await
        .unwrap();
    assert!(cross_upsert.is_none());

    // User A inserts an attachment
    let key_1 = format!("{}/{}.jpg", user_a.id, laravel::str::uuid());
    let first_id = attachments_repo::upsert(user_a.id, tx_id, &key_1, 800, 600)
        .await
        .unwrap()
        .expect("owner upsert should succeed");

    // Owner sees it; User B sees None (BR-07)
    let loaded = attachments_repo::find_for_transaction(user_a.id, tx_id)
        .await
        .unwrap()
        .expect("owner should load attachment");
    assert_eq!(loaded.id, first_id);
    assert_eq!(loaded.transaction_id, tx_id);
    assert_eq!(loaded.blob_key, key_1);
    assert_eq!((loaded.width, loaded.height), (800, 600));

    assert!(
        attachments_repo::find_for_transaction(user_b.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        attachments_repo::find_blob_key(user_b.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );

    // User B cannot delete User A's attachment (BR-07)
    assert!(
        attachments_repo::delete_for_transaction(user_b.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );

    // Replacing keeps strictly one row per transaction (FR-AT-01)
    let key_2 = format!("{}/{}.jpg", user_a.id, laravel::str::uuid());
    let second_id = attachments_repo::upsert(user_a.id, tx_id, &key_2, 1600, 1200)
        .await
        .unwrap()
        .expect("owner replace should succeed");
    assert_ne!(second_id, first_id);

    let count: i64 = db::query!("SELECT COUNT(*) FROM attachments WHERE transaction_id = {tx_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        attachments_repo::find_blob_key(user_a.id, tx_id)
            .await
            .unwrap()
            .as_deref(),
        Some(key_2.as_str())
    );

    // Owner delete returns old blob_key
    let deleted_key = attachments_repo::delete_for_transaction(user_a.id, tx_id)
        .await
        .unwrap();
    assert_eq!(deleted_key.as_deref(), Some(key_2.as_str()));
    assert!(
        attachments_repo::find_for_transaction(user_a.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );

    // Re-insert and verify ON DELETE CASCADE when transaction is deleted
    let key_3 = format!("{}/{}.jpg", user_a.id, laravel::str::uuid());
    attachments_repo::upsert(user_a.id, tx_id, &key_3, 640, 480)
        .await
        .unwrap()
        .unwrap();
    db::query!("DELETE FROM transactions WHERE id = {tx_id}")
        .delete()
        .await
        .unwrap();
    let after_cascade: i64 = db::query!("SELECT COUNT(*) FROM attachments WHERE transaction_id = {tx_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after_cascade, 0);

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}
