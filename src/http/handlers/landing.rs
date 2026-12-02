use laravel::head::{self, Head, OgImage};
use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::http::handlers::waitlist;
use crate::models::LeadProfession;

const TITLE: &str = "VisoCare — prontuário, fotos e assinatura eletrônica para estética avançada";
const DESCRIPTION: &str = "Prontuário, fotos e assinatura eletrônica avançada com trilha de evidências e verificação pública, para dentistas HOF, biomédicos e enfermeiros estetas que atendem sozinhos. Beta fechado, por convite.";

pub async fn show() -> laravel::Result<Page> {
    head::merge(
        Head::new()
            .exact_title(TITLE)
            .description(DESCRIPTION)
            .canonical()
            .og_image(OgImage::new("/og-image.jpg").alt(TITLE).size(1200, 630)),
    );

    let professions: Vec<_> = LeadProfession::ALL
        .iter()
        .map(|profession| json!({ "value": profession.value(), "label": profession.label() }))
        .collect();

    Ok(inertia::render(
        "Landing",
        props! {
            professions,
            formToken => waitlist::form_token()?,
        },
    ))
}
