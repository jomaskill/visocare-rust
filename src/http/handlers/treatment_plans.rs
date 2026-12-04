use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::models::{Patient, TreatmentPlan, TreatmentPlanStatus, User};
use crate::support::legal_time;

pub mod copies;
pub mod status;

#[laravel::query]
#[derive(Serialize)]
pub struct PlanFilters {
    #[validate(max_length(100))]
    pub busca: Option<String>,
    pub status: Option<TreatmentPlanStatus>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanRow {
    id: i64,
    patient_name: String,
    title: String,
    total: String,
    status: TreatmentPlanStatus,
    status_label: &'static str,
    created_on: Option<String>,
    whatsapp_message: String,
}

/// Plans of archived patients stay out: the PHP list loads the patient
/// without trashed rows and cannot render them...
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PlanFilters>,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Orçamentos Visuais").hidden_from_robots());

    let search = filters.busca.as_deref().map(str::trim).filter(|term| !term.is_empty());

    let plans = TreatmentPlan::query()
        .with(TreatmentPlan::patient)
        .filter(TreatmentPlan::for_user(&user))
        .filter(TreatmentPlan::patient.exists_where(Patient::deleted_at.is_null()))
        .filter(search.map(TreatmentPlan::matching))
        .filter(filters.status.map(|status| TreatmentPlan::status.eq(status)))
        .order_by(TreatmentPlan::created_at.desc())
        .order_by(TreatmentPlan::id.desc())
        .paginate(15)
        .await?
        .appends(&filters)
        .map(row);

    let has_patients = Patient::query().filter(Patient::for_user(&user)).exists().await?;

    Ok(inertia::render(
        "treatment-plans/Index",
        props! {
            plans,
            filters => props! {
                search => search.unwrap_or_default(),
                status => filters.status,
            },
            statuses => TreatmentPlanStatus::ALL.map(|status| json!({ "value": status, "label": status.label() })),
            hasPatients => has_patients,
        },
    ))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    treatment_plan: TreatmentPlan,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 404)?;

    treatment_plan.delete().await?;

    inertia::flash("toast", "Orçamento removido.")?;

    Ok(Redirect::back())
}

fn row(plan: TreatmentPlan) -> PlanRow {
    let total = plan.formatted_total();

    PlanRow {
        whatsapp_message: format!(
            "Olá {}! Preparei um orçamento personalizado para você: *{}* no valor de *{total}*. Gostaria de conversar sobre o plano de tratamento? 😊",
            plan.patient.name, plan.title
        ),
        created_on: plan
            .created_at
            .and_then(|moment| moment.in_tz(legal_time::TIMEZONE).ok())
            .map(|local| local.strftime("%d/%m/%Y").to_string()),
        id: plan.id,
        patient_name: plan.patient.name.clone(),
        title: plan.title,
        total,
        status: plan.status,
        status_label: plan.status.label(),
    }
}
