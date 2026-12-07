use laravel::db::AnyTransaction;

// A professional's linked Google account, keyed by Google's permanent `sub`,
// never by e-mail. `provider_email` is informational and only set when Google
// marked it verified. The unique indexes hold one professional per Google
// account and one Google account per professional.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("oauth_identities").await? {
        return Ok(());
    }

    tx.schema()
        .create("oauth_identities", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("provider").length(32);
            table.string("provider_subject");
            table.string("provider_email").nullable();
            table.timestamp("linked_at");
            table.timestamps();

            table.unique(["provider", "provider_subject"]);
            table.unique(["user_id", "provider"]);
        })
        .await
}
