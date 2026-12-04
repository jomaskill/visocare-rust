use laravel::console::{Console, command};

use crate::models::{ServiceCatalogItem, User};

/// Seed the default service catalogue for professionals who have none.
///
/// The skip rule lives in `ServiceCatalogItem::seed_defaults_for` alone, so
/// rerunning this is a no-op without a second copy of it here. Disabled
/// accounts are seeded too: the list holds nothing sensitive and leaves the
/// account ready if it comes back.
#[command("catalog:seed-defaults")]
pub async fn seed_default_catalogs(
    /// Report what would be seeded without writing.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let candidates = User::query().doesnt_have(User::catalog_items).get().await?;
    let kept = User::query().has(User::catalog_items).count().await?;

    for user in &candidates {
        console.line(format!("{} <{}>", user.name, user.email));

        if !dry_run {
            ServiceCatalogItem::seed_defaults_for(user).await?;
        }
    }

    let seeded = candidates.len();

    console.new_line();
    console.info(if dry_run {
        format!("{seeded} profissional(is) receberiam o catálogo padrão, {kept} com catálogo próprio seriam mantidos.")
    } else {
        format!("{seeded} profissional(is) receberam o catálogo padrão, {kept} com catálogo próprio mantidos.")
    });

    Ok(())
}
