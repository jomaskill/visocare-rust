use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Patient, Procedure, User};

/// Photos and returns go with it, through the foreign keys' cascade.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    procedure: Procedure,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user) && procedure.patient_id == patient.id, 404)?;

    procedure.delete().await?;

    inertia::flash("toast", "Procedimento removido.")?;

    Ok(Redirect::back())
}
