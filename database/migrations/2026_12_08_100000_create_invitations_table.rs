use laravel::db::AnyTransaction;

// The PHP app's create migration and its later `phone` column, in one go.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("invitations").await? {
        return Ok(());
    }

    tx.schema()
        .create("invitations", |table| {
            table.id();
            table.foreign_id("invited_by_user_id").nullable().references("users").null_on_delete();
            table.foreign_id("lead_id").nullable().constrained().null_on_delete();
            table.string("recipient_name").length(120);
            table.string("recipient_email").length(190);
            table.timestamp("sent_at");
            table.timestamp("expires_at").index();
            table.timestamps();
            table.string("phone").length(13).nullable();

            table.index(["sent_at", "id"]);
        })
        .await
}
