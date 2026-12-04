use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

use crate::models::{
    Appointment, AppointmentOrigin, AppointmentOutcome, AppointmentVisitType, Patient, Procedure, User,
};
use crate::support::legal_time::TIMEZONE;

/// A snapshot of an appointment taken off the agenda from outside the app,
/// kept so the visit is not booked again behind the professional's back.
/// `appointment_id` outlives its row on purpose and has no foreign key.
#[model]
pub struct AppointmentRemoval {
    pub id: i64,
    pub user_id: i64,
    pub patient_id: i64,
    pub procedure_id: Option<i64>,
    pub appointment_id: i64,
    pub origin: AppointmentOrigin,
    pub visit_type: AppointmentVisitType,
    pub outcome: Option<AppointmentOutcome>,
    pub scheduled_on: civil::Date,
    pub starts_at: Option<Timestamp>,
    pub duration_minutes: i16,
    pub google_event_id: Option<String>,
    pub reason: AppointmentRemovalReason,
    pub removed_at: Timestamp,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub patient: BelongsTo<Patient>,
    #[belongs_to]
    pub procedure: BelongsTo<Option<Procedure>>,
}

impl AppointmentRemoval {
    pub fn for_user(user: &User) -> Condition {
        AppointmentRemoval::user_id.eq(user.id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AppointmentRemovalReason {
    DeletedInGoogle,
}

#[factory(AppointmentRemoval)]
pub struct AppointmentRemovalFactory;

impl AppointmentRemovalFactory {
    /// Pass `.recycle(&patient)` so the procedure belongs to the same patient.
    fn definition(fake: &mut Faker) -> impl IntoCreate<AppointmentRemoval> {
        let today = laravel::now().in_tz(TIMEZONE).expect("known time zone").date();
        let starts_at = Appointment::local_start(today, civil::time(14, 0, 0, 0)).expect("valid Brasília time");

        create!(AppointmentRemoval {
            user: User::factory(),
            patient: Patient::factory(),
            procedure: Procedure::factory(),
            appointment_id: i64::from(fake.number(1..=999_999)),
            origin: AppointmentOrigin::Scheduled,
            visit_type: AppointmentVisitType::Procedimento,
            scheduled_on: today,
            starts_at: starts_at,
            duration_minutes: 60,
            google_event_id: format!("visocare1v{}", fake.number(1..=999_999)),
            reason: AppointmentRemovalReason::DeletedInGoogle,
            removed_at: laravel::now(),
        })
    }
}
