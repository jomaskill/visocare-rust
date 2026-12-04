use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::User;
use crate::support::two_factor;

/// The Segurança tab's two-factor section. The secret and the recovery codes
/// only leave the server while a password confirmation is fresh.
pub fn props(user: &User, session: &Session) -> Value {
    let unlocked = two_factor::password_recently_confirmed(session);
    let enabled = two_factor::is_enabled(user);

    let mut setup = Value::Null;
    let mut setup_failed = false;

    if unlocked && !enabled && user.two_factor_secret.is_some() {
        match setup_data(user) {
            Ok(data) => setup = data,
            Err(_) => setup_failed = true,
        }
    }

    let mut recovery_codes = Vec::new();
    let mut recovery_codes_failed = false;

    if unlocked && enabled {
        match two_factor::recovery_codes(user) {
            Ok(codes) => recovery_codes = codes,
            Err(_) => recovery_codes_failed = true,
        }
    }

    json!({
        "enabled": enabled,
        "unlocked": unlocked,
        "setup": setup,
        "setupFailed": setup_failed,
        "recoveryCodes": recovery_codes,
        "recoveryCodesFailed": recovery_codes_failed,
    })
}

fn setup_data(user: &User) -> laravel::Result<Value> {
    let secret = two_factor::secret(user)?.unwrap_or_default();
    let url = two_factor::qr_code_url(&laravel::config().app.name, &user.email, &secret);

    Ok(json!({
        "qrCodeSvg": two_factor::qr_code_svg(&url)?,
        "setupKey": secret,
    }))
}

/// Starts a setup with a new secret and recovery codes. Until a code from the
/// authenticator app confirms it, logins are not challenged.
pub async fn store(Authenticated(mut user): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    if !two_factor::password_recently_confirmed(&session) || two_factor::is_enabled(&user) {
        return Ok(Redirect::back());
    }

    let secret = two_factor::encrypt_secret(&two_factor::generate_secret())?;
    let recovery_codes = two_factor::encrypt_recovery_codes(&two_factor::generate_recovery_codes())?;

    update!(user {
        two_factor_secret: secret,
        two_factor_recovery_codes: recovery_codes,
        two_factor_confirmed_at: None::<Timestamp>,
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(mut user): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    if !two_factor::password_recently_confirmed(&session) {
        return Ok(Redirect::back());
    }

    update!(user {
        two_factor_secret: None::<String>,
        two_factor_recovery_codes: None::<String>,
        two_factor_confirmed_at: None::<Timestamp>,
    })
    .await?;

    Ok(Redirect::back())
}
