use std::collections::HashMap;

use laravel::abort;
use laravel::pagination::CursorPaginator;
use laravel::str::Uuid;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::categories;
use crate::reports::{
    self,
    model::PeriodTotals,
    period::{self, DateRange, PeriodFilters, PeriodQueryInput},
};

use super::{
    amount,
    model::{TransactionDetail, TransactionListItem, TrashItem},
    repository,
    search::{self, SearchState},
    timestamp,
};

pub struct ValidatedTransaction {
    pub title: String,
    pub amount: String,
    pub category_id: Uuid,
    pub spent_at: String,
    pub note: Option<String>,
}

pub struct TransactionsListContext {
    pub timezone: String,
    pub range: DateRange,
    pub filters: PeriodFilters,
    pub filter_error: Option<String>,
    pub search_query: String,
    pub active_search: Option<String>,
    pub search_error: Option<String>,
}

/// The user's IANA timezone for every date-rendering page. `users.timezone` is shared with the
/// ASP.NET Core edition and has no validity constraint, so an unknown zone falls back to the default
/// here; otherwise the client's `Intl.DateTimeFormat` throws `RangeError` and the page fails.
pub async fn user_timezone(user_id: Uuid) -> laravel::Result<String> {
    let stored = repository::user_timezone(user_id).await?;
    Ok(period::normalize_timezone(&stored).to_owned())
}

pub async fn resolve_list_context(
    user_id: Uuid,
    period_input: PeriodQueryInput<'_>,
    raw_search: Option<&str>,
) -> laravel::Result<TransactionsListContext> {
    let timezone = user_timezone(user_id).await?;
    let resolved_period = period::resolve(period_input, &timezone)?;
    let search_query = raw_search.map(str::trim).unwrap_or_default().to_owned();

    let (active_search, search_error) = match search::parse(raw_search) {
        SearchState::Empty => (None, None),
        SearchState::Active(term) => (Some(term), None),
        SearchState::Invalid(message) => (None, Some(message.to_owned())),
    };

    // FR-RP-09: active search ignores the date filter, so hide period errors while searching.
    let filter_error = if active_search.is_some() {
        None
    } else {
        resolved_period.error
    };

    Ok(TransactionsListContext {
        timezone,
        range: resolved_period.range,
        filters: resolved_period.filters,
        filter_error,
        search_query,
        active_search,
        search_error,
    })
}

pub async fn list_page(
    user_id: Uuid,
    timezone: &str,
    range: &DateRange,
    active_search: Option<&str>,
) -> laravel::Result<CursorPaginator<TransactionListItem>> {
    let page = match active_search {
        Some(term) => repository::list_page_search(user_id, timezone, term).await?,
        None => repository::list_page_in_range(user_id, timezone, range).await?,
    };

    if page.items().is_empty() {
        let empty = HashMap::new();
        return Ok(page.map(|row| row.into_list_item(&empty)));
    }

    // Totals cover only the local days on this page. Dates come straight from PostgreSQL `to_char`, so
    // they are parsed without the 1900–2200 query-parameter clamp: any stored year still gets its total.
    let tz = period::resolve_timezone(timezone);
    let mut page_days: Vec<Date> = page
        .items()
        .iter()
        .filter_map(|row| row.local_date.parse::<Date>().ok())
        .collect();
    page_days.dedup();
    let day_windows: Vec<_> = page_days
        .into_iter()
        .filter_map(|day| period::date_window_utc(day, day, &tz).ok())
        .collect();
    if day_windows.is_empty() {
        return Ok(page.map(|row| row.into_list_item(&HashMap::new())));
    }

    let daily_totals: HashMap<String, String> =
        repository::daily_totals_for_days(user_id, timezone, &day_windows, active_search)
            .await?
            .into_iter()
            .map(|entry| (entry.local_date, entry.total))
            .collect();

    Ok(page.map(|row| row.into_list_item(&daily_totals)))
}

pub async fn list_totals(
    user_id: Uuid,
    range: &DateRange,
    active_search: Option<&str>,
) -> laravel::Result<PeriodTotals> {
    match active_search {
        Some(term) => reports::service::search_totals(user_id, term).await,
        None => reports::service::period_totals(user_id, range).await,
    }
}

pub async fn find_active(user_id: Uuid, id: Uuid) -> laravel::Result<TransactionDetail> {
    let Some(item) = repository::find_active(user_id, id).await? else {
        abort!(404);
    };
    Ok(item)
}

pub async fn create(
    user_id: Uuid,
    title: &str,
    raw_amount: &str,
    raw_category_id: &str,
    spent_at: &str,
    note: Option<&str>,
) -> laravel::Result<Uuid> {
    let valid = validate(user_id, title, raw_amount, raw_category_id, spent_at, note, None).await?;
    repository::create(
        user_id,
        valid.category_id,
        &valid.title,
        &valid.amount,
        valid.note.as_deref(),
        &valid.spent_at,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn update(
    user_id: Uuid,
    id: Uuid,
    version: &str,
    title: &str,
    raw_amount: &str,
    raw_category_id: &str,
    spent_at: &str,
    note: Option<&str>,
) -> laravel::Result<()> {
    let Some(existing) = repository::find_active(user_id, id).await? else {
        abort!(404);
    };

    let version = version.trim();
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) || version.parse::<u32>().is_err() {
        invalid!(version => "This transaction was modified elsewhere. Reload the page and try again.");
    }

    let valid = validate(
        user_id,
        title,
        raw_amount,
        raw_category_id,
        spent_at,
        note,
        Some(existing.category_id),
    )
    .await?;

    let updated = repository::update_with_version(
        user_id,
        id,
        version,
        valid.category_id,
        &valid.title,
        &valid.amount,
        valid.note.as_deref(),
        &valid.spent_at,
    )
    .await?;

    if updated == 0 {
        if repository::find_active(user_id, id).await?.is_none() {
            abort!(404);
        }
        invalid!(version => "This transaction was modified elsewhere. Reload the page and try again.");
    }

    Ok(())
}

pub async fn soft_delete(user_id: Uuid, id: Uuid) -> laravel::Result<()> {
    if repository::soft_delete(user_id, id).await? == 0 {
        abort!(404);
    }
    Ok(())
}

pub async fn list_trash(user_id: Uuid) -> laravel::Result<(String, Vec<TrashItem>)> {
    repository::purge_expired_trash(user_id).await?;
    let timezone = user_timezone(user_id).await?;
    let items = repository::list_trash(user_id).await?;
    Ok((timezone, items))
}

pub async fn restore_from_trash(user_id: Uuid, id: Uuid) -> laravel::Result<()> {
    repository::purge_expired_trash(user_id).await?;
    if repository::restore(user_id, id).await? == 0 {
        abort!(404);
    }
    Ok(())
}

pub async fn hard_delete_from_trash(user_id: Uuid, id: Uuid) -> laravel::Result<()> {
    repository::purge_expired_trash(user_id).await?;
    if repository::hard_delete_one(user_id, id).await? == 0 {
        abort!(404);
    }
    Ok(())
}

pub async fn empty_trash(user_id: Uuid) -> laravel::Result<()> {
    repository::empty_trash(user_id).await?;
    Ok(())
}

async fn validate(
    user_id: Uuid,
    raw_title: &str,
    raw_amount: &str,
    raw_category_id: &str,
    raw_spent_at: &str,
    raw_note: Option<&str>,
    current_category_id: Option<Uuid>,
) -> laravel::Result<ValidatedTransaction> {
    let title = raw_title.trim();
    let title_len = title.chars().count();
    if title_len == 0 {
        invalid!(title => "Enter a title.");
    }
    if title_len > 100 {
        invalid!(title => "Enter a title up to 100 characters.");
    }

    let amount = match amount::parse_canonical(raw_amount) {
        Ok(canonical) => canonical,
        Err(message) => invalid!(amount => message),
    };

    let Ok(category_id) = Uuid::parse_str(raw_category_id.trim()) else {
        invalid!(category_id => "Choose a valid category.");
    };

    let Some(category) = categories::repository::find(user_id, category_id).await? else {
        invalid!(category_id => "Choose a valid category.");
    };

    let keeping_existing_hidden = current_category_id == Some(category_id);
    if category.is_hidden && !keeping_existing_hidden {
        invalid!(category_id => "Choose an active category.");
    }

    let spent_at = raw_spent_at.trim();
    if !timestamp::is_valid(spent_at) {
        invalid!(spent_at => "Enter a valid date and time.");
    }

    let note = raw_note.map(str::trim).filter(|n| !n.is_empty());
    if let Some(note_text) = note
        && note_text.chars().count() > 1000
    {
        invalid!(note => "Enter a note up to 1,000 characters.");
    }

    Ok(ValidatedTransaction {
        title: title.to_owned(),
        amount,
        category_id,
        spent_at: spent_at.to_owned(),
        note: note.map(ToOwned::to_owned),
    })
}
