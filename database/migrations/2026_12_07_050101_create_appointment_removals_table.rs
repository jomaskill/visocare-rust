use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("appointment_removals").await? {
        return Ok(());
    }

    tx.schema()
        .create("appointment_removals", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("patient_id").constrained().cascade_on_delete();
            table.foreign_id("procedure_id").nullable().constrained().null_on_delete();
            table.big_integer("appointment_id");
            table.string("origin").length(30);
            table.string("visit_type").length(20);
            table.string("outcome").length(20).nullable();
            table.date("scheduled_on");
            table.timestamp("starts_at").nullable();
            table.small_integer("duration_minutes");
            table.string("google_event_id").length(1024).nullable();
            table.string("reason").length(30);
            table.timestamp("removed_at");
            table.timestamps();

            table.index(["user_id", "removed_at"]);
        })
        .await
}
