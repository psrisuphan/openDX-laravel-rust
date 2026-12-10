use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::categories::{self, catalog};
use crate::demo::USER_ID;
use crate::transactions::{repository, service};

#[laravel::input]
#[validate(anyone)]
pub struct CreateTransactionInput {
    title: Option<String>,
    amount: Option<String>,
    category_id: Option<String>,
    spent_at: Option<String>,
    note: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateTransactionInput {
    version: Option<String>,
    title: Option<String>,
    amount: Option<String>,
    category_id: Option<String>,
    spent_at: Option<String>,
    note: Option<String>,
}

#[laravel::auth::page(home)]
pub async fn index() -> laravel::Result<Page> {
    let data = service::list_active(USER_ID).await?;
    Ok(inertia::render(
        "Transactions",
        props! {
            timezone => data.timezone,
            transactions => data.transactions,
            dailyTotals => data.daily_totals,
            defaults => catalog::DEFAULTS,
        },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    let timezone = repository::user_timezone(USER_ID).await?;
    let categories = categories::repository::list_selectable(USER_ID, None).await?;
    Ok(inertia::render(
        "TransactionForm",
        props! {
            timezone,
            categories,
            defaults => catalog::DEFAULTS,
            transaction => Option::<()>::None,
        },
    ))
}

pub async fn store(Valid(input): Valid<CreateTransactionInput>) -> laravel::Result<Redirect> {
    service::create(
        USER_ID,
        input.title.as_deref().unwrap_or_default(),
        input.amount.as_deref().unwrap_or_default(),
        input.category_id.as_deref().unwrap_or_default(),
        input.spent_at.as_deref().unwrap_or_default(),
        input.note.as_deref(),
    )
    .await?;
    Ok(Redirect::to("/transactions"))
}

pub async fn show(Params(id): Params<Uuid>) -> laravel::Result<Page> {
    let timezone = repository::user_timezone(USER_ID).await?;
    let transaction = service::find_active(USER_ID, id).await?;
    Ok(inertia::render(
        "TransactionDetail",
        props! {
            timezone,
            transaction,
            defaults => catalog::DEFAULTS,
        },
    ))
}

pub async fn edit(Params(id): Params<Uuid>) -> laravel::Result<Page> {
    let timezone = repository::user_timezone(USER_ID).await?;
    let transaction = service::find_active(USER_ID, id).await?;
    let categories = categories::repository::list_selectable(USER_ID, Some(transaction.category_id)).await?;
    Ok(inertia::render(
        "TransactionForm",
        props! {
            timezone,
            categories,
            defaults => catalog::DEFAULTS,
            transaction => Some(transaction),
        },
    ))
}

pub async fn update(
    Params(id): Params<Uuid>,
    Valid(input): Valid<UpdateTransactionInput>,
) -> laravel::Result<Redirect> {
    service::update(
        USER_ID,
        id,
        input.version.as_deref().unwrap_or_default(),
        input.title.as_deref().unwrap_or_default(),
        input.amount.as_deref().unwrap_or_default(),
        input.category_id.as_deref().unwrap_or_default(),
        input.spent_at.as_deref().unwrap_or_default(),
        input.note.as_deref(),
    )
    .await?;
    Ok(Redirect::to(format!("/transactions/{id}")))
}

pub async fn destroy(Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::soft_delete(USER_ID, id).await?;
    Ok(Redirect::to("/transactions"))
}
