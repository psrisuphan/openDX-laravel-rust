use laravel::{db, str::Uuid};
use serde::Serialize;

/// Paid and pending totals for a date range or search filter (FR-RP-02, FR-RP-03).
#[derive(Clone, Debug, db::FromRow, Serialize)]
pub struct PeriodTotals {
    pub paid_total: String,
    pub paid_count: i64,
    pub pending_total: String,
    pub pending_count: i64,
}

/// Paid spending grouped by category for the SCR-04 pie chart (FR-RP-04, FR-CA-06).
#[derive(Clone, Debug, db::FromRow, Serialize)]
pub struct CategoryBreakdownItem {
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
    pub total: String,
    pub transaction_count: i64,
}
