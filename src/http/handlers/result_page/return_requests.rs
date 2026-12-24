use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{Step, Visit, booked_return};
use crate::models::{Patient, PreferredDay, PreferredPeriod, ProcedureCategory, ReturnRequest};
use crate::support::returns::ReturnProjection;

#[laravel::input]
#[validate(anyone)]
pub struct ReturnWish {
    #[validate(
        required.message("Escolha um procedimento."),
        invalid = "Escolha um procedimento da lista."
    )]
    pub category: ProcedureCategory,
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
}

/// "Quero voltar". The professional's agenda is never shown: the patient says
/// when they can come and the professional answers with a visit.
pub async fn store(
    Params(token): Params<String>,
    session: Session,
    Valid(input): Valid<ReturnWish>,
) -> laravel::Result<Redirect> {
    let visit = Visit::resolve(&token).await?;
    laravel::abort_unless(visit.step(&session)? == Step::Open, 403)?;

    let patient = &visit.patient;
    let Some(projection) = ReturnProjection::for_patient(patient, None)
        .await?
        .into_iter()
        .find(|projection| projection.category == input.category)
    else {
        invalid!(category => "Escolha um procedimento da lista.");
    };

    db::transaction(async |_| {
        // Two taps at once would otherwise both ask...
        Patient::query()
            .filter(Patient::id.eq(patient.id))
            .lock_for_update()
            .first()
            .await?;

        let waiting = ReturnRequest::query()
            .filter(ReturnRequest::patient_id.eq(patient.id))
            .filter(ReturnRequest::category.eq(input.category))
            .filter(ReturnRequest::open())
            .exists()
            .await?;

        if waiting || booked_return(patient, input.category).await?.is_some() {
            return Ok(());
        }

        create!(ReturnRequest {
            patient: patient,
            category: input.category,
            expected_return: projection.expected_return,
            preferred_days: input.preferred_days,
            preferred_period: input.preferred_period,
            note: input.note,
        })
        .await?;

        Ok(())
    })
    .await?;

    Ok(Redirect::to(format!("/meu-resultado/{token}")))
}
