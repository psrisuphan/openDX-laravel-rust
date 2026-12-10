use laravel::db::{self, seeder};

use crate::{categories, demo};

#[seeder(default)]
pub async fn database() -> laravel::Result<()> {
    if !demo::enabled() {
        return Err(laravel::Error::msg(
            "The demo seeder is available only in local and test environments.",
        ));
    }

    let id = demo::USER_ID;
    let inserted = db::query!(
        "INSERT INTO users (id, username, email, normalized_email, password_hash, created_at, updated_at)
        VALUES ({id}, 'demo', 'demo@opendx.invalid', 'demo@opendx.invalid', 'disabled', now(), now())
        ON CONFLICT (id) DO NOTHING RETURNING id"
    )
    .scalar::<laravel::str::Uuid>()
    .await?;

    if inserted.is_some() {
        categories::service::seed_defaults(id).await?;
    }
    Ok(())
}
