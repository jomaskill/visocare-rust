use std::net::TcpListener as StdListener;
use std::sync::{Arc, Mutex};

use app::support::smtp::{Encryption, Smtp, SmtpTransport};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laravel::config::Env;
use laravel::config::mail::MailerConfig;
use laravel::mail::{self, Attachment, Message};
use laravel::testing::prelude::*;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// What the production `.env` on Forge sets.
fn production() -> Env {
    Env::from_iter([
        ("MAIL_MAILER", "smtp"),
        ("MAIL_HOST", "smtp.mx.cloudflare.net"),
        ("MAIL_PORT", "465"),
        ("MAIL_USERNAME", "noreply@visocare.com.br"),
        ("MAIL_PASSWORD", "hunter2"),
        ("APP_URL", "https://visocare.com.br"),
    ])
}

fn smtp(envs: &[(&str, &str)]) -> Smtp {
    Smtp::from_env(&Env::from_iter(envs.iter().copied()))
}

#[tokio::test]
async fn the_production_settings_use_implicit_tls_on_465() {
    let smtp = Smtp::from_env(&production());

    assert_eq!(smtp.host, "smtp.mx.cloudflare.net");
    assert_eq!(smtp.port, 465);
    assert_eq!(smtp.username.as_deref(), Some("noreply@visocare.com.br"));
    assert_eq!(smtp.local_domain, "visocare.com.br");
    assert_eq!(smtp.encryption().unwrap(), Encryption::Implicit);
    assert!(!format!("{smtp:?}").contains("hunter2"));
    assert!(SmtpTransport::new(&smtp).is_ok(), "rustls builds the TLS settings");
}

#[test]
fn without_variables_it_uses_the_php_defaults() {
    let smtp = smtp(&[]);

    assert_eq!((smtp.host.as_str(), smtp.port), ("127.0.0.1", 2525));
    assert_eq!(smtp.username, None);
    assert_eq!(smtp.local_domain, "localhost");
    assert_eq!(smtp.encryption().unwrap(), Encryption::StartTls);
}

#[test]
fn the_port_and_scheme_choose_the_encryption() {
    let cases = [
        (&[("MAIL_PORT", "465")][..], Encryption::Implicit),
        (&[("MAIL_PORT", "587")], Encryption::StartTls),
        (&[("MAIL_PORT", "25")], Encryption::StartTls),
        (&[("MAIL_PORT", "465"), ("MAIL_SCHEME", "smtp")], Encryption::Implicit),
        (&[("MAIL_PORT", "2465"), ("MAIL_SCHEME", "smtps")], Encryption::Implicit),
        (&[("MAIL_PORT", "587"), ("MAIL_SCHEME", "SMTP")], Encryption::StartTls),
    ];

    for (envs, expected) in cases {
        assert_eq!(smtp(envs).encryption().unwrap(), expected, "{envs:?}");
    }
}

#[test]
fn an_unknown_scheme_names_the_variable_to_fix() {
    let error = smtp(&[("MAIL_SCHEME", "tls")]).encryption().unwrap_err();

    assert!(error.to_string().contains("`tls` scheme"), "{error}");
    assert!(error.to_string().contains("MAIL_SCHEME"), "{error}");
}

#[test]
fn mail_url_overrides_the_parts_it_spells_out() {
    let smtp = smtp(&[
        ("MAIL_HOST", "ignored.example"),
        ("MAIL_USERNAME", "ignored"),
        ("MAIL_EHLO_DOMAIN", "mail.visocare.com.br"),
        (
            "MAIL_URL",
            "smtps://user%40visocare.com.br:p%40ss@smtp.example.com:2465",
        ),
    ]);

    assert_eq!(smtp.host, "smtp.example.com");
    assert_eq!(smtp.port, 2465);
    assert_eq!(smtp.username.as_deref(), Some("user@visocare.com.br"));
    assert_eq!(smtp.password.as_deref(), Some("p@ss"));
    assert_eq!(smtp.local_domain, "mail.visocare.com.br");
    assert_eq!(smtp.encryption().unwrap(), Encryption::Implicit);
}

fn production_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "smtp.mx.cloudflare.net"),
            ("MAIL_PORT", "465"),
            ("MAIL_FROM_NAME", "VisoCare"),
        ])
        .create()
}

#[laravel::test(app = production_app)]
async fn smtp_is_a_valid_default_mailer(_app: Application) {
    let mail = &laravel::config().mail;

    assert_eq!(mail.default, "smtp");
    assert_eq!(mail.from.name(), Some("VisoCare"));
    let Some(MailerConfig::Custom(smtp)) = mail.mailers.get("smtp") else {
        panic!("the smtp mailer is defined");
    };
    assert_eq!(smtp.driver, "smtp");
    assert!(mail.mailers.contains_key("log"));
    assert!(mail.mailers.contains_key("resend"));
}

static LISTENER: Mutex<Option<StdListener>> = Mutex::new(None);

fn app_with_fake_server() -> Application {
    let listener = StdListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().unwrap().port().to_string();
    *LISTENER.lock().unwrap() = Some(listener);

    app::testing::configure()
        .with_envs([
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "127.0.0.1"),
            ("MAIL_PORT", port.as_str()),
            ("MAIL_SCHEME", ""),
            ("MAIL_URL", ""),
            ("MAIL_USERNAME", "noreply@visocare.com.br"),
            ("MAIL_PASSWORD", "hunter2"),
            ("MAIL_EHLO_DOMAIN", "visocare.test"),
            ("MAIL_FROM_ADDRESS", "noreply@visocare.com.br"),
            ("MAIL_FROM_NAME", "VisoCare"),
        ])
        .create()
}

#[derive(Default)]
struct Session {
    commands: Vec<String>,
    data: String,
}

/// A plain SMTP server that offers AUTH but no STARTTLS, so the transport's
/// opportunistic TLS stays off, and records what the client sends.
async fn serve(listener: TcpListener, session: Arc<Mutex<Session>>) {
    let (socket, _) = listener.accept().await.unwrap();
    let (read, mut write) = socket.into_split();
    let mut lines = BufReader::new(read).lines();

    write.write_all(b"220 fake ESMTP\r\n").await.unwrap();
    while let Ok(Some(line)) = lines.next_line().await {
        session.lock().unwrap().commands.push(line.clone());
        let upper = line.to_ascii_uppercase();
        let reply: &[u8] = if upper.starts_with("EHLO") {
            b"250-fake\r\n250-AUTH PLAIN LOGIN\r\n250 8BITMIME\r\n"
        } else if upper.starts_with("AUTH") {
            b"235 2.7.0 accepted\r\n"
        } else if upper == "DATA" {
            write.write_all(b"354 go ahead\r\n").await.unwrap();
            let mut data = String::new();
            while let Ok(Some(line)) = lines.next_line().await {
                if line == "." {
                    break;
                }
                data.push_str(line.strip_prefix('.').unwrap_or(&line));
                data.push('\n');
            }
            session.lock().unwrap().data = data;
            b"250 2.0.0 queued\r\n"
        } else if upper == "QUIT" {
            write.write_all(b"221 bye\r\n").await.unwrap();
            return;
        } else {
            b"250 ok\r\n"
        };
        write.write_all(reply).await.unwrap();
    }
}

#[laravel::test(app = app_with_fake_server)]
async fn an_email_reaches_the_smtp_server(_app: Application) -> laravel::Result<()> {
    let listener = LISTENER.lock().unwrap().take().expect("the listener");
    listener.set_nonblocking(true)?;
    let session = Arc::new(Mutex::new(Session::default()));
    tokio::spawn(serve(TcpListener::from_std(listener)?, session.clone()));

    mail::to(("ana@example.com", "Ana Souza"))
        .cc("clinica@example.com")
        .bcc("auditoria@example.com")
        .send(
            Message::new()
                .subject("Seu contrato está pronto")
                .reply_to("contato@visocare.com.br")
                .header("X-Viso-Kind", "contract")
                .text("Olá Ana, seu contrato está pronto.")
                .html("<p>Olá Ana, seu <strong>contrato</strong> está pronto.</p>")
                .attach(Attachment::from_bytes("conteúdo", "contrato.txt")),
        )
        .await?;

    let session = session.lock().unwrap();
    let commands = session.commands.join("\n");
    assert!(commands.contains("EHLO visocare.test"), "{commands}");
    let plain = STANDARD.encode("\0noreply@visocare.com.br\0hunter2");
    assert!(commands.contains(&format!("AUTH PLAIN {plain}")), "{commands}");
    assert!(commands.contains("MAIL FROM:<noreply@visocare.com.br>"), "{commands}");
    for recipient in ["ana@example.com", "clinica@example.com", "auditoria@example.com"] {
        assert!(commands.contains(&format!("RCPT TO:<{recipient}>")), "{commands}");
    }

    let data = &session.data;
    for expected in [
        "From: \"VisoCare\" <noreply@visocare.com.br>",
        "To: \"Ana Souza\" <ana@example.com>",
        "Cc: <clinica@example.com>",
        "Reply-To: <contato@visocare.com.br>",
        "X-Viso-Kind: contract",
        "Subject: =?utf-8?Q?Seu_contrato_est=C3=A1_pronto?=",
        "Content-Type: multipart/alternative;",
        "Content-Type: text/plain; charset=\"utf-8\"",
        "Ol=C3=A1 Ana, seu contrato est=C3=A1 pronto.",
        "Content-Type: text/html; charset=\"utf-8\"",
        "<p>Ol=C3=A1 Ana, seu <strong>contrato</strong> est=C3=A1 pronto.</p>",
        "Content-Disposition: attachment; filename=\"contrato.txt\"",
        "conte=C3=BAdo",
    ] {
        assert!(data.contains(expected), "missing {expected:?} in {data}");
    }
    assert!(data.starts_with("Message-ID: <"), "{data}");
    assert!(!data.contains("auditoria@example.com"), "Bcc leaked: {data}");

    Ok(())
}
