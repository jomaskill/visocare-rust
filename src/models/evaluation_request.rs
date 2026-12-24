use laravel::db::{Condition, Json};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Patient, PreferredDay, PreferredPeriod, User};

/// Someone asked for an evaluation on a professional's "Quanto custa" page.
#[model]
pub struct EvaluationRequest {
    pub id: i64,
    pub user_id: i64,
    /// Set once the professional registers them.
    pub patient_id: Option<i64>,
    pub name: String,
    /// DDD and number, digits only.
    pub phone: String,
    /// The services' names as they were when asked for.
    pub services: Json<Vec<String>>,
    pub preferred_days: Json<Vec<PreferredDay>>,
    pub preferred_period: PreferredPeriod,
    pub note: Option<String>,
    pub consent_accepted_at: Timestamp,
    pub dismissed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub patient: BelongsTo<Option<Patient>>,
}

impl EvaluationRequest {
    pub fn waiting_for(user_id: i64) -> Condition {
        EvaluationRequest::user_id.eq(user_id)
            & EvaluationRequest::patient_id.is_null()
            & EvaluationRequest::dismissed_at.is_null()
    }
}

#[factory(EvaluationRequest)]
pub struct EvaluationRequestFactory;

impl EvaluationRequestFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<EvaluationRequest> {
        create!(EvaluationRequest {
            user: User::factory(),
            name: fake.name(),
            phone: "31999998888",
            services: vec!["Toxina Botulínica".to_owned()],
            preferred_days: vec![PreferredDay::Sex],
            preferred_period: PreferredPeriod::Tarde,
            consent_accepted_at: laravel::now(),
        })
    }
}
