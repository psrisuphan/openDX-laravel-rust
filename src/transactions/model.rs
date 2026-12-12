use std::collections::HashMap;

use laravel::{db, str::Uuid, time::Timestamp};
use serde::Serialize;

use crate::attachments::model::AttachmentView;

/// Internal query row for cursor-paginated Paid transaction lists.
/// `cursor_effective_at` keeps full PostgreSQL `timestamptz` microsecond precision for keyset pagination.
#[derive(db::FromRow)]
pub struct TransactionListRow {
    pub id: Uuid,
    #[allow(dead_code)]
    pub cursor_effective_at: Timestamp,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    #[db(json)]
    pub tags: Vec<String>,
    pub spent_at: Option<String>,
    pub due_at: Option<String>,
    pub effective_at: String,
    pub local_date: String,
    pub is_auto_paid: bool,
    pub recurring_rule_id: Option<Uuid>,
    pub has_attachment: bool,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}

impl TransactionListRow {
    pub fn into_list_item(self, daily_totals: &HashMap<String, String>) -> TransactionListItem {
        let day_total = daily_totals
            .get(&self.local_date)
            .cloned()
            .unwrap_or_else(|| self.amount.clone());
        TransactionListItem {
            id: self.id,
            title: self.title,
            amount: self.amount,
            note: self.note,
            payment_method: self.payment_method,
            tags: self.tags,
            spent_at: self.spent_at,
            due_at: self.due_at,
            effective_at: self.effective_at,
            local_date: self.local_date,
            day_total,
            is_auto_paid: self.is_auto_paid,
            recurring_rule_id: self.recurring_rule_id,
            has_attachment: self.has_attachment,
            category_id: self.category_id,
            category_key: self.category_key,
            category_name: self.category_name,
            category_icon: self.category_icon,
            category_color: self.category_color,
            category_is_hidden: self.category_is_hidden,
        }
    }
}

#[derive(Serialize)]
pub struct TransactionListItem {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    pub tags: Vec<String>,
    pub spent_at: Option<String>,
    pub due_at: Option<String>,
    pub effective_at: String,
    pub local_date: String,
    pub day_total: String,
    pub is_auto_paid: bool,
    pub recurring_rule_id: Option<Uuid>,
    pub has_attachment: bool,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}

/// Pending transaction row shown in the collapsible "Pending" section on SCR-03 (FR-TX-11).
#[derive(db::FromRow, Serialize)]
pub struct PendingTransactionItem {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    #[db(json)]
    pub tags: Vec<String>,
    pub due_at: String,
    pub due_local_date: String,
    pub recurring_rule_id: Option<Uuid>,
    pub occurrence_date: Option<String>,
    pub has_attachment: bool,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}

#[derive(db::FromRow, Serialize)]
pub struct DailyTotal {
    pub local_date: String,
    pub total: String,
}

/// Database row loaded for active transaction detail / edit pages.
#[derive(db::FromRow)]
pub struct TransactionDetailRow {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    #[db(json)]
    pub tags: Vec<String>,
    pub spent_at: Option<String>,
    pub due_at: Option<String>,
    pub effective_at: String,
    pub is_pending: bool,
    pub is_auto_paid: bool,
    pub can_confirm_payment: bool,
    pub can_unconfirm_payment: bool,
    pub recurring_rule_id: Option<Uuid>,
    pub occurrence_date: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub version: String,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}

impl TransactionDetailRow {
    pub fn into_detail(self, attachment: Option<AttachmentView>) -> TransactionDetail {
        TransactionDetail {
            id: self.id,
            title: self.title,
            amount: self.amount,
            note: self.note,
            payment_method: self.payment_method,
            tags: self.tags,
            spent_at: self.spent_at,
            due_at: self.due_at,
            effective_at: self.effective_at,
            is_pending: self.is_pending,
            is_auto_paid: self.is_auto_paid,
            can_confirm_payment: self.can_confirm_payment,
            can_unconfirm_payment: self.can_unconfirm_payment,
            recurring_rule_id: self.recurring_rule_id,
            occurrence_date: self.occurrence_date,
            created_at: self.created_at,
            updated_at: self.updated_at,
            version: self.version,
            attachment,
            category_id: self.category_id,
            category_key: self.category_key,
            category_name: self.category_name,
            category_icon: self.category_icon,
            category_color: self.category_color,
            category_is_hidden: self.category_is_hidden,
        }
    }
}

#[derive(Serialize)]
pub struct TransactionDetail {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    pub tags: Vec<String>,
    pub spent_at: Option<String>,
    pub due_at: Option<String>,
    pub effective_at: String,
    pub is_pending: bool,
    pub is_auto_paid: bool,
    pub can_confirm_payment: bool,
    pub can_unconfirm_payment: bool,
    pub recurring_rule_id: Option<Uuid>,
    pub occurrence_date: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub version: String,
    pub attachment: Option<AttachmentView>,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}

/// Validated write fields ready for persistence in `transactions`.
pub struct ValidatedTransaction {
    pub title: String,
    pub amount: String,
    pub category_id: Uuid,
    pub spent_at: Option<String>,
    pub due_at: Option<Timestamp>,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    pub tags: Vec<String>,
}

/// Transaction ID + optional attachment key locked prior to a Trash hard-delete.
#[derive(db::FromRow)]
pub struct HardDeleteTarget {
    pub id: Uuid,
    pub blob_key: Option<String>,
}

#[derive(db::FromRow, Serialize)]
pub struct TrashItem {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub effective_at: String,
    pub deleted_at: String,
    pub days_remaining: i32,
    pub category_id: Uuid,
    pub category_key: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: String,
    pub category_color: String,
    pub category_is_hidden: bool,
}
