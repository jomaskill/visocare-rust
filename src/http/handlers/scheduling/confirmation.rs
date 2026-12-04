use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::models::{Appointment, Patient, User};

/// The patient said they are coming. Confirming twice keeps the first time.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut appointment: Appointment,
) -> laravel::Result<Redirect> {
    abort_unless_on_agenda(&user, &appointment).await?;
    abort_if_closed(&appointment)?;

    if appointment.confirmed_at.is_none() {
        update!(appointment {
            confirmed_at: laravel::now(),
        })
        .await?;
    }

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut appointment: Appointment,
) -> laravel::Result<Redirect> {
    abort_unless_on_agenda(&user, &appointment).await?;
    abort_if_closed(&appointment)?;

    update!(appointment {
        confirmed_at: None::<Timestamp>,
    })
    .await?;

    Ok(Redirect::back())
}

/// Only the professional's own visits of active patients can be acted on,
/// as archived patients' visits are off the agenda.
pub(super) async fn abort_unless_on_agenda(user: &User, appointment: &Appointment) -> laravel::Result<()> {
    laravel::abort_unless(appointment.user_id == user.id, 404)?;

    let patient = Patient::find_or_fail(appointment.patient_id).await?;

    laravel::abort_unless(patient.is_active_for(user), 404)
}

/// Once the visit has an outcome, its confirmation is history.
pub(super) fn abort_if_closed(appointment: &Appointment) -> laravel::Result<()> {
    if appointment.outcome.is_some() {
        invalid!(appointment => "Este atendimento já tem um desfecho registrado.");
    }

    Ok(())
}
