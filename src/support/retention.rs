//! How long a signed document has to be kept before it may be destroyed.
//!
//! Clinical records — anamnese and the consent forms that belong to the
//! prontuário — are kept for at least twenty years (Lei 13.787/2018 art. 6º;
//! Resolução CFO-91/2009). Contracts follow the general civil prescription of
//! ten years (Código Civil art. 205). These floors are why LGPD art. 16, I
//! keeps a patient's records even when someone asks for them to be deleted.

use laravel::db::Condition;
use laravel::prelude::*;
use laravel::time::{Dates, Timestamp};

use crate::models::{Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, User};

pub const CLINICAL_YEARS: i64 = 20;
pub const CONTRACT_YEARS: i64 = 10;

/// Patients holding at least one signed document still inside its retention
/// period, archived patients included.
pub fn holds_retained_records() -> Condition {
    let now = laravel::now();
    let clinical_cutoff = now.minus(CLINICAL_YEARS.years()).timestamp();
    let contract_cutoff = now.minus(CONTRACT_YEARS.years()).timestamp();

    let clinical = PatientAgreement::kind.is_in(PatientAgreementType::CLINICAL);

    let patient_documents = PatientAgreement::query()
        .filter(
            (clinical.clone() & PatientAgreement::signed_at.gt(clinical_cutoff))
                | (!clinical & PatientAgreement::signed_at.gt(contract_cutoff)),
        )
        .select_column(PatientAgreement::patient_id);

    let consent_terms = ProcedureAgreement::query()
        .filter(ProcedureAgreement::signed_at.gt(clinical_cutoff))
        .select_column(ProcedureAgreement::procedure_id);

    let procedures_with_consent = Procedure::query()
        .filter(Procedure::id.is_in(consent_terms))
        .select_column(Procedure::patient_id);

    Patient::id.is_in(patient_documents) | Patient::id.is_in(procedures_with_consent)
}

/// How many of the professional's patients still hold records the clinic
/// must keep. Deleting the account would leave those records with nobody
/// responsible for them.
pub async fn retained_patient_count(user: &User) -> laravel::Result<u64> {
    Patient::query()
        .filter(Patient::user_id.eq(user.id))
        .filter(holds_retained_records())
        .count()
        .await
}

/// The last moment any of the patient's signed documents may be destroyed,
/// or `None` when they hold none.
pub async fn ends_for(patient: &Patient) -> laravel::Result<Option<Timestamp>> {
    let agreements = PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .filter(PatientAgreement::signed_at.is_not_null())
        .get()
        .await?;

    let procedures = Procedure::query()
        .filter(Procedure::patient_id.eq(patient.id))
        .select_column(Procedure::id);

    let consent_terms = ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure_id.is_in(procedures))
        .filter(ProcedureAgreement::signed_at.is_not_null())
        .get()
        .await?;

    let patient_documents = agreements.iter().filter_map(|agreement| {
        let years = if PatientAgreementType::CLINICAL.contains(&agreement.kind) {
            CLINICAL_YEARS
        } else {
            CONTRACT_YEARS
        };

        agreement.signed_at.map(|signed_at| signed_at.plus(years.years()))
    });

    let consents = consent_terms
        .iter()
        .filter_map(|term| term.signed_at.map(|signed_at| signed_at.plus(CLINICAL_YEARS.years())));

    Ok(patient_documents.chain(consents).max())
}
