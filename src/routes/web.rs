use laravel::prelude::*;

use crate::demo::require_demo_environment;
use crate::http::handlers::{categories, welcome};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(require_demo_environment).group(|route| {
        route.get("/categories", categories::index);
        route.post("/categories", categories::store);
        route.put("/categories/{id}", categories::update);
        route.post("/categories/{id}/hide", categories::hide);
        route.post("/categories/{id}/unhide", categories::unhide);
    });

    route.fallback(async || laravel::abort(404));
}
