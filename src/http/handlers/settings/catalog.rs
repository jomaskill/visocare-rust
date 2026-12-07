use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{ServiceCatalogItem, User};
use crate::support::money;

use super::return_intervals;

/// A catalogue line, both when adding one and when editing it.
#[laravel::input]
#[validate(authenticated)]
pub struct ServiceDetails {
    #[validate(required.message("Informe o nome do serviço."), max_length(255).message("O campo nome não deve conter mais de :max caracteres."))]
    pub name: String,
    #[validate(required.message("Informe a unidade."), max_length(50).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub unit: String,
    #[validate(required.message("Informe o preço padrão."), max_length(20).message("O campo preço não deve conter mais de :max caracteres."))]
    pub price: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CatalogRow {
    id: i64,
    name: String,
    unit: String,
    price: String,
    price_input: String,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Catálogo de Serviços").hidden_from_robots());

    let items: Vec<_> = user
        .catalog_items()
        .order_by(ServiceCatalogItem::sort_order)
        .order_by(ServiceCatalogItem::name)
        .get()
        .await?
        .into_iter()
        .map(|item| CatalogRow {
            price: item.formatted_price(),
            price_input: money::input_from(item.default_price),
            id: item.id,
            name: item.name,
            unit: item.unit,
        })
        .collect();

    let intervals = return_intervals::fields_for(&user).await?;

    Ok(inertia::render("settings/Catalog", props! { items, intervals }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<ServiceDetails>,
) -> laravel::Result<Redirect> {
    let price = price_of(&input)?;

    create!(user.catalog_items() {
        name: input.name,
        unit: input.unit,
        default_price: price,
    })
    .await?;

    inertia::flash("toast", "Serviço adicionado.")?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut service_catalog_item: ServiceCatalogItem,
    Valid(input): Valid<ServiceDetails>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(service_catalog_item.user_id == user.id, 404)?;

    let price = price_of(&input)?;

    update!(service_catalog_item {
        name: input.name,
        unit: input.unit,
        default_price: price,
    })
    .await?;

    inertia::flash("toast", "Serviço atualizado.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    service_catalog_item: ServiceCatalogItem,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(service_catalog_item.user_id == user.id, 404)?;

    service_catalog_item.delete().await?;

    inertia::flash("toast", "Serviço removido.")?;

    Ok(Redirect::back())
}

fn price_of(input: &ServiceDetails) -> laravel::Result<i32> {
    let Some(cents) = money::cents_from(&input.price) else {
        invalid!(price => "Informe um preço válido, como 1.500,00.");
    };

    Ok(cents)
}
