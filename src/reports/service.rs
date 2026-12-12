use laravel::str::Uuid;

use crate::transactions::service as transactions_service;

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
    let timezone = transactions_service::user_timezone(user_id).await?;
    let resolved = period::resolve(input, &timezone)?;
    // FR-TG-03: tags are not used in proportional summary / SCR-04 totals.
    let totals = repository::period_totals(user_id, &resolved.range, None).await?;

    Ok(SummaryContext {
        timezone,
        range: resolved.range,
        filters: resolved.filters,
        filter_error: resolved.error,
        totals,
    })
}

pub async fn period_totals(
    user_id: Uuid,
    range: &DateRange,
    active_tag: Option<&str>,
) -> laravel::Result<PeriodTotals> {
    repository::period_totals(user_id, range, active_tag).await
}

pub async fn search_totals(user_id: Uuid, term: &str, active_tag: Option<&str>) -> laravel::Result<PeriodTotals> {
    repository::search_paid_totals(user_id, term, active_tag).await
}

pub async fn category_breakdown(user_id: Uuid, range: &DateRange) -> laravel::Result<Vec<CategoryBreakdownItem>> {
    repository::category_breakdown(user_id, range).await
}
