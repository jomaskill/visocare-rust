use laravel::auth::Passwords;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page};
use laravel::mail;
use laravel::prelude::*;

use crate::http::handlers::password_reset;
use crate::mail::ResetYourPassword;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(
        required.message("Informe seu e-mail."),
        email.message("Informe um e-mail válido, no formato nome@exemplo.com."),
    )]
    pub email: String,
}

pub async fn create() -> Page {
    head::merge(Head::new().title("Esqueceu a senha").hidden_from_robots());

    inertia::render("auth/ForgotPassword", ())
}

/// The reply is the same whether or not the e-mail has an account, so the form
/// can't be used to find out who is a customer...
pub async fn store(passwords: Passwords<User>, Valid(input): Valid<ForgotPassword>) -> laravel::Result<Redirect> {
    passwords
        .send_reset_link_with(&input.email, async |user, token| {
            let url = route!(password_reset::edit, token = &token, email = &input.email)?;

            mail::to(&user).queue(ResetYourPassword::new(&user, url)).await
        })
        .await?;

    Ok(Redirect::back().with(
        "status",
        "Se houver uma conta com este e-mail, enviamos um link para redefinir a senha.",
    ))
}
