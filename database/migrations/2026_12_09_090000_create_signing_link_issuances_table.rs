use laravel::db::AnyTransaction;

// Where a signing link came from: who issued it, for which document, and how
// it reached the patient. `link_fingerprint` is the SHA-256 of the signed
// URL's `signature` parameter, the value the public signing page captures,
// which ties an issuance to the signature that came back through it. The
// recipient's number is kept masked and hashed, never in full.
//
// Production also declares `signature_events.link_issuance_id` as a foreign
// key to this table; that is an alter on a table this app does not own, so
// it stays out of here.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("signing_link_issuances").await? {
        return Ok(());
    }

    tx.schema()
        .create("signing_link_issuances", |table| {
            table.id();
            table.ulid("ulid").unique();

            table
                .foreign_id("issued_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.foreign_id("patient_id").nullable().constrained().null_on_delete();

            table.string("document_type");
            table.big_integer("model_id").unsigned();

            table.char("link_fingerprint").length(64).unique();
            table.timestamp("expires_at");

            table.string("delivery_channel").nullable();
            table.string("recipient_phone_masked").nullable();
            table.char("recipient_phone_sha256").length(64).nullable();
            table.timestamp("delivered_at").nullable();

            table.timestamp("first_opened_at").nullable();
            table.timestamp("consumed_at").nullable();
            table
                .foreign_id("signature_event_id")
                .nullable()
                .constrained()
                .null_on_delete();

            table.timestamp("revoked_at").nullable();
            table
                .foreign_id("revoked_by_user_id")
                .nullable()
                .references("users")
                .null_on_delete();

            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(512).nullable();

            table.timestamps();

            table.index(["document_type", "model_id"]);
        })
        .await
}
