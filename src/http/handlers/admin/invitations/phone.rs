use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::admin::invitations::INVALID_PHONE;
use crate::models::Invitation;
use crate::support::invitations;

#[laravel::input]
#[validate(authenticated)]
pub struct InvitationPhone {
    #[validate(max_length(30).message("Informe um WhatsApp válido, no formato (31) 99999-8888."))]
    pub phone: Option<String>,
}

/// The WhatsApp number the invite is handed to. Clearing it leaves the admin
/// to pick the chat.
pub async fn update(mut invitation: Invitation, Valid(input): Valid<InvitationPhone>) -> laravel::Result<Redirect> {
    let phone = input.phone.as_deref().and_then(invitations::normalize_phone);

    if phone
        .as_deref()
        .is_some_and(|phone| !invitations::is_valid_phone(phone))
    {
        invalid!(phone => INVALID_PHONE);
    }

    update!(invitation { phone: phone }).await?;

    inertia::flash("toast", "Telefone atualizado.")?;

    Ok(Redirect::back())
}
