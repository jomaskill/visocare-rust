use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::guards::McpTokens;
use crate::http::handlers::mcp;

/// Outside the `web` and `api` groups: MCP clients hold no session or CSRF
/// token, and connect to `/mcp` itself.
pub fn routes(route: &mut Router) {
    route
        .any("/mcp", mcp::handle)
        .middleware(Authenticate::via::<McpTokens>())
        .middleware(Throttle::per_minute(120).bucket("mcp"));
}
