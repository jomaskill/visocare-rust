use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::models::{McpToken, User};

/// Resolves the bearer token of an MCP request to its professional, and
/// shares the token with the handler.
#[singleton]
pub struct McpTokens;

impl RequestGuard for McpTokens {
    type User = User;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<User>> {
        let Some(plain_text) = request.bearer_token() else {
            return Err(reject(request, "missing").await);
        };

        let Some(mut token) = McpToken::first_where(McpToken::token_hash.eq(McpToken::hash(plain_text))).await? else {
            return Err(reject(request, "unknown").await);
        };

        if !token.is_usable() {
            return Err(reject(request, "expired_or_revoked").await);
        }

        let user = User::find_or_fail(token.user_id).await?;

        if user.disabled_at.is_some() {
            return Err(reject(request, "account_disabled").await);
        }

        // A conversation makes many calls; one write a minute says enough.
        let now = laravel::now();
        if token
            .last_used_at
            .is_none_or(|used_at| used_at < now.minus(1.minutes()).timestamp())
        {
            update!(token { last_used_at: now }).await?;
        }

        request.extensions_mut().insert(token);

        Ok(Some(user))
    }
}

/// A rejected token has no professional to log it against, so it goes to the
/// application log. Only rejections count towards the limit, so a stranger
/// behind the same address never locks a professional out.
async fn reject(request: &Request, reason: &str) -> laravel::Error {
    tracing::warn!(reason, ip = %request.ip(), "an MCP request was rejected");

    match rate_limit::attempt(&format!("mcp-rejected:{}", request.ip_network()), Limit::per_minute(20)).await {
        Ok(Ok(_)) => laravel::abort(401).with_header("WWW-Authenticate", "Bearer"),
        Ok(Err(throttled)) => throttled.into(),
        Err(error) => error,
    }
}
