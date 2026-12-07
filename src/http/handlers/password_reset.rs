use laravel::auth::Passwords;
use laravel::hash::Password;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::session;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[validate(required.message("É obrigatória a indicação de um valor para o campo :attribute."))]
    pub token: String,
    #[transform(lowercase)]
    #[validate(
        required.message("Informe seu e-mail."),
        email.message("Informe um e-mail válido, no formato nome@exemplo.com."),
    )]
    pub email: String,
    #[validate(
        required.message("Informe a nova senha."),
        password.message("A nova senha deve ter pelo menos 10 caracteres, com letras maiúsculas, minúsculas e números."),
        confirmed.message("A confirmação da senha não coincide."),
    )]
    pub password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

#[laravel::auth::page(reset_password)]
pub async fn edit(Params(token): Params<String>, Query(ResetLink { email }): Query<ResetLink>) -> Page {
    head::merge(Head::new().title("Redefinir senha").hidden_from_robots());

    inertia::render("auth/ResetPassword", props! { token, email })
}

pub async fn update(passwords: Passwords<User>, Valid(input): Valid<ResetPassword>) -> laravel::Result<Redirect> {
    if passwords.validate(&input.email, &input.token).await?.is_none() {
        invalid!(email => "Este link de redefinição de senha é inválido ou expirou. Peça um novo.");
    }

    passwords.reset(&input.email, &input.token, &input.password).await?;

    Ok(redirect!(session::create).with("status", "A senha foi redefinida! Entre com a nova senha."))
}
