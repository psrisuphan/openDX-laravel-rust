use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::model::User;
use crate::settings::service;
use crate::transactions;

#[laravel::input]
#[validate(anyone)]
pub struct UpdateTimezoneInput {
    timezone: Option<String>,
}

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let timezone = transactions::service::user_timezone(user.id).await?;
    Ok(inertia::render("Settings", props! { timezone }))
}

pub async fn update_timezone(
    user: Authenticated<User>,
    Valid(input): Valid<UpdateTimezoneInput>,
) -> laravel::Result<Redirect> {
    service::update_timezone(user.id, input.timezone.as_deref().unwrap_or_default()).await?;
    Ok(Redirect::to("/settings").with("status", "Timezone updated."))
}
