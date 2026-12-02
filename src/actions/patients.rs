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
