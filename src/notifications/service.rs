use laravel::str::Uuid;

use crate::recurring;
use crate::transactions::service as tx_service;

use super::model::NotificationItem;
use super::repository;

/// Loads SCR-10 notifications and marks `users.notifications_seen_at = now()` before Inertia resolves
/// shared lazy props, so `unreadNotificationsCount` returns 0 in the same response (FR-NT-02, FR-NT-03).
pub async fn open_notifications(user_id: Uuid) -> laravel::Result<(String, Vec<NotificationItem>)> {
    recurring::service::generate_due_occurrences(user_id).await?;
    let timezone = tx_service::user_timezone(user_id).await?;
    let items = repository::list_recent_auto_paid(user_id).await?;
    repository::mark_seen(user_id).await?;
    Ok((timezone, items))
}
