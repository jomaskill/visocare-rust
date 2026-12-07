use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use super::{KIND, Term};
use crate::models::{Patient, User};
use crate::support::patient_agreements;
use crate::support::signing_links::Origin;

/// Saves the term as filled in and issues its link, so the patient can read
/// and sign it on their own device.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    input: ValidRequest<Term>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    let origin = Origin::of(input.request());
    let (term, _) = input.into_parts();

    patient_agreements::prepare_for_remote_signing(&user, &patient, KIND, term.form_data(), &origin).await?;

    inertia::flash("toast", "Link gerado. Copie e envie para a paciente.")?;

    Ok(Redirect::back())
}
