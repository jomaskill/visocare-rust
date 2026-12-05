//! What the VisoCare team hears about on Slack.

use laravel::notification::{self, ReceivesSlack};
use laravel::slack::{Message, Route, Section};

use crate::config::services::SlackRegistrations;
use crate::models::User;

const NEW_ACCOUNT: &str = "Nova conta criada no VisoCare";

/// The channel behind `LOG_SLACK_REGISTRATIONS_WEBHOOK_URL`.
pub struct RegistrationsChannel {
    webhook_url: String,
}

impl RegistrationsChannel {
    /// The channel, unless no webhook is set, which keeps the notice off
    /// as the PHP app does.
    pub fn configured() -> Option<Self> {
        let webhook_url = laravel::config()
            .section::<SlackRegistrations>()
            .webhook_url
            .clone()
            .filter(|url| !url.trim().is_empty())?;

        Some(Self { webhook_url })
    }
}

impl ReceivesSlack for RegistrationsChannel {
    fn slack_route(&self) -> Option<Route> {
        Some(Route::webhook(&self.webhook_url))
    }
}

/// A professional who just created their account.
pub struct NewRegistration {
    pub name: String,
    pub email: String,
    pub title: Option<String>,
    pub registration: Option<String>,
}

impl NewRegistration {
    /// Tells the team about the new account. Slack being down must never
    /// cost the professional their registration, so a failed post is only
    /// reported.
    pub async fn announce(user: &User) {
        let Some(channel) = RegistrationsChannel::configured() else {
            return;
        };

        let notice = Self {
            name: user.name.clone(),
            email: user.email.clone(),
            title: user.title.clone(),
            registration: user.professional_registration(),
        };

        if let Err(error) = notification::to(&channel).send(notice).await {
            laravel::report(error);
        }
    }
}

#[laravel::notification]
impl NewRegistration {
    fn slack(&self, _channel: &RegistrationsChannel) -> Message {
        Message::new(NEW_ACCOUNT).section(
            Section::new(format!("*{NEW_ACCOUNT}*"))
                .field("Profissional", self.name.as_str())
                .field("E-mail", self.email.as_str())
                .field("Título", self.title.as_deref().unwrap_or("—"))
                .field("Registro", self.registration.as_deref().unwrap_or("—")),
        )
    }
}
