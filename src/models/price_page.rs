use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;

use crate::models::User;

/// Words that turn a text into the advertising dentists are barred from:
/// prices, free services, discounts and payment terms.
const PRICE_CLAIMS: [&str; 8] = [
    "r$",
    "gratis",
    "gratuit",
    "sem custo",
    "desconto",
    "promoc",
    "parcel",
    "reais",
];

/// "Quanto custa": the page a professional sends to whoever asks for a
/// price, which ends in a request for an evaluation.
#[model]
pub struct PricePage {
    pub id: i64,
    pub user_id: i64,
    pub slug: String,
    /// What the price depends on.
    pub intro: String,
    /// How the evaluation works.
    pub evaluation: String,
    /// Ids from the professional's catalogue.
    pub services: Json<Vec<i64>>,
    /// Honoured only while `may_advertise_prices` allows it.
    #[default]
    pub show_prices: bool,
    pub published_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl PricePage {
    pub const DEFAULT_INTRO: &str = "O valor depende da região tratada, da quantidade de produto e do resultado que você procura. Por isso ele é definido depois de uma avaliação.";

    pub const DEFAULT_EVALUATION: &str = "Na avaliação eu examino seu rosto, entendo o que incomoda você e explico as opções. Você sai com um orçamento por escrito e decide com calma.";

    pub async fn of(user: &User) -> laravel::Result<Option<Self>> {
        PricePage::query().filter(PricePage::user_id.eq(user.id)).first().await
    }

    /// `emily-souza-3f9a1c`: readable in an Instagram bio and never taken.
    pub fn slug_for(user: &User) -> String {
        let suffix: String = str::uuid().to_string().chars().take(6).collect();

        format!("{}-{suffix}", user.name.ascii().slug())
    }

    pub fn url(&self) -> String {
        laravel::url::to(&format!("/quanto-custa/{}", self.slug))
    }
}

/// Whether `text` mentions a price, a free service or payment terms.
pub fn claims_a_price(text: &str) -> bool {
    let text = text.ascii().to_lowercase();

    PRICE_CLAIMS.iter().any(|claim| text.contains(claim))
}

#[factory(PricePage)]
pub struct PricePageFactory;

impl PricePageFactory {
    /// Published, with no services picked.
    fn definition(fake: &mut Faker) -> impl IntoCreate<PricePage> {
        create!(PricePage {
            user: User::factory(),
            slug: fake.uuid().to_string(),
            intro: PricePage::DEFAULT_INTRO,
            evaluation: PricePage::DEFAULT_EVALUATION,
            services: Vec::<i64>::new(),
            published_at: laravel::now(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_claims_are_found_however_they_are_written() {
        for text in [
            "Avaliação GRATUITA",
            "a partir de R$ 900",
            "Promoção de verão",
            "em até 10x, parcelado",
            "Grátis",
        ] {
            assert!(claims_a_price(text), "{text}");
        }

        assert!(!claims_a_price(PricePage::DEFAULT_INTRO));
        assert!(!claims_a_price(PricePage::DEFAULT_EVALUATION));
    }
}
