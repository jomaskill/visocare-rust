use laravel::prelude::*;

use crate::models::Invitation;
use crate::support::invitations;

/// Hands the invite over to WhatsApp: a `wa.me` link to the invitee's number,
/// or to a chat the admin picks, with the note and a freshly signed link typed
/// in. An expired invite has nothing left to send.
pub async fn show(invitation: Invitation) -> laravel::Result<Redirect> {
    laravel::abort_if(invitation.is_expired(), 404)?;

    let link = invitations::whatsapp_link(
        &invitation.recipient_name,
        &invitation.signed_url()?,
        Some(invitation.expires_at),
        invitation.phone.as_deref(),
    )?;

    Ok(Redirect::to(link))
}
