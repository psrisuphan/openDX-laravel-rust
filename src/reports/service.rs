use laravel::str::Uuid;

use super::model::PeriodTotals;
use super::period::DateRange;
use super::repository;

pub async fn period_totals(user_id: Uuid, range: &DateRange) -> laravel::Result<PeriodTotals> {
    repository::period_totals(user_id, range).await
}

pub async fn search_totals(user_id: Uuid, term: &str) -> laravel::Result<PeriodTotals> {
    repository::search_paid_totals(user_id, term).await
}
