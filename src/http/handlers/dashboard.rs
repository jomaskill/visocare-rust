use std::cmp::Reverse;

use laravel::auth::Authenticated;
use laravel::db::Condition;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::Serialize;

use crate::models::{Appointment, AppointmentOutcome, Patient, User};
use crate::support::legal_time::TIMEZONE;

const MINUTES_PER_DAY: i32 = 1440;
const MINIMUM_BLOCK_MINUTES: i32 = 30;
const WORKDAY_START_MINUTE: i32 = 420;
const VISIBLE_MINUTES: i32 = 840;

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

const SHORT_WEEKDAYS: [&str; 7] = ["Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado", "Domingo"];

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
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TimedEntry {
    top: i32,
    height: i32,
    column: usize,
    columns: usize,
    appointment: Card,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NextDay {
    heading: String,
    is_tomorrow: bool,
    appointments: Vec<Card>,
}

/// What an appointment card shows, without the actions other pieces add.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    id: i64,
    patient_name: String,
    time: Option<String>,
    duration_minutes: i16,
    title: &'static str,
    state: &'static str,
    status_label: Option<&'static str>,
    is_muted: bool,
    is_cancelled: bool,
    needs_review: bool,
    time_changed_in_google: bool,
    whatsapp_opened_at: Option<String>,
    rescheduled_from: Option<String>,
    procedure_url: Option<String>,
}

#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>, Query(day): Query<AgendaDay>) -> laravel::Result<Page> {
    head::merge(Head::new().title("Início").hidden_from_robots());

    let now = laravel::now().in_tz(TIMEZONE)?;
    let today = now.date();
    let offset = day.dia.clamp(-MAX_DAY_OFFSET, MAX_DAY_OFFSET);
    let selected = today.checked_add(offset.days())?;

    let mut appointments = on_day(&user, selected).await?;
    appointments.sort_by_key(|appointment| (agenda_group(appointment), appointment.starts_at, appointment.id));

    let is_today = selected == today;
    let now_minute = is_today.then(|| minute_of_day(now.hour(), now.minute()));
    let (timed, all_day) = timeline(appointments)?;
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
    };

    Ok(inertia::render(
        "Dashboard",
        props! {
            agenda,
            nextDay => next_day(&user, today).await?,
        },
    ))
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

    let is_tomorrow = today.tomorrow()? == day;
    let lead = if is_tomorrow {
        "Amanhã"
    } else {
        SHORT_WEEKDAYS[weekday_index(day)]
    };

    Ok(Some(NextDay {
        heading: format!("{lead}, {}", day.strftime("%d/%m")),
        is_tomorrow,
        appointments: appointments.into_iter().map(card).collect::<laravel::Result<_>>()?,
    }))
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

/// Splits the day into untimed visits for the all-day lane and timed ones
/// placed on the timeline, side by side where they overlap.
fn timeline(appointments: Vec<Appointment>) -> laravel::Result<(Vec<TimedEntry>, Vec<Card>)> {
    let (timed, untimed): (Vec<_>, Vec<_>) = appointments
        .into_iter()
        .partition(|appointment| !appointment.is_untimed());

    let blocks = timed
        .iter()
        .map(|appointment| {
            Ok(Block::new(
                appointment.id,
                start_minute(appointment)?,
                i32::from(appointment.duration_minutes),
            ))
        })
        .collect::<laravel::Result<_>>()?;

    let placements = layout(blocks);

    let timed = timed
        .into_iter()
        .map(|appointment| {
            let block = placements
                .iter()
                .find(|block| block.id == appointment.id)
                .copied()
                .unwrap_or_else(|| Block::new(appointment.id, 0, 0));

            Ok(TimedEntry {
                top: block.top,
                height: block.height,
                column: block.column,
                columns: block.columns,
                appointment: card(appointment)?,
            })
        })
        .collect::<laravel::Result<_>>()?;

    let all_day = untimed.into_iter().map(card).collect::<laravel::Result<_>>()?;

    Ok((timed, all_day))
}

#[derive(Clone, Copy)]
struct Block {
    id: i64,
    top: i32,
    height: i32,
    column: usize,
    columns: usize,
}

impl Block {
    fn new(id: i64, start_minute: i32, duration_minutes: i32) -> Self {
        let top = start_minute.clamp(0, MINUTES_PER_DAY - 1);

        Self {
            id,
            top,
            height: duration_minutes.max(MINIMUM_BLOCK_MINUTES).min(MINUTES_PER_DAY - top),
            column: 0,
            columns: 1,
        }
    }

    fn end(&self) -> i32 {
        self.top + self.height
    }
}

/// The PHP `WeekTimeGrid::layout`: blocks that overlap, directly or through
/// a chain, form a cluster and share its width in columns.
fn layout(mut blocks: Vec<Block>) -> Vec<Block> {
    blocks.sort_by_key(|block| (block.top, Reverse(block.height), format!("appointment-{}", block.id)));

    let mut placed = Vec::with_capacity(blocks.len());
    let mut cluster: Vec<Block> = Vec::new();
    let mut column_ends: Vec<i32> = Vec::new();
    let mut cluster_end: Option<i32> = None;

    for mut block in blocks {
        if cluster_end.is_some_and(|end| block.top >= end) {
            close_cluster(&mut cluster, &mut placed);
            column_ends.clear();
        }

        block.column = column_ends
            .iter()
            .position(|end| *end <= block.top)
            .unwrap_or(column_ends.len());

        if block.column == column_ends.len() {
            column_ends.push(block.end());
        } else {
            column_ends[block.column] = block.end();
        }

        cluster_end = Some(cluster_end.map_or(block.end(), |end| end.max(block.end())));
        cluster.push(block);
    }

    close_cluster(&mut cluster, &mut placed);

    placed
}

fn close_cluster(cluster: &mut Vec<Block>, placed: &mut Vec<Block>) {
    let columns = cluster.iter().map(|block| block.column + 1).max().unwrap_or(1);

    placed.extend(cluster.drain(..).map(|block| Block { columns, ..block }));
}

fn card(appointment: Appointment) -> laravel::Result<Card> {
    let is_muted = is_muted(&appointment);
    let outcome = appointment.outcome;

    let (state, status_label) = match outcome {
        Some(outcome) => (outcome_state(outcome), Some(outcome.label())),
        None if appointment.confirmed_at.is_some() => ("confirmed", Some("Confirmado")),
        None => ("unconfirmed", None),
    };

    let rescheduled_from = match (appointment.rescheduled_at, appointment.previous_scheduled_on) {
        (Some(_), Some(previous)) => Some(match appointment.previous_starts_at {
            Some(starts_at) => format!("{} às {}", previous.strftime("%d/%m"), local_time(starts_at)?),
            None => previous.strftime("%d/%m").to_string(),
        }),
        _ => None,
    };

    Ok(Card {
        id: appointment.id,
        time: appointment.starts_at.map(local_time).transpose()?,
        duration_minutes: appointment.duration_minutes,
        title: appointment.planned_title(),
        state,
        status_label,
        is_muted,
        is_cancelled: appointment.is_cancelled(),
        needs_review: !is_muted && appointment.google_needs_review_at.is_some(),
        time_changed_in_google: !is_muted && appointment.google_time_changed_at.is_some(),
        whatsapp_opened_at: appointment.whatsapp_opened_at.map(local_time).transpose()?,
        rescheduled_from,
        procedure_url: appointment
            .procedure_id
            .map(|procedure| format!("/patients/{}/procedures/{procedure}/edit", appointment.patient_id)),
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
    let local = starts_at.in_tz(TIMEZONE)?;

    Ok(minute_of_day(local.hour(), local.minute()))
}

fn local_time(moment: Timestamp) -> laravel::Result<String> {
    Ok(moment.in_tz(TIMEZONE)?.strftime("%H:%M").to_string())
}

fn minute_of_day(hour: i8, minute: i8) -> i32 {
    i32::from(hour) * 60 + i32::from(minute)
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
