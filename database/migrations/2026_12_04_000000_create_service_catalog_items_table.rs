use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("service_catalog_items").await? {
        return Ok(());
    }

    tx.schema()
        .create("service_catalog_items", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("unit").default("unidade");
            table.integer("default_price").default(0);
            table.small_integer("sort_order").default(0);
            table.timestamps();
        })
        .await
}
