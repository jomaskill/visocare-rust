use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Patient, User};
use crate::support::patient_agreements::{self, ContractIdentity};

/// Fills in the CPF and address the contract needs without leaving the page.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    Valid(identity): Valid<ContractIdentity>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    patient_agreements::save_identity(&mut patient, identity).await?;

    inertia::flash("toast", "Dados do paciente salvos.")?;

    Ok(Redirect::back())
}
