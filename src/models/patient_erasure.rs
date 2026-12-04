use laravel::db::Json;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

/// The marker left where a patient's records used to be.
///
/// Holds no personal data: only the verification codes and document hashes
/// that were published on paper, so a code typed into `/verificar` years later
/// is told the document was destroyed after its legal retention period rather
/// than that it never existed.
#[model]
pub struct PatientErasure {
    pub id: i64,
    pub patient_id: i64,
    pub retention_ended_at: Option<Timestamp>,
    pub erased_at: Timestamp,
    pub erased_by_user_id: Option<i64>,
    pub verification_codes: Option<Json<Vec<String>>>,
    pub document_hashes: Option<Json<Vec<String>>>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl PatientErasure {
    /// Whether a printed verification code belongs to a destroyed document.
    pub async fn covers_code(code: &str) -> laravel::Result<bool> {
        PatientErasure::query()
            .filter(PatientErasure::verification_codes.json_contains(code))
            .exists()
            .await
    }
}

#[factory(PatientErasure)]
pub struct PatientErasureFactory;

impl PatientErasureFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PatientErasure> {
        create!(PatientErasure {
            patient_id: fake.number(1..=99_999),
            erased_at: laravel::now(),
        })
    }
}
