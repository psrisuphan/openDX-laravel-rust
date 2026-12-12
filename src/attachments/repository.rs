use laravel::db;
use laravel::str::Uuid;

use super::model::AttachmentRow;

/// Loads the attachment for an active transaction owned by `user_id` (BR-07).
pub async fn find_for_transaction(user_id: Uuid, transaction_id: Uuid) -> laravel::Result<Option<AttachmentRow>> {
    db::query!(
        "SELECT
            a.id,
            a.transaction_id,
            a.blob_key,
            a.width,
            a.height,
            to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
        FROM attachments a
        JOIN transactions t ON t.id = a.transaction_id
        WHERE t.user_id = {user_id}
          AND a.transaction_id = {transaction_id}
          AND t.deleted_at IS NULL"
    )
    .select_one_as()
    .await
}

/// Returns the current `blob_key` of an attachment owned by `user_id`, if any (BR-07).
pub async fn find_blob_key(user_id: Uuid, transaction_id: Uuid) -> laravel::Result<Option<String>> {
    db::query!(
        "SELECT a.blob_key
        FROM attachments a
        JOIN transactions t ON t.id = a.transaction_id
        WHERE t.user_id = {user_id}
          AND a.transaction_id = {transaction_id}"
    )
    .scalar()
    .await
}

/// Inserts or replaces the single attachment for an active transaction owned by `user_id` (FR-AT-01, BR-07).
/// Returns `Ok(Some(id))` if written, or `Ok(None)` if the transaction does not belong to `user_id` or is trashed.
pub async fn upsert(
    user_id: Uuid,
    transaction_id: Uuid,
    blob_key: &str,
    width: i32,
    height: i32,
) -> laravel::Result<Option<Uuid>> {
    let id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO attachments (id, transaction_id, blob_key, width, height, created_at)
        SELECT {id}, t.id, {blob_key}, {width}, {height}, now()
        FROM transactions t
        WHERE t.id = {transaction_id}
          AND t.user_id = {user_id}
          AND t.deleted_at IS NULL
        ON CONFLICT (transaction_id) DO UPDATE SET
            id = EXCLUDED.id,
            blob_key = EXCLUDED.blob_key,
            width = EXCLUDED.width,
            height = EXCLUDED.height,
            created_at = EXCLUDED.created_at
        RETURNING id"
    )
    .scalar()
    .await
}

/// Deletes the attachment for a transaction owned by `user_id` and returns its `blob_key`, if one existed (BR-07).
pub async fn delete_for_transaction(user_id: Uuid, transaction_id: Uuid) -> laravel::Result<Option<String>> {
    db::query!(
        "DELETE FROM attachments a
        USING transactions t
        WHERE a.transaction_id = t.id
          AND t.user_id = {user_id}
          AND a.transaction_id = {transaction_id}
        RETURNING a.blob_key"
    )
    .scalar()
    .await
}
