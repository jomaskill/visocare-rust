use laravel::db::Transaction;

// This table belongs to this app: the PHP app has no public page about a
// professional's services.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("price_pages").await? {
        return Ok(());
    }

    tx.schema()
        .create("price_pages", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("slug").unique();
            table.text("intro");
            table.text("evaluation");
            table.json("services");
            table.boolean("show_prices").default(false);
            table.timestamp("published_at").nullable();
            table.timestamps();
        })
        .await
}
