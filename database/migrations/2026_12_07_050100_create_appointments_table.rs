use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("appointments").await? {
        return Ok(());
    }

    tx.schema()
        .create("appointments", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("patient_id").constrained().cascade_on_delete();
            table.date("scheduled_on");
            table.timestamp("starts_at").nullable();
            table.small_integer("duration_minutes").default(60);
            table.string("visit_type").length(20);
            table.string("category").nullable();
            table.timestamp("confirmed_at").nullable();
            table.string("outcome").length(20).nullable();
            table.timestamp("outcome_at").nullable();
            table.timestamp("whatsapp_opened_at").nullable();
            table.string("origin").length(30);
            table
                .foreign_id("procedure_id")
                .nullable()
                .unique()
                .constrained()
                .null_on_delete();
            table.timestamp("rescheduled_at").nullable();
            table.date("previous_scheduled_on").nullable();
            table.timestamp("previous_starts_at").nullable();
            table.timestamps();
            table.string("google_calendar_id").nullable();
            table.string("google_event_id").length(1024).nullable();
            table.string("google_etag").nullable();
            table.timestamp("google_synced_at").nullable();
            table.date("google_synced_scheduled_on").nullable();
            table.timestamp("google_synced_starts_at").nullable();
            table.small_integer("google_synced_duration_minutes").nullable();
            table.timestamp("google_sync_pending_at").nullable();
            table.timestamp("google_time_changed_at").nullable();
            table.timestamp("google_needs_review_at").nullable();

            table.index(["user_id", "scheduled_on"]);
            table.index(["user_id", "google_event_id"]);
        })
        .await
}
