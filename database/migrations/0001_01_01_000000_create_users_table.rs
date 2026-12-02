use laravel::db::AnyTransaction;

// This application is a port, and production is the Livewire app's database,
// where `users` already carries every column below. So the table is created
// only when it is missing: a no-op in production, and a faithful copy of the
// production shape for databases built from scratch.
//
// Columns this application does not read yet (the two-factor trio, `slug`,
// `disabled_at`, `beta_tester_at`, `google_auto_link_blocked_at`,
// `app_tour_completed_at`) are created all the same, so a local database
// answers queries the way production does as each surface is ported...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("users").await? {
        return Ok(());
    }

    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("slug").nullable().unique();
            table.string("title").length(20).nullable();
            table.string("email").unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.text("two_factor_secret").nullable();
            table.text("two_factor_recovery_codes").nullable();
            table.timestamp("two_factor_confirmed_at").nullable();
            table.remember_token();

            // The professional identity snapshotted onto every signature.
            table.string("cpf").length(14).nullable();
            table.string("council").length(16).nullable();
            table.string("council_registration").length(50).nullable();
            table.text("signature_data").nullable();

            table.timestamp("disabled_at").nullable();
            table.timestamp("beta_tester_at").nullable();
            table.timestamp("google_auto_link_blocked_at").nullable();
            table.timestamp("app_tour_completed_at").nullable();

            // The professional's admission of the electronic means
            // (MP 2.200-2/2001, art. 10, § 2), kept with the wording it named.
            table.timestamp("electronic_terms_accepted_at").nullable();
            table.string("electronic_terms_version").nullable();
            table.char("electronic_terms_hash").length(64).nullable();
            table.string("electronic_terms_ip").length(45).nullable();
            table.string("electronic_terms_user_agent").length(512).nullable();

            table.timestamps();
        })
        .await
}
