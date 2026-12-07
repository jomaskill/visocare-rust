//! The Google OAuth round trip: `create` sends the visitor to Google's
//! consent screen and `store` receives Google's redirect back. Both 404 while
//! Google credentials are unset, so the surface stays invisible until then.

use laravel::auth::Auth;
use laravel::inertia::{Inertia, ValidationErrors};
use laravel::prelude::*;

use crate::actions::google_accounts::{self, SignIn};
use crate::http::handlers::{dashboard, session as login, settings, two_factor_challenge};
use crate::models::User;
use crate::support::google::{Identity, Intent, PendingAuthorization, oauth};

const GENERIC_ERROR: &str = "Não foi possível entrar com o Google. Tente novamente.";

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

    // The link and calendar arms arrive with the settings integrations...
    if pending.intent != Intent::Login {
        return refuse(&inertia, pending.intent, GENERIC_ERROR);
    }

    let identity = match oauth::identity_from_callback(code, &pending).await {
        Ok(identity) => identity,
        Err(error) => {
            laravel::report(error);

            return refuse(&inertia, pending.intent, GENERIC_ERROR);
        }
    };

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

/// Where a round trip lands, built from routes only, never from request
/// input.
fn refuse(inertia: &Inertia, intent: Intent, message: &str) -> laravel::Result<Redirect> {
    inertia.with_errors(ValidationErrors::new().with("google", message));

    Ok(match intent {
        Intent::Login => redirect!(login::create),
        Intent::Link => Redirect::to(format!("{}#conta-google", route!(settings::profile::show)?)),
        Intent::Calendar => Redirect::to(format!("{}#google-agenda", route!(settings::profile::show)?)),
    })
}
