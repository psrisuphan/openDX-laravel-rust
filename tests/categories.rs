use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::Serialize;

const DEMO_USER_ID: Uuid = Uuid::from_u128(0x019b_0000_0000_7000_8000_0000_0000_0001);

#[derive(Serialize)]
struct CategoryPayload<'a> {
    name: &'a str,
    icon: &'a str,
    color: &'a str,
}

async fn ensure_demo_seeded() {
    let exists = db::query!("SELECT EXISTS (SELECT 1 FROM users WHERE id = {DEMO_USER_ID})")
        .scalar::<bool>()
        .await
        .unwrap()
        .unwrap_or(false);

    if !exists {
        db::query!(
            "INSERT INTO users (id, username, email, normalized_email, password_hash, created_at, updated_at)
            VALUES ({DEMO_USER_ID}, 'demo', 'demo@opendx.invalid', 'demo@opendx.invalid', 'disabled', now(), now())
            ON CONFLICT (id) DO NOTHING"
        )
        .insert()
        .await
        .unwrap();
    }
}

async fn cleanup_custom_category(normalized_name: &str) {
    db::query!("DELETE FROM categories WHERE user_id = {DEMO_USER_ID} AND normalized_name = {normalized_name}")
        .delete()
        .await
        .unwrap();
}

#[laravel::test]
async fn categories_page_lists_seeded_defaults(app: Application) {
    ensure_demo_seeded().await;

    let response = app.get("/categories").await;
    response.assert_ok();
    let body = response.text();
    assert!(body.contains("Transportation"));
    assert!(body.contains("ความบันเทิง"));
}

#[laravel::test]
async fn unknown_category_returns_not_found(app: Application) {
    ensure_demo_seeded().await;
    let missing_id = laravel::str::uuid7();

    app.post(format!("/categories/{missing_id}/hide"))
        .await
        .assert_not_found();

    app.put(format!("/categories/{missing_id}"))
        .json(&CategoryPayload {
            name: "Ghost",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_not_found();

    // A name that matches a default label must not mask the 404 for an unknown id
    app.put(format!("/categories/{missing_id}"))
        .json(&CategoryPayload {
            name: "Other",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_not_found();
}

#[laravel::test]
async fn category_crud_hide_unhide_and_duplicate_rules(app: Application) {
    ensure_demo_seeded().await;
    let unique_name = "Test Coffee Shop";
    let normalized = unique_name.to_lowercase();
    cleanup_custom_category(&normalized).await;

    // Create custom category (FR-CA-02, FR-CA-05)
    app.post("/categories")
        .json(&CategoryPayload {
            name: unique_name,
            icon: "food",
            color: "amber",
        })
        .await
        .assert_redirect_to("/categories");

    let created_id: Uuid =
        db::query!("SELECT id FROM categories WHERE user_id = {DEMO_USER_ID} AND normalized_name = {normalized}")
            .scalar()
            .await
            .unwrap()
            .expect("created category should exist");

    // Duplicate case-insensitive name rejected (FR-VA-06)
    app.post("/categories")
        .json(&CategoryPayload {
            name: "test coffee shop",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid(&["name"]);

    // Invalid icon and color rejected (FR-CA-05)
    app.post("/categories")
        .json(&CategoryPayload {
            name: "Another Cat",
            icon: "invalid-icon",
            color: "amber",
        })
        .await
        .assert_invalid(&["icon"]);

    // Name > 50 chars rejected (FR-VA-04)
    let long_name = "a".repeat(51);
    app.post("/categories")
        .json(&CategoryPayload {
            name: &long_name,
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid(&["name"]);

    // Hide category (FR-CA-04)
    app.post(format!("/categories/{created_id}/hide"))
        .await
        .assert_redirect_to("/categories");

    let is_hidden: bool = db::query!("SELECT is_hidden FROM categories WHERE id = {created_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert!(is_hidden);

    // Creating duplicate of hidden category rejected with unhide prompt (FR-CA-08, FR-VA-06)
    app.post("/categories")
        .json(&CategoryPayload {
            name: "TEST COFFEE SHOP",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid_messages(&[("name", "hidden")]);

    // Unhide category (FR-CA-07)
    app.post(format!("/categories/{created_id}/unhide"))
        .await
        .assert_redirect_to("/categories");

    let is_hidden_after: bool = db::query!("SELECT is_hidden FROM categories WHERE id = {created_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert!(!is_hidden_after);

    // Update category (rename + icon + color)
    let renamed = "Test Tea House";
    let renamed_norm = renamed.to_lowercase();
    cleanup_custom_category(&renamed_norm).await;

    app.put(format!("/categories/{created_id}"))
        .json(&CategoryPayload {
            name: renamed,
            icon: "travel",
            color: "teal",
        })
        .await
        .assert_redirect_to("/categories");

    let updated_name: Option<String> = db::query!("SELECT name FROM categories WHERE id = {created_id}")
        .scalar()
        .await
        .unwrap();
    assert_eq!(updated_name.as_deref(), Some(renamed));

    // Cleanup test row
    db::query!("DELETE FROM categories WHERE id = {created_id}")
        .delete()
        .await
        .unwrap();
}

#[laravel::test]
async fn numeric_amount_roundtrip_as_text_works(app: Application) {
    let _ = app;
    // Verify Design Notes §8: PostgreSQL numeric(9,2) cast to/from text
    let parsed: String = db::query!("SELECT ('1234.50'::numeric(9, 2))::text")
        .scalar()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(parsed, "1234.50");
}

#[laravel::test]
async fn names_matching_default_category_labels_are_rejected(app: Application) {
    ensure_demo_seeded().await;
    let default_id = laravel::str::uuid7();
    db::query!(
        "INSERT INTO categories (id, user_id, key, icon, color, created_at, updated_at)
        VALUES ({default_id}, {DEMO_USER_ID}, 'other', 'other', 'slate', now(), now())
        ON CONFLICT DO NOTHING"
    )
    .insert()
    .await
    .unwrap();
    let other_id: Uuid = db::query!("SELECT id FROM categories WHERE user_id = {DEMO_USER_ID} AND key = 'other'")
        .scalar()
        .await
        .unwrap()
        .expect("demo user should have the `other` default category");
    let was_hidden: bool = db::query!("SELECT is_hidden FROM categories WHERE id = {other_id}")
        .scalar()
        .await
        .unwrap()
        .unwrap();

    // Active default label, any case (FR-VA-06)
    app.post("/categories")
        .json(&CategoryPayload {
            name: "OTHER",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid_messages(&[("name", "already uses")]);

    // Thai label of the same default (FR-VA-06)
    app.post("/categories")
        .json(&CategoryPayload {
            name: "อื่น ๆ",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid(&["name"]);

    // Hidden default offers the unhide prompt instead (FR-CA-08)
    db::query!("UPDATE categories SET is_hidden = true WHERE id = {other_id}")
        .update()
        .await
        .unwrap();
    let hidden_response = app
        .post("/categories")
        .json(&CategoryPayload {
            name: "other",
            icon: "food",
            color: "amber",
        })
        .await;

    db::query!("UPDATE categories SET is_hidden = {was_hidden} WHERE id = {other_id}")
        .update()
        .await
        .unwrap();
    hidden_response.assert_invalid_messages(&[("name", "hidden")]);

    // A default category may be renamed to its own label (keeps FR-CA-03 working)
    let own_label_rename = app
        .put(format!("/categories/{other_id}"))
        .json(&CategoryPayload {
            name: "Other",
            icon: "other",
            color: "slate",
        })
        .await;
    db::query!(
        "UPDATE categories SET key = 'other', name = NULL, normalized_name = NULL, icon = 'other', color = 'slate'
        WHERE id = {other_id}"
    )
    .update()
    .await
    .unwrap();
    own_label_rename.assert_redirect_to("/categories");
}
