use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Patient, ResultPage};

/// "Meu Resultado", opened by the patient from the link alone. It says
/// nothing about them: only the professional is named. Links of archived
/// patients stop working, as their other public pages do.
pub async fn show(Params(token): Params<String>) -> laravel::Result<Page> {
    let page = ResultPage::query()
        .filter(ResultPage::token.eq(token.as_str()))
        .filter(ResultPage::live())
        .filter(ResultPage::patient.exists_where(Patient::deleted_at.is_null()))
        .first_or_fail()
        .await?;

    let patient = Patient::find_or_fail(page.patient_id).await?;
    let professional = patient.user().first_or_fail().await?;

    head::merge(Head::new().title("Meu Resultado").hidden_from_robots());

    Ok(inertia::render(
        "result-pages/Show",
        props! {
            professional => props! {
                name => professional.name.clone(),
                registration => professional.professional_registration(),
            },
        },
    ))
}
