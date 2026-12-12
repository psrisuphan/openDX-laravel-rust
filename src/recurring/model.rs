use laravel::{db, str::Uuid, time::civil::Date};
use serde::Serialize;

use super::schedule::FrequencyUnit;

#[derive(db::FromRow, Serialize)]
pub struct RecurringRuleItem {
    pub id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    #[db(json)]
    pub tags: Vec<String>,
    pub frequency_unit: String,
    pub frequency_interval: i32,
    pub start_date: String,
    pub end_date: Option<String>,
    pub generated_until: Option<String>,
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

/// Rule snapshot locked with `FOR UPDATE` during lazy generation or edit catch-up.
#[derive(db::FromRow)]
pub struct RecurringRuleLockRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub category_id: Uuid,
    pub title: String,
    pub amount: String,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    #[db(json)]
    pub tags: Vec<String>,
    pub frequency_unit: String,
    pub frequency_interval: i32,
    pub start_date: Date,
    pub end_date: Option<Date>,
    pub generated_until: Option<Date>,
    pub version: String,
}

pub struct RecurringRuleWriteInput<'a> {
    pub title: &'a str,
    pub amount: &'a str,
    pub category_id: &'a str,
    pub frequency_unit: &'a str,
    pub frequency_interval: &'a str,
    pub start_date: &'a str,
    pub end_date: Option<&'a str>,
    pub note: Option<&'a str>,
    pub payment_method: Option<&'a str>,
    pub tags: &'a [String],
}

pub struct ValidatedRecurringRule {
    pub title: String,
    pub amount: String,
    pub category_id: Uuid,
    pub frequency_unit: FrequencyUnit,
    pub frequency_interval: i32,
    pub start_date: Date,
    pub end_date: Option<Date>,
    pub note: Option<String>,
    pub payment_method: Option<String>,
    pub tags: Vec<String>,
}
