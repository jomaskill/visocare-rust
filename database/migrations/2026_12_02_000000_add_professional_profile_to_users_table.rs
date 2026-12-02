use laravel::db::AnyTransaction;

// The council, its registration and the CPF are snapshotted onto every
// signature, and the electronic-terms columns record the professional's own
// admission of the electronic means (MP 2.200-2/2001, art. 10, § 2)...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("title").length(20).nullable();
            table.string("council").length(16).nullable();
            table.string("council_registration").length(50).nullable();
            table.string("cpf").length(14).nullable();
            table.text("signature_data").nullable();
            table.timestamp("electronic_terms_accepted_at").nullable();
            table.string("electronic_terms_version").length(20).nullable();
            table.string("electronic_terms_hash").length(64).nullable();
            table.string("electronic_terms_ip").length(45).nullable();
            table.string("electronic_terms_user_agent").length(512).nullable();
        })
        .await
}
