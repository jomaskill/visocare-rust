use std::collections::HashSet;

use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use super::error::ToolError;
use super::patients;
use crate::http::handlers::dashboard;
use crate::models::{Appointment, Patient, User};
use crate::support::legal_time::TIMEZONE;
use crate::support::returns::ReturnProjection;
use crate::support::scheduling;

const LONGEST_PERIOD_DAYS: i32 = 31;

#[derive(Deserialize, JsonSchema)]
pub struct GetAgenda {
    /// First day, as YYYY-MM-DD. Today in the clinic's timezone when omitted.
    pub from: Option<String>,
    /// Last day, as YYYY-MM-DD, at most 31 days in all. The first day when omitted.
    pub to: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct Agenda {
    /// Today in the clinic's timezone.
    pub today: Day,
    pub timezone: &'static str,
    pub from: Day,
    pub to: Day,
    /// In order, each day's visits without a time first.
    pub visits: Vec<Visit>,
    /// Patients due back for a procedure. These are estimates, not bookings.
    pub expected_returns: Vec<ExpectedReturn>,
    /// Google Agenda events that no patient is linked to yet.
    pub unlinked_google_events: Vec<GoogleEvent>,
}

#[derive(Serialize, JsonSchema)]
pub struct Day {
    /// YYYY-MM-DD.
    pub date: String,
    pub weekday: &'static str,
}

#[derive(Serialize, JsonSchema)]
pub struct Visit {
    pub appointment_id: i64,
    pub day: Day,
    /// HH:MM, or null when the visit only holds the day.
    pub time: Option<String>,
    pub duration_minutes: i32,
    pub patient_id: i64,
    pub patient_name: String,
    pub title: String,
    /// Agendado, Confirmado, Compareceu, Faltou or Cancelado.
    pub status: &'static str,
    /// Whether the patient still has to sign the anamnese or the image
    /// authorization. get_patient_documents says which.
    pub pending_terms: bool,
}

#[derive(Serialize, JsonSchema)]
pub struct ExpectedReturn {
    pub day: Day,
    pub patient_id: i64,
    pub patient_name: String,
    pub category: &'static str,
}

#[derive(Serialize, JsonSchema)]
pub struct GoogleEvent {
    pub day: Day,
    pub time: Option<String>,
    pub duration_minutes: i32,
    pub title: String,
}

impl Agenda {
    /// How many different patients the agenda names.
    pub fn patient_count(&self) -> usize {
        let visiting = self.visits.iter().map(|visit| visit.patient_id);
        let returning = self.expected_returns.iter().map(|expected| expected.patient_id);

        visiting.chain(returning).collect::<HashSet<_>>().len()
    }
}

impl From<civil::Date> for Day {
    fn from(date: civil::Date) -> Self {
        Self {
            date: date.to_string(),
            weekday: scheduling::weekday_name(date),
        }
    }
}

pub async fn read(user: &User, period: GetAgenda) -> Result<Agenda, ToolError> {
    let today = scheduling::today()?;
    let from = period.from.as_deref().map(date).transpose()?.unwrap_or(today);
    let to = period.to.as_deref().map(date).transpose()?.unwrap_or(from);

    if to < from {
        return Err(ToolError::refused(
            "invalid_period",
            "The last day comes before the first.",
        ));
    }

    if (to - from).get_days() >= LONGEST_PERIOD_DAYS {
        return Err(ToolError::refused(
            "period_too_long",
            "Ask for at most 31 days at a time.",
        ));
    }

    let returns = ReturnProjection::in_range(user, from, to).await?;
    let events = dashboard::unlinked_slots(user, from, to).await?;
    let visits = visits(user, from, to).await?;

    Ok(Agenda {
        today: today.into(),
        timezone: TIMEZONE,
        from: from.into(),
        to: to.into(),
        visits,
        expected_returns: returns
            .into_iter()
            .map(|expected| ExpectedReturn {
                day: expected.expected_return.into(),
                patient_id: expected.patient_id,
                patient_name: expected.patient_name,
                category: expected.category.label(),
            })
            .collect(),
        unlinked_google_events: events
            .iter()
            .map(|event| {
                Ok(GoogleEvent {
                    day: event.scheduled_on.into(),
                    time: event.starts_at.map(clock).transpose()?,
                    duration_minutes: dashboard::slot_duration(event).into(),
                    title: event.display_title(),
                })
            })
            .collect::<laravel::Result<_>>()?,
    })
}

async fn visits(user: &User, from: civil::Date, to: civil::Date) -> laravel::Result<Vec<Visit>> {
    let mut appointments = Appointment::query()
        .with(Appointment::patient)
        .with(Appointment::procedure)
        .filter(Appointment::for_user(user))
        .filter(Appointment::patient.exists_where(Patient::for_user(user)))
        .filter(Appointment::scheduled_on.ge(from))
        .filter(Appointment::scheduled_on.le(to))
        .get()
        .await?;
    appointments.sort_by_key(|appointment| (appointment.scheduled_on, appointment.starts_at, appointment.id));

    let patient_ids: Vec<i64> = appointments.iter().map(|appointment| appointment.patient_id).collect();
    let with_pending_terms: HashSet<i64> = Patient::query()
        .filter(Patient::id.is_in(&patient_ids))
        .filter(Patient::with_unsigned_documents())
        .pluck(Patient::id)
        .await?
        .into_iter()
        .collect();

    appointments
        .iter()
        .map(|appointment| {
            Ok(Visit {
                appointment_id: appointment.id,
                day: appointment.scheduled_on.into(),
                time: appointment.local_time()?,
                duration_minutes: appointment.duration_minutes.into(),
                patient_id: appointment.patient_id,
                patient_name: appointment.patient.name.clone(),
                title: appointment.procedure.as_ref().map_or_else(
                    || appointment.planned_title().to_owned(),
                    |procedure| procedure.title.clone(),
                ),
                status: status(appointment),
                pending_terms: with_pending_terms.contains(&appointment.patient_id),
            })
        })
        .collect()
}

fn status(appointment: &Appointment) -> &'static str {
    match appointment.outcome {
        Some(outcome) => outcome.label(),
        None if appointment.confirmed_at.is_some() => "Confirmado",
        None => "Agendado",
    }
}

pub fn date(value: &str) -> Result<civil::Date, ToolError> {
    civil::Date::strptime("%Y-%m-%d", value)
        .map_err(|_| ToolError::refused("invalid_date", "Write each date as YYYY-MM-DD."))
}

/// A date Claude worked out, provided it falls on the weekday the
/// professional meant.
pub fn date_on(value: &str, weekday: &str) -> Result<civil::Date, ToolError> {
    let day = date(value)?;
    let stem = |name: &str| patients::folded(name.trim()).trim_end_matches("-feira").to_owned();

    if stem(weekday) == stem(scheduling::weekday_name(day)) {
        return Ok(day);
    }

    Err(ToolError::refused(
        "weekday_mismatch",
        "This date does not fall on that day of the week. Work the date out again from today's in get_agenda.",
    ))
}

pub fn clock(moment: Timestamp) -> laravel::Result<String> {
    Ok(moment.in_tz(TIMEZONE)?.strftime("%H:%M").to_string())
}
