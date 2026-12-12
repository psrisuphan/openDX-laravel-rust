use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::auth::model::User;
use crate::recurring::{model::RecurringRuleWriteInput, service};
use crate::transactions::service as tx_service;

#[laravel::input]
#[validate(anyone)]
pub struct CreateRecurringRuleInput {
    title: Option<String>,
    amount: Option<String>,
    category_id: Option<String>,
    frequency_unit: Option<String>,
    frequency_interval: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    note: Option<String>,
    payment_method: Option<String>,
    #[serde(default)]
    tags: Vec<Option<String>>,
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateRecurringRuleInput {
    version: Option<String>,
    title: Option<String>,
    amount: Option<String>,
    category_id: Option<String>,
    frequency_unit: Option<String>,
    frequency_interval: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    note: Option<String>,
    payment_method: Option<String>,
    #[serde(default)]
    tags: Vec<Option<String>>,
}

fn flatten_tag_inputs(raw: Vec<Option<String>>) -> Vec<String> {
    raw.into_iter().map(Option::unwrap_or_default).collect()
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    service::generate_due_occurrences(user.id).await?;
    let timezone = tx_service::user_timezone(user.id).await?;
    let rules = service::list(user.id).await?;

    Ok(inertia::render(
        "Recurring",
        props! {
            timezone,
            rules,
        },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    let timezone = tx_service::user_timezone(user.id).await?;
    Ok(inertia::render(
        "RecurringForm",
        props! {
            timezone,
            rule => Option::<()>::None,
        },
    ))
}

pub async fn store(
    user: Authenticated<User>,
    Valid(input): Valid<CreateRecurringRuleInput>,
) -> laravel::Result<Redirect> {
    let tags = flatten_tag_inputs(input.tags);
    let write = RecurringRuleWriteInput {
        title: input.title.as_deref().unwrap_or_default(),
        amount: input.amount.as_deref().unwrap_or_default(),
        category_id: input.category_id.as_deref().unwrap_or_default(),
        frequency_unit: input.frequency_unit.as_deref().unwrap_or_default(),
        frequency_interval: input.frequency_interval.as_deref().unwrap_or_default(),
        start_date: input.start_date.as_deref().unwrap_or_default(),
        end_date: input.end_date.as_deref(),
        note: input.note.as_deref(),
        payment_method: input.payment_method.as_deref(),
        tags: &tags,
    };
    service::create(user.id, &write).await?;
    Ok(Redirect::to("/recurring").with("status", "Recurring rule created."))
}

pub async fn edit(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Page> {
    service::generate_due_occurrences(user.id).await?;
    let timezone = tx_service::user_timezone(user.id).await?;
    let rule = service::find(user.id, id).await?;

    Ok(inertia::render(
        "RecurringForm",
        props! {
            timezone,
            rule => Some(rule),
        },
    ))
}

pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<Uuid>,
    Valid(input): Valid<UpdateRecurringRuleInput>,
) -> laravel::Result<Redirect> {
    let tags = flatten_tag_inputs(input.tags);
    let write = RecurringRuleWriteInput {
        title: input.title.as_deref().unwrap_or_default(),
        amount: input.amount.as_deref().unwrap_or_default(),
        category_id: input.category_id.as_deref().unwrap_or_default(),
        frequency_unit: input.frequency_unit.as_deref().unwrap_or_default(),
        frequency_interval: input.frequency_interval.as_deref().unwrap_or_default(),
        start_date: input.start_date.as_deref().unwrap_or_default(),
        end_date: input.end_date.as_deref(),
        note: input.note.as_deref(),
        payment_method: input.payment_method.as_deref(),
        tags: &tags,
    };
    service::update(user.id, id, input.version.as_deref().unwrap_or_default(), &write).await?;
    Ok(Redirect::to("/recurring").with("status", "Recurring rule updated."))
}

pub async fn destroy(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::delete(user.id, id).await?;
    Ok(Redirect::to("/recurring").with("status", "Recurring rule deleted."))
}
