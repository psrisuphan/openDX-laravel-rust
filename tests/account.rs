mod common;

use std::net::{IpAddr, Ipv4Addr};

use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::Serialize;

use common::{TEST_PASSWORD, cleanup_user, create_test_user};

#[derive(Serialize)]
struct LoginPayload<'a> {
    username: &'a str,
    password: &'a str,
}

#[derive(Serialize)]
struct ChangePasswordPayload<'a> {
    current_password: &'a str,
    password: &'a str,
    password_confirmation: &'a str,
}

#[derive(Serialize)]
struct DeleteAccountPayload<'a> {
    password: &'a str,
}

#[tokio::test]
async fn change_password_keeps_current_device_and_revokes_other_sessions_and_refresh_tokens() {
    let app = app::testing::configure()
        .with_envs([("SESSION_DRIVER", "database")])
        .create();

    app.scope(async || {
        let user = create_test_user("chpw").await;
        let ip_a = IpAddr::V4(Ipv4Addr::new(10, 10, 1, 1));
        let ip_b = IpAddr::V4(Ipv4Addr::new(10, 10, 1, 2));

        // Log in on Device A and Device B
        let dev_a = app
            .post("/login")
            .with_ip(ip_a)
            .json(&LoginPayload {
                username: &user.username,
                password: TEST_PASSWORD,
            })
            .await;
        dev_a.assert_redirect_to("/transactions").assert_authenticated();

        let dev_b = app
            .post("/login")
            .with_ip(ip_b)
            .json(&LoginPayload {
                username: &user.username,
                password: TEST_PASSWORD,
            })
            .await;
        dev_b.assert_redirect_to("/transactions").assert_authenticated();

        // Seed an active .NET refresh token to prove cross-edition revocation (shared-database.md §2)
        let rt_id = laravel::str::uuid7();
        let rt_session = laravel::str::uuid7();
        let rt_hash = format!("chpw-rt-{rt_id}");
        db::query!(
            "INSERT INTO refresh_tokens (id, user_id, session_id, token_hash, expires_at, created_at)
            VALUES ({rt_id}, {user.id}, {rt_session}, {rt_hash}, now() + interval '30 days', now())"
        )
        .insert()
        .await
        .unwrap();

        let sessions_before: i64 = db::query!("SELECT COUNT(*) FROM sessions WHERE user_id = {user.id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(sessions_before, 2);

        // Wrong current_password fails without flashing password fields (FR-AC-03, NFR-13)
        app.put("/account/password")
            .with_cookies_from(&dev_a)
            .json(&ChangePasswordPayload {
                current_password: "WrongPassword1!",
                password: "NewPassword2@",
                password_confirmation: "NewPassword2@",
            })
            .await
            .assert_invalid(&["current_password"])
            .assert_session_missing_input("current_password")
            .assert_session_missing_input("password")
            .assert_session_missing_input("password_confirmation");

        // Valid change password on Device A (FR-AC-03)
        let new_password = "NewPassword2@";
        let changed = app
            .put("/account/password")
            .with_cookies_from(&dev_a)
            .json(&ChangePasswordPayload {
                current_password: TEST_PASSWORD,
                password: new_password,
                password_confirmation: new_password,
            })
            .await;
        changed.assert_redirect_to("/account").assert_authenticated();

        // Exactly 1 session remains in PostgreSQL (Device A's regenerated session)
        let sessions_after: i64 = db::query!("SELECT COUNT(*) FROM sessions WHERE user_id = {user.id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(sessions_after, 1);

        // Device A continues working with its updated cookie
        app.get("/account").with_cookies_from(&changed).await.assert_ok();

        // Device B is immediately logged out and redirected to /login
        app.get("/transactions")
            .with_cookies_from(&dev_b)
            .await
            .assert_redirect_to("/login");

        // Active refresh token was revoked
        let revoked: bool = db::query!("SELECT revoked_at IS NOT NULL FROM refresh_tokens WHERE id = {rt_id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        assert!(revoked, "change password must revoke .NET refresh_tokens");

        // Old password no longer works; new password works
        let ip_c = IpAddr::V4(Ipv4Addr::new(10, 10, 1, 3));
        app.post("/login")
            .with_ip(ip_c)
            .json(&LoginPayload {
                username: &user.username,
                password: TEST_PASSWORD,
            })
            .await
            .assert_invalid(&["username"]);

        app.post("/login")
            .with_ip(ip_c)
            .json(&LoginPayload {
                username: &user.username,
                password: new_password,
            })
            .await
            .assert_redirect_to("/transactions")
            .assert_authenticated();

        cleanup_user(user.id).await;
    })
    .await;
}

#[tokio::test]
async fn logout_all_devices_and_delete_account_revoke_all_sessions_and_cascade_data() {
    let app = app::testing::configure()
        .with_envs([("SESSION_DRIVER", "database")])
        .create();

    app.scope(async || {
        let _disk = laravel::storage::fake("local").unwrap();
        let user = create_test_user("accmgmt").await;
        let ip_a = IpAddr::V4(Ipv4Addr::new(10, 10, 2, 1));
        let ip_b = IpAddr::V4(Ipv4Addr::new(10, 10, 2, 2));

        let dev_a = app
            .post("/login")
            .with_ip(ip_a)
            .json(&LoginPayload {
                username: &user.username,
                password: TEST_PASSWORD,
            })
            .await;
        dev_a.assert_redirect_to("/transactions");

        let dev_b = app
            .post("/login")
            .with_ip(ip_b)
            .json(&LoginPayload {
                username: &user.username,
                password: TEST_PASSWORD,
            })
            .await;
        dev_b.assert_redirect_to("/transactions");

        let rt_id = laravel::str::uuid7();
        let rt_session = laravel::str::uuid7();
        let rt_hash = format!("logoutall-rt-{rt_id}");
        db::query!(
            "INSERT INTO refresh_tokens (id, user_id, session_id, token_hash, expires_at, created_at)
            VALUES ({rt_id}, {user.id}, {rt_session}, {rt_hash}, now() + interval '30 days', now())"
        )
        .insert()
        .await
        .unwrap();

        // Logout all devices (FR-AC-02)
        app.post("/account/logout-all")
            .with_cookies_from(&dev_a)
            .await
            .assert_redirect_to("/login")
            .assert_guest();

        let sessions_remaining: i64 = db::query!("SELECT COUNT(*) FROM sessions WHERE user_id = {user.id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(sessions_remaining, 0);

        let rt_revoked: bool = db::query!("SELECT revoked_at IS NOT NULL FROM refresh_tokens WHERE id = {rt_id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        assert!(rt_revoked);

        // Device B is immediately redirected to /login
        app.get("/transactions")
            .with_cookies_from(&dev_b)
            .await
            .assert_redirect_to("/login");

        // Log back in and create an expense so we can test permanent account deletion cascade (FR-AC-04, BR-13)
        let dev_c = app
            .post("/login")
            .with_ip(IpAddr::V4(Ipv4Addr::new(10, 10, 2, 3)))
            .json(&LoginPayload {
                username: &user.username,
                password: TEST_PASSWORD,
            })
            .await;
        dev_c.assert_redirect_to("/transactions");

        let cat_id: Uuid = db::query!("SELECT id FROM categories WHERE user_id = {user.id} LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        let tx_id = laravel::str::uuid7();
        db::query!(
            "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
            VALUES ({tx_id}, {user.id}, {cat_id}, 'Before Delete', 99.00, now(), now(), now())"
        )
        .insert()
        .await
        .unwrap();

        // Wrong password rejected on account delete
        app.delete("/account")
            .with_cookies_from(&dev_c)
            .json(&DeleteAccountPayload {
                password: "WrongPassword1!",
            })
            .await
            .assert_invalid(&["password"])
            .assert_session_missing_input("password");

        // Valid password permanently deletes user and cascades all owned rows (FR-AC-04, BR-13)
        app.delete("/account")
            .with_cookies_from(&dev_c)
            .json(&DeleteAccountPayload {
                password: TEST_PASSWORD,
            })
            .await
            .assert_redirect_to("/login")
            .assert_guest();

        let user_exists: bool = db::query!("SELECT EXISTS (SELECT 1 FROM users WHERE id = {user.id})")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        let cat_count: i64 = db::query!("SELECT COUNT(*) FROM categories WHERE user_id = {user.id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        let tx_count: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE user_id = {user.id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        let sess_count: i64 = db::query!("SELECT COUNT(*) FROM sessions WHERE user_id = {user.id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        let rt_count: i64 = db::query!("SELECT COUNT(*) FROM refresh_tokens WHERE user_id = {user.id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();

        assert!(!user_exists);
        assert_eq!(cat_count, 0);
        assert_eq!(tx_count, 0);
        assert_eq!(sess_count, 0);
        assert_eq!(rt_count, 0);
    })
    .await;
}

#[laravel::test]
async fn guests_are_redirected_and_users_are_strictly_isolated(app: Application) {
    // Guests redirected to /login on all protected pages
    for path in ["/transactions", "/categories", "/trash", "/account"] {
        app.get(path).await.assert_redirect_to("/login");
    }

    let user_a = create_test_user("iso_a").await;
    let user_b = create_test_user("iso_b").await;

    // Logged-in user redirected to /transactions from /, /login, /register
    app.get("/")
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/transactions");
    app.get("/login")
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/transactions");
    app.get("/register")
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/transactions");

    // Seed category & transactions (one active, one in Trash) owned by User A
    let cat_a: Uuid = db::query!("SELECT id FROM categories WHERE user_id = {user_a.id} LIMIT 1")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    let active_tx_a = laravel::str::uuid7();
    let trashed_tx_a = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
        VALUES ({active_tx_a}, {user_a.id}, {cat_a}, 'User A Secret Expense', 500.00, now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, deleted_at, created_at, updated_at)
        VALUES ({trashed_tx_a}, {user_a.id}, {cat_a}, 'User A Trashed Expense', 250.00, now(), now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // User B cannot see or mutate User A's data (BR-07, FR-AU-05)
    let list_b = app.get("/transactions").acting_as(&user_b).await;
    list_b.assert_ok();
    assert!(!list_b.text().contains("User A Secret Expense"));

    app.get(format!("/transactions/{active_tx_a}"))
        .acting_as(&user_b)
        .await
        .assert_not_found();
    app.delete(format!("/transactions/{active_tx_a}"))
        .acting_as(&user_b)
        .await
        .assert_not_found();
    app.post(format!("/categories/{cat_a}/hide"))
        .acting_as(&user_b)
        .await
        .assert_not_found();
    app.post(format!("/trash/{trashed_tx_a}/restore"))
        .acting_as(&user_b)
        .await
        .assert_not_found();
    app.delete(format!("/trash/{trashed_tx_a}"))
        .acting_as(&user_b)
        .await
        .assert_not_found();

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}

#[laravel::test]
async fn password_confirmation_forms_are_rate_limited_per_user(app: Application) {
    let user = create_test_user("pwthrottle").await;

    // Empty passwords are rejected before PBKDF2 runs, so all 10 requests land well inside one
    // refill interval of the 10/min bucket (slow hashing would let tokens refill mid-test).
    for _ in 0..5 {
        app.put("/account/password")
            .acting_as(&user)
            .json(&ChangePasswordPayload {
                current_password: "",
                password: "AnotherValid2@",
                password_confirmation: "AnotherValid2@",
            })
            .await
            .assert_invalid(&["current_password"]);
        app.delete("/account")
            .acting_as(&user)
            .json(&DeleteAccountPayload { password: "" })
            .await
            .assert_invalid(&["password"]);
    }

    // Both routes share the exhausted bucket, even with the correct password (BR-10 for password re-checks)
    app.delete("/account")
        .acting_as(&user)
        .json(&DeleteAccountPayload {
            password: TEST_PASSWORD,
        })
        .await
        .assert_status(429);
    app.put("/account/password")
        .acting_as(&user)
        .json(&ChangePasswordPayload {
            current_password: TEST_PASSWORD,
            password: "AnotherValid2@",
            password_confirmation: "AnotherValid2@",
        })
        .await
        .assert_status(429);

    // Neither blocked request deleted the account
    let still_exists: bool = db::query!("SELECT EXISTS (SELECT 1 FROM users WHERE id = {user.id})")
        .scalar()
        .await
        .unwrap()
        .unwrap_or(false);
    assert!(still_exists);

    cleanup_user(user.id).await;
}
