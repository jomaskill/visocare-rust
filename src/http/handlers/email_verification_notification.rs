use laravel::auth::{Authenticated, EmailVerification, MustVerifyEmail};
use laravel::mail;
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::mail::VerifyYourEmail;
use crate::models::User;

pub async fn store(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(dashboard::show, ()));
    }

    let url = verification.url(&user)?;

    mail::to(&*user).queue(VerifyYourEmail::new(&user, url)).await?;

    Ok(Redirect::back().with(
        "status",
        "Um novo link de verificação foi enviado para o endereço de e-mail que você forneceu durante o processo de cadastro.",
    ))
}
