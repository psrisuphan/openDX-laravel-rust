use laravel::db::Transaction;
use laravel::str::Uuid;
use laravel::validation::invalid;
use laravel::{abort, db};

use super::{catalog, repository};

pub async fn seed_defaults(tx: &mut Transaction<'_>, user_id: Uuid) -> laravel::Result<()> {
    for category in catalog::DEFAULTS {
        repository::seed_default(tx, user_id, category).await?;
    }
    Ok(())
}

pub async fn save(user_id: Uuid, id: Option<Uuid>, input_name: &str, icon: &str, color: &str) -> laravel::Result<()> {
    let name = input_name.trim();
    if !catalog::ICONS.contains(&icon) {
        invalid!(icon => "Choose an icon from the list.");
    }
    if !catalog::COLORS.contains(&color) {
        invalid!(color => "Choose a color from the list.");
    }
    if name.chars().count() > 50 {
        invalid!(name => "Enter a name up to 50 characters.");
    }

    let result = if let Some(id) = id {
        let Some(category) = repository::find(user_id, id).await? else {
            abort!(404);
        };
        if name.is_empty() && category.key.is_none() {
            invalid!(name => "Enter a category name.");
        }
        let renamed = (!name.is_empty()).then_some(name);
        repository::update(user_id, id, renamed, icon, color).await.map(|_| ())
    } else {
        if name.is_empty() {
            invalid!(name => "Enter a category name.");
        }
        repository::create(user_id, name, &name.to_lowercase(), icon, color).await
    };

    if let Err(error) = &result
        && db::is_unique_violation(error)
    {
        let existing = repository::with_name(user_id, &name.to_lowercase()).await?;
        if existing.is_some_and(|category| category.is_hidden) {
            invalid!(name => "This name belongs to a hidden category. Unhide it below.");
        }
        invalid!(name => "A category already uses this name.");
    }

    result
}

pub async fn set_hidden(user_id: Uuid, id: Uuid, hidden: bool) -> laravel::Result<()> {
    if repository::set_hidden(user_id, id, hidden).await? == 0 {
        abort!(404);
    }
    Ok(())
}
