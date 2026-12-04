use laravel::db::AnyTransaction;

// The consent term signed for one procedure. Like `patient_agreements`, its
// `drive_*` columns were renamed to `storage_*` and the archive columns added
// later in the PHP app.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("procedure_agreements").await? {
        return Ok(());
    }

    tx.schema()
        .create("procedure_agreements", |table| {
            table.id();
            table.foreign_id("procedure_id").constrained().cascade_on_delete();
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
