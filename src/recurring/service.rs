use laravel::abort;
use laravel::db;
use laravel::str::Uuid;
use laravel::time::{civil::Date, tz::TimeZone};
use laravel::validation::invalid;

use crate::attachments;
use crate::reports::period;
use crate::transactions::{amount, fields, service as tx_service, tags, timestamp};

use super::model::{RecurringRuleItem, RecurringRuleLockRow, RecurringRuleWriteInput, ValidatedRecurringRule};
use super::repository;
use super::schedule::{self, FrequencyUnit, MAX_FREQUENCY_INTERVAL};

const VERSION_CONFLICT_MESSAGE: &str = "This recurring rule was modified elsewhere. Reload the page and try again.";

enum UpdateRuleOutcome {
    NotFound,
    Conflict,
    Updated { deleted_blob_keys: Vec<String> },
}

pub async fn list(user_id: Uuid) -> laravel::Result<Vec<RecurringRuleItem>> {
    repository::list(user_id).await
}

pub async fn find(user_id: Uuid, id: Uuid) -> laravel::Result<RecurringRuleItem> {
    let Some(rule) = repository::find(user_id, id).await? else {
        abort!(404);
    };
    Ok(rule)
}

/// Lazily generates missing pending occurrences up to `today + 3 months` for all due rules of `user_id` (BR-05, BR-06).
pub async fn generate_due_occurrences(user_id: Uuid) -> laravel::Result<()> {
    let timezone = tx_service::user_timezone(user_id).await?;
    let tz = period::resolve_timezone(&timezone);
    let today = timestamp::today_in_timezone(&tz);
    let Some(horizon) = schedule::horizon_for(today) else {
        return Ok(());
    };

    let rule_ids = repository::list_rule_ids_needing_generation(user_id, horizon).await?;
    if rule_ids.is_empty() {
        return Ok(());
    }

    for rule_id in rule_ids {
        let tz_for_rule = tz.clone();
        db::transaction(async |_tx| {
            let Some(locked) = repository::lock_rule(user_id, rule_id).await? else {
                return Ok(());
            };
            generate_for_locked_rule(&locked, horizon, &tz_for_rule).await
        })
        .await?;
    }

    Ok(())
}

pub async fn create(user_id: Uuid, input: &RecurringRuleWriteInput<'_>) -> laravel::Result<Uuid> {
    let valid = validate(user_id, input, None).await?;
    let timezone = tx_service::user_timezone(user_id).await?;
    let tz = period::resolve_timezone(&timezone);
    let today = timestamp::today_in_timezone(&tz);

    // FR-RE-09: never generate past occurrences before the rule creation date.
    let initial_watermark = if valid.start_date < today {
        today.yesterday().ok()
    } else {
        None
    };

    let horizon = schedule::horizon_for(today);

    db::transaction(async |_tx| {
        let rule_id = repository::create_rule(user_id, &valid, initial_watermark).await?;
        if let Some(horizon) = horizon
            && let Some(locked) = repository::lock_rule(user_id, rule_id).await?
        {
            generate_for_locked_rule(&locked, horizon, &tz).await?;
        }
        Ok(rule_id)
    })
    .await
}

pub async fn update(
    user_id: Uuid,
    id: Uuid,
    version: &str,
    input: &RecurringRuleWriteInput<'_>,
) -> laravel::Result<()> {
    let Some(existing) = repository::find(user_id, id).await? else {
        abort!(404);
    };

    let version = version.trim();
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) || version.parse::<u32>().is_err() {
        invalid!(version => VERSION_CONFLICT_MESSAGE);
    }

    // BR-08: hidden category remains selectable if the rule already uses it.
    let valid = validate(user_id, input, Some(existing.category_id)).await?;

    if existing.version != version {
        invalid!(version => VERSION_CONFLICT_MESSAGE);
    }

    let timezone = tx_service::user_timezone(user_id).await?;
    let tz = period::resolve_timezone(&timezone);
    let today = timestamp::today_in_timezone(&tz);
    let horizon = schedule::horizon_for(today);

    let outcome = db::transaction(async |_tx| {
        let Some(locked_old) = repository::lock_rule(user_id, id).await? else {
            return Ok(UpdateRuleOutcome::NotFound);
        };
        if locked_old.version != version {
            return Ok(UpdateRuleOutcome::Conflict);
        }

        // Step 0 (plan §3.C): catch up any missed occurrences up to `min(today, old end_date)` with
        // the OLD rule values before resetting `generated_until = today` (without mutating `recurring_rules`
        // so `xmin` stays equal to `version`).
        insert_missing_occurrences(&locked_old, locked_old.generated_until, today, &tz).await?;

        // Step 1: update rule fields and reset watermark to `today` under `xmin` guard (NFR-09).
        let updated = repository::update_rule_with_version(user_id, id, version, &valid, today).await?;
        if updated == 0 {
            return Ok(UpdateRuleOutcome::Conflict);
        }

        // Step 2 (BR-09): delete future unconfirmed pending occurrences (including Trash) and collect attachment keys.
        let deleted_blob_keys = repository::delete_future_pending_occurrences(user_id, id, today).await?;

        // Step 3: regenerate future occurrences (`occurrence_date > today`) with the NEW rule values.
        if let Some(horizon) = horizon
            && let Some(locked_new) = repository::lock_rule(user_id, id).await?
        {
            generate_for_locked_rule(&locked_new, horizon, &tz).await?;
        }

        Ok(UpdateRuleOutcome::Updated { deleted_blob_keys })
    })
    .await?;

    match outcome {
        UpdateRuleOutcome::NotFound => abort!(404),
        UpdateRuleOutcome::Conflict => invalid!(version => VERSION_CONFLICT_MESSAGE),
        UpdateRuleOutcome::Updated { deleted_blob_keys } => {
            attachments::storage::delete_many_best_effort(&deleted_blob_keys).await;
            Ok(())
        }
    }
}

/// Hard-deletes a recurring rule immediately without Trash (FR-TR-04), deleting all pending
/// occurrences (plus their storage attachments) while keeping Paid occurrences intact (FR-RE-06).
pub async fn delete(user_id: Uuid, id: Uuid) -> laravel::Result<()> {
    let deleted_blob_keys = db::transaction(async |_tx| {
        if repository::lock_rule(user_id, id).await?.is_none() {
            return Ok(None);
        }
        let blob_keys = repository::delete_all_pending_occurrences(user_id, id).await?;
        repository::detach_remaining_occurrences(user_id, id).await?;
        repository::delete_rule(user_id, id).await?;
        Ok(Some(blob_keys))
    })
    .await?;

    let Some(blob_keys) = deleted_blob_keys else {
        abort!(404);
    };

    attachments::storage::delete_many_best_effort(&blob_keys).await;
    Ok(())
}

async fn generate_for_locked_rule(rule: &RecurringRuleLockRow, horizon: Date, tz: &TimeZone) -> laravel::Result<()> {
    let effective_upper = match rule.end_date {
        Some(end) => horizon.min(end),
        None => horizon,
    };

    if rule.start_date > effective_upper {
        return Ok(());
    }
    if rule.generated_until.is_some_and(|w| w >= effective_upper) {
        return Ok(());
    }

    insert_missing_occurrences(rule, rule.generated_until, effective_upper, tz).await?;
    repository::advance_generated_until(rule.user_id, rule.id, effective_upper).await
}

async fn insert_missing_occurrences(
    rule: &RecurringRuleLockRow,
    after_exclusive: Option<Date>,
    horizon_inclusive: Date,
    tz: &TimeZone,
) -> laravel::Result<()> {
    let Some(unit) = FrequencyUnit::parse(&rule.frequency_unit) else {
        return Ok(());
    };

    let dates = schedule::occurrences_in_window(
        rule.start_date,
        unit,
        rule.frequency_interval,
        after_exclusive,
        horizon_inclusive,
        rule.end_date,
    );

    for occurrence_date in dates {
        let due_at = timestamp::local_end_of_day_utc(occurrence_date, tz)?;
        repository::insert_occurrence_if_missing(rule, occurrence_date, due_at).await?;
    }

    Ok(())
}

async fn validate(
    user_id: Uuid,
    input: &RecurringRuleWriteInput<'_>,
    current_category_id: Option<Uuid>,
) -> laravel::Result<ValidatedRecurringRule> {
    let title = match fields::validate_title(input.title) {
        Ok(value) => value,
        Err(message) => invalid!(title => message),
    };

    let amount = match amount::parse_canonical(input.amount) {
        Ok(canonical) => canonical,
        Err(message) => invalid!(amount => message),
    };

    let category_id = match fields::validate_category(user_id, input.category_id, current_category_id).await? {
        Ok(id) => id,
        Err(message) => invalid!(category_id => message),
    };

    let Some(frequency_unit) = FrequencyUnit::parse(input.frequency_unit) else {
        invalid!(frequency_unit => "Choose a valid frequency unit.");
    };

    let interval_raw = input.frequency_interval.trim();
    let Ok(frequency_interval) = interval_raw.parse::<i32>() else {
        invalid!(frequency_interval => "Enter a whole number between 1 and 1,000.");
    };
    if !(1..=MAX_FREQUENCY_INTERVAL).contains(&frequency_interval) {
        invalid!(frequency_interval => "Enter a whole number between 1 and 1,000.");
    }

    let Some(start_date) = timestamp::parse_calendar_date(input.start_date) else {
        invalid!(start_date => "Enter a valid start date.");
    };

    let end_date = match input.end_date.map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw_end) => {
            let Some(parsed) = timestamp::parse_calendar_date(raw_end) else {
                invalid!(end_date => "Enter a valid end date.");
            };
            if parsed < start_date {
                invalid!(end_date => "End date must be on or after the start date.");
            }
            Some(parsed)
        }
        None => None,
    };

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

    Ok(ValidatedRecurringRule {
        title,
        amount,
        category_id,
        frequency_unit,
        frequency_interval,
        start_date,
        end_date,
        note,
        payment_method,
        tags,
    })
}
