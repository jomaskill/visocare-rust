use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Lead, LeadStatus, User};
use crate::support::invitations::{self, Dispatch};

#[laravel::input]
#[validate(authenticated)]
pub struct NewInvitation {
    pub expiry_hours: Option<String>,
}

/// Stamps the lead, records the invitation and mails the signed link, then
/// flashes the link so the admin can copy it. A registered lead is left
/// alone, and an expiry outside the allow-list falls back to 72 hours, as the
/// Livewire modal does.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    mut lead: Lead,
    Valid(input): Valid<NewInvitation>,
) -> laravel::Result<Redirect> {
    if lead.status == LeadStatus::Registered {
        return Ok(Redirect::back());
    }

    let link = invitations::send(Dispatch {
        admin: &admin,
        recipient_name: lead.name.clone(),
        recipient_email: lead.email.clone(),
        expiry_hours: expiry_hours(input.expiry_hours.as_deref()),
        phone: Some(lead.whatsapp.clone()),
        lead: Some(&mut lead),
    })
    .await?;

    inertia::flash("inviteLink", link)?;

    Ok(Redirect::back())
}

fn expiry_hours(selected: Option<&str>) -> i64 {
    selected
        .and_then(|hours| hours.parse().ok())
        .filter(|hours| Lead::INVITE_EXPIRY_HOURS.contains(hours))
        .unwrap_or(Lead::DEFAULT_INVITE_EXPIRY_HOURS)
}
