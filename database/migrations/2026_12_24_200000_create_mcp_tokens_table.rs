use laravel::db::Transaction;

// This table belongs to this app: the PHP app has no MCP server. Only the
// token's SHA-256 is stored, and revoking keeps the row so the call log can
// still name the token.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("mcp_tokens").await? {
        return Ok(());
    }

    tx.schema()
        .create("mcp_tokens", |table| {
            table.id();
            table.foreign_id("user_id").index().constrained().cascade_on_delete();
            table.string("name").length(100);
            table.char("token_hash").length(64).unique();
            table.string("token_hint").length(4);
            table.json("scopes");
            table.timestamp("expires_at");
            table.timestamp("last_used_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.timestamps();
        })
        .await
}
