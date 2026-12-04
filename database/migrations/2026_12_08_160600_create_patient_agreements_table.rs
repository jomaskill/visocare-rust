use laravel::db::AnyTransaction;

// Documents a patient signs at the clinic (anamnese, image authorization,
// contracts). The PHP app renamed the `drive_*` columns to `storage_*` and
// later added the archive columns, so this is the table as production has it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("patient_agreements").await? {
        return Ok(());
    }

    tx.schema()
        .create("patient_agreements", |table| {
            table.id();
            table.foreign_id("patient_id").constrained().cascade_on_delete();
            table.string("type");
            table.json("form_data").nullable();
            table.text("signature_data").nullable();
            table.timestamp("signed_at").nullable();
            table.string("storage_path").nullable();
            table.string("storage_url").nullable();
            table.char("document_sha256").length(64).nullable();
            table.string("storage_disk").nullable();
            table.integer("version").unsigned().default(1);
            table.timestamp("superseded_at").nullable();
            table.foreign_id("superseded_by_id").nullable();
            table.timestamps();
        })
        .await
}
