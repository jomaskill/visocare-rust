use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("treatment_plans").await? {
        return Ok(());
    }

    tx.schema()
        .create("treatment_plans", |table| {
            table.id();
            table.foreign_id("patient_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("title");
            table.string("background_image_path").nullable();
            table.json("markers").default("[]");
            table.integer("total_price").default(0);
            table.string("status").default("draft");
            table.string("public_token").unique().nullable();
            table.timestamps();
        })
        .await
}
