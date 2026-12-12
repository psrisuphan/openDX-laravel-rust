use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::auth::model::User;
use crate::reports::period::PeriodQueryInput;
use crate::transactions::service::{self, TransactionWriteInput};

fn flatten_tag_inputs(raw: Vec<Option<String>>) -> Vec<String> {
    raw.into_iter().map(Option::unwrap_or_default).collect()
}

#[laravel::query]
pub struct TransactionsQuery {
    period: Option<String>,
    date: Option<String>,
    from: Option<String>,
    to: Option<String>,
    q: Option<String>,
    tag: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct CreateTransactionInput {
    title: Option<String>,
    amount: Option<String>,
    category_id: Option<String>,
    spent_at: Option<String>,
    note: Option<String>,
    payment_method: Option<String>,
    #[serde(default)]
    tags: Vec<Option<String>>,
    attachment: Option<UploadedFile>,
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
    payment_method: Option<String>,
    #[serde(default)]
    tags: Vec<Option<String>>,
    attachment: Option<UploadedFile>,
    #[serde(default)]
    remove_attachment: bool,
}

#[laravel::auth::page(home)]
pub async fn index(user: Authenticated<User>, Query(query): Query<TransactionsQuery>) -> laravel::Result<Page> {
    let ctx = service::resolve_list_context(
        user.id,
        PeriodQueryInput {
            period: query.period.as_deref(),
            date: query.date.as_deref(),
            from: query.from.as_deref(),
            to: query.to.as_deref(),
        },
        query.q.as_deref(),
        query.tag.as_deref(),
    )
    .await?;

    let user_id = user.id;
    let range = ctx.range;
    let is_searching = ctx.active_search.is_some();
    let page_tz = ctx.timezone.clone();
    let page_search = ctx.active_search.clone();
    let totals_search = ctx.active_search;
    let page_tag = ctx.active_tag.clone();
    let totals_tag = ctx.active_tag.clone();

    Ok(inertia::render(
        "Transactions",
        props! {
            timezone => ctx.timezone,
            filters => ctx.filters,
            searchQuery => ctx.search_query,
            isSearching => is_searching,
            activeTag => ctx.active_tag,
            filterError => ctx.filter_error,
            searchError => ctx.search_error,
            tagError => ctx.tag_error,
            totals => inertia::lazy(move || async move {
                service::list_totals(user_id, &range, totals_search.as_deref(), totals_tag.as_deref()).await
            }),
            transactions => inertia::scroll_with(move || async move {
                service::list_page(user_id, &page_tz, &range, page_search.as_deref(), page_tag.as_deref()).await
            })
            .match_on("data.id"),
        },
    ))
}

pub async fn create(user: Authenticated<User>) -> laravel::Result<Page> {
    let timezone = service::user_timezone(user.id).await?;
    Ok(inertia::render(
        "TransactionForm",
        props! {
            timezone,
            transaction => Option::<()>::None,
        },
    ))
}

pub async fn store(
    user: Authenticated<User>,
    Valid(input): Valid<CreateTransactionInput>,
) -> laravel::Result<Redirect> {
    let tags = flatten_tag_inputs(input.tags);
    let write = TransactionWriteInput {
        title: input.title.as_deref().unwrap_or_default(),
        amount: input.amount.as_deref().unwrap_or_default(),
        category_id: input.category_id.as_deref().unwrap_or_default(),
        spent_at: input.spent_at.as_deref().unwrap_or_default(),
        note: input.note.as_deref(),
        payment_method: input.payment_method.as_deref(),
        tags: &tags,
    };
    service::create(user.id, &write, input.attachment.as_ref()).await?;
    Ok(Redirect::to("/transactions"))
}

pub async fn show(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Page> {
    let timezone = service::user_timezone(user.id).await?;
    let transaction = service::find_active(user.id, id).await?;
    Ok(inertia::render(
        "TransactionDetail",
        props! {
            timezone,
            transaction,
        },
    ))
}

pub async fn edit(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Page> {
    let timezone = service::user_timezone(user.id).await?;
    let transaction = service::find_active(user.id, id).await?;
    Ok(inertia::render(
        "TransactionForm",
        props! {
            timezone,
            transaction => Some(transaction),
        },
    ))
}

pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<Uuid>,
    Valid(input): Valid<UpdateTransactionInput>,
) -> laravel::Result<Redirect> {
    let tags = flatten_tag_inputs(input.tags);
    let write = TransactionWriteInput {
        title: input.title.as_deref().unwrap_or_default(),
        amount: input.amount.as_deref().unwrap_or_default(),
        category_id: input.category_id.as_deref().unwrap_or_default(),
        spent_at: input.spent_at.as_deref().unwrap_or_default(),
        note: input.note.as_deref(),
        payment_method: input.payment_method.as_deref(),
        tags: &tags,
    };
    service::update(
        user.id,
        id,
        input.version.as_deref().unwrap_or_default(),
        &write,
        input.attachment.as_ref(),
        input.remove_attachment,
    )
    .await?;
    Ok(Redirect::to(format!("/transactions/{id}")))
}

pub async fn destroy(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::soft_delete(user.id, id).await?;
    Ok(Redirect::to("/transactions"))
}
