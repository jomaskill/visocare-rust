use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::actions;
use crate::models::{Patient, PatientContact, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ContactEntry {
    #[validate(required.message("Conte o que aconteceu no contato."), max_length(2000).message("O campo conteúdo não deve conter mais de :max caracteres."))]
    pub body: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    Valid(input): Valid<ContactEntry>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    actions::patients::record_contact(&mut patient, &input.body).await?;

    inertia::flash("toast", "Contato registrado!")?;

    Ok(Redirect::back())
}

/// Rewrites what was noted; the moment it was logged stays.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    patient: Patient,
    mut contact: PatientContact,
    Valid(input): Valid<ContactEntry>,
) -> laravel::Result<Redirect> {
    authorize(&user, &patient, &contact)?;

    update!(contact { body: input.body }).await?;

    inertia::flash("toast", "Contato atualizado.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    contact: PatientContact,
) -> laravel::Result<Redirect> {
    authorize(&user, &patient, &contact)?;

    actions::patients::delete_contact(&mut patient, contact).await?;

    inertia::flash("toast", "Contato removido.")?;

    Ok(Redirect::back())
}

fn authorize(user: &User, patient: &Patient, contact: &PatientContact) -> laravel::Result<()> {
    laravel::abort_unless(patient.is_active_for(user) && contact.patient_id == patient.id, 404)
}
