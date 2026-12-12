mod common;

use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::{Deserialize, Serialize};

use common::{cleanup_user, create_test_user};

#[derive(Serialize)]
struct UpdateTimezonePayload<'a> {
    timezone: &'a str,
}

#[derive(Deserialize)]
struct PendingRow {
    id: String,
    due_local_date: String,
    occurrence_date: Option<String>,
}

#[laravel::test]
async fn guests_cannot_access_or_update_settings(app: Application) {
    app.get("/settings").await.assert_redirect_to("/login");
    app.put("/settings/timezone")
        .json(&UpdateTimezonePayload { timezone: "UTC" })
        .await
        .assert_unauthorized();
}

#[laravel::test]
async fn timezone_update_persists_canonical_iana_bumps_updated_at_and_isolates_users(app: Application) {
    let user_a = create_test_user("tz_a").await;
    let user_b = create_test_user("tz_b").await;

    // Initial GET /settings renders the default Asia/Bangkok timezone (FR-ST-04, SCR-11).
    let initial = app.get("/settings").acting_as(&user_a).await;
    initial.assert_ok();
    initial
        .assert_inertia()
        .component("Settings")
        .equals("timezone", "Asia/Bangkok");

    // Push user_a.updated_at into the past so we can prove PUT /settings/timezone bumps it (data-model.md).
    db::query!("UPDATE users SET updated_at = '2020-01-01T00:00:00Z'::timestamptz WHERE id = {user_a.id}")
        .update()
        .await
        .unwrap();

    // Mixed-case valid IANA zone is canonicalized before saving (shared with .NET edition).
    app.put("/settings/timezone")
        .acting_as(&user_a)
        .json(&UpdateTimezonePayload {
            timezone: "america/new_york",
        })
        .await
        .assert_redirect_to("/settings");

    let stored_a: String = db::query!("SELECT timezone FROM users WHERE id = {user_a.id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_a, "America/New_York");

    let updated_bumped: bool =
        db::query!("SELECT updated_at > '2020-01-01T00:00:00Z'::timestamptz FROM users WHERE id = {user_a.id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();
    assert!(updated_bumped, "updating timezone must bump users.updated_at");

    // User B remains untouched (BR-07).
    let stored_b: String = db::query!("SELECT timezone FROM users WHERE id = {user_b.id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored_b, "Asia/Bangkok");

    // Subsequent GET /settings reflects the persisted timezone.
    let updated_page = app.get("/settings").acting_as(&user_a).await;
    updated_page.assert_ok();
    updated_page
        .assert_inertia()
        .component("Settings")
        .equals("timezone", "America/New_York");

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}

#[laravel::test]
async fn invalid_empty_control_and_overlong_timezones_are_rejected(app: Application) {
    let user = create_test_user("tz_bad").await;
    let overlong = "A".repeat(65);

    for bad in [
        "",
        "   ",
        "Mars/Olympus",
        "UTC+7",
        "Asia/\u{0007}Bangkok",
        overlong.as_str(),
    ] {
        app.put("/settings/timezone")
            .acting_as(&user)
            .json(&UpdateTimezonePayload { timezone: bad })
            .await
            .assert_invalid(&["timezone"]);
    }

    let still_default: String = db::query!("SELECT timezone FROM users WHERE id = {user.id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(still_default, "Asia/Bangkok");

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn changing_timezone_updates_period_boundaries_and_preserves_recurring_occurrence_date(app: Application) {
    let user = create_test_user("tz_bounds").await;

    let category_id: Uuid = db::query!("SELECT id FROM categories WHERE user_id = {user.id} LIMIT 1")
        .scalar()
        .await
        .unwrap()
        .unwrap();

    // 2026-12-10T20:00:00Z is 2026-12-11 03:00 in Asia/Bangkok (+07:00), and 2026-12-10 20:00 in UTC.
    let tx_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
        VALUES ({tx_id}, {user.id}, {category_id}, 'Midnight Snack', 120.00, '2026-12-10T20:00:00Z'::timestamptz, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // Seed a future recurring occurrence scheduled for 2099-06-15 with due_at anchored in Asia/Bangkok
    // (2099-06-15 23:59:59+07:00 = 2099-06-15T16:59:59Z). Moving east to Pacific/Auckland (+12:00)
    // shifts due_at's local date to 2099-06-16, while occurrence_date remains 2099-06-15.
    let rule_id = laravel::str::uuid7();
    let occ_tx_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO recurring_rules (id, user_id, category_id, title, amount, frequency_unit, frequency_interval, start_date, created_at, updated_at)
        VALUES ({rule_id}, {user.id}, {category_id}, 'Monthly Rent', 5000.00, 'month', 1, '2099-06-15'::date, now(), now())"
    )
    .insert()
    .await
    .unwrap();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, recurring_rule_id, occurrence_date, title, amount, due_at, created_at, updated_at)
        VALUES ({occ_tx_id}, {user.id}, {category_id}, {rule_id}, '2099-06-15'::date, 'Monthly Rent', 5000.00, '2099-06-15T16:59:59Z'::timestamptz, now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // Under Asia/Bangkok: Dec 10 has 0 expenses; Dec 11 has 120.00.
    app.get("/transactions?period=day&date=2026-12-10")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("timezone", "Asia/Bangkok")
        .equals("totals.paid_count", 0);

    app.get("/summary?period=day&date=2026-12-11")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("timezone", "Asia/Bangkok")
        .equals("totals.paid_total", "120.00")
        .equals("totals.paid_count", 1);

    // Switch account timezone to UTC: Dec 10 now contains the 120.00 expense on both list & summary.
    app.put("/settings/timezone")
        .acting_as(&user)
        .json(&UpdateTimezonePayload { timezone: "UTC" })
        .await
        .assert_redirect_to("/settings");

    app.get("/transactions?period=day&date=2026-12-10")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("timezone", "UTC")
        .equals("totals.paid_total", "120.00")
        .equals("totals.paid_count", 1);

    app.get("/summary?period=day&date=2026-12-10")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("timezone", "UTC")
        .equals("totals.paid_total", "120.00")
        .equals("totals.paid_count", 1);

    app.get("/summary?period=day&date=2026-12-11")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("totals.paid_count", 0);

    // Switch east to Pacific/Auckland: due_local_date shifts to 2099-06-16, while occurrence_date stays 2099-06-15.
    app.put("/settings/timezone")
        .acting_as(&user)
        .json(&UpdateTimezonePayload {
            timezone: "Pacific/Auckland",
        })
        .await
        .assert_redirect_to("/settings");

    app.get("/transactions?period=month&date=2099-06-01")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("pendingTransactions", |rows: Vec<PendingRow>| {
            let occ = rows
                .iter()
                .find(|r| r.id == occ_tx_id.to_string())
                .expect("occurrence present");
            assert_eq!(occ.due_local_date, "2099-06-16");
            assert_eq!(occ.occurrence_date.as_deref(), Some("2099-06-15"));
            true
        });

    cleanup_user(user.id).await;
}
