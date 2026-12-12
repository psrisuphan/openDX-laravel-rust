mod common;

use std::cell::RefCell;
use std::net::{IpAddr, Ipv4Addr};

use app::attachments::repository as attachments_repo;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use common::{TEST_PASSWORD, cleanup_user, create_test_user};

#[derive(Serialize)]
struct TxFormFields<'a> {
    title: &'a str,
    amount: &'a str,
    category_id: String,
    spent_at: &'a str,
    note: &'a str,
}

#[derive(Serialize)]
struct UpdateTxFormFields<'a> {
    version: &'a str,
    title: &'a str,
    amount: &'a str,
    category_id: String,
    spent_at: &'a str,
    note: &'a str,
    remove_attachment: &'a str,
}

#[derive(Serialize)]
struct LoginPayload<'a> {
    username: &'a str,
    password: &'a str,
}

#[derive(Serialize)]
struct DeleteAccountPayload<'a> {
    password: &'a str,
}

#[derive(Deserialize)]
struct AttachmentProp {
    id: Uuid,
    url: String,
    width: i32,
    height: i32,
    created_at: String,
}

#[derive(Deserialize)]
struct ListItemProp {
    id: Uuid,
    has_attachment: bool,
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

fn build_test_jpeg(width: u16, height: u16, extra_segments: &[Vec<u8>]) -> Vec<u8> {
    let mut sof = vec![8];
    sof.extend_from_slice(&height.to_be_bytes());
    sof.extend_from_slice(&width.to_be_bytes());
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
    for extra in extra_segments {
        bytes.extend_from_slice(extra);
    }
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

async fn tx_version(tx_id: Uuid) -> String {
    db::query!("SELECT xmin::text FROM transactions WHERE id = {tx_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap()
}

async fn list_user_files(disk: &laravel::storage::FakeDisk, user_id: Uuid) -> Vec<String> {
    disk.all_files(&user_id.to_string())
        .try_collect::<Vec<_>>()
        .await
        .unwrap()
}

#[laravel::test]
async fn attachments_repository_enforces_user_isolation_replacement_and_cascade(_app: Application) {
    let user_a = create_test_user("att_repo_a").await;
    let user_b = create_test_user("att_repo_b").await;

    let cat_a = first_active_category(user_a.id).await;

    let tx_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
        VALUES ({tx_id}, {user_a.id}, {cat_a}, 'Repo Attachment Test', 125.00, now(), now(), now())"
    )
    .insert()
    .await
    .unwrap();

    // User B cannot attach to User A's transaction (BR-07)
    let key_b = format!("{}/{}.jpg", user_b.id, laravel::str::uuid());
    let cross_upsert = attachments_repo::upsert(user_b.id, tx_id, &key_b, 800, 600)
        .await
        .unwrap();
    assert!(cross_upsert.is_none());

    // User A inserts an attachment
    let key_1 = format!("{}/{}.jpg", user_a.id, laravel::str::uuid());
    let first_id = attachments_repo::upsert(user_a.id, tx_id, &key_1, 800, 600)
        .await
        .unwrap()
        .expect("owner upsert should succeed");

    // Owner sees it; User B sees None (BR-07)
    let loaded = attachments_repo::find_for_transaction(user_a.id, tx_id)
        .await
        .unwrap()
        .expect("owner should load attachment");
    assert_eq!(loaded.id, first_id);
    assert_eq!(loaded.transaction_id, tx_id);
    assert_eq!(loaded.blob_key, key_1);
    assert_eq!((loaded.width, loaded.height), (800, 600));

    assert!(
        attachments_repo::find_for_transaction(user_b.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        attachments_repo::find_blob_key(user_b.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );

    // User B cannot delete User A's attachment (BR-07)
    assert!(
        attachments_repo::delete_for_transaction(user_b.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );

    // Replacing keeps strictly one row per transaction (FR-AT-01)
    let key_2 = format!("{}/{}.jpg", user_a.id, laravel::str::uuid());
    let second_id = attachments_repo::upsert(user_a.id, tx_id, &key_2, 1600, 1200)
        .await
        .unwrap()
        .expect("owner replace should succeed");
    assert_ne!(second_id, first_id);

    let count: i64 = db::query!("SELECT COUNT(*) FROM attachments WHERE transaction_id = {tx_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        attachments_repo::find_blob_key(user_a.id, tx_id)
            .await
            .unwrap()
            .as_deref(),
        Some(key_2.as_str())
    );

    // Owner delete returns old blob_key
    let deleted_key = attachments_repo::delete_for_transaction(user_a.id, tx_id)
        .await
        .unwrap();
    assert_eq!(deleted_key.as_deref(), Some(key_2.as_str()));
    assert!(
        attachments_repo::find_for_transaction(user_a.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );

    // Re-insert and verify ON DELETE CASCADE when transaction is deleted
    let key_3 = format!("{}/{}.jpg", user_a.id, laravel::str::uuid());
    attachments_repo::upsert(user_a.id, tx_id, &key_3, 640, 480)
        .await
        .unwrap()
        .unwrap();
    db::query!("DELETE FROM transactions WHERE id = {tx_id}")
        .delete()
        .await
        .unwrap();
    let after_cascade: i64 = db::query!("SELECT COUNT(*) FROM attachments WHERE transaction_id = {tx_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after_cascade, 0);

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}

#[laravel::test]
async fn create_upload_strips_exif_persists_dimensions_and_issues_10_minute_signed_url(app: Application) {
    let disk = laravel::storage::fake("local").unwrap();
    app.freeze_time();

    let user_a = create_test_user("att_up_a").await;
    let user_b = create_test_user("att_up_b").await;
    let category_id = first_active_category(user_a.id).await;

    let jpeg_with_gps = build_test_jpeg(
        800,
        600,
        &[
            jpeg_segment(0xE1, b"Exif\0\0GPSLatitude=13.7563"),
            jpeg_segment(0xE2, b"ICC_PROFILE\0\x01\x01DisplayP3"),
            jpeg_segment(0xED, b"Photoshop 3.0\0IPTC"),
            jpeg_segment(0xFE, b"Secret Comment"),
        ],
    );

    app.post("/transactions")
        .acting_as(&user_a)
        .form(&TxFormFields {
            title: "Coffee With Receipt",
            amount: "95.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "Latte",
        })
        .attach("attachment", Attachment::from_data(jpeg_with_gps, "receipt.jpg"))
        .await
        .assert_redirect_to("/transactions");

    let tx_id: Uuid =
        db::query!("SELECT id FROM transactions WHERE user_id = {user_a.id} AND title = 'Coffee With Receipt' LIMIT 1")
            .scalar()
            .await
            .unwrap()
            .unwrap();

    let row = attachments_repo::find_for_transaction(user_a.id, tx_id)
        .await
        .unwrap()
        .expect("attachment row must be stored");
    assert_eq!((row.width, row.height), (800, 600));
    assert!(row.blob_key.starts_with(&format!("{}/", user_a.id)));
    assert!(row.blob_key.ends_with(".jpg"));

    // Stored bytes must be sanitized: no EXIF/GPS/IPTC/COM, while ICC_PROFILE stays intact (NFR-07)
    disk.assert_exists(&row.blob_key).await;
    let stored = disk.get(&row.blob_key).await.unwrap();
    assert!(!stored.windows(4).any(|w| w == b"Exif"));
    assert!(!stored.windows(11).any(|w| w == b"GPSLatitude"));
    assert!(!stored.windows(9).any(|w| w == b"Photoshop"));
    assert!(!stored.windows(14).any(|w| w == b"Secret Comment"));
    assert!(stored.windows(12).any(|w| w == b"ICC_PROFILE\0"));

    // List page reports `has_attachment: true` without generating signed URLs (design-notes §4)
    let list_page = app
        .get("/transactions?period=month&date=2026-12-08")
        .acting_as(&user_a)
        .await;
    list_page.assert_ok();
    assert!(!list_page.text().contains("/storage/private/local/"));
    list_page
        .assert_inertia()
        .satisfies::<Vec<ListItemProp>>("transactions.data", |items| {
            items.iter().any(|item| item.id == tx_id && item.has_attachment)
        });

    // Detail page (SCR-06) and Edit page (SCR-05) issue a signed URL and never expose `blob_key`
    let signed_url = RefCell::new(String::new());
    let detail_page = app.get(format!("/transactions/{tx_id}")).acting_as(&user_a).await;
    detail_page.assert_ok();
    detail_page
        .assert_inertia()
        .missing("transaction.attachment.blob_key")
        .satisfies::<AttachmentProp>("transaction.attachment", |att| {
            *signed_url.borrow_mut() = att.url.clone();
            att.id == row.id && att.width == 800 && att.height == 600 && !att.created_at.is_empty()
        });

    let edit_page = app.get(format!("/transactions/{tx_id}/edit")).acting_as(&user_a).await;
    edit_page.assert_ok();
    edit_page
        .assert_inertia()
        .missing("transaction.attachment.blob_key")
        .satisfies::<AttachmentProp>("transaction.attachment", |att| att.id == row.id && !att.url.is_empty());

    // User B cannot access User A's detail or edit pages (BR-07, FR-AT-04)
    app.get(format!("/transactions/{tx_id}"))
        .acting_as(&user_b)
        .await
        .assert_not_found();
    app.get(format!("/transactions/{tx_id}/edit"))
        .acting_as(&user_b)
        .await
        .assert_not_found();

    // Signed URL serves the sanitized JPEG privately; unsigned & tampered URLs return 404 (FR-AT-04, NFR-07)
    let signed_url = signed_url.into_inner();
    let image_response = app.get(&signed_url).await;
    image_response
        .assert_ok()
        .assert_header("content-type", "image/jpeg")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("content-length", &stored.len().to_string());
    assert!(image_response.text().contains("JFIF"));
    assert!(!image_response.text().contains("Exif"));

    app.get(format!("/storage/private/local/{}", row.blob_key))
        .await
        .assert_not_found();
    app.get(format!("{signed_url}tampered")).await.assert_not_found();

    // Valid at 9 minutes; expires to 404 at 11 minutes (FR-AT-04)
    app.travel(9.minutes());
    app.get(&signed_url).await.assert_ok();

    app.travel(2.minutes());
    app.get(&signed_url).await.assert_not_found();

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}

#[laravel::test]
async fn edit_keep_replace_remove_and_optimistic_concurrency_manage_storage_cleanly(app: Application) {
    let disk = laravel::storage::fake("local").unwrap();
    let user = create_test_user("att_edit").await;
    let category_id = first_active_category(user.id).await;

    let img_1 = build_test_jpeg(400, 300, &[]);
    let img_2 = build_test_jpeg(1000, 750, &[]);
    let img_3 = build_test_jpeg(600, 600, &[]);

    app.post("/transactions")
        .acting_as(&user)
        .form(&TxFormFields {
            title: "Original Expense",
            amount: "100.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
        })
        .attach("attachment", Attachment::from_data(img_1, "first.jpg"))
        .await
        .assert_redirect_to("/transactions");

    let tx_id: Uuid = db::query!("SELECT id FROM transactions WHERE user_id = {user.id} LIMIT 1")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    let key_1 = attachments_repo::find_blob_key(user.id, tx_id).await.unwrap().unwrap();
    disk.assert_exists(&key_1).await;

    // 1. Edit text only (keep existing attachment)
    let v1 = tx_version(tx_id).await;
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form(&UpdateTxFormFields {
            version: &v1,
            title: "Renamed Expense",
            amount: "110.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            remove_attachment: "0",
        })
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));
    disk.assert_exists(&key_1).await;

    // 2. Replace attachment via multipart PUT deletes old object (FR-AT-05)
    let v2 = tx_version(tx_id).await;
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form(&UpdateTxFormFields {
            version: &v2,
            title: "Replaced Receipt",
            amount: "110.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            remove_attachment: "0",
        })
        .attach("attachment", Attachment::from_data(img_2.clone(), "second.jpg"))
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    let row_2 = attachments_repo::find_for_transaction(user.id, tx_id)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(row_2.blob_key, key_1);
    assert_eq!((row_2.width, row_2.height), (1000, 750));
    disk.assert_missing(&key_1).await;
    disk.assert_exists(&row_2.blob_key).await;

    // 3. Stale version with new upload must fail without deleting existing or leaking a new file (NFR-09)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form(&UpdateTxFormFields {
            version: &v1,
            title: "Stale Replace",
            amount: "110.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            remove_attachment: "0",
        })
        .attach("attachment", Attachment::from_data(img_3.clone(), "stale.jpg"))
        .await
        .assert_invalid(&["version"]);
    assert_eq!(list_user_files(&disk, user.id).await, vec![row_2.blob_key.clone()]);

    // 4. Stale version with remove_attachment=1 must preserve existing row & object (NFR-09)
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form(&UpdateTxFormFields {
            version: &v1,
            title: "Stale Remove",
            amount: "110.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            remove_attachment: "1",
        })
        .await
        .assert_invalid(&["version"]);
    disk.assert_exists(&row_2.blob_key).await;

    // 5. Submitting BOTH a new file and remove_attachment=1 replaces instead of deleting the new upload
    let v3 = tx_version(tx_id).await;
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form(&UpdateTxFormFields {
            version: &v3,
            title: "Replace Over Remove",
            amount: "110.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            remove_attachment: "1",
        })
        .attach("attachment", Attachment::from_data(img_3, "third.jpg"))
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    let row_3 = attachments_repo::find_for_transaction(user.id, tx_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((row_3.width, row_3.height), (600, 600));
    disk.assert_missing(&row_2.blob_key).await;
    disk.assert_exists(&row_3.blob_key).await;

    // 6. Remove attachment deletes row & storage object (FR-AT-05)
    let v4 = tx_version(tx_id).await;
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form(&UpdateTxFormFields {
            version: &v4,
            title: "Removed Receipt",
            amount: "110.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            remove_attachment: "1",
        })
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    assert!(
        attachments_repo::find_for_transaction(user.id, tx_id)
            .await
            .unwrap()
            .is_none()
    );
    disk.assert_missing(&row_3.blob_key).await;

    // 7. Removing again when no attachment exists succeeds as a clean no-op
    let v5 = tx_version(tx_id).await;
    app.put(format!("/transactions/{tx_id}"))
        .acting_as(&user)
        .form(&UpdateTxFormFields {
            version: &v5,
            title: "Noop Remove",
            amount: "110.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
            remove_attachment: "1",
        })
        .await
        .assert_redirect_to(format!("/transactions/{tx_id}"));

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn invalid_and_oversized_uploads_are_rejected_without_storing_files(app: Application) {
    let disk = laravel::storage::fake("local").unwrap();
    let user = create_test_user("att_inv").await;
    let category_id = first_active_category(user.id).await;

    let mut polyglot = build_test_jpeg(400, 300, &[]);
    polyglot.extend_from_slice(b"trailing-payload");

    let oversized_2_5_mb = vec![0xFFu8; 2 * 1024 * 1024 + 512 * 1024];
    let bad_uploads = [
        ("disguised-png", b"\x89PNG\r\n\x1a\nnot a jpeg".to_vec()),
        ("corrupt-jpeg", vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00]),
        ("polyglot-jpeg", polyglot),
        ("oversized-dim", build_test_jpeg(1601, 800, &[])),
        ("empty-file", Vec::new()),
        ("over-2mb", oversized_2_5_mb),
    ];

    for (label, bytes) in bad_uploads {
        app.post("/transactions")
            .acting_as(&user)
            .form(&TxFormFields {
                title: label,
                amount: "50.00",
                category_id: category_id.to_string(),
                spent_at: "2026-12-08T05:30:00Z",
                note: "",
            })
            .attach(
                "attachment",
                Attachment::from_data(bytes, "receipt.jpg").mime("image/jpeg"),
            )
            .await
            .assert_invalid(&["attachment"]);
    }

    // Payloads over the 3 MB route LimitUploads fail early with 413 Content Too Large.
    let over_route_limit = vec![0xFFu8; 3 * 1024 * 1024 + 64 * 1024];
    app.post("/transactions")
        .acting_as(&user)
        .form(&TxFormFields {
            title: "over-3mb",
            amount: "50.00",
            category_id: category_id.to_string(),
            spent_at: "2026-12-08T05:30:00Z",
            note: "",
        })
        .attach("attachment", Attachment::from_data(over_route_limit, "huge.jpg"))
        .await
        .assert_status(413);

    let tx_count: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE user_id = {user.id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(tx_count, 0);
    assert!(list_user_files(&disk, user.id).await.is_empty());

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn trash_lifecycle_and_account_delete_clean_up_storage_objects(app: Application) {
    let disk = laravel::storage::fake("local").unwrap();
    let user_a = create_test_user("att_del_a").await;
    let user_b = create_test_user("att_del_b").await;
    let cat_a = first_active_category(user_a.id).await;
    let cat_b = first_active_category(user_b.id).await;
    let jpeg = build_test_jpeg(500, 400, &[]);

    let seed_with_attachment = async |user_id: Uuid, cat_id: Uuid, title: &str, deleted_days_ago: Option<i32>| {
        let tx_id = laravel::str::uuid7();
        if let Some(days) = deleted_days_ago {
            db::query!(
                "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, deleted_at, created_at, updated_at)
                VALUES ({tx_id}, {user_id}, {cat_id}, {title}, 50.00, now() - make_interval(days => {days} + 1), now() - make_interval(days => {days}), now(), now())"
            )
            .insert()
            .await
            .unwrap();
        } else {
            db::query!(
                "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, created_at, updated_at)
                VALUES ({tx_id}, {user_id}, {cat_id}, {title}, 50.00, now(), now(), now())"
            )
            .insert()
            .await
            .unwrap();
        }
        let key = format!("{user_id}/{}.jpg", laravel::str::uuid());
        disk.put(&key, jpeg.clone()).await.unwrap();
        let att_id = laravel::str::uuid7();
        db::query!(
            "INSERT INTO attachments (id, transaction_id, blob_key, width, height, created_at)
            VALUES ({att_id}, {tx_id}, {key}, 500, 400, now())"
        )
        .insert()
        .await
        .unwrap();
        (tx_id, key)
    };

    // 1. Soft delete keeps blob; restore makes signed URL work again (FR-TX-06)
    let (restore_tx, restore_key) = seed_with_attachment(user_a.id, cat_a, "Restore Me", None).await;
    app.delete(format!("/transactions/{restore_tx}"))
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/transactions");
    disk.assert_exists(&restore_key).await;

    app.post(format!("/trash/{restore_tx}/restore"))
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/trash");
    disk.assert_exists(&restore_key).await;
    app.get(format!("/transactions/{restore_tx}"))
        .acting_as(&user_a)
        .await
        .assert_ok();

    // 2. Single permanent delete from Trash removes blob (FR-AT-06)
    let (single_tx, single_key) = seed_with_attachment(user_a.id, cat_a, "Delete Single", Some(1)).await;
    app.delete(format!("/trash/{single_tx}"))
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/trash");
    disk.assert_missing(&single_key).await;

    // 3. Lazy 7-day purge on /trash removes expired blob and keeps recent trash blob (FR-TX-07, FR-AT-06)
    let (_expired_trash_tx, expired_trash_key) = seed_with_attachment(user_a.id, cat_a, "Expired Trash", Some(8)).await;
    let (_fresh_trash_tx, fresh_trash_key) = seed_with_attachment(user_a.id, cat_a, "Fresh Trash", Some(2)).await;
    app.get("/trash").acting_as(&user_a).await.assert_ok();
    disk.assert_missing(&expired_trash_key).await;
    disk.assert_exists(&fresh_trash_key).await;

    // 4. Empty Trash removes all remaining trash blobs (FR-AT-06)
    app.delete("/trash")
        .acting_as(&user_a)
        .await
        .assert_redirect_to("/trash");
    disk.assert_missing(&fresh_trash_key).await;

    // 5. Lazy 7-day purge on /login removes expired blob (BR-06, FR-AT-06)
    let (_expired_login_tx, expired_login_key) = seed_with_attachment(user_a.id, cat_a, "Expired Login", Some(9)).await;
    app.post("/login")
        .with_ip(IpAddr::V4(Ipv4Addr::new(10, 40, 1, 1)))
        .json(&LoginPayload {
            username: &user_a.username,
            password: TEST_PASSWORD,
        })
        .await
        .assert_redirect_to("/transactions");
    disk.assert_missing(&expired_login_key).await;

    // 6. Account deletion deletes ALL user_a objects (active + trashed + orphan) without touching user_b (FR-AC-04, BR-13)
    let (_trashed_before_del, trashed_key) = seed_with_attachment(user_a.id, cat_a, "Trashed Acc", Some(1)).await;
    let orphan_key = format!("{}/orphan.jpg", user_a.id);
    disk.put(&orphan_key, jpeg.clone()).await.unwrap();
    let (_user_b_tx, user_b_key) = seed_with_attachment(user_b.id, cat_b, "User B Receipt", None).await;

    app.delete("/account")
        .acting_as(&user_a)
        .json(&DeleteAccountPayload {
            password: TEST_PASSWORD,
        })
        .await
        .assert_redirect_to("/login");

    disk.assert_missing(&restore_key).await;
    disk.assert_missing(&trashed_key).await;
    disk.assert_missing(&orphan_key).await;
    assert!(list_user_files(&disk, user_a.id).await.is_empty());
    disk.assert_exists(&user_b_key).await;

    cleanup_user(user_b.id).await;
}

#[tokio::test]
async fn login_succeeds_even_when_purged_attachment_storage_deletion_fails() {
    // Setting FILESYSTEM_DISK=public causes attachments::storage::disk() to fail its private-disk
    // guard, simulating a storage deletion error during lazy purge on login (BR-06).
    let app = app::testing::configure()
        .with_envs([("FILESYSTEM_DISK", "public")])
        .create();

    app.scope(async || {
        let user = create_test_user("att_login_fail").await;
        let cat_id = first_active_category(user.id).await;

        let expired_tx = laravel::str::uuid7();
        db::query!(
            "INSERT INTO transactions (id, user_id, category_id, title, amount, spent_at, deleted_at, created_at, updated_at)
            VALUES ({expired_tx}, {user.id}, {cat_id}, 'Expired With Storage Fail', 30.00, now() - interval '9 days', now() - interval '8 days', now(), now())"
        )
        .insert()
        .await
        .unwrap();

        let att_id = laravel::str::uuid7();
        let key = format!("{}/{}.jpg", user.id, laravel::str::uuid());
        db::query!(
            "INSERT INTO attachments (id, transaction_id, blob_key, width, height, created_at)
            VALUES ({att_id}, {expired_tx}, {key}, 300, 200, now())"
        )
        .insert()
        .await
        .unwrap();

        app.post("/login")
            .with_ip(IpAddr::V4(Ipv4Addr::new(10, 40, 2, 1)))
            .json(&LoginPayload {
                username: &user.username,
                password: TEST_PASSWORD,
            })
            .await
            .assert_redirect_to("/transactions")
            .assert_authenticated();

        let tx_still_exists: bool = db::query!("SELECT EXISTS (SELECT 1 FROM transactions WHERE id = {expired_tx})")
            .scalar()
            .await
            .unwrap()
            .unwrap();
        assert!(!tx_still_exists, "expired trash DB row must still be purged on login");

        cleanup_user(user.id).await;
    })
    .await;
}
