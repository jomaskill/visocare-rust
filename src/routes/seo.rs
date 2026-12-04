use laravel::http::middleware::CacheHeaders;
use laravel::prelude::*;

use crate::http::handlers::{robots, sitemap};

/// Outside the `web` group: a session cookie on these responses would keep
/// shared caches from honouring `public`.
pub fn routes(route: &mut Router) {
    route
        .middleware(CacheHeaders::new().public().max_age(1.hours()).etag())
        .group(|route| {
            route.get("/sitemap.xml", sitemap::show);
            route.get("/robots.txt", robots::show);
        });
}
