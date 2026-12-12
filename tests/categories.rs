mod common;

use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde::Serialize;

use common::{cleanup_user, create_test_user};

#[derive(Serialize)]
struct CategoryPayload<'a> {
    name: &'a str,
    icon: &'a str,
    color: &'a str,
}

#[laravel::test]
async fn categories_page_lists_seeded_defaults(app: Application) {
    let user = create_test_user("catlist").await;

    let response = app.get("/categories").acting_as(&user).await;
    response.assert_ok();
    let body = response.text();
    assert!(body.contains("Transportation"));
    assert!(body.contains("ความบันเทิง"));

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn unknown_category_returns_not_found(app: Application) {
    let user = create_test_user("cat404").await;
    let missing_id = laravel::str::uuid7();

    app.post(format!("/categories/{missing_id}/hide"))
        .acting_as(&user)
        .await
        .assert_not_found();

    app.put(format!("/categories/{missing_id}"))
        .acting_as(&user)
        .json(&CategoryPayload {
            name: "Ghost",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_not_found();

    // A name that matches a default label must not mask the 404 for an unknown id
    app.put(format!("/categories/{missing_id}"))
        .acting_as(&user)
        .json(&CategoryPayload {
            name: "Other",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_not_found();

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn category_crud_hide_unhide_and_duplicate_rules(app: Application) {
    let user = create_test_user("catcrud").await;
    let unique_name = "Test Coffee Shop";
    let normalized = unique_name.to_lowercase();

    // Create custom category (FR-CA-02, FR-CA-05)
    app.post("/categories")
        .acting_as(&user)
        .json(&CategoryPayload {
            name: unique_name,
            icon: "food",
            color: "amber",
        })
        .await
        .assert_redirect_to("/categories");

    let created_id: Uuid =
        db::query!("SELECT id FROM categories WHERE user_id = {user.id} AND normalized_name = {normalized}")
            .scalar()
            .await
            .unwrap()
            .expect("created category should exist");

    // Duplicate case-insensitive name rejected (FR-VA-06)
    app.post("/categories")
        .acting_as(&user)
        .json(&CategoryPayload {
            name: "test coffee shop",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid(&["name"]);

    // Invalid icon and color rejected (FR-CA-05)
    app.post("/categories")
        .acting_as(&user)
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
        .acting_as(&user)
        .json(&CategoryPayload {
            name: &long_name,
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid(&["name"]);

    // Hide category (FR-CA-04)
    app.post(format!("/categories/{created_id}/hide"))
        .acting_as(&user)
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
        .acting_as(&user)
        .json(&CategoryPayload {
            name: "TEST COFFEE SHOP",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid_messages(&[("name", "hidden")]);

    // Unhide category (FR-CA-07)
    app.post(format!("/categories/{created_id}/unhide"))
        .acting_as(&user)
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
    app.put(format!("/categories/{created_id}"))
        .acting_as(&user)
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

    cleanup_user(user.id).await;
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
    let user = create_test_user("catdef").await;
    let other_id: Uuid = db::query!("SELECT id FROM categories WHERE user_id = {user.id} AND key = 'other'")
        .scalar()
        .await
        .unwrap()
        .expect("user should have the `other` default category");

    // Active default label, any case (FR-VA-06)
    app.post("/categories")
        .acting_as(&user)
        .json(&CategoryPayload {
            name: "OTHER",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid_messages(&[("name", "already uses")]);

    // Thai label of the same default (FR-VA-06)
    app.post("/categories")
        .acting_as(&user)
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
    app.post("/categories")
        .acting_as(&user)
        .json(&CategoryPayload {
            name: "other",
            icon: "food",
            color: "amber",
        })
        .await
        .assert_invalid_messages(&[("name", "hidden")]);

    db::query!("UPDATE categories SET is_hidden = false WHERE id = {other_id}")
        .update()
        .await
        .unwrap();

    // A default category may be renamed to its own label (keeps FR-CA-03 working)
    app.put(format!("/categories/{other_id}"))
        .acting_as(&user)
        .json(&CategoryPayload {
            name: "Other",
            icon: "other",
            color: "slate",
        })
        .await
        .assert_redirect_to("/categories");

    cleanup_user(user.id).await;
}

#[laravel::test]
async fn categories_once_prop_omits_when_cached_isolates_users_and_refreshes_on_mutation(app: Application) {
    let user_a = create_test_user("catoncea").await;
    let user_b = create_test_user("catonceb").await;

    // First full visit sends `categories` + `defaults` and registers per-user once key
    let initial = app.get("/transactions").acting_as(&user_a).await;
    initial.assert_ok();
    let initial_page = initial.assert_inertia();
    initial_page.has_count("categories", 12).has_count("defaults", 12);
    let version = initial_page.page().version.clone();
    let user_a_key = format!("categories:{}", user_a.id);
    assert!(initial_page.page().metadata.once_props.contains_key(&user_a_key));
    assert!(initial_page.page().metadata.once_props.contains_key("defaults"));

    // Same user navigating with X-Inertia-Except-Once-Props omits both once props
    let cached = app
        .get("/categories")
        .acting_as(&user_a)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", &version)
        .header("X-Inertia-Except-Once-Props", format!("{user_a_key},defaults"))
        .await;
    cached.assert_ok();
    cached.assert_inertia().missing("categories").missing("defaults");

    // Different user sending user A's once key still receives their own categories (per-user key)
    let other_user = app
        .get("/transactions")
        .acting_as(&user_b)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", &version)
        .header("X-Inertia-Except-Once-Props", format!("{user_a_key},defaults"))
        .await;
    other_user.assert_ok();
    let other_page = other_user.assert_inertia();
    other_page.has_count("categories", 12).missing("defaults");
    let user_b_key = format!("categories:{}", user_b.id);
    assert!(other_page.page().metadata.once_props.contains_key(&user_b_key));

    // Mutating a category flashes refresh so the redirected Inertia visit resends fresh categories
    let created = app
        .post("/categories")
        .acting_as(&user_a)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", &version)
        .json(&CategoryPayload {
            name: "Fresh Once Cat",
            icon: "food",
            color: "amber",
        })
        .await;
    created.assert_redirect_to("/categories");

    let refreshed = app
        .get("/categories")
        .acting_as(&user_a)
        .with_cookies_from(&created)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", &version)
        .header("X-Inertia-Except-Once-Props", format!("{user_a_key},defaults"))
        .await;
    refreshed.assert_ok();
    refreshed
        .assert_inertia()
        .has_count("categories", 13)
        .missing("defaults");

    // Next visit without mutation omits categories again
    let cached_again = app
        .get("/transactions")
        .acting_as(&user_a)
        .with_cookies_from(&refreshed)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", &version)
        .header("X-Inertia-Except-Once-Props", format!("{user_a_key},defaults"))
        .await;
    cached_again.assert_ok();
    cached_again.assert_inertia().missing("categories").missing("defaults");

    cleanup_user(user_a.id).await;
    cleanup_user(user_b.id).await;
}
