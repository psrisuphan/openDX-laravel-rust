mod common;

use std::cell::RefCell;

use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::{Deserialize, Serialize};

use common::{cleanup_user, create_test_user};

#[derive(Serialize)]
struct CreatePayload<'a> {
    title: &'a str,
    amount: &'a str,
    category_id: String,
    spent_at: &'a str,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

#[derive(Serialize)]
struct UpdatePayload<'a> {
    version: &'a str,
    title: &'a str,
    amount: &'a str,
    category_id: String,
    spent_at: &'a str,
    note: &'a str,
    payment_method: &'a str,
    tags: Vec<&'a str>,
}

#[derive(Deserialize)]
struct DetailProp {
    id: Uuid,
    version: String,
    payment_method: Option<String>,
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct ListItemProp {
    id: Uuid,
    payment_method: Option<String>,
    tags: Vec<String>,
}

fn jpeg_segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len() + 2).expect("segment fits in u16");
    let mut out = Vec::with_capacity(payload.len() + 4);
    out.push(0xFF);
    out.push(marker);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn build_test_jpeg() -> Vec<u8> {
    let mut sof = vec![8];
    sof.extend_from_slice(&64u16.to_be_bytes());
    sof.extend_from_slice(&64u16.to_be_bytes());
    sof.push(3);
    for id in 1..=3u8 {
        sof.extend_from_slice(&[id, 0x11, 0x00]);
    }

    let mut sos = vec![3];
    for id in 1..=3u8 {
        sos.extend_from_slice(&[id, 0x00]);
    }
    sos.extend_from_slice(&[0x00, 0x3F, 0x00]);

    let mut bytes = vec![0xFF, 0xD8];
    bytes.extend_from_slice(&jpeg_segment(0xE0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"));
    bytes.extend_from_slice(&jpeg_segment(0xDB, &[0x00; 65]));
    bytes.extend_from_slice(&jpeg_segment(0xC0, &sof));
    bytes.extend_from_slice(&jpeg_segment(0xC4, &[0x00, 0x01, 0x02]));
    bytes.extend_from_slice(&jpeg_segment(0xDA, &sos));
    bytes.extend_from_slice(&[0x12, 0x34, 0xFF, 0x00, 0x56, 0x78]);
    bytes.extend_from_slice(&[0xFF, 0xD9]);
    bytes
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
                payment_method: detail.payment_method.clone(),
                tags: detail.tags.clone(),
            });
            true
        });
    captured.into_inner().expect("transaction prop must be present")
}

#[laravel::test]
async fn payment_method_and_tags_crud_validation_and_concurrency(app: Application) {
    let user = create_test_user("pmtags").await;
    let category_id = first_active_category(user.id).await;

    // Invalid payment_method (>50 chars) rejected (FR-VA-04)
    let long_pm = "ก".repeat(51);
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: &long_pm,
            tags: vec![],
        })
        .await
        .assert_invalid(&["payment_method"]);

    // Blank tag, >50 char tag, >10 tags, case-insensitive duplicates rejected (FR-TG-02, FR-VA-04, FR-VA-05)
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec!["   "],
        })
        .await
        .assert_invalid(&["tags"]);

    let long_tag = "ข".repeat(51);
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec![&long_tag],
        })
        .await
        .assert_invalid(&["tags"]);

    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec!["Work", "work"],
        })
        .await
        .assert_invalid(&["tags"]);

    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Coffee",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "",
            tags: vec!["t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8", "t9", "t10", "t11"],
        })
        .await
        .assert_invalid(&["tags"]);

    // Create with special chars, Thai, exact 10 tags, and trimmed payment_method
    let exact_50 = "ค".repeat(50);
    app.post("/transactions")
        .acting_as(&user)
        .json(&CreatePayload {
            title: "Latte & Pastry",
            amount: "180.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "  PromptPay  ",
            tags: vec![
                "  Starbucks ",
                "อาหาร,เช้า",
                "\"quoted\" \\ {braces}",
                &exact_50,
                "t5",
                "t6",
                "t7",
                "t8",
                "t9",
                "t10",
            ],
        })
        .await
        .assert_redirect_to("/transactions");

    let tx_id: Uuid =
        db::query!("SELECT id FROM transactions WHERE user_id = {user.id} ORDER BY created_at DESC LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .expect("transaction should exist");

    // Verify detail props preserve casing, order, and trimmed payment_method
    let detail = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(detail.id, tx_id);
    assert_eq!(detail.payment_method.as_deref(), Some("PromptPay"));
    assert_eq!(
        detail.tags,
        vec![
            "Starbucks",
            "อาหาร,เช้า",
            "\"quoted\" \\ {braces}",
            exact_50.as_str(),
            "t5",
            "t6",
            "t7",
            "t8",
            "t9",
            "t10",
        ]
    );

    // Verify list props also expose payment_method and tags
    let list_page = app
        .get("/transactions?period=day&date=2026-12-08")
        .acting_as(&user)
        .await;
    list_page.assert_ok();
    list_page
        .assert_inertia()
        .satisfies::<Vec<ListItemProp>>("transactions.data", |items| {
            items.len() == 1
                && items[0].id == tx_id
                && items[0].payment_method.as_deref() == Some("PromptPay")
                && items[0].tags.len() == 10
        });

    // Update payment_method and tags with valid xmin
    let old_version = detail.version.clone();
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdatePayload {
            version: &old_version,
            title: "Latte & Pastry",
            amount: "180.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "Credit Card",
            tags: vec!["Cafe", "Meeting"],
        })
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    // Stale version rejected (NFR-09)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdatePayload {
            version: &old_version,
            title: "Latte & Pastry",
            amount: "180.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "Cash",
            tags: vec!["Stale"],
        })
        .await
        .assert_invalid(&["version"]);

    let updated = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(updated.payment_method.as_deref(), Some("Credit Card"));
    assert_eq!(updated.tags, vec!["Cafe", "Meeting"]);

    // Clear payment_method (blank -> NULL) and clear all tags ([] -> '{}')
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .json(&UpdatePayload {
            version: &updated.version,
            title: "Latte & Pastry",
            amount: "180.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            payment_method: "   ",
            tags: vec![],
        })
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    let cleared = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(cleared.payment_method, None);
    assert!(cleared.tags.is_empty());

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn multipart_upload_handles_single_tag_multiple_tags_and_clearing_all_tags(app: Application) {
    let _disk = laravel::storage::fake("local");
    let user = create_test_user("pmtagmp").await;
    let category_id = first_active_category(user.id).await;
    let category_str = category_id.to_string();
    let jpeg = build_test_jpeg();

    // 1. Multipart create with a single tag (`tags[]=SingleTag`) + attachment
    app.post("/transactions")
        .acting_as(&user)
        .form([
            ("title", "Single Tag Receipt"),
            ("amount", "120.00"),
            ("category_id", category_str.as_str()),
            ("spent_at", "2026-12-09T04:00:00Z"),
            ("note", ""),
            ("payment_method", "Cash"),
            ("tags[]", "SingleTag"),
        ])
        .attach("attachment", Attachment::from_data(jpeg.clone(), "receipt1.jpg"))
        .await
        .assert_redirect_to("/transactions");

    let tx_id: Uuid =
        db::query!("SELECT id FROM transactions WHERE user_id = {user.id} ORDER BY created_at DESC LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .expect("transaction should exist");

    let after_single = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(after_single.payment_method.as_deref(), Some("Cash"));
    assert_eq!(after_single.tags, vec!["SingleTag"]);

    // 2. Multipart update with multiple tags in order (`tags[]=Alpha`, `tags[]=Beta`, `tags[]=Gamma`)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form([
            ("version", after_single.version.as_str()),
            ("title", "Multi Tag Receipt"),
            ("amount", "120.00"),
            ("category_id", category_str.as_str()),
            ("spent_at", "2026-12-09T04:00:00Z"),
            ("note", ""),
            ("payment_method", "PromptPay"),
            ("tags[]", "Alpha"),
            ("tags[]", "Beta"),
            ("tags[]", "Gamma"),
            ("remove_attachment", "0"),
        ])
        .attach("attachment", Attachment::from_data(jpeg.clone(), "receipt2.jpg"))
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    let after_multi = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(after_multi.payment_method.as_deref(), Some("PromptPay"));
    assert_eq!(after_multi.tags, vec!["Alpha", "Beta", "Gamma"]);

    // 3. Multipart update clearing every tag (Inertia omits `tags` key entirely when `tags: []`)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form([
            ("version", after_multi.version.as_str()),
            ("title", "No Tag Receipt"),
            ("amount", "120.00"),
            ("category_id", category_str.as_str()),
            ("spent_at", "2026-12-09T04:00:00Z"),
            ("note", ""),
            ("payment_method", ""),
            ("remove_attachment", "0"),
        ])
        .attach("attachment", Attachment::from_data(jpeg, "receipt3.jpg"))
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    let after_clear = fetch_detail(&app, &user, tx_id).await;
    assert_eq!(after_clear.payment_method, None);
    assert!(after_clear.tags.is_empty());

    cleanup_user(user.id).await;
}
