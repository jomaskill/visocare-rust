//! The Google Agenda section: connecting the agenda to a dedicated "VisoCare"
//! calendar and disconnecting it.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Inertia, ValidationErrors};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::google_calendar::{self, Disconnected};
use crate::models::{GoogleCalendarConnection, GoogleCalendarConnectionStatus, OAuthIdentity, User};
use crate::support::google::{CalendarError, Intent, PendingAuthorization, oauth};
use crate::support::two_factor;

/// An existing connection stays visible after Google is switched off, so it
/// can still be disconnected.
pub async fn props(user: &User, session: &Session) -> laravel::Result<Value> {
    let connection = GoogleCalendarConnection::for_user(user).await?;

    Ok(json!({
        "available": oauth::is_configured(),
        "passwordConfirmed": two_factor::password_recently_confirmed(session),
        "connection": connection.map(|connection| json!({
            "email": connection.google_account_email,
            "status": connection.status,
            "synced": connection.is_synced(),
        })),
    }))
}

/// Sends the professional to Google's consent screen, hinting the account
/// they already linked for signing in.
pub async fn create(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    if !two_factor::password_recently_confirmed(&session) {
        return Ok(Redirect::to(format!("{}#google-agenda", route!(super::profile::show)?)));
    }

    let active = GoogleCalendarConnection::for_user(&user)
        .await?
        .is_some_and(|connection| connection.status == GoogleCalendarConnectionStatus::Active);

    if !oauth::is_configured() || active {
        return Err(laravel::abort(404));
    }

    let login_hint = OAuthIdentity::google_for(&user)
        .await?
        .and_then(|identity| identity.provider_email);

    let pending = PendingAuthorization::start(Intent::Calendar, Some(user.id));
    pending.remember(&session);

    Ok(Redirect::to(oauth::authorization_url(&pending, login_hint.as_deref())?))
}

/// A failed calendar deletion leaves everything as it was and says so.
pub async fn destroy(Authenticated(user): Authenticated<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    let disconnected = match google_calendar::disconnect(&user).await {
        Ok(disconnected) => disconnected,
        Err(error) if error.downcast_ref::<CalendarError>().is_some() => {
            inertia.with_errors(ValidationErrors::new().with(
                "google_calendar_disconnect",
                "Não foi possível apagar o calendário \"VisoCare\" no Google. Tente novamente.",
            ));

            return Ok(Redirect::back());
        }
        Err(error) => return Err(error),
    };

    inertia::flash(
        "toast",
        match disconnected {
            Disconnected::LocalOnly => {
                "Google Agenda desconectada. Como o acesso foi revogado, apague o calendário \"VisoCare\" direto no Google Agenda."
            }
            Disconnected::CalendarDeleted | Disconnected::NotConnected => "Google Agenda desconectada.",
        },
    )?;

    Ok(Redirect::back())
}
