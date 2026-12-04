use laravel::db;
use laravel::model::{create, update};

use crate::models::{Patient, PatientContact, PatientFollowUpStatus};

/// Logs that the clinic reached out, and moves the patient to waiting for
/// their reply.
pub async fn record_contact(patient: &mut Patient, body: &str) -> laravel::Result<PatientContact> {
    db::transaction(async |_| {
        let contact = create!(PatientContact {
            patient: &*patient,
            body: body
        })
        .await?;

        update!(patient {
            last_contacted_at: laravel::now(),
            follow_up_status: PatientFollowUpStatus::AguardandoResposta,
        })
        .await?;

        Ok(contact)
    })
    .await
}

/// Removes a contact from the log. The patient's last contact falls back to
/// the newest one left, or to none.
pub async fn delete_contact(patient: &mut Patient, contact: PatientContact) -> laravel::Result<()> {
    db::transaction(async |_| {
        contact.delete().await?;

        let newest = PatientContact::query()
            .filter(PatientContact::patient_id.eq(patient.id))
            .order_by(PatientContact::created_at.desc())
            .order_by(PatientContact::id.desc())
            .first()
            .await?;

        update!(patient {
            last_contacted_at: newest.and_then(|contact| contact.created_at),
        })
        .await?;

        Ok(())
    })
    .await
}
