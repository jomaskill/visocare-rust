use laravel::db::AnyTransaction;

// The consent columns are LGPD evidence, not incidental logging: art. 8, § 2
// puts the burden of proving a lawful consent on the controller, so the moment
// of consent, the wording version shown, and the request context are captured
// once and never rewritten...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("leads", |table| {
            table.id();
            table.string("name").length(120);
            table.string("whatsapp").length(15).unique();
            table.string("email").length(190).unique();
            table.string("profession").length(20);
            table.boolean("interested_in_nudges").default(false);
            table.string("status").length(20).default("novo");
            table.timestamp("consent_accepted_at");
            table.string("consent_version").length(20);
            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(512).nullable();
            table.timestamps();

            table.index(["status", "created_at"]);
        })
        .await
}
