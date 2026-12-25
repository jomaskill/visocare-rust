use std::collections::HashMap;

use laravel::prelude::*;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use super::error::ToolError;
use crate::models::{Appointment, Patient, Procedure, User};
use crate::support::{scheduling, signing_links};

const PER_PAGE: usize = 20;

#[derive(Deserialize, JsonSchema)]
pub struct SearchPatients {
    /// All or part of the patient's name. Accents and capitals don't matter.
    /// Leave it out to list every active patient.
    pub name: Option<String>,
    /// From 1, each with up to 20 patients in alphabetical order. The first
    /// when omitted.
    pub page: Option<i64>,
}

#[derive(Serialize, JsonSchema)]
pub struct FoundPatients {
    pub patients: Vec<FoundPatient>,
    /// How many patients there are in all pages. Only zero without a name
    /// means the professional has no active patients.
    pub total: i64,
    pub page: i64,
    pub pages: i64,
}

/// Enough to tell namesakes apart, and no more.
#[derive(Serialize, JsonSchema)]
pub struct FoundPatient {
    pub patient_id: i64,
    pub name: String,
    /// Only the area code and last digits.
    pub phone_hint: Option<String>,
    pub last_procedure: Option<LastProcedure>,
    /// The date of the next visit booked, as YYYY-MM-DD.
    pub next_visit_on: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct LastProcedure {
    pub category: String,
    /// YYYY-MM-DD.
    pub date: String,
}

pub async fn search(user: &User, search: SearchPatients) -> Result<FoundPatients, ToolError> {
    let words = words(search.name.as_deref().unwrap_or_default());

    if words.iter().map(String::len).sum::<usize>() == 1 {
        return Err(ToolError::refused(
            "name_too_short",
            "Give at least two letters of the patient's name, or leave the name out to list every patient.",
        ));
    }

    let page = search.page.unwrap_or(1);
    let skipped = page
        .checked_sub(1)
        .and_then(|before| usize::try_from(before).ok())
        .ok_or_else(|| ToolError::refused("invalid_page", "Pages are numbered from 1."))?
        .saturating_mul(PER_PAGE);

    // Compared here because the database tells "Jose" from "José".
    let mut matches: Vec<Patient> = Patient::query()
        .filter(Patient::for_user(user))
        .get()
        .await?
        .into_iter()
        .filter(|patient| {
            let name = folded(&patient.name);

            words.iter().all(|word| name.contains(word))
        })
        .collect();

    matches.sort_by_cached_key(|patient| (folded(&patient.name), patient.id));

    let total = matches.len();
    let matches: Vec<Patient> = matches.into_iter().skip(skipped).take(PER_PAGE).collect();

    let ids: Vec<i64> = matches.iter().map(|patient| patient.id).collect();
    let mut last_procedures = last_procedures(&ids).await?;
    let mut next_visits = next_visits(user, &ids).await?;

    let patients = matches
        .into_iter()
        .map(|patient| FoundPatient {
            patient_id: patient.id,
            phone_hint: signing_links::mask_phone(patient.phone.as_deref()),
            last_procedure: last_procedures.remove(&patient.id),
            next_visit_on: next_visits.remove(&patient.id),
            name: patient.name,
        })
        .collect();

    Ok(FoundPatients {
        patients,
        total: total as i64,
        page,
        pages: total.div_ceil(PER_PAGE) as i64,
    })
}

/// The professional's patient, still in daily use. Somebody else's is refused
/// as if it did not exist.
pub async fn owned(user: &User, patient_id: i64) -> Result<Patient, ToolError> {
    Patient::query()
        .filter(Patient::for_user(user))
        .filter(Patient::id.eq(patient_id))
        .first()
        .await?
        .ok_or_else(|| {
            ToolError::refused(
                "patient_not_found",
                "No active patient has this id. Find the patient with search_patients.",
            )
        })
}

/// The professional's patient, provided the name Claude sends is theirs. The
/// name is also what lets the professional read whom a write is about.
pub async fn named(user: &User, patient_id: i64, name: &str) -> Result<Patient, ToolError> {
    let patient = owned(user, patient_id).await?;

    if folded(patient.name.trim()) != folded(name.trim()) {
        return Err(ToolError::refused(
            "patient_mismatch",
            "This id belongs to a patient with another name. Find the patient again with search_patients.",
        ));
    }

    Ok(patient)
}

async fn last_procedures(patient_ids: &[i64]) -> laravel::Result<HashMap<i64, LastProcedure>> {
    let procedures = Procedure::query()
        .filter(Procedure::patient_id.is_in(patient_ids))
        .order_by(Procedure::procedure_date.asc())
        .order_by(Procedure::id.asc())
        .get()
        .await?;

    // Ascending, so the latest one is the one kept.
    Ok(procedures
        .into_iter()
        .map(|procedure| {
            (
                procedure.patient_id,
                LastProcedure {
                    category: procedure.category.label().to_owned(),
                    date: procedure.procedure_date.to_string(),
                },
            )
        })
        .collect())
}

async fn next_visits(user: &User, patient_ids: &[i64]) -> laravel::Result<HashMap<i64, String>> {
    let visits = Appointment::query()
        .filter(Appointment::for_user(user) & Appointment::upcoming(scheduling::today()?))
        .filter(Appointment::patient_id.is_in(patient_ids))
        .order_by(Appointment::scheduled_on.desc())
        .get()
        .await?;

    // Descending, so the soonest one is the one kept.
    Ok(visits
        .into_iter()
        .map(|visit| (visit.patient_id, visit.scheduled_on.to_string()))
        .collect())
}

pub fn words(name: &str) -> Vec<String> {
    folded(name).split_whitespace().map(str::to_owned).collect()
}

pub fn folded(name: &str) -> String {
    name.ascii().to_lowercase()
}
