use laravel::db::AnyTransaction;

// The evidence trail behind every electronic signature, one row per signature
// event: a contract signed by the patient and countersigned by the
// professional is two rows sharing one `document_sha256`. Rows are
// append-only (the model refuses updates and deletes), and the patient key
// restricts deletes so evidence never cascades away with a patient.
//
// `link_issuance_id` points at `signing_link_issuances`, whose own
// `signature_event_id` points back here. Production declares that constraint
// once both tables exist; a create-only migration cannot, so the column is
// created here without it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("signature_events").await? {
        return Ok(());
    }

    tx.schema()
        .create("signature_events", |table| {
            table.id();
            table.ulid("ulid").unique();
            table.string("verification_code").length(12).unique();

            table.morphs("signable");

            table
                .foreign_id("patient_id")
                .nullable()
                .constrained()
                .restrict_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table
                .foreign_id("operator_user_id")
                .nullable()
                .references("users")
                .null_on_delete();

            table.string("signer_role");
            table.string("signer_name");
            table.string("signer_cpf").length(14).nullable();
            table.date("signer_birth_date").nullable();
            table.string("signer_council").length(16).nullable();
            table.string("signer_registry").nullable();
            table.string("represented_name").nullable();
            table.string("represented_cpf").length(14).nullable();
            table.date("represented_birth_date").nullable();
            table.string("guardian_relationship").nullable();

            table.string("document_type");
            table.string("document_subtype").nullable();
            table.string("document_version");
            table.char("document_sha256").length(64);
            table.integer("document_byte_size").unsigned();
            table.string("storage_disk");
            table.string("storage_path");
            table.char("signature_image_sha256").length(64).nullable();
            table.char("signed_content_sha256").length(64).nullable();

            table.string("signing_channel");
            table.string("link_fingerprint").length(64).nullable();
            table.timestamp("link_expires_at").nullable();
            table.foreign_id("link_issuance_id").nullable();

            table.string("identity_challenge");
            table.json("identity_challenge_fields").nullable();
            table.tiny_integer("identity_challenge_attempts").unsigned().default(0);
            table
                .foreign_id("identity_attested_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("identity_document_type").nullable();

            table.string("accepted_terms_key").nullable();
            table.string("accepted_terms_version").nullable();
            table.char("accepted_terms_hash").length(64).nullable();
            table.text("accepted_terms_text").nullable();
            table.timestamp("signer_standing_terms_accepted_at").nullable();
            table.string("signer_standing_terms_version").nullable();

            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(512).nullable();

            table.string("provenance").default("live");
            table
                .foreign_id("supersedes_id")
                .nullable()
                .references("signature_events")
                .null_on_delete();

            table.timestamp("signed_at");
            table.timestamps();

            table.index(["patient_id", "signed_at"]);
            table.index("document_sha256");
        })
        .await
}
