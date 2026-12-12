use laravel::db::{self, col};
use laravel::str::Uuid;
use laravel::time::{Timestamp, civil::Date};

use crate::transactions::model::HardDeleteTarget;

use super::model::{RecurringRuleItem, RecurringRuleLockRow, ValidatedRecurringRule};

const DELETE_CHUNK_SIZE: usize = 500;

pub async fn list(user_id: Uuid) -> laravel::Result<Vec<RecurringRuleItem>> {
    db::query!(
        "SELECT
            r.id,
            r.title,
            r.amount::text AS amount,
            r.note,
            r.payment_method,
            to_jsonb(r.tags) AS tags,
            r.frequency_unit,
            r.frequency_interval,
            to_char(r.start_date, 'YYYY-MM-DD') AS start_date,
            to_char(r.end_date, 'YYYY-MM-DD') AS end_date,
            to_char(r.generated_until, 'YYYY-MM-DD') AS generated_until,
            to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
            to_char(r.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
            r.xmin::text AS version,
            c.id AS category_id,
            c.key AS category_key,
            c.name AS category_name,
            c.icon AS category_icon,
            c.color AS category_color,
            c.is_hidden AS category_is_hidden
        FROM recurring_rules r
        JOIN categories c ON c.user_id = r.user_id AND c.id = r.category_id
        WHERE r.user_id = {user_id}
        ORDER BY r.created_at DESC, r.id DESC"
    )
    .select_as()
    .await
}

pub async fn find(user_id: Uuid, id: Uuid) -> laravel::Result<Option<RecurringRuleItem>> {
    db::query!(
        "SELECT
            r.id,
            r.title,
            r.amount::text AS amount,
            r.note,
            r.payment_method,
            to_jsonb(r.tags) AS tags,
            r.frequency_unit,
            r.frequency_interval,
            to_char(r.start_date, 'YYYY-MM-DD') AS start_date,
            to_char(r.end_date, 'YYYY-MM-DD') AS end_date,
            to_char(r.generated_until, 'YYYY-MM-DD') AS generated_until,
            to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
            to_char(r.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
            r.xmin::text AS version,
            c.id AS category_id,
            c.key AS category_key,
            c.name AS category_name,
            c.icon AS category_icon,
            c.color AS category_color,
            c.is_hidden AS category_is_hidden
        FROM recurring_rules r
        JOIN categories c ON c.user_id = r.user_id AND c.id = r.category_id
        WHERE r.user_id = {user_id} AND r.id = {id}"
    )
    .select_one_as()
    .await
}

/// Fast-path query returning only rule IDs that can still generate occurrences up to `horizon`.
/// Compares against `LEAST(horizon, COALESCE(end_date, horizon))` so ended rules are not re-locked.
pub async fn list_rule_ids_needing_generation(user_id: Uuid, horizon: Date) -> laravel::Result<Vec<Uuid>> {
    db::query!(
        "SELECT id
        FROM recurring_rules
        WHERE user_id = {user_id}
          AND start_date <= {horizon}
          AND (
              generated_until IS NULL
              OR generated_until < LEAST({horizon}, COALESCE(end_date, {horizon}))
          )
        ORDER BY id ASC"
    )
    .select_as::<Uuid>()
    .await
}

pub async fn lock_rule(user_id: Uuid, id: Uuid) -> laravel::Result<Option<RecurringRuleLockRow>> {
    db::query!(
        "SELECT
            id,
            user_id,
            category_id,
            title,
            amount::text AS amount,
            note,
            payment_method,
            to_jsonb(tags) AS tags,
            frequency_unit,
            frequency_interval,
            start_date,
            end_date,
            generated_until,
            xmin::text AS version
        FROM recurring_rules
        WHERE id = {id} AND user_id = {user_id}
        FOR UPDATE"
    )
    .select_one_as()
    .await
}

pub async fn create_rule(
    user_id: Uuid,
    rule: &ValidatedRecurringRule,
    initial_generated_until: Option<Date>,
) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    let category_id = rule.category_id;
    let title = rule.title.as_str();
    let amount = rule.amount.as_str();
    let note = rule.note.as_deref();
    let payment_method = rule.payment_method.as_deref();
    let tags = rule.tags.as_slice();
    let frequency_unit = rule.frequency_unit.as_str();
    let frequency_interval = rule.frequency_interval;
    let start_date = rule.start_date;
    let end_date = rule.end_date;

    db::query!(
        "INSERT INTO recurring_rules (
            id, user_id, category_id, title, amount, note, payment_method, tags,
            frequency_unit, frequency_interval, start_date, end_date, generated_until,
            created_at, updated_at
        ) VALUES (
            {id}, {user_id}, {category_id}, {title}, ({amount}::text)::numeric(9, 2), {note}, {payment_method},
            ARRAY(SELECT jsonb_array_elements_text(({tags})::jsonb)),
            {frequency_unit}, {frequency_interval}, {start_date}, {end_date}, {initial_generated_until},
            now(), now()
        )"
    )
    .insert()
    .await?;

    Ok(id)
}

pub async fn update_rule_with_version(
    user_id: Uuid,
    id: Uuid,
    version: &str,
    rule: &ValidatedRecurringRule,
    reset_generated_until: Date,
) -> laravel::Result<u64> {
    let category_id = rule.category_id;
    let title = rule.title.as_str();
    let amount = rule.amount.as_str();
    let note = rule.note.as_deref();
    let payment_method = rule.payment_method.as_deref();
    let tags = rule.tags.as_slice();
    let frequency_unit = rule.frequency_unit.as_str();
    let frequency_interval = rule.frequency_interval;
    let start_date = rule.start_date;
    let end_date = rule.end_date;

    db::query!(
        "UPDATE recurring_rules SET
            category_id = {category_id},
            title = {title},
            amount = ({amount}::text)::numeric(9, 2),
            note = {note},
            payment_method = {payment_method},
            tags = ARRAY(SELECT jsonb_array_elements_text(({tags})::jsonb)),
            frequency_unit = {frequency_unit},
            frequency_interval = {frequency_interval},
            start_date = {start_date},
            end_date = {end_date},
            generated_until = {reset_generated_until},
            updated_at = now()
        WHERE id = {id} AND user_id = {user_id} AND xmin = ({version}::text)::xid"
    )
    .update()
    .await
}

pub async fn advance_generated_until(user_id: Uuid, id: Uuid, watermark: Date) -> laravel::Result<()> {
    db::query!(
        "UPDATE recurring_rules
        SET generated_until = GREATEST(COALESCE(generated_until, {watermark}), {watermark})
        WHERE id = {id} AND user_id = {user_id}"
    )
    .update()
    .await?;
    Ok(())
}

/// Inserts a generated pending occurrence idempotently (`ON CONFLICT DO NOTHING` on DR-05 unique index).
pub async fn insert_occurrence_if_missing(
    rule: &RecurringRuleLockRow,
    occurrence_date: Date,
    due_at: Timestamp,
) -> laravel::Result<()> {
    let id = laravel::str::uuid7();
    let user_id = rule.user_id;
    let category_id = rule.category_id;
    let rule_id = rule.id;
    let title = rule.title.as_str();
    let amount = rule.amount.as_str();
    let note = rule.note.as_deref();
    let payment_method = rule.payment_method.as_deref();
    let tags = rule.tags.as_slice();

    db::query!(
        "INSERT INTO transactions (
            id, user_id, category_id, recurring_rule_id, occurrence_date,
            title, amount, note, payment_method, tags, due_at, spent_at,
            created_at, updated_at
        ) VALUES (
            {id}, {user_id}, {category_id}, {rule_id}, {occurrence_date},
            {title}, ({amount}::text)::numeric(9, 2), {note}, {payment_method},
            ARRAY(SELECT jsonb_array_elements_text(({tags})::jsonb)),
            {due_at}, NULL, now(), now()
        )
        ON CONFLICT (recurring_rule_id, occurrence_date) WHERE recurring_rule_id IS NOT NULL DO NOTHING"
    )
    .insert()
    .await?;

    Ok(())
}

/// Hard-deletes future unconfirmed pending occurrences of `rule_id` (`occurrence_date > today`),
/// including any in Trash (BR-09, data-model.md), returning their attachment `blob_key`s.
pub async fn delete_future_pending_occurrences(
    user_id: Uuid,
    rule_id: Uuid,
    today: Date,
) -> laravel::Result<Vec<String>> {
    let targets: Vec<HardDeleteTarget> = db::query!(
        "SELECT t.id, a.blob_key
        FROM transactions t
        LEFT JOIN attachments a ON a.transaction_id = t.id
        WHERE t.user_id = {user_id}
          AND t.recurring_rule_id = {rule_id}
          AND t.spent_at IS NULL
          AND t.due_at > now()
          AND t.occurrence_date > {today}
        FOR UPDATE OF t"
    )
    .select_as()
    .await?;

    delete_locked_transactions(user_id, targets).await
}

/// Hard-deletes ALL unconfirmed pending occurrences of `rule_id` (including any in Trash, FR-RE-06),
/// returning their attachment `blob_key`s.
pub async fn delete_all_pending_occurrences(user_id: Uuid, rule_id: Uuid) -> laravel::Result<Vec<String>> {
    let targets: Vec<HardDeleteTarget> = db::query!(
        "SELECT t.id, a.blob_key
        FROM transactions t
        LEFT JOIN attachments a ON a.transaction_id = t.id
        WHERE t.user_id = {user_id}
          AND t.recurring_rule_id = {rule_id}
          AND t.spent_at IS NULL
          AND t.due_at > now()
        FOR UPDATE OF t"
    )
    .select_as()
    .await?;

    delete_locked_transactions(user_id, targets).await
}

/// Clears both `recurring_rule_id` and `occurrence_date` on surviving (Paid) rows before deleting the rule
/// so the DR-05 pair constraint `(recurring_rule_id IS NULL) = (occurrence_date IS NULL)` holds (FR-RE-06).
pub async fn detach_remaining_occurrences(user_id: Uuid, rule_id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "UPDATE transactions
        SET recurring_rule_id = NULL, occurrence_date = NULL
        WHERE user_id = {user_id} AND recurring_rule_id = {rule_id}"
    )
    .update()
    .await
}

pub async fn delete_rule(user_id: Uuid, id: Uuid) -> laravel::Result<u64> {
    db::query!("DELETE FROM recurring_rules WHERE id = {id} AND user_id = {user_id}")
        .delete()
        .await
}

async fn delete_locked_transactions(user_id: Uuid, targets: Vec<HardDeleteTarget>) -> laravel::Result<Vec<String>> {
    if targets.is_empty() {
        return Ok(Vec::new());
    }

    let mut ids = Vec::with_capacity(targets.len());
    let mut blob_keys = Vec::new();
    for target in targets {
        ids.push(target.id);
        if let Some(key) = target.blob_key {
            blob_keys.push(key);
        }
    }

    for chunk in ids.chunks(DELETE_CHUNK_SIZE) {
        db::table("transactions")
            .filter(col("user_id").eq(user_id))
            .filter(col("id").is_in(chunk))
            .delete()
            .await?;
    }

    Ok(blob_keys)
}
