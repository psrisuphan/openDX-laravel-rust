use laravel::db;
use laravel::str::Uuid;

/// Persists the user's account-bound IANA timezone and bumps `updated_at` (FR-ST-04, DR-07, data-model.md).
pub async fn update_timezone(user_id: Uuid, timezone: &str) -> laravel::Result<()> {
    db::query!(
        "UPDATE users
        SET timezone = {timezone}, updated_at = now()
        WHERE id = {user_id}"
    )
    .update()
    .await?;
    Ok(())
}
