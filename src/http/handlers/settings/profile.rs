use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::models::{ProfessionalCouncil, User};
use crate::rules::{Cpf, ProfessionalRegistration};
use crate::support::legal_time;
use crate::support::signatures::professional_terms;

#[laravel::input(fills = User)]
#[validate(authenticated)]
pub struct UpdateProfile {
    #[validate(required.message("Informe seu nome."), max_length(255).message("O campo nome não deve conter mais de :max caracteres."))]
    pub name: String,
    #[validate(max_length(20).message("O campo título não deve conter mais de :max caracteres."))]
    pub title: Option<String>,
    #[validate(
        required.message("Selecione o conselho profissional."),
        invalid = "Selecione o conselho profissional.",
    )]
    pub council: Option<ProfessionalCouncil>,
    #[validate(
        required.message("Informe seu registro profissional."),
        max_length(50).message("O campo :attribute não deve conter mais de :max caracteres."),
        ProfessionalRegistration,
    )]
    pub council_registration: Option<String>,
    #[validate(max_length(14).message("O campo :attribute não deve conter mais de :max caracteres."), Cpf)]
    pub cpf: Option<String>,
}

pub async fn show(user: Authenticated<User>, session: Session) -> laravel::Result<Page> {
    head::merge(Head::new().title("Configurações").hidden_from_robots());

    let councils: Vec<_> = ProfessionalCouncil::ALL
        .iter()
        .map(|council| {
            json!({
                "value": council.value(),
                "acronym": council.acronym(),
                "label": council.label(),
                "registrationExample": format!("{} {}", council.acronym(), council.registration_example()),
            })
        })
        .collect();

    let accepted_at = match user.electronic_terms_accepted_at {
        Some(accepted_at) if user.has_accepted_electronic_terms(professional_terms::CURRENT_VERSION) => {
            Some(legal_time::legal(accepted_at)?)
        }
        _ => None,
    };

    let plan = user.subscription_plan().await?.label();

    Ok(inertia::render(
        "settings/Profile",
        props! {
            councils,
            plan,
            profile => json!({
                "name": user.name,
                "title": user.title,
                "council": user.council.map(ProfessionalCouncil::value),
                "councilRegistration": user.council_registration,
                "cpf": user.cpf,
                "signatureData": user.signature_data,
            }),
            electronicTerms => json!({
                "text": professional_terms::CURRENT_TEXT,
                "version": professional_terms::CURRENT_VERSION,
                "acceptedAt": accepted_at,
            }),
            twoFactor => super::two_factor::props(&user, &session),
            googleAccount => super::google_account::props(&user, &session).await?,
            googleCalendar => super::google_calendar::props(&user, &session).await?,
            claude => super::mcp_tokens::props(&user).await?,
        },
    ))
}

/// The registry is snapshotted onto every signature, so it may be corrected
/// but never cleared once set...
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<UpdateProfile>,
) -> laravel::Result<Redirect> {
    update!(user { ..input }).await?;

    inertia::flash("toast", "Dados atualizados.")?;

    Ok(Redirect::back())
}
