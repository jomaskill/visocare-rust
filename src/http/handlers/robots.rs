use laravel::prelude::*;

use crate::http::handlers::sitemap;

const RULES: &str = "\
User-agent: *
Allow: /$
Allow: /privacidade
Disallow: /admin
Disallow: /dashboard
Disallow: /patients
Disallow: /procedures
Disallow: /treatment-plans
Disallow: /documents
Disallow: /gallery
Disallow: /settings
Disallow: /login
Disallow: /convite
Disallow: /assinar
Disallow: /verificar
Disallow: /orcamento
Disallow: /meu-resultado
Disallow: /quanto-custa
Disallow: /print
Disallow: /livewire
Disallow: /cdn-cgi/
";

/// Served by a route rather than a static file so the sitemap's host comes from
/// the request, the same on local, staging and production.
pub async fn show() -> laravel::Result<Response> {
    let body = format!("{RULES}\nSitemap: {}\n", route!(sitemap::show)?);

    Ok(body.with_header("content-type", "text/plain; charset=UTF-8"))
}
