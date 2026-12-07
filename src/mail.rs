use laravel::mail::Mailable;

use crate::models::{Invitation, User};
use crate::support::invitations;

#[derive(Mailable)]
#[mail(subject = "Redefinição de senha")]
pub struct ResetYourPassword {
    pub name: String,
    pub url: String,
    pub minutes: u32,
}

impl ResetYourPassword {
    pub fn new(user: &User, url: String) -> Self {
        Self {
            name: user.name.clone(),
            url,
            minutes: 60,
        }
    }
}

#[derive(Mailable)]
#[mail(subject = "Verifique seu endereço de e-mail")]
pub struct VerifyYourEmail {
    pub name: String,
    pub url: String,
    pub minutes: u32,
}

impl VerifyYourEmail {
    pub fn new(user: &User, url: String) -> Self {
        Self {
            name: user.name.clone(),
            url,
            minutes: 60,
        }
    }
}

/// The beta invite. The PHP app sends it right away instead of queueing it
/// while no queue worker is confirmed in production; callers should too.
#[derive(Mailable)]
#[mail(subject = "Boas-vindas ao beta fechado da VisoCare")]
pub struct InviteLink {
    pub recipient_name: String,
    pub invite_url: String,
    pub valid_until: Option<String>,
}

impl InviteLink {
    pub fn new(invitation: &Invitation, invite_url: String) -> laravel::Result<Self> {
        Ok(Self {
            recipient_name: invitation.recipient_name.clone(),
            invite_url,
            valid_until: Some(invitations::expiry(invitation.expires_at)?),
        })
    }
}

/// Sent when a Google sign-in linked the account by its verified e-mail, the
/// one link the professional did not make themselves. Sent right away inside
/// the link's transaction, so a link nobody was told about never survives.
#[derive(Mailable)]
#[mail(subject = "Conta Google conectada à sua conta VisoCare")]
pub struct GoogleAccountConnected {
    pub name: String,
    pub google_email: String,
    pub connected_at: String,
    pub settings_url: String,
}

/// Tells an admin someone joined the waitlist. Only the name, profession and
/// time travel by e-mail; contact details stay behind the admin leads page.
/// Sent right away, as the PHP app does while no queue worker is confirmed.
#[derive(Clone, Mailable)]
#[mail(subject = "Novo lead na lista de espera da VisoCare", view = "mail.new-lead")]
pub struct NewLeadJoinedWaitlist {
    pub lead_name: String,
    pub profession_label: String,
    pub signed_up_on: String,
    pub signed_up_at: String,
    pub leads_url: String,
}
