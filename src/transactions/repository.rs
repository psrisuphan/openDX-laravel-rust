use laravel::db::{self, Builder, Condition, Selection, col};
use laravel::pagination::CursorPaginator;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::reports::period::DateRange;

use super::model::{
    DailyTotal, HardDeleteTarget, PendingTransactionItem, TransactionDetailRow, TransactionListRow, TrashItem,
    ValidatedTransaction,
};
use super::search::like_contains_pattern;

/// Number of transactions loaded per infinite-scroll page (FR-TX-10).
pub const PAGE_SIZE: u64 = 30;

/// Chunk size when deleting locked transaction IDs with `IN (...)`.
const DELETE_CHUNK_SIZE: usize = 500;

/// Single source of truth for Paid transactions (BR-02, FR-RP-02, FR-RP-04).
pub fn paid_condition() -> Condition {
    db::raw!("(t.spent_at IS NOT NULL OR t.due_at <= now())").into()
}

/// Single source of truth for Pending transactions (BR-02, FR-RP-03).
pub fn pending_condition() -> Condition {
    db::raw!("(t.spent_at IS NULL AND t.due_at > now())").into()
}

/// Case-insensitive partial match across `title`, `note`, and `tags` (FR-RP-05, FR-RP-08).
/// Uses `Expr::contains` on `title`/`note` and an escaped `ILIKE` subquery on `unnest(t.tags)`.
pub fn search_condition(term: &str) -> Condition {
    let pattern = like_contains_pattern(term);
    let escape = "\\";
    col("t.title").contains(term)
        | col("t.note").contains(term)
        | Condition::from(db::raw!(
            "EXISTS (SELECT 1 FROM unnest(t.tags) AS tag WHERE tag ILIKE {pattern} ESCAPE {escape})"
        ))
}

/// Case-insensitive exact tag match (FR-RP-07, data-model.md).
pub fn tag_condition(tag: &str) -> Condition {
    db::raw!("EXISTS (SELECT 1 FROM unnest(t.tags) AS tag WHERE lower(tag) = lower({tag}))").into()
}

pub async fn user_timezone(user_id: Uuid) -> laravel::Result<String> {
    let tz = db::query!("SELECT timezone FROM users WHERE id = {user_id}")
        .scalar::<String>()
        .await?
        .unwrap_or_else(|| "Asia/Bangkok".to_owned());
    Ok(tz)
}

fn base_list_query(user_id: Uuid, timezone: &str) -> Builder {
    let select: [Selection; 20] = [
        col("t.id").into(),
        col("t.effective_at").alias("cursor_effective_at"),
        col("t.title").into(),
        db::raw!("t.amount::text").alias("amount"),
        col("t.note").into(),
        col("t.payment_method").into(),
        db::raw!("to_jsonb(t.tags)").alias("tags"),
        db::raw!("to_char(t.spent_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')").alias("spent_at"),
        db::raw!("to_char(t.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')").alias("due_at"),
        db::raw!("to_char(t.effective_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')").alias("effective_at"),
        db::raw!("to_char(t.effective_at AT TIME ZONE {timezone}, 'YYYY-MM-DD')").alias("local_date"),
        db::raw!("(t.spent_at IS NULL AND t.due_at <= now())").alias("is_auto_paid"),
        col("t.recurring_rule_id").into(),
        db::raw!("a.id IS NOT NULL").alias("has_attachment"),
        col("c.id").alias("category_id"),
        col("c.key").alias("category_key"),
        col("c.name").alias("category_name"),
        col("c.icon").alias("category_icon"),
        col("c.color").alias("category_color"),
        col("c.is_hidden").alias("category_is_hidden"),
    ];

    db::table("transactions as t")
        .join(
            "categories as c",
            col("c.user_id").eq(col("t.user_id")) & col("c.id").eq(col("t.category_id")),
        )
        .left_join("attachments as a", col("a.transaction_id").eq(col("t.id")))
        .select(select)
        .filter(col("t.user_id").eq(user_id))
        .filter(col("t.deleted_at").is_null())
        .filter(paid_condition())
}

fn base_pending_query(user_id: Uuid, timezone: &str) -> Builder {
    let select: [Selection; 17] = [
        col("t.id").into(),
        col("t.title").into(),
        db::raw!("t.amount::text").alias("amount"),
        col("t.note").into(),
        col("t.payment_method").into(),
        db::raw!("to_jsonb(t.tags)").alias("tags"),
        db::raw!("to_char(t.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')").alias("due_at"),
        db::raw!("to_char(t.due_at AT TIME ZONE {timezone}, 'YYYY-MM-DD')").alias("due_local_date"),
        col("t.recurring_rule_id").into(),
        db::raw!("to_char(t.occurrence_date, 'YYYY-MM-DD')").alias("occurrence_date"),
        db::raw!("a.id IS NOT NULL").alias("has_attachment"),
        col("c.id").alias("category_id"),
        col("c.key").alias("category_key"),
        col("c.name").alias("category_name"),
        col("c.icon").alias("category_icon"),
        col("c.color").alias("category_color"),
        col("c.is_hidden").alias("category_is_hidden"),
    ];

    db::table("transactions as t")
        .join(
            "categories as c",
            col("c.user_id").eq(col("t.user_id")) & col("c.id").eq(col("t.category_id")),
        )
        .left_join("attachments as a", col("a.transaction_id").eq(col("t.id")))
        .select(select)
        .filter(col("t.user_id").eq(user_id))
        .filter(col("t.deleted_at").is_null())
        .filter(pending_condition())
}

/// Pending transactions due within the selected period, ordered nearest due date first (FR-TX-11).
pub async fn list_pending_in_range(
    user_id: Uuid,
    timezone: &str,
    range: &DateRange,
    active_tag: Option<&str>,
) -> laravel::Result<Vec<PendingTransactionItem>> {
    let mut query = base_pending_query(user_id, timezone)
        .filter(col("t.due_at").ge(range.start_utc))
        .filter(col("t.due_at").lt(range.end_utc));

    if let Some(tag) = active_tag {
        query = query.filter(tag_condition(tag));
    }

    query
        .order_by(col("t.due_at").asc())
        .order_by(col("t.id").asc())
        .get::<PendingTransactionItem>()
        .await
}

/// Pending transactions matching a search term across all dates (FR-RP-09, FR-TX-11).
pub async fn list_pending_search(
    user_id: Uuid,
    timezone: &str,
    term: &str,
    active_tag: Option<&str>,
) -> laravel::Result<Vec<PendingTransactionItem>> {
    let mut query = base_pending_query(user_id, timezone).filter(search_condition(term));

    if let Some(tag) = active_tag {
        query = query.filter(tag_condition(tag));
    }

    query
        .order_by(col("t.due_at").asc())
        .order_by(col("t.id").asc())
        .get::<PendingTransactionItem>()
        .await
}

pub async fn list_page_in_range(
    user_id: Uuid,
    timezone: &str,
    range: &DateRange,
    active_tag: Option<&str>,
) -> laravel::Result<CursorPaginator<TransactionListRow>> {
    let mut query = base_list_query(user_id, timezone)
        .filter(col("t.effective_at").ge(range.start_utc))
        .filter(col("t.effective_at").lt(range.end_utc));

    if let Some(tag) = active_tag {
        query = query.filter(tag_condition(tag));
    }

    query
        .order_by(col("cursor_effective_at").desc())
        .order_by(col("t.id").desc())
        .cursor_paginate::<TransactionListRow>(PAGE_SIZE)
        .await
}

pub async fn list_page_search(
    user_id: Uuid,
    timezone: &str,
    term: &str,
    active_tag: Option<&str>,
) -> laravel::Result<CursorPaginator<TransactionListRow>> {
    let mut query = base_list_query(user_id, timezone).filter(search_condition(term));

    if let Some(tag) = active_tag {
        query = query.filter(tag_condition(tag));
    }

    query
        .order_by(col("cursor_effective_at").desc())
        .order_by(col("t.id").desc())
        .cursor_paginate::<TransactionListRow>(PAGE_SIZE)
        .await
}

/// Full-day Paid totals for the given local days, each a half-open UTC window `[start, end)`,
/// counting every row that matches the active filter (FR-TX-09: totals reflect all matching items of
/// each day, not just items loaded on the current page). Only the days on the page are scanned.
pub async fn daily_totals_for_days(
    user_id: Uuid,
    timezone: &str,
    day_windows: &[(Timestamp, Timestamp)],
    search_term: Option<&str>,
    active_tag: Option<&str>,
) -> laravel::Result<Vec<DailyTotal>> {
    let select: [Selection; 2] = [
        db::raw!("to_char(t.effective_at AT TIME ZONE {timezone}, 'YYYY-MM-DD')").alias("local_date"),
        db::raw!("SUM(t.amount)::text").alias("total"),
    ];
    let in_page_days = db::any(
        day_windows
            .iter()
            .map(|&(start, end)| col("t.effective_at").ge(start) & col("t.effective_at").lt(end)),
    );

    let mut query = db::table("transactions as t")
        .select(select)
        .filter(col("t.user_id").eq(user_id))
        .filter(col("t.deleted_at").is_null())
        .filter(paid_condition())
        .filter(in_page_days);

    if let Some(term) = search_term {
        query = query.filter(search_condition(term));
    }

    if let Some(tag) = active_tag {
        query = query.filter(tag_condition(tag));
    }

    query.group_by(["local_date"]).get::<DailyTotal>().await
}

pub async fn find_active(user_id: Uuid, id: Uuid) -> laravel::Result<Option<TransactionDetailRow>> {
    db::query!(
        "SELECT
            t.id,
            t.title,
            t.amount::text AS amount,
            t.note,
            t.payment_method,
            to_jsonb(t.tags) AS tags,
            to_char(t.spent_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS spent_at,
            to_char(t.due_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS due_at,
            to_char(t.effective_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS effective_at,
            (t.spent_at IS NULL AND t.due_at > now()) AS is_pending,
            (t.spent_at IS NULL AND t.due_at <= now()) AS is_auto_paid,
            (t.spent_at IS NULL AND t.due_at > now()) AS can_confirm_payment,
            (t.spent_at IS NOT NULL AND t.due_at IS NOT NULL AND t.due_at > now()) AS can_unconfirm_payment,
            t.recurring_rule_id,
            to_char(t.occurrence_date, 'YYYY-MM-DD') AS occurrence_date,
            to_char(t.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
            to_char(t.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at,
            t.xmin::text AS version,
            c.id AS category_id,
            c.key AS category_key,
            c.name AS category_name,
            c.icon AS category_icon,
            c.color AS category_color,
            c.is_hidden AS category_is_hidden
        FROM transactions t
        JOIN categories c ON c.user_id = t.user_id AND c.id = t.category_id
        WHERE t.user_id = {user_id} AND t.id = {id} AND t.deleted_at IS NULL"
    )
    .select_one_as()
    .await
}

pub async fn create(user_id: Uuid, tx: &ValidatedTransaction) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    let category_id = tx.category_id;
    let title = tx.title.as_str();
    let amount = tx.amount.as_str();
    let note = tx.note.as_deref();
    let payment_method = tx.payment_method.as_deref();
    let tags = tx.tags.as_slice();
    let spent_at = tx.spent_at.as_deref();
    let due_at = tx.due_at;
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, note, payment_method, tags, due_at, spent_at, created_at, updated_at)
        VALUES (
            {id},
            {user_id},
            {category_id},
            {title},
            ({amount}::text)::numeric(9, 2),
            {note},
            {payment_method},
            ARRAY(SELECT jsonb_array_elements_text(({tags})::jsonb)),
            {due_at},
            ({spent_at}::text)::timestamptz,
            now(),
            now()
        )"
    )
    .insert()
    .await?;
    Ok(id)
}

pub async fn update_with_version(
    user_id: Uuid,
    id: Uuid,
    version: &str,
    tx: &ValidatedTransaction,
) -> laravel::Result<u64> {
    let category_id = tx.category_id;
    let title = tx.title.as_str();
    let amount = tx.amount.as_str();
    let note = tx.note.as_deref();
    let payment_method = tx.payment_method.as_deref();
    let tags = tx.tags.as_slice();
    let spent_at = tx.spent_at.as_deref();
    let due_at = tx.due_at;
    db::query!(
        "UPDATE transactions SET
            category_id = {category_id},
            title = {title},
            amount = ({amount}::text)::numeric(9, 2),
            note = {note},
            payment_method = {payment_method},
            tags = ARRAY(SELECT jsonb_array_elements_text(({tags})::jsonb)),
            due_at = {due_at},
            spent_at = ({spent_at}::text)::timestamptz,
            updated_at = now()
        WHERE id = {id} AND user_id = {user_id} AND deleted_at IS NULL AND xmin = ({version}::text)::xid"
    )
    .update()
    .await
}

/// Confirms a still-pending expense by setting `spent_at = now()` (FR-PE-03, BR-03).
pub async fn confirm_payment(user_id: Uuid, id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "UPDATE transactions SET spent_at = now(), updated_at = now()
        WHERE id = {id}
          AND user_id = {user_id}
          AND deleted_at IS NULL
          AND spent_at IS NULL
          AND due_at > now()"
    )
    .update()
    .await
}

/// Reverts a manually confirmed pending expense back to Pending while still before `due_at` (FR-PE-05).
pub async fn unconfirm_payment(user_id: Uuid, id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "UPDATE transactions SET spent_at = NULL, updated_at = now()
        WHERE id = {id}
          AND user_id = {user_id}
          AND deleted_at IS NULL
          AND spent_at IS NOT NULL
          AND due_at IS NOT NULL
          AND due_at > now()"
    )
    .update()
    .await
}

pub async fn soft_delete(user_id: Uuid, id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "UPDATE transactions SET deleted_at = now(), updated_at = now()
        WHERE id = {id} AND user_id = {user_id} AND deleted_at IS NULL"
    )
    .update()
    .await
}

/// Hard-deletes expired (>7 day) trash rows atomically and returns their attachment `blob_key`s
/// so storage objects can be removed after commit (FR-TX-07, FR-AT-06, BR-06).
pub async fn purge_expired_trash_returning_blob_keys(user_id: Uuid) -> laravel::Result<Vec<String>> {
    db::transaction(async |_tx| {
        let targets: Vec<HardDeleteTarget> = db::query!(
            "SELECT t.id, a.blob_key
            FROM transactions t
            LEFT JOIN attachments a ON a.transaction_id = t.id
            WHERE t.user_id = {user_id}
              AND t.deleted_at IS NOT NULL
              AND t.deleted_at <= now() - interval '7 days'
            FOR UPDATE OF t"
        )
        .select_as()
        .await?;

        delete_locked_targets(user_id, targets).await
    })
    .await
}

pub async fn list_trash(user_id: Uuid) -> laravel::Result<Vec<TrashItem>> {
    db::query!(
        "SELECT
            t.id,
            t.title,
            t.amount::text AS amount,
            t.note,
            to_char(t.effective_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS effective_at,
            to_char(t.deleted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS deleted_at,
            GREATEST(
                1,
                LEAST(
                    7,
                    CEIL(EXTRACT(EPOCH FROM (t.deleted_at + interval '7 days' - now())) / 86400.0)::int
                )
            ) AS days_remaining,
            c.id AS category_id,
            c.key AS category_key,
            c.name AS category_name,
            c.icon AS category_icon,
            c.color AS category_color,
            c.is_hidden AS category_is_hidden
        FROM transactions t
        JOIN categories c ON c.user_id = t.user_id AND c.id = t.category_id
        WHERE t.user_id = {user_id} AND t.deleted_at IS NOT NULL
        ORDER BY t.deleted_at DESC, t.id DESC"
    )
    .select_as()
    .await
}

pub async fn restore(user_id: Uuid, id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "UPDATE transactions SET deleted_at = NULL, updated_at = now()
        WHERE id = {id} AND user_id = {user_id} AND deleted_at IS NOT NULL"
    )
    .update()
    .await
}

/// Hard-deletes a single trashed transaction owned by `user_id`.
/// Returns `Ok(None)` if no matching trashed row exists, or `Ok(Some(optional_blob_key))` if deleted.
pub async fn hard_delete_one_returning_blob_key(user_id: Uuid, id: Uuid) -> laravel::Result<Option<Option<String>>> {
    db::transaction(async |_tx| {
        let Some(target) = db::query!(
            "SELECT t.id, a.blob_key
            FROM transactions t
            LEFT JOIN attachments a ON a.transaction_id = t.id
            WHERE t.id = {id}
              AND t.user_id = {user_id}
              AND t.deleted_at IS NOT NULL
            FOR UPDATE OF t"
        )
        .select_one_as::<HardDeleteTarget>()
        .await?
        else {
            return Ok(None);
        };

        db::query!(
            "DELETE FROM transactions
            WHERE id = {id} AND user_id = {user_id} AND deleted_at IS NOT NULL"
        )
        .delete()
        .await?;

        Ok(Some(target.blob_key))
    })
    .await
}

/// Hard-deletes all trashed transactions owned by `user_id` atomically and returns their `blob_key`s.
pub async fn empty_trash_returning_blob_keys(user_id: Uuid) -> laravel::Result<Vec<String>> {
    db::transaction(async |_tx| {
        let targets: Vec<HardDeleteTarget> = db::query!(
            "SELECT t.id, a.blob_key
            FROM transactions t
            LEFT JOIN attachments a ON a.transaction_id = t.id
            WHERE t.user_id = {user_id}
              AND t.deleted_at IS NOT NULL
            FOR UPDATE OF t"
        )
        .select_as()
        .await?;

        delete_locked_targets(user_id, targets).await
    })
    .await
}

async fn delete_locked_targets(user_id: Uuid, targets: Vec<HardDeleteTarget>) -> laravel::Result<Vec<String>> {
    if targets.is_empty() {
        return Ok(Vec::new());
    }

    let mut ids = Vec::with_capacity(targets.len());
    let mut blob_keys = Vec::new();
    for target in targets {
        ids.push(target.id);
        if let Some(blob_key) = target.blob_key {
            blob_keys.push(blob_key);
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
