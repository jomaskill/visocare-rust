//! The Conta Google section: linking a Google account to sign in without the
//! password, and unlinking it.

use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::google_accounts;
use crate::models::{OAuthIdentity, User};
use crate::support::google::{Intent, PendingAuthorization, oauth};
use crate::support::two_factor;

/// A linked account stays visible after Google is switched off, so it can
/// still be unlinked.
pub async fn props(user: &User, session: &Session) -> laravel::Result<Value> {
    let identity = OAuthIdentity::google_for(user).await?;

    Ok(json!({
        "available": oauth::is_configured(),
        "passwordConfirmed": two_factor::password_recently_confirmed(session),
        "identity": identity.map(|identity| json!({
            "email": identity.provider_email,
            "linkedOn": identity.linked_at.strftime("%d/%m/%Y").to_string(),
        })),
    }))
}

/// Sends the professional to Google to link an account. Linking is the
/// sensitive step, so it always needs a fresh password confirmation.
pub async fn create(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    if !two_factor::password_recently_confirmed(&session) {
        return Ok(Redirect::to(section_url()?));
    }

    if !oauth::is_configured() {
        return Err(laravel::abort(404));
    }

    let pending = PendingAuthorization::start(Intent::Link, Some(user.id));
    pending.remember(&session);

    Ok(Redirect::to(oauth::authorization_url(&pending, None)?))
}

/// Takes no identity id: only the signed-in professional's own row can go.
pub async fn destroy(Authenticated(mut user): Authenticated<User>) -> laravel::Result<Redirect> {
    if google_accounts::unlink(&mut user).await? {
        inertia::flash("toast", "Conta Google desconectada.")?;
    }

    Ok(Redirect::back())
}

fn section_url() -> laravel::Result<String> {
    Ok(format!("{}#conta-google", route!(super::profile::show)?))
}
