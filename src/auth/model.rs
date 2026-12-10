use laravel::auth::Authenticatable;
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::str::Uuid;
use serde::Serialize;

#[derive(Clone, db::FromRow)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub password_hash: PasswordHash,
    pub timezone: String,
    pub failed_login_count: i32,
    pub is_locked: bool,
}

impl Authenticatable for User {
    type Id = Uuid;

    const LOGIN_FIELD: &'static str = "username";

    fn auth_id(&self) -> Uuid {
        self.id
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        Some(&self.password_hash)
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

/// Safe public user representation shared with Inertia views (never includes `password_hash`).
#[derive(Clone, Serialize)]
pub struct AuthUserProp {
    pub id: Uuid,
    pub username: String,
    pub email: String,
}

impl From<&User> for AuthUserProp {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            username: user.username.clone(),
            email: user.email.clone(),
        }
    }
}
