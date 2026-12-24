use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{PricePage, ServiceCatalogItem, User, claims_a_price};

const NO_PRICE_CLAIMS: &str = "Retire preço, gratuidade, desconto ou forma de pagamento deste texto.";

#[laravel::input]
#[validate(authenticated)]
pub struct PricePageDetails {
    #[validate(
        required.message("Explique do que o valor depende."),
        max_length(1000).message("O texto não deve ter mais de :max caracteres."),
    )]
    pub intro: String,
    #[validate(
        required.message("Explique como funciona a avaliação."),
        max_length(1000).message("O texto não deve ter mais de :max caracteres."),
    )]
    pub evaluation: String,
    #[serde(default)]
    #[validate(max_items(100))]
    pub services: Vec<i64>,
    #[serde(default)]
    pub show_prices: bool,
    #[serde(default)]
    pub published: bool,
}

#[derive(Serialize)]
struct Choice {
    id: i64,
    name: String,
    price: String,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Página “Quanto custa”").hidden_from_robots());

    let page = PricePage::of(&user).await?;
    let services: Vec<Choice> = user
        .catalog_items()
        .order_by(ServiceCatalogItem::sort_order)
        .order_by(ServiceCatalogItem::name)
        .get()
        .await?
        .into_iter()
        .map(|item| Choice {
            price: item.formatted_price(),
            id: item.id,
            name: item.name,
        })
        .collect();

    Ok(inertia::render(
        "settings/PricePage",
        props! {
            services,
            mayShowPrices => user.may_advertise_prices(),
            canPublish => user.professional_registration().is_some(),
            url => page.as_ref().filter(|page| page.published_at.is_some()).map(PricePage::url),
            page => props! {
                intro => page.as_ref().map_or(PricePage::DEFAULT_INTRO, |page| &page.intro),
                evaluation => page.as_ref().map_or(PricePage::DEFAULT_EVALUATION, |page| &page.evaluation),
                services => page.as_ref().map_or(&[][..], |page| page.services.as_slice()),
                showPrices => page.as_ref().is_some_and(|page| page.show_prices),
            },
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PricePageDetails>,
) -> laravel::Result<Redirect> {
    if input.published && user.professional_registration().is_none() {
        invalid!(published => "Preencha seu conselho e registro nas configurações antes de publicar.");
    }

    if !user.may_advertise_prices() {
        if claims_a_price(&input.intro) {
            invalid!(intro => NO_PRICE_CLAIMS);
        }

        if claims_a_price(&input.evaluation) {
            invalid!(evaluation => NO_PRICE_CLAIMS);
        }
    }

    let services: Vec<i64> = user
        .catalog_items()
        .filter(ServiceCatalogItem::id.is_in(input.services))
        .get()
        .await?
        .into_iter()
        .map(|item| item.id)
        .collect();
    let show_prices = input.show_prices && user.may_advertise_prices();
    let published_at = input.published.then(laravel::now);

    match PricePage::of(&user).await? {
        Some(mut page) => {
            update!(page {
                intro: input.intro,
                evaluation: input.evaluation,
                services: services,
                show_prices: show_prices,
                published_at: published_at,
            })
            .await?;
        }
        None => {
            create!(PricePage {
                user: &user,
                slug: PricePage::slug_for(&user),
                intro: input.intro,
                evaluation: input.evaluation,
                services: services,
                show_prices: show_prices,
                published_at: published_at,
            })
            .await?;
        }
    }

    inertia::flash(
        "toast",
        if input.published {
            "Página publicada!"
        } else {
            "Página salva, sem publicar."
        },
    )?;

    Ok(Redirect::back())
}
