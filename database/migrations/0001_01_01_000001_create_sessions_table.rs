use laravel::db::AnyTransaction;

// Production keeps sessions in Redis rather than in this table. The Livewire
// app's `sessions` table cannot be shared: it stores `last_activity` as a unix
// integer and holds PHP-serialized payloads, so the table is created here only
// for local work and tests, and skipped wherever one already exists...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("sessions").await? {
        return Ok(());
    }

    tx.schema()
        .create("sessions", |table| {
            table.string("id").primary();
            table.big_integer("user_id").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.text("user_agent").nullable();
            table.long_text("payload");
            table.timestamp("last_activity").index();
        })
        .await
}
