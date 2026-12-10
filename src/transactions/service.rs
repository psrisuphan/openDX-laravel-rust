use laravel::abort;
use laravel::str::Uuid;
use laravel::validation::invalid;

use crate::categories;

use super::{
    amount,
    model::{DailyTotal, TransactionDetail, TransactionListItem, TrashItem},
    repository,
};

pub struct ValidatedTransaction {
    pub title: String,
    pub amount: String,
    pub category_id: Uuid,
    pub spent_at: String,
    pub note: Option<String>,
}

pub struct TransactionListPageData {
    pub timezone: String,
    pub transactions: Vec<TransactionListItem>,
    pub daily_totals: Vec<DailyTotal>,
}

pub async fn list_active(user_id: Uuid) -> laravel::Result<TransactionListPageData> {
    let timezone = repository::user_timezone(user_id).await?;
    let transactions = repository::list_active(user_id, &timezone).await?;
    let daily_totals = repository::daily_totals(user_id, &timezone).await?;
    Ok(TransactionListPageData {
        timezone,
        transactions,
        daily_totals,
    })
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
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) {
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
    let timezone = repository::user_timezone(user_id).await?;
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
    if !is_valid_iso_timestamp(spent_at) {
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

fn is_valid_iso_timestamp(value: &str) -> bool {
    // Accepts ISO-8601 UTC or offset timestamps like `2026-12-09T14:30:00Z` or `2026-12-09T21:30:00+07:00`
    let bytes = value.as_bytes();
    if bytes.len() < 20 {
        return false;
    }
    let date_ok = bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit)
        && (bytes[10] == b'T' || bytes[10] == b' ')
        && bytes[11..13].iter().all(u8::is_ascii_digit)
        && bytes[13] == b':'
        && bytes[14..16].iter().all(u8::is_ascii_digit)
        && bytes[16] == b':'
        && bytes[17..19].iter().all(u8::is_ascii_digit);
    if !date_ok {
        return false;
    }

    let month: u32 = value[5..7].parse().unwrap_or(0);
    let day: u32 = value[8..10].parse().unwrap_or(0);
    let hour: u32 = value[11..13].parse().unwrap_or(99);
    let minute: u32 = value[14..16].parse().unwrap_or(99);
    let second: u32 = value[17..19].parse().unwrap_or(99);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return false;
    }

    let rest = &value[19..];
    let rest = if let Some(after_dot) = rest.strip_prefix('.') {
        let digits = after_dot.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return false;
        }
        &after_dot[digits..]
    } else {
        rest
    };

    if rest == "Z" || rest == "z" {
        return true;
    }

    let rb = rest.as_bytes();
    rb.len() == 6
        && (rb[0] == b'+' || rb[0] == b'-')
        && rb[1..3].iter().all(u8::is_ascii_digit)
        && rb[3] == b':'
        && rb[4..6].iter().all(u8::is_ascii_digit)
}
