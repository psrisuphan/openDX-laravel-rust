use laravel::{db, str::Uuid};
use serde::Serialize;

/// Auto-paid expense shown on SCR-10 Notifications (FR-NT-02, BR-12).
#[derive(db::FromRow, Serialize)]
pub struct NotificationItem {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub due_at: String,
    pub is_unread: bool,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}
