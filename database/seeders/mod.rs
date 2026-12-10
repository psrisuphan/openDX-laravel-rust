use laravel::db::{self, seeder};

use crate::{auth, categories};

#[seeder(default)]
pub async fn database() -> laravel::Result<()> {
    if !matches!(laravel::config().app.env.as_str(), "local" | "testing") {
        return Err(laravel::Error::msg(
            "The demo seeder is available only in local and test environments.",
        ));
    }

    let Ok(password) = std::env::var("DEMO_PASSWORD") else {
        return Ok(());
    };
    if password.is_empty() {
        return Ok(());
    }

    if let Err(message) = auth::validation::validate_password(&password) {
        return Err(laravel::Error::msg(format!("DEMO_PASSWORD is invalid: {message}")));
    }

    let password_hash = auth::password::hash_password(password).await?;

    // One transaction so a failure never leaves the demo user without its default categories.
    db::transaction(async |tx| {
        let id = laravel::str::uuid7();
        let hash = password_hash.as_str();
        let inserted = db::query!(
            tx,
            "INSERT INTO users (id, username, email, normalized_email, password_hash, created_at, updated_at)
            VALUES ({id}, 'demo', 'demo@opendx.invalid', 'demo@opendx.invalid', {hash}, now(), now())
            ON CONFLICT (username) DO NOTHING RETURNING id"
        )
        .scalar::<laravel::str::Uuid>()
        .await?;

        if let Some(user_id) = inserted {
            categories::service::seed_defaults(tx, user_id).await?;
        }
        Ok(())
    })
    .await
}
