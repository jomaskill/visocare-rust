use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("procedure_returns").await? {
        return Ok(());
    }

    tx.schema()
        .create("procedure_returns", |table| {
            table.id();
            table.foreign_id("procedure_id").constrained().cascade_on_delete();
            table.date("return_date");
            table.text("notes").nullable();
            table.timestamps();

            table.index(["procedure_id"]);
        })
        .await
}
