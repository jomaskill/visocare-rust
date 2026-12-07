use std::collections::HashSet;

use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp, civil};
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::http::handlers::procedure_returns;
use crate::models::{Patient, PatientContact, PatientFollowUpStatus, PhotoLabel, Procedure, ProcedureCategory, User};
use crate::rules::Cpf;
use crate::support::address::Uf;
use crate::support::returns::{self, ReturnIntervals, ReturnProjection};
use crate::support::{dates, legal_time, storage, whatsapp};

pub mod agreements;
pub mod archive;
pub mod contacts;
pub mod follow_up;
pub mod photos;
pub mod procedures;
pub mod prontuario;

/// The patient form, both when registering a patient and when editing one.
#[laravel::input(fills = Patient)]
#[validate(authenticated)]
pub struct PatientDetails {
    #[validate(required.message("Informe o nome do paciente."), max_length(255).message("O campo nome não deve conter mais de :max caracteres."))]
    pub name: String,
    #[validate(max_length(50).message("O campo telefone não deve conter mais de :max caracteres."))]
    pub phone: Option<String>,
    #[validate(max_length(14).message("O campo :attribute não deve conter mais de :max caracteres."), Cpf)]
    pub cpf: Option<String>,
    #[validate(
        date.message("Informe uma data de nascimento válida."),
        before_today.message("A data de nascimento deve ser anterior a hoje."),
    )]
    pub birth_date: Option<civil::Date>,
    #[validate(max_length(9).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub cep: Option<String>,
    #[validate(max_length(255).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub logradouro: Option<String>,
    #[validate(max_length(20).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub numero: Option<String>,
    #[validate(max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub complemento: Option<String>,
    #[validate(max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub bairro: Option<String>,
    #[validate(max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub cidade: Option<String>,
    #[fill(skip)]
    #[validate(invalid = "Selecione uma UF válida.")]
    pub uf: Option<Uf>,
    #[validate(max_length(2000).message("O campo :attribute não deve conter mais de :max caracteres."))]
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
    PendingDocs,
    OverdueReturn,
    ActivePlan,
    RecentProcedure,
    NoRecentActivity,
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
    return_badge: Option<ReturnBadge>,
    return_booking: Option<ReturnBooking>,
    docs_pending: bool,
    last_procedure: Option<String>,
    budgets: u64,
}

#[derive(Serialize)]
struct ReturnBadge {
    label: String,
    overdue: bool,
    days: Option<i32>,
    extra: usize,
}

/// What "Agendar retorno" prefills: the primary return's category, on its
/// expected day, or today once that day has passed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReturnBooking {
    category: ProcedureCategory,
    scheduled_on: String,
    scheduled_on_label: String,
}

impl ReturnBooking {
    fn for_return(projection: &ReturnProjection, today: civil::Date) -> Self {
        let day = projection.expected_return.max(today);

        Self {
            category: projection.category,
            scheduled_on: day.to_string(),
            scheduled_on_label: dates::day_and_month(day),
        }
    }
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<PatientFilters>,
) -> laravel::Result<Page> {
    head::merge(Head::new().title("Pacientes").hidden_from_robots());

    let today = laravel::now().in_tz(legal_time::TIMEZONE)?.date();
    let filter = filters.filtro.unwrap_or(PatientFilter::All);

    let scope = match filter {
        PatientFilter::Archived => Patient::archived_for(&user),
        _ => Patient::for_user(&user),
    };

    let search = filters.busca.as_deref().map(str::trim).filter(|term| !term.is_empty());

    let query = Patient::query()
        .filter(scope)
        .filter(search.map(Patient::matching))
        .with_count(Patient::treatment_plans)
        .with_max(Patient::procedures, Procedure::procedure_date);

    // PHP compares the date with `now()->subDays(n)`, a moment past midnight,
    // so the nth day back itself never counts...
    let query = match filter {
        PatientFilter::PendingDocs => query.filter(Patient::with_unsigned_documents()),
        PatientFilter::ActivePlan => query.filter(Patient::treatment_plans.exists()),
        PatientFilter::RecentProcedure => query.filter(Patient::treated_after(days_before(today, 30)?)),
        PatientFilter::NoRecentActivity => query.filter(!Patient::treated_after(days_before(today, 90)?)),
        PatientFilter::OverdueReturn => {
            let overdue = returns::overdue_patient_ids(&user, today).await?;

            query
                .filter(Patient::id.is_in(overdue.clone()))
                .in_order_of(Patient::id, overdue)
        }
        PatientFilter::All | PatientFilter::Archived => query,
    };

    let patients = query
        .order_by(Patient::name)
        .order_by(Patient::id)
        .paginate(20)
        .await?
        .appends(&filters);

    let listed: Vec<i64> = patients.items().iter().map(|patient| patient.id).collect();
    let intervals = ReturnIntervals::for_user(user.id).await?;
    let mut projections = ReturnProjection::for_patients(&listed, &intervals).await?;
    let docs_pending: HashSet<i64> = Patient::query()
        .filter(Patient::id.is_in(listed))
        .filter(Patient::with_unsigned_documents())
        .get()
        .await?
        .into_iter()
        .map(|patient| patient.id)
        .collect();

    let patients = patients.map(|patient| {
        let returns = projections.remove(&patient.id).unwrap_or_default();

        PatientRow {
            return_badge: ReturnProjection::label_for(&returns, today).map(|label| ReturnBadge {
                label: label.label,
                overdue: label.overdue,
                days: label.days,
                extra: label.extra,
            }),
            return_booking: ReturnProjection::primary(&returns, today)
                .map(|primary| ReturnBooking::for_return(primary, today)),
            docs_pending: docs_pending.contains(&patient.id),
            ..row(patient)
        }
    });

    Ok(inertia::render(
        "patients/Index",
        props! {
            patients,
            filters => props! {
                search => search.unwrap_or_default(),
                filter => filter,
            },
            followUpStatuses => PatientFollowUpStatus::ALL.map(|status| json!({ "value": status.value(), "label": status.label() })),
            today => today.to_string(),
        },
    ))
}

fn days_before(today: civil::Date, days: i64) -> laravel::Result<civil::Date> {
    Ok(today.checked_sub(days.days())?)
}

/// The patient's record: who they are and the clinical timeline, newest
/// procedure first.
pub async fn show(Authenticated(user): Authenticated<User>, patient: Patient) -> laravel::Result<Page> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    head::merge(Head::new().title(&patient.name).hidden_from_robots());

    let mut procedures = Vec::new();

    for procedure in patient
        .procedures()
        .with(Procedure::photos)
        .with(Procedure::returns)
        .order_by(Procedure::procedure_date.desc())
        .order_by(Procedure::id.desc())
        .get()
        .await?
    {
        procedures.push(timeline_entry(procedure).await?);
    }

    let contacts: Vec<_> = patient
        .contacts()
        .order_by(PatientContact::created_at.desc())
        .order_by(PatientContact::id.desc())
        .get()
        .await?
        .into_iter()
        .map(|contact| ContactEntry {
            logged_at: contact.created_at.and_then(local_moment),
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
            details => props! {
                name => patient.name.clone(),
                phone => patient.phone.clone().unwrap_or_default(),
                cpf => patient.cpf.clone().unwrap_or_default(),
                birth_date => patient.birth_date.map(|born| born.to_string()).unwrap_or_default(),
                cep => patient.cep.clone().unwrap_or_default(),
                logradouro => patient.logradouro.clone().unwrap_or_default(),
                numero => patient.numero.clone().unwrap_or_default(),
                complemento => patient.complemento.clone().unwrap_or_default(),
                bairro => patient.bairro.clone().unwrap_or_default(),
                cidade => patient.cidade.clone().unwrap_or_default(),
                uf => patient.uf.clone().unwrap_or_default(),
                notes => patient.notes.clone().unwrap_or_default(),
            },
            procedures,
            contacts,
            followUp => props! {
                status => patient.follow_up_status,
                contactOn => patient.follow_up_contact_on.map(|day| day.to_string()).unwrap_or_default(),
                statuses => PatientFollowUpStatus::ALL.map(|status| json!({ "value": status.value(), "label": status.label() })),
            },
            today => laravel::now().in_tz(legal_time::TIMEZONE)?.date().to_string(),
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
    gallery: Vec<GalleryPhoto>,
    returns: Vec<procedure_returns::ReturnEntry>,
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

/// A photo as the gallery and the before/after slider show it.
#[derive(Serialize)]
struct GalleryPhoto {
    url: String,
    label: PhotoLabel,
    name: &'static str,
}

async fn timeline_entry(mut procedure: Procedure) -> laravel::Result<TimelineEntry> {
    procedure.photos.sort_by_key(|photo| photo.id);

    let mut gallery = Vec::with_capacity(procedure.photos.len());

    for photo in procedure.photos.iter() {
        gallery.push(GalleryPhoto {
            url: storage::photo_link(&photo.storage_path).await?,
            label: photo.label,
            name: photo.label.label(),
        });
    }

    let photos = PhotoLabel::ALL
        .into_iter()
        .map(|label| PhotoCount {
            label,
            name: label.label(),
            count: procedure.photos.iter().filter(|photo| photo.label == label).count(),
        })
        .filter(|tally| tally.count > 0)
        .collect();

    Ok(TimelineEntry {
        id: procedure.id,
        category: procedure.category,
        category_label: procedure.category.label(),
        price: procedure.formatted_price(),
        date: dates::long(procedure.procedure_date),
        description: procedure.description,
        title: procedure.title,
        returns: procedure_returns::entries(&procedure.returns),
        photos,
        gallery,
    })
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<PatientDetails>,
) -> laravel::Result<Redirect> {
    check_birth_date(&input)?;

    let slug = Patient::unique_slug(&input.name, &user, None).await?;

    let uf = input.uf.map(Uf::code);

    let patient = create!(Patient {
        user: &user,
        slug: slug,
        uf: uf,
        ..input
    })
    .await?;

    inertia::flash("toast", "Paciente cadastrado!")?;

    Ok(redirect!(show, &patient))
}

/// The slug stays as it was, so links to the patient keep working after a
/// rename.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut patient: Patient,
    Valid(input): Valid<PatientDetails>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(patient.is_active_for(&user), 404)?;

    check_birth_date(&input)?;

    let uf = input.uf.map(Uf::code);

    update!(patient { uf: uf, ..input }).await?;

    inertia::flash("toast", "Dados atualizados.")?;

    Ok(Redirect::back())
}

/// `before_today` catches the future; this catches typos like 1095.
fn check_birth_date(input: &PatientDetails) -> laravel::Result<()> {
    if input.birth_date.is_some_and(|born| born < civil::date(1900, 1, 1)) {
        invalid!(birth_date => "Informe uma data de nascimento válida.");
    }

    Ok(())
}

fn row(patient: Patient) -> PatientRow {
    PatientRow {
        whatsapp_url: whatsapp_url(&patient),
        return_badge: None,
        return_booking: None,
        docs_pending: false,
        last_procedure: patient.procedures.max(Procedure::procedure_date).map(dates::short),
        budgets: patient.treatment_plans.count(),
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
