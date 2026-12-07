use laravel::db::AnyTransaction;

// A professional's Google Calendar grant. The tokens are encrypted with
// `APP_KEY` the way Laravel's `encrypted` cast stores them, and
// `granted_scopes` is a JSON array in a text column, as the `array` cast
// writes it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("google_calendar_connections").await? {
        return Ok(());
    }

    tx.schema()
        .create("google_calendar_connections", |table| {
            table.id();
            table.foreign_id("user_id").unique().constrained().cascade_on_delete();
            table.string("google_subject").nullable();
            table.string("google_account_email").nullable();
            table.text("access_token");
            table.text("refresh_token");
            table.timestamp("access_token_expires_at");
            table.text("granted_scopes");
            table.string("google_calendar_id").nullable();
            table.text("sync_token").nullable();
            table.string("channel_id").length(64).nullable().unique();
            table.string("channel_resource_id").nullable();
            table.text("channel_token").nullable();
            table.timestamp("channel_expires_at").nullable();
            table.string("status").length(20).default("active");
            table.timestamp("status_changed_at").nullable();
            table.timestamp("last_synced_at").nullable();
            table.timestamps();
        })
        .await
}
