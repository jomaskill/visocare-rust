use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil;
use serde::Serialize;

use crate::http::handlers::dashboard::{self, Card, SlotCard};
use crate::http::handlers::settings::google_calendar;
use crate::models::{Appointment, Patient, ProcedureCategory, UnlinkedGoogleSlot, User};
use crate::support::returns::ReturnProjection;
use crate::support::scheduling::{self, CalendarPeriod, CalendarView, Placement, TimedItem};

/// The PHP page keeps the offset in Livewire state; here it rides in the
/// URL next to the view, and is clamped like the arrows clamp it. The open
/// day detail rides along as `detalhe`, so a card action that redirects
/// back finds it still open.
#[laravel::query]
pub struct AgendaPeriod {
    pub view: Option<CalendarView>,
    #[default]
    pub offset: i32,
    pub detalhe: Option<String>,
}

/// Everything on one day, as the "+N mais" modal lists it: full cards for
/// the visits, the Google events awaiting a patient, then the returns
/// projected for that day in the period shown.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DayDetail {
    date: civil::Date,
    heading: String,
    appointments: Vec<Card>,
    unlinked_slots: Vec<SlotCard>,
    returns: Vec<CalendarEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CalendarDay {
    date: String,
    day_label: &'static str,
    day_number: i8,
    heading: String,
    is_today: bool,
    is_weekend: bool,
    in_range: bool,
    entries: Vec<CalendarEntry>,
}

/// Untimed appointments first, then timed ones by start, then the Google
/// events awaiting a patient the same way, then projected returns. In the
/// week view only timed appointments and events carry a placement.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
enum CalendarEntry {
    Appointment {
        id: i64,
        patient_id: i64,
        patient_name: String,
        time: Option<String>,
        #[serde(skip)]
        start_minute: Option<i32>,
        duration_minutes: i16,
        placement: Option<Placement>,
        /// Only a visit still without an outcome can be dragged elsewhere.
        draggable: bool,
    },
    Slot {
        id: i64,
        title: String,
        time: Option<String>,
        #[serde(skip)]
        start_minute: Option<i32>,
        duration_minutes: i16,
        placement: Option<Placement>,
    },
    Return {
        patient_id: i64,
        patient_name: String,
        category: ProcedureCategory,
        category_label: &'static str,
    },
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<AgendaPeriod>,
    session: Session,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Agenda").hidden_from_robots());

    let today = scheduling::today()?;
    let view = filters.view.unwrap_or_default();
    let period = CalendarPeriod::resolve(view, filters.offset, today);

    let returns = ReturnProjection::in_range(&user, period.start, period.end).await?;
    let mut appointments = Appointment::query()
        .with(Appointment::patient)
        .filter(Appointment::for_user(&user))
        .filter(Appointment::patient.exists_where(Patient::deleted_at.is_null()))
        .filter(Appointment::scheduled_on.ge(period.start))
        .filter(Appointment::scheduled_on.le(period.end))
        .get()
        .await?;
    appointments.sort_by_key(|appointment| (appointment.starts_at, appointment.id));
    let slots = dashboard::unlinked_slots(&user, period.start, period.end).await?;

    let day_detail = match filters.detalhe.as_deref().and_then(dashboard::detail_day) {
        Some(day) => Some(DayDetail {
            date: day,
            heading: scheduling::day_heading(day, today),
            appointments: dashboard::day_cards(&user, day, today).await?,
            unlinked_slots: dashboard::unlinked_slots(&user, day, day)
                .await?
                .iter()
                .map(dashboard::slot_card)
                .collect::<laravel::Result<_>>()?,
            returns: returns
                .iter()
                .filter(|projection| projection.expected_return == day)
                .map(return_entry)
                .collect(),
        }),
        None => None,
    };

    let is_empty = appointments.is_empty() && slots.is_empty() && returns.is_empty();
    let total_returns = returns.len();

    let mut entries_by_day: HashMap<civil::Date, Vec<CalendarEntry>> = HashMap::new();

    for appointment in appointments {
        let entry = appointment_entry(&appointment)?;
        entries_by_day.entry(appointment.scheduled_on).or_default().push(entry);
    }

    for slot in &slots {
        entries_by_day
            .entry(slot.scheduled_on)
            .or_default()
            .push(slot_entry(slot)?);
    }

    for projection in &returns {
        entries_by_day
            .entry(projection.expected_return)
            .or_default()
            .push(return_entry(projection));
    }

    let weeks: Vec<Vec<CalendarDay>> = period
        .weeks()
        .into_iter()
        .map(|week| {
            week.into_iter()
                .map(|date| {
                    let mut entries = entries_by_day.remove(&date).unwrap_or_default();

                    if view == CalendarView::Week {
                        place(&mut entries);
                    }

                    CalendarDay {
                        date: date.to_string(),
                        day_label: scheduling::short_weekday(date),
                        day_number: date.day(),
                        heading: scheduling::day_heading(date, today),
                        is_today: date == today,
                        is_weekend: scheduling::is_weekend(date),
                        in_range: period.contains(date),
                        entries,
                    }
                })
                .collect()
        })
        .collect();

    let now_minute = (view == CalendarView::Week && period.contains(today))
        .then(|| scheduling::local_time(laravel::now().timestamp()))
        .transpose()?
        .map(scheduling::minute_of_day);

    Ok(inertia::render(
        "agenda/Index",
        props! {
            view,
            offset => period.offset,
            label => period.label(today),
            totalReturns => total_returns,
            isEmpty => is_empty,
            weeks,
            nowMinute => now_minute,
            initialScrollMinute => scheduling::initial_scroll_minute(now_minute),
            today,
            dayDetail => day_detail,
            googleCalendar => google_calendar::connect_banner(&user, &session).await?,
        },
    ))
}

fn appointment_entry(appointment: &Appointment) -> laravel::Result<CalendarEntry> {
    let starts = appointment.starts_at.map(scheduling::local_time).transpose()?;

    Ok(CalendarEntry::Appointment {
        id: appointment.id,
        patient_id: appointment.patient_id,
        patient_name: appointment.patient.name.clone(),
        time: starts.map(|time| format!("{:02}:{:02}", time.hour(), time.minute())),
        start_minute: starts.map(scheduling::minute_of_day),
        duration_minutes: appointment.duration_minutes,
        placement: None,
        draggable: appointment.outcome.is_none(),
    })
}

fn slot_entry(slot: &UnlinkedGoogleSlot) -> laravel::Result<CalendarEntry> {
    let SlotCard {
        id,
        title,
        time,
        duration_minutes,
    } = dashboard::slot_card(slot)?;

    Ok(CalendarEntry::Slot {
        id,
        title,
        time,
        start_minute: dashboard::slot_start_minute(slot)?,
        duration_minutes,
        placement: None,
    })
}

fn return_entry(projection: &ReturnProjection) -> CalendarEntry {
    CalendarEntry::Return {
        patient_id: projection.patient_id,
        patient_name: projection.patient_name.clone(),
        category: projection.category,
        category_label: projection.category.label(),
    }
}

/// Gives each timed appointment and event of the day its spot on the week
/// grid.
fn place(entries: &mut [CalendarEntry]) {
    let items: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| match entry {
            CalendarEntry::Appointment {
                start_minute: Some(start_minute),
                duration_minutes,
                ..
            }
            | CalendarEntry::Slot {
                start_minute: Some(start_minute),
                duration_minutes,
                ..
            } => Some(TimedItem {
                key: index,
                start_minute: *start_minute,
                duration_minutes: i32::from(*duration_minutes),
            }),
            _ => None,
        })
        .collect();

    for (index, placed) in scheduling::layout(&items) {
        if let CalendarEntry::Appointment { placement, .. } | CalendarEntry::Slot { placement, .. } =
            &mut entries[index]
        {
            *placement = Some(placed);
        }
    }
}
