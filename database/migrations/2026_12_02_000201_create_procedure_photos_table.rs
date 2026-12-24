use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("procedure_photos").await? {
        return Ok(());
    }

    tx.schema()
        .create("procedure_photos", |table| {
            table.id();
            table.foreign_id("procedure_id").constrained().cascade_on_delete();
            table.string("storage_path");
            table.string("storage_url");
            table.string("label");
            table.timestamps();

            table.index(["procedure_id"]);
        })
        .await
}
