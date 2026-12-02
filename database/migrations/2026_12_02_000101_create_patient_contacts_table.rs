use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("patient_contacts").await? {
        return Ok(());
    }

    tx.schema()
        .create("patient_contacts", |table| {
            table.id();
            table.foreign_id("patient_id").constrained().cascade_on_delete();
            table.text("body");
            table.timestamps();

            table.index(["patient_id", "created_at"]);
        })
        .await
}
