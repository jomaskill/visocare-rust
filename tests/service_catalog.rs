use app::models::{DEFAULT_CATALOG, ServiceCatalogItem, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn catalog_of(user: &User) -> laravel::Result<Vec<ServiceCatalogItem>> {
    user.catalog_items()
        .order_by(ServiceCatalogItem::sort_order)
        .order_by(ServiceCatalogItem::name)
        .get()
        .await
}

#[laravel::test]
async fn a_professional_gets_the_default_catalogue_in_order_at_no_price(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assert_eq!(
        ServiceCatalogItem::seed_defaults_for(&user).await?,
        DEFAULT_CATALOG.len()
    );

    let items = catalog_of(&user).await?;
    let lines: Vec<_> = items
        .iter()
        .map(|item| (item.name.as_str(), item.unit.as_str()))
        .collect();

    assert_eq!(lines, DEFAULT_CATALOG);
    assert_eq!(
        items.iter().map(|item| item.sort_order).collect::<Vec<_>>(),
        (1..=12).collect::<Vec<i16>>()
    );
    assert!(items.iter().all(|item| item.default_price == 0));
    assert_eq!(items[0].formatted_price(), "R$ 0,00");

    Ok(())
}

#[test]
fn the_default_list_is_the_core_set_without_a_catch_all() {
    let names: Vec<_> = DEFAULT_CATALOG.iter().map(|(name, _)| *name).collect();

    assert!(names.contains(&"Toxina Botulínica"));
    assert!(names.contains(&"Bioestimulador de Colágeno"));
    assert!(names.contains(&"Peeling Químico"));
    assert!(!names.contains(&"Outro"));

    let mut unique = names.clone();
    unique.sort();
    unique.dedup();

    assert_eq!(unique.len(), names.len());
}

#[laravel::test]
async fn an_existing_catalogue_is_never_touched(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(ServiceCatalogItem {
        user: &user,
        name: "Protocolo autoral",
        unit: "sessão",
        default_price: 45_000,
    })
    .await?;

    assert_eq!(ServiceCatalogItem::seed_defaults_for(&user).await?, 0);
    assert_eq!(user.catalog_items().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn seeding_twice_or_for_someone_else_stays_with_its_owner(_app: Application) -> laravel::Result<()> {
    let first = User::factory().create().await?;
    let second = User::factory().create().await?;

    ServiceCatalogItem::seed_defaults_for(&first).await?;
    ServiceCatalogItem::seed_defaults_for(&first).await?;

    assert_eq!(first.catalog_items().count().await?, DEFAULT_CATALOG.len() as u64);
    assert_eq!(second.catalog_items().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_backfill_seeds_empty_catalogues_and_keeps_the_rest(app: Application) -> laravel::Result<()> {
    let empty = User::factory().create().await?;
    let shaped = User::factory().create().await?;
    create!(ServiceCatalogItem {
        user: &shaped,
        name: "Protocolo autoral da clínica",
        unit: "aplicação",
        default_price: 45_000,
    })
    .await?;

    app.command("catalog:seed-defaults")
        .await
        .assert_successful()
        .assert_output_contains(&empty.email)
        .assert_output_missing(&shaped.email)
        .assert_error_output_contains(
            "1 profissional(is) receberam o catálogo padrão, 1 com catálogo próprio mantidos.",
        );

    assert_eq!(empty.catalog_items().count().await?, DEFAULT_CATALOG.len() as u64);

    let kept = catalog_of(&shaped).await?;

    assert_eq!(kept.len(), 1);
    assert_eq!(
        (kept[0].name.as_str(), kept[0].unit.as_str(), kept[0].default_price),
        ("Protocolo autoral da clínica", "aplicação", 45_000)
    );

    app.command("catalog:seed-defaults")
        .await
        .assert_successful()
        .assert_error_output_contains(
            "0 profissional(is) receberam o catálogo padrão, 2 com catálogo próprio mantidos.",
        );

    assert_eq!(
        ServiceCatalogItem::query().count().await?,
        DEFAULT_CATALOG.len() as u64 + 1
    );

    Ok(())
}

#[laravel::test]
async fn the_dry_run_writes_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.command("catalog:seed-defaults --dry-run")
        .await
        .assert_successful()
        .assert_output_contains(&user.email)
        .assert_error_output_contains("1 profissional(is) receberiam o catálogo padrão");

    assert_eq!(ServiceCatalogItem::query().count().await?, 0);

    Ok(())
}
