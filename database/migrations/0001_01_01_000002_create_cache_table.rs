use laravel::db::AnyTransaction;

// Spelled out instead of `laravel::cache::tables!()` so existing tables can be
// skipped. Production caches in Redis: the Livewire app's `cache` table stores
// `expiration` as a unix integer where this framework stores a timestamp, so
// the two cannot share it...
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("cache").await? {
        tx.schema()
            .create("cache", |table| {
                table.string("key").primary();
                table.medium_text("value");
                table.timestamp("expiration").index();
            })
            .await?;
    }

    if !tx.schema().has_table("cache_locks").await? {
        tx.schema()
            .create("cache_locks", |table| {
                table.string("key").primary();
                table.string("owner");
                table.timestamp("expiration").index();
            })
            .await?;
    }

    Ok(())
}
