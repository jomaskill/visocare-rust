use laravel::db::AnyTransaction;

// What is left after a record is lawfully destroyed: the verification codes
// and document hashes once printed on paper, so `/verificar` can answer
// "destroyed as the law allows" rather than "never existed". It holds no
// personal data, and `patient_id` is not a foreign key because the patient row
// is gone by the time the tombstone matters.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("patient_erasures").await? {
        return Ok(());
    }

    tx.schema()
        .create("patient_erasures", |table| {
            table.id();
            table.big_integer("patient_id").unsigned();
            table.timestamp("retention_ended_at").nullable();
            table.timestamp("erased_at");
            table.foreign_id("erased_by_user_id").nullable().references("users").null_on_delete();
            table.json("verification_codes").nullable();
            table.json("document_hashes").nullable();
            table.timestamps();
        })
        .await
}
