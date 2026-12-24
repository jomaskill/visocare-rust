use laravel::db::{self, col};
use laravel::http::middleware::TokenMismatch;
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{Field, RuleError, ValidRequest, ValidationRule};
use laravel::{crypt, mail};

use crate::mail::NewLeadJoinedWaitlist;
use crate::models::{Lead, LeadProfession, User};
use crate::support::{legal_time, privacy};

/// How long a submission must have been on screen before we accept it.
const MIN_SUBMIT_SECONDS: i64 = 3;

/// At most this many new-lead e-mails go out per hour across every visitor,
/// so a flood of signups can't flood the admins' inboxes.
const ADMIN_MAIL_HOURLY_CAP: u32 = 20;

#[laravel::input(fills = Lead)]
#[validate(anyone)]
pub struct JoinWaitlist {
    #[validate(
        required.message("Informe seu nome."),
        max_length(120).message("O nome pode ter no máximo 120 caracteres."),
    )]
    pub name: String,
    #[validate(required.message("Informe um WhatsApp com DDD, no formato (31) 99999-8888."), Whatsapp)]
    pub whatsapp: String,
    #[transform(lowercase)]
    #[validate(
        required.message("Informe um e-mail válido."),
        email.message("Informe um e-mail válido, no formato nome@exemplo.com."),
        max_length(190).message("O e-mail pode ter no máximo 190 caracteres."),
    )]
    pub email: String,
    #[validate(required.message("Escolha sua profissão."), invalid = "Escolha sua profissão.")]
    pub profession: LeadProfession,
    #[serde(default)]
    pub interested_in_nudges: bool,
    #[fill(skip)]
    #[validate(accepted.message("É preciso concordar para entrar na lista."))]
    pub consent: bool,
    /// The honeypot. Never validated beyond its type: a visible error would
    /// teach a bot exactly what tripped the trap...
    #[fill(skip)]
    pub website: Option<String>,
    /// The encrypted render time of the form, checked by `submitted_too_fast`.
    #[fill(skip)]
    pub t: Option<String>,
}

/// Registers a waitlist signup, or silently does nothing.
///
/// The response is identical whether a row was written or not — a bot caught
/// by the honeypot, someone already on the list, and a race lost to a
/// concurrent submission all see the same success state, so the form can't be
/// used to test whether an address or number is already listed...
pub async fn store(input: ValidRequest<JoinWaitlist>) -> laravel::Result<Redirect> {
    let (form, request) = input.into_parts();

    let whatsapp = digits_of(&form.whatsapp);
    let ip_address = request.ip().to_string();
    let user_agent = request
        .header("user-agent")
        .map(|agent| agent.chars().take(512).collect::<String>());

    if !looks_automated(form.website.as_deref(), form.t.as_deref()) && !already_listed(&form.email, &whatsapp).await? {
        // The existence check above narrows the window two concurrent
        // submissions can race through; the unique index closes it.
        let registered = create!(Lead {
            whatsapp: &whatsapp,
            consent_accepted_at: laravel::now(),
            consent_version: privacy::VERSION,
            ip_address,
            user_agent,
            ..&form
        })
        .await;

        match registered {
            Ok(lead) => notify_admins(&lead).await,
            Err(error) if db::is_unique_violation(&error) => {}
            Err(error) => return Err(error),
        }
    }

    laravel::inertia::flash("waitlistJoined", true)?;

    Ok(Redirect::to("/#lista-de-espera"))
}

/// Sends a waitlist form whose CSRF token expired back to the form with a
/// notice, instead of the bare `403` page every other route keeps. The
/// visitor's typed fields survive in the page's form state...
pub fn expired_form(response: Response, error: &laravel::Error, request: &Request) -> Response {
    if !error.is::<TokenMismatch>() || !request.route_is(store) {
        return response;
    }

    Redirect::to("/#lista-de-espera")
        .status(303)
        .with_errors(laravel::validation::InvalidInput::new().with(
            "waitlist",
            "A página ficou aberta por muito tempo. Confira os dados e envie de novo.",
        ))
        .into_response()
}

/// The encrypted timestamp the landing page renders into the form's `t` field.
pub fn form_token() -> laravel::Result<String> {
    crypt::encrypt_string(&laravel::now().timestamp().as_second().to_string())
}

/// E-mails every admin about the new lead. A failed send is reported and
/// skipped: the signup has already happened and the visitor must see the same
/// success either way.
async fn notify_admins(lead: &Lead) {
    if let Err(error) = send_to_admins(lead).await {
        laravel::report(error);
    }
}

async fn send_to_admins(lead: &Lead) -> laravel::Result<()> {
    let limit = Limit::per_hour(ADMIN_MAIL_HOURLY_CAP);

    if rate_limit::attempt("new-lead-admin-mail", limit).await?.is_err() {
        return Ok(());
    }

    let signed_up = lead
        .created_at
        .unwrap_or_else(|| laravel::now().timestamp())
        .in_tz(legal_time::TIMEZONE)?;

    let notification = NewLeadJoinedWaitlist {
        lead_name: lead.name.clone(),
        profession_label: lead.profession.label().to_owned(),
        signed_up_on: signed_up.format("%d/%m/%Y").to_string(),
        signed_up_at: signed_up.format("%H:%M").to_string(),
        leads_url: leads_url()?,
    };

    for admin in admins().await? {
        if let Err(error) = mail::to(&admin).send(notification.clone()).await {
            laravel::report(error);
        }
    }

    Ok(())
}

/// Spatie's `User::whereHas('roles', name = 'admin')`.
async fn admins() -> laravel::Result<Vec<User>> {
    let admin_ids: Vec<i64> = db::table("model_has_roles")
        .join("roles", col("roles.id").eq(col("model_has_roles.role_id")))
        .filter(col("model_has_roles.model_type").eq(User::MORPH_TYPE))
        .filter(col("roles.name").eq(User::ADMIN_ROLE))
        .pluck("model_has_roles.model_id")
        .await?;

    User::query().filter(User::id.is_in(admin_ids)).get().await
}

/// The admin leads page on `APP_URL`, never on the host the signup arrived
/// with.
fn leads_url() -> laravel::Result<String> {
    let route = route!(crate::http::handlers::admin::leads::index)?;
    let path = route
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|start| rest[start..].to_owned()))
        .unwrap_or(route);

    Ok(format!("{}{path}", laravel::config().app.url.trim_end_matches('/')))
}

async fn already_listed(email: &str, whatsapp: &str) -> laravel::Result<bool> {
    Lead::query()
        .filter(Lead::email.eq(email) | Lead::whatsapp.eq(whatsapp))
        .exists()
        .await
}

/// Takes the honeypot field and the form's `t`.
pub fn looks_automated(honeypot: Option<&str>, token: Option<&str>) -> bool {
    let honeypot_filled = honeypot.is_some_and(|value| !value.trim().is_empty());

    honeypot_filled || submitted_too_fast(token)
}

/// True when `t` is missing, undecryptable, non-numeric, in the future, or
/// younger than `MIN_SUBMIT_SECONDS`.
///
/// This is a minimum-age check, not a single-use nonce: replaying the same
/// token after the floor has passed is accepted, and duplicate submissions are
/// the dedup check's job...
fn submitted_too_fast(token: Option<&str>) -> bool {
    let Some(token) = token.filter(|token| !token.is_empty()) else {
        return true;
    };

    let Ok(issued_at) = crypt::decrypt_string(token) else {
        return true;
    };

    let Ok(issued_at) = issued_at.parse::<i64>() else {
        return true;
    };

    let now = laravel::now().timestamp().as_second();

    issued_at > now || (now - issued_at) < MIN_SUBMIT_SECONDS
}

/// Accepts a Brazilian mobile number however the visitor typed it.
pub struct Whatsapp;

impl ValidationRule for Whatsapp {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let digits = field
            .value
            .and_then(|value| value.as_str())
            .map(digits_of)
            .unwrap_or_default();

        if is_brazilian_mobile(&digits) {
            return Ok(());
        }

        Err(field.reject("Informe um WhatsApp com DDD, no formato (31) 99999-8888."))
    }
}

/// Normalizes a typed number to `55` + area code + nine digits, so the unique
/// index on `whatsapp` means something regardless of how it was typed.
fn digits_of(value: &str) -> String {
    let mut digits: String = value.chars().filter(char::is_ascii_digit).collect();

    if digits.starts_with('0') {
        digits.remove(0);
    }

    if digits.len() == 10 || digits.len() == 11 {
        digits.insert_str(0, "55");
    }

    digits
}

fn is_brazilian_mobile(digits: &str) -> bool {
    let bytes = digits.as_bytes();

    bytes.len() == 13
        && digits.starts_with("55")
        && bytes[2..4].iter().all(|digit| (b'1'..=b'9').contains(digit))
        && bytes[4] == b'9'
}
