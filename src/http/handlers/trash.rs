use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::auth::model::User;
use crate::categories::catalog;
use crate::transactions::service;

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    let (timezone, items) = service::list_trash(user.id).await?;
    Ok(inertia::render(
        "Trash",
        props! {
            timezone,
            items,
            defaults => catalog::DEFAULTS,
        },
    ))
}

pub async fn restore(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::restore_from_trash(user.id, id).await?;
    Ok(Redirect::to("/trash"))
}

pub async fn destroy(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::hard_delete_from_trash(user.id, id).await?;
    Ok(Redirect::to("/trash"))
}

pub async fn empty(user: Authenticated<User>) -> laravel::Result<Redirect> {
    service::empty_trash(user.id).await?;
    Ok(Redirect::to("/trash"))
}
