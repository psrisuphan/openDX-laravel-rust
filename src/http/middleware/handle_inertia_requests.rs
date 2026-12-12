use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::auth::model::{AuthUserProp, User};
use crate::categories::{catalog, repository as category_repository};
use crate::notifications::repository as notification_repository;

pub const REFRESH_CATEGORIES_KEY: &str = "_refresh_categories";

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = request.user::<User>().await?.as_ref().map(AuthUserProp::from);
        let user_id = user.as_ref().map(|u| u.id);
        let refresh_categories = request
            .session()
            .ok()
            .and_then(|session| session.get::<bool>(REFRESH_CATEGORIES_KEY))
            .unwrap_or(false);

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => props! {
                user,
            },
            defaults => inertia::once(async || catalog::DEFAULTS),
            categories => if let Some(user_id) = user_id {
                inertia::once(move || async move { category_repository::list(user_id).await })
                    .once_as(format!("categories:{user_id}"))
                    .fresh_if(refresh_categories)
            } else {
                inertia::null()
            },
            // Computed per rendered page (after handlers run) because auto-pay is time-based (BR-12, FR-NT-01).
            unreadNotificationsCount => if let Some(user_id) = user_id {
                inertia::lazy(move || async move { notification_repository::unread_count(user_id).await })
            } else {
                inertia::null()
            },
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
