use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use super::{phase_totals, shared_plan};
use crate::models::{PreferredDay, PreferredPeriod, TreatmentPlan, TreatmentPlanAnswer, TreatmentPlanStatus};

#[laravel::input]
#[validate(anyone)]
pub struct Acceptance {
    #[serde(default)]
    #[validate(max_items(20))]
    pub phases: Vec<i64>,
    /// The chosen phases' total as the patient saw it, in cents.
    pub seen_total: i64,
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

/// The patient accepts the phases they want and says when they can come. It
/// commits nobody to a price: the professional still books the visit.
pub async fn store(Params(token): Params<String>, Valid(input): Valid<Acceptance>) -> laravel::Result<Redirect> {
    let shared = shared_plan(&token).await?;

    db::transaction(async |_| {
        let mut plan = TreatmentPlan::query()
            .filter(TreatmentPlan::id.eq(shared.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        // A second tap finds the plan already accepted...
        if plan.status == TreatmentPlanStatus::Approved {
            return Ok(());
        }

        if !plan.status.can_be_accepted() {
            invalid!(phases => "Este orçamento não está mais disponível. Fale com o consultório.");
        }

        let chosen: Vec<(i64, i64)> = phase_totals(&plan)
            .into_iter()
            .filter(|(phase, _)| input.phases.contains(phase))
            .collect();

        if chosen.is_empty() {
            invalid!(phases => "Escolha ao menos uma fase.");
        }

        let total: i64 = chosen.iter().map(|(_, total)| total).sum();

        if total != input.seen_total {
            invalid!(phases => "O orçamento foi atualizado. Confira os valores antes de aceitar.");
        }

        let phases: Vec<i64> = chosen.into_iter().map(|(phase, _)| phase).collect();
        let mut answer = TreatmentPlanAnswer::of(&plan).await?;

        update!(answer {
            accepted_at: Some(laravel::now()),
            accepted_phases: Some(phases),
            accepted_total: Some(i32::try_from(total)?),
            preferred_days: Some(input.preferred_days),
            preferred_period: Some(input.preferred_period),
            note: input.note,
            appointment_id: None::<i64>,
            dismissed_at: None::<Timestamp>,
        })
        .await?;

        update!(plan {
            status: TreatmentPlanStatus::Approved
        })
        .await
    })
    .await?;

    Ok(Redirect::to(format!("/orcamento/{token}")))
}
