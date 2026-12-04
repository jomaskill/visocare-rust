use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Patient;

/// One entry in the log of times the clinic reached out to a patient.
#[model]
pub struct PatientContact {
    pub id: i64,
    pub patient_id: i64,
    pub body: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub patient: BelongsTo<Patient>,
}

#[factory(PatientContact)]
pub struct PatientContactFactory;

impl PatientContactFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PatientContact> {
        create!(PatientContact {
            patient: Patient::factory(),
            body: fake.sentence(),
        })
    }
}
