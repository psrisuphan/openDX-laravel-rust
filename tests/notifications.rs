mod common;

use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::{Deserialize, Serialize};

use common::{cleanup_user, create_test_user};

#[derive(Deserialize)]
struct NotificationProp {
    id: Uuid,
    title: String,
    amount: String,
    is_unread: bool,
}

#[derive(Serialize)]
struct UpdateNotePayload<'a> {
    version: &'a str,
    title: &'a str,
    amount: &'a str,
    category_id: String,
    is_pending: bool,
    spent_at: Option<&'a str>,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

async fn first_active_category(user_id: Uuid) -> Uuid {
    db::query!("SELECT id FROM categories WHERE user_id = {user_id} AND NOT is_hidden ORDER BY id LIMIT 1")
        .scalar::<Uuid>()
        .await
        .unwrap()
        .expect("user must have an active default category")
}

#[laravel::test]
async fn notifications_badge_window_seen_reset_note_edit_and_subsequent_auto_pay(app: Application) {
    let user_a = create_test_user("notif_a").await;
    let user_b = create_test_user("notif_b").await;
    let cat_a = first_active_category(user_a.id).await;
    let cat_b = first_active_category(user_b.id).await;

    // 1. Two recent auto-paid items for user_a (2 days ago & 2 hours ago) -> included
    let older_auto_id = laravel::str::uuid7();
    let newer_auto_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, spent_at, created_at, updated_at)
        VALUES ({older_auto_id}, {user_a.id}, {cat_a}, 'Older Auto Bill', 250.00, now() - interval '2 days', NULL, now(), now())"
    )
    .insert()
    .await
    .unwrap();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, spent_at, created_at, updated_at)
        VALUES ({newer_auto_id}, {user_a.id}, {cat_a}, 'Newer Auto Bill', 399.00, now() - interval '2 hours', NULL, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // 2. Excluded items: manually confirmed, still pending, >7 days old, trashed, other user
    let confirmed_id = laravel::str::uuid7();
    let pending_id = laravel::str::uuid7();
    let expired_id = laravel::str::uuid7();
    let trashed_id = laravel::str::uuid7();
    let other_user_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, spent_at, created_at, updated_at)
        VALUES
            ({confirmed_id}, {user_a.id}, {cat_a}, 'Confirmed Bill', 100.00, now() - interval '1 hour', now() - interval '3 hours', now(), now()),
            ({pending_id}, {user_a.id}, {cat_a}, 'Future Pending', 200.00, now() + interval '2 days', NULL, now(), now()),
            ({expired_id}, {user_a.id}, {cat_a}, 'Old 8-Day Auto', 300.00, now() - interval '8 days', NULL, now(), now())"
    )
    .insert()
    .await
    .unwrap();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, spent_at, deleted_at, created_at, updated_at)
        VALUES ({trashed_id}, {user_a.id}, {cat_a}, 'Trashed Auto', 400.00, now() - interval '1 hour', NULL, now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, spent_at, created_at, updated_at)
        VALUES ({other_user_id}, {user_b.id}, {cat_b}, 'User B Auto', 500.00, now() - interval '1 hour', NULL, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // With notifications_seen_at = NULL, badge counts both 7-day auto-paid items (FR-NT-01)
    let list_page = app.get("/transactions").acting_as(&user_a).await;
    list_page.assert_ok();
    list_page
        .assert_inertia()
        .satisfies::<i64>("unreadNotificationsCount", |count| count == 2);

    // Edit ONLY the note of `newer_auto_id` -> must remain auto-paid & visible in notifications (plan §3.A)
    let version: String = db::query!("SELECT xmin::text FROM transactions WHERE id = {newer_auto_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    let effective_at: String = db::query!(
        "SELECT to_char(effective_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') FROM transactions WHERE id = {newer_auto_id}"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();

    app.put(format!("/transactions/{newer_auto_id}"))
        .acting_as(&user_a)
        .json(&UpdateNotePayload {
            version: &version,
            title: "Newer Auto Bill",
            amount: "399.00",
            category_id: cat_a.to_string(),
            is_pending: false,
            spent_at: Some(&effective_at),
            note: "Checked statement",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_redirect_to(format!("/transactions/{newer_auto_id}"));

    // Opening /notifications lists both items newest-first (FR-NT-02) and returns badge 0 in the SAME response (FR-NT-03)
    let notif_page = app.get("/notifications").acting_as(&user_a).await;
    notif_page.assert_ok();
    notif_page
        .assert_inertia()
        .satisfies::<i64>("unreadNotificationsCount", |count| count == 0)
        .satisfies::<Vec<NotificationProp>>("notifications", |items| {
            items.len() == 2
                && items[0].id == newer_auto_id
                && items[0].title == "Newer Auto Bill"
                && items[0].amount == "399.00"
                && items[0].is_unread
                && items[1].id == older_auto_id
                && items[1].is_unread
        });

    // Next visit to /transactions still has badge 0
    let after_seen = app.get("/transactions").acting_as(&user_a).await;
    after_seen.assert_ok();
    after_seen
        .assert_inertia()
        .satisfies::<i64>("unreadNotificationsCount", |count| count == 0);

    // Simulate a subsequent auto-pay after notifications_seen_at (no flash needed — computed per request!)
    let fresh_auto_id = laravel::str::uuid7();
    db::query!("UPDATE users SET notifications_seen_at = now() - interval '10 minutes' WHERE id = {user_a.id}")
        .update()
        .await
        .unwrap();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, due_at, spent_at, created_at, updated_at)
        VALUES ({fresh_auto_id}, {user_a.id}, {cat_a}, 'Fresh Auto Bill', 129.00, now() - interval '1 minute', NULL, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    let next_visit = app.get("/transactions").acting_as(&user_a).await;
    next_visit.assert_ok();
    next_visit
        .assert_inertia()
        .satisfies::<i64>("unreadNotificationsCount", |count| count == 1);

    // Opening /notifications shows all 3 (only the new one marked is_unread) and resets badge to 0
    let second_open = app.get("/notifications").acting_as(&user_a).await;
    second_open.assert_ok();
    second_open
        .assert_inertia()
        .satisfies::<i64>("unreadNotificationsCount", |count| count == 0)
        .satisfies::<Vec<NotificationProp>>("notifications", |items| {
            items.len() == 3
                && items[0].id == fresh_auto_id
                && items[0].is_unread
                && items[1].id == newer_auto_id
                && !items[1].is_unread
                && items[2].id == older_auto_id
                && !items[2].is_unread
        });

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}
