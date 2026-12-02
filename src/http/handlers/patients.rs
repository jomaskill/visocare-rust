use laravel::auth::Authenticated;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Dates;
use serde::{Deserialize, Serialize};

use crate::models::{Patient, User};
use crate::support::legal_time;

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
        },
    ))
}

fn row(patient: Patient) -> PatientRow {
    PatientRow {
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
