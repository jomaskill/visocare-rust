use laravel::db::AnyTransaction;

// Spatie's polymorphic role pivot. Users are stored with the PHP class name
// `App\Models\User` as `model_type`, which the PHP app still reads...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_table("model_has_roles").await? {
        return Ok(());
    }

    tx.schema()
        .create("model_has_roles", |table| {
            table.foreign_id("role_id").constrained().cascade_on_delete();
            table.string("model_type");
            table.big_integer("model_id");

            table.index(["model_id", "model_type"]);
            table.primary(["role_id", "model_id", "model_type"]);
        })
        .await
}
