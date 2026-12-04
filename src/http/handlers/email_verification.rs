use laravel::auth::{Authenticated, EmailVerification, MustVerifyEmail};
use laravel::head::{self, Head};
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::handlers::dashboard;
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn show(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(dashboard::show, ()).into_response();
    }

    head::merge(Head::new().title("Verificação de e-mail").hidden_from_robots());

    inertia::render("auth/VerifyEmail", props! { "email" => &user.email }).into_response()
}

/// Opens the signed link from the verification e-mail. A tampered, expired or
/// someone else's link answers `403`, as Fortify's does.
#[laravel::auth::page(verify_email)]
pub async fn update(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    verification.verify().await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
