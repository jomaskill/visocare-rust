use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};

use crate::models::Procedure;

/// A follow-up visit booked after a procedure.
#[model]
pub struct ProcedureReturn {
    pub id: i64,
    pub procedure_id: i64,
    pub return_date: civil::Date,
    pub notes: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub procedure: BelongsTo<Procedure>,
}

#[factory(ProcedureReturn)]
pub struct ProcedureReturnFactory;

impl ProcedureReturnFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProcedureReturn> {
        create!(ProcedureReturn {
            procedure: Procedure::factory(),
            return_date: fake.future_date(30.days()),
        })
    }
}
