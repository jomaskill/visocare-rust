use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::{Dates, civil};
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::models::{Patient, PatientFollowUpStatus, User};
use crate::rules::Cpf;
use crate::support::address::Uf;
use crate::support::{legal_time, whatsapp};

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
        whatsapp_url: patient
            .phone
            .as_deref()
            .and_then(whatsapp::usable_digits)
            .map(|digits| whatsapp::url(&digits, whatsapp::GREETING)),
        id: patient.id,
        initial: patient
            .name
            .chars()
            .next()
            .map(|first| first.to_uppercase().collect())
            .unwrap_or_default(),
        name: patient.name,
        phone: patient.phone,
        follow_up_status: patient.follow_up_status.value(),
        follow_up_label: patient.follow_up_status.label(),
        last_contacted: patient
            .last_contacted_at
            .and_then(|moment| moment.in_tz(legal_time::TIMEZONE).ok())
            .map(|local| local.format("%d/%m/%Y %H:%M").to_string()),
        next_contact: patient
            .follow_up_contact_on
            .map(|day| day.strftime("%d/%m/%Y").to_string()),
    }
}
