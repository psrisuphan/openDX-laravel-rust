use std::net::{IpAddr, Ipv4Addr};

use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
struct RegisterPayload<'a> {
    username: &'a str,
    email: &'a str,
    password: &'a str,
    password_confirmation: &'a str,
}

#[derive(Serialize)]
struct LoginPayload<'a> {
    username: &'a str,
    password: &'a str,
}

fn unique_suffix() -> String {
    // The last 12 hex digits of a UUID v7 are random; the first 12 are only the millisecond timestamp.
    let simple = laravel::str::uuid7().simple().to_string();
    simple[simple.len() - 12..].to_owned()
}

async fn cleanup_user_by_username(username: &str) {
    db::query!("DELETE FROM users WHERE username = {username}")
        .delete()
        .await
        .unwrap();
}

#[laravel::test]
async fn registration_creates_user_with_default_categories_and_enforces_uniqueness(app: Application) {
    let suffix = unique_suffix();
    let mixed_username = format!("User_{suffix}");
    let normalized_username = mixed_username.to_ascii_lowercase();
    let email = format!("Test.{suffix}@Example.COM");
    let password = "รหัสผ่านยาวมากทดสอบภาษาไทยเกิน72ไบต์Ab1!";
    assert!(password.len() > 72);

    // Invalid password never flashes password fields (NFR-13)
    app.post("/register")
        .json(&RegisterPayload {
            username: &mixed_username,
            email: &email,
            password: "weak",
            password_confirmation: "weak",
        })
        .await
        .assert_invalid(&["password"])
        .assert_session_missing_input("password")
        .assert_session_missing_input("password_confirmation");

    // Valid registration creates user + 12 default categories and logs user in (FR-AU-01, FR-AU-04)
    app.post("/register")
        .json(&RegisterPayload {
            username: &mixed_username,
            email: &email,
            password,
            password_confirmation: password,
        })
        .await
        .assert_redirect_to("/transactions")
        .assert_authenticated();

    let user_id: Uuid = db::query!("SELECT id FROM users WHERE username = {normalized_username}")
        .scalar()
        .await
        .unwrap()
        .expect("registered user should exist");

    let category_count: i64 = db::query!("SELECT COUNT(*) FROM categories WHERE user_id = {user_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(category_count, 12);

    // Duplicate username & email rejected case-insensitively (FR-AU-02, FR-VA-07, FR-VA-10)
    app.post("/register")
        .json(&RegisterPayload {
            username: &normalized_username.to_uppercase(),
            email: &email.to_lowercase(),
            password,
            password_confirmation: password,
        })
        .await
        .assert_invalid(&["username", "email"]);

    cleanup_user_by_username(&normalized_username).await;
}

#[laravel::test]
async fn login_lockout_lifecycle_and_lazy_cleanup_follow_br_10_and_br_06(app: Application) {
    let suffix = unique_suffix();
    let username = format!("lock_{suffix}");
    let email = format!("lock.{suffix}@example.com");
    let password = "ValidPassword1!";
    let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 1, 10));

    app.post("/register")
        .json(&RegisterPayload {
            username: &username,
            email: &email,
            password,
            password_confirmation: password,
        })
        .await
        .assert_redirect_to("/transactions");

    let user_id: Uuid = db::query!("SELECT id FROM users WHERE username = {username}")
        .scalar()
        .await
        .unwrap()
        .unwrap();

    let initial_updated_at: String =
        db::query!("SELECT to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') FROM users WHERE id = {user_id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();

    // 4 wrong attempts increment failed_login_count without locking (BR-10)
    for attempt in 1..=4 {
        app.post("/login")
            .with_ip(ip)
            .json(&LoginPayload {
                username: &username,
                password: "WrongPassword1!",
            })
            .await
            .assert_invalid_messages(&[("username", "Invalid username or password.")])
            .assert_session_missing_input("password");

        let (count, locked): (i32, bool) = db::query!(
            "SELECT failed_login_count, (lockout_end IS NOT NULL AND lockout_end > now())
            FROM users WHERE id = {user_id}"
        )
        .select_one_as()
        .await
        .unwrap()
        .unwrap();
        assert_eq!(count, attempt);
        assert!(!locked);
    }

    // 5th wrong attempt locks the account for 5 minutes without changing updated_at
    app.post("/login")
        .with_ip(ip)
        .json(&LoginPayload {
            username: &username,
            password: "WrongPassword1!",
        })
        .await
        .assert_invalid_messages(&[("username", "Invalid username or password.")]);

    let (count, locked, updated_at_after_lock): (i32, bool, String) = db::query!(
        "SELECT
            failed_login_count,
            (lockout_end IS NOT NULL AND lockout_end > now()),
            to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')
        FROM users WHERE id = {user_id}"
    )
    .select_one_as()
    .await
    .unwrap()
    .unwrap();
    assert_eq!(count, 5);
    assert!(locked);
    assert_eq!(updated_at_after_lock, initial_updated_at);

    // Even the CORRECT password fails while locked, with the exact same generic message
    app.post("/login")
        .with_ip(ip)
        .json(&LoginPayload {
            username: &username,
            password,
        })
        .await
        .assert_invalid_messages(&[("username", "Invalid username or password.")])
        .assert_guest();

    // Expire the lockout, then fail once: counter must restart at 1 and NOT immediately re-lock (Figure 8)
    db::query!("UPDATE users SET lockout_end = now() - interval '1 second' WHERE id = {user_id}")
        .update()
        .await
        .unwrap();

    app.post("/login")
        .with_ip(ip)
        .json(&LoginPayload {
            username: &username,
            password: "WrongPassword1!",
        })
        .await
        .assert_invalid(&["username"]);

    let (count_after_expiry, locked_after_expiry): (i32, bool) = db::query!(
        "SELECT failed_login_count, (lockout_end IS NOT NULL AND lockout_end > now())
        FROM users WHERE id = {user_id}"
    )
    .select_one_as()
    .await
    .unwrap()
    .unwrap();
    assert_eq!(count_after_expiry, 1);
    assert!(!locked_after_expiry);

    // Seed expired trash (>7d) and stale/fresh refresh tokens to verify lazy cleanup on login (BR-06)
    let category_id: Uuid = db::query!("SELECT id FROM categories WHERE user_id = {user_id} LIMIT 1")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    let expired_tx_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, deleted_at, created_at, updated_at)
        VALUES ({expired_tx_id}, {user_id}, {category_id}, 'Old Trash', 10.00, now() - interval '9 days', now() - interval '8 days', now() - interval '9 days', now() - interval '8 days')"
    )
    .insert()
    .await
    .unwrap();

    let stale_token_id = laravel::str::uuid7();
    let fresh_revoked_id = laravel::str::uuid7();
    let session_uuid = laravel::str::uuid7();
    let stale_hash = format!("stale-{suffix}");
    let fresh_hash = format!("fresh-{suffix}");
    db::query!(
        "INSERT INTO refresh_tokens (id, user_id, session_id, token_hash, expires_at, revoked_at, created_at)
        VALUES
            ({stale_token_id}, {user_id}, {session_uuid}, {stale_hash}, now() + interval '10 days', now() - interval '2 days', now() - interval '3 days'),
            ({fresh_revoked_id}, {user_id}, {session_uuid}, {fresh_hash}, now() + interval '10 days', now() - interval '1 hour', now() - interval '2 hours')"
    )
    .insert()
    .await
    .unwrap();

    // Case-insensitive login succeeds, resets failed_login_count, and runs lazy cleanup
    let login_ip = IpAddr::V4(Ipv4Addr::new(10, 0, 1, 11));
    app.post("/login")
        .with_ip(login_ip)
        .json(&LoginPayload {
            username: &username.to_uppercase(),
            password,
        })
        .await
        .assert_redirect_to("/transactions")
        .assert_authenticated();

    let final_count: i32 = db::query!("SELECT failed_login_count FROM users WHERE id = {user_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(final_count, 0);

    let expired_tx_exists: bool = db::query!("SELECT EXISTS (SELECT 1 FROM transactions WHERE id = {expired_tx_id})")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert!(!expired_tx_exists, "login should lazily purge 7-day expired trash");

    let stale_token_exists: bool =
        db::query!("SELECT EXISTS (SELECT 1 FROM refresh_tokens WHERE id = {stale_token_id})")
            .scalar()
            .await
            .unwrap()
            .unwrap();
    let fresh_revoked_exists: bool =
        db::query!("SELECT EXISTS (SELECT 1 FROM refresh_tokens WHERE id = {fresh_revoked_id})")
            .scalar()
            .await
            .unwrap()
            .unwrap();
    assert!(!stale_token_exists, "tokens revoked > 1 day ago should be purged");
    assert!(fresh_revoked_exists, "tokens revoked < 1 day ago must be retained");

    cleanup_user_by_username(&username).await;
}

#[laravel::test]
async fn login_rate_limit_and_csrf_protection_are_enforced(app: Application) {
    // CSRF rejects cross-site POST without token (NFR-05)
    app.post("/login")
        .header("sec-fetch-site", "cross-site")
        .json(&LoginPayload {
            username: "nobody",
            password: "WrongPassword1!",
        })
        .await
        .assert_status(403);

    // Rate limit allows 10/min per IP and returns 429 on 11th (BR-10)
    let ip = IpAddr::V4(Ipv4Addr::new(10, 99, 0, 1));
    for _ in 0..10 {
        app.post("/login")
            .with_ip(ip)
            .json(&LoginPayload {
                username: "",
                password: "",
            })
            .await
            .assert_invalid(&["username"]);
    }

    app.post("/login")
        .with_ip(ip)
        .json(&LoginPayload {
            username: "",
            password: "",
        })
        .await
        .assert_status(429);
}

#[tokio::test]
async fn database_session_driver_persists_uuid_user_id_and_deletes_on_logout() {
    let app = app::testing::configure()
        .with_envs([("SESSION_DRIVER", "database")])
        .create();

    app.scope(async || {
        let suffix = unique_suffix();
        let username = format!("dbsess_{suffix}");
        let email = format!("dbsess.{suffix}@example.com");
        let password = "ValidPassword1!";

        // Start a guest session first so we can verify session ID regeneration on login (NFR-05)
        let guest_page = app.get("/login").await;
        guest_page.assert_ok();
        let guest_session_id = guest_page
            .cookie("opendx_session")
            .expect("guest session cookie should be set");

        let response = app
            .post("/register")
            .with_cookies_from(&guest_page)
            .json(&RegisterPayload {
                username: &username,
                email: &email,
                password,
                password_confirmation: password,
            })
            .await;
        response.assert_redirect_to("/transactions").assert_authenticated();

        let authed_session_id = response
            .cookie("opendx_session")
            .expect("authenticated session cookie should be set");
        assert_ne!(
            guest_session_id, authed_session_id,
            "session ID must regenerate on login (NFR-05)"
        );

        let user_id: Uuid = db::query!("SELECT id FROM users WHERE username = {username}")
            .scalar()
            .await
            .unwrap()
            .unwrap();

        // Verify PostgreSQL `sessions` row was stored with UUID user_id and timestamptz last_activity
        let session_count: i64 = db::query!("SELECT COUNT(*) FROM sessions WHERE user_id = {user_id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(session_count, 1);

        // Send the real session cookies on POST /logout -> verifies current session row is deleted
        // and session ID regenerates again (FR-AC-01, NFR-05)
        let logout_response = app.post("/logout").with_cookies_from(&response).await;
        logout_response.assert_redirect_to("/login").assert_guest();

        let post_logout_session_id = logout_response
            .cookie("opendx_session")
            .expect("post-logout session cookie should be set");
        assert_ne!(
            authed_session_id, post_logout_session_id,
            "session ID must regenerate on logout (NFR-05)"
        );

        let remaining_sessions: i64 = db::query!("SELECT COUNT(*) FROM sessions WHERE user_id = {user_id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(remaining_sessions, 0);

        cleanup_user_by_username(&username).await;
    })
    .await;
}
