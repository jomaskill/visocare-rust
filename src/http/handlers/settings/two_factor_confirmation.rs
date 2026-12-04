use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;
use crate::support::two_factor;

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmTwoFactor {
    #[validate(
        required.message("Informe o código de 6 dígitos do seu aplicativo autenticador."),
        min_length(6).message("O código deve ter 6 dígitos."),
        max_length(6).message("O código deve ter 6 dígitos."),
    )]
    pub code: String,
}

/// Turns two-factor authentication on once the authenticator app proves it
/// holds the secret, as Fortify's `confirm` option requires.
pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<ConfirmTwoFactor>,
) -> laravel::Result<Redirect> {
    if !two_factor::password_recently_confirmed(&session) || two_factor::is_enabled(&user) {
        return Ok(Redirect::back());
    }

    let valid = match two_factor::secret(&user)? {
        Some(secret) => two_factor::verify(&user, &secret, &input.code).await?,
        None => false,
    };

    if !valid {
        invalid!(code => "O código fornecido para a autenticação de dois fatores é inválido.");
    }

    update!(user {
        two_factor_confirmed_at: laravel::now()
    })
    .await?;

    inertia::flash("toast", "Autenticação em dois fatores ativada.")?;

    Ok(Redirect::back())
}
