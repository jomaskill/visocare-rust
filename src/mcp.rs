//! The MCP server a professional connects Claude to. The plan is in
//! `docs/MCP-PLAN.md`.

use laravel::context::Context;
use laravel::task;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::wrapper::Json;
use rmcp::model::{CallToolRequestParams, CallToolResponse, Implementation, ServerCapabilities, ServerConfig};
use rmcp::schemars::{self, JsonSchema};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, tool, tool_handler, tool_router};
use serde::Serialize;

/// `rmcp` runs tools in tasks of its own, where Laravel's helpers and the
/// database have no application, so the server keeps the request's context.
#[derive(Clone)]
pub struct VisoCare {
    context: Context,
}

impl VisoCare {
    pub fn new(context: Context) -> Self {
        Self { context }
    }
}

#[derive(Serialize, JsonSchema)]
pub struct Identity {
    /// The application that answered.
    application: String,
    /// The professional the connection acts as, or null while it has none.
    professional: Option<String>,
}

#[tool_router]
impl VisoCare {
    #[tool(
        description = "Shows which VisoCare application and professional this connection acts as.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    async fn whoami(&self) -> Json<Identity> {
        Json(Identity {
            application: laravel::config().app.name.clone(),
            professional: None,
        })
    }
}

#[tool_handler]
impl ServerHandler for VisoCare {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("visocare", env!("CARGO_PKG_VERSION")))
    }

    /// The tool gets a task of its own so that a panic comes back as an error.
    /// `rmcp` would otherwise never answer, leaving the client to time out.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        call: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let server = self.clone();

        let outcome = self
            .context
            .clone()
            .scope(async move {
                task::spawn(async move {
                    Self::tool_router()
                        .call(ToolCallContext::new(&server, request, call))
                        .await
                })
                .await
            })
            .await;

        outcome.unwrap_or_else(|error| {
            tracing::error!("an MCP tool did not finish: {error}");

            Err(ErrorData::internal_error("The tool failed unexpectedly.", None))
        })
    }
}
