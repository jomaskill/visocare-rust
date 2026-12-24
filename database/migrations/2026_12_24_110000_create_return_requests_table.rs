use laravel::db::Transaction;

// This table belongs to this app: the PHP app has no return requests.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("return_requests").await? {
        return Ok(());
    }

    tx.schema()
        .create("return_requests", |table| {
            table.id();
            table.foreign_id("patient_id").constrained().cascade_on_delete();
            table.string("category");
            table.date("expected_return");
            table.json("preferred_days");
            table.string("preferred_period");
            table.text("note").nullable();
            table
                .foreign_id("appointment_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.timestamp("dismissed_at").nullable();
            table.timestamps();
            table.index(["patient_id", "category"]);
            table.index("appointment_id");
        })
        .await
}
