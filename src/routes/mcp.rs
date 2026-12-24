use laravel::prelude::*;

use crate::http::handlers::mcp;

/// Outside the `web` and `api` groups: MCP clients hold no session or CSRF
/// token, and connect to `/mcp` itself.
pub fn routes(route: &mut Router) {
    route.any("/mcp", mcp::handle);
}
