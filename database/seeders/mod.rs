mod founder;

use laravel::db::seeder;

pub use founder::founder;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    founder().await
}
