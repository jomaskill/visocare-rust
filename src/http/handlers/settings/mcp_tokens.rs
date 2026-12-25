//! The assistants section: the tokens a professional connects Claude, or
//! another AI app, with.

use laravel::auth::Authenticated;
use laravel::hash::Password;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::config::mcp::McpSettings;
use crate::models::{McpScope, McpToken, User};
use crate::support::legal_time;

#[laravel::input]
#[validate(authenticated)]
pub struct NewMcpToken {
    #[validate(
        required.message("Dê um nome à conexão."),
        max_length(100).message("O nome não deve conter mais de :max caracteres."),
    )]
    pub name: String,
    #[serde(default)]
    pub can_write: bool,
    #[validate(
        required.message("Informe sua senha."),
        current_password.message("A senha está incorreta."),
    )]
    pub password: Password,
}

#[derive(Serialize)]
pub struct IssuedToken {
    token: String,
}

/// Tokens already issued stay visible after the feature is switched off, so
/// they can still be revoked.
pub async fn props(user: &User) -> laravel::Result<Value> {
    let tokens = McpToken::query()
        .filter(McpToken::user_id.eq(user.id) & McpToken::unrevoked())
        .order_by(McpToken::id.desc())
        .get()
        .await?;

    let tokens = tokens
        .iter()
        .map(|token| {
            Ok(json!({
                "id": token.id,
                "name": token.name,
                "hint": token.token_hint,
                "canWrite": token.allows(McpScope::Write),
                "expired": !token.is_usable(),
                "expiresOn": day(token.expires_at)?,
                "lastUsedOn": token.last_used_at.map(day).transpose()?,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(json!({
        "available": laravel::config().section::<McpSettings>().enabled,
        "endpoint": laravel::url::to("/mcp"),
        "validForDays": McpToken::VALID_FOR_DAYS,
        "tokens": tokens,
    }))
}

/// Answers with the token itself rather than flashing it: a flash would leave
/// a working credential in the session store.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewMcpToken>,
) -> laravel::Result<Json<IssuedToken>> {
    laravel::abort_unless(laravel::config().section::<McpSettings>().enabled, 404)?;

    let scopes = if input.can_write {
        vec![McpScope::Read, McpScope::Write]
    } else {
        vec![McpScope::Read]
    };

    let (_, token) = McpToken::issue(&user, &input.name, scopes).await?;

    Ok(Json(IssuedToken { token }))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut mcp_token: McpToken) -> laravel::Result<Redirect> {
    laravel::abort_unless(mcp_token.user_id == user.id, 404)?;

    if mcp_token.revoked_at.is_none() {
        update!(mcp_token {
            revoked_at: laravel::now()
        })
        .await?;
    }

    inertia::flash("toast", "Assistente desconectado. Ele não acessa mais sua conta.")?;

    Ok(Redirect::back())
}

fn day(moment: laravel::time::Timestamp) -> laravel::Result<String> {
    Ok(moment.in_tz(legal_time::TIMEZONE)?.strftime("%d/%m/%Y").to_string())
}
