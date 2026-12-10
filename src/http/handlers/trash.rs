use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::categories::catalog;
use crate::demo::USER_ID;
use crate::transactions::service;

pub async fn index() -> laravel::Result<Page> {
    let (timezone, items) = service::list_trash(USER_ID).await?;
    Ok(inertia::render(
        "Trash",
        props! {
            timezone,
            items,
            defaults => catalog::DEFAULTS,
        },
    ))
}

pub async fn restore(Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::restore_from_trash(USER_ID, id).await?;
    Ok(Redirect::to("/trash"))
}

pub async fn destroy(Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::hard_delete_from_trash(USER_ID, id).await?;
    Ok(Redirect::to("/trash"))
}

pub async fn empty() -> laravel::Result<Redirect> {
    service::empty_trash(USER_ID).await?;
    Ok(Redirect::to("/trash"))
}
