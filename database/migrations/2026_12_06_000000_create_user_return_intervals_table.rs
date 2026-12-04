use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("user_return_intervals").await? {
        return Ok(());
    }

    tx.schema()
        .create("user_return_intervals", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("category").length(50);
            table.boolean("tracked").default(true);
            table.small_integer("amount").nullable();
            table.string("unit").length(10).default("months");
            table.timestamps();

            table.unique(["user_id", "category"]);
        })
        .await
}
