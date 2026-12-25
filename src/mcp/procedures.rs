use laravel::time::civil;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use super::agenda::{self, Day};
use super::error::ToolError;
use super::writes::Written;
use super::{VisoCare, documents, patients, registration};
use crate::actions::procedures::{self as actions, Performed};
use crate::models::{Appointment, AppointmentOrigin, Patient, PaymentMethod, Procedure, ProcedureCategory, User};
use crate::support::{money, procedure_agreements, scheduling};

/// What the call log names the record this tool creates.
const RECORD_TYPE: &str = "procedure";

const LONGEST_TITLE: usize = 255;
const LONGEST_DESCRIPTION: usize = 5000;

#[derive(Deserialize, JsonSchema)]
pub struct RecordProcedure {
    /// The id search_patients, get_agenda or create_patient gave.
    pub patient_id: i64,
    /// The patient's full name as the tool that gave the id returned it. The
    /// call is refused when it isn't the name of that patient.
    pub patient_name: String,
    pub category: ProcedureCategory,
    /// The day it was performed, as YYYY-MM-DD. Never a day to come.
    pub date: String,
    /// The day of the week the professional means, in Portuguese, such as
    /// sexta-feira. The call is refused when the date falls on another one.
    pub weekday: String,
    /// The visit it was performed at, from get_agenda.
    pub appointment_id: Option<i64>,
    /// True only after the professional said it was not performed at the visit
    /// the patient has that day, so another one is added.
    #[serde(default)]
    pub is_another_visit: bool,
    /// Only when the professional wants something other than the category's name.
    pub title: Option<String>,
    /// Clinical details the professional dictated, such as product and units.
    pub description: Option<String>,
    /// In reais, such as 1.500,00. Only what the professional said.
    pub price: Option<String>,
    pub payment_method: Option<PaymentMethod>,
    /// Whether the professional said it is already paid.
    #[serde(default)]
    pub paid: bool,
    /// A random UUID, new for each procedure. Send the same one again only to
    /// retry a call whose answer never came.
    pub request_key: String,
}

#[derive(Serialize, JsonSchema)]
pub struct RecordedProcedure {
    pub procedure_id: i64,
    /// Whether an earlier call with this request_key had recorded the
    /// procedure already, so this one added nothing.
    pub already_recorded: bool,
    pub patient_id: i64,
    pub patient_name: String,
    pub title: String,
    pub category: &'static str,
    pub day: Day,
    /// Such as R$ 1.500,00, or null when none was given.
    pub price: Option<String>,
    pub paid: bool,
    /// The visit the procedure is on the agenda at.
    pub appointment_id: Option<i64>,
    /// Whether that visit was added for this procedure rather than booked.
    pub visit_was_added: bool,
    /// Whether this kind of procedure has a consent term for the patient to
    /// sign.
    pub has_consent_term: bool,
    /// The patient's own terms still to be signed. Tell the professional.
    pub pending_terms: Vec<&'static str>,
    /// What the record lacks before a signing link can be sent: cpf, birth_date.
    pub missing_for_links: Vec<&'static str>,
}

pub async fn record(server: &VisoCare, tool: &str, request: RecordProcedure) -> Result<RecordedProcedure, ToolError> {
    let user = &server.caller.user;

    let day = agenda::date_on(&request.date, &request.weekday)?;

    if day > scheduling::today()? {
        return Err(ToolError::refused(
            "not_performed_yet",
            "This day is still to come. Book it with book_appointment and record the procedure once performed.",
        ));
    }

    let price = request.price.as_deref().map(cents).transpose()?;
    check_length(request.title.as_deref(), LONGEST_TITLE)?;
    check_length(request.description.as_deref(), LONGEST_DESCRIPTION)?;

    let mut patient = patients::named(user, request.patient_id, &request.patient_name).await?;
    let pending_terms = documents::pending_terms(&patient).await?;
    let missing_for_links = registration::missing_for_links(&patient);

    // Judged only once no earlier call is found: a retry would otherwise be
    // refused for the visit it took itself.
    let visit = check_visit(user, &patient, day, request.appointment_id, request.is_another_visit).await;
    let write = server
        .write(tool, &request.request_key, RECORD_TYPE, Some(patient.id))
        .await?;

    if write.earlier().is_none() {
        visit?;
    }

    let performed = Performed {
        title: request.title,
        category: request.category,
        performed_on: day,
        description: request
            .description
            .map(|description| description.trim().to_owned())
            .filter(|description| !description.is_empty()),
        price,
        payment_method: request.payment_method,
        paid: request.paid,
        markers: None,
        appointment_id: request.appointment_id,
    };

    let mut recorded = None;
    let written = write
        .save(async {
            let (procedure, visit) = actions::record(user, &mut patient, performed).await?;
            let id = procedure.id;
            recorded = Some((procedure, Some(visit)));

            Ok(id)
        })
        .await?;

    let (procedure, visit) = match (&written, recorded) {
        (Written::Now(_), Some(recorded)) => recorded,
        _ => earlier(written.id(), request.category, day, price).await?,
    };

    Ok(RecordedProcedure {
        procedure_id: procedure.id,
        already_recorded: matches!(written, Written::Before(_)),
        patient_id: patient.id,
        patient_name: patient.name,
        category: procedure.category.label(),
        day: procedure.procedure_date.into(),
        price: procedure.formatted_price(),
        paid: procedure.is_paid(),
        appointment_id: visit.as_ref().map(|visit| visit.id),
        visit_was_added: visit.is_some_and(|visit| visit.origin == AppointmentOrigin::AutoFromProcedure),
        has_consent_term: procedure_agreements::document_view(procedure.category).is_some(),
        title: procedure.title,
        pending_terms,
        missing_for_links,
    })
}

/// The visit named must be able to take the procedure, and a visit nobody
/// named must not be overlooked, or the patient shows up twice that day.
async fn check_visit(
    user: &User,
    patient: &Patient,
    day: civil::Date,
    appointment_id: Option<i64>,
    is_another_visit: bool,
) -> Result<(), ToolError> {
    let open = Appointment::query()
        .filter(Appointment::for_user(user))
        .filter(Appointment::patient_id.eq(patient.id))
        .filter(Appointment::scheduled_on.eq(day))
        .filter(Appointment::procedure_id.is_null())
        .get()
        .await?;
    let mut open = open.iter().filter(|visit| !visit.is_cancelled());

    match appointment_id {
        Some(id) if open.any(|visit| visit.id == id) => Ok(()),
        Some(_) => Err(ToolError::refused(
            "visit_unavailable",
            "This is not a visit of this patient on that day that can take a procedure: it may be cancelled or have \
             one already. Read the day again with get_agenda.",
        )),
        None if !is_another_visit && open.next().is_some() => Err(ToolError::refused(
            "visit_on_that_day",
            "The patient has a visit that day with no procedure recorded. Send its appointment_id from get_agenda, \
             or is_another_visit as true if the professional says this was a different one.",
        )),
        None => Ok(()),
    }
}

/// What an earlier call with the same key recorded, unless it was something
/// else.
async fn earlier(
    id: i64,
    category: ProcedureCategory,
    day: civil::Date,
    price: Option<i32>,
) -> Result<(Procedure, Option<Appointment>), ToolError> {
    let procedure = Procedure::find(id)
        .await?
        .filter(|procedure| {
            procedure.category == category && procedure.procedure_date == day && procedure.price == price
        })
        .ok_or_else(ToolError::key_used)?;
    let visit = Appointment::query()
        .filter(Appointment::procedure_id.eq(id))
        .first()
        .await?;

    Ok((procedure, visit))
}

fn cents(price: &str) -> Result<i32, ToolError> {
    money::cents_from(price)
        .ok_or_else(|| ToolError::refused("invalid_price", "Write the price in reais, such as 1.500,00."))
}

fn check_length(text: Option<&str>, longest: usize) -> Result<(), ToolError> {
    if text.is_none_or(|text| text.chars().count() <= longest) {
        return Ok(());
    }

    Err(ToolError::refused(
        "text_too_long",
        "The title takes at most 255 characters and the description 5000.",
    ))
}
