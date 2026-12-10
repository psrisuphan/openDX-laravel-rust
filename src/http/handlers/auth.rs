use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{model::User, service};
use crate::http::handlers::transactions;

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    username: Option<String>,
    password: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInput {
    username: Option<String>,
    email: Option<String>,
    password: Option<String>,
    password_confirmation: Option<String>,
}

pub async fn home(auth: Auth<User>) -> laravel::Result<Redirect> {
    if auth.check().await? {
        Ok(Redirect::to("/transactions"))
    } else {
        Ok(Redirect::to("/login"))
    }
}

#[laravel::auth::page(login)]
pub async fn show_login() -> Page {
    inertia::render("Login", props! {})
}

pub async fn login(auth: Auth<User>, Valid(input): Valid<LoginInput>) -> laravel::Result<Redirect> {
    let user = service::authenticate(
        input.username.as_deref().unwrap_or_default(),
        input.password.as_deref().unwrap_or_default(),
    )
    .await?;

    auth.login(&user).await?;
    Ok(Redirect::intended(transactions::index, ()))
}

pub async fn show_register() -> Page {
    inertia::render("Register", props! {})
}

pub async fn register(auth: Auth<User>, Valid(input): Valid<RegisterInput>) -> laravel::Result<Redirect> {
    let user = service::register(
        input.username.as_deref().unwrap_or_default(),
        input.email.as_deref().unwrap_or_default(),
        input.password.as_deref().unwrap_or_default(),
        input.password_confirmation.as_deref().unwrap_or_default(),
    )
    .await?;

    auth.login(&user).await?;
    Ok(Redirect::to("/transactions"))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;
    Ok(Redirect::to("/login").with("status", "You have been logged out."))
}
