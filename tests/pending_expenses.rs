mod common;

use std::cell::RefCell;

use app::reports::period;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::{Deserialize, Serialize};

use common::{cleanup_user, create_test_user};

#[derive(Serialize)]
struct PendingCreatePayload<'a> {
    title: &'a str,
    amount: &'a str,
    category_id: String,
    is_pending: bool,
    due_date: &'a str,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

#[derive(Serialize)]
struct PendingUpdatePayload<'a> {
    version: &'a str,
    title: &'a str,
    amount: &'a str,
    category_id: String,
    is_pending: bool,
    due_date: Option<&'a str>,
    spent_at: Option<&'a str>,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

#[derive(Deserialize)]
struct DetailProp {
    id: Uuid,
    version: String,
    note: Option<String>,
    spent_at: Option<String>,
    due_at: Option<String>,
    effective_at: String,
    is_pending: bool,
    is_auto_paid: bool,
    can_confirm_payment: bool,
    can_unconfirm_payment: bool,
}

#[derive(Deserialize)]
struct PendingItemProp {
    id: Uuid,
    title: String,
    due_local_date: String,
}

#[derive(Deserialize)]
struct TotalsProp {
    paid_total: String,
    paid_count: i64,
    pending_total: String,
    pending_count: i64,
}

async fn first_active_category(user_id: Uuid) -> Uuid {
    db::query!("SELECT id FROM categories WHERE user_id = {user_id} AND NOT is_hidden ORDER BY id LIMIT 1")
        .scalar::<Uuid>()
        .await
        .unwrap()
        .expect("user must have an active default category")
}

async fn fetch_detail(app: &Application, user: &app::auth::model::User, tx_id: Uuid) -> DetailProp {
    let captured = RefCell::new(None);
    let response = app.get(format!("/transactions/{tx_id}")).acting_as(user).await;
    response.assert_ok();
    response
        .assert_inertia()
        .satisfies::<DetailProp>("transaction", |detail| {
            *captured.borrow_mut() = Some(DetailProp {
                id: detail.id,
                version: detail.version.clone(),
                note: detail.note.clone(),
                spent_at: detail.spent_at.clone(),
                due_at: detail.due_at.clone(),
                effective_at: detail.effective_at.clone(),
                is_pending: detail.is_pending,
                is_auto_paid: detail.is_auto_paid,
                can_confirm_payment: detail.can_confirm_payment,
                can_unconfirm_payment: detail.can_unconfirm_payment,
            });
            true
        });
    captured.into_inner().expect("transaction prop must be present")
}

#[laravel::test]
async fn pending_lifecycle_validation_confirm_unconfirm_and_auto_paid_edit(app: Application) {
    let user_a = create_test_user("pend_a").await;
    let user_b = create_test_user("pend_b").await;
    let cat_a = first_active_category(user_a.id).await;

    let bkk = period::resolve_timezone("Asia/Bangkok");
    let today = laravel::now().with_time_zone(bkk).date();
    let yesterday = today.yesterday().unwrap().to_string();
    let in_2_days = today.tomorrow().unwrap().tomorrow().unwrap().to_string();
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
        .unwrap()
        .to_string();

    // Past due_date rejected (FR-VA-11)
    app.post("/transactions")
        .acting_as(&user_a)
        .json(&PendingCreatePayload {
            title: "Past Bill",
            amount: "500.00",
            category_id: cat_a.to_string(),
            is_pending: true,
            due_date: &yesterday,
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_invalid(&["due_date"]);

    // Impossible date rejected
    app.post("/transactions")
        .acting_as(&user_a)
        .json(&PendingCreatePayload {
            title: "Bad Date",
            amount: "500.00",
            category_id: cat_a.to_string(),
            is_pending: true,
            due_date: "2026-02-30",
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_invalid(&["due_date"]);

    // Create two pending expenses (later one first so we verify ASC ordering on SCR-03)
    app.post("/transactions")
        .acting_as(&user_a)
        .json(&PendingCreatePayload {
            title: "Internet Bill",
            amount: "699.00",
            category_id: cat_a.to_string(),
            is_pending: true,
            due_date: &in_5_days,
            note: "Fiber",
            payment_method: "PromptPay",
            tags: vec!["Bills"],
        })
        .await
        .assert_redirect_to("/transactions");

    app.post("/transactions")
        .acting_as(&user_a)
        .json(&PendingCreatePayload {
            title: "Netflix Subscription",
            amount: "419.00",
            category_id: cat_a.to_string(),
            is_pending: true,
            due_date: &in_2_days,
            note: "",
            payment_method: "Card",
            tags: vec!["Bills", "Media"],
        })
        .await
        .assert_redirect_to("/transactions");

    let netflix_id: Uuid = db::query!(
        "SELECT id FROM transactions WHERE user_id = {user_a.id} AND title = 'Netflix Subscription' LIMIT 1"
    )
    .scalar()
    .await
    .unwrap()
    .unwrap();

    // Detail reflects derived Pending state and 23:59:59+07:00 = 16:59:59Z (BR-14)
    let detail = fetch_detail(&app, &user_a, netflix_id).await;
    assert_eq!(detail.id, netflix_id);
    assert!(detail.is_pending);
    assert!(!detail.is_auto_paid);
    assert!(detail.can_confirm_payment);
    assert!(!detail.can_unconfirm_payment);
    assert_eq!(detail.spent_at, None);
    assert_eq!(
        detail.due_at.as_deref(),
        Some(format!("{in_2_days}T16:59:59Z").as_str())
    );

    // SCR-03 Pending section ordered nearest due date first + search includes matching Pending (FR-TX-11, FR-RP-09)
    let list_page = app
        .get(format!("/transactions?period=custom&from={today}&to={in_5_days}"))
        .acting_as(&user_a)
        .await;
    list_page.assert_ok();
    list_page
        .assert_inertia()
        .satisfies::<Vec<PendingItemProp>>("pendingTransactions", |items| {
            items.len() == 2
                && items[0].title == "Netflix Subscription"
                && items[0].due_local_date == in_2_days
                && items[1].title == "Internet Bill"
                && items[1].due_local_date == in_5_days
        })
        .satisfies::<TotalsProp>("totals", |totals| {
            totals.paid_total == "0.00"
                && totals.paid_count == 0
                && totals.pending_total == "1118.00"
                && totals.pending_count == 2
        });

    let search_page = app.get("/transactions?q=netflix&tag=bills").acting_as(&user_a).await;
    search_page.assert_ok();
    search_page
        .assert_inertia()
        .satisfies::<Vec<PendingItemProp>>("pendingTransactions", |items| {
            items.len() == 1 && items[0].id == netflix_id
        })
        .satisfies::<TotalsProp>("totals", |totals| {
            totals.paid_count == 0 && totals.pending_total == "419.00" && totals.pending_count == 1
        });

    // Cross-user confirm/unconfirm returns 404 (BR-07)
    app.post(format!("/transactions/{netflix_id}/confirm"))
        .acting_as(&user_b)
        .await
        .assert_not_found();
    app.post(format!("/transactions/{netflix_id}/unconfirm"))
        .acting_as(&user_b)
        .await
        .assert_not_found();

    // Confirm payment before due_at (FR-PE-03, BR-03)
    app.post(format!("/transactions/{netflix_id}/confirm"))
        .acting_as(&user_a)
        .await
        .assert_redirect_to(format!("/transactions/{netflix_id}"));

    let confirmed = fetch_detail(&app, &user_a, netflix_id).await;
    assert!(!confirmed.is_pending);
    assert!(!confirmed.is_auto_paid);
    assert!(!confirmed.can_confirm_payment);
    assert!(confirmed.can_unconfirm_payment);
    assert!(confirmed.spent_at.is_some());
    assert!(confirmed.due_at.is_some());

    // Editing a confirmed pending expense preserves due_at so it remains revertible
    app.put(format!("/transactions/{netflix_id}"))
        .acting_as(&user_a)
        .json(&PendingUpdatePayload {
            version: &confirmed.version,
            title: "Netflix Subscription",
            amount: "419.00",
            category_id: cat_a.to_string(),
            is_pending: false,
            due_date: None,
            spent_at: confirmed.spent_at.as_deref(),
            note: "Paid via mobile",
            payment_method: "Card",
            tags: vec!["Bills", "Media"],
        })
        .await
        .assert_redirect_to(format!("/transactions/{netflix_id}"));

    let edited_confirmed = fetch_detail(&app, &user_a, netflix_id).await;
    assert!(edited_confirmed.can_unconfirm_payment);
    assert_eq!(edited_confirmed.note.as_deref(), Some("Paid via mobile"));

    // Revert confirmation back to Pending (FR-PE-05)
    app.post(format!("/transactions/{netflix_id}/unconfirm"))
        .acting_as(&user_a)
        .await
        .assert_redirect_to(format!("/transactions/{netflix_id}"));

    let reverted = fetch_detail(&app, &user_a, netflix_id).await;
    assert!(reverted.is_pending);
    assert!(reverted.can_confirm_payment);
    assert!(!reverted.can_unconfirm_payment);
    assert_eq!(reverted.spent_at, None);

    // Move due_at into the past -> auto-paid (FR-PE-02, BR-02)
    db::query!("UPDATE transactions SET due_at = now() - interval '2 hours' WHERE id = {netflix_id}")
        .update()
        .await
        .unwrap();

    let auto_paid = fetch_detail(&app, &user_a, netflix_id).await;
    assert!(!auto_paid.is_pending);
    assert!(auto_paid.is_auto_paid);
    assert!(!auto_paid.can_confirm_payment);
    assert!(!auto_paid.can_unconfirm_payment);
    assert_eq!(auto_paid.spent_at, None);
    assert_eq!(auto_paid.effective_at, auto_paid.due_at.clone().unwrap());

    // Editing ONLY the note of an auto-paid item keeps spent_at = NULL so it stays in notifications (BR-12)
    app.put(format!("/transactions/{netflix_id}"))
        .acting_as(&user_a)
        .json(&PendingUpdatePayload {
            version: &auto_paid.version,
            title: "Netflix Subscription",
            amount: "419.00",
            category_id: cat_a.to_string(),
            is_pending: false,
            due_date: None,
            spent_at: Some(&auto_paid.effective_at),
            note: "Auto-paid note edit",
            payment_method: "Card",
            tags: vec!["Bills"],
        })
        .await
        .assert_redirect_to(format!("/transactions/{netflix_id}"));

    let after_note_edit = fetch_detail(&app, &user_a, netflix_id).await;
    assert!(after_note_edit.is_auto_paid);
    assert_eq!(after_note_edit.spent_at, None);
    assert_eq!(after_note_edit.note.as_deref(), Some("Auto-paid note edit"));

    // Editing the timestamp to a different instant converts it to an explicit spent_at
    app.put(format!("/transactions/{netflix_id}"))
        .acting_as(&user_a)
        .json(&PendingUpdatePayload {
            version: &after_note_edit.version,
            title: "Netflix Subscription",
            amount: "419.00",
            category_id: cat_a.to_string(),
            is_pending: false,
            due_date: None,
            spent_at: Some("2026-12-01T08:00:00Z"),
            note: "Edited time",
            payment_method: "Card",
            tags: vec!["Bills"],
        })
        .await
        .assert_redirect_to(format!("/transactions/{netflix_id}"));

    let after_time_edit = fetch_detail(&app, &user_a, netflix_id).await;
    assert!(!after_time_edit.is_auto_paid);
    assert_eq!(after_time_edit.spent_at.as_deref(), Some("2026-12-01T08:00:00Z"));
    // Still cannot unconfirm because due_at <= now() (FR-PE-05)
    assert!(!after_time_edit.can_unconfirm_payment);

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}

#[laravel::test]
async fn restoring_trashed_pending_expense_after_due_at_makes_it_paid(app: Application) {
    let user = create_test_user("pendtrash").await;
    let cat = first_active_category(user.id).await;

    let bkk = period::resolve_timezone("Asia/Bangkok");
    let tomorrow = laravel::now()
        .with_time_zone(bkk)
        .date()
        .tomorrow()
        .unwrap()
        .to_string();

    app.post("/transactions")
        .acting_as(&user)
        .json(&PendingCreatePayload {
            title: "Trashed Pending Bill",
            amount: "300.00",
            category_id: cat.to_string(),
            is_pending: true,
            due_date: &tomorrow,
            note: "",
            payment_method: "",
            tags: vec![],
        })
        .await
        .assert_redirect_to("/transactions");

    let tx_id: Uuid =
        db::query!("SELECT id FROM transactions WHERE user_id = {user.id} AND title = 'Trashed Pending Bill' LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .unwrap();

    // Soft-delete while pending, then simulate due_at passing while in Trash (FR-TR-03)
    app.delete(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/transactions");

    db::query!("UPDATE transactions SET due_at = now() - interval '1 hour' WHERE id = {tx_id}")
        .update()
        .await
        .unwrap();

    app.post(format!("/trash/{tx_id}/restore"))
        .acting_as(&user)
        .await
        .assert_redirect_to("/trash");

    let restored = fetch_detail(&app, &user, tx_id).await;
    assert!(!restored.is_pending);
    assert!(restored.is_auto_paid);
    assert_eq!(restored.spent_at, None);

    cleanup_user(user.id).await;
}
