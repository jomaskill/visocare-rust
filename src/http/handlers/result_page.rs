use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::patients::{GalleryPhoto, gallery};
use crate::models::{
    Patient, PhotoLabel, Procedure, ProcedureCategory, ProcedurePhoto, ResultPage, ResultPageBlocker, User,
};
use crate::support::returns::ReturnProjection;
use crate::support::{dates, scheduling};

pub mod identity;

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
}

#[derive(Serialize)]
struct ReturnEntry {
    category: ProcedureCategory,
    name: &'static str,
    date: String,
    due: bool,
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
        });
    }

    let today = scheduling::today()?;
    let returns = ReturnProjection::for_patient(patient, None)
        .await?
        .into_iter()
        .map(|projection| ReturnEntry {
            category: projection.category,
            name: name_of(projection.category),
            date: dates::spelled_out(projection.expected_return),
            due: projection.is_overdue(today),
        })
        .collect();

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
