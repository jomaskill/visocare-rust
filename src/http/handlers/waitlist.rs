use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Field, RuleError, ValidRequest, ValidationRule};
use laravel::{crypt, db};

use crate::models::{Lead, LeadProfession};
use crate::support::privacy;

/// How long a submission must have been on screen before we accept it.
const MIN_SUBMIT_SECONDS: i64 = 3;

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

    if !looks_automated(&form) && !already_listed(&form.email, &whatsapp).await? {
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

        if let Err(error) = registered
            && !db::is_unique_violation(&error)
        {
            return Err(error);
        }
    }

    laravel::inertia::flash("waitlistJoined", true)?;

    Ok(Redirect::to("/#lista-de-espera"))
}

/// Sends a waitlist form whose CSRF token expired back to the form with a
/// notice, instead of the bare `419` page every other route keeps. The
/// visitor's typed fields survive in the page's form state...
pub fn expired_form(response: Response, _error: &laravel::Error, request: &Request) -> Response {
    if response.status() != 419 || !request.route_is(store) {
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

async fn already_listed(email: &str, whatsapp: &str) -> laravel::Result<bool> {
    Lead::query()
        .filter(Lead::email.eq(email) | Lead::whatsapp.eq(whatsapp))
        .exists()
        .await
}

fn looks_automated(form: &JoinWaitlist) -> bool {
    let honeypot_filled = form.website.as_deref().is_some_and(|value| !value.trim().is_empty());

    honeypot_filled || submitted_too_fast(form.t.as_deref())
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
struct Whatsapp;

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
