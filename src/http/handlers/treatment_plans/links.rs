use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{TreatmentPlan, TreatmentPlanStatus, User};

/// The PHP page's "Gerar link": a link already handed out keeps working, and
/// the plan counts as sent whatever state it was in.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut treatment_plan: TreatmentPlan,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(treatment_plan.is_owned_by(&user), 404)?;

    let public_token = treatment_plan
        .public_token
        .clone()
        .unwrap_or_else(|| laravel::str::random(32));

    update!(treatment_plan {
        public_token: Some(public_token),
        status: TreatmentPlanStatus::Sent,
    })
    .await?;

    inertia::flash("toast", "Link gerado! Compartilhe com o paciente.")?;

    Ok(Redirect::back())
}
