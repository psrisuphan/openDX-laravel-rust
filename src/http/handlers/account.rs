use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::session::Session;

use crate::auth::{model::User, service};

#[laravel::input]
#[validate(anyone)]
pub struct ChangePasswordInput {
    current_password: Option<String>,
    password: Option<String>,
    password_confirmation: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct DeleteAccountInput {
    password: Option<String>,
}

pub async fn show(_user: Authenticated<User>) -> Page {
    inertia::render("Account", props! {})
}

pub async fn update_password(
    user: Authenticated<User>,
    auth: Auth<User>,
    session: Session,
    Valid(input): Valid<ChangePasswordInput>,
) -> laravel::Result<Redirect> {
    let updated = service::change_password(
        &user,
        input.current_password.as_deref().unwrap_or_default(),
        input.password.as_deref().unwrap_or_default(),
        input.password_confirmation.as_deref().unwrap_or_default(),
    )
    .await?;

    // Regenerate current session with updated password fingerprint, then remove all other DB sessions (FR-AC-03).
    auth.login(&updated).await?;
    service::revoke_other_sessions(updated.id, &session.id()).await?;

    Ok(Redirect::to("/account").with("status", "Password updated. Other devices have been logged out."))
}

pub async fn logout_all(user: Authenticated<User>, auth: Auth<User>) -> laravel::Result<Redirect> {
    service::logout_all_devices(user.id).await?;
    auth.logout().await?;
    Ok(Redirect::to("/login").with("status", "Logged out from all devices."))
}

pub async fn destroy(
    user: Authenticated<User>,
    auth: Auth<User>,
    Valid(input): Valid<DeleteAccountInput>,
) -> laravel::Result<Redirect> {
    service::delete_account(&user, input.password.as_deref().unwrap_or_default()).await?;
    auth.logout().await?;
    Ok(Redirect::to("/login").with("status", "Your account has been permanently deleted."))
}
