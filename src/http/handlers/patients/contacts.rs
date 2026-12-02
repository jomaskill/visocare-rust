use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions;
use crate::models::{Patient, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewContact {
    #[validate(required.message("Conte o que aconteceu no contato."), max_length(2000))]
    pub body: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    Valid(input): Valid<NewContact>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    actions::patients::record_contact(&mut patient, &input.body).await?;

    inertia::flash("toast", "Contato registrado!")?;

    Ok(Redirect::back())
}
