use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{landing, privacy, waitlist};

pub fn routes(route: &mut Router) {
    route.get("/", landing::show);
    route.get("/privacidade", privacy::show);

    route
        .post("/lista-de-espera", waitlist::store)
        .middleware(Throttle::per_minute(10).bucket("waitlist"));

    route.fallback(async || laravel::abort(404));
}
