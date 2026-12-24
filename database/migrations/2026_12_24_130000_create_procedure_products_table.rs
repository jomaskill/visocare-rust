use laravel::db::Transaction;

// This table belongs to this app: the PHP app keeps products only in the
// procedure's free-text notes.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("procedure_products").await? {
        return Ok(());
    }

    tx.schema()
        .create("procedure_products", |table| {
            table.id();
            table.foreign_id("procedure_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("manufacturer").nullable();
            table.string("lot").length(60);
            table.date("expires_on").nullable();
            table.string("amount").length(40);
            table.string("region").nullable();
            table.timestamps();
            table.index("procedure_id");
            table.index("lot");
        })
        .await
}
