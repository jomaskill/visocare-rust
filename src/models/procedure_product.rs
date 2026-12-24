use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Timestamp, civil};

use crate::models::Procedure;

/// A product used in a procedure, one row per region, with what is needed to
/// trace it later: its lot and how much was used.
#[model]
pub struct ProcedureProduct {
    pub id: i64,
    pub procedure_id: i64,
    pub name: String,
    pub manufacturer: Option<String>,
    /// Always as `normalized_lot` writes it, so a search finds it however
    /// the label was typed.
    pub lot: String,
    pub expires_on: Option<civil::Date>,
    /// As the professional writes it: `20 U`, `1 ml`.
    pub amount: String,
    pub region: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub procedure: BelongsTo<Procedure>,
}

/// `c1234 ab` and `C1234AB` are the same lot.
pub fn normalized_lot(lot: &str) -> String {
    lot.split_whitespace().collect::<String>().to_uppercase()
}

#[factory(ProcedureProduct)]
pub struct ProcedureProductFactory;

impl ProcedureProductFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ProcedureProduct> {
        create!(ProcedureProduct {
            procedure: Procedure::factory(),
            name: "Toxina botulínica tipo A",
            lot: "C1234AB",
            amount: "20 U",
        })
    }
}
