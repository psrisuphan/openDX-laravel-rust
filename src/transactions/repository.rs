use laravel::{db, str::Uuid};

use super::model::{DailyTotal, TransactionDetail, TransactionListItem, TrashItem};

pub async fn user_timezone(user_id: Uuid) -> laravel::Result<String> {
    let tz = db::query!("SELECT timezone FROM users WHERE id = {user_id}")
        .scalar::<String>()
        .await?
        .unwrap_or_else(|| "Asia/Bangkok".to_owned());
    Ok(tz)
}

pub async fn list_active(user_id: Uuid, timezone: &str) -> laravel::Result<Vec<TransactionListItem>> {
    db::query!(
        "SELECT
            t.id,
            t.title,
            t.amount::text AS amount,
            t.note,
            to_char(COALESCE(t.spent_at, t.effective_at) AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS spent_at,
            to_char(t.effective_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS effective_at,
            to_char(t.effective_at AT TIME ZONE {timezone}, 'YYYY-MM-DD') AS local_date,
            c.id AS category_id,
            c.key AS category_key,
            c.name AS category_name,
            c.icon AS category_icon,
            c.color AS category_color,
            c.is_hidden AS category_is_hidden
        FROM transactions t
        JOIN categories c ON c.user_id = t.user_id AND c.id = t.category_id
        WHERE t.user_id = {user_id} AND t.deleted_at IS NULL
        ORDER BY t.effective_at DESC, t.id DESC"
    )
    .select_as()
    .await
}

pub async fn daily_totals(user_id: Uuid, timezone: &str) -> laravel::Result<Vec<DailyTotal>> {
    db::query!(
        "SELECT
            to_char(effective_at AT TIME ZONE {timezone}, 'YYYY-MM-DD') AS local_date,
            SUM(amount)::text AS total
        FROM transactions
        WHERE user_id = {user_id} AND deleted_at IS NULL
        GROUP BY local_date
        ORDER BY local_date DESC"
    )
    .select_as()
    .await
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
