use laravel::time::{Timestamp, civil};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use super::agenda::{self, Day};
use super::error::ToolError;
use super::writes::Written;
use super::{VisoCare, documents, patients};
use crate::actions::scheduling::{self as booking, Booking};
use crate::models::{Appointment, AppointmentVisitType, ProcedureCategory};
use crate::support::scheduling;

/// What the call log names the record this tool creates.
const RECORD_TYPE: &str = "appointment";

#[derive(Deserialize, JsonSchema)]
pub struct BookAppointment {
    /// The id search_patients or get_agenda gave.
    pub patient_id: i64,
    /// The patient's full name as the tool that gave the id returned it. The
    /// booking is refused when it isn't the name of that patient.
    pub patient_name: String,
    /// YYYY-MM-DD.
    pub date: String,
    /// The day of the week the professional means, in Portuguese, such as
    /// sexta-feira. The booking is refused when the date falls on another one.
    pub weekday: String,
    /// HH:MM in the clinic's timezone. Leave it out only when the professional
    /// wants to hold the day without a time.
    pub time: Option<String>,
    /// From 5 to 720. Propose 60 when the professional gives none.
    pub duration_minutes: i16,
    pub visit_type: AppointmentVisitType,
    /// The procedure planned for the visit, when there is one.
    pub category: Option<ProcedureCategory>,
    /// A random UUID, new for each booking. Send the same one again only to
    /// retry a booking whose answer never came.
    pub request_key: String,
}

#[derive(Serialize, JsonSchema)]
pub struct BookedVisit {
    pub appointment_id: i64,
    /// Whether an earlier call with this request_key had booked the visit
    /// already, so this one added nothing.
    pub already_booked: bool,
    pub patient_id: i64,
    pub patient_name: String,
    pub day: Day,
    pub time: Option<String>,
    pub duration_minutes: i32,
    pub title: &'static str,
    /// Whether the day is already over: make sure that was meant.
    pub in_the_past: bool,
    /// Another visit holding part of the same time. Tell the professional.
    pub clash: Option<Clash>,
    /// Terms the patient still has to sign before the visit. Tell the
    /// professional.
    pub pending_terms: Vec<&'static str>,
}

#[derive(Serialize, JsonSchema)]
pub struct Clash {
    pub patient_name: String,
    pub time: Option<String>,
    pub duration_minutes: i32,
}

/// Everything the answer needs is read before the visit is saved, so nothing
/// can fail between a booking and Claude hearing about it.
pub async fn book(server: &VisoCare, tool: &str, request: BookAppointment) -> Result<BookedVisit, ToolError> {
    let user = &server.caller.user;

    let day = agenda::date(&request.date)?;
    check_weekday(day, &request.weekday)?;
    let starts_at = starts_at(day, request.time.as_deref())?;

    if !Appointment::DURATIONS.contains(&request.duration_minutes) {
        return Err(ToolError::refused(
            "invalid_duration",
            "A visit lasts from 5 to 720 minutes.",
        ));
    }

    let patient = patients::owned(user, request.patient_id).await?;

    if patients::folded(patient.name.trim()) != patients::folded(request.patient_name.trim()) {
        return Err(ToolError::refused(
            "patient_mismatch",
            "This id belongs to a patient with another name. Find the patient again with search_patients.",
        ));
    }

    let write = server
        .write(tool, &request.request_key, RECORD_TYPE, patient.id)
        .await?;

    let clash = match starts_at {
        Some(start) => {
            Appointment::first_overlapping(user, day, start, request.duration_minutes.into(), write.earlier()).await?
        }
        None => None,
    };
    let clash = clash
        .map(|existing| {
            Ok::<_, laravel::Error>(Clash {
                time: existing.local_time()?,
                duration_minutes: existing.duration_minutes.into(),
                patient_name: existing.patient.name.clone(),
            })
        })
        .transpose()?;
    let pending_terms = documents::pending_terms(&patient).await?;
    let in_the_past = day < scheduling::today()?;

    let details = Booking {
        scheduled_on: day,
        starts_at,
        duration_minutes: request.duration_minutes,
        visit_type: request.visit_type,
        category: request.category,
    };

    let written = write
        .save(async { Ok(booking::book(user, &patient, details).await?.id) })
        .await?;

    if let Written::Before(id) = written {
        check_same_visit(id, patient.id, day, starts_at).await?;
    }

    Ok(BookedVisit {
        appointment_id: written.id(),
        already_booked: matches!(written, Written::Before(_)),
        patient_id: patient.id,
        patient_name: patient.name,
        day: day.into(),
        time: starts_at.map(agenda::clock).transpose()?,
        duration_minutes: request.duration_minutes.into(),
        title: request
            .category
            .map_or_else(|| request.visit_type.label(), ProcedureCategory::label),
        in_the_past,
        clash,
        pending_terms,
    })
}

fn check_weekday(day: civil::Date, weekday: &str) -> Result<(), ToolError> {
    let stem = |name: &str| patients::folded(name.trim()).trim_end_matches("-feira").to_owned();

    if stem(weekday) == stem(scheduling::weekday_name(day)) {
        return Ok(());
    }

    Err(ToolError::refused(
        "weekday_mismatch",
        "This date does not fall on that day of the week. Work the date out again from today's in get_agenda.",
    ))
}

fn starts_at(day: civil::Date, time: Option<&str>) -> Result<Option<Timestamp>, ToolError> {
    let Some(time) = time else {
        return Ok(None);
    };
    let time = civil::Time::strptime("%H:%M", time)
        .map_err(|_| ToolError::refused("invalid_time", "Write the time as HH:MM."))?;

    Ok(Some(Appointment::local_start(day, time)?))
}

/// A key Claude used for one visit must not pass for the booking of another.
async fn check_same_visit(
    id: i64,
    patient_id: i64,
    day: civil::Date,
    starts_at: Option<Timestamp>,
) -> Result<(), ToolError> {
    let same = Appointment::find(id).await?.is_some_and(|booked| {
        booked.patient_id == patient_id && booked.scheduled_on == day && booked.starts_at == starts_at
    });

    if same { Ok(()) } else { Err(ToolError::key_used()) }
}
