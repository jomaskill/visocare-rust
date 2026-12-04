use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("bug_reports").await? {
        return Ok(());
    }

    tx.schema()
        .create("bug_reports", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.text("description");
            table.string("attachment_disk").nullable();
            table.string("attachment_path").nullable();
            table.integer("attachment_byte_size").unsigned().nullable();
            table.string("page_path").nullable();
            table.string("route_name").nullable();
            table.timestamps();

            table.index(["user_id", "created_at"]);
        })
        .await
}
