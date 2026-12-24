use laravel::db::Transaction;

// This table belongs to this app: the PHP app shares a quote but never hears
// back about it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("treatment_plan_answers").await? {
        return Ok(());
    }

    tx.schema()
        .create("treatment_plan_answers", |table| {
            table.id();
            table
                .foreign_id("treatment_plan_id")
                .unique()
                .constrained()
                .cascade_on_delete();
            table.timestamp("first_opened_at").nullable();
            table.timestamp("last_opened_at").nullable();
            table.timestamp("accepted_at").nullable();
            table.json("accepted_phases").nullable();
            table.integer("accepted_total").nullable();
            table.json("preferred_days").nullable();
            table.string("preferred_period").nullable();
            table.text("note").nullable();
            table
                .foreign_id("appointment_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.timestamp("dismissed_at").nullable();
            table.timestamps();
            table.index("appointment_id");
        })
        .await
}
