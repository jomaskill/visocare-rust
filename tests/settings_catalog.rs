use app::models::{ServiceCatalogItem, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_professional_sees_their_catalogue_in_order(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(ServiceCatalogItem {
        user: &user,
        name: "Skinbooster",
        unit: "sessão",
        sort_order: 2
    })
    .await?;
    create!(ServiceCatalogItem {
        user: &user,
        name: "Toxina Botulínica",
        unit: "região",
        default_price: 150_000,
        sort_order: 1,
    })
    .await?;
    ServiceCatalogItem::factory().create().await?;

    app.get("/settings/catalog")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("settings/Catalog")
        .has_count("items", 2)
        .equals("items.0.name", "Toxina Botulínica")
        .equals("items.0.unit", "região")
        .equals("items.0.price", "R$ 1.500,00")
        .equals("items.0.priceInput", "1.500,00")
        .equals("items.1.name", "Skinbooster");

    Ok(())
}

#[laravel::test]
async fn a_service_is_added_with_its_price_in_cents(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/catalog")
        .acting_as(&user)
        .from("/settings/catalog")
        .form([("name", "Preenchimento Labial"), ("unit", "ml"), ("price", "1.200,50")])
        .await
        .assert_redirect_to("/settings/catalog");

    let items = user.catalog_items().get().await?;

    assert_eq!(items.len(), 1);
    assert_eq!(
        (items[0].name.as_str(), items[0].unit.as_str(), items[0].default_price),
        ("Preenchimento Labial", "ml", 120_050)
    );

    Ok(())
}

#[laravel::test]
async fn every_field_is_checked(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/catalog")
        .acting_as(&user)
        .form([("name", ""), ("unit", ""), ("price", "")])
        .await
        .assert_invalid(&["name", "unit", "price"]);

    app.post("/settings/catalog")
        .acting_as(&user)
        .form([("name", "Laser"), ("unit", "sessão"), ("price", "abc")])
        .await
        .assert_invalid(&["price"]);

    assert_eq!(ServiceCatalogItem::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_service_is_edited_and_removed(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let item = create!(ServiceCatalogItem {
        user: &user,
        name: "Peeling",
        unit: "sessão"
    })
    .await?;

    app.put(format!("/settings/catalog/{}", item.id))
        .acting_as(&user)
        .form([("name", "Peeling Químico"), ("unit", "sessão"), ("price", "350.00")])
        .await
        .assert_redirect();

    let edited = ServiceCatalogItem::find_or_fail(item.id).await?;

    assert_eq!(
        (edited.name.as_str(), edited.default_price),
        ("Peeling Químico", 35_000)
    );

    app.delete(format!("/settings/catalog/{}", item.id))
        .acting_as(&user)
        .await
        .assert_redirect();

    assert_eq!(ServiceCatalogItem::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn someone_elses_services_are_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let theirs = ServiceCatalogItem::factory().create().await?;

    app.put(format!("/settings/catalog/{}", theirs.id))
        .acting_as(&user)
        .form([("name", "Meu"), ("unit", "sessão"), ("price", "10,00")])
        .await
        .assert_not_found();

    app.delete(format!("/settings/catalog/{}", theirs.id))
        .acting_as(&user)
        .await
        .assert_not_found();

    assert_eq!(ServiceCatalogItem::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) {
    app.get("/settings/catalog").await.assert_redirect_to("/login");
}
