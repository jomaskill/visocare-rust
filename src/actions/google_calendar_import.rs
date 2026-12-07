//! Reads what changed in the professional's VisoCare calendar in Google
//! Agenda back into the agenda, ported from the PHP app's
//! `ReconcileGoogleCalendarEvents`. A visit moved in Google moves here, a
//! visit deleted there leaves the agenda, an event added there shows up as a
//! slot to link to a patient, and anything Google changed that VisoCare owns
//! (the title and description) is written back.

use laravel::crypt;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil;
use serde_json::Value;

use crate::actions::google_calendar_export::{self, active_patient, app_url, unlink};
use crate::jobs::google_calendar::ExportAppointmentToGoogle;
use crate::models::{
    Appointment, AppointmentRemoval, GoogleCalendarConnection, GoogleCalendarConnectionStatus, UnlinkedGoogleSlot,
};
use crate::support::google::calendar;
use crate::support::google::events::{self, EventTimes};
use crate::support::scheduling;

/// More pages than this in one run is a runaway listing: the run stops and
/// keeps the old sync token, so the next run starts over.
const MAX_PAGES: usize = 100;

/// How far ahead an event added in Google is shown as a slot.
const SLOT_WINDOW_DAYS: i64 = 365;

/// What one reconciliation run did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub pages: usize,
    pub applied: usize,
    pub flagged_for_review: usize,
    pub deleted_appointments: usize,
    pub reexport_queued: usize,
    pub full_resync: bool,
    pub completed: bool,
}

#[derive(Default)]
struct Applied {
    applied: bool,
    flagged: bool,
    removed: bool,
    reexport: bool,
}

/// Lists the calendar's changes since the stored sync token, or everything
/// when there is none or Google expired it (410), and applies each event. A
/// calendar Google no longer has pauses syncing as `calendar_deleted`.
pub async fn reconcile(connection: &mut GoogleCalendarConnection) -> laravel::Result<Report> {
    let Some(calendar_id) = connection.google_calendar_id.clone().filter(|_| connection.is_synced()) else {
        return Ok(Report {
            completed: true,
            ..Report::default()
        });
    };

    let access_token = connection.fresh_access_token().await?;

    let stored_sync_token = connection.decrypted_sync_token()?;
    let mut report = Report {
        full_resync: stored_sync_token.is_none(),
        completed: true,
        ..Report::default()
    };
    let mut page_token: Option<String> = None;
    let mut last_sync_token: Option<String> = None;

    loop {
        report.pages += 1;

        if report.pages > MAX_PAGES {
            report.completed = false;

            break;
        }

        let sync_token = stored_sync_token.clone().filter(|_| !report.full_resync);

        let page = match calendar::list_events(
            &access_token,
            &calendar_id,
            sync_token.as_deref(),
            page_token.as_deref(),
        )
        .await
        {
            Ok(page) => page,
            Err(error) if !report.full_resync && error.reason() == "gone" => {
                update!(connection {
                    sync_token: None::<String>
                })
                .await?;
                report.full_resync = true;
                report.pages = 0;
                page_token = None;

                continue;
            }
            Err(error) if error.reason() == "not_found" => {
                connection
                    .pause(GoogleCalendarConnectionStatus::CalendarDeleted)
                    .await?;
                report.completed = false;

                return Ok(report);
            }
            Err(error) => return Err(error.into()),
        };

        for event in &page.events {
            let applied = apply_event(connection, &calendar_id, event).await?;

            report.applied += usize::from(applied.applied);
            report.flagged_for_review += usize::from(applied.flagged);
            report.deleted_appointments += usize::from(applied.removed);
            report.reexport_queued += usize::from(applied.reexport);
        }

        if page.next_sync_token.is_some() {
            last_sync_token = page.next_sync_token;
        }

        page_token = page.next_page_token;

        if page_token.is_none() {
            break;
        }
    }

    if report.completed
        && let Some(sync_token) = last_sync_token
    {
        update!(connection {
            sync_token: Some(crypt::encrypt_string(&sync_token)?),
            last_synced_at: Some(laravel::now().timestamp()),
        })
        .await?;
    }

    Ok(report)
}

async fn apply_event(
    connection: &GoogleCalendarConnection,
    calendar_id: &str,
    event: &Value,
) -> laravel::Result<Applied> {
    let Some(event_id) = event["id"].as_str().filter(|id| !id.is_empty()) else {
        return Ok(Applied::default());
    };

    let appointment = Appointment::query()
        .filter(Appointment::user_id.eq(connection.user_id))
        .filter(Appointment::google_calendar_id.eq(calendar_id))
        .filter(Appointment::google_event_id.eq(event_id))
        .first()
        .await?;

    let Some(mut appointment) = appointment else {
        apply_unlinked_slot(connection, event_id, event).await?;

        return Ok(Applied::default());
    };

    if is_cancelled(event) {
        return apply_cancelled_event(&mut appointment).await;
    }

    let Some(patient) = active_patient(&appointment).await? else {
        return Ok(Applied::default());
    };

    if appointment.is_cancelled() {
        return Ok(Applied::default());
    }

    apply_active_event(&mut appointment, &patient.name, event).await
}

/// Keeps one slot per event added in Google, inside the window from today
/// to a year ahead. An event VisoCare created for an appointment that no
/// longer exists is not a slot, unless Google still has the event of an
/// appointment removed because it was deleted there.
async fn apply_unlinked_slot(
    connection: &GoogleCalendarConnection,
    event_id: &str,
    event: &Value,
) -> laravel::Result<()> {
    if events::belongs_to_connection(event_id, connection.id) && !has_removal(connection, event_id).await? {
        return Ok(());
    }

    let slot = UnlinkedGoogleSlot::query()
        .filter(UnlinkedGoogleSlot::google_calendar_connection_id.eq(connection.id))
        .filter(UnlinkedGoogleSlot::google_event_id.eq(event_id))
        .first()
        .await?;

    let times = EventTimes::from_event(event);
    let within_window = match times {
        Some(times) => within_slot_window(times.scheduled_on)?,
        None => false,
    };

    let times = match times {
        Some(times) if within_window && !is_cancelled(event) => times,
        _ => {
            if let Some(slot) = slot {
                slot.delete().await?;
            }

            return Ok(());
        }
    };

    let etag = event["etag"].as_str().map(str::to_owned);
    let recurring_event_id = event["recurringEventId"].as_str().map(str::to_owned);
    let summary = event["summary"]
        .as_str()
        .map(|summary| summary.chars().take(1024).collect::<String>());

    match slot {
        Some(mut slot) => {
            update!(slot {
                google_etag: etag,
                recurring_event_id: recurring_event_id,
                summary: summary,
                scheduled_on: times.scheduled_on,
                starts_at: times.starts_at,
                duration_minutes: times.duration_minutes,
            })
            .await?;
        }
        None => {
            create!(UnlinkedGoogleSlot {
                user_id: connection.user_id,
                google_calendar_connection_id: connection.id,
                google_event_id: event_id,
                google_etag: etag,
                recurring_event_id: recurring_event_id,
                summary: summary,
                scheduled_on: times.scheduled_on,
                starts_at: times.starts_at,
                duration_minutes: times.duration_minutes,
            })
            .await?;
        }
    }

    Ok(())
}

fn within_slot_window(day: civil::Date) -> laravel::Result<bool> {
    let today = scheduling::today()?;

    Ok(day >= today && day <= today.checked_add(SLOT_WINDOW_DAYS.days())?)
}

async fn has_removal(connection: &GoogleCalendarConnection, event_id: &str) -> laravel::Result<bool> {
    AppointmentRemoval::query()
        .filter(AppointmentRemoval::user_id.eq(connection.user_id))
        .filter(AppointmentRemoval::google_event_id.eq(event_id))
        .exists()
        .await
}

/// An event VisoCare deleted for a cancellation only loses its stale link;
/// any other deletion was the professional's, in Google Agenda.
async fn apply_cancelled_event(appointment: &mut Appointment) -> laravel::Result<Applied> {
    if appointment.is_cancelled() {
        unlink(appointment).await?;

        return Ok(Applied::default());
    }

    let removed = google_calendar_export::delete_removed_in_google(appointment)
        .await?
        .is_some();

    Ok(Applied {
        removed,
        ..Applied::default()
    })
}

/// Compares the event's times with what VisoCare last sent (the snapshot)
/// and what the appointment says now. Google moving the event moves the
/// visit; VisoCare moving it is re-exported; both moving it apart flags the
/// visit for the professional to review, and VisoCare's time is re-asserted.
async fn apply_active_event(
    appointment: &mut Appointment,
    patient_name: &str,
    event: &Value,
) -> laravel::Result<Applied> {
    let mut needs_reexport = content_differs(appointment, patient_name, event)?;

    let Some(remote) = EventTimes::from_event(event) else {
        return finish(appointment, Applied::default(), needs_reexport).await;
    };

    let snapshot = appointment.google_synced_scheduled_on.map(|scheduled_on| EventTimes {
        scheduled_on,
        starts_at: appointment.google_synced_starts_at,
        duration_minutes: appointment.google_synced_duration_minutes,
    });
    let local = EventTimes {
        scheduled_on: appointment.scheduled_on,
        starts_at: appointment.starts_at,
        duration_minutes: Some(appointment.duration_minutes),
    };
    let etag = event["etag"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| appointment.google_etag.clone());

    if snapshot.is_some_and(|snapshot| remote.same_as(&snapshot)) {
        return finish(appointment, Applied::default(), needs_reexport).await;
    }

    let applied = if snapshot.is_some_and(|snapshot| local.same_as(&snapshot)) {
        let (previous_scheduled_on, previous_starts_at) = (appointment.scheduled_on, appointment.starts_at);
        let duration_minutes = remote.duration_minutes.unwrap_or(appointment.duration_minutes);

        update!(appointment {
            previous_scheduled_on: Some(previous_scheduled_on),
            previous_starts_at: previous_starts_at,
            rescheduled_at: Some(laravel::now().timestamp()),
            scheduled_on: remote.scheduled_on,
            starts_at: remote.starts_at,
            duration_minutes: duration_minutes,
            google_time_changed_at: Some(laravel::now().timestamp()),
            google_synced_scheduled_on: Some(remote.scheduled_on),
            google_synced_starts_at: remote.starts_at,
            google_synced_duration_minutes: remote.duration_minutes,
            google_etag: etag,
        })
        .await?;

        Applied {
            applied: true,
            ..Applied::default()
        }
    } else if remote.same_as(&local) {
        update!(appointment {
            google_synced_scheduled_on: Some(remote.scheduled_on),
            google_synced_starts_at: remote.starts_at,
            google_synced_duration_minutes: remote.duration_minutes,
            google_etag: etag,
        })
        .await?;

        Applied {
            applied: true,
            ..Applied::default()
        }
    } else {
        update!(appointment {
            google_needs_review_at: Some(laravel::now().timestamp()),
        })
        .await?;
        needs_reexport = true;

        Applied {
            flagged: true,
            ..Applied::default()
        }
    };

    finish(appointment, applied, needs_reexport).await
}

async fn finish(appointment: &mut Appointment, mut applied: Applied, needs_reexport: bool) -> laravel::Result<Applied> {
    if needs_reexport {
        update!(appointment {
            google_sync_pending_at: Some(laravel::now().timestamp()),
        })
        .await?;

        ExportAppointmentToGoogle::dispatch_for(appointment).await?;
    }

    applied.reexport = needs_reexport;

    Ok(applied)
}

/// The title and description are VisoCare's: an edit to either in Google
/// is overwritten.
fn content_differs(appointment: &Appointment, patient_name: &str, event: &Value) -> laravel::Result<bool> {
    let expected = events::payload(appointment, patient_name, &app_url())?;

    Ok(event.get("summary") != expected.get("summary") || event.get("description") != expected.get("description"))
}

fn is_cancelled(event: &Value) -> bool {
    event["status"].as_str() == Some("cancelled")
}
