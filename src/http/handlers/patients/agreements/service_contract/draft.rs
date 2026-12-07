use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use super::{ContractFigures, KIND};
use crate::models::{Patient, User};
use crate::support::patient_agreements;
use crate::support::signing_links::Origin;

/// Saves the contract as filled in and issues its link, so the patient can
/// read and sign it on their own device instead of at the counter.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    input: ValidRequest<ContractFigures>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let origin = Origin::of(input.request());
    let (figures, _) = input.into_parts();

    patient_agreements::guard_contract_data(&patient)?;

    patient_agreements::prepare_for_remote_signing(&user, &patient, KIND, figures.form_data(), &origin).await?;

    inertia::flash("toast", "Link gerado. Copie e envie para a paciente.")?;

    Ok(Redirect::back())
}
