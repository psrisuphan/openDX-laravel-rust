use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{
    account, auth, categories, notifications, recurring, settings, summary, transactions, trash,
};

pub fn routes(route: &mut Router) {
    route.get("/", auth::home);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route
            .post("/login", auth::login)
            .middleware(Throttle::per_minute(10).bucket("login"));
        route.get("/register", auth::show_register);
        route.post("/register", auth::register);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/settings", settings::show);
        route.put("/settings/timezone", settings::update_timezone);

        route.get("/account", account::show);
        // Both forms re-check the account password, so they share a per-user limit like /login (BR-10).
        route
            .put("/account/password", account::update_password)
            .middleware(Throttle::per_minute(10).bucket("password-confirm"));
        route.post("/account/logout-all", account::logout_all);
        route
            .delete("/account", account::destroy)
            .middleware(Throttle::per_minute(10).bucket("password-confirm"));

        route.get("/categories", categories::index);
        route.post("/categories", categories::store);
        route.put("/categories/{id}", categories::update);
        route.post("/categories/{id}/hide", categories::hide);
        route.post("/categories/{id}/unhide", categories::unhide);

        route.get("/recurring", recurring::index);
        route.get("/recurring/create", recurring::create);
        route.post("/recurring", recurring::store);
        route.get("/recurring/{id}/edit", recurring::edit);
        route.put("/recurring/{id}", recurring::update);
        route.delete("/recurring/{id}", recurring::destroy);

        route.get("/notifications", notifications::index);
        route.get("/summary", summary::show);

        route.get("/transactions", transactions::index);
        route.get("/transactions/create", transactions::create);
        route
            .post("/transactions", transactions::store)
            .middleware(LimitUploads::megabytes(3));
        route.get("/transactions/{id}", transactions::show);
        route.get("/transactions/{id}/edit", transactions::edit);
        route
            .put("/transactions/{id}", transactions::update)
            .middleware(LimitUploads::megabytes(3));
        route.post("/transactions/{id}/confirm", transactions::confirm);
        route.post("/transactions/{id}/unconfirm", transactions::unconfirm);
        route.delete("/transactions/{id}", transactions::destroy);

        route.get("/trash", trash::index);
        route.post("/trash/{id}/restore", trash::restore);
        route.delete("/trash/{id}", trash::destroy);
        route.delete("/trash", trash::empty);
    });

    route.fallback(async || laravel::abort(404));
}
