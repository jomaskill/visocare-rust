use laravel::prelude::*;

use crate::http::handlers::{landing, privacy};

/// The complete list of indexable pages. Everything else is a patient-facing
/// document, a signed link or the authenticated workspace, so adding a URL here
/// is a deliberate decision, never derived from the route list.
pub async fn show() -> laravel::Result<Response> {
    let urls = [route!(landing::show)?, route!(privacy::show)?];

    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    for url in urls {
        xml.push_str(&format!("<url><loc>{}</loc></url>\n", escape(&url)));
    }
    xml.push_str("</urlset>");

    Ok(xml.with_header("content-type", "application/xml; charset=UTF-8"))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}
