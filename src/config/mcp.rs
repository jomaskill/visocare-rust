use laravel::config::Section;

/// Whether professionals can connect Claude to their account.
///
/// On unless `MCP_ENABLED` is false. Tool results reach Anthropic, so turning
/// it off is how a deployment keeps patient data from leaving.
#[derive(Debug, Clone, Section)]
pub struct McpSettings {
    #[env("MCP_ENABLED", default = true)]
    pub enabled: bool,
}
