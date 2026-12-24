use laravel::db::{Condition, Json};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};

use crate::models::{Appointment, AppointmentOutcome, Patient, ProcedureCategory};
use crate::support::legal_time::TIMEZONE;

/// A patient asking, from their result page, to come back for a category.
/// It is not a booking: the professional picks the day and time.
#[model]
pub struct ReturnRequest {
    pub id: i64,
    pub patient_id: i64,
    pub category: ProcedureCategory,
    pub expected_return: civil::Date,
    /// Empty when any day suits.
    pub preferred_days: Json<Vec<PreferredDay>>,
    pub preferred_period: PreferredPeriod,
    pub note: Option<String>,
    /// The visit that answered it. Calling that visit off, or deleting it,
    /// opens the request again.
    pub appointment_id: Option<i64>,
    pub dismissed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub patient: BelongsTo<Patient>,
    #[belongs_to]
    pub appointment: BelongsTo<Option<Appointment>>,
}

impl ReturnRequest {
    /// Still waiting on the professional.
    pub fn open() -> Condition {
        ReturnRequest::dismissed_at.is_null()
            & (ReturnRequest::appointment_id.is_null()
                | ReturnRequest::appointment.exists_where(Appointment::outcome.eq(AppointmentOutcome::Cancelado)))
    }

    /// Closes the patient's open request for `category` with a visit that
    /// came after it, however the visit was booked.
    pub async fn answer_with(appointment: &Appointment, category: ProcedureCategory) -> laravel::Result<()> {
        let waiting = ReturnRequest::query()
            .filter(ReturnRequest::patient_id.eq(appointment.patient_id))
            .filter(ReturnRequest::category.eq(category))
            .filter(ReturnRequest::open())
            .get()
            .await?;

        for mut request in waiting {
            if request.requested_on()? > Some(appointment.scheduled_on) {
                continue;
            }

            update!(request {
                appointment_id: Some(appointment.id),
            })
            .await?;
        }

        Ok(())
    }

    pub fn requested_on(&self) -> laravel::Result<Option<civil::Date>> {
        Ok(self
            .created_at
            .map(|moment| moment.in_tz(TIMEZONE))
            .transpose()?
            .map(|local| local.date()))
    }

    pub fn preference_label(&self) -> String {
        preference_label(&self.preferred_days, self.preferred_period)
    }
}

/// `Seg, Qua · Manhã`, how the dashboard sums up when a patient can come.
pub fn preference_label(days: &[PreferredDay], period: PreferredPeriod) -> String {
    let days: Vec<_> = PreferredDay::ALL
        .into_iter()
        .filter(|day| days.contains(day))
        .map(PreferredDay::label)
        .collect();
    let days = if days.is_empty() {
        "Qualquer dia".to_owned()
    } else {
        days.join(", ")
    };

    format!("{days} · {}", period.label())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum PreferredDay {
    Seg,
    Ter,
    Qua,
    Qui,
    Sex,
    Sab,
}

impl PreferredDay {
    pub const ALL: [Self; 6] = [Self::Seg, Self::Ter, Self::Qua, Self::Qui, Self::Sex, Self::Sab];

    pub fn label(self) -> &'static str {
        match self {
            Self::Seg => "Seg",
            Self::Ter => "Ter",
            Self::Qua => "Qua",
            Self::Qui => "Qui",
            Self::Sex => "Sex",
            Self::Sab => "Sáb",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum PreferredPeriod {
    Qualquer,
    Manha,
    Tarde,
    Noite,
}

impl PreferredPeriod {
    pub fn label(self) -> &'static str {
        match self {
            Self::Qualquer => "Qualquer horário",
            Self::Manha => "Manhã",
            Self::Tarde => "Tarde",
            Self::Noite => "Noite",
        }
    }
}

#[factory(ReturnRequest)]
pub struct ReturnRequestFactory;

impl ReturnRequestFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ReturnRequest> {
        create!(ReturnRequest {
            patient: Patient::factory().challengeable(),
            category: ProcedureCategory::BotulinumToxin,
            expected_return: laravel::now().in_tz(TIMEZONE).expect("known time zone").date(),
            preferred_days: vec![PreferredDay::Seg, PreferredDay::Qua],
            preferred_period: PreferredPeriod::Manha,
        })
    }
}
