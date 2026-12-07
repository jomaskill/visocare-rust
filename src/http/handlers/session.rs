use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::{dashboard, two_factor_challenge};
use crate::models::User;
use crate::support::{google, two_factor};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(
        required.message("Informe seu e-mail."),
        email.message("Informe um e-mail válido, no formato nome@exemplo.com."),
    )]
    pub email: String,
    #[validate(required.message("Informe sua senha."))]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    head::merge(
        Head::new()
            .title("Entrar")
            .description("Acesse sua conta do VisoCare.")
            .hidden_from_robots(),
    );

    inertia::render(
        "auth/Login",
        props! {
            googleSignInEnabled => google::oauth::is_configured(),
        },
    )
}

pub async fn store(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    if let Err(throttled) = rate_limit::check(&key, limit).await? {
        let seconds = throttled.retry_after().as_secs().max(1);

        invalid!(email => format!(
            "O número limite de tentativas de login foi atingido. Tente novamente em {seconds} segundos."
        ));
    }

    // A disabled account fails exactly like a wrong password, as in the PHP app...
    let user = auth
        .validate(&login.email, &login.password)
        .await?
        .filter(|user| user.disabled_at.is_none());

    let Some(user) = user else {
        rate_limit::hit(&key, limit).await?;

        invalid!(email => "As credenciais indicadas não coincidem com as registradas no sistema.");
    };

    rate_limit::clear(&key).await?;

    if two_factor::is_enabled(&user) {
        let session = login.request().session()?;
        session.put("login.id", user.id);
        session.put("login.remember", login.remember);

        return Ok(redirect!(two_factor_challenge::create));
    }

    auth.login(&user).remember(login.remember).await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(Redirect::to("/"))
}
