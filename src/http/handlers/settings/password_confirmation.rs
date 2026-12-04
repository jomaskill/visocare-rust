use laravel::hash::Password;
use laravel::prelude::*;

use crate::support::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmPassword {
    #[validate(
        required.message("Informe sua senha."),
        current_password.message("A senha fornecida estava incorreta."),
    )]
    pub password: Password,
}

/// Unlocks two-factor management for the next three hours, as Fortify's
/// password confirmation does.
pub async fn store(session: Session, Valid(_): Valid<ConfirmPassword>) -> Redirect {
    two_factor::confirm_password(&session);

    Redirect::back()
}
