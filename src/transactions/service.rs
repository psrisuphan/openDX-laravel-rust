use std::collections::HashMap;

use laravel::abort;
use laravel::db;
use laravel::http::UploadedFile;
use laravel::pagination::CursorPaginator;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::attachments;
use crate::reports::{
    self,
    model::PeriodTotals,
    period::{self, DateRange, PeriodFilters, PeriodQueryInput},
};

use super::{
    amount, fields,
    model::{
        PendingTransactionItem, TransactionDetail, TransactionDetailRow, TransactionListItem, TrashItem,
        ValidatedTransaction,
    },
    repository,
    search::{self, SearchState, TagFilterState},
    tags, timestamp,
};

const VERSION_CONFLICT_MESSAGE: &str = "This transaction was modified elsewhere. Reload the page and try again.";

enum UpdateTxOutcome {
    Conflict,
    Updated { old_blob_key: Option<String> },
}

struct UploadedAttachment {
    blob_key: String,
    width: i32,
    height: i32,
}

pub enum ConfirmOutcome {
    Confirmed,
    AlreadyPaid,
}

pub enum UnconfirmOutcome {
    Reverted,
    NotRevertible,
}

pub struct TransactionWriteInput<'a> {
    pub title: &'a str,
    pub amount: &'a str,
    pub category_id: &'a str,
    pub is_pending: bool,
    pub spent_at: Option<&'a str>,
    pub due_date: Option<&'a str>,
    pub note: Option<&'a str>,
    pub payment_method: Option<&'a str>,
    pub tags: &'a [String],
}

pub struct TransactionsListContext {
    pub timezone: String,
    pub range: DateRange,
    pub filters: PeriodFilters,
    pub filter_error: Option<String>,
    pub search_query: String,
    pub active_search: Option<String>,
    pub search_error: Option<String>,
    pub active_tag: Option<String>,
    pub tag_error: Option<String>,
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
    raw_tag: Option<&str>,
) -> laravel::Result<TransactionsListContext> {
    let timezone = user_timezone(user_id).await?;
    let resolved_period = period::resolve(period_input, &timezone)?;
    let search_query = raw_search.map(str::trim).unwrap_or_default().to_owned();

    let (active_search, search_error) = match search::parse(raw_search) {
        SearchState::Empty => (None, None),
        SearchState::Active(term) => (Some(term), None),
        SearchState::Invalid(message) => (None, Some(message.to_owned())),
    };

    let (active_tag, tag_error) = match search::parse_tag_filter(raw_tag) {
        TagFilterState::Empty => (None, None),
        TagFilterState::Active(tag) => (Some(tag), None),
        TagFilterState::Invalid(message) => (None, Some(message.to_owned())),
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
        active_tag,
        tag_error,
    })
}

pub async fn list_page(
    user_id: Uuid,
    timezone: &str,
    range: &DateRange,
    active_search: Option<&str>,
    active_tag: Option<&str>,
) -> laravel::Result<CursorPaginator<TransactionListItem>> {
    let page = match active_search {
        Some(term) => repository::list_page_search(user_id, timezone, term, active_tag).await?,
        None => repository::list_page_in_range(user_id, timezone, range, active_tag).await?,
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
        repository::daily_totals_for_days(user_id, timezone, &day_windows, active_search, active_tag)
            .await?
            .into_iter()
            .map(|entry| (entry.local_date, entry.total))
            .collect();

    Ok(page.map(|row| row.into_list_item(&daily_totals)))
}

pub async fn list_pending(
    user_id: Uuid,
    timezone: &str,
    range: &DateRange,
    active_search: Option<&str>,
    active_tag: Option<&str>,
) -> laravel::Result<Vec<PendingTransactionItem>> {
    match active_search {
        Some(term) => repository::list_pending_search(user_id, timezone, term, active_tag).await,
        None => repository::list_pending_in_range(user_id, timezone, range, active_tag).await,
    }
}

pub async fn list_totals(
    user_id: Uuid,
    range: &DateRange,
    active_search: Option<&str>,
    active_tag: Option<&str>,
) -> laravel::Result<PeriodTotals> {
    match active_search {
        Some(term) => reports::service::search_totals(user_id, term, active_tag).await,
        None => reports::service::period_totals(user_id, range, active_tag).await,
    }
}

pub async fn find_active(user_id: Uuid, id: Uuid) -> laravel::Result<TransactionDetail> {
    let Some(item) = repository::find_active(user_id, id).await? else {
        abort!(404);
    };
    let attachment = match attachments::repository::find_for_transaction(user_id, id).await? {
        Some(row) => Some(attachments::service::build_view(row).await?),
        None => None,
    };
    Ok(item.into_detail(attachment))
}

/// Writes the attachment row inside the caller's DB transaction. A missing row (the transaction is
/// no longer active or owned by the user) is an error, so the caller rolls back and deletes the
/// uploaded object instead of saving the transaction without its receipt.
async fn save_attachment_row(
    user_id: Uuid,
    transaction_id: Uuid,
    uploaded: &UploadedAttachment,
) -> laravel::Result<()> {
    let written = attachments::repository::upsert(
        user_id,
        transaction_id,
        &uploaded.blob_key,
        uploaded.width,
        uploaded.height,
    )
    .await?;
    if written.is_none() {
        return Err(laravel::Error::msg(
            "attachment row was not written for an active transaction",
        ));
    }
    Ok(())
}

pub async fn create(
    user_id: Uuid,
    input: &TransactionWriteInput<'_>,
    attachment: Option<&UploadedFile>,
) -> laravel::Result<Uuid> {
    let timezone = user_timezone(user_id).await?;
    let valid = validate(user_id, input, &timezone, None).await?;
    let validated_image = match attachment {
        Some(file) => Some(attachments::service::validate_upload(file).await?),
        None => None,
    };

    let uploaded = match validated_image {
        Some(image) => {
            let blob_key = attachments::storage::new_blob_key(user_id);
            attachments::storage::put_jpeg(&blob_key, image.bytes).await?;
            Some(UploadedAttachment {
                blob_key,
                width: image.width,
                height: image.height,
            })
        }
        None => None,
    };

    let result = db::transaction(async |_tx| {
        let tx_id = repository::create(user_id, &valid).await?;

        if let Some(ref uploaded) = uploaded {
            save_attachment_row(user_id, tx_id, uploaded).await?;
        }

        Ok(tx_id)
    })
    .await;

    if let Err(error) = result {
        if let Some(uploaded) = uploaded {
            attachments::storage::delete_best_effort(&uploaded.blob_key).await;
        }
        return Err(error);
    }

    result
}

pub async fn update(
    user_id: Uuid,
    id: Uuid,
    version: &str,
    input: &TransactionWriteInput<'_>,
    attachment: Option<&UploadedFile>,
    remove_attachment: bool,
) -> laravel::Result<()> {
    let Some(existing) = repository::find_active(user_id, id).await? else {
        abort!(404);
    };

    let version = version.trim();
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) || version.parse::<u32>().is_err() {
        invalid!(version => VERSION_CONFLICT_MESSAGE);
    }

    let timezone = user_timezone(user_id).await?;
    let valid = validate(user_id, input, &timezone, Some(&existing)).await?;

    let validated_image = match attachment {
        Some(file) => Some(attachments::service::validate_upload(file).await?),
        None => None,
    };

    // Short-circuit obvious stale tabs before uploading a new object to storage.
    if existing.version != version {
        invalid!(version => VERSION_CONFLICT_MESSAGE);
    }

    let uploaded = match validated_image {
        Some(image) => {
            let blob_key = attachments::storage::new_blob_key(user_id);
            attachments::storage::put_jpeg(&blob_key, image.bytes).await?;
            Some(UploadedAttachment {
                blob_key,
                width: image.width,
                height: image.height,
            })
        }
        None => None,
    };

    let outcome = db::transaction(async |_tx| {
        let updated = repository::update_with_version(user_id, id, version, &valid).await?;

        if updated == 0 {
            return Ok(UpdateTxOutcome::Conflict);
        }

        // The UPDATE above holds the row lock on `transactions(id)`, serializing attachment writes.
        // A newly uploaded image always takes precedence over `remove_attachment`.
        let old_blob_key = if let Some(ref uploaded) = uploaded {
            let old_key = attachments::repository::find_blob_key(user_id, id).await?;
            save_attachment_row(user_id, id, uploaded).await?;
            old_key
        } else if remove_attachment {
            attachments::repository::delete_for_transaction(user_id, id).await?
        } else {
            None
        };

        Ok(UpdateTxOutcome::Updated { old_blob_key })
    })
    .await;

    match outcome {
        Ok(UpdateTxOutcome::Updated { old_blob_key }) => {
            if let Some(old_key) = old_blob_key {
                attachments::storage::delete_best_effort(&old_key).await;
            }
            Ok(())
        }
        Ok(UpdateTxOutcome::Conflict) => {
            if let Some(uploaded) = uploaded {
                attachments::storage::delete_best_effort(&uploaded.blob_key).await;
            }
            if repository::find_active(user_id, id).await?.is_none() {
                abort!(404);
            }
            invalid!(version => VERSION_CONFLICT_MESSAGE);
        }
        Err(error) => {
            if let Some(uploaded) = uploaded {
                attachments::storage::delete_best_effort(&uploaded.blob_key).await;
            }
            Err(error)
        }
    }
}

pub async fn confirm_payment(user_id: Uuid, id: Uuid) -> laravel::Result<ConfirmOutcome> {
    if repository::confirm_payment(user_id, id).await? > 0 {
        return Ok(ConfirmOutcome::Confirmed);
    }
    if repository::find_active(user_id, id).await?.is_none() {
        abort!(404);
    }
    Ok(ConfirmOutcome::AlreadyPaid)
}

pub async fn unconfirm_payment(user_id: Uuid, id: Uuid) -> laravel::Result<UnconfirmOutcome> {
    if repository::unconfirm_payment(user_id, id).await? > 0 {
        return Ok(UnconfirmOutcome::Reverted);
    }
    if repository::find_active(user_id, id).await?.is_none() {
        abort!(404);
    }
    Ok(UnconfirmOutcome::NotRevertible)
}

pub async fn soft_delete(user_id: Uuid, id: Uuid) -> laravel::Result<()> {
    if repository::soft_delete(user_id, id).await? == 0 {
        abort!(404);
    }
    Ok(())
}

/// Hard-deletes expired (>7 day) trash items and removes their storage objects best-effort
/// (FR-TX-07, FR-AT-06, BR-06).
pub async fn purge_expired_trash(user_id: Uuid) -> laravel::Result<()> {
    let blob_keys = repository::purge_expired_trash_returning_blob_keys(user_id).await?;
    attachments::storage::delete_many_best_effort(&blob_keys).await;
    Ok(())
}

pub async fn list_trash(user_id: Uuid) -> laravel::Result<(String, Vec<TrashItem>)> {
    purge_expired_trash(user_id).await?;
    let timezone = user_timezone(user_id).await?;
    let items = repository::list_trash(user_id).await?;
    Ok((timezone, items))
}

pub async fn restore_from_trash(user_id: Uuid, id: Uuid) -> laravel::Result<()> {
    purge_expired_trash(user_id).await?;
    if repository::restore(user_id, id).await? == 0 {
        abort!(404);
    }
    Ok(())
}

pub async fn hard_delete_from_trash(user_id: Uuid, id: Uuid) -> laravel::Result<()> {
    purge_expired_trash(user_id).await?;
    let Some(blob_key) = repository::hard_delete_one_returning_blob_key(user_id, id).await? else {
        abort!(404);
    };
    if let Some(key) = blob_key {
        attachments::storage::delete_best_effort(&key).await;
    }
    Ok(())
}

pub async fn empty_trash(user_id: Uuid) -> laravel::Result<()> {
    let blob_keys = repository::empty_trash_returning_blob_keys(user_id).await?;
    attachments::storage::delete_many_best_effort(&blob_keys).await;
    Ok(())
}

async fn validate(
    user_id: Uuid,
    input: &TransactionWriteInput<'_>,
    timezone: &str,
    existing: Option<&TransactionDetailRow>,
) -> laravel::Result<ValidatedTransaction> {
    let title = match fields::validate_title(input.title) {
        Ok(value) => value,
        Err(message) => invalid!(title => message),
    };

    let amount = match amount::parse_canonical(input.amount) {
        Ok(canonical) => canonical,
        Err(message) => invalid!(amount => message),
    };

    let current_category_id = existing.map(|row| row.category_id);
    let category_id = match fields::validate_category(user_id, input.category_id, current_category_id).await? {
        Ok(id) => id,
        Err(message) => invalid!(category_id => message),
    };

    let (spent_at, due_at) = resolve_schedule_fields(input, timezone, existing)?;

    let note = match fields::validate_note(input.note) {
        Ok(value) => value,
        Err(message) => invalid!(note => message),
    };

    let payment_method = match tags::validate_payment_method(input.payment_method) {
        Ok(value) => value,
        Err(message) => invalid!(payment_method => message),
    };

    let tags = match tags::validate_tags(input.tags) {
        Ok(value) => value,
        Err(message) => invalid!(tags => message),
    };

    Ok(ValidatedTransaction {
        title,
        amount,
        category_id,
        spent_at,
        due_at,
        note,
        payment_method,
        tags,
    })
}

fn resolve_schedule_fields(
    input: &TransactionWriteInput<'_>,
    timezone: &str,
    existing: Option<&TransactionDetailRow>,
) -> laravel::Result<(Option<String>, Option<Timestamp>)> {
    let tz = period::resolve_timezone(timezone);
    let is_pending_target = match existing {
        Some(row) => row.is_pending,
        None => input.is_pending,
    };

    if is_pending_target {
        let raw_due = input.due_date.map(str::trim).unwrap_or_default();
        let Some(due_date) = timestamp::parse_calendar_date(raw_due) else {
            invalid!(due_date => "Enter a valid due date.");
        };
        let today = timestamp::today_in_timezone(&tz);
        if due_date < today {
            invalid!(due_date => "Due date must be today or in the future.");
        }
        let due_at = timestamp::local_end_of_day_utc(due_date, &tz)?;
        return Ok((None, Some(due_at)));
    }

    let existing_due_at = existing
        .and_then(|row| row.due_at.as_deref())
        .and_then(|iso| iso.parse::<Timestamp>().ok());

    let raw_spent = input.spent_at.map(str::trim).filter(|value| !value.is_empty());

    // Editing an auto-paid item (`spent_at IS NULL AND due_at <= now()`): keep `spent_at = NULL`
    // unless the user changed the date/time so the item remains visible in notifications (BR-12).
    if let Some(row) = existing
        && row.is_auto_paid
    {
        let unchanged = match (raw_spent, row.due_at.as_deref()) {
            (None, _) => true,
            (Some(submitted), Some(due_iso)) => timestamp::same_instant(submitted, due_iso),
            (Some(_), None) => false,
        };
        if unchanged {
            return Ok((None, existing_due_at));
        }
    }

    let Some(spent_at) = raw_spent else {
        invalid!(spent_at => "Enter a valid date and time.");
    };
    if !timestamp::is_valid(spent_at) {
        invalid!(spent_at => "Enter a valid date and time.");
    }

    Ok((Some(spent_at.to_owned()), existing_due_at))
}
