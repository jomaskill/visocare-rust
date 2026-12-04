use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil;
use laravel::validation::Sometimes;

use crate::models::{Patient, PatientFollowUpStatus, User};

/// The list rows send only the status; the record's panel also sends the
/// next contact date, so a row change keeps the date the panel set.
#[laravel::input]
#[validate(authenticated)]
pub struct FollowUp {
    #[validate(invalid = "Selecione um estado de follow-up válido.")]
    pub status: PatientFollowUpStatus,
    #[validate(invalid = "Informe uma data válida.")]
    pub contact_on: Sometimes<Option<civil::Date>>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    Valid(input): Valid<FollowUp>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let contact_on = input
        .contact_on
        .present()
        .copied()
        .unwrap_or(patient.follow_up_contact_on);

    update!(patient {
        follow_up_status: input.status,
        follow_up_contact_on: contact_on,
    })
    .await?;

    inertia::flash("toast", "Follow-up atualizado.")?;

    Ok(Redirect::back())
}
