use laravel::db;
use laravel::http::{Next, Request, Response, middleware};
use laravel::str::Uuid;

pub const USER_ID: Uuid = Uuid::from_u128(0x019b_0000_0000_7000_8000_0000_0000_0001);

pub fn enabled() -> bool {
    matches!(laravel::config().app.env.as_str(), "local" | "testing")
}

#[middleware]
pub async fn require_demo_environment(request: Request, next: Next) -> laravel::Result<Response> {
    if !enabled() {
        laravel::abort!(404);
    }

    let exists = db::query!("SELECT EXISTS (SELECT 1 FROM users WHERE id = {USER_ID})")
        .scalar::<bool>()
        .await?
        .unwrap_or(false);
    if !exists {
        return Ok(Response::new((
            laravel::http::StatusCode::SERVICE_UNAVAILABLE,
            "Run cargo run -- db:seed to create the local demo account.",
        )));
    }

    Ok(next.run(request).await)
}
