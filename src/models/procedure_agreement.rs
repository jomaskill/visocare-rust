use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Procedure;

/// The consent term the patient signs for one procedure.
#[model]
pub struct ProcedureAgreement {
    pub id: i64,
    pub procedure_id: i64,
    pub signature_data: Option<String>,
    pub signed_at: Option<Timestamp>,
    pub storage_path: Option<String>,
    pub storage_url: Option<String>,
    pub document_sha256: Option<String>,
    pub storage_disk: Option<String>,
    #[default]
    pub version: i32,
    pub superseded_at: Option<Timestamp>,
    pub superseded_by_id: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub procedure: BelongsTo<Procedure>,
}

#[factory(ProcedureAgreement)]
pub struct ProcedureAgreementFactory;

impl ProcedureAgreementFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ProcedureAgreement> {
        create!(ProcedureAgreement {
            procedure: Procedure::factory(),
        })
    }
}
