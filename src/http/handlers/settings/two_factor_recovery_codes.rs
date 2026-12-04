use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;
use crate::support::two_factor;

/// Replaces every recovery code, as Fortify's `GenerateNewRecoveryCodes` does.
pub async fn store(Authenticated(mut user): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    if !two_factor::password_recently_confirmed(&session) || !two_factor::is_enabled(&user) {
        return Ok(Redirect::back());
    }

    let codes = two_factor::encrypt_recovery_codes(&two_factor::generate_recovery_codes())?;

    update!(user {
        two_factor_recovery_codes: codes
    })
    .await?;

    Ok(Redirect::back())
}
