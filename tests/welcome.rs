use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_visiting_root_are_redirected_to_login(app: Application) {
    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_health_endpoint_responds(app: Application) {
    app.get("/up").await.assert_ok();
}

#[laravel::test]
async fn pwa_manifest_service_worker_and_icons_are_served_from_public(app: Application) {
    let manifest = app.get("/manifest.webmanifest").await;
    manifest.assert_ok();
    let manifest_ct = manifest.header("content-type").unwrap_or_default().to_ascii_lowercase();
    assert!(
        manifest_ct.contains("manifest") || manifest_ct.contains("json"),
        "expected manifest/json content-type, got {manifest_ct:?}"
    );
    let parsed = manifest.json();
    assert_eq!(parsed["id"], "/");
    assert_eq!(parsed["start_url"], "/");
    assert_eq!(parsed["scope"], "/");
    assert_eq!(parsed["display"], "standalone");
    assert!(parsed["icons"].as_array().is_some_and(|icons| icons.len() >= 3));

    let sw = app.get("/sw.js").await;
    sw.assert_ok();
    let sw_ct = sw.header("content-type").unwrap_or_default().to_ascii_lowercase();
    assert!(
        sw_ct.contains("javascript"),
        "expected javascript content-type for /sw.js, got {sw_ct:?}"
    );
    assert!(sw.text().contains("skipWaiting"));
    // Verify /sw.js is not pinned with an immutable far-future Cache-Control header.
    let sw_cache = sw.header("cache-control").unwrap_or_default().to_ascii_lowercase();
    assert!(
        !sw_cache.contains("immutable"),
        "service worker must not be served immutable, got cache-control: {sw_cache:?}"
    );

    let favicon = app.get("/icons/favicon.svg").await;
    favicon.assert_ok();
    assert!(
        favicon
            .header("content-type")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .contains("svg")
    );

    for path in [
        "/icons/icon-192.png",
        "/icons/icon-512.png",
        "/icons/icon-512-maskable.png",
        "/icons/apple-touch-icon.png",
    ] {
        let icon = app.get(path).await;
        icon.assert_ok();
        assert!(
            icon.header("content-type")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .contains("png"),
            "expected png content-type for {path}"
        );
    }
}
