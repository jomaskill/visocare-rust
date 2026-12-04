use laravel::db::AnyTransaction;

// A signature applied to a document that is not finished yet, such as the
// professional's on a prepaid contract the patient signs days later. The
// evidence is captured when the signature is applied and copied onto the
// append-only `signature_events` row once the document is finalised.
// `content_sha256` freezes the figures that were signed.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("pending_signatures").await? {
        return Ok(());
    }

    tx.schema()
        .create("pending_signatures", |table| {
            table.id();
            table.ulid("ulid").unique();

            table.morphs("signable");
            table.foreign_id("user_id").constrained().cascade_on_delete();

            table.string("signer_role");
            table.string("signer_name");
            table.string("signer_cpf").length(14).nullable();
            table.string("signer_council").length(16).nullable();
            table.string("signer_registry").nullable();

            table.text("signature_data");
            table.char("signature_image_sha256").length(64);
            table.char("content_sha256").length(64);

            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(512).nullable();

            table.string("accepted_terms_key").nullable();
            table.string("accepted_terms_version").nullable();
            table.char("accepted_terms_hash").length(64).nullable();
            table.text("accepted_terms_text").nullable();

            table.timestamp("standing_terms_accepted_at").nullable();
            table.string("standing_terms_version").nullable();

            table.timestamp("applied_at");
            table.timestamp("consumed_at").nullable();
            table
                .foreign_id("signature_event_id")
                .nullable()
                .constrained()
                .null_on_delete();

            table.timestamps();

            table.index(["signable_type", "signable_id", "user_id"]);
        })
        .await
}
