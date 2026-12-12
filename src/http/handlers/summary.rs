use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::model::User;
use crate::recurring;
use crate::reports::{period::PeriodQueryInput, service};

#[laravel::query]
pub struct SummaryQuery {
    period: Option<String>,
    date: Option<String>,
    from: Option<String>,
    to: Option<String>,
}

/// SCR-04 Summary page: sends Paid & Pending totals immediately and loads pie breakdown via `inertia::defer`.
pub async fn show(user: Authenticated<User>, Query(query): Query<SummaryQuery>) -> laravel::Result<Page> {
    recurring::service::generate_due_occurrences(user.id).await?;
    let ctx = service::load_summary(
        user.id,
        PeriodQueryInput {
            period: query.period.as_deref(),
            date: query.date.as_deref(),
            from: query.from.as_deref(),
            to: query.to.as_deref(),
        },
    )
    .await?;

    let user_id = user.id;
    let range = ctx.range;

    Ok(inertia::render(
        "Summary",
        props! {
            timezone => ctx.timezone,
            filters => ctx.filters,
            filterError => ctx.filter_error,
            totals => ctx.totals,
            categoryBreakdown => inertia::defer(move || async move {
                service::category_breakdown(user_id, &range).await
            }),
        },
    ))
}
