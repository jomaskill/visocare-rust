//! Pushes the professional's appointments into their VisoCare calendar in
//! Google Agenda, ported from the PHP app's `SyncAppointmentToGoogle` and
//! `SyncPendingAppointmentsToGoogle`. Each sync reads the appointment as it
//! stands, so running it twice, or after a newer edit, does no harm.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::Value;

use crate::models::{
    Appointment, AppointmentOutcome, AppointmentRemoval, AppointmentRemovalReason, GoogleCalendarConnection,
    GoogleCalendarConnectionStatus, Patient,
};
use crate::support::google::calendar::{self, StoredEvent};
use crate::support::google::{CalendarError, events};
use crate::support::scheduling;

/// What a sync did at Google.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncResult {
    Exported,
    Updated,
    Deleted,
    Skipped,
    /// The event was deleted in Google Agenda, so the appointment went too.
    DeletedInGoogle,
}

/// Creates, updates or deletes the appointment's event. Without a synced
/// connection nothing happens and the appointment stays flagged, so a later
/// sweep picks it up. Past visits and those of archived patients are never
/// exported. A failed Google call is returned so the job retries it.
pub async fn sync_appointment(appointment: &mut Appointment) -> laravel::Result<SyncResult> {
    let Some(mut connection) = GoogleCalendarConnection::query()
        .filter(GoogleCalendarConnection::user_id.eq(appointment.user_id))
        .first()
        .await?
    else {
        return Ok(SyncResult::Skipped);
    };

    let Some(calendar_id) = connection.google_calendar_id.clone().filter(|_| connection.is_synced()) else {
        return Ok(SyncResult::Skipped);
    };

    let pending_at = appointment.google_sync_pending_at;

    let Some(patient) = active_patient(appointment).await? else {
        clear_pending(appointment, pending_at).await?;

        return Ok(SyncResult::Skipped);
    };

    if appointment.is_cancelled() {
        return delete_cancelled(appointment, &mut connection, &calendar_id, pending_at).await;
    }

    if appointment.scheduled_on < scheduling::today()? {
        clear_pending(appointment, pending_at).await?;

        return Ok(SyncResult::Skipped);
    }

    export(appointment, &patient, &mut connection, &calendar_id, pending_at).await
}

/// Exports every appointment the connection's calendar is missing or behind
/// on, and deletes the events of cancelled ones. One failing appointment
/// does not stop the rest; a revoked grant does.
pub async fn sync_pending(connection: &GoogleCalendarConnection) -> laravel::Result<usize> {
    let Some(calendar_id) = connection.google_calendar_id.clone() else {
        return Ok(0);
    };

    let cancelled_here = Appointment::outcome.eq(AppointmentOutcome::Cancelado)
        & Appointment::google_calendar_id.eq(calendar_id.clone());
    let unsynced = Appointment::google_event_id.is_null()
        | Appointment::google_calendar_id.is_null()
        | Appointment::google_calendar_id.ne(calendar_id)
        | Appointment::google_sync_pending_at.is_not_null();
    let exportable = Appointment::upcoming(scheduling::today()?) & unsynced;

    let pending = Appointment::query()
        .filter(Appointment::user_id.eq(connection.user_id))
        .filter(Appointment::patient.exists_where(Patient::deleted_at.is_null()))
        .filter(cancelled_here | exportable)
        .get()
        .await?;

    let mut handled = 0;

    for mut appointment in pending {
        match sync_appointment(&mut appointment).await {
            Ok(_) => handled += 1,
            Err(error) if matches!(error.downcast_ref(), Some(CalendarError::RequestFailed(_))) => {
                laravel::report(error);
            }
            Err(error) => return Err(error),
        }
    }

    Ok(handled)
}

/// Takes an appointment whose event was deleted in Google Agenda off the
/// agenda, keeping a snapshot of it. Nothing happens when the appointment
/// was cancelled or relinked meanwhile.
pub async fn delete_removed_in_google(appointment: &Appointment) -> laravel::Result<Option<AppointmentRemoval>> {
    db::transaction(async |_| {
        let Some(locked) = Appointment::query()
            .filter(Appointment::id.eq(appointment.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };

        if locked.is_cancelled()
            || locked.google_event_id != appointment.google_event_id
            || locked.google_calendar_id != appointment.google_calendar_id
        {
            return Ok(None);
        }

        let removal = create!(AppointmentRemoval {
            user_id: locked.user_id,
            patient_id: locked.patient_id,
            procedure_id: locked.procedure_id,
            appointment_id: locked.id,
            origin: locked.origin,
            visit_type: locked.visit_type,
            outcome: locked.outcome,
            scheduled_on: locked.scheduled_on,
            starts_at: locked.starts_at,
            duration_minutes: locked.duration_minutes,
            google_event_id: locked.google_event_id.clone(),
            reason: AppointmentRemovalReason::DeletedInGoogle,
            removed_at: laravel::now(),
        })
        .await?;

        locked.delete().await?;

        Ok(Some(removal))
    })
    .await
}

/// Where the event's description sends the professional.
pub fn app_url() -> String {
    laravel::url::to("/inicio")
}

/// The appointment's patient, unless archived.
pub(crate) async fn active_patient(appointment: &Appointment) -> laravel::Result<Option<Patient>> {
    Patient::query()
        .filter(Patient::id.eq(appointment.patient_id))
        .filter(Patient::deleted_at.is_null())
        .first()
        .await
}

/// Forgets the appointment's event, which no longer exists at Google.
pub(crate) async fn unlink(appointment: &mut Appointment) -> laravel::Result<()> {
    update!(appointment {
        google_calendar_id: None::<String>,
        google_event_id: None::<String>,
        google_etag: None::<String>,
        google_synced_scheduled_on: None::<civil::Date>,
        google_synced_starts_at: None::<Timestamp>,
        google_synced_duration_minutes: None::<i16>,
    })
    .await
}

async fn delete_cancelled(
    appointment: &mut Appointment,
    connection: &mut GoogleCalendarConnection,
    calendar_id: &str,
    pending_at: Option<Timestamp>,
) -> laravel::Result<SyncResult> {
    let Some(event_id) = appointment
        .google_event_id
        .clone()
        .filter(|_| appointment.google_calendar_id.as_deref() == Some(calendar_id))
    else {
        clear_pending(appointment, pending_at).await?;

        return Ok(SyncResult::Skipped);
    };

    let access_token = connection.fresh_access_token().await?;

    if let Err(error) = calendar::delete_event(&access_token, calendar_id, &event_id).await {
        return Err(unauthorized(connection, error).await?);
    }

    unlink(appointment).await?;
    clear_pending(appointment, pending_at).await?;

    Ok(SyncResult::Deleted)
}

async fn export(
    appointment: &mut Appointment,
    patient: &Patient,
    connection: &mut GoogleCalendarConnection,
    calendar_id: &str,
    pending_at: Option<Timestamp>,
) -> laravel::Result<SyncResult> {
    let access_token = connection.fresh_access_token().await?;
    let payload = events::payload(appointment, &patient.name, &app_url())?;

    let linked_event = appointment
        .google_event_id
        .clone()
        .filter(|_| appointment.google_calendar_id.as_deref() == Some(calendar_id));

    let (stored, result) = match linked_event {
        Some(event_id) => match calendar::patch_event(&access_token, calendar_id, &event_id, &payload).await {
            Ok(stored) => (stored, SyncResult::Updated),
            Err(error) if matches!(error.reason(), "not_found" | "gone") => {
                return deleted_in_google(appointment, connection, &access_token, calendar_id, pending_at).await;
            }
            Err(error) => return Err(unauthorized(connection, error).await?),
        },
        None => (
            insert_or_recover(appointment, connection, &access_token, calendar_id, payload).await?,
            SyncResult::Exported,
        ),
    };

    let (scheduled_on, starts_at, duration_minutes) = (
        appointment.scheduled_on,
        appointment.starts_at,
        appointment.duration_minutes,
    );

    update!(appointment {
        google_calendar_id: Some(calendar_id.to_owned()),
        google_event_id: Some(stored.id),
        google_etag: Some(stored.etag),
        google_synced_at: Some(laravel::now().timestamp()),
        google_synced_scheduled_on: Some(scheduled_on),
        google_synced_starts_at: starts_at,
        google_synced_duration_minutes: Some(duration_minutes),
    })
    .await?;

    clear_pending(appointment, pending_at).await?;

    Ok(result)
}

/// The linked event is gone at Google. When the whole calendar went with
/// it, syncing pauses until the professional recreates it; otherwise the
/// professional deleted the visit in Google Agenda.
async fn deleted_in_google(
    appointment: &mut Appointment,
    connection: &mut GoogleCalendarConnection,
    access_token: &str,
    calendar_id: &str,
    pending_at: Option<Timestamp>,
) -> laravel::Result<SyncResult> {
    if !calendar::calendar_exists(access_token, calendar_id).await? {
        connection
            .pause(GoogleCalendarConnectionStatus::CalendarDeleted)
            .await?;

        return Ok(SyncResult::Skipped);
    }

    if delete_removed_in_google(appointment).await?.is_some() {
        return Ok(SyncResult::DeletedInGoogle);
    }

    clear_pending(appointment, pending_at).await?;

    Ok(SyncResult::Skipped)
}

/// Inserts the event under its deterministic id. A conflict means an earlier
/// attempt already created it (or it was deleted and lingers as cancelled),
/// so it is patched back to life instead.
async fn insert_or_recover(
    appointment: &Appointment,
    connection: &mut GoogleCalendarConnection,
    access_token: &str,
    calendar_id: &str,
    mut payload: Value,
) -> laravel::Result<StoredEvent> {
    let event_id = events::event_id(connection.id, appointment.id);
    payload["id"] = Value::from(event_id.clone());

    match calendar::insert_event(access_token, calendar_id, &payload).await {
        Ok(stored) => Ok(stored),
        Err(error) if error.reason() == "conflict" => {
            payload["status"] = Value::from("confirmed");

            Ok(calendar::patch_event(access_token, calendar_id, &event_id, &payload).await?)
        }
        Err(error) => Err(unauthorized(connection, error).await?),
    }
}

/// A rejected access token is marked expired, so the retry refreshes it.
async fn unauthorized(
    connection: &mut GoogleCalendarConnection,
    error: CalendarError,
) -> laravel::Result<laravel::Error> {
    if error.reason() == "unauthorized" {
        update!(connection {
            access_token_expires_at: laravel::now().timestamp(),
        })
        .await?;
    }

    Ok(error.into())
}

/// Clears the sync flag, unless an edit made while Google was being called
/// flagged the appointment again.
async fn clear_pending(appointment: &mut Appointment, pending_at: Option<Timestamp>) -> laravel::Result<()> {
    let Some(pending_at) = pending_at else {
        return Ok(());
    };

    update!(Appointment::query()
        .filter(Appointment::id.eq(appointment.id))
        .filter(Appointment::google_sync_pending_at.eq(pending_at)) {
        google_sync_pending_at: None::<Timestamp>,
    })
    .await?;

    appointment.google_sync_pending_at = None;

    Ok(())
}
