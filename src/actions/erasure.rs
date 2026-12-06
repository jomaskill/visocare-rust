//! Destroying a patient's records once the law no longer requires them.
//!
//! This is the one sanctioned way past the append-only signature evidence:
//! the rows go through a bulk query, which skips the model hooks that refuse
//! every other delete. A tombstone stays behind so a verification code printed
//! on a document years ago is answered "destroyed as the law allows" rather
//! than "never existed".

use laravel::db::{self, Json};
use laravel::model::create;

use crate::models::{Appointment, AppointmentRemoval, Patient, PatientErasure, SignatureEvent, User};
use crate::support::{retention, storage};

/// Someone tried to destroy a record the clinic is still required to keep.
///
/// Inside the retention window an erasure request does not override the duty
/// to hold the record (LGPD art. 16, I).
#[derive(Debug, thiserror::Error)]
#[error("Os documentos assinados de {name} devem ser guardados até {until}. Arquive o paciente em vez de excluí-lo.")]
pub struct PatientRecordsAreRetained {
    pub name: String,
    pub until: String,
}

/// The patient has events exported to Google Calendar. The PHP purge queues
/// their deletion; this app has no Google Calendar client yet, and erasing the
/// rows first would lose the only record of which events to delete.
#[derive(Debug, thiserror::Error)]
#[error("O paciente #{patient_id} tem eventos no Google Agenda que precisam ser apagados antes.")]
pub struct PatientHasGoogleCalendarEvents {
    pub patient_id: i64,
}

/// Erases the patient, their signature evidence and the archived PDFs, and
/// leaves a `PatientErasure` in their place. Everything else the patient owns
/// goes with the row through the database's cascades.
pub async fn purge(patient: Patient, erased_by: Option<&User>) -> laravel::Result<PatientErasure> {
    let retention_ended_at = retention::ends_for(&patient).await?;

    if let Some(until) = retention_ended_at.filter(|ends_at| *ends_at > laravel::now().timestamp()) {
        return Err(PatientRecordsAreRetained {
            name: patient.name,
            until: until.strftime("%d/%m/%Y").to_string(),
        }
        .into());
    }

    if has_google_calendar_events(&patient).await? {
        return Err(PatientHasGoogleCalendarEvents { patient_id: patient.id }.into());
    }

    let events = SignatureEvent::query()
        .filter(SignatureEvent::patient_id.eq(patient.id))
        .order_by(SignatureEvent::id)
        .get()
        .await?;

    for event in &events {
        if !event.storage_disk.trim().is_empty() && !event.storage_path.trim().is_empty() {
            storage::delete_document(&event.storage_disk, &event.storage_path).await?;
        }
    }

    let verification_codes: Vec<String> = events.iter().map(|event| event.verification_code.clone()).collect();
    let mut document_hashes: Vec<String> = Vec::new();

    for event in &events {
        if !document_hashes.contains(&event.document_sha256) {
            document_hashes.push(event.document_sha256.clone());
        }
    }

    db::transaction(async |_| {
        let erasure = create!(PatientErasure {
            patient_id: patient.id,
            retention_ended_at: retention_ended_at,
            erased_at: laravel::now(),
            erased_by_user_id: erased_by.map(|user| user.id),
            verification_codes: Json(verification_codes),
            document_hashes: Json(document_hashes),
        })
        .await?;

        SignatureEvent::query()
            .filter(SignatureEvent::patient_id.eq(patient.id))
            .delete()
            .await?;

        Patient::query().filter(Patient::id.eq(patient.id)).delete().await?;

        Ok(erasure)
    })
    .await
}

pub async fn has_google_calendar_events(patient: &Patient) -> laravel::Result<bool> {
    let exported = Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .filter(Appointment::google_event_id.is_not_null())
        .exists()
        .await?;

    let removed = AppointmentRemoval::query()
        .filter(AppointmentRemoval::patient_id.eq(patient.id))
        .filter(AppointmentRemoval::google_event_id.is_not_null())
        .exists()
        .await?;

    Ok(exported || removed)
}
