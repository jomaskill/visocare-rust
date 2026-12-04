use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;
use crate::support::money::brl;

/// A service the professional charges for, with its default price, used to
/// fill in treatment plans and orçamentos.
#[model]
pub struct ServiceCatalogItem {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    /// Lowercase and singular: the screen reads it after "por".
    #[default]
    pub unit: String,
    /// In cents.
    #[default]
    pub default_price: i32,
    #[default]
    pub sort_order: i16,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

/// The catalogue a professional starts with, so their first orçamento is not
/// a blank page: the procedure categories other than "Outro", written out so
/// a category added later for the timeline does not rewrite price lists.
///
/// Three names differ from the category labels on purpose: the consent
/// documents say "Bioestimulador de Colágeno", and a billable service is a
/// "Peeling Químico" or a "Tratamento de Melasma", not a technique or a
/// condition.
pub const DEFAULT_CATALOG: [(&str, &str); 12] = [
    ("Toxina Botulínica", "região"),
    ("Preenchimento Labial", "ml"),
    ("Preenchimento Facial", "ml"),
    ("Bioestimulador de Colágeno", "frasco"),
    ("Skinbooster", "sessão"),
    ("Fio de PDO Liso", "fio"),
    ("Fio de PDO Farpado", "fio"),
    ("Microagulhamento", "sessão"),
    ("Peeling Químico", "sessão"),
    ("Laser / Energia", "sessão"),
    ("Tratamento de Melasma", "sessão"),
    ("Lipo Enzimática", "sessão"),
];

impl ServiceCatalogItem {
    pub fn formatted_price(&self) -> String {
        brl(self.default_price)
    }

    /// Gives the professional the default catalogue, and only ever on an
    /// empty one, so registering twice or rerunning the backfill never
    /// touches a catalogue they already shaped. Returns how many items were
    /// created.
    ///
    /// Every price is zero: orçamentos and contratos are signed financial
    /// documents, and an invented reference price must not reach one.
    pub async fn seed_defaults_for(user: &User) -> laravel::Result<usize> {
        if user.catalog_items().exists().await? {
            return Ok(0);
        }

        let items = DEFAULT_CATALOG.iter().zip(1..).map(|(&(name, unit), position)| {
            ServiceCatalogItem::create()
                .user(user)
                .name(name)
                .unit(unit)
                .default_price(0)
                .sort_order(position)
        });

        Ok(user.catalog_items().create_many(items).await?.len())
    }
}

#[factory(ServiceCatalogItem)]
pub struct ServiceCatalogItemFactory;

impl ServiceCatalogItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ServiceCatalogItem> {
        create!(ServiceCatalogItem {
            user: User::factory(),
            name: fake.pick(&DEFAULT_CATALOG).0,
            unit: "sessão",
        })
    }
}
