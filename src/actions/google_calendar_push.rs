//! Keeps VisoCare told about changes in the professional's Google calendar:
//! push channels Google pings on every change, their weekly renewal, the
//! pings themselves, and the polling sweep that covers calendars without a
//! working channel. Ported from the PHP app's `StartGoogleCalendarWatch`,
//! `RenewExpiringGoogleCalendarChannels`, `AcceptGoogleCalendarNotification`
//! and `DispatchDueGoogleCalendarReconciliations`.

use laravel::crypt;
use laravel::model::update;
use laravel::prelude::*;

use crate::config::services::Google;
use crate::jobs::google_calendar::{ExportPendingAppointmentsToGoogle, ReconcileGoogleCalendar};
use crate::models::{GoogleCalendarConnection, GoogleCalendarConnectionStatus};
use crate::support::google::{CalendarError, calendar};
use crate::support::signatures::archiver::constant_time_eq;

/// Google keeps a channel open for at most a week.
const CHANNEL_TTL_SECONDS: i64 = 604_800;

/// The headers of one Google push notification.
#[derive(Clone, Debug)]
pub struct Notification {
    pub channel_id: String,
    pub channel_token: String,
    pub resource_id: String,
    pub resource_state: String,
}

/// A notification whose token or resource does not match the channel.
#[derive(Debug, thiserror::Error)]
#[error("google_calendar_notification_rejected:{0}")]
pub struct NotificationRejected(pub &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationOutcome {
    Queued,
    Ignored,
}

pub fn push_enabled() -> bool {
    laravel::config().section::<Google>().calendar_push_enabled
}

/// Opens a new push channel on the connection's calendar, then closes the
/// one it replaces. Nothing happens while push is off or without an HTTPS
/// webhook address Google can call. Returns whether a channel was opened.
pub async fn start_watch(connection: &mut GoogleCalendarConnection) -> laravel::Result<bool> {
    let Some(calendar_id) = connection.google_calendar_id.clone().filter(|_| connection.is_synced()) else {
        return Ok(false);
    };

    if !push_enabled() {
        return Ok(false);
    }

    let address = webhook_address()?;

    if !address.starts_with("https://") {
        return Ok(false);
    }

    let access_token = connection.fresh_access_token().await?;

    let previous = connection
        .channel_id
        .clone()
        .zip(connection.channel_resource_id.clone());
    let channel_id = laravel::str::uuid().to_string();
    let channel_token = laravel::str::random(64);

    let watch = calendar::watch_events(
        &access_token,
        &calendar_id,
        &channel_id,
        &channel_token,
        &address,
        CHANNEL_TTL_SECONDS,
    )
    .await?;

    update!(connection {
        channel_id: Some(channel_id),
        channel_resource_id: Some(watch.resource_id),
        channel_token: Some(crypt::encrypt_string(&channel_token)?),
        channel_expires_at: Some(watch.expires_at),
    })
    .await?;

    if let Some((previous_channel, previous_resource)) = previous
        && let Err(error) = calendar::stop_channel(&access_token, &previous_channel, &previous_resource).await
    {
        laravel::report(error);
    }

    Ok(true)
}

/// Re-watches every synced calendar whose channel ends within a day, or
/// that has none. One calendar failing does not stop the others.
pub async fn renew_expiring_channels() -> laravel::Result<usize> {
    let threshold = laravel::now().plus(24.hours()).timestamp();

    let due = GoogleCalendarConnection::query()
        .filter(GoogleCalendarConnection::status.eq(GoogleCalendarConnectionStatus::Active))
        .filter(GoogleCalendarConnection::google_calendar_id.is_not_null())
        .filter(
            GoogleCalendarConnection::channel_expires_at.is_null()
                | GoogleCalendarConnection::channel_expires_at.le(threshold),
        )
        .get()
        .await?;

    let mut renewed = 0;

    for mut connection in due {
        match start_watch(&mut connection).await {
            Ok(opened) => renewed += usize::from(opened),
            Err(error) if error.downcast_ref::<CalendarError>().is_some() => laravel::report(error),
            Err(error) => return Err(error),
        }
    }

    Ok(renewed)
}

/// Checks a ping against the channel it names and queues a reconciliation
/// of that calendar. Pings for unknown channels, paused connections and the
/// `sync` handshake Google sends when a channel opens are ignored.
pub async fn accept_notification(notification: &Notification) -> laravel::Result<NotificationOutcome> {
    let Some(connection) = GoogleCalendarConnection::query()
        .filter(GoogleCalendarConnection::channel_id.eq(notification.channel_id.as_str()))
        .first()
        .await?
    else {
        return Ok(NotificationOutcome::Ignored);
    };

    if !constant_time_eq(
        connection.decrypted_channel_token()?.unwrap_or_default().as_bytes(),
        notification.channel_token.as_bytes(),
    ) {
        return Err(NotificationRejected("token_mismatch").into());
    }

    if !constant_time_eq(
        connection.channel_resource_id.as_deref().unwrap_or_default().as_bytes(),
        notification.resource_id.as_bytes(),
    ) {
        return Err(NotificationRejected("resource_mismatch").into());
    }

    if !connection.is_active() || notification.resource_state == "sync" {
        return Ok(NotificationOutcome::Ignored);
    }

    ReconcileGoogleCalendar {
        connection_id: connection.id,
    }
    .dispatch()
    .await?;

    Ok(NotificationOutcome::Queued)
}

/// Queues a reconciliation and a pending-export sweep for every synced
/// calendar that is due: never reconciled, a minute since the last run when
/// no channel is open, or a quarter of an hour when one is (a safety net for
/// lost pings).
pub async fn dispatch_due_reconciliations() -> laravel::Result<usize> {
    let now = laravel::now().timestamp();
    let short_threshold = laravel::now().minus(1.minutes()).timestamp();
    let long_threshold = laravel::now().minus(15.minutes()).timestamp();

    let without_channel = (GoogleCalendarConnection::channel_expires_at.is_null()
        | GoogleCalendarConnection::channel_expires_at.le(now))
        & GoogleCalendarConnection::last_synced_at.le(short_threshold);
    let with_channel = GoogleCalendarConnection::channel_expires_at.gt(now)
        & GoogleCalendarConnection::last_synced_at.le(long_threshold);

    let due = GoogleCalendarConnection::query()
        .filter(GoogleCalendarConnection::status.eq(GoogleCalendarConnectionStatus::Active))
        .filter(GoogleCalendarConnection::google_calendar_id.is_not_null())
        .filter(GoogleCalendarConnection::last_synced_at.is_null() | without_channel | with_channel)
        .get()
        .await?;

    for connection in &due {
        ReconcileGoogleCalendar {
            connection_id: connection.id,
        }
        .dispatch()
        .await?;
        ExportPendingAppointmentsToGoogle {
            connection_id: connection.id,
        }
        .dispatch()
        .await?;
    }

    Ok(due.len())
}

/// The webhook Google posts to: the configured address, else this app's route.
fn webhook_address() -> laravel::Result<String> {
    let configured = laravel::config().section::<Google>().calendar_webhook_url.clone();

    match configured.filter(|url| !url.is_empty()) {
        Some(url) => Ok(url),
        None => laravel::url::route(crate::http::handlers::google_calendar_webhook::store, ()),
    }
}
