use laravel::config::mail::{Mail, MailerConfig};
use laravel::config::{self, Env};

use crate::support::smtp::Smtp;

/// The framework's mailers plus `smtp`, which production selects with
/// `MAIL_MAILER=smtp` as the PHP app does.
#[config::section]
fn mail(env: &Env) -> Mail {
    let mut mail = Mail::from_env(env);

    mail.add_mailer("smtp", MailerConfig::custom("smtp").settings(Smtp::from_env(env)));

    mail
}
