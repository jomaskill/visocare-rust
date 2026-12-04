use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{TreatmentPlan, TreatmentPlanStatus, User};

#[laravel::input]
#[validate(authenticated)]
pub struct PlanStatus {
    #[validate(invalid = "Selecione um status válido.")]
    pub status: TreatmentPlanStatus,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut treatment_plan: TreatmentPlan,
    Valid(input): Valid<PlanStatus>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 404)?;

    update!(treatment_plan { status: input.status }).await?;

    inertia::flash("toast", "Status atualizado.")?;

    Ok(Redirect::back())
}
