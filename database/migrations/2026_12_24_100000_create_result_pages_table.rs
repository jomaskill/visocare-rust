use laravel::db::Transaction;

// This table belongs to this app: the PHP app has no "Meu Resultado" page.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("result_pages").await? {
        return Ok(());
    }

    tx.schema()
        .create("result_pages", |table| {
            table.id();
            table.foreign_id("patient_id").constrained().cascade_on_delete();
            table.string("token").length(64).unique();
            table.timestamp("first_opened_at").nullable();
            table.timestamp("last_opened_at").nullable();
            table.timestamp("revoked_at").nullable();
            table.timestamps();
        })
        .await?;

    // A patient has one working link at a time...
    tx.query("CREATE UNIQUE INDEX result_pages_live_patient_unique ON result_pages (patient_id) WHERE revoked_at IS NULL")
        .statement()
        .await?;

    Ok(())
}
