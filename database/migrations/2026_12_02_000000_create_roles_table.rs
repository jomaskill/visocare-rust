use laravel::db::AnyTransaction;

// Spatie's `roles` table as the PHP app created it without teams. Subscription
// plans (`plan_free`, `plan_pro`) and the admin flag are rows here...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("roles").await? {
        return Ok(());
    }

    tx.schema()
        .create("roles", |table| {
            table.id();

            table.string("name");
            table.string("guard_name");

            table.timestamps();

            table.unique(["name", "guard_name"]);
        })
        .await
}
