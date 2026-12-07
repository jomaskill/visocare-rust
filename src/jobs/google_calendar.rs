//! The Google Calendar sync jobs, ported from the PHP app's `app/Jobs`. A
//! connection whose access Google revoked is paused by the call that found
//! out; the job reports it and stops, as retrying cannot help.

use laravel::cache;
use laravel::prelude::*;
use laravel::queue::{Attempt, IntoMiddleware, Next, Queueable, job, middleware};

use crate::actions::{google_calendar_export, google_calendar_import, google_calendar_push};
use crate::models::{Appointment, GoogleCalendarConnection, GoogleCalendarConnectionStatus};
use crate::support::google::{CalendarError, calendar};

/// Exports one appointment's change to Google.
#[derive(Queueable)]
pub struct ExportAppointmentToGoogle {
    pub appointment_id: i64,
}

#[job(
    name = "google-calendar.export-appointment",
    tries = 5,
    backoff = [10.seconds(), 1.minutes(), 5.minutes(), 15.minutes()],
)]
impl ExportAppointmentToGoogle {
    fn middleware(&self) -> impl IntoMiddleware {
        without_overlapping(format!("export-appointment:{}", self.appointment_id), Some(10))
    }

    async fn handle(self) -> laravel::Result<()> {
        let Some(mut appointment) = Appointment::find(self.appointment_id).await? else {
            return Ok(());
        };

        report_revoked(
            google_calendar_export::sync_appointment(&mut appointment)
                .await
                .map(drop),
        )
    }
}

impl ExportAppointmentToGoogle {
    /// Queues the export when the professional has an active connection.
    /// Inside a transaction the job waits for the commit.
    pub async fn dispatch_for(appointment: &Appointment) -> laravel::Result<()> {
        let connected = GoogleCalendarConnection::query()
            .filter(GoogleCalendarConnection::user_id.eq(appointment.user_id))
            .filter(GoogleCalendarConnection::status.eq(GoogleCalendarConnectionStatus::Active))
            .exists()
            .await?;

        if connected {
            Self {
                appointment_id: appointment.id,
            }
            .dispatch()
            .await?;
        }

        Ok(())
    }
}

/// Exports everything a connection's calendar is missing, after connecting
/// and on every polling sweep.
#[derive(Queueable)]
pub struct ExportPendingAppointmentsToGoogle {
    pub connection_id: i64,
}

#[job(name = "google-calendar.export-pending", tries = 3)]
impl ExportPendingAppointmentsToGoogle {
    fn middleware(&self) -> impl IntoMiddleware {
        without_overlapping(format!("export-pending:{}", self.connection_id), Some(30))
    }

    async fn handle(self) -> laravel::Result<()> {
        let Some(connection) = GoogleCalendarConnection::find(self.connection_id).await? else {
            return Ok(());
        };

        report_revoked(google_calendar_export::sync_pending(&connection).await.map(drop))
    }
}

/// Reads a connection's calendar changes back into the agenda. A run
/// already going covers this one, so an overlapping run is dropped.
#[derive(Queueable)]
pub struct ReconcileGoogleCalendar {
    pub connection_id: i64,
}

#[job(
    name = "google-calendar.reconcile",
    tries = 3,
    timeout = 80.seconds(),
    backoff = [30.seconds(), 2.minutes(), 10.minutes()],
)]
impl ReconcileGoogleCalendar {
    fn middleware(&self) -> impl IntoMiddleware {
        without_overlapping(format!("reconcile:{}", self.connection_id), None)
    }

    async fn handle(self) -> laravel::Result<()> {
        let Some(mut connection) = GoogleCalendarConnection::find(self.connection_id).await? else {
            return Ok(());
        };

        report_revoked(google_calendar_import::reconcile(&mut connection).await.map(drop))
    }
}

/// Opens a push channel on a connection's calendar.
#[derive(Queueable)]
pub struct WatchGoogleCalendar {
    pub connection_id: i64,
}

#[job(name = "google-calendar.watch", tries = 3)]
impl WatchGoogleCalendar {
    fn middleware(&self) -> impl IntoMiddleware {
        without_overlapping(format!("watch:{}", self.connection_id), Some(30))
    }

    async fn handle(self) -> laravel::Result<()> {
        let Some(mut connection) = GoogleCalendarConnection::find(self.connection_id).await? else {
            return Ok(());
        };

        report_revoked(google_calendar_push::start_watch(&mut connection).await.map(drop))
    }
}

/// The every-minute polling sweep.
#[derive(Queueable)]
pub struct ReconcileDueGoogleCalendars;

#[job(name = "google-calendar.reconcile-due")]
impl ReconcileDueGoogleCalendars {
    async fn handle(self) -> laravel::Result<()> {
        google_calendar_push::dispatch_due_reconciliations().await.map(drop)
    }
}

/// The hourly renewal of push channels about to expire.
#[derive(Queueable)]
pub struct RenewGoogleCalendarChannels;

#[job(name = "google-calendar.renew-channels")]
impl RenewGoogleCalendarChannels {
    async fn handle(self) -> laravel::Result<()> {
        google_calendar_push::renew_expiring_channels().await.map(drop)
    }
}

/// Deletes an erased patient's events from a professional's calendar. The
/// ids are captured before the erasure, since the rows naming them are gone
/// by the time this runs. A paused connection holds the deletion back until
/// it is active again; a calendar the professional has since replaced, or
/// no connection at all, leaves nothing to delete.
#[derive(Queueable)]
pub struct DeleteGoogleEventsForErasedPatient {
    pub user_id: i64,
    pub calendar_id: String,
    pub event_ids: Vec<String>,
}

#[job(
    name = "google-calendar.delete-erased-patient-events",
    retry_for = 168.hours(),
    backoff = [1.hours(), 6.hours(), 24.hours()],
)]
impl DeleteGoogleEventsForErasedPatient {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let Some(mut connection) = GoogleCalendarConnection::query()
            .filter(GoogleCalendarConnection::user_id.eq(self.user_id))
            .first()
            .await?
        else {
            return Ok(());
        };

        if !connection.is_active() {
            attempt.release(1.hours());

            return Ok(());
        }

        if connection.google_calendar_id.as_deref() != Some(self.calendar_id.as_str()) {
            return Ok(());
        }

        report_revoked(self.delete_events(&mut connection).await)
    }
}

impl DeleteGoogleEventsForErasedPatient {
    async fn delete_events(&self, connection: &mut GoogleCalendarConnection) -> laravel::Result<()> {
        let access_token = connection.fresh_access_token().await?;

        for event_id in &self.event_ids {
            calendar::delete_event(&access_token, &self.calendar_id, event_id).await?;
        }

        Ok(())
    }
}

/// Keeps two runs for the same appointment or connection apart. A run that
/// finds the lock taken comes back after `release_after_seconds`, or is
/// dropped without one. A crashed run's lock expires after ten minutes.
#[middleware]
async fn without_overlapping(
    attempt: &Attempt,
    next: Next,
    key: String,
    release_after_seconds: Option<i64>,
) -> laravel::Result<()> {
    let lock = cache::lock(&format!("google-calendar:{key}"), 10.minutes())?;

    if !lock.acquire().await? {
        match release_after_seconds {
            Some(seconds) => attempt.release(seconds.seconds()),
            None => attempt.delete(),
        }

        return Ok(());
    }

    let result = next.run().await;
    lock.release().await?;

    result
}

fn report_revoked(result: laravel::Result<()>) -> laravel::Result<()> {
    match result {
        Err(error) if matches!(error.downcast_ref(), Some(CalendarError::AccessRevoked(_))) => {
            laravel::report(error);

            Ok(())
        }
        result => result,
    }
}
