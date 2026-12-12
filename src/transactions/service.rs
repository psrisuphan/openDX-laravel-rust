use std::collections::HashMap;

use laravel::abort;
use laravel::db;
use laravel::http::UploadedFile;
use laravel::pagination::CursorPaginator;
use laravel::str::Uuid;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::reports::{
    self,
    model::PeriodTotals,
    period::{self, DateRange, PeriodFilters, PeriodQueryInput},
};
use crate::{attachments, categories};

use super::{
    amount,
    model::{TransactionDetail, TransactionListItem, TrashItem, ValidatedTransaction},
    repository,
    search::{self, SearchState, TagFilterState},
    tags, timestamp,
};

const VERSION_CONFLICT_MESSAGE: &str = "This transaction was modified elsewhere. Reload the page and try again.";
/// Maximum Unicode character length of a payment method (FR-VA-04, FR-PM-01).
pub const MAX_PAYMENT_METHOD_CHARS: usize = 50;

enum UpdateTxOutcome {
    Conflict,
    Updated { old_blob_key: Option<String> },
}

struct UploadedAttachment {
    blob_key: String,
    width: i32,
    height: i32,
}

pub struct TransactionWriteInput<'a> {
    pub title: &'a str,
    pub amount: &'a str,
    pub category_id: &'a str,
    pub spent_at: &'a str,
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
    let valid = validate(user_id, input, None).await?;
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

    let valid = validate(user_id, input, Some(existing.category_id)).await?;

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

/// Validates and trims an optional free-text payment method (FR-PM-01, FR-VA-04).
/// Shared with Phase 6 recurring rules. Blank input normalizes to `Ok(None)`.
pub fn validate_payment_method(raw: Option<&str>) -> Result<Option<String>, &'static str> {
    let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    if trimmed.chars().count() > MAX_PAYMENT_METHOD_CHARS {
        return Err("Enter a payment method up to 50 characters.");
    }
    Ok(Some(trimmed.to_owned()))
}

async fn validate(
    user_id: Uuid,
    input: &TransactionWriteInput<'_>,
    current_category_id: Option<Uuid>,
) -> laravel::Result<ValidatedTransaction> {
    let title = input.title.trim();
    let title_len = title.chars().count();
    if title_len == 0 {
        invalid!(title => "Enter a title.");
    }
    if title_len > 100 {
        invalid!(title => "Enter a title up to 100 characters.");
    }

    let amount = match amount::parse_canonical(input.amount) {
        Ok(canonical) => canonical,
        Err(message) => invalid!(amount => message),
    };

    let Ok(category_id) = Uuid::parse_str(input.category_id.trim()) else {
        invalid!(category_id => "Choose a valid category.");
    };

    let Some(category) = categories::repository::find(user_id, category_id).await? else {
        invalid!(category_id => "Choose a valid category.");
    };

    let keeping_existing_hidden = current_category_id == Some(category_id);
    if category.is_hidden && !keeping_existing_hidden {
        invalid!(category_id => "Choose an active category.");
    }

    let spent_at = input.spent_at.trim();
    if !timestamp::is_valid(spent_at) {
        invalid!(spent_at => "Enter a valid date and time.");
    }

    let note = input.note.map(str::trim).filter(|n| !n.is_empty());
    if let Some(note_text) = note
        && note_text.chars().count() > 1000
    {
        invalid!(note => "Enter a note up to 1,000 characters.");
    }

    let payment_method = match validate_payment_method(input.payment_method) {
        Ok(value) => value,
        Err(message) => invalid!(payment_method => message),
    };

    let tags = match tags::validate_tags(input.tags) {
        Ok(value) => value,
        Err(message) => invalid!(tags => message),
    };

    Ok(ValidatedTransaction {
        title: title.to_owned(),
        amount,
        category_id,
        spent_at: spent_at.to_owned(),
        note: note.map(ToOwned::to_owned),
        payment_method,
        tags,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_payment_method_bounds() {
        assert_eq!(validate_payment_method(None), Ok(None));
        assert_eq!(validate_payment_method(Some("")), Ok(None));
        assert_eq!(validate_payment_method(Some("   \t ")), Ok(None));
        assert_eq!(
            validate_payment_method(Some("  PromptPay  ")),
            Ok(Some("PromptPay".to_owned()))
        );

        let exact = "ก".repeat(MAX_PAYMENT_METHOD_CHARS);
        assert_eq!(validate_payment_method(Some(&exact)), Ok(Some(exact)));

        let too_long = "ก".repeat(MAX_PAYMENT_METHOD_CHARS + 1);
        assert!(validate_payment_method(Some(&too_long)).is_err());
    }
}
