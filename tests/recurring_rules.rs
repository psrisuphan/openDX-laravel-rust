mod common;

use std::cell::RefCell;

use app::attachments::repository as attachments_repo;
use app::recurring::{repository as recurring_repo, schedule};
use app::reports::period;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use common::{TEST_PASSWORD, build_test_jpeg, cleanup_user, create_test_user};

#[derive(Serialize)]
struct DeleteAccountPayload<'a> {
    password: &'a str,
}

#[derive(Serialize)]
struct RuleCreatePayload<'a> {
    title: &'a str,
    amount: &'a str,
    category_id: String,
    frequency_unit: &'a str,
    frequency_interval: &'a str,
    start_date: &'a str,
    end_date: Option<&'a str>,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

#[derive(Serialize)]
struct RuleUpdatePayload<'a> {
    version: &'a str,
    title: &'a str,
    amount: &'a str,
    category_id: String,
    frequency_unit: &'a str,
    frequency_interval: &'a str,
    start_date: &'a str,
    end_date: Option<&'a str>,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

#[derive(Deserialize)]
struct RuleProp {
    id: Uuid,
    version: String,
    title: String,
}

#[derive(db::FromRow)]
struct OccurrenceRow {
    id: Uuid,
    title: String,
    amount: String,
    note: Option<String>,
    payment_method: Option<String>,
    #[db(json)]
    tags: Vec<String>,
    occurrence_date: Date,
    spent_at_present: bool,
}

async fn first_two_categories(user_id: Uuid) -> (Uuid, Uuid) {
    let ids: Vec<Uuid> =
        db::query!("SELECT id FROM categories WHERE user_id = {user_id} AND NOT is_hidden ORDER BY id LIMIT 2")
            .select_as()
            .await
            .unwrap();
    (ids[0], ids[1])
}

async fn fetch_rule_for_edit(app: &Application, user: &app::auth::model::User, rule_id: Uuid) -> RuleProp {
    let captured = RefCell::new(None);
    let response = app.get(format!("/recurring/{rule_id}/edit")).acting_as(user).await;
    response.assert_ok();
    response.assert_inertia().satisfies::<RuleProp>("rule", |rule| {
        *captured.borrow_mut() = Some(RuleProp {
            id: rule.id,
            version: rule.version.clone(),
            title: rule.title.clone(),
        });
        true
    });
    captured.into_inner().expect("rule prop must exist")
}

#[laravel::test]
async fn recurring_validation_past_start_deleted_occurrence_and_ended_fast_path(app: Application) {
    let user = create_test_user("rec_crud").await;
    let (cat_active, cat_hidden) = first_two_categories(user.id).await;

    // Hide second category to verify BR-08 rejection on create
    app.post(format!("/categories/{cat_hidden}/hide"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/categories");

    let bkk = period::resolve_timezone("Asia/Bangkok");
    let today = laravel::now().with_time_zone(bkk).date();
    let tomorrow = today.tomorrow().unwrap();
    let yesterday = today.yesterday().unwrap();
    let month_ago = schedule::add_months_clamped(today, -1).unwrap();

    // Validation errors: unit, interval, end_date < start_date, hidden category
    app.post("/recurring")
        .acting_as(&user)
        .json(&RuleCreatePayload {
            title: "Rent",
            amount: "10000.00",
            category_id: cat_active.to_string(),
            frequency_unit: "hourly",
            frequency_interval: "1",
            start_date: &today.to_string(),
            end_date: None,
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_invalid(&["frequency_unit"]);

    app.post("/recurring")
        .acting_as(&user)
        .json(&RuleCreatePayload {
            title: "Rent",
            amount: "10000.00",
            category_id: cat_active.to_string(),
            frequency_unit: "month",
            frequency_interval: "0",
            start_date: &today.to_string(),
            end_date: None,
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_invalid(&["frequency_interval"]);

    app.post("/recurring")
        .acting_as(&user)
        .json(&RuleCreatePayload {
            title: "Rent",
            amount: "10000.00",
            category_id: cat_active.to_string(),
            frequency_unit: "month",
            frequency_interval: "1",
            start_date: &tomorrow.to_string(),
            end_date: Some(&today.to_string()),
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_invalid(&["end_date"]);

    app.post("/recurring")
        .acting_as(&user)
        .json(&RuleCreatePayload {
            title: "Hidden Cat Rule",
            amount: "100.00",
            category_id: cat_hidden.to_string(),
            frequency_unit: "month",
            frequency_interval: "1",
            start_date: &today.to_string(),
            end_date: None,
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_invalid(&["category_id"]);

    // FR-RE-09 + FR-RE-07: monthly rule starting 1 month ago generates no past occurrences and copies metadata
    let end_in_two_months = schedule::add_months_clamped(today, 2).unwrap();
    app.post("/recurring")
        .acting_as(&user)
        .json(&RuleCreatePayload {
            title: "Cloud Storage",
            amount: "99.00",
            category_id: cat_active.to_string(),
            frequency_unit: "month",
            frequency_interval: "1",
            start_date: &month_ago.to_string(),
            end_date: Some(&end_in_two_months.to_string()),
            note: "200GB plan",
            payment_method: "Visa",
            tags: vec!["Cloud", "Auto"],
        })
        .await
        .assert_redirect_to("/recurring");

    let rule_id: Uuid =
        db::query!("SELECT id FROM recurring_rules WHERE user_id = {user.id} AND title = 'Cloud Storage' LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .unwrap();

    let occurrences: Vec<OccurrenceRow> = db::query!(
        "SELECT id, title, amount::text AS amount, note, payment_method, to_jsonb(tags) AS tags,
                occurrence_date, (spent_at IS NOT NULL) AS spent_at_present
        FROM transactions
        WHERE user_id = {user.id} AND recurring_rule_id = {rule_id}
        ORDER BY occurrence_date ASC"
    )
    .select_as()
    .await
    .unwrap();

    assert!(
        !occurrences.is_empty(),
        "should generate at least today's and future occurrences"
    );
    assert!(
        occurrences.iter().all(|row| row.occurrence_date >= today),
        "FR-RE-09: no occurrence may be before rule creation date"
    );
    assert!(occurrences.iter().all(|row| row.occurrence_date <= end_in_two_months));
    assert_eq!(occurrences[0].note.as_deref(), Some("200GB plan"));
    assert_eq!(occurrences[0].payment_method.as_deref(), Some("Visa"));
    assert_eq!(occurrences[0].tags, vec!["Cloud", "Auto"]);
    assert!(!occurrences[0].spent_at_present);

    // Fast-path check (plan §3.C): rule ended within horizon must NOT be selected for generation again
    let horizon = schedule::horizon_for(today).unwrap();
    let needing = recurring_repo::list_rule_ids_needing_generation(user.id, horizon)
        .await
        .unwrap();
    assert!(
        !needing.contains(&rule_id),
        "ended rule already generated up to end_date must not be re-selected"
    );

    // FR-RE-08: delete (and hard-delete) an occurrence -> re-running generation must NOT recreate it
    let deleted_occ_id = occurrences[0].id;
    app.delete(format!("/transactions/{deleted_occ_id}"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/transactions");
    app.delete(format!("/trash/{deleted_occ_id}"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/trash");

    // Trigger lazy generation via /transactions and verify deleted occurrence stays absent
    app.get("/transactions").acting_as(&user).await.assert_ok();
    let still_missing: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE id = {deleted_occ_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(still_missing, 0);

    // Confirm yesterday's occurrence was never created
    let past_count: i64 = db::query!(
        "SELECT COUNT(*) FROM transactions WHERE recurring_rule_id = {rule_id} AND occurrence_date <= {yesterday}"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    assert_eq!(past_count, 0);

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn recurring_edit_catches_up_old_values_replaces_future_pending_and_cleans_attachments(app: Application) {
    let disk = laravel::storage::fake("local").unwrap();
    let user = create_test_user("rec_edit").await;
    let (cat_a, _) = first_two_categories(user.id).await;

    let bkk = period::resolve_timezone("Asia/Bangkok");
    let today = laravel::now().with_time_zone(bkk).date();
    let two_days_ago = today.yesterday().unwrap().yesterday().unwrap();
    let three_days_ago = two_days_ago.yesterday().unwrap();
    let tomorrow = today.tomorrow().unwrap();
    let in_5_days = today
        .tomorrow()
        .unwrap()
        .tomorrow()
        .unwrap()
        .tomorrow()
        .unwrap()
        .tomorrow()
        .unwrap()
        .tomorrow()
        .unwrap();

    // Create a daily rule ending in 5 days
    app.post("/recurring")
        .acting_as(&user)
        .json(&RuleCreatePayload {
            title: "Old Commute",
            amount: "50.00",
            category_id: cat_a.to_string(),
            frequency_unit: "day",
            frequency_interval: "1",
            start_date: &today.to_string(),
            end_date: Some(&in_5_days.to_string()),
            note: "Old note",
            payment_method: "Cash",
            tags: vec!["OldTag"],
        })
        .await
        .assert_redirect_to("/recurring");

    let rule_id: Uuid =
        db::query!("SELECT id FROM recurring_rules WHERE user_id = {user.id} AND title = 'Old Commute' LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .unwrap();

    // Confirm today's occurrence (Paid) so we verify BR-09 never alters Paid rows
    let today_occ_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE recurring_rule_id = {rule_id} AND occurrence_date = {today} LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    app.post(format!("/transactions/{today_occ_id}/confirm"))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/transactions/{today_occ_id}"));

    // Attach a receipt to tomorrow's pending occurrence AND move day+2's pending occurrence to Trash
    let tomorrow_occ_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE recurring_rule_id = {rule_id} AND occurrence_date = {tomorrow} LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    let blob_key = format!("{}/{}.jpg", user.id, laravel::str::uuid());
    disk.put(&blob_key, build_test_jpeg(64, 64, &[])).await.unwrap();
    attachments_repo::upsert(user.id, tomorrow_occ_id, &blob_key, 64, 64)
        .await
        .unwrap()
        .unwrap();

    let day2 = tomorrow.tomorrow().unwrap();
    let day2_occ_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE recurring_rule_id = {rule_id} AND occurrence_date = {day2} LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    app.delete(format!("/transactions/{day2_occ_id}"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/transactions");

    // Hide the rule's category to verify BR-08 allows keeping the existing hidden category on edit
    app.post(format!("/categories/{cat_a}/hide"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/categories");

    // Simulate a stale watermark (server scaled to zero since 3 days ago, missing two_days_ago & yesterday)
    db::query!(
        "UPDATE recurring_rules
        SET start_date = {three_days_ago}, generated_until = {three_days_ago}
        WHERE id = {rule_id}"
    )
    .update()
    .await
    .unwrap();

    let version: String = db::query!("SELECT xmin::text FROM recurring_rules WHERE id = {rule_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();

    // Stale version rejected (NFR-09)
    app.put(format!("/recurring/{rule_id}"))
        .acting_as(&user)
        .json(&RuleUpdatePayload {
            version: "999999",
            title: "Stale Edit",
            amount: "75.00",
            category_id: cat_a.to_string(),
            frequency_unit: "day",
            frequency_interval: "1",
            start_date: &three_days_ago.to_string(),
            end_date: Some(&in_5_days.to_string()),
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_invalid(&["version"]);

    // Valid edit directly via PUT (without visiting /edit first): catches up missed past dates with OLD values,
    // replaces future pending (including trashed day+2) with NEW values, cleans up tomorrow's attachment!
    app.put(format!("/recurring/{rule_id}"))
        .acting_as(&user)
        .json(&RuleUpdatePayload {
            version: &version,
            title: "New Commute",
            amount: "75.00",
            category_id: cat_a.to_string(),
            frequency_unit: "day",
            frequency_interval: "1",
            start_date: &three_days_ago.to_string(),
            end_date: Some(&in_5_days.to_string()),
            note: "Updated note",
            payment_method: "PromptPay",
            tags: vec!["NewTag"],
        })
        .await
        .assert_redirect_to("/recurring");

    // Tomorrow's old attachment object must be cleaned up (FR-AT-06)
    disk.assert_missing(&blob_key).await;

    // Missed past occurrence (`two_days_ago`) was caught up with OLD values (plan §3.C revision #6)
    let caught_up: OccurrenceRow = db::query!(
        "SELECT id, title, amount::text AS amount, note, payment_method, to_jsonb(tags) AS tags,
                occurrence_date, (spent_at IS NOT NULL) AS spent_at_present
        FROM transactions
        WHERE recurring_rule_id = {rule_id} AND occurrence_date = {two_days_ago} LIMIT 1"
    )
    .select_one_as()
    .await
    .unwrap()
    .expect("missed past occurrence should have been caught up before reset");
    assert_eq!(caught_up.title, "Old Commute");
    assert_eq!(caught_up.amount, "50.00");

    // Today's Paid occurrence kept OLD values (FR-RE-05)
    let today_title: String = db::query!("SELECT title FROM transactions WHERE id = {today_occ_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(today_title, "Old Commute");

    // Future occurrences (including regenerated day+2, no longer trashed) have NEW values (BR-09)
    let future_rows: Vec<OccurrenceRow> = db::query!(
        "SELECT id, title, amount::text AS amount, note, payment_method, to_jsonb(tags) AS tags,
                occurrence_date, (spent_at IS NOT NULL) AS spent_at_present
        FROM transactions
        WHERE recurring_rule_id = {rule_id} AND occurrence_date > {today} AND deleted_at IS NULL
        ORDER BY occurrence_date ASC"
    )
    .select_as()
    .await
    .unwrap();
    assert_eq!(future_rows.len(), 5);
    assert!(
        future_rows
            .iter()
            .all(|row| row.title == "New Commute" && row.amount == "75.00")
    );
    assert_eq!(future_rows[0].payment_method.as_deref(), Some("PromptPay"));
    assert_eq!(future_rows[0].tags, vec!["NewTag"]);

    // Old trashed day+2 row was hard-deleted
    let old_trashed_exists: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE id = {day2_occ_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(old_trashed_exists, 0);

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn deleting_recurring_rule_removes_pending_and_attachments_while_keeping_paid(app: Application) {
    let disk = laravel::storage::fake("local").unwrap();
    let user_a = create_test_user("rec_del_a").await;
    let user_b = create_test_user("rec_del_b").await;
    let (cat_a, _) = first_two_categories(user_a.id).await;

    let bkk = period::resolve_timezone("Asia/Bangkok");
    let today = laravel::now().with_time_zone(bkk).date();
    let tomorrow = today.tomorrow().unwrap();
    let day2 = tomorrow.tomorrow().unwrap();

    app.post("/recurring")
        .acting_as(&user_a)
        .json(&RuleCreatePayload {
            title: "Gym Pass",
            amount: "1200.00",
            category_id: cat_a.to_string(),
            frequency_unit: "day",
            frequency_interval: "1",
            start_date: &today.to_string(),
            end_date: Some(&day2.to_string()),
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_redirect_to("/recurring");

    let rule_id: Uuid =
        db::query!("SELECT id FROM recurring_rules WHERE user_id = {user_a.id} AND title = 'Gym Pass' LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .unwrap();

    let edit_prop = fetch_rule_for_edit(&app, &user_a, rule_id).await;
    assert_eq!(edit_prop.id, rule_id);
    assert_eq!(edit_prop.title, "Gym Pass");

    // Confirm today's occurrence (Paid) and attach a receipt to tomorrow's pending occurrence
    let today_occ_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE recurring_rule_id = {rule_id} AND occurrence_date = {today} LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    app.post(format!("/transactions/{today_occ_id}/confirm"))
        .acting_as(&user_a)
        .await
        .assert_redirect_to(format!("/transactions/{today_occ_id}"));

    let tomorrow_occ_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE recurring_rule_id = {rule_id} AND occurrence_date = {tomorrow} LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    let blob_key = format!("{}/{}.jpg", user_a.id, laravel::str::uuid());
    disk.put(&blob_key, build_test_jpeg(64, 64, &[])).await.unwrap();
    attachments_repo::upsert(user_a.id, tomorrow_occ_id, &blob_key, 64, 64)
        .await
        .unwrap()
        .unwrap();

    // User B cannot view/delete User A's rule (BR-07)
    app.get(format!("/recurring/{rule_id}/edit"))
        .acting_as(&user_b)
        .await
        .assert_not_found();
    app.delete(format!("/recurring/{rule_id}"))
        .acting_as(&user_b)
        .await
        .assert_not_found();

    // Delete rule immediately (FR-TR-04, FR-RE-06)
    app.delete(format!("/recurring/{rule_id}"))
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/recurring");

    // Rule gone, pending occurrences gone, pending attachment deleted from storage
    let rule_count: i64 = db::query!("SELECT COUNT(*) FROM recurring_rules WHERE id = {rule_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(rule_count, 0);

    let pending_remaining: i64 =
        db::query!("SELECT COUNT(*) FROM transactions WHERE user_id = {user_a.id} AND spent_at IS NULL")
            .scalar()
            .await
            .unwrap()
            .unwrap();
    assert_eq!(pending_remaining, 0);
    disk.assert_missing(&blob_key).await;

    // Paid occurrence survives with recurring_rule_id = NULL (FR-RE-06)
    let paid_rule_ref: Option<Uuid> =
        db::query!("SELECT recurring_rule_id FROM transactions WHERE id = {today_occ_id}")
            .scalar()
            .await
            .unwrap()
            .expect("paid occurrence must still exist");
    assert_eq!(paid_rule_ref, None);

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}

#[laravel::test]
async fn deleting_account_cascades_recurring_rules_occurrences_and_attachments(app: Application) {
    let disk = laravel::storage::fake("local").unwrap();
    let user = create_test_user("rec_acctdel").await;
    let (cat, _) = first_two_categories(user.id).await;

    let bkk = period::resolve_timezone("Asia/Bangkok");
    let today = laravel::now().with_time_zone(bkk).date();
    let tomorrow = today.tomorrow().unwrap();

    // Create a recurring rule generating today's + tomorrow's occurrences
    app.post("/recurring")
        .acting_as(&user)
        .json(&RuleCreatePayload {
            title: "Phone Plan",
            amount: "599.00",
            category_id: cat.to_string(),
            frequency_unit: "day",
            frequency_interval: "1",
            start_date: &today.to_string(),
            end_date: Some(&tomorrow.to_string()),
            note: "",
            payment_method: "PromptPay",
            tags: vec!["Bills"],
        })
        .await
        .assert_redirect_to("/recurring");

    let rule_id: Uuid =
        db::query!("SELECT id FROM recurring_rules WHERE user_id = {user.id} AND title = 'Phone Plan' LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .unwrap();

    // Confirm today's occurrence (Paid) and attach a receipt to tomorrow's pending occurrence
    let today_occ_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE recurring_rule_id = {rule_id} AND occurrence_date = {today} LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    app.post(format!("/transactions/{today_occ_id}/confirm"))
        .acting_as(&user)
        .await
        .assert_redirect_to(format!("/transactions/{today_occ_id}"));

    let tomorrow_occ_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE recurring_rule_id = {rule_id} AND occurrence_date = {tomorrow} LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();
    let blob_key = format!("{}/{}.jpg", user.id, laravel::str::uuid());
    disk.put(&blob_key, build_test_jpeg(64, 64, &[])).await.unwrap();
    attachments_repo::upsert(user.id, tomorrow_occ_id, &blob_key, 64, 64)
        .await
        .unwrap()
        .unwrap();

    // Delete account via DELETE /account (BR-13, FR-AC-04): verifies transactions-first order & storage cleanup
    app.delete("/account")
        .acting_as(&user)
        .json(&DeleteAccountPayload {
            password: TEST_PASSWORD,
        })
        .await
        .assert_redirect_to("/login");

    let remaining_users: i64 = db::query!("SELECT COUNT(*) FROM users WHERE id = {user.id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    let remaining_rules: i64 = db::query!("SELECT COUNT(*) FROM recurring_rules WHERE user_id = {user.id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    let remaining_txs: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE user_id = {user.id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    let remaining_attachments: i64 =
        db::query!("SELECT COUNT(*) FROM attachments WHERE transaction_id = {tomorrow_occ_id}")
            .scalar()
            .await
            .unwrap()
            .unwrap();

    assert_eq!(remaining_users, 0);
    assert_eq!(remaining_rules, 0);
    assert_eq!(remaining_txs, 0);
    assert_eq!(remaining_attachments, 0);
    disk.assert_missing(&blob_key).await;
}
