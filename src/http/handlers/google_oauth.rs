//! The Google OAuth round trip: `create` sends a visitor to Google to sign in
//! and `store` receives Google's redirect back for every intent, the
//! settings' account link and calendar consent included. Both 404 while
//! Google credentials are unset, so the surface stays invisible until then.

use laravel::auth::Auth;
use laravel::inertia::{self, Inertia, ValidationErrors};
use laravel::prelude::*;

use crate::actions::google_accounts::{self, AlreadyLinked, SignIn};
use crate::actions::google_calendar;
use crate::http::handlers::{dashboard, session as login, settings, two_factor_challenge};
use crate::models::User;
use crate::support::google::{CalendarError, Identity, Intent, PendingAuthorization, oauth};

const GENERIC_ERROR: &str = "Não foi possível entrar com o Google. Tente novamente.";

const LINK_FAILED_ERROR: &str = "Não foi possível conectar a conta Google. Tente novamente.";

const CALENDAR_FAILED_ERROR: &str = "Não foi possível conectar sua agenda Google. Tente novamente.";

const CALENDAR_SCOPE_ERROR: &str =
    "Para sincronizar, permita que o VisoCare gerencie o calendário \"VisoCare\" na tela do Google.";

const CALENDAR_DIFFERENT_ACCOUNT_ERROR: &str =
    "Esta é uma conta Google diferente da já conectada. Desconecte a agenda atual antes de conectar outra conta.";

/// Every sign-in refusal shares this message, so a visitor is never told
/// which reason applied.
const NOT_LINKED_ERROR: &str =
    "Não encontramos uma conta VisoCare ativa conectada a esta conta Google. Entre com e-mail e senha.";

#[laravel::query]
pub struct Callback {
    pub state: Option<String>,
    pub code: Option<String>,
    pub error: Option<String>,
}

/// Starts a Google sign-in.
pub async fn create(session: Session) -> laravel::Result<Redirect> {
    if !oauth::is_configured() {
        return Err(laravel::abort(404));
    }

    let pending = PendingAuthorization::start(Intent::Login, None);
    pending.remember(&session);

    Ok(Redirect::to(oauth::authorization_url(&pending, None)?))
}

/// The pending authorization leaves the session before anything else runs,
/// even the configuration check, so a state is single-use whatever happens.
pub async fn store(
    auth: Auth<User>,
    session: Session,
    inertia: Inertia,
    Query(callback): Query<Callback>,
) -> laravel::Result<Redirect> {
    let pending = PendingAuthorization::take(&session);

    if !oauth::is_configured() {
        return Err(laravel::abort(404));
    }

    let Some(pending) = pending else {
        return refuse(&inertia, Intent::Login, GENERIC_ERROR);
    };

    let accepted = pending.accepts(callback.state.as_deref(), laravel::now().timestamp().as_second());

    let (true, None, Some(code)) = (accepted, callback.error.as_deref(), callback.code.as_deref()) else {
        return refuse(&inertia, pending.intent, GENERIC_ERROR);
    };

    if pending.intent == Intent::Calendar {
        return connect_calendar(&auth, &inertia, &pending, code).await;
    }

    let identity = match oauth::identity_from_callback(code, &pending).await {
        Ok(identity) => identity,
        Err(error) => {
            laravel::report(error);

            return refuse(&inertia, pending.intent, GENERIC_ERROR);
        }
    };

    if pending.intent == Intent::Link {
        return link(&auth, &inertia, &pending, &identity).await;
    }

    sign_in(&auth, &session, &inertia, &identity).await
}

/// A signed-in visitor finishing a sign-in callback is never switched to
/// another account. Remember-me is never set: the round trip has no checkbox.
async fn sign_in(
    auth: &Auth<User>,
    session: &Session,
    inertia: &Inertia,
    identity: &Identity,
) -> laravel::Result<Redirect> {
    if auth.check().await? {
        return Ok(redirect!(dashboard::show));
    }

    match google_accounts::authenticate(identity).await? {
        SignIn::Authenticated(user) => {
            auth.login(&user).await?;

            Ok(Redirect::intended(dashboard::show, ()))
        }
        SignIn::TwoFactorChallenge(user) => {
            session.put("login.id", user.id);
            session.put("login.remember", false);

            Ok(redirect!(two_factor_challenge::create))
        }
        SignIn::Refused => refuse(inertia, Intent::Login, NOT_LINKED_ERROR),
    }
}

/// A link is bound to the professional who started it: the callback never
/// trusts the Google identity alone.
async fn link(
    auth: &Auth<User>,
    inertia: &Inertia,
    pending: &PendingAuthorization,
    identity: &Identity,
) -> laravel::Result<Redirect> {
    let Some(mut user) = initiator(auth, pending).await? else {
        return refuse(inertia, Intent::Link, LINK_FAILED_ERROR);
    };

    if let Err(error) = google_accounts::link(&mut user, identity).await {
        let Some(already_linked) = error.downcast_ref::<AlreadyLinked>() else {
            return Err(error);
        };

        return refuse(inertia, Intent::Link, &already_linked.to_string());
    }

    inertia::flash("googleConnection", "connected")?;

    Ok(Redirect::to(return_url(Intent::Link)?))
}

/// The initiator is checked before the code is exchanged, so a callback
/// meant for someone else never reaches Google.
async fn connect_calendar(
    auth: &Auth<User>,
    inertia: &Inertia,
    pending: &PendingAuthorization,
    code: &str,
) -> laravel::Result<Redirect> {
    let Some(user) = initiator(auth, pending).await? else {
        return refuse_calendar(inertia, CALENDAR_FAILED_ERROR);
    };

    let grant = match oauth::calendar_grant_from_callback(code, pending).await {
        Ok(grant) => grant,
        Err(error) => {
            let message = match error.reason {
                "scope_not_granted" => CALENDAR_SCOPE_ERROR,
                _ => CALENDAR_FAILED_ERROR,
            };
            laravel::report(error);

            return refuse_calendar(inertia, message);
        }
    };

    if let Err(error) = google_calendar::connect(&user, &grant).await {
        let Some(failure) = error.downcast_ref::<CalendarError>() else {
            return Err(error);
        };

        let message = match failure.reason() {
            "different_account" => CALENDAR_DIFFERENT_ACCOUNT_ERROR,
            _ => CALENDAR_FAILED_ERROR,
        };
        laravel::report(error);

        return refuse_calendar(inertia, message);
    }

    inertia::flash("googleCalendar", "connected")?;

    Ok(Redirect::to(return_url(Intent::Calendar)?))
}

async fn initiator(auth: &Auth<User>, pending: &PendingAuthorization) -> laravel::Result<Option<User>> {
    Ok(auth.user().await?.filter(|user| Some(user.id) == pending.user_id))
}

fn refuse(inertia: &Inertia, intent: Intent, message: &str) -> laravel::Result<Redirect> {
    inertia.with_errors(ValidationErrors::new().with("google", message));

    Ok(Redirect::to(return_url(intent)?))
}

fn refuse_calendar(inertia: &Inertia, message: &str) -> laravel::Result<Redirect> {
    inertia.with_errors(ValidationErrors::new().with("google_calendar", message));

    Ok(Redirect::to(return_url(Intent::Calendar)?))
}

/// Where a round trip lands, built from routes only, never from request
/// input.
fn return_url(intent: Intent) -> laravel::Result<String> {
    Ok(match intent {
        Intent::Login => route!(login::create)?,
        Intent::Link => format!("{}#conta-google", route!(settings::profile::show)?),
        Intent::Calendar => format!("{}#google-agenda", route!(settings::profile::show)?),
    })
}
