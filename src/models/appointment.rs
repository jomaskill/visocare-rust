use std::ops::RangeInclusive;

use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp, civil};
use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::{Patient, Procedure, ProcedureCategory, User};
use crate::support::legal_time::TIMEZONE;

/// A visit on the professional's agenda. `starts_at` is optional: an untimed
/// appointment only holds the day.
#[model]
pub struct Appointment {
    pub id: i64,
    pub user_id: i64,
    pub patient_id: i64,
    pub scheduled_on: civil::Date,
    pub starts_at: Option<Timestamp>,
    #[default]
    pub duration_minutes: i16,
    pub visit_type: AppointmentVisitType,
    pub category: Option<ProcedureCategory>,
    pub confirmed_at: Option<Timestamp>,
    pub outcome: Option<AppointmentOutcome>,
    pub outcome_at: Option<Timestamp>,
    pub whatsapp_opened_at: Option<Timestamp>,
    pub origin: AppointmentOrigin,
    /// The procedure performed at this visit, at most one per appointment.
    pub procedure_id: Option<i64>,
    pub rescheduled_at: Option<Timestamp>,
    pub previous_scheduled_on: Option<civil::Date>,
    pub previous_starts_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub google_calendar_id: Option<String>,
    pub google_event_id: Option<String>,
    pub google_etag: Option<String>,
    pub google_synced_at: Option<Timestamp>,
    pub google_synced_scheduled_on: Option<civil::Date>,
    pub google_synced_starts_at: Option<Timestamp>,
    pub google_synced_duration_minutes: Option<i16>,
    pub google_sync_pending_at: Option<Timestamp>,
    pub google_time_changed_at: Option<Timestamp>,
    pub google_needs_review_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub patient: BelongsTo<Patient>,
    #[belongs_to]
    pub procedure: BelongsTo<Option<Procedure>>,
}

impl Appointment {
    /// How long a visit may last, in minutes.
    pub const DURATIONS: RangeInclusive<i16> = 5..=720;

    pub fn for_user(user: &User) -> Condition {
        Appointment::user_id.eq(user.id)
    }

    /// Still ahead of the professional: on or after `today` and not called
    /// off. A no-show or attended visit later today still counts.
    pub fn upcoming(today: civil::Date) -> Condition {
        Appointment::scheduled_on.ge(today)
            & (Appointment::outcome.is_null() | Appointment::outcome.ne(AppointmentOutcome::Cancelado))
    }

    /// The instant a visit booked for `time` on `date` begins on the
    /// professional's wall clock, which is always Brasília time.
    pub fn local_start(date: civil::Date, time: civil::Time) -> laravel::Result<Timestamp> {
        Ok(date.to_datetime(time).in_tz(TIMEZONE)?.timestamp())
    }

    pub fn is_untimed(&self) -> bool {
        self.starts_at.is_none()
    }

    pub fn is_cancelled(&self) -> bool {
        self.outcome == Some(AppointmentOutcome::Cancelado)
    }

    /// What the agenda calls the visit before a procedure is linked to it.
    pub fn planned_title(&self) -> &'static str {
        self.category
            .map_or_else(|| self.visit_type.label(), ProcedureCategory::label)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "lowercase")]
pub enum AppointmentVisitType {
    Procedimento,
    Avaliacao,
    Retorno,
}

impl AppointmentVisitType {
    pub const ALL: [Self; 3] = [Self::Procedimento, Self::Avaliacao, Self::Retorno];

    pub fn label(self) -> &'static str {
        match self {
            Self::Procedimento => "Procedimento",
            Self::Avaliacao => "Avaliação",
            Self::Retorno => "Retorno",
        }
    }
}

/// What happened at the visit, once the professional records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum AppointmentOutcome {
    Compareceu,
    Faltou,
    Cancelado,
}

impl AppointmentOutcome {
    pub const ALL: [Self; 3] = [Self::Compareceu, Self::Faltou, Self::Cancelado];

    pub fn label(self) -> &'static str {
        match self {
            Self::Compareceu => "Compareceu",
            Self::Faltou => "Faltou",
            Self::Cancelado => "Cancelado",
        }
    }
}

/// How the appointment came to be on the agenda.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AppointmentOrigin {
    Scheduled,
    Backfill,
    AutoFromProcedure,
    LinkedFromGoogle,
}

#[factory(Appointment)]
pub struct AppointmentFactory;

impl AppointmentFactory {
    /// Today at 14:00 in Brasília. Pass `.recycle(&user)` so the appointment
    /// and its patient share a professional.
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Appointment> {
        let today = laravel::now().in_tz(TIMEZONE).expect("known time zone").date();

        create!(Appointment {
            user: User::factory(),
            patient: Patient::factory(),
            scheduled_on: today,
            starts_at: start(today, Some(civil::time(14, 0, 0, 0))),
            duration_minutes: 60,
            visit_type: AppointmentVisitType::Procedimento,
            origin: AppointmentOrigin::Scheduled,
        })
    }

    pub fn untimed(self) -> Self {
        self.state(|appointment, _| appointment.starts_at(None::<Timestamp>))
    }

    pub fn on(self, date: civil::Date, time: Option<civil::Time>) -> Self {
        self.state(move |appointment, _| appointment.scheduled_on(date).starts_at(start(date, time)))
    }

    pub fn cancelled(self) -> Self {
        self.state(|appointment, _| {
            appointment
                .outcome(AppointmentOutcome::Cancelado)
                .outcome_at(laravel::now())
        })
    }
}

fn start(date: civil::Date, time: Option<civil::Time>) -> Option<Timestamp> {
    time.map(|time| Appointment::local_start(date, time).expect("valid Brasília time"))
}

/// Booking-time helpers shared by the appointment form and the agenda.
impl Appointment {
    /// `14:30`, the visit's start on the Brasília wall clock.
    pub fn local_time(&self) -> laravel::Result<Option<String>> {
        let Some(start) = self.starts_at else {
            return Ok(None);
        };

        Ok(Some(start.in_tz(TIMEZONE)?.strftime("%H:%M").to_string()))
    }

    /// The earliest of the professional's timed visits on `date` that shares
    /// part of `start..start + duration_minutes`. A cancelled visit frees its
    /// slot, and one that only touches the new visit's edge does not clash.
    pub async fn first_overlapping(
        user: &User,
        date: civil::Date,
        start: Timestamp,
        duration_minutes: i64,
        ignoring: Option<i64>,
    ) -> laravel::Result<Option<Appointment>> {
        let end = start + SignedDuration::from_mins(duration_minutes);

        let mut clashing: Vec<_> = Appointment::query()
            .with(Appointment::patient)
            .filter(Appointment::for_user(user))
            .filter(Appointment::patient.exists_where(Patient::for_user(user)))
            .filter(Appointment::scheduled_on.eq(date))
            .filter(Appointment::starts_at.is_not_null())
            .filter(Appointment::outcome.is_null() | Appointment::outcome.ne(AppointmentOutcome::Cancelado))
            .filter(ignoring.map(|id| Appointment::id.ne(id)))
            .get()
            .await?
            .into_iter()
            .filter(|existing| {
                existing.starts_at.is_some_and(|existing_start| {
                    let existing_end = existing_start + SignedDuration::from_mins(i64::from(existing.duration_minutes));

                    existing_start < end && start < existing_end
                })
            })
            .collect();

        clashing.sort_by_key(|existing| existing.starts_at);

        Ok(clashing.into_iter().next())
    }
}
