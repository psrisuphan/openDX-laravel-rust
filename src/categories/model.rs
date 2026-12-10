use laravel::{db, str::Uuid};
use serde::Serialize;

#[derive(db::FromRow, Serialize)]
pub struct Category {
    pub id: Uuid,
    pub key: Option<String>,
    pub name: Option<String>,
    pub icon: String,
    pub color: String,
    pub is_hidden: bool,
}
