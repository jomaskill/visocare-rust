use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use laravel::validation::invalid;

use crate::models::{Appointment, Patient, User};
use crate::support::scheduling::{self, CalendarPeriod, CalendarView};

const REFUSED: &str = "Não foi possível mover este agendamento.";

/// A drop on the agenda grid. A drop on a time slot names the new start, a
/// drop on the "Sem horário" row leaves it empty, and a drop on a day of the
/// 30-day view keeps the visit's own time. The view and offset say which
/// period the professional was looking at, as only its days take a drop.
#[laravel::input]
#[validate(authenticated)]
pub struct AppointmentMove {
    pub scheduled_on: Option<String>,
    pub starts_at: Option<String>,
    #[serde(default)]
    pub keep_time: bool,
    pub view: Option<CalendarView>,
    #[serde(default)]
    pub offset: i32,
}

/// Dragging a visit to another slot reschedules it just as the edit dialog
/// would, keeping its duration, type and category. A visit that already has
/// an outcome stays where it happened.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut appointment: Appointment,
    Valid(input): Valid<AppointmentMove>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(appointment.user_id == user.id, 404)?;

    let period = CalendarPeriod::resolve(input.view.unwrap_or_default(), input.offset, scheduling::today()?);
    let Some(day) = input.day().filter(|day| period.contains(*day)) else {
        invalid!(appointment => REFUSED);
    };
    let Ok(time) = input.time() else {
        invalid!(appointment => REFUSED);
    };

    let patient = Patient::find_or_fail(appointment.patient_id).await?;
    if !patient.is_active_for(&user) {
        invalid!(appointment => REFUSED);
    }

    if appointment.outcome.is_some() {
        invalid!(appointment => "Este atendimento já foi encerrado. Crie um novo agendamento.");
    }

    let time = match (input.keep_time, appointment.starts_at) {
        (true, Some(start)) => Some(scheduling::local_time(start)?),
        (true, None) => None,
        (false, _) => time,
    };
    let starts_at = time.map(|time| Appointment::local_start(day, time)).transpose()?;

    if appointment.scheduled_on == day && appointment.starts_at == starts_at {
        return Ok(Redirect::back());
    }

    let (previous_scheduled_on, previous_starts_at) = (appointment.scheduled_on, appointment.starts_at);

    update!(appointment {
        previous_scheduled_on: Some(previous_scheduled_on),
        previous_starts_at: previous_starts_at,
        rescheduled_at: Some(laravel::now().timestamp()),
        scheduled_on: day,
        starts_at: starts_at,
        google_sync_pending_at: Some(laravel::now()),
        google_time_changed_at: None::<Timestamp>,
        google_needs_review_at: None::<Timestamp>,
    })
    .await?;
    crate::jobs::google_calendar::ExportAppointmentToGoogle::dispatch_for(&appointment).await?;

    inertia::flash("toast", moved_message(&appointment)?)?;

    Ok(Redirect::back())
}

impl AppointmentMove {
    /// Only a zero-padded `2026-09-18` that names a real day.
    fn day(&self) -> Option<civil::Date> {
        let day = self.scheduled_on.as_deref()?;

        (day.len() == 10 && day.as_bytes()[4] == b'-' && day.as_bytes()[7] == b'-')
            .then(|| day.parse().ok())
            .flatten()
    }

    /// The new start for a drop on the time grid, which snaps to quarter
    /// hours; none for a drop on "Sem horário". A day drop's time is ignored.
    fn time(&self) -> Result<Option<civil::Time>, ()> {
        let Some(time) = self.starts_at.as_deref().filter(|_| !self.keep_time) else {
            return Ok(None);
        };

        let parsed = (time.len() == 5)
            .then(|| civil::Time::strptime("%H:%M", time).ok())
            .flatten()
            .filter(|parsed| parsed.minute() % 15 == 0);

        parsed.map(Some).ok_or(())
    }
}

/// `Agendamento remarcado para 18/09 às 15:15.`
fn moved_message(appointment: &Appointment) -> laravel::Result<String> {
    let day = format!(
        "{:02}/{:02}",
        appointment.scheduled_on.day(),
        appointment.scheduled_on.month()
    );

    Ok(match appointment.local_time()? {
        Some(time) => format!("Agendamento remarcado para {day} às {time}."),
        None => format!("Agendamento remarcado para {day}, sem horário."),
    })
}
