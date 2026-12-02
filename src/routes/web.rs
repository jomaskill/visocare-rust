use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{dashboard, landing, patients, privacy, session, settings, waitlist};

pub fn routes(route: &mut Router) {
    route.get("/", landing::show);
    route.get("/privacidade", privacy::show);

    route
        .post("/lista-de-espera", waitlist::store)
        .middleware(Throttle::per_minute(10).bucket("waitlist"));

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", session::create);
        route.post("/login", session::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", session::destroy);
        route.get("/inicio", dashboard::show);
        route.get("/patients", patients::index);

        route.get("/settings", settings::profile::show);
        route.patch("/settings/profile", settings::profile::update);
        route.put("/settings/signature", settings::signature::store);
        route.delete("/settings/signature", settings::signature::destroy);
        route.post("/settings/electronic-terms", settings::electronic_terms::store);
        route.put("/settings/password", settings::password::update);
    });

    route.fallback(async || laravel::abort(404));
}
