//! The MCP server a professional connects Claude to. The plan is in
//! `docs/MCP-PLAN.md`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use laravel::context::Context;
use laravel::model::create;
use laravel::task;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::wrapper::Json;
use rmcp::model::{CallToolRequestParams, CallToolResponse, Implementation, ServerCapabilities, ServerConfig, Tool};
use rmcp::schemars::{self, JsonSchema};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, tool, tool_handler, tool_router};
use serde::Serialize;

use crate::models::{McpCall, McpCallStatus, McpScope, McpToken, User};
use crate::support::signing_links::Origin;

/// Who is calling, resolved from the token and never from tool input.
pub struct Caller {
    pub user: User,
    pub token: McpToken,
    pub origin: Origin,
}

/// `rmcp` runs tools in tasks of its own, where Laravel's helpers and the
/// database have no application, so the server keeps the request's context.
#[derive(Clone)]
pub struct VisoCare {
    context: Context,
    caller: Arc<Caller>,
}

impl VisoCare {
    pub fn new(context: Context, caller: Caller) -> Self {
        Self {
            context,
            caller: Arc::new(caller),
        }
    }

    /// Runs the tool and logs the call. An answer nobody could log is
    /// withheld, so no read of patient data goes unrecorded.
    async fn answer(
        self,
        request: CallToolRequestParams,
        call: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let started = Instant::now();
        let (tool, outcome) = self.run(request, call).await;

        if let Err(error) = self.log(&tool, &outcome, started.elapsed()).await {
            tracing::error!("an MCP call could not be logged: {error}");

            return Err(unexpected_failure());
        }

        outcome.map_err(|failure| failure.answer)
    }

    /// The name logged is the server's own: an unknown one is whatever the
    /// client sent, which could hold anything.
    async fn run(
        &self,
        request: CallToolRequestParams,
        call: RequestContext<RoleServer>,
    ) -> (String, Result<CallToolResponse, Failure>) {
        let router = Self::tool_router();

        let Some(tool) = router.get(&request.name) else {
            return (
                "unknown".to_owned(),
                Err(Failure::refused("unknown_tool", "This tool does not exist.")),
            );
        };
        let name = tool.name.to_string();

        if !self.caller.token.allows(required_scope(tool)) {
            return (
                name,
                Err(Failure::refused(
                    "missing_scope",
                    "This token is read-only. Create one with write access in VisoCare's settings.",
                )),
            );
        }

        let server = self.clone();
        // The tool gets a task of its own so that a panic comes back as an
        // error. `rmcp` would otherwise never answer, leaving the client to
        // time out.
        let outcome = task::spawn(async move { router.call(ToolCallContext::new(&server, request, call)).await }).await;

        let outcome = match outcome {
            Ok(Ok(response)) => Ok(response),
            Ok(Err(answer)) => Err(Failure {
                status: McpCallStatus::Failed,
                code: "tool_error",
                answer,
            }),
            Err(error) => {
                tracing::error!("an MCP tool did not finish: {error}");

                Err(Failure {
                    status: McpCallStatus::Failed,
                    code: "panic",
                    answer: unexpected_failure(),
                })
            }
        };

        (name, outcome)
    }

    async fn log(
        &self,
        tool: &str,
        outcome: &Result<CallToolResponse, Failure>,
        duration: Duration,
    ) -> laravel::Result<()> {
        let Caller { user, token, origin } = &*self.caller;
        let failure = outcome.as_ref().err();

        create!(McpCall {
            user: user,
            mcp_token: token,
            tool: tool,
            status: failure.map_or(McpCallStatus::Ok, |failure| failure.status),
            error_code: failure.map(|failure| failure.code.to_owned()),
            duration_ms: i32::try_from(duration.as_millis()).unwrap_or(i32::MAX),
            ip_address: origin.ip_address.clone(),
            user_agent: origin.user_agent.clone(),
        })
        .await?;

        Ok(())
    }
}

/// A call that gave no result: how it is logged, and what the client is told.
struct Failure {
    status: McpCallStatus,
    code: &'static str,
    answer: ErrorData,
}

impl Failure {
    fn refused(code: &'static str, message: &'static str) -> Self {
        Self {
            status: McpCallStatus::Refused,
            code,
            answer: ErrorData::invalid_params(message, None),
        }
    }
}

fn unexpected_failure() -> ErrorData {
    ErrorData::internal_error("The tool failed unexpectedly.", None)
}

/// A tool that doesn't declare itself read-only is taken to write.
fn required_scope(tool: &Tool) -> McpScope {
    let read_only = tool
        .annotations
        .as_ref()
        .and_then(|annotations| annotations.read_only_hint)
        .unwrap_or(false);

    if read_only { McpScope::Read } else { McpScope::Write }
}

#[derive(Serialize, JsonSchema)]
pub struct Identity {
    /// The application that answered.
    application: String,
    /// The professional the connection acts as.
    professional: String,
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
            professional: self.caller.user.name.clone(),
        })
    }
}

#[tool_handler]
impl ServerHandler for VisoCare {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("visocare", env!("CARGO_PKG_VERSION")))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        call: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        self.context.clone().scope(self.clone().answer(request, call)).await
    }
}

#[cfg(test)]
mod tests {
    use rmcp::model::ToolAnnotations;

    use super::*;

    #[test]
    fn a_tool_needs_write_access_unless_it_declares_itself_read_only() {
        let tool = Tool::new("example", "An example.", Arc::new(serde_json::Map::new()));

        assert_eq!(required_scope(&tool), McpScope::Write);

        let undeclared = tool.clone().with_annotations(ToolAnnotations::new());
        assert_eq!(required_scope(&undeclared), McpScope::Write);

        let reading = tool.with_annotations(ToolAnnotations::new().read_only(true));
        assert_eq!(required_scope(&reading), McpScope::Read);
    }
}
