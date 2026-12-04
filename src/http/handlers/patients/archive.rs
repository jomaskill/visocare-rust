use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::actions;
use crate::http::handlers::patients;
use crate::models::{Patient, User};

/// There is no "delete patient": while the prontuário is inside its legal
/// retention period, destroying it is not an option the clinic has. Archiving
/// takes the patient out of daily use and keeps the signed records.
pub async fn store(Authenticated(user): Authenticated<User>, mut patient: Patient) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    actions::patients::archive(&mut patient, &user).await?;

    inertia::flash(
        "toast",
        "Paciente arquivado. Os documentos assinados continuam guardados.",
    )?;

    Ok(redirect!(patients::index))
}
