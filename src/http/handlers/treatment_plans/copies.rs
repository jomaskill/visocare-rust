use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{TreatmentPlan, TreatmentPlanStatus, User};

/// The copy starts over as a draft and is not shared: it gets no public link.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    treatment_plan: TreatmentPlan,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 404)?;

    create!(TreatmentPlan {
        patient_id: treatment_plan.patient_id,
        user: &user,
        title: format!("{} (cópia)", treatment_plan.title),
        background_image_path: treatment_plan.background_image_path,
        markers: treatment_plan.markers,
        total_price: treatment_plan.total_price,
        status: TreatmentPlanStatus::Draft,
    })
    .await?;

    inertia::flash("toast", "Orçamento duplicado como rascunho.")?;

    Ok(Redirect::back())
}
