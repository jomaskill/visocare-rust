use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::patients::{GalleryPhoto, gallery};
use crate::http::handlers::procedure_products::{self, ProductEntry};
use crate::models::{
    Appointment, Patient, PhotoLabel, Procedure, ProcedureCategory, ProcedurePhoto, ResultPage, ResultPageBlocker,
    ReturnRequest, User,
};
use crate::support::returns::ReturnProjection;
use crate::support::{dates, scheduling};

pub mod identity;
pub mod return_requests;

/// A link that still works, with the patient it belongs to and the
/// professional who handed it over.
pub(super) struct Visit {
    page: ResultPage,
    patient: Patient,
    professional: User,
}

impl Visit {
    /// Links of archived patients stop working, as their other public pages
    /// do.
    async fn resolve(token: &str) -> laravel::Result<Self> {
        let page = ResultPage::query()
            .filter(ResultPage::token.eq(token))
            .filter(ResultPage::live())
            .filter(ResultPage::patient.exists_where(Patient::deleted_at.is_null()))
            .first_or_fail()
            .await?;

        let patient = Patient::find_or_fail(page.patient_id).await?;
        let professional = patient.user().first_or_fail().await?;

        Ok(Self {
            page,
            patient,
            professional,
        })
    }

    fn step(&self, session: &Session) -> laravel::Result<Step> {
        // The record may have lost its CPF or birth date since the link was
        // created, and an empty field must never pass the check...
        if ResultPageBlocker::of(&self.patient, scheduling::today()?).is_some() {
            return Ok(Step::Unavailable);
        }

        Ok(match session.get(&self.session_key()).unwrap_or(false) {
            true => Step::Open,
            false => Step::Identity,
        })
    }

    fn remember_identity(&self, session: &Session) {
        session.put(&self.session_key(), true);
    }

    /// Replacing a link makes a new page, so its visitor proves who they are
    /// again.
    fn session_key(&self) -> String {
        format!("result_page.{}", self.page.id)
    }

    async fn record_opening(&mut self) -> laravel::Result<()> {
        let now = laravel::now().timestamp();
        let page = &mut self.page;
        let first_opened_at = page.first_opened_at.unwrap_or(now);

        update!(page {
            first_opened_at: Some(first_opened_at),
            last_opened_at: Some(now),
        })
        .await
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Step {
    Unavailable,
    Identity,
    Open,
}

/// What the patient sees once they have proved who they are. Prices,
/// clinical notes, marking photos and documents stay with the professional.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    patient_name: String,
    procedures: Vec<ProcedureEntry>,
    returns: Vec<ReturnEntry>,
}

#[derive(Serialize)]
struct ProcedureEntry {
    id: i64,
    name: &'static str,
    date: String,
    photos: Vec<GalleryPhoto>,
    products: Vec<ProductEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReturnEntry {
    category: ProcedureCategory,
    name: &'static str,
    date: String,
    due: bool,
    /// `4 de agosto de 2026 às 14:30`, once the visit is on the agenda.
    booked_for: Option<String>,
    /// The patient asked to come back and is waiting for an answer.
    requested: bool,
}

/// "Meu Resultado", opened by the patient from the link alone. Until they
/// prove who they are the page names only the professional.
pub async fn show(Params(token): Params<String>, session: Session) -> laravel::Result<Page> {
    let mut visit = Visit::resolve(&token).await?;
    let step = visit.step(&session)?;

    let record = match step {
        Step::Open => {
            visit.record_opening().await?;

            Some(record(&visit.patient).await?)
        }
        Step::Identity | Step::Unavailable => None,
    };

    head::merge(Head::new().title("Meu Resultado").hidden_from_robots());

    Ok(inertia::render(
        "result-pages/Show",
        props! {
            step,
            token,
            professional => props! {
                name => visit.professional.name.clone(),
                registration => visit.professional.professional_registration(),
            },
            record,
        },
    ))
}

async fn record(patient: &Patient) -> laravel::Result<Record> {
    let performed = patient
        .procedures()
        .with(Procedure::photos)
        .with(Procedure::products)
        .order_by(Procedure::procedure_date.desc())
        .order_by(Procedure::id.desc())
        .get()
        .await?;

    let mut procedures = Vec::with_capacity(performed.len());

    for procedure in performed {
        let mut photos: Vec<&ProcedurePhoto> = procedure
            .photos
            .iter()
            .filter(|photo| photo.label != PhotoLabel::Marking)
            .collect();
        photos.sort_by_key(|photo| photo.id);

        procedures.push(ProcedureEntry {
            id: procedure.id,
            name: name_of(procedure.category),
            date: dates::spelled_out(procedure.procedure_date),
            photos: gallery(photos).await?,
            products: procedure_products::entries(&procedure.products),
        });
    }

    let today = scheduling::today()?;
    let requested: Vec<ProcedureCategory> = ReturnRequest::query()
        .filter(ReturnRequest::patient_id.eq(patient.id))
        .filter(ReturnRequest::open())
        .get()
        .await?
        .into_iter()
        .map(|request| request.category)
        .collect();
    let mut returns = Vec::new();

    for projection in ReturnProjection::for_patient(patient, None).await? {
        returns.push(ReturnEntry {
            category: projection.category,
            name: name_of(projection.category),
            date: dates::spelled_out(projection.expected_return),
            due: projection.is_overdue(today),
            booked_for: match booked_return(patient, projection.category).await? {
                Some(appointment) => Some(moment_of(&appointment)?),
                None => None,
            },
            requested: requested.contains(&projection.category),
        });
    }

    Ok(Record {
        patient_name: patient.name.clone(),
        procedures,
        returns,
    })
}

/// The category rather than the procedure's title, which the professional
/// writes for themselves and may hold clinical detail.
fn name_of(category: ProcedureCategory) -> &'static str {
    match category {
        ProcedureCategory::Other => "Procedimento",
        category => category.label(),
    }
}

/// The patient's next visit for the category that is still to happen.
async fn booked_return(patient: &Patient, category: ProcedureCategory) -> laravel::Result<Option<Appointment>> {
    Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .filter(Appointment::category.eq(category))
        .filter(Appointment::scheduled_on.ge(scheduling::today()?))
        .filter(Appointment::outcome.is_null())
        .order_by(Appointment::scheduled_on)
        .order_by(Appointment::starts_at)
        .first()
        .await
}

fn moment_of(appointment: &Appointment) -> laravel::Result<String> {
    let day = dates::spelled_out(appointment.scheduled_on);

    Ok(match appointment.local_time()? {
        Some(time) => format!("{day} às {time}"),
        None => day,
    })
}
