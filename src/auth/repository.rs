use laravel::auth::UserProvider;
use laravel::container::singleton;
use laravel::db::{self, Transaction};
use laravel::hash::PasswordHash;
use laravel::str::Uuid;

use super::model::User;
use super::validation::normalize_username;

#[singleton]
pub struct Users;

impl UserProvider for Users {
    type User = User;

    async fn find(&self, id: &Uuid) -> laravel::Result<Option<User>> {
        find_by_id(*id).await
    }

    async fn find_for_login(&self, login: &str) -> laravel::Result<Option<User>> {
        find_by_username(&normalize_username(login)).await
    }

    async fn update_password(&self, user: &User, password: &PasswordHash) -> laravel::Result<()> {
        update_password_hash(user.id, password).await
    }

    async fn update_remember_token(&self, _user: &User, _token: &str) -> laravel::Result<()> {
        // openDX disables remember-me cookies (FR-AU-06); users has no remember_token column.
        Ok(())
    }
}

pub async fn find_by_id(id: Uuid) -> laravel::Result<Option<User>> {
    db::query!(
        "SELECT
            id,
            username,
            email,
            password_hash,
            timezone,
            failed_login_count,
            (lockout_end IS NOT NULL AND lockout_end > now()) AS is_locked
        FROM users
        WHERE id = {id}"
    )
    .select_one_as()
    .await
}

pub async fn find_by_username(username: &str) -> laravel::Result<Option<User>> {
    db::query!(
        "SELECT
            id,
            username,
            email,
            password_hash,
            timezone,
            failed_login_count,
            (lockout_end IS NOT NULL AND lockout_end > now()) AS is_locked
        FROM users
        WHERE username = {username}"
    )
    .select_one_as()
    .await
}

pub async fn exists_username(username: &str) -> laravel::Result<bool> {
    Ok(
        db::query!("SELECT EXISTS (SELECT 1 FROM users WHERE username = {username})")
            .scalar::<bool>()
            .await?
            .unwrap_or(false),
    )
}

pub async fn exists_normalized_email(normalized_email: &str) -> laravel::Result<bool> {
    Ok(
        db::query!("SELECT EXISTS (SELECT 1 FROM users WHERE normalized_email = {normalized_email})")
            .scalar::<bool>()
            .await?
            .unwrap_or(false),
    )
}

pub async fn create_user_in_tx(
    tx: &mut Transaction<'_>,
    id: Uuid,
    username: &str,
    email: &str,
    normalized_email: &str,
    password_hash: &PasswordHash,
) -> laravel::Result<()> {
    let hash = password_hash.as_str();
    db::query!(
        tx,
        "INSERT INTO users (id, username, email, normalized_email, password_hash, created_at, updated_at)
        VALUES ({id}, {username}, {email}, {normalized_email}, {hash}, now(), now())"
    )
    .insert()
    .await?;
    Ok(())
}

/// Records a failed login attempt per BR-10 (Figure 8) without modifying `updated_at` (`data-model.md`).
/// If a prior lockout has already expired, restarts counting at 1 and clears `lockout_end`.
pub async fn record_failed_login(user_id: Uuid) -> laravel::Result<()> {
    db::query!(
        "UPDATE users SET
            failed_login_count = CASE
                WHEN lockout_end IS NOT NULL AND lockout_end <= now() THEN 1
                ELSE failed_login_count + 1
            END,
            lockout_end = CASE
                WHEN lockout_end IS NOT NULL AND lockout_end <= now() THEN NULL
                WHEN failed_login_count + 1 >= 5 THEN now() + interval '5 minutes'
                ELSE NULL
            END
        WHERE id = {user_id}"
    )
    .update()
    .await?;
    Ok(())
}

/// Resets failed login tracking on successful login without modifying `updated_at` (`data-model.md`).
pub async fn reset_failed_logins(user_id: Uuid) -> laravel::Result<()> {
    db::query!(
        "UPDATE users SET failed_login_count = 0, lockout_end = NULL
        WHERE id = {user_id} AND (failed_login_count <> 0 OR lockout_end IS NOT NULL)"
    )
    .update()
    .await?;
    Ok(())
}

pub async fn update_password_hash(user_id: Uuid, password_hash: &PasswordHash) -> laravel::Result<()> {
    let hash = password_hash.as_str();
    db::query!(
        "UPDATE users SET password_hash = {hash}, updated_at = now()
        WHERE id = {user_id}"
    )
    .update()
    .await?;
    Ok(())
}

pub async fn delete_other_sessions(user_id: Uuid, keep_session_id: &str) -> laravel::Result<u64> {
    db::query!("DELETE FROM sessions WHERE user_id = {user_id} AND id <> {keep_session_id}")
        .delete()
        .await
}

pub async fn delete_all_sessions(user_id: Uuid) -> laravel::Result<u64> {
    db::query!("DELETE FROM sessions WHERE user_id = {user_id}")
        .delete()
        .await
}

pub async fn revoke_all_refresh_tokens(user_id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "UPDATE refresh_tokens SET revoked_at = now()
        WHERE user_id = {user_id} AND revoked_at IS NULL"
    )
    .update()
    .await
}

/// Lazy cleanup of stale refresh tokens (expired or revoked more than 1 day ago, per `data-model.md`).
pub async fn purge_stale_refresh_tokens(user_id: Uuid) -> laravel::Result<u64> {
    db::query!(
        "DELETE FROM refresh_tokens
        WHERE user_id = {user_id}
          AND (expires_at <= now() - interval '1 day' OR revoked_at <= now() - interval '1 day')"
    )
    .delete()
    .await
}

pub async fn delete_user(user_id: Uuid) -> laravel::Result<u64> {
    db::transaction(async |_tx| {
        // Delete transactions first so `recurring_rules` cascade cannot trigger ON DELETE SET NULL
        // on `recurring_rule_id` while `occurrence_date` is still non-NULL (DR-05).
        db::query!("DELETE FROM transactions WHERE user_id = {user_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM users WHERE id = {user_id}").delete().await
    })
    .await
}
