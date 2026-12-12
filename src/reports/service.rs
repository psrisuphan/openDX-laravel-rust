use laravel::str::Uuid;

use crate::transactions::repository as transactions_repository;

use super::model::{CategoryBreakdownItem, PeriodTotals};
use super::period::{self, DateRange, PeriodFilters, PeriodQueryInput};
use super::repository;

pub struct SummaryContext {
    pub timezone: String,
    pub range: DateRange,
    pub filters: PeriodFilters,
    pub filter_error: Option<String>,
    pub totals: PeriodTotals,
}

pub async fn load_summary(user_id: Uuid, input: PeriodQueryInput<'_>) -> laravel::Result<SummaryContext> {
    let raw_timezone = transactions_repository::user_timezone(user_id).await?;
    let timezone = period::normalize_timezone(&raw_timezone).to_owned();
    let resolved = period::resolve(input, &timezone)?;
    let totals = repository::period_totals(user_id, &resolved.range).await?;

    Ok(SummaryContext {
        timezone,
        range: resolved.range,
        filters: resolved.filters,
        filter_error: resolved.error,
        totals,
    })
}

pub async fn period_totals(user_id: Uuid, range: &DateRange) -> laravel::Result<PeriodTotals> {
    repository::period_totals(user_id, range).await
}

pub async fn search_totals(user_id: Uuid, term: &str) -> laravel::Result<PeriodTotals> {
    repository::search_paid_totals(user_id, term).await
}

pub async fn category_breakdown(user_id: Uuid, range: &DateRange) -> laravel::Result<Vec<CategoryBreakdownItem>> {
    repository::category_breakdown(user_id, range).await
}
