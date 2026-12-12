use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::auth::model::User;
use crate::notifications::service;

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    let (timezone, notifications) = service::open_notifications(user.id).await?;

    Ok(inertia::render(
        "Notifications",
        props! {
            timezone,
            notifications,
        },
    ))
}
