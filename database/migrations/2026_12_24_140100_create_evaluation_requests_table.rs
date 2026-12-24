use laravel::db::Transaction;

// This table belongs to this app. Requests come from people who are not
// patients yet, so it carries their name and phone.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("evaluation_requests").await? {
        return Ok(());
    }

    tx.schema()
        .create("evaluation_requests", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // Cascades so erasing the patient erases how they first got in touch.
            table
                .foreign_id("patient_id")
                .nullable()
                .constrained()
                .cascade_on_delete();
            table.string("name");
            table.string("phone").length(20);
            table.json("services");
            table.json("preferred_days");
            table.string("preferred_period");
            table.text("note").nullable();
            table.timestamp("consent_accepted_at");
            table.timestamp("dismissed_at").nullable();
            table.timestamps();
            table.index("user_id");
            table.index("patient_id");
        })
        .await
}
