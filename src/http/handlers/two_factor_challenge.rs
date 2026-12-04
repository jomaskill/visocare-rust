use laravel::auth::Auth;
use laravel::head::{self, Head};
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::http::handlers::{dashboard, session as login};
use crate::models::User;
use crate::support::two_factor;

const INVALID_CODE: &str = "O código fornecido para a autenticação de dois fatores é inválido.";
const INVALID_RECOVERY_CODE: &str = "O código de recuperação de dois fatores fornecido foi inválido.";

#[laravel::input]
#[validate(anyone)]
pub struct TwoFactorChallenge {
    pub code: Option<String>,
    pub recovery_code: Option<String>,
}

/// The second step of a login, reached only after the password matched for a
/// professional with two-factor authentication on.
pub async fn create(session: Session) -> laravel::Result<Response> {
    if challenged_user(&session).await?.is_none() {
        return Ok(redirect!(login::create).into_response());
    }

    head::merge(Head::new().title("Autenticação em dois fatores").hidden_from_robots());

    Ok(inertia::render("auth/TwoFactorChallenge", ()).into_response())
}

pub async fn store(
    auth: Auth<User>,
    session: Session,
    Valid(input): Valid<TwoFactorChallenge>,
) -> laravel::Result<Redirect> {
    let Some(mut user) = challenged_user(&session).await? else {
        return Ok(redirect!(login::create));
    };

    let limit = Limit::per_minute(5);
    let key = format!("two-factor:{}", user.id);

    if let Err(throttled) = rate_limit::check(&key, limit).await? {
        let seconds = throttled.retry_after().as_secs().max(1);
        let message = format!("Muitas tentativas. Tente novamente em {seconds} segundos.");

        if input.recovery_code.is_some() {
            invalid!(recovery_code => message);
        }

        invalid!(code => message);
    }

    rate_limit::hit(&key, limit).await?;

    if let Some(candidate) = input.recovery_code.as_deref() {
        let Some(used) = two_factor::matching_recovery_code(&user, candidate)? else {
            invalid!(recovery_code => INVALID_RECOVERY_CODE);
        };

        let codes = two_factor::replace_recovery_code(&user, &used)?;

        update!(user {
            two_factor_recovery_codes: codes
        })
        .await?;
    } else {
        let valid = match (two_factor::secret(&user)?, input.code.as_deref()) {
            (Some(secret), Some(code)) => two_factor::verify(&user, &secret, code).await?,
            _ => false,
        };

        if !valid {
            invalid!(code => INVALID_CODE);
        }
    }

    session.forget("login.id");
    let remember: bool = session.pull("login.remember").unwrap_or(false);

    auth.login(&user).remember(remember).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

async fn challenged_user(session: &Session) -> laravel::Result<Option<User>> {
    let Some(id) = session.get::<i64>("login.id") else {
        return Ok(None);
    };

    Ok(User::find(id).await?.filter(two_factor::is_enabled))
}
