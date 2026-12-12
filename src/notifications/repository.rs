use laravel::db;
use laravel::str::Uuid;

use super::model::NotificationItem;

/// Lists active expenses that became Paid automatically within the last 7 days, newest first (FR-NT-02, BR-12).
pub async fn list_recent_auto_paid(user_id: Uuid) -> laravel::Result<Vec<NotificationItem>> {
    db::query!(
        "SELECT
            t.id,
            t.title,
            t.amount::text AS amount,
            to_char(t.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at,
            (u.notifications_seen_at IS NULL OR t.due_at > u.notifications_seen_at) AS is_unread,
            c.id AS category_id,
            c.key AS category_key,
            c.name AS category_name,
            c.icon AS category_icon,
            c.color AS category_color,
            c.is_hidden AS category_is_hidden
        FROM transactions t
        JOIN users u ON u.id = t.user_id
        JOIN categories c ON c.user_id = t.user_id AND c.id = t.category_id
        WHERE t.user_id = {user_id}
          AND t.deleted_at IS NULL
          AND t.spent_at IS NULL
          AND t.due_at <= now()
          AND t.due_at > now() - interval '7 days'
        ORDER BY t.due_at DESC, t.id DESC"
    )
    .select_as()
    .await
}

/// Counts auto-paid expenses within the last 7 days that the user has not seen yet (FR-NT-01, BR-12).
pub async fn unread_count(user_id: Uuid) -> laravel::Result<i64> {
    let count = db::query!(
        "SELECT COUNT(*)
        FROM transactions t
        JOIN users u ON u.id = t.user_id
        WHERE t.user_id = {user_id}
          AND t.deleted_at IS NULL
          AND t.spent_at IS NULL
          AND t.due_at <= now()
          AND t.due_at > now() - interval '7 days'
          AND (u.notifications_seen_at IS NULL OR t.due_at > u.notifications_seen_at)"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    Ok(count)
}

/// Marks all current notifications as seen without modifying `users.updated_at` (FR-NT-03, data-model.md).
pub async fn mark_seen(user_id: Uuid) -> laravel::Result<()> {
    db::query!("UPDATE users SET notifications_seen_at = now() WHERE id = {user_id}")
        .update()
        .await?;
    Ok(())
}
