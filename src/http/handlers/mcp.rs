use std::sync::Arc;

use laravel::auth::Authenticated;
use laravel::context::Context;
use laravel::prelude::*;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};

use crate::mcp::{Caller, VisoCare};
use crate::models::{McpToken, User};
use crate::support::signing_links::Origin;

/// Each request stands alone, with no MCP session, so any instance behind the
/// load balancer can answer it.
pub async fn handle(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<impl IntoResponse> {
    let context = Context::current().ok_or_else(|| laravel::Error::msg("an MCP request has no application context"))?;
    let token = request
        .extension::<McpToken>()
        .cloned()
        .ok_or_else(|| laravel::Error::msg("an MCP request was authenticated without a token"))?;

    let server = VisoCare::new(
        context,
        Caller {
            origin: Origin::of(&request),
            user,
            token,
        },
    );
    let transport = StreamableHttpServerConfig::default()
        .with_allowed_hosts(allowed_hosts()?)
        .with_legacy_session_mode(false)
        .with_json_response(true);

    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(NeverSessionManager::default()),
        transport,
    );

    Ok(service.handle(request.into_http()).await)
}

/// The application's own host and, for local work, the loopback ones.
fn allowed_hosts() -> laravel::Result<Vec<String>> {
    let app_url = url::Url::parse(&laravel::config().app.url)?;

    Ok(["localhost", "127.0.0.1", "::1"]
        .into_iter()
        .chain(app_url.host_str())
        .map(str::to_owned)
        .collect())
}
