//! Destroying a patient's records once the law no longer requires them.
//!
//! This is the one sanctioned way past the append-only signature evidence:
//! the rows go through a bulk query, which skips the model hooks that refuse
//! every other delete. A tombstone stays behind so a verification code printed
//! on a document years ago is answered "destroyed as the law allows" rather
//! than "never existed".

use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::jobs::google_calendar::DeleteGoogleEventsForErasedPatient;
use crate::models::{
    Appointment, AppointmentRemoval, GoogleCalendarConnection, McpCall, Patient, PatientAgreement, PatientErasure,
    Procedure, ProcedureAgreement, ProcedurePhoto, SignatureEvent, TreatmentPlan, User,
};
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

/// Erases the patient, their photos, their signature evidence and the PDFs of
/// their documents, signed or not, and leaves a `PatientErasure` in their
/// place. Everything else the patient owns goes with the row through the
/// database's cascades. The patient's events in Google Agenda are deleted by
/// jobs queued once the erasure commits.
///
/// The rows are the only record of where the files are, so a file that cannot
/// be deleted stops the erasure with every row in place. Deleting a file that
/// is already gone succeeds, so running it again picks up where it stopped.
pub async fn purge(patient: Patient, erased_by: Option<&User>) -> laravel::Result<PatientErasure> {
    let retention_ended_at = retention::ends_for(&patient).await?;

    if let Some(until) = retention_ended_at.filter(|ends_at| *ends_at > laravel::now().timestamp()) {
        return Err(PatientRecordsAreRetained {
            name: patient.name,
            until: until.strftime("%d/%m/%Y").to_string(),
        }
        .into());
    }

    let events = SignatureEvent::query()
        .filter(SignatureEvent::patient_id.eq(patient.id))
        .order_by(SignatureEvent::id)
        .get()
        .await?;

    for path in photo_paths(&patient).await? {
        storage::delete_photo(&path).await?;
    }

    for event in &events {
        if !event.storage_disk.trim().is_empty() && !event.storage_path.trim().is_empty() {
            storage::delete_document(&event.storage_disk, &event.storage_path).await?;
        }
    }

    for (disk, path) in agreement_files(&patient).await? {
        storage::delete_document(&disk, &path).await?;
    }

    let verification_codes: Vec<String> = events.iter().map(|event| event.verification_code.clone()).collect();
    let mut document_hashes: Vec<String> = Vec::new();

    for event in &events {
        if !document_hashes.contains(&event.document_sha256) {
            document_hashes.push(event.document_sha256.clone());
        }
    }

    let exported_events = exported_google_events(&patient).await?;
    let removed_events = removed_google_events(&patient).await?;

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

        // Deleting the patient clears `patient_id` here, but nothing ties the
        // record a call touched to the row that held it.
        update!(McpCall::query().filter(McpCall::patient_id.eq(patient.id)) {
            record_type: None::<String>,
            record_id: None::<i64>,
        })
        .await?;

        Patient::query().filter(Patient::id.eq(patient.id)).delete().await?;

        for deletion in exported_events {
            deletion.dispatch().await?;
        }

        for (user_id, event_ids) in removed_events {
            let calendar_id = GoogleCalendarConnection::query()
                .filter(GoogleCalendarConnection::user_id.eq(user_id))
                .first()
                .await?
                .and_then(|connection| connection.google_calendar_id);

            if let Some(calendar_id) = calendar_id {
                DeleteGoogleEventsForErasedPatient {
                    user_id,
                    calendar_id,
                    event_ids,
                }
                .dispatch()
                .await?;
            }
        }

        Ok(erasure)
    })
    .await
}

/// Every photo of the patient in the bucket: the ones taken at their procedures
/// and the ones their treatment plans are marked on.
async fn photo_paths(patient: &Patient) -> laravel::Result<Vec<String>> {
    let photos = ProcedurePhoto::query()
        .filter(ProcedurePhoto::procedure.exists_where(Procedure::patient_id.eq(patient.id)))
        .order_by(ProcedurePhoto::id)
        .get()
        .await?;
    let plans = TreatmentPlan::query()
        .filter(TreatmentPlan::patient_id.eq(patient.id))
        .order_by(TreatmentPlan::id)
        .get()
        .await?;

    let backgrounds = plans
        .iter()
        .filter_map(TreatmentPlan::background_in_bucket)
        .map(str::to_owned);

    Ok(photos
        .into_iter()
        .map(|photo| photo.storage_path)
        .filter(|path| !path.trim().is_empty())
        .chain(backgrounds)
        .collect())
}

/// The disk and path of every PDF the patient's agreements name. Most signed
/// ones are in the signature evidence too, but an unsigned contract's draft is
/// recorded nowhere else.
async fn agreement_files(patient: &Patient) -> laravel::Result<Vec<(String, String)>> {
    let documents = PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .order_by(PatientAgreement::id)
        .get()
        .await?;
    let consents = ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure.exists_where(Procedure::patient_id.eq(patient.id)))
        .order_by(ProcedureAgreement::id)
        .get()
        .await?;

    Ok(documents
        .into_iter()
        .map(|document| (document.storage_disk, document.storage_path))
        .chain(
            consents
                .into_iter()
                .map(|consent| (consent.storage_disk, consent.storage_path)),
        )
        .filter_map(|(disk, path)| {
            let path = path.filter(|path| !path.trim().is_empty())?;
            // Rows from before the disk was recorded live on the PHP app's default disk.
            let disk = disk
                .filter(|disk| !disk.trim().is_empty())
                .unwrap_or_else(|| storage::PHOTOS.to_owned());

            Some((disk, path))
        })
        .collect())
}

/// The patient's appointments exported to Google, one deletion per
/// professional and calendar. Read before the rows that name them are gone.
async fn exported_google_events(patient: &Patient) -> laravel::Result<Vec<DeleteGoogleEventsForErasedPatient>> {
    let appointments = Appointment::query()
        .filter(Appointment::patient_id.eq(patient.id))
        .filter(Appointment::google_event_id.is_not_null())
        .order_by(Appointment::id)
        .get()
        .await?;

    let mut deletions: Vec<DeleteGoogleEventsForErasedPatient> = Vec::new();

    for appointment in appointments {
        let calendar_id = appointment.google_calendar_id.unwrap_or_default();
        let event_id = appointment.google_event_id.unwrap_or_default();

        match deletions
            .iter_mut()
            .find(|deletion| deletion.user_id == appointment.user_id && deletion.calendar_id == calendar_id)
        {
            Some(deletion) => deletion.event_ids.push(event_id),
            None => deletions.push(DeleteGoogleEventsForErasedPatient {
                user_id: appointment.user_id,
                calendar_id,
                event_ids: vec![event_id],
            }),
        }
    }

    Ok(deletions)
}

/// The events of the patient's appointments already taken off the agenda,
/// grouped by professional. A removal does not record its calendar.
async fn removed_google_events(patient: &Patient) -> laravel::Result<Vec<(i64, Vec<String>)>> {
    let removals = AppointmentRemoval::query()
        .filter(AppointmentRemoval::patient_id.eq(patient.id))
        .filter(AppointmentRemoval::google_event_id.is_not_null())
        .order_by(AppointmentRemoval::id)
        .get()
        .await?;

    let mut removed: Vec<(i64, Vec<String>)> = Vec::new();

    for removal in removals {
        let event_id = removal.google_event_id.unwrap_or_default();

        match removed.iter_mut().find(|(user_id, _)| *user_id == removal.user_id) {
            Some((_, event_ids)) => event_ids.push(event_id),
            None => removed.push((removal.user_id, vec![event_id])),
        }
    }

    Ok(removed)
}
