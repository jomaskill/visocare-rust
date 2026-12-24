use laravel::model::{create, update};
use laravel::prelude::*;

use super::{offered, published};
use crate::http::handlers::waitlist::{Whatsapp, looks_automated};
use crate::models::{EvaluationRequest, PreferredDay, PreferredPeriod};
use crate::support::whatsapp;

#[laravel::input]
#[validate(anyone)]
pub struct EvaluationDetails {
    #[validate(
        required.message("Informe seu nome."),
        max_length(120).message("O nome pode ter no máximo :max caracteres."),
    )]
    pub name: String,
    #[validate(required.message("Informe um WhatsApp com DDD, no formato (31) 99999-8888."), Whatsapp)]
    pub phone: String,
    #[serde(default)]
    #[validate(max_items(100))]
    pub services: Vec<i64>,
    #[serde(default)]
    #[validate(max_items(6), invalid = "Escolha dias da lista.")]
    pub preferred_days: Vec<PreferredDay>,
    #[validate(
        required.message("Escolha um período."),
        invalid = "Escolha um período da lista."
    )]
    pub preferred_period: PreferredPeriod,
    #[validate(max_length(500).message("O recado não deve ter mais de :max caracteres."))]
    pub note: Option<String>,
    #[validate(accepted.message("É preciso concordar para enviar o pedido."))]
    pub consent: bool,
    /// The honeypot and the form's render time, as on the waitlist form.
    pub website: Option<String>,
    pub t: Option<String>,
}

/// Asks for an evaluation. The answer never tells a bot it was caught.
pub async fn store(Params(slug): Params<String>, Valid(input): Valid<EvaluationDetails>) -> laravel::Result<Redirect> {
    let page = published(&slug).await?;
    let back = Redirect::to(format!("/quanto-custa/{slug}"));

    if looks_automated(input.website.as_deref(), input.t.as_deref()) {
        return Ok(back);
    }

    let phone = whatsapp::usable_digits(&input.phone).unwrap_or_default();
    let services: Vec<String> = offered(&page)
        .await?
        .into_iter()
        .filter(|item| input.services.contains(&item.id))
        .map(|item| item.name)
        .collect();

    // Sending the form again corrects the request instead of repeating it.
    let waiting = EvaluationRequest::query()
        .filter(EvaluationRequest::waiting_for(page.user_id))
        .filter(EvaluationRequest::phone.eq(&phone))
        .first()
        .await?;

    match waiting {
        Some(mut request) => {
            update!(request {
                name: input.name,
                services: services,
                preferred_days: input.preferred_days,
                preferred_period: input.preferred_period,
                note: input.note,
                consent_accepted_at: laravel::now(),
            })
            .await?;
        }
        None => {
            create!(EvaluationRequest {
                user_id: page.user_id,
                name: input.name,
                phone: phone,
                services: services,
                preferred_days: input.preferred_days,
                preferred_period: input.preferred_period,
                note: input.note,
                consent_accepted_at: laravel::now(),
            })
            .await?;
        }
    }

    Ok(back)
}
