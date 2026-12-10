use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_visiting_root_are_redirected_to_login(app: Application) {
    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_health_endpoint_responds(app: Application) {
    app.get("/up").await.assert_ok();
}
