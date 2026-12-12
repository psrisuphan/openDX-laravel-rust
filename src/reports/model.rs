use laravel::db;
use serde::Serialize;

/// Paid and pending totals for a date range or search filter (FR-RP-02, FR-RP-03).
#[derive(Clone, Debug, db::FromRow, Serialize)]
pub struct PeriodTotals {
    pub paid_total: String,
    pub paid_count: i64,
    pub pending_total: String,
    pub pending_count: i64,
}
