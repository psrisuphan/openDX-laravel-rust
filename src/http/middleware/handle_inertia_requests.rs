use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::auth::model::{AuthUserProp, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = request.user::<User>().await?.as_ref().map(AuthUserProp::from);

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => props! {
                user,
            },
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
