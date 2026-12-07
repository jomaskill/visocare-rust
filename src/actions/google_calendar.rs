//! A professional's Google Calendar connection: the dedicated "VisoCare"
//! calendar it syncs into, recreating that calendar, and disconnecting.
//! Connecting and replacing the calendar queue the same sync jobs the PHP
//! actions queue.

use laravel::crypt;
use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};

use crate::actions::google_calendar_push;
use crate::jobs::google_calendar::{ExportPendingAppointmentsToGoogle, ReconcileGoogleCalendar, WatchGoogleCalendar};
use crate::models::{Appointment, GoogleCalendarConnection, GoogleCalendarConnectionStatus, User};
use crate::support::google::CalendarError;
use crate::support::google::calendar;
use crate::support::google::oauth::{self, CalendarGrant};
use crate::support::legal_time::TIMEZONE;

/// The name of the secondary calendar VisoCare creates and owns. With the
/// `calendar.app.created` scope it is the only calendar VisoCare can see.
pub const CALENDAR_NAME: &str = "VisoCare";

/// How a disconnect ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Disconnected {
    /// The VisoCare calendar was deleted at Google and the grant revoked.
    CalendarDeleted,
    /// Google had already revoked access, so only VisoCare's side was cleared
    /// and the professional deletes the calendar themselves.
    LocalOnly,
    NotConnected,
}

/// Stores a calendar consent for the professional. A first connection creates
/// the VisoCare calendar; a reconnection keeps the calendar Google still has,
/// or creates a fresh one when it is gone. A reconnection with a different
/// Google account that cannot see the existing calendar is refused with
/// `different_account`, touching nothing.
pub async fn connect(user: &User, grant: &CalendarGrant) -> laravel::Result<GoogleCalendarConnection> {
    let Some(mut connection) = GoogleCalendarConnection::for_user(user).await? else {
        return connect_first(user, grant).await;
    };

    if connection.status == GoogleCalendarConnectionStatus::CalendarDeleted {
        store_grant(&mut connection, grant).await?;
        replace_calendar(&mut connection, &grant.access_token).await?;

        return Ok(connection);
    }

    if let Some(calendar_id) = connection.google_calendar_id.clone() {
        if calendar::calendar_exists(&grant.access_token, &calendar_id).await? {
            store_grant(&mut connection, grant).await?;
            queue_sync(&connection).await?;

            return Ok(connection);
        }

        if connection.google_subject.as_deref() != Some(grant.google_subject.as_str()) {
            return Err(CalendarError::RequestFailed("different_account").into());
        }

        store_grant(&mut connection, grant).await?;
        replace_calendar(&mut connection, &grant.access_token).await?;

        return Ok(connection);
    }

    let calendar_id = calendar::create_calendar(&grant.access_token, CALENDAR_NAME, TIMEZONE).await?;

    store_grant(&mut connection, grant).await?;
    update!(connection {
        google_calendar_id: Some(calendar_id),
    })
    .await?;
    queue_sync(&connection).await?;

    Ok(connection)
}

/// Creates a new VisoCare calendar and points the connection at it. Every
/// appointment forgets the old calendar's events, so they export again, and
/// the old calendar's unlinked slots, sync token and push channel go.
pub async fn replace_calendar(connection: &mut GoogleCalendarConnection, access_token: &str) -> laravel::Result<()> {
    let calendar_id = calendar::create_calendar(access_token, CALENDAR_NAME, TIMEZONE).await?;

    db::transaction(async |_| {
        forget_exported_events(connection.user_id).await?;

        db::table("unlinked_google_slots")
            .filter(col("google_calendar_connection_id").eq(connection.id))
            .delete()
            .await?;

        update!(connection {
            google_calendar_id: Some(calendar_id),
            status: GoogleCalendarConnectionStatus::Active,
            status_changed_at: laravel::now(),
            sync_token: None::<String>,
            channel_id: None::<String>,
            channel_resource_id: None::<String>,
            channel_token: None::<String>,
            channel_expires_at: None::<Timestamp>,
        })
        .await?;

        Ok(())
    })
    .await?;

    ExportPendingAppointmentsToGoogle {
        connection_id: connection.id,
    }
    .dispatch()
    .await?;
    ReconcileGoogleCalendar {
        connection_id: connection.id,
    }
    .dispatch()
    .await?;

    if google_calendar_push::push_enabled() {
        WatchGoogleCalendar {
            connection_id: connection.id,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// Recreates the VisoCare calendar the professional deleted at Google.
pub async fn recreate(connection: &mut GoogleCalendarConnection, actor: &User) -> laravel::Result<()> {
    laravel::abort_unless(connection.user_id == actor.id && oauth::is_configured(), 403)?;

    let access_token = connection.fresh_access_token().await?;

    replace_calendar(connection, &access_token).await
}

/// Deletes the VisoCare calendar at Google, revokes the grant and forgets the
/// connection. Appointments stay in VisoCare. A failed calendar deletion
/// changes nothing, so the professional can try again.
pub async fn disconnect(user: &User) -> laravel::Result<Disconnected> {
    let Some(mut connection) = GoogleCalendarConnection::for_user(user).await? else {
        return Ok(Disconnected::NotConnected);
    };

    let access_token = match connection.fresh_access_token().await {
        Ok(token) => token,
        Err(error) if matches!(error.downcast_ref(), Some(CalendarError::AccessRevoked(_))) => {
            forget(&connection).await?;

            return Ok(Disconnected::LocalOnly);
        }
        Err(error) => return Err(error),
    };

    if let (Some(channel_id), Some(resource_id)) = (&connection.channel_id, &connection.channel_resource_id)
        && let Err(error) = calendar::stop_channel(&access_token, channel_id, resource_id).await
    {
        laravel::report(error);
    }

    if let Some(calendar_id) = &connection.google_calendar_id {
        calendar::delete_calendar(&access_token, calendar_id).await?;
    }

    if let Err(error) = oauth::revoke_token(&connection.decrypted_refresh_token()?).await {
        laravel::report(error);
    }

    forget(&connection).await?;

    Ok(Disconnected::CalendarDeleted)
}

/// A first connection. When the calendar cannot be created the new grant is
/// revoked, so no access is left behind without a connection to use it.
async fn connect_first(user: &User, grant: &CalendarGrant) -> laravel::Result<GoogleCalendarConnection> {
    let calendar_id = match calendar::create_calendar(&grant.access_token, CALENDAR_NAME, TIMEZONE).await {
        Ok(calendar_id) => calendar_id,
        Err(failure) => {
            if let Err(revoke_failure) = oauth::revoke_token(&grant.refresh_token).await {
                laravel::report(revoke_failure);
            }

            return Err(failure.into());
        }
    };

    let created = create!(GoogleCalendarConnection {
        user_id: user.id,
        google_subject: Some(grant.google_subject.as_str()),
        google_account_email: grant.google_account_email.as_deref(),
        access_token: crypt::encrypt_string(&grant.access_token)?,
        refresh_token: crypt::encrypt_string(&grant.refresh_token)?,
        access_token_expires_at: expiry(grant),
        granted_scopes: serde_json::to_string(&grant.granted_scopes)?,
        google_calendar_id: Some(calendar_id),
        status: GoogleCalendarConnectionStatus::Active,
        status_changed_at: laravel::now(),
    })
    .await;

    match created {
        Ok(connection) => {
            queue_sync(&connection).await?;

            Ok(connection)
        }
        Err(error) if db::is_unique_violation(&error) => Err(CalendarError::RequestFailed("already_connected").into()),
        Err(error) => Err(error),
    }
}

/// Exports what the calendar is missing and, with push on, opens a channel
/// and reads the calendar's current state.
async fn queue_sync(connection: &GoogleCalendarConnection) -> laravel::Result<()> {
    ExportPendingAppointmentsToGoogle {
        connection_id: connection.id,
    }
    .dispatch()
    .await?;

    if google_calendar_push::push_enabled() {
        WatchGoogleCalendar {
            connection_id: connection.id,
        }
        .dispatch()
        .await?;
        ReconcileGoogleCalendar {
            connection_id: connection.id,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// The tokens are stored the way Laravel's `encrypted` cast writes them and
/// the scopes as the `array` cast's JSON, so the PHP app reads the row too.
async fn store_grant(connection: &mut GoogleCalendarConnection, grant: &CalendarGrant) -> laravel::Result<()> {
    update!(connection {
        google_subject: Some(grant.google_subject.clone()),
        google_account_email: grant.google_account_email.clone(),
        access_token: crypt::encrypt_string(&grant.access_token)?,
        refresh_token: crypt::encrypt_string(&grant.refresh_token)?,
        access_token_expires_at: expiry(grant),
        granted_scopes: serde_json::to_string(&grant.granted_scopes)?,
        status: GoogleCalendarConnectionStatus::Active,
        status_changed_at: laravel::now(),
    })
    .await
}

fn expiry(grant: &CalendarGrant) -> Timestamp {
    laravel::now().plus(grant.expires_in.seconds()).timestamp()
}

async fn forget(connection: &GoogleCalendarConnection) -> laravel::Result<()> {
    db::transaction(async |_| {
        forget_exported_events(connection.user_id).await?;

        GoogleCalendarConnection::query()
            .filter(GoogleCalendarConnection::id.eq(connection.id))
            .delete()
            .await?;

        Ok(())
    })
    .await
}

async fn forget_exported_events(user_id: i64) -> laravel::Result<()> {
    update!(Appointment::query().filter(Appointment::user_id.eq(user_id)) {
        google_calendar_id: None::<String>,
        google_event_id: None::<String>,
        google_etag: None::<String>,
        google_synced_at: None::<Timestamp>,
        google_synced_scheduled_on: None::<civil::Date>,
        google_synced_starts_at: None::<Timestamp>,
        google_synced_duration_minutes: None::<i16>,
        google_sync_pending_at: None::<Timestamp>,
        google_time_changed_at: None::<Timestamp>,
        google_needs_review_at: None::<Timestamp>,
    })
    .await?;

    Ok(())
}
