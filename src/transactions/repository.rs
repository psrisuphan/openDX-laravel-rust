use laravel::db::{self, Builder, Condition, Selection, col};
use laravel::pagination::CursorPaginator;
use laravel::str::Uuid;
use laravel::time::Timestamp;

use crate::reports::period::DateRange;

use super::model::{DailyTotal, TransactionDetail, TransactionListRow, TrashItem};

/// Number of transactions loaded per infinite-scroll page (FR-TX-10).
pub const PAGE_SIZE: u64 = 30;

/// Single source of truth for Paid transactions (BR-02, FR-RP-02, FR-RP-04).
pub fn paid_condition() -> Condition {
    db::raw!("(t.spent_at IS NOT NULL OR t.due_at <= now())").into()
}

/// Single source of truth for Pending transactions (BR-02, FR-RP-03).
pub fn pending_condition() -> Condition {
    db::raw!("(t.spent_at IS NULL AND t.due_at > now())").into()
}

/// Case-insensitive partial match across `title` and `note` (FR-RP-05, FR-RP-08).
/// Built on `Expr::contains`, which generates PostgreSQL `ILIKE ... ESCAPE '\'` and escapes `\`, `%`, `_`.
/// Kept as a composable query-builder `Condition` so Phase 5 tag filters can be combined cleanly (FR-RP-09).
pub fn search_condition(term: &str) -> Condition {
    col("t.title").contains(term) | col("t.note").contains(term)
}

pub async fn user_timezone(user_id: Uuid) -> laravel::Result<String> {
    let tz = db::query!("SELECT timezone FROM users WHERE id = {user_id}")
        .scalar::<String>()
        .await?
        .unwrap_or_else(|| "Asia/Bangkok".to_owned());
    Ok(tz)
}

fn base_list_query(user_id: Uuid, timezone: &str) -> Builder {
    let select: [Selection; 14] = [
        col("t.id").into(),
        col("t.effective_at").alias("cursor_effective_at"),
        col("t.title").into(),
        db::raw!("t.amount::text").alias("amount"),
        col("t.note").into(),
        db::raw!("to_char(COALESCE(t.spent_at, t.effective_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')")
            .alias("spent_at"),
        db::raw!("to_char(t.effective_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')").alias("effective_at"),
        db::raw!("to_char(t.effective_at AT TIME ZONE {timezone}, 'YYYY-MM-DD')").alias("local_date"),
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
        .select(select)
        .filter(col("t.user_id").eq(user_id))
        .filter(col("t.deleted_at").is_null())
        .filter(paid_condition())
}

pub async fn list_page_in_range(
    user_id: Uuid,
    timezone: &str,
    range: &DateRange,
) -> laravel::Result<CursorPaginator<TransactionListRow>> {
    base_list_query(user_id, timezone)
        .filter(col("t.effective_at").ge(range.start_utc))
        .filter(col("t.effective_at").lt(range.end_utc))
        .order_by(col("cursor_effective_at").desc())
        .order_by(col("t.id").desc())
        .cursor_paginate::<TransactionListRow>(PAGE_SIZE)
        .await
}

pub async fn list_page_search(
    user_id: Uuid,
    timezone: &str,
    term: &str,
) -> laravel::Result<CursorPaginator<TransactionListRow>> {
    base_list_query(user_id, timezone)
        .filter(search_condition(term))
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

    query.group_by(["local_date"]).get::<DailyTotal>().await
}

pub async fn find_active(user_id: Uuid, id: Uuid) -> laravel::Result<Option<TransactionDetail>> {
    db::query!(
        "SELECT
            t.id,
            t.title,
            t.amount::text AS amount,
            t.note,
            to_char(COALESCE(t.spent_at, t.effective_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS spent_at,
            to_char(t.effective_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS effective_at,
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

pub async fn create(
    user_id: Uuid,
    category_id: Uuid,
    title: &str,
    amount: &str,
    note: Option<&str>,
    spent_at: &str,
) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, note, spent_at, created_at, updated_at)
        VALUES ({id}, {user_id}, {category_id}, {title}, ({amount}::text)::numeric(9, 2), {note}, ({spent_at}::text)::timestamptz, now(), now())"
    )
    .insert()
    .await?;
    Ok(id)
}

#[allow(clippy::too_many_arguments)]
pub async fn update_with_version(
    user_id: Uuid,
    id: Uuid,
    version: &str,
    category_id: Uuid,
    title: &str,
    amount: &str,
    note: Option<&str>,
    spent_at: &str,
) -> laravel::Result<u64> {
    db::query!(
        "UPDATE transactions SET
            category_id = {category_id},
            title = {title},
            amount = ({amount}::text)::numeric(9, 2),
            note = {note},
            spent_at = ({spent_at}::text)::timestamptz,
            updated_at = now()
        WHERE id = {id} AND user_id = {user_id} AND deleted_at IS NULL AND xmin = ({version}::text)::xid"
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

pub async fn purge_expired_trash(user_id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "DELETE FROM transactions
        WHERE user_id = {user_id}
          AND deleted_at IS NOT NULL
          AND deleted_at <= now() - interval '7 days'"
    )
    .delete()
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

pub async fn hard_delete_one(user_id: Uuid, id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "DELETE FROM transactions
        WHERE id = {id} AND user_id = {user_id} AND deleted_at IS NOT NULL"
    )
    .delete()
    .await
}

pub async fn empty_trash(user_id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "DELETE FROM transactions
        WHERE user_id = {user_id} AND deleted_at IS NOT NULL"
    )
    .delete()
    .await
}
