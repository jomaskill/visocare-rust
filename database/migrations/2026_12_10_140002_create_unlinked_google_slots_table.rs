use laravel::db::AnyTransaction;

// Events found in a professional's VisoCare calendar that no appointment
// owns yet. They belong to the calendar they were read from, so replacing
// the calendar clears them.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("unlinked_google_slots").await? {
        return Ok(());
    }

    tx.schema()
        .create("unlinked_google_slots", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table
                .foreign_id("google_calendar_connection_id")
                .constrained()
                .cascade_on_delete();
            table.string("google_event_id").length(1024);
            table.string("google_etag").nullable();
            table.string("recurring_event_id").length(1024).nullable();
            table.string("summary").length(1024).nullable();
            table.date("scheduled_on");
            table.timestamp("starts_at").nullable();
            table.small_integer("duration_minutes").nullable();
            table.timestamps();

            table
                .unique(["google_calendar_connection_id", "google_event_id"])
                .name("unlinked_google_slots_conn_event_unique");
            table.index(["user_id", "scheduled_on"]);
        })
        .await
}
