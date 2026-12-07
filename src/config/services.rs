use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// The Slack incoming webhook new registrations are announced on, the one
/// the PHP app's `slack-registrations` log channel posts to.
#[derive(Debug, Clone, Section)]
pub struct SlackRegistrations {
    #[env("LOG_SLACK_REGISTRATIONS_WEBHOOK_URL")]
    pub webhook_url: Option<String>,
}

/// The Google OAuth client, read from the same variables the PHP app's
/// `services.google` reads. Google stays off while the id or secret is empty.
#[derive(Debug, Clone, Section)]
pub struct Google {
    #[env("GOOGLE_CLIENT_ID")]
    pub client_id: Option<String>,
    #[env("GOOGLE_CLIENT_SECRET")]
    pub client_secret: Option<String>,
    /// Falls back to the callback route when unset.
    #[env("GOOGLE_REDIRECT_URI")]
    pub redirect: Option<String>,
    #[env("GOOGLE_CALENDAR_PUSH_ENABLED", default = false)]
    pub calendar_push_enabled: bool,
    #[env("GOOGLE_CALENDAR_WEBHOOK_URL")]
    pub calendar_webhook_url: Option<String>,
}
