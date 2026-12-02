use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, civil};
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::models::{Patient, PatientContact, PatientFollowUpStatus, PhotoLabel, Procedure, ProcedureCategory, User};
use crate::rules::Cpf;
use crate::support::address::Uf;
use crate::support::{dates, legal_time, whatsapp};

pub mod contacts;
pub mod follow_up;

#[laravel::input(fills = Patient)]
#[validate(authenticated)]
pub struct NewPatient {
    #[validate(required.message("Informe o nome do paciente."), max_length(255))]
    pub name: String,
    #[validate(max_length(50))]
    pub phone: Option<String>,
    #[validate(max_length(14), Cpf)]
    pub cpf: Option<String>,
    #[validate(
        date.message("Informe uma data de nascimento válida."),
        before_today.message("A data de nascimento deve ser anterior a hoje."),
    )]
    pub birth_date: Option<civil::Date>,
    #[validate(max_length(9))]
    pub cep: Option<String>,
    #[validate(max_length(255))]
    pub logradouro: Option<String>,
    #[validate(max_length(20))]
    pub numero: Option<String>,
    #[validate(max_length(100))]
    pub complemento: Option<String>,
    #[validate(max_length(100))]
    pub bairro: Option<String>,
    #[validate(max_length(100))]
    pub cidade: Option<String>,
    #[fill(skip)]
    #[validate(invalid = "Selecione uma UF válida.")]
    pub uf: Option<Uf>,
    #[validate(max_length(2000))]
    pub notes: Option<String>,
}

#[laravel::query]
#[derive(Serialize)]
pub struct PatientFilters {
    #[validate(max_length(100))]
    pub busca: Option<String>,
    pub filtro: Option<PatientFilter>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PatientFilter {
    All,
    Archived,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PatientRow {
    id: i64,
    name: String,
    initial: String,
    phone: Option<String>,
    follow_up_status: &'static str,
    follow_up_label: &'static str,
    last_contacted: Option<String>,
    next_contact: Option<String>,
    whatsapp_url: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PatientFilters>,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Pacientes").hidden_from_robots());

    let scope = match filters.filtro {
        Some(PatientFilter::Archived) => Patient::archived_for(&user),
        _ => Patient::for_user(&user),
    };

    let search = filters.busca.as_deref().map(str::trim).filter(|term| !term.is_empty());

    let patients = Patient::query()
        .filter(scope)
        .filter(search.map(Patient::matching))
        .order_by(Patient::name)
        .paginate(20)
        .await?
        .appends(&filters)
        .map(row);

    Ok(inertia::render(
        "patients/Index",
        props! {
            patients,
            filters => props! {
                search => search.unwrap_or_default(),
                filter => filters.filtro.unwrap_or(PatientFilter::All),
            },
            followUpStatuses => PatientFollowUpStatus::ALL.map(|status| json!({ "value": status.value(), "label": status.label() })),
        },
    ))
}

/// The patient's record: who they are and the clinical timeline, newest
/// procedure first.
pub async fn show(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title(&patient.name).hidden_from_robots());

    let procedures: Vec<_> = patient
        .procedures()
        .with(Procedure::photos)
        .order_by(Procedure::procedure_date.desc())
        .order_by(Procedure::id.desc())
        .get()
        .await?
        .into_iter()
        .map(timeline_entry)
        .collect();

    let contacts: Vec<_> = patient
        .contacts()
        .order_by(PatientContact::created_at.desc())
        .order_by(PatientContact::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|contact| ContactEntry {
            logged_at: local_moment(contact.created_at),
            id: contact.id,
            body: contact.body,
        })
        .collect();

    Ok(inertia::render(
        "patients/Show",
        props! {
            patient => props! {
                id => patient.id,
                name => patient.name.clone(),
                initial => initial(&patient.name),
                phone => patient.phone.clone(),
                cpf => patient.cpf.clone(),
                address => patient.full_address(),
                notes => patient.notes.clone(),
                whatsappUrl => whatsapp_url(&patient),
            },
            procedures,
            contacts,
        },
    ))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TimelineEntry {
    id: i64,
    title: String,
    category: ProcedureCategory,
    category_label: &'static str,
    price: Option<String>,
    date: String,
    description: Option<String>,
    photos: Vec<PhotoCount>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ContactEntry {
    id: i64,
    body: String,
    logged_at: Option<String>,
}

#[derive(Serialize)]
struct PhotoCount {
    label: PhotoLabel,
    name: &'static str,
    count: usize,
}

fn timeline_entry(procedure: Procedure) -> TimelineEntry {
    let photos = PhotoLabel::ALL
        .into_iter()
        .map(|label| PhotoCount {
            label,
            name: label.label(),
            count: procedure.photos.iter().filter(|photo| photo.label == label).count(),
        })
        .filter(|tally| tally.count > 0)
        .collect();

    TimelineEntry {
        id: procedure.id,
        category: procedure.category,
        category_label: procedure.category.label(),
        price: procedure.formatted_price(),
        date: dates::long(procedure.procedure_date),
        description: procedure.description,
        title: procedure.title,
        photos,
    }
}

/// The PHP app sends the professional to the new patient's page; until that
/// page is ported, they stay on the list...
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewPatient>,
) -> laravel::Result<Redirect> {
    if input.birth_date.is_some_and(|born| born < civil::date(1900, 1, 1)) {
        invalid!(birth_date => "Informe uma data de nascimento válida.");
    }

    let slug = Patient::unique_slug(&input.name, &user, None).await?;

    let uf = input.uf.map(Uf::code);

    create!(Patient {
        user: &user,
        slug: slug,
        uf: uf,
        ..input
    })
    .await?;

    inertia::flash("toast", "Paciente cadastrado!")?;

    Ok(Redirect::back())
}

fn row(patient: Patient) -> PatientRow {
    PatientRow {
        whatsapp_url: whatsapp_url(&patient),
        id: patient.id,
        initial: initial(&patient.name),
        name: patient.name,
        phone: patient.phone,
        follow_up_status: patient.follow_up_status.value(),
        follow_up_label: patient.follow_up_status.label(),
        last_contacted: patient.last_contacted_at.and_then(local_moment),
        next_contact: patient
            .follow_up_contact_on
            .map(|day| day.strftime("%d/%m/%Y").to_string()),
    }
}

fn initial(name: &str) -> String {
    name.chars()
        .next()
        .map(|first| first.to_uppercase().collect())
        .unwrap_or_default()
}

fn whatsapp_url(patient: &Patient) -> Option<String> {
    patient
        .phone
        .as_deref()
        .and_then(whatsapp::usable_digits)
        .map(|digits| whatsapp::url(&digits, whatsapp::GREETING))
}

/// `07/09/2026 19:30`, in Brasília time.
fn local_moment(moment: Timestamp) -> Option<String> {
    let local = moment.in_tz(legal_time::TIMEZONE).ok()?;

    Some(local.format("%d/%m/%Y %H:%M").to_string())
}
