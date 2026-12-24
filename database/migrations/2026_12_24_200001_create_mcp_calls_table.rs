use laravel::db::Transaction;

// This table belongs to this app: the PHP app has no MCP server. One row per
// authenticated tool call, never holding the arguments, the result, a name, a
// CPF, a search term or a signing URL.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("mcp_calls").await? {
        return Ok(());
    }

    tx.schema()
        .create("mcp_calls", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table
                .foreign_id("mcp_token_id")
                .nullable()
                .index()
                .constrained()
                .null_on_delete();
            table.string("tool").length(64);
            table.string("status").length(20);
            table.string("error_code").length(64).nullable();
            table
                .foreign_id("patient_id")
                .nullable()
                .index()
                .constrained()
                .null_on_delete();
            table.integer("patient_count").nullable();
            table.string("record_type").length(64).nullable();
            table.big_integer("record_id").unsigned().nullable();
            table.string("request_key").length(64).nullable();
            table.integer("duration_ms").nullable();
            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(512).nullable();
            table.timestamp("created_at").index();

            table.unique(["user_id", "request_key"]);
            table.index(["user_id", "created_at"]);
        })
        .await
}
