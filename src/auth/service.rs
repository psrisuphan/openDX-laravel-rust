use laravel::db;
use laravel::str::Uuid;
use laravel::validation::{InvalidInput, invalid};

use crate::{attachments, categories, recurring, transactions};

use super::{model::User, password, repository, validation};

const INVALID_CREDENTIALS_MESSAGE: &str = "Invalid username or password.";

pub async fn register(
    raw_username: &str,
    raw_email: &str,
    raw_password: &str,
    raw_password_confirmation: &str,
) -> laravel::Result<User> {
    let mut errors = InvalidInput::new();

    let username = match validation::validate_username(raw_username) {
        Ok(value) => Some(value),
        Err(message) => {
            errors.add("username", message);
            None
        }
    };
    let email = match validation::validate_email(raw_email) {
        Ok(value) => Some(value),
        Err(message) => {
            errors.add("email", message);
            None
        }
    };
    if let Err(message) = validation::validate_password(raw_password) {
        errors.add("password", message);
    } else if let Err(message) = validation::validate_password_confirmation(raw_password, raw_password_confirmation) {
        errors.add("password_confirmation", message);
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    let username = username.expect("validated username");
    let (display_email, normalized_email) = email.expect("validated email");

    if repository::exists_username(&username).await? {
        errors.add("username", "This username is already taken.");
    }
    if repository::exists_normalized_email(&normalized_email).await? {
        errors.add("email", "This email address is already registered.");
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let password_hash = password::hash_password(raw_password.to_owned()).await?;
    let user_id = laravel::str::uuid7();

    let insert_result = db::transaction(async |tx| {
        repository::create_user_in_tx(
            tx,
            user_id,
            &username,
            &display_email,
            &normalized_email,
            &password_hash,
        )
        .await?;
        categories::service::seed_defaults(tx, user_id).await?;
        Ok(())
    })
    .await;

    if let Err(error) = insert_result {
        if db::is_unique_violation(&error) {
            if repository::exists_username(&username).await? {
                invalid!(username => "This username is already taken.");
            }
            if repository::exists_normalized_email(&normalized_email).await? {
                invalid!(email => "This email address is already registered.");
            }
            invalid!(username => "An account with these details already exists.");
        }
        return Err(error);
    }

    repository::find_by_id(user_id)
        .await?
        .ok_or_else(|| laravel::Error::msg("newly created user could not be loaded"))
}

pub async fn authenticate(raw_username: &str, raw_password: &str) -> laravel::Result<User> {
    let username = validation::normalize_username(raw_username);
    if username.is_empty() || raw_password.is_empty() {
        invalid!(username => INVALID_CREDENTIALS_MESSAGE);
    }

    let Some(user) = repository::find_by_username(&username).await? else {
        password::dummy_verify(raw_password.to_owned()).await;
        invalid!(username => INVALID_CREDENTIALS_MESSAGE);
    };

    if user.is_locked {
        password::dummy_verify(raw_password.to_owned()).await;
        invalid!(username => INVALID_CREDENTIALS_MESSAGE);
    }

    if !password::verify_password(raw_password.to_owned(), user.password_hash.clone()).await {
        repository::record_failed_login(user.id).await?;
        invalid!(username => INVALID_CREDENTIALS_MESSAGE);
    }

    repository::reset_failed_logins(user.id).await?;

    // Lazy processing on login (BR-06): generate recurring occurrences, purge expired 7-day trash
    // (including attachments), and purge stale refresh tokens. Non-fatal so cleanup/generation
    // failures never block login, logged without sensitive user data.
    if let Err(error) = recurring::service::generate_due_occurrences(user.id).await {
        tracing::warn!(user_id = %user.id, %error, "lazy recurring generation on login failed");
    }
    if let Err(error) = transactions::service::purge_expired_trash(user.id).await {
        tracing::warn!(user_id = %user.id, %error, "lazy trash purge on login failed");
    }
    if let Err(error) = repository::purge_stale_refresh_tokens(user.id).await {
        tracing::warn!(user_id = %user.id, %error, "lazy refresh token purge on login failed");
    }

    Ok(user)
}

pub async fn change_password(
    user: &User,
    current_password: &str,
    new_password: &str,
    new_password_confirmation: &str,
) -> laravel::Result<User> {
    if current_password.is_empty()
        || !password::verify_password(current_password.to_owned(), user.password_hash.clone()).await
    {
        invalid!(current_password => "The current password is incorrect.");
    }

    if let Err(message) = validation::validate_password(new_password) {
        invalid!(password => message);
    }
    if let Err(message) = validation::validate_password_confirmation(new_password, new_password_confirmation) {
        invalid!(password_confirmation => message);
    }

    let new_hash = password::hash_password(new_password.to_owned()).await?;
    repository::update_password_hash(user.id, &new_hash).await?;
    repository::revoke_all_refresh_tokens(user.id).await?;

    repository::find_by_id(user.id)
        .await?
        .ok_or_else(|| laravel::Error::msg("updated user could not be loaded"))
}

pub async fn revoke_other_sessions(user_id: Uuid, current_session_id: &str) -> laravel::Result<()> {
    repository::delete_other_sessions(user_id, current_session_id).await?;
    Ok(())
}

pub async fn logout_all_devices(user_id: Uuid) -> laravel::Result<()> {
    repository::delete_all_sessions(user_id).await?;
    repository::revoke_all_refresh_tokens(user_id).await?;
    Ok(())
}

pub async fn delete_account(user: &User, current_password: &str) -> laravel::Result<()> {
    if current_password.is_empty()
        || !password::verify_password(current_password.to_owned(), user.password_hash.clone()).await
    {
        invalid!(password => "The password is incorrect.");
    }

    // 1. Delete user in PostgreSQL (cascades sessions, refresh_tokens, categories, transactions, attachments).
    // 2. Delete all stored receipt objects under `{user_id}/` best-effort (FR-AC-04, BR-13).
    repository::delete_user(user.id).await?;
    attachments::storage::delete_user_directory_best_effort(user.id).await;
    Ok(())
}
