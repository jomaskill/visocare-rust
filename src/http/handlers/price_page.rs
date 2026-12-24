use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::waitlist;
use crate::models::{PricePage, ServiceCatalogItem, claims_a_price};

pub mod evaluation_requests;

#[derive(Serialize)]
struct Service {
    id: i64,
    name: String,
    /// `R$ 900,00 por região`, for whoever may advertise it.
    price: Option<String>,
}

async fn published(slug: &str) -> laravel::Result<PricePage> {
    PricePage::query()
        .with(PricePage::user)
        .filter(PricePage::slug.eq(slug))
        .filter(PricePage::published_at.is_not_null())
        .first_or_fail()
        .await
}

/// The services the page offers, minus any deleted from the catalogue since.
async fn offered(page: &PricePage) -> laravel::Result<Vec<ServiceCatalogItem>> {
    page.user
        .catalog_items()
        .filter(ServiceCatalogItem::id.is_in(page.services.to_vec()))
        .order_by(ServiceCatalogItem::sort_order)
        .order_by(ServiceCatalogItem::name)
        .get()
        .await
}

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Page> {
    let page = published(&slug).await?;
    let professional = &page.user;
    let may_advertise = professional.may_advertise_prices();

    head::merge(
        Head::new()
            .title(format!("Quanto custa — {}", professional.name))
            .hidden_from_robots(),
    );

    let services: Vec<Service> = offered(&page)
        .await?
        .into_iter()
        .map(|item| Service {
            price: (page.show_prices && may_advertise && item.default_price > 0)
                .then(|| format!("{} por {}", item.formatted_price(), item.unit)),
            id: item.id,
            name: item.name,
        })
        .collect();

    // The council may have changed since the texts were saved.
    let allowed = |text: &str| (may_advertise || !claims_a_price(text)).then(|| text.to_owned());

    Ok(inertia::render(
        "price-pages/Show",
        props! {
            slug,
            professional => props! {
                name => &professional.name,
                registration => professional.professional_registration(),
            },
            intro => allowed(&page.intro),
            evaluation => allowed(&page.evaluation),
            services,
            formToken => waitlist::form_token()?,
        },
    ))
}
