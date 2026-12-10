use laravel::{db, str::Uuid};
use serde::Serialize;

#[derive(db::FromRow, Serialize)]
pub struct TransactionListItem {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub spent_at: String,
    pub effective_at: String,
    pub local_date: String,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}

#[derive(db::FromRow, Serialize)]
pub struct DailyTotal {
    pub local_date: String,
    pub total: String,
}

#[derive(db::FromRow, Serialize)]
pub struct TransactionDetail {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub spent_at: String,
    pub effective_at: String,
    pub created_at: String,
    pub updated_at: String,
    pub version: String,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}

#[derive(db::FromRow, Serialize)]
pub struct TrashItem {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub effective_at: String,
    pub deleted_at: String,
    pub days_remaining: i32,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}
