use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::http::handlers::scheduling::confirmation::{abort_if_closed, abort_unless_on_agenda};
use crate::models::{Appointment, AppointmentOutcome, User};
use crate::support::scheduling;

#[laravel::input]
#[validate(authenticated)]
pub struct Outcome {
    #[validate(
        required.message("Escolha um desfecho."),
        invalid = "Escolha um desfecho da lista."
    )]
    pub outcome: AppointmentOutcome,
}

/// Records what happened at the visit. Whether the patient came or missed it
/// can only be told from the visit day on, while a cancellation may come any
/// time. A cancellation frees the slot in Google Agenda, so it is flagged for
/// the next sync.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut appointment: Appointment,
    Valid(input): Valid<Outcome>,
) -> laravel::Result<Redirect> {
    abort_unless_on_agenda(&user, &appointment).await?;
    abort_if_closed(&appointment)?;

    let cancelled = input.outcome == AppointmentOutcome::Cancelado;

    if !cancelled && appointment.scheduled_on > scheduling::today()? {
        invalid!(appointment => "Este agendamento ainda não aconteceu.");
    }

    let sync_pending_at = flag_for_sync(&appointment, cancelled);

    update!(appointment {
        outcome: input.outcome,
        outcome_at: laravel::now(),
        google_sync_pending_at: sync_pending_at,
    })
    .await?;
    export_if(cancelled, &appointment).await?;

    Ok(Redirect::back())
}

/// Reopens the visit. An attendance that already has its procedure recorded
/// stays, and undoing a cancellation puts the visit back on Google Agenda.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    mut appointment: Appointment,
) -> laravel::Result<Redirect> {
    abort_unless_on_agenda(&user, &appointment).await?;

    if appointment.outcome == Some(AppointmentOutcome::Compareceu) && appointment.procedure_id.is_some() {
        invalid!(appointment => "Este atendimento tem um procedimento registrado e não pode ser desfeito.");
    }

    let was_cancelled = appointment.is_cancelled();
    let sync_pending_at = flag_for_sync(&appointment, was_cancelled);

    update!(appointment {
        outcome: None::<AppointmentOutcome>,
        outcome_at: None::<Timestamp>,
        google_sync_pending_at: sync_pending_at,
    })
    .await?;
    export_if(was_cancelled, &appointment).await?;

    Ok(Redirect::back())
}

fn flag_for_sync(appointment: &Appointment, changes_google: bool) -> Option<Timestamp> {
    if changes_google {
        Some(laravel::now().timestamp())
    } else {
        appointment.google_sync_pending_at
    }
}

/// Only a cancellation, or undoing one, changes the visit's Google event.
async fn export_if(changes_google: bool, appointment: &Appointment) -> laravel::Result<()> {
    if changes_google {
        crate::jobs::google_calendar::ExportAppointmentToGoogle::dispatch_for(appointment).await?;
    }

    Ok(())
}
