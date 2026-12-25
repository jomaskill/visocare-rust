use laravel::db;
use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::http::handlers::patients::PatientDetails;
use crate::models::{Patient, PatientContact, PatientFollowUpStatus, User};
use crate::support::address::Uf;

pub async fn register(user: &User, details: PatientDetails) -> laravel::Result<Patient> {
    let slug = Patient::unique_slug(&details.name, user, None).await?;
    let uf = details.uf.map(Uf::code);

    create!(Patient {
        user: user,
        slug: slug,
        uf: uf,
        ..details
    })
    .await
}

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

/// Takes a patient out of daily use without destroying their records.
///
/// Contact details, which serve the relationship rather than the record, are
/// scrubbed. Name, CPF and date of birth stay: they identify whose prontuário
/// the retained signed documents are, and the law keeps those for years
/// (Lei 13.787/2018 art. 6º; LGPD art. 16, I).
pub async fn archive(patient: &mut Patient, archived_by: &User) -> laravel::Result<()> {
    db::transaction(async |_| {
        patient.contacts().delete().await?;

        update!(patient {
            phone: None::<String>,
            notes: None::<String>,
            cep: None::<String>,
            logradouro: None::<String>,
            numero: None::<String>,
            complemento: None::<String>,
            bairro: None::<String>,
            cidade: None::<String>,
            uf: None::<String>,
            last_contacted_at: None::<Timestamp>,
            anonymised_at: laravel::now(),
            archived_by_user_id: archived_by.id,
            deleted_at: laravel::now(),
        })
        .await?;

        Ok(())
    })
    .await
}
