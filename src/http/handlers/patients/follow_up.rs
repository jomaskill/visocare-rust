use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Patient, PatientFollowUpStatus, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FollowUp {
    #[validate(invalid = "Selecione um estado de follow-up válido.")]
    pub status: PatientFollowUpStatus,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    Valid(input): Valid<FollowUp>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    update!(patient {
        follow_up_status: input.status
    })
    .await?;

    inertia::flash("toast", "Follow-up atualizado.")?;

    Ok(Redirect::back())
}
