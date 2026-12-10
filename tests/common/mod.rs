use app::auth::{model::User, service};
use laravel::db;
use laravel::str::Uuid;

pub const TEST_PASSWORD: &str = "ValidPassword1!";

pub async fn create_test_user(prefix: &str) -> User {
    let suffix = laravel::str::uuid7().simple().to_string()[..12].to_owned();
    let username = format!("{prefix}_{suffix}");
    let email = format!("{prefix}.{suffix}@example.com");
    service::register(&username, &email, TEST_PASSWORD, TEST_PASSWORD)
        .await
        .expect("test user registration should succeed")
}

pub async fn cleanup_user(user_id: Uuid) {
    db::query!("DELETE FROM users WHERE id = {user_id}")
        .delete()
        .await
        .unwrap();
}
