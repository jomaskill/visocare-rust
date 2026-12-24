use laravel::auth::Authenticated;
use laravel::db::Condition;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::Serialize;

use crate::http::handlers::accepted_quotes;
use crate::http::handlers::evaluation_requests;
use crate::http::handlers::return_requests;
use crate::http::handlers::settings::google_calendar;
use crate::models::{
    Appointment, AppointmentOutcome, Patient, TreatmentPlan, TreatmentPlanStatus, UnlinkedGoogleSlot, User,
};
use crate::support::legal_time::TIMEZONE;
use crate::support::returns::{self, ReturnProjection};
use crate::support::scheduling::{
    self, CalendarPeriod, CalendarView, MINUTES_PER_DAY, Placement, TimedItem, VISIBLE_MINUTES, WORKDAY_START_MINUTE,
};
use crate::support::whatsapp;

/// How far the day arrows may wander from today, about a century either way.
const MAX_DAY_OFFSET: i32 = 36_500;

const WEEKDAYS: [&str; 7] = [
    "Segunda-feira",
    "Terça-feira",
    "Quarta-feira",
    "Quinta-feira",
    "Sexta-feira",
    "Sábado",
    "Domingo",
];

const MONTHS: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

/// `dia` is the day the agenda shows, counted from today, as the Livewire
/// agenda's arrows kept it.
#[laravel::query]
pub struct AgendaDay {
    #[default]
    pub dia: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Agenda {
    label: &'static str,
    date: civil::Date,
    date_label: String,
    weekday_label: &'static str,
    offset: i32,
    is_today: bool,
    now_minute: Option<i32>,
    now_label: Option<String>,
    initial_scroll_minute: i32,
    timed: Vec<TimedEntry>,
    all_day: Vec<Card>,
    /// Google events without a time, after the untimed visits.
    all_day_slots: Vec<SlotCard>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TimedEntry {
    top: i32,
    height: i32,
    column: usize,
    columns: usize,
    #[serde(flatten)]
    item: TimelineItem,
}

/// A block on the day's timeline: a visit, or a Google event still
/// waiting for its patient.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum TimelineItem {
    Appointment { appointment: Box<Card> },
    Slot { slot: SlotCard },
}

/// An event added straight in Google Agenda that no appointment owns yet,
/// shown as "A vincular" until the professional links a patient to it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SlotCard {
    pub(crate) id: i64,
    pub(crate) title: String,
    pub(crate) time: Option<String>,
    pub(crate) duration_minutes: i16,
}

/// The counts on the "Pendências" panel, each linking to the list that
/// clears it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    overdue_returns: usize,
    unsigned_documents: u64,
    open_budgets: u64,
}

/// How many opportunities the panel lists before pointing at the calendar.
const OPPORTUNITIES_SHOWN: usize = 4;

/// Returns expected over the next 30 days, the soonest few of them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opportunities {
    count: usize,
    items: Vec<Opportunity>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opportunity {
    patient_id: i64,
    patient_name: String,
    category: &'static str,
    category_label: &'static str,
    expected_return: civil::Date,
    /// `set`.
    month: String,
    /// `20 de setembro`.
    day_label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NextDay {
    heading: String,
    is_tomorrow: bool,
    appointments: Vec<Card>,
}

/// What an appointment card shows, with its confirm, outcome and undo
/// actions as the PHP `AppointmentCardActions` lists them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Card {
    id: i64,
    patient_name: String,
    time: Option<String>,
    duration_minutes: i16,
    title: &'static str,
    state: &'static str,
    status_label: Option<&'static str>,
    /// Which step "Desfazer" takes back: `confirmation` or `outcome`.
    undo: Option<&'static str>,
    /// The action pills, in order: `cancelar`, `confirmar`, `faltou`, `compareceu`.
    pills: Vec<&'static str>,
    is_muted: bool,
    is_cancelled: bool,
    needs_review: bool,
    time_changed_in_google: bool,
    /// Opens a chat asking the patient to confirm; `None` without a usable phone.
    whatsapp_url: Option<String>,
    whatsapp_opened_at: Option<String>,
    rescheduled_from: Option<String>,
    procedure_url: Option<String>,
    /// Where "Registrar procedimento" leads: any visit not called off that
    /// has no procedure yet.
    register_procedure_url: Option<String>,
}

#[laravel::auth::page(home)]
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(day): Query<AgendaDay>,
    session: Session,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Início").hidden_from_robots());

    let now = laravel::now().in_tz(TIMEZONE)?;
    let today = now.date();
    let offset = day.dia.clamp(-MAX_DAY_OFFSET, MAX_DAY_OFFSET);
    let selected = today.checked_add(offset.days())?;

    let mut appointments = on_day(&user, selected).await?;
    appointments.sort_by_key(|appointment| (agenda_group(appointment), appointment.starts_at, appointment.id));

    let slots = unlinked_slots(&user, selected, selected).await?;

    let is_today = selected == today;
    let now_minute = is_today.then(|| scheduling::minute_of_day(now.time()));
    let (timed, all_day, all_day_slots) = timeline(appointments, slots, today)?;
    let first_timed = timed.iter().map(|entry| entry.top).min();

    let agenda = Agenda {
        label: if is_today { "Agenda de hoje" } else { "Agenda do dia" },
        date: selected,
        date_label: format!(
            "{} de {} {}",
            selected.day(),
            MONTHS[month_index(selected)],
            selected.year()
        ),
        weekday_label: WEEKDAYS[weekday_index(selected)],
        offset,
        is_today,
        now_minute,
        now_label: is_today.then(|| now.strftime("%H:%M").to_string()),
        initial_scroll_minute: now_minute
            .or(first_timed)
            .map_or(WORKDAY_START_MINUTE, centered_scroll_minute),
        timed,
        all_day,
        all_day_slots,
    };

    Ok(inertia::render(
        "Dashboard",
        props! {
            agenda,
            nextDay => next_day(&user, today).await?,
            today,
            pending => pending(&user, today).await?,
            acceptedQuotes => accepted_quotes::waiting(&user).await?,
            evaluationRequests => evaluation_requests::waiting(&user).await?,
            returnRequests => return_requests::waiting(&user, today).await?,
            opportunities => opportunities(&user, today).await?,
            googleCalendar => google_calendar::sync_banner(&user, &session).await?,
        },
    ))
}

async fn pending(user: &User, today: civil::Date) -> laravel::Result<Pending> {
    Ok(Pending {
        overdue_returns: returns::overdue_patient_count(user, today).await?,
        unsigned_documents: Patient::query()
            .filter(Patient::for_user(user))
            .filter(Patient::with_unsigned_documents())
            .count()
            .await?,
        open_budgets: open_budgets(user).await?,
    })
}

async fn opportunities(user: &User, today: civil::Date) -> laravel::Result<Opportunities> {
    let period = CalendarPeriod::resolve(CalendarView::NextThirtyDays, 0, today);
    let projections = ReturnProjection::in_range(user, period.start, period.end).await?;

    Ok(Opportunities {
        count: projections.len(),
        items: projections
            .into_iter()
            .take(OPPORTUNITIES_SHOWN)
            .map(|projection| {
                let month = MONTHS[month_index(projection.expected_return)];

                Opportunity {
                    patient_id: projection.patient_id,
                    patient_name: projection.patient_name,
                    category: projection.category.value(),
                    category_label: projection.category.label(),
                    expected_return: projection.expected_return,
                    month: month.chars().take(3).collect(),
                    day_label: format!("{} de {month}", projection.expected_return.day()),
                }
            })
            .collect(),
    })
}

/// Plans still being drafted or waiting on the patient's answer.
async fn open_budgets(user: &User) -> laravel::Result<u64> {
    TreatmentPlan::query()
        .filter(TreatmentPlan::for_user(user))
        .filter(TreatmentPlan::status.is_in([TreatmentPlanStatus::Draft, TreatmentPlanStatus::Sent]))
        .count()
        .await
}

/// The first later day holding a visit that is not called off, with every
/// appointment of that day: open ones first, confirmed next, missed or
/// cancelled last.
async fn next_day(user: &User, today: civil::Date) -> laravel::Result<Option<NextDay>> {
    let day: Option<civil::Date> = Appointment::query()
        .filter(visible_to(user))
        .filter(Appointment::scheduled_on.gt(today))
        .filter(Appointment::outcome.is_null() | Appointment::outcome.ne(AppointmentOutcome::Cancelado))
        .min(Appointment::scheduled_on)
        .await?;

    let Some(day) = day else {
        return Ok(None);
    };

    let mut appointments = on_day(user, day).await?;
    appointments.sort_by_key(|appointment| {
        (
            is_muted(appointment),
            appointment.confirmed_at.is_some(),
            appointment.starts_at,
            appointment.id,
        )
    });

    Ok(Some(NextDay {
        heading: scheduling::day_heading(day, today),
        is_tomorrow: today.tomorrow()? == day,
        appointments: appointments
            .into_iter()
            .map(|appointment| card(appointment, today))
            .collect::<laravel::Result<_>>()?,
    }))
}

/// The day the agenda's day detail shows. PHP's `openDayDetail` ignored
/// anything but a real `Y-m-d` date, so a malformed one leaves it closed.
pub(crate) fn detail_day(value: &str) -> Option<civil::Date> {
    let day: civil::Date = value.parse().ok()?;

    (day.to_string() == value).then_some(day)
}

/// Every visit of the day as a full card for the agenda's day detail,
/// visits without a time first, then the rest by start.
pub(crate) async fn day_cards(user: &User, day: civil::Date, today: civil::Date) -> laravel::Result<Vec<Card>> {
    let mut appointments = on_day(user, day).await?;
    appointments.sort_by_key(|appointment| (appointment.starts_at, appointment.id));

    appointments
        .into_iter()
        .map(|appointment| card(appointment, today))
        .collect()
}

/// The professional's Google events awaiting a patient between two days,
/// untimed ones first and the rest by start, as PHP's `slotsInRange`
/// sorted them.
pub(crate) async fn unlinked_slots(
    user: &User,
    start: civil::Date,
    end: civil::Date,
) -> laravel::Result<Vec<UnlinkedGoogleSlot>> {
    let mut slots = UnlinkedGoogleSlot::query()
        .filter(UnlinkedGoogleSlot::for_user(user))
        .filter(UnlinkedGoogleSlot::scheduled_on.ge(start))
        .filter(UnlinkedGoogleSlot::scheduled_on.le(end))
        .get()
        .await?;
    slots.sort_by_key(|slot| (slot.starts_at.is_some(), slot.starts_at, slot.id));

    Ok(slots)
}

pub(crate) fn slot_card(slot: &UnlinkedGoogleSlot) -> laravel::Result<SlotCard> {
    Ok(SlotCard {
        id: slot.id,
        title: slot.display_title(),
        time: slot.starts_at.map(clock).transpose()?,
        duration_minutes: slot_duration(slot),
    })
}

/// An event PHP stored without a length lasts an hour on the agenda.
pub(crate) fn slot_duration(slot: &UnlinkedGoogleSlot) -> i16 {
    slot.duration_minutes.unwrap_or(60)
}

/// Where a timed event starts on the timeline, in minutes from midnight.
pub(crate) fn slot_start_minute(slot: &UnlinkedGoogleSlot) -> laravel::Result<Option<i32>> {
    Ok(slot
        .starts_at
        .map(scheduling::local_time)
        .transpose()?
        .map(scheduling::minute_of_day))
}

/// Appointments of archived patients stay off the agenda, as the PHP
/// queries' `whereHas('patient')` skips soft-deleted patients.
async fn on_day(user: &User, day: civil::Date) -> laravel::Result<Vec<Appointment>> {
    Appointment::query()
        .with(Appointment::patient)
        .filter(visible_to(user))
        .filter(Appointment::scheduled_on.eq(day))
        .get()
        .await
}

fn visible_to(user: &User) -> Condition {
    Appointment::for_user(user) & Appointment::patient.exists_where(Patient::deleted_at.is_null())
}

/// Splits the day into untimed visits and events for the all-day lane and
/// timed ones placed on the timeline, side by side where they overlap.
/// Visits come before events, as PHP listed them.
fn timeline(
    appointments: Vec<Appointment>,
    slots: Vec<UnlinkedGoogleSlot>,
    today: civil::Date,
) -> laravel::Result<(Vec<TimedEntry>, Vec<Card>, Vec<SlotCard>)> {
    let (timed, untimed): (Vec<_>, Vec<_>) = appointments
        .into_iter()
        .partition(|appointment| !appointment.is_untimed());
    let (timed_slots, untimed_slots): (Vec<_>, Vec<_>) = slots.into_iter().partition(|slot| slot.starts_at.is_some());

    // PHP breaks ties on the block's string key, so `appointment-10` sorts
    // before `appointment-9`; the index only finds the block again.
    let mut items = Vec::new();
    let mut blocks = Vec::new();

    for appointment in timed {
        items.push(TimedItem {
            key: (format!("appointment-{}", appointment.id), blocks.len()),
            start_minute: start_minute(&appointment)?,
            duration_minutes: i32::from(appointment.duration_minutes),
        });
        blocks.push(TimelineItem::Appointment {
            appointment: Box::new(card(appointment, today)?),
        });
    }

    for slot in &timed_slots {
        items.push(TimedItem {
            key: (format!("slot-{}", slot.id), blocks.len()),
            start_minute: slot_start_minute(slot)?.unwrap_or_default(),
            duration_minutes: i32::from(slot_duration(slot)),
        });
        blocks.push(TimelineItem::Slot { slot: slot_card(slot)? });
    }

    let mut placements = vec![None; blocks.len()];

    for ((_, index), placement) in scheduling::layout(&items) {
        placements[index] = Some(placement);
    }

    let timed = blocks
        .into_iter()
        .zip(placements)
        .filter_map(|(item, placement)| placement.map(|placement| (item, placement)))
        .map(
            |(
                item,
                Placement {
                    top,
                    height,
                    column,
                    columns,
                },
            )| TimedEntry {
                top,
                height,
                column,
                columns,
                item,
            },
        )
        .collect();

    let all_day = untimed
        .into_iter()
        .map(|appointment| card(appointment, today))
        .collect::<laravel::Result<_>>()?;
    let all_day_slots = untimed_slots.iter().map(slot_card).collect::<laravel::Result<_>>()?;

    Ok((timed, all_day, all_day_slots))
}

pub(crate) fn card(appointment: Appointment, today: civil::Date) -> laravel::Result<Card> {
    let is_muted = is_muted(&appointment);
    let outcome = appointment.outcome;
    let visit_day_pills = if appointment.scheduled_on <= today {
        vec!["cancelar", "faltou", "compareceu"]
    } else {
        Vec::new()
    };

    let (state, status_label, undo, pills) = match outcome {
        Some(AppointmentOutcome::Compareceu) if appointment.procedure_id.is_some() => {
            ("compareceu", Some("Compareceu"), None, Vec::new())
        }
        Some(outcome) => (
            outcome_state(outcome),
            Some(outcome.label()),
            Some("outcome"),
            Vec::new(),
        ),
        None if appointment.confirmed_at.is_some() => {
            ("confirmed", Some("Confirmado"), Some("confirmation"), visit_day_pills)
        }
        None if visit_day_pills.is_empty() => ("unconfirmed", None, None, vec!["cancelar", "confirmar"]),
        None => ("unconfirmed", None, None, visit_day_pills),
    };

    let rescheduled_from = match (appointment.rescheduled_at, appointment.previous_scheduled_on) {
        (Some(_), Some(previous)) => Some(match appointment.previous_starts_at {
            Some(starts_at) => format!("{} às {}", previous.strftime("%d/%m"), clock(starts_at)?),
            None => previous.strftime("%d/%m").to_string(),
        }),
        _ => None,
    };

    let time = appointment.local_time()?;
    let whatsapp_url = appointment
        .patient
        .phone
        .as_deref()
        .and_then(whatsapp::usable_digits)
        .map(|digits| {
            whatsapp::url(
                &digits,
                &whatsapp::confirmation_text(appointment.scheduled_on, time.as_deref(), today),
            )
        });

    Ok(Card {
        id: appointment.id,
        time,
        duration_minutes: appointment.duration_minutes,
        title: appointment.planned_title(),
        state,
        status_label,
        undo,
        pills,
        is_muted,
        is_cancelled: appointment.is_cancelled(),
        needs_review: !is_muted && appointment.google_needs_review_at.is_some(),
        time_changed_in_google: !is_muted && appointment.google_time_changed_at.is_some(),
        whatsapp_url,
        whatsapp_opened_at: appointment.whatsapp_opened_at.map(clock).transpose()?,
        rescheduled_from,
        procedure_url: appointment
            .procedure_id
            .map(|procedure| format!("/patients/{}/procedures/{procedure}/edit", appointment.patient_id)),
        register_procedure_url: (appointment.procedure_id.is_none() && !appointment.is_cancelled()).then(|| {
            format!(
                "/patients/{}/appointments/{}/procedure",
                appointment.patient_id, appointment.id
            )
        }),
        patient_name: appointment.patient.name.clone(),
    })
}

fn outcome_state(outcome: AppointmentOutcome) -> &'static str {
    match outcome {
        AppointmentOutcome::Compareceu => "compareceu",
        AppointmentOutcome::Faltou => "faltou",
        AppointmentOutcome::Cancelado => "cancelado",
    }
}

/// Open visits first, then confirmed or attended ones, then missed or
/// cancelled ones.
fn agenda_group(appointment: &Appointment) -> u8 {
    match appointment.outcome {
        Some(AppointmentOutcome::Faltou | AppointmentOutcome::Cancelado) => 2,
        Some(AppointmentOutcome::Compareceu) => 1,
        None if appointment.confirmed_at.is_some() => 1,
        None => 0,
    }
}

fn is_muted(appointment: &Appointment) -> bool {
    matches!(
        appointment.outcome,
        Some(AppointmentOutcome::Faltou | AppointmentOutcome::Cancelado)
    )
}

fn start_minute(appointment: &Appointment) -> laravel::Result<i32> {
    let Some(starts_at) = appointment.starts_at else {
        return Ok(0);
    };

    Ok(scheduling::minute_of_day(scheduling::local_time(starts_at)?))
}

fn clock(moment: Timestamp) -> laravel::Result<String> {
    Ok(scheduling::local_time(moment)?.strftime("%H:%M").to_string())
}

fn centered_scroll_minute(minute: i32) -> i32 {
    (minute - VISIBLE_MINUTES / 2).clamp(0, MINUTES_PER_DAY - VISIBLE_MINUTES)
}

fn weekday_index(date: civil::Date) -> usize {
    usize::try_from(date.weekday().to_monday_zero_offset()).unwrap_or_default()
}

fn month_index(date: civil::Date) -> usize {
    usize::try_from(date.month() - 1).unwrap_or_default()
}
