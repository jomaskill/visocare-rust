use laravel::config::Section;

/// Whether professionals can connect Claude to their account.
///
/// Off unless `MCP_ENABLED` says otherwise: tool results reach Anthropic, so a
/// deployment opts in once its privacy review allows it.
#[derive(Debug, Clone, Section)]
pub struct McpSettings {
    #[env("MCP_ENABLED", default = false)]
    pub enabled: bool,
}
