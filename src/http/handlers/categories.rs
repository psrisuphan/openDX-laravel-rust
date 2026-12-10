use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::categories::{catalog, repository, service};
use crate::demo::USER_ID;

#[laravel::input]
#[validate(anyone)]
pub struct CategoryInput {
    name: Option<String>,
    #[validate(required)]
    icon: String,
    #[validate(required)]
    color: String,
}

pub async fn index() -> laravel::Result<Page> {
    let categories = repository::list(USER_ID).await?;
    Ok(inertia::render(
        "Categories",
        props! {
            categories,
            defaults => catalog::DEFAULTS,
            icons => catalog::ICONS,
            colors => catalog::COLORS,
        },
    ))
}

pub async fn store(Valid(input): Valid<CategoryInput>) -> laravel::Result<Redirect> {
    save(None, input).await
}

pub async fn update(Params(id): Params<Uuid>, Valid(input): Valid<CategoryInput>) -> laravel::Result<Redirect> {
    save(Some(id), input).await
}

async fn save(id: Option<Uuid>, input: CategoryInput) -> laravel::Result<Redirect> {
    service::save(
        USER_ID,
        id,
        input.name.as_deref().unwrap_or_default(),
        &input.icon,
        &input.color,
    )
    .await?;
    Ok(Redirect::to("/categories"))
}

pub async fn hide(Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::set_hidden(USER_ID, id, true).await?;
    Ok(Redirect::to("/categories"))
}

pub async fn unhide(Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::set_hidden(USER_ID, id, false).await?;
    Ok(Redirect::to("/categories"))
}
