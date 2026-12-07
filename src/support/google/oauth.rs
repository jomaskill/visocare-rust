//! Google OAuth 2.0 with PKCE, the way the PHP app's `GoogleOAuth` drives
//! Socialite's stateless Google driver: the same endpoints, parameters and
//! failure reasons.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::client;
use laravel::prelude::*;
use laravel::session::Session;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::config::services::Google;
use crate::support::google::calendar::CalendarError;
use crate::support::signatures::archiver::constant_time_eq;

pub const AUTHORIZATION_URL: &str = "https://accounts.google.com/o/oauth2/auth";
pub const TOKEN_URL: &str = "https://www.googleapis.com/oauth2/v4/token";
pub const USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v3/userinfo";
pub const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";

pub const CALENDAR_SCOPE: &str = "https://www.googleapis.com/auth/calendar.app.created";

/// PHP's `http_build_query` in RFC 1738 mode, which Socialite builds the
/// authorization URL with: letters, digits and `-_.` stay, spaces become `+`.
const QUERY_VALUE: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.');

/// What a Google OAuth round trip is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    Login,
    /// Links Google to the signed-in, password-confirmed professional; never
    /// signs anyone in.
    Link,
    Calendar,
}

impl Intent {
    /// `openid email` only, never `profile`: the name already comes from the
    /// invite registration.
    pub fn scopes(self) -> &'static [&'static str] {
        match self {
            Self::Login | Self::Link => &["openid", "email"],
            Self::Calendar => &["openid", "email", CALENDAR_SCOPE],
        }
    }

    pub fn requires_authenticated_user(self) -> bool {
        !matches!(self, Self::Login)
    }

    pub fn needs_offline_access(self) -> bool {
        matches!(self, Self::Calendar)
    }
}

/// The session-bound state and PKCE verifier a round trip is checked
/// against. Taking it out of the session before anything else runs makes a
/// state single-use, whatever happens next.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingAuthorization {
    pub intent: Intent,
    pub state: String,
    pub code_verifier: String,
    pub user_id: Option<i64>,
    pub created_at: i64,
}

impl PendingAuthorization {
    pub const SESSION_KEY: &str = "google_oauth.pending";
    pub const LIFETIME_SECONDS: i64 = 600;

    /// The verifier's alphanumeric alphabet satisfies PKCE's 43–128
    /// unreserved characters.
    pub fn start(intent: Intent, user_id: Option<i64>) -> Self {
        Self {
            intent,
            state: laravel::str::random(40),
            code_verifier: laravel::str::random(96),
            user_id,
            created_at: now_seconds(),
        }
    }

    pub fn remember(&self, session: &Session) {
        session.put(Self::SESSION_KEY, self);
    }

    /// Pulls the pending authorization out of the session. Anything that is
    /// not exactly the shape [`remember`](Self::remember) wrote fails closed.
    pub fn take(session: &Session) -> Option<Self> {
        let payload: Value = session.pull(Self::SESSION_KEY)?;

        serde_json::from_value(payload).ok()
    }

    /// The state comes from the query string, so it is compared in constant
    /// time.
    pub fn accepts(&self, state: Option<&str>, now: i64) -> bool {
        let Some(state) = state else {
            return false;
        };

        constant_time_eq(self.state.as_bytes(), state.as_bytes()) && now - self.created_at <= Self::LIFETIME_SECONDS
    }

    pub fn code_challenge(&self) -> String {
        URL_SAFE_NO_PAD.encode(Sha256::digest(self.code_verifier.as_bytes()))
    }
}

/// A Google account as the rest of the app sees it: never a token, never the
/// raw userinfo payload. `subject` (Google's `sub`) is the permanent key;
/// the e-mail is informational except for the verified e-mail auto-link.
#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub subject: String,
    pub email: Option<String>,
    pub email_verified: bool,
}

/// What a calendar consent hands back, kept by the calendar connection.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarGrant {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub granted_scopes: Vec<String>,
    pub google_subject: String,
    pub google_account_email: Option<String>,
}

/// A refreshed access token. `refresh_token` is Google's rotated token, or
/// the one that was refreshed when Google kept it.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessToken {
    pub access_token: String,
    pub expires_in: i64,
    pub refresh_token: String,
}

/// Google OAuth could not be completed. The reason is a short code, never a
/// token, an authorization code or a response body, so it is safe to report.
#[derive(Debug, thiserror::Error)]
#[error("google_authentication_failed:{reason}")]
pub struct AuthenticationFailed {
    pub reason: &'static str,
}

impl AuthenticationFailed {
    fn because(reason: &'static str) -> Self {
        Self { reason }
    }
}

pub fn is_configured() -> bool {
    credentials().is_some()
}

/// Where Google sends the visitor back to, for this intent's consent screen.
pub fn authorization_url(pending: &PendingAuthorization, login_hint: Option<&str>) -> laravel::Result<String> {
    let Some((client_id, _)) = credentials() else {
        return Err(AuthenticationFailed::because("not_configured").into());
    };

    let redirect_uri = redirect_uri()?;
    let scope = pending.intent.scopes().join(" ");
    let challenge = pending.code_challenge();

    let mut parameters = vec![
        ("client_id", client_id.as_str()),
        ("redirect_uri", redirect_uri.as_str()),
        ("scope", scope.as_str()),
        ("response_type", "code"),
        ("state", pending.state.as_str()),
        ("prompt", "select_account"),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ];

    if pending.intent.needs_offline_access() {
        parameters.retain(|(key, _)| *key != "prompt");
        parameters.push(("prompt", "consent select_account"));
        parameters.push(("access_type", "offline"));
        parameters.push(("include_granted_scopes", "true"));

        if let Some(hint) = login_hint {
            parameters.push(("login_hint", hint));
        }
    }

    let query = parameters
        .iter()
        .map(|(key, value)| {
            format!(
                "{key}={}",
                utf8_percent_encode(value, QUERY_VALUE).to_string().replace("%20", "+")
            )
        })
        .collect::<Vec<_>>()
        .join("&");

    Ok(format!("{AUTHORIZATION_URL}?{query}"))
}

/// Exchanges the callback's code for the Google account behind it.
pub async fn identity_from_callback(
    code: &str,
    pending: &PendingAuthorization,
) -> Result<Identity, AuthenticationFailed> {
    let (_, user) = exchange(code, pending).await?;
    let subject = subject(&user)?;

    Ok(Identity {
        subject,
        email: user["email"].as_str().map(str::to_owned),
        email_verified: php_boolean(&user["email_verified"]),
    })
}

/// Exchanges a calendar consent's code for a grant, refusing a consent that
/// left the calendar scope unticked or came back without a refresh token.
pub async fn calendar_grant_from_callback(
    code: &str,
    pending: &PendingAuthorization,
) -> Result<CalendarGrant, AuthenticationFailed> {
    if pending.intent != Intent::Calendar {
        return Err(AuthenticationFailed::because("wrong_intent"));
    }

    let (tokens, user) = exchange(code, pending).await?;
    let subject = subject(&user)?;

    let granted_scopes: Vec<String> = tokens["scope"]
        .as_str()
        .unwrap_or_default()
        .split(' ')
        .map(str::to_owned)
        .collect();

    if !granted_scopes.iter().any(|scope| scope == CALENDAR_SCOPE) {
        return Err(AuthenticationFailed::because("scope_not_granted"));
    }

    let refresh_token = tokens["refresh_token"].as_str().unwrap_or_default();

    if refresh_token.is_empty() {
        return Err(AuthenticationFailed::because("missing_refresh_token"));
    }

    Ok(CalendarGrant {
        access_token: tokens["access_token"].as_str().unwrap_or_default().to_owned(),
        refresh_token: refresh_token.to_owned(),
        expires_in: tokens["expires_in"].as_i64().unwrap_or_default(),
        granted_scopes,
        google_subject: subject,
        google_account_email: user["email"].as_str().map(str::to_owned),
    })
}

/// A new access token for a calendar connection. An `invalid_grant` means
/// the professional revoked VisoCare's access; anything else is a failure
/// worth retrying later.
pub async fn refresh_access_token(refresh_token: &str) -> Result<AccessToken, CalendarError> {
    let failed = || CalendarError::RequestFailed("token_refresh_failed");

    let (client_id, client_secret) = credentials().ok_or_else(failed)?;

    let response = client::post(TOKEN_URL)
        .accept_json()
        .timeout(5.seconds())
        .form([
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
        ])
        .await
        .map_err(|_| failed())?;

    if response.client_error() {
        let body: Option<Value> = response.json().ok();

        if body.is_some_and(|body| body["error"] == "invalid_grant") {
            return Err(CalendarError::AccessRevoked("invalid_grant"));
        }

        return Err(failed());
    }

    if !response.successful() {
        return Err(failed());
    }

    let body: Value = response.json().map_err(|_| failed())?;
    let access_token = body["access_token"]
        .as_str()
        .filter(|token| !token.is_empty())
        .ok_or_else(failed)?;

    Ok(AccessToken {
        access_token: access_token.to_owned(),
        expires_in: body["expires_in"].as_i64().unwrap_or_default(),
        refresh_token: body["refresh_token"]
            .as_str()
            .filter(|token| !token.is_empty())
            .unwrap_or(refresh_token)
            .to_owned(),
    })
}

/// Revokes a token at Google. A `400` means Google no longer knows it, which
/// is the outcome wanted anyway.
pub async fn revoke_token(token: &str) -> Result<(), CalendarError> {
    let response = client::post(REVOKE_URL)
        .timeout(5.seconds())
        .form([("token", token)])
        .await
        .map_err(|_| CalendarError::RequestFailed("connection_failed"))?;

    if response.successful() || response.status() == 400 {
        return Ok(());
    }

    Err(CalendarError::RequestFailed("revoke_failed"))
}

/// The token response and the userinfo payload. Any failure on the way is
/// `exchange_failed`, as Socialite's `user()` fails as one step.
async fn exchange(code: &str, pending: &PendingAuthorization) -> Result<(Value, Value), AuthenticationFailed> {
    let Some((client_id, client_secret)) = credentials() else {
        return Err(AuthenticationFailed::because("not_configured"));
    };

    let failed = || AuthenticationFailed::because("exchange_failed");

    let redirect_uri = redirect_uri().map_err(|_| failed())?;

    let tokens: Value = client::post(TOKEN_URL)
        .accept_json()
        .timeout(5.seconds())
        .form([
            ("grant_type", "authorization_code"),
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("code", code),
            ("redirect_uri", redirect_uri.as_str()),
            ("code_verifier", pending.code_verifier.as_str()),
        ])
        .ensure_successful()
        .await
        .map_err(|_| failed())?
        .json()
        .map_err(|_| failed())?;

    let access_token = tokens["access_token"]
        .as_str()
        .filter(|token| !token.is_empty())
        .ok_or_else(failed)?;

    let user: Value = client::get(USERINFO_URL)
        .query([("prettyPrint", "false")])
        .accept_json()
        .token(access_token)
        .timeout(5.seconds())
        .ensure_successful()
        .await
        .map_err(|_| failed())?
        .json()
        .map_err(|_| failed())?;

    Ok((tokens, user))
}

fn subject(user: &Value) -> Result<String, AuthenticationFailed> {
    let subject = match &user["sub"] {
        Value::String(subject) => subject.clone(),
        Value::Number(subject) => subject.to_string(),
        _ => String::new(),
    };

    if subject.is_empty() {
        return Err(AuthenticationFailed::because("empty_subject"));
    }

    Ok(subject)
}

/// PHP's `FILTER_VALIDATE_BOOLEAN`, so a `"false"` string reads as false.
fn php_boolean(value: &Value) -> bool {
    match value {
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_i64() == Some(1),
        Value::String(value) => matches!(value.trim().to_lowercase().as_str(), "1" | "true" | "on" | "yes"),
        _ => false,
    }
}

fn credentials() -> Option<(String, String)> {
    let config = laravel::config();
    let google = config.section::<Google>();

    let client_id = google.client_id.clone().filter(|id| !id.is_empty())?;
    let client_secret = google.client_secret.clone().filter(|secret| !secret.is_empty())?;

    Some((client_id, client_secret))
}

fn redirect_uri() -> laravel::Result<String> {
    let configured = laravel::config().section::<Google>().redirect.clone();

    match configured.filter(|uri| !uri.is_empty()) {
        Some(uri) => Ok(uri),
        None => laravel::url::route(crate::http::handlers::google_oauth::store, ()),
    }
}

fn now_seconds() -> i64 {
    laravel::now().timestamp().as_second()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_verified_is_read_as_php_reads_a_boolean() {
        assert!(php_boolean(&Value::Bool(true)));
        assert!(php_boolean(&Value::String("true".into())));
        assert!(php_boolean(&Value::String("1".into())));
        assert!(!php_boolean(&Value::String("false".into())));
        assert!(!php_boolean(&Value::Null));
    }

    #[test]
    fn the_login_intent_requests_only_openid_and_email() {
        assert_eq!(Intent::Login.scopes(), ["openid", "email"]);
        assert!(!Intent::Login.requires_authenticated_user());
        assert!(Intent::Calendar.needs_offline_access());
    }

    #[test]
    fn a_pending_authorization_accepts_only_its_own_fresh_state() {
        let pending = PendingAuthorization {
            intent: Intent::Login,
            state: "expected-state".into(),
            code_verifier: "verifier".into(),
            user_id: None,
            created_at: 1_000,
        };

        assert!(pending.accepts(Some("expected-state"), 1_600));
        assert!(!pending.accepts(Some("expected-state"), 1_601));
        assert!(!pending.accepts(Some("other-state"), 1_000));
        assert!(!pending.accepts(None, 1_000));
    }

    #[test]
    fn the_code_challenge_is_the_unpadded_url_safe_sha256_of_the_verifier() {
        let pending = PendingAuthorization {
            intent: Intent::Login,
            state: String::new(),
            code_verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".into(),
            user_id: None,
            created_at: 0,
        };

        assert_eq!(pending.code_challenge(), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }
}
