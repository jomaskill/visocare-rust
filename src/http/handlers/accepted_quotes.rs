use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Patient, TreatmentPlan, TreatmentPlanAnswer, User, preference_label};
use crate::support::legal_time::TIMEZONE;
use crate::support::money::brl;
use crate::support::{dates, whatsapp};

/// A quote the patient accepted and nobody booked yet, as the dashboard
/// lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptedQuote {
    id: i64,
    plan_id: i64,
    patient_id: i64,
    patient_name: String,
    title: String,
    /// `Fases 1 e 2 · R$ 2.080,00`.
    summary: String,
    preference: Option<String>,
    note: Option<String>,
    accepted_on: Option<String>,
    whatsapp_url: Option<String>,
}

/// The longest waiting come first.
pub async fn waiting(user: &User) -> laravel::Result<Vec<AcceptedQuote>> {
    let answers = TreatmentPlanAnswer::query()
        .with(TreatmentPlanAnswer::treatment_plan.with(TreatmentPlan::patient))
        .filter(TreatmentPlanAnswer::waiting_for(user))
        .order_by(TreatmentPlanAnswer::accepted_at)
        .order_by(TreatmentPlanAnswer::id)
        .get()
        .await?;

    answers
        .into_iter()
        .map(|answer| {
            let plan = &answer.treatment_plan;
            let patient: &Patient = &plan.patient;

            Ok(AcceptedQuote {
                id: answer.id,
                plan_id: plan.id,
                patient_id: patient.id,
                patient_name: patient.name.clone(),
                title: plan.title.clone(),
                summary: summary(&answer),
                preference: answer.preferred_period.map(|period| {
                    preference_label(
                        answer.preferred_days.as_ref().map_or(&[], |days| days.as_slice()),
                        period,
                    )
                }),
                note: answer.note.clone(),
                accepted_on: answer
                    .accepted_at
                    .map(|moment| moment.in_tz(TIMEZONE))
                    .transpose()?
                    .map(|local| dates::day_and_month(local.date())),
                whatsapp_url: patient
                    .phone
                    .as_deref()
                    .and_then(whatsapp::usable_digits)
                    .map(|digits| whatsapp::url(&digits, whatsapp::GREETING)),
            })
        })
        .collect()
}

pub fn summary(answer: &TreatmentPlanAnswer) -> String {
    let phases: Vec<String> = answer
        .accepted_phases
        .iter()
        .flat_map(|phases| phases.iter())
        .map(ToString::to_string)
        .collect();
    let named = match phases.split_last() {
        None => "Orçamento".to_owned(),
        Some((only, [])) => format!("Fase {only}"),
        Some((last, others)) => format!("Fases {} e {last}", others.join(", ")),
    };

    format!("{named} · {}", brl(answer.accepted_total.unwrap_or_default()))
}

/// Takes the quote off the waiting list; the plan stays approved.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut treatment_plan_answer: TreatmentPlanAnswer,
) -> laravel::Result<Redirect> {
    let plan = TreatmentPlan::find_or_fail(treatment_plan_answer.treatment_plan_id).await?;
    laravel::abort_unless(plan.is_owned_by(&user), 404)?;

    update!(treatment_plan_answer {
        dismissed_at: Some(laravel::now()),
    })
    .await?;

    inertia::flash("toast", "Aceite dispensado.")?;

    Ok(Redirect::back())
}
