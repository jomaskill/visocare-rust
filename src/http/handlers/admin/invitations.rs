use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;
use crate::support::invitations::{self, Dispatch};

pub mod phone;
pub mod resend;
pub mod whatsapp;

const INVALID_PHONE: &str = "Informe um WhatsApp válido, no formato (31) 99999-8888.";

#[laravel::input]
#[validate(authenticated)]
pub struct NewInvitation {
    #[validate(max_length(120).message("O nome deve ter no máximo 120 caracteres."))]
    pub name: Option<String>,
    #[validate(
        required.message("Informe o e-mail do convidado."),
        email.message("Informe um e-mail válido."),
        max_length(190).message("O e-mail deve ter no máximo 190 caracteres."),
    )]
    pub email: String,
    #[validate(max_length(30).message("Informe um WhatsApp válido, no formato (31) 99999-8888."))]
    pub phone: Option<String>,
    pub expiry_hours: Option<String>,
}

/// Mails an invite to any address, lead or not. Without a name the address
/// stands in for it, so an address too long to be a name needs one typed.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    Valid(input): Valid<NewInvitation>,
) -> laravel::Result<Redirect> {
    let recipient_name = input.name.unwrap_or_else(|| input.email.clone());

    if recipient_name.chars().count() > 120 {
        invalid!(name => "Informe um nome para e-mails com mais de 120 caracteres.");
    }

    let phone = input.phone.as_deref().and_then(invitations::normalize_phone);

    if phone
        .as_deref()
        .is_some_and(|phone| !invitations::is_valid_phone(phone))
    {
        invalid!(phone => INVALID_PHONE);
    }

    invitations::send(Dispatch {
        admin: &admin,
        recipient_name,
        recipient_email: input.email,
        expiry_hours: invitations::expiry_hours(input.expiry_hours.as_deref()),
        lead: None,
        invitation: None,
        phone,
    })
    .await?;

    inertia::flash("toast", "Convite enviado por e-mail.")?;

    Ok(redirect!(crate::http::handlers::admin::users::index))
}
