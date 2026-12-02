use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("procedures").await? {
        return Ok(());
    }

    tx.schema()
        .create("procedures", |table| {
            table.id();
            table.foreign_id("patient_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("category");
            table.text("description").nullable();
            table.text("face_drawing_data").nullable();
            table.json("markers").nullable();
            table.integer("price").nullable().comment("Price in cents");
            table.string("payment_method").nullable();
            table.timestamp("paid_at").nullable();
            table.date("procedure_date");
            table.timestamps();

            table.index(["patient_id", "procedure_date"]);
        })
        .await
}
