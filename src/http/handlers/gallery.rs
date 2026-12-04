use laravel::auth::Authenticated;
use laravel::db::Condition;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{Patient, PhotoLabel, Procedure, ProcedureCategory, User};
use crate::support::{dates, storage};

/// Before and after are what make a procedure's documentation complete.
const REQUIRED: [PhotoLabel; 2] = [PhotoLabel::Before, PhotoLabel::After];

#[laravel::query]
#[derive(Serialize)]
pub struct GalleryFilters {
    #[validate(max_length(100))]
    pub busca: Option<String>,
    pub filtro: Option<GalleryFilter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum GalleryFilter {
    All,
    Pending,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Documentation {
    Complete,
    Partial,
    Empty,
}

impl Documentation {
    fn of(procedure: &Procedure) -> Self {
        let has = |label| procedure.photos.iter().any(|photo| photo.label == label);

        if REQUIRED.into_iter().all(has) {
            Self::Complete
        } else if procedure.photos.iter().any(|photo| shows(procedure, photo.label)) {
            Self::Partial
        } else {
            Self::Empty
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Complete => "Completo",
            Self::Partial => "Parcial",
            Self::Empty => "Sem fotos",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocumentationRow {
    id: i64,
    patient_id: i64,
    patient_name: String,
    patient_initial: String,
    title: String,
    category: ProcedureCategory,
    category_label: &'static str,
    date: String,
    status: Documentation,
    status_label: &'static str,
    filled_slots: usize,
    required_slots: usize,
    slots: Vec<Slot>,
    photos: Vec<GalleryPhoto>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Slot {
    label: PhotoLabel,
    name: &'static str,
    count: usize,
    required: bool,
    photo_url: Option<String>,
}

#[derive(Serialize)]
struct GalleryPhoto {
    url: String,
    label: PhotoLabel,
    name: &'static str,
}

/// Every procedure of the professional's active patients, the ones still
/// missing photos first, so the page works as a to-do list. The PHP page
/// has no pagination and neither does this one: the summary counts need
/// every row anyway.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<GalleryFilters>,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Documentação fotográfica").hidden_from_robots());

    let search = filters.busca.as_deref().map(str::trim).filter(|term| !term.is_empty());
    let filter = filters.filtro.unwrap_or(GalleryFilter::All);

    let mut procedures: Vec<_> = Procedure::query()
        .with(Procedure::patient)
        .with(Procedure::photos)
        .filter(Procedure::patient.exists_where(Patient::for_user(&user)))
        .filter(search.map(matching))
        .order_by(Procedure::procedure_date.desc())
        .order_by(Procedure::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|procedure| {
            let documentation = Documentation::of(&procedure);
            (procedure, documentation)
        })
        .collect();

    procedures.sort_by_key(|(_, documentation)| *documentation == Documentation::Complete);

    let count = |wanted: fn(Documentation) -> bool| procedures.iter().filter(|(_, doc)| wanted(*doc)).count();
    let summary = props! {
        total => procedures.len(),
        pending => count(|doc| doc != Documentation::Complete),
        complete => count(|doc| doc == Documentation::Complete),
        empty => count(|doc| doc == Documentation::Empty),
    };

    let mut rows = Vec::new();

    for (procedure, documentation) in procedures {
        let listed = match filter {
            GalleryFilter::All => true,
            GalleryFilter::Pending => documentation != Documentation::Complete,
            GalleryFilter::Complete => documentation == Documentation::Complete,
        };

        if listed {
            rows.push(row(procedure, documentation).await?);
        }
    }

    Ok(inertia::render(
        "gallery/Index",
        props! {
            procedures => rows,
            summary => summary,
            filters => props! {
                search => search.unwrap_or_default(),
                filter,
            },
        },
    ))
}

/// The procedure's title or the patient's name containing the term.
fn matching(term: &str) -> Condition {
    Procedure::title.contains(term) | Procedure::patient.exists_where(Patient::name_like(term))
}

/// The slots a procedure is documented in. Only botulinum toxin has a
/// 15-day return, so other procedures neither show nor count that photo.
fn slots_of(category: ProcedureCategory) -> Vec<PhotoLabel> {
    let mut labels = vec![PhotoLabel::Before, PhotoLabel::Marking, PhotoLabel::After];

    if category == ProcedureCategory::BotulinumToxin {
        labels.push(PhotoLabel::FollowUp15Days);
    }

    labels
}

fn shows(procedure: &Procedure, label: PhotoLabel) -> bool {
    slots_of(procedure.category).contains(&label)
}

async fn row(mut procedure: Procedure, documentation: Documentation) -> laravel::Result<DocumentationRow> {
    let position = |label| PhotoLabel::ALL.iter().position(|known| *known == label);

    procedure.photos.sort_by_key(|photo| (position(photo.label), photo.id));

    let mut photos = Vec::new();

    for photo in procedure.photos.iter().filter(|photo| shows(&procedure, photo.label)) {
        photos.push(GalleryPhoto {
            url: storage::photo_link(&photo.storage_path).await?,
            label: photo.label,
            name: photo.label.label(),
        });
    }

    let slots: Vec<_> = slots_of(procedure.category)
        .into_iter()
        .map(|label| Slot {
            label,
            name: label.label(),
            count: photos.iter().filter(|photo| photo.label == label).count(),
            required: REQUIRED.contains(&label),
            photo_url: photos
                .iter()
                .find(|photo| photo.label == label)
                .map(|photo| photo.url.clone()),
        })
        .collect();

    Ok(DocumentationRow {
        id: procedure.id,
        patient_id: procedure.patient_id,
        patient_initial: procedure
            .patient
            .name
            .chars()
            .next()
            .map(|first| first.to_uppercase().collect())
            .unwrap_or_default(),
        patient_name: procedure.patient.name.clone(),
        category: procedure.category,
        category_label: procedure.category.label(),
        date: dates::long(procedure.procedure_date),
        status: documentation,
        status_label: documentation.label(),
        filled_slots: slots.iter().filter(|slot| slot.required && slot.count > 0).count(),
        required_slots: REQUIRED.len(),
        title: procedure.title,
        slots,
        photos,
    })
}
