use laravel::db::{self, Transaction};
use laravel::str::Uuid;

use super::{catalog::DefaultCategory, model::Category};

pub async fn list(user_id: Uuid) -> laravel::Result<Vec<Category>> {
    db::query!(
        "SELECT id, key, name, icon, color, is_hidden FROM categories
        WHERE user_id = {user_id} ORDER BY COALESCE(name, key), id"
    )
    .select_as()
    .await
}

pub async fn list_selectable(user_id: Uuid, include_id: Option<Uuid>) -> laravel::Result<Vec<Category>> {
    db::query!(
        "SELECT id, key, name, icon, color, is_hidden FROM categories
        WHERE user_id = {user_id} AND (NOT is_hidden OR id = {include_id})
        ORDER BY COALESCE(name, key), id"
    )
    .select_as()
    .await
}

pub async fn find(user_id: Uuid, id: Uuid) -> laravel::Result<Option<Category>> {
    db::query!(
        "SELECT id, key, name, icon, color, is_hidden FROM categories
        WHERE user_id = {user_id} AND id = {id}"
    )
    .select_one_as()
    .await
}

pub async fn with_name(user_id: Uuid, normalized: &str) -> laravel::Result<Option<Category>> {
    db::query!(
        "SELECT id, key, name, icon, color, is_hidden FROM categories
        WHERE user_id = {user_id} AND normalized_name = {normalized}"
    )
    .select_one_as()
    .await
}

pub async fn create(user_id: Uuid, name: &str, normalized: &str, icon: &str, color: &str) -> laravel::Result<()> {
    let id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO categories (id, user_id, name, normalized_name, icon, color, created_at, updated_at)
        VALUES ({id}, {user_id}, {name}, {normalized}, {icon}, {color}, now(), now())"
    )
    .insert()
    .await?;
    Ok(())
}

pub async fn update(user_id: Uuid, id: Uuid, name: Option<&str>, icon: &str, color: &str) -> laravel::Result<u64> {
    let normalized = name.map(str::to_lowercase);
    db::query!(
        "UPDATE categories SET
            key = CASE WHEN {name}::text IS NULL THEN key ELSE NULL END,
            name = COALESCE({name}, name), normalized_name = COALESCE({normalized}, normalized_name),
            icon = {icon}, color = {color}, updated_at = now()
        WHERE user_id = {user_id} AND id = {id}"
    )
    .update()
    .await
}

pub async fn set_hidden(user_id: Uuid, id: Uuid, hidden: bool) -> laravel::Result<u64> {
    db::query!(
        "UPDATE categories SET is_hidden = {hidden}, updated_at = now()
        WHERE user_id = {user_id} AND id = {id}"
    )
    .update()
    .await
}

pub async fn seed_default(tx: &mut Transaction<'_>, user_id: Uuid, category: &DefaultCategory) -> laravel::Result<()> {
    let id = laravel::str::uuid7();
    db::query!(
        tx,
        "INSERT INTO categories (id, user_id, key, icon, color, created_at, updated_at)
        VALUES ({id}, {user_id}, {category.key}, {category.key}, {category.color}, now(), now())
        ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;
    Ok(())
}
