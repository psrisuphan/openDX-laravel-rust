use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::auth::model::User;
use crate::categories::{catalog, service};
use crate::http::middleware::REFRESH_CATEGORIES_KEY;

#[laravel::input]
#[validate(anyone)]
pub struct CategoryInput {
    name: Option<String>,
    #[validate(required)]
    icon: String,
    #[validate(required)]
    color: String,
}

pub async fn index(_user: Authenticated<User>) -> Page {
    inertia::render(
        "Categories",
        props! {
            icons => catalog::ICONS,
            colors => catalog::COLORS,
        },
    )
}

pub async fn store(user: Authenticated<User>, Valid(input): Valid<CategoryInput>) -> laravel::Result<Redirect> {
    save(user.id, None, input).await
}

pub async fn update(
    user: Authenticated<User>,
    Params(id): Params<Uuid>,
    Valid(input): Valid<CategoryInput>,
) -> laravel::Result<Redirect> {
    save(user.id, Some(id), input).await
}

async fn save(user_id: Uuid, id: Option<Uuid>, input: CategoryInput) -> laravel::Result<Redirect> {
    service::save(
        user_id,
        id,
        input.name.as_deref().unwrap_or_default(),
        &input.icon,
        &input.color,
    )
    .await?;
    Ok(Redirect::to("/categories").with(REFRESH_CATEGORIES_KEY, true))
}

pub async fn hide(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::set_hidden(user.id, id, true).await?;
    Ok(Redirect::to("/categories").with(REFRESH_CATEGORIES_KEY, true))
}

pub async fn unhide(user: Authenticated<User>, Params(id): Params<Uuid>) -> laravel::Result<Redirect> {
    service::set_hidden(user.id, id, false).await?;
    Ok(Redirect::to("/categories").with(REFRESH_CATEGORIES_KEY, true))
}
