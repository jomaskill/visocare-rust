//! The `smtp` mailer, which laravel-rust doesn't ship. It reads the variables
//! the PHP app's `mail.mailers.smtp` reads, with the same defaults, and picks
//! TLS the way Laravel's Symfony transport does.

use std::fmt;
use std::time::Duration;

use laravel::config::Env;
use laravel::mail::{Address, Email, SentMessage, Transport};
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use percent_encoding::percent_decode_str;
use url::Url;

/// PHP leaves `timeout` null, so the socket falls back to PHP's
/// `default_socket_timeout`.
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct Smtp {
    pub scheme: Option<String>,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub timeout: Duration,
    pub local_domain: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encryption {
    /// TLS from the first byte, as on port 465.
    Implicit,
    /// Plain connection upgraded with STARTTLS when the server offers it.
    StartTls,
}

impl Smtp {
    pub fn from_env(env: &Env) -> Self {
        let mut smtp = Self {
            scheme: env.get("MAIL_SCHEME"),
            host: env.get("MAIL_HOST").unwrap_or_else(|| "127.0.0.1".into()),
            port: env.get("MAIL_PORT").unwrap_or(2525),
            username: env.get("MAIL_USERNAME"),
            password: env.get("MAIL_PASSWORD"),
            timeout: TIMEOUT,
            local_domain: env.get("MAIL_EHLO_DOMAIN").unwrap_or_else(|| {
                env.get::<Url>("APP_URL")
                    .and_then(|url| url.host_str().map(str::to_owned))
                    .unwrap_or_else(|| "localhost".into())
            }),
        };

        // As in PHP, the parts `MAIL_URL` spells out override the others.
        if let Some(url) = env.get::<Url>("MAIL_URL") {
            smtp.scheme = Some(url.scheme().to_owned());
            if let Some(host) = url.host_str().filter(|host| !host.is_empty()) {
                smtp.host = host.to_owned();
            }
            if let Some(port) = url.port() {
                smtp.port = port;
            }
            if !url.username().is_empty() {
                smtp.username = Some(decode(url.username()));
            }
            if let Some(password) = url.password() {
                smtp.password = Some(decode(password));
            }
        }

        smtp
    }

    /// Laravel turns a missing scheme into `smtps` on port 465, and Symfony
    /// also wraps any `smtp` connection on 465 in TLS. Everything else starts
    /// plain and upgrades with STARTTLS when offered.
    pub fn encryption(&self) -> laravel::Result<Encryption> {
        match self.scheme.as_deref().map(str::to_ascii_lowercase).as_deref() {
            Some("smtps") => Ok(Encryption::Implicit),
            Some("smtp") | None if self.port == 465 => Ok(Encryption::Implicit),
            Some("smtp") | None => Ok(Encryption::StartTls),
            Some(other) => Err(laravel::Error::msg(format!(
                "the smtp mailer doesn't support the `{other}` scheme; set `MAIL_SCHEME` to `smtp` or `smtps`"
            ))),
        }
    }
}

impl fmt::Debug for Smtp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Smtp")
            .field("scheme", &self.scheme)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("timeout", &self.timeout)
            .field("local_domain", &self.local_domain)
            .finish()
    }
}

pub struct SmtpTransport {
    mailer: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn new(smtp: &Smtp) -> laravel::Result<Self> {
        let tls = TlsParameters::new(smtp.host.clone()).map_err(failed)?;
        let tls = match smtp.encryption()? {
            Encryption::Implicit => Tls::Wrapper(tls),
            Encryption::StartTls => Tls::Opportunistic(tls),
        };

        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&smtp.host)
            .port(smtp.port)
            .tls(tls)
            .timeout(Some(smtp.timeout))
            .hello_name(ClientId::Domain(smtp.local_domain.clone()));
        if let Some(username) = &smtp.username {
            builder = builder.credentials(Credentials::new(
                username.clone(),
                smtp.password.clone().unwrap_or_default(),
            ));
        }

        Ok(Self {
            mailer: builder.build(),
        })
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let recipients = email
            .to()
            .iter()
            .chain(email.cc())
            .chain(email.bcc())
            .map(envelope_address)
            .collect::<laravel::Result<Vec<_>>>()?;
        let envelope = Envelope::new(Some(envelope_address(email.from())?), recipients).map_err(failed)?;

        self.mailer
            .send_raw(&envelope, &email.to_mime().await?)
            .await
            .map_err(failed)?;

        // `to_mime` writes the same Message-ID, so the log and the inbox agree.
        let domain = email
            .from()
            .email()
            .rsplit_once('@')
            .map_or("localhost", |(_, domain)| domain);

        Ok(SentMessage::new(format!("{}@{domain}", email.id())))
    }
}

fn envelope_address(address: &Address) -> laravel::Result<lettre::Address> {
    address.clone().into_ascii().email().parse().map_err(failed)
}

fn decode(part: &str) -> String {
    percent_decode_str(part).decode_utf8_lossy().into_owned()
}

fn failed(error: impl std::error::Error + Send + Sync + 'static) -> laravel::Error {
    laravel::Error::new(500, error)
}
