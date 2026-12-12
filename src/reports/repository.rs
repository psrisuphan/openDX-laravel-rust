use laravel::db::{self, Selection, col};
use laravel::str::Uuid;

use crate::transactions::repository::{paid_condition, pending_condition, search_condition};

use super::model::{CategoryBreakdownItem, PeriodTotals};
use super::period::DateRange;

#[derive(db::FromRow)]
struct AmountAggregate {
    total: String,
    count: i64,
}

/// Single source of truth for period Paid & Pending totals (FR-RP-02, FR-RP-03, BR-02, BR-07, BR-08).
pub async fn period_totals(user_id: Uuid, range: &DateRange) -> laravel::Result<PeriodTotals> {
    let agg_select = || -> [Selection; 2] {
        [
            db::raw!("COALESCE(SUM(t.amount), 0.00)::text").alias("total"),
            db::raw!("COUNT(*)").alias("count"),
        ]
    };

    let paid_query = db::table("transactions as t")
        .select(agg_select())
        .filter(col("t.user_id").eq(user_id))
        .filter(col("t.deleted_at").is_null())
        .filter(paid_condition())
        .filter(col("t.effective_at").ge(range.start_utc))
        .filter(col("t.effective_at").lt(range.end_utc));

    let pending_query = db::table("transactions as t")
        .select(agg_select())
        .filter(col("t.user_id").eq(user_id))
        .filter(col("t.deleted_at").is_null())
        .filter(pending_condition())
        .filter(col("t.due_at").ge(range.start_utc))
        .filter(col("t.due_at").lt(range.end_utc));

    // Run sequentially so a single request does not hold multiple connections on a small pool (design-notes §5).
    let paid = paid_query
        .first::<AmountAggregate>()
        .await?
        .unwrap_or_else(empty_aggregate);
    let pending = pending_query
        .first::<AmountAggregate>()
        .await?
        .unwrap_or_else(empty_aggregate);

    Ok(PeriodTotals {
        paid_total: paid.total,
        paid_count: paid.count,
        pending_total: pending.total,
        pending_count: pending.count,
    })
}

/// Matching Paid total & count across all dates for search mode (FR-RP-05, FR-RP-08, FR-RP-09).
pub async fn search_paid_totals(user_id: Uuid, term: &str) -> laravel::Result<PeriodTotals> {
    let select: [Selection; 2] = [
        db::raw!("COALESCE(SUM(t.amount), 0.00)::text").alias("total"),
        db::raw!("COUNT(*)").alias("count"),
    ];

    let paid = db::table("transactions as t")
        .select(select)
        .filter(col("t.user_id").eq(user_id))
        .filter(col("t.deleted_at").is_null())
        .filter(paid_condition())
        .filter(search_condition(term))
        .first::<AmountAggregate>()
        .await?
        .unwrap_or_else(empty_aggregate);

    Ok(PeriodTotals {
        paid_total: paid.total,
        paid_count: paid.count,
        pending_total: "0.00".to_owned(),
        pending_count: 0,
    })
}

/// Paid spending grouped by category for the pie chart (FR-RP-04, FR-CA-06, BR-07, BR-08).
/// Historical expenses in hidden categories remain included so slices sum to 100% of Paid spending.
pub async fn category_breakdown(user_id: Uuid, range: &DateRange) -> laravel::Result<Vec<CategoryBreakdownItem>> {
    let select: [Selection; 8] = [
        col("c.id").alias("category_id"),
        col("c.key").alias("category_key"),
        col("c.name").alias("category_name"),
        col("c.icon").alias("category_icon"),
        col("c.color").alias("category_color"),
        col("c.is_hidden").alias("category_is_hidden"),
        db::raw!("SUM(t.amount)::text").alias("total"),
        db::raw!("COUNT(*)").alias("transaction_count"),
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
        .filter(col("t.effective_at").ge(range.start_utc))
        .filter(col("t.effective_at").lt(range.end_utc))
        .group_by(["c.id", "c.key", "c.name", "c.icon", "c.color", "c.is_hidden"])
        .order_by(db::raw!("SUM(t.amount)").desc())
        .order_by(col("c.id").asc())
        .get::<CategoryBreakdownItem>()
        .await
}

fn empty_aggregate() -> AmountAggregate {
    AmountAggregate {
        total: "0.00".to_owned(),
        count: 0,
    }
}
