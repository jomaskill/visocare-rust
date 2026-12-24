use laravel::console::{Console, command};
use laravel::time::{Dates, ToSpan};

use crate::models::{McpCall, McpToken};

const RETENTION_MONTHS: i64 = 12;

/// Erase Claude's call log, and the tokens it named, a year after their use.
#[command("mcp:purge")]
pub async fn purge_mcp_history(console: &mut Console) -> laravel::Result<()> {
    let cutoff = laravel::now().minus(RETENTION_MONTHS.months()).timestamp();

    let calls = McpCall::query().filter(McpCall::created_at.lt(cutoff)).delete().await?;
    let tokens = McpToken::query()
        .filter(McpToken::expires_at.lt(cutoff) | McpToken::revoked_at.lt(cutoff))
        .delete()
        .await?;

    console.info(format!("{calls} chamada(s) e {tokens} token(s) apagados."));

    Ok(())
}
