use std::sync::Arc;

use laravel::context::Context;
use laravel::prelude::*;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};

use crate::mcp::VisoCare;

/// Each request stands alone, with no MCP session, so any instance behind the
/// load balancer can answer it. The transport accepts loopback hosts only.
pub async fn handle(request: Request) -> laravel::Result<impl IntoResponse> {
    let context = Context::current().ok_or_else(|| laravel::Error::msg("an MCP request has no application context"))?;
    let server = VisoCare::new(context);
    let transport = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true);

    let service = StreamableHttpService::new(
        move || Ok(server.clone()),
        Arc::new(NeverSessionManager::default()),
        transport,
    );

    Ok(service.handle(request.into_http()).await)
}
