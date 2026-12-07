use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Invitation, Lead, LeadStatus, User};
use crate::support::invitations::{self, Dispatch};

/// Mails the invite again from the same row, valid for as long as it first
/// was, counted from now. A lead who has already registered is left alone.
pub async fn store(Authenticated(admin): Authenticated<User>, invitation: Invitation) -> laravel::Result<Redirect> {
    let mut lead = match invitation.lead_id {
        Some(id) => Lead::find(id).await?,
        None => None,
    };

    if lead.as_ref().is_some_and(|lead| lead.status == LeadStatus::Registered) {
        return Ok(Redirect::back());
    }

    let validity = (invitation.expires_at.as_second() - invitation.sent_at.as_second()) / 3600;
    let expiry_hours = if Lead::INVITE_EXPIRY_HOURS.contains(&validity) {
        validity
    } else {
        Lead::DEFAULT_INVITE_EXPIRY_HOURS
    };

    invitations::send(Dispatch {
        admin: &admin,
        recipient_name: invitation.recipient_name.clone(),
        recipient_email: invitation.recipient_email.clone(),
        expiry_hours,
        lead: lead.as_mut(),
        phone: invitation.phone.clone(),
        invitation: Some(invitation),
    })
    .await?;

    inertia::flash("toast", "Convite reenviado.")?;

    Ok(redirect!(crate::http::handlers::admin::users::index))
}
