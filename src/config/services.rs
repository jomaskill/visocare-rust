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
