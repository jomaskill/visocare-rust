use laravel::time::Timestamp;
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

use super::error::ToolError;
use super::patients;
use crate::models::{
    Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement, ProcedureCategory, User,
};
use crate::support::legal_time::TIMEZONE;
use crate::support::signing_links::{self, ActiveLinks};

const BEFORE_FIRST_VISIT: [PatientAgreementType; 2] =
    [PatientAgreementType::Anamnese, PatientAgreementType::ImageAuthorization];

pub const CONSENT_TERM: &str = "Termo de consentimento";

#[derive(Deserialize, JsonSchema)]
pub struct GetPatientDocuments {
    /// The id search_patients or get_agenda gave.
    pub patient_id: i64,
}

#[derive(Serialize, JsonSchema)]
pub struct PatientDocuments {
    pub patient_id: i64,
    pub patient_name: String,
    /// What the record lacks before a signing link can be sent: cpf, birth_date.
    pub missing_for_links: Vec<&'static str>,
    pub documents: Vec<Document>,
}

#[derive(Serialize, JsonSchema)]
pub struct Document {
    pub title: String,
    pub status: DocumentStatus,
    /// YYYY-MM-DD.
    pub signed_on: Option<String>,
    /// Whether a link already sent can still be used to sign it.
    pub has_live_link: bool,
    /// The procedure a consent term is for.
    pub procedure: Option<ConsentedProcedure>,
}

#[derive(Serialize, JsonSchema)]
pub struct ConsentedProcedure {
    pub procedure_id: i64,
    pub category: &'static str,
    /// YYYY-MM-DD.
    pub date: String,
}

impl ConsentedProcedure {
    pub fn of(procedure: &Procedure) -> Self {
        Self {
            procedure_id: procedure.id,
            category: procedure.category.label(),
            date: procedure.procedure_date.to_string(),
        }
    }
}

#[derive(Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DocumentStatus {
    Signed,
    /// Waiting for the patient's signature.
    Pending,
    /// Unsigned, and no link can be sent until missing_for_links is filled in.
    MissingData,
}

/// The two terms every patient signs, the contracts the clinic has prepared,
/// and one consent term per procedure. A contract nobody prepared is left out:
/// not every patient needs one.
pub async fn read(user: &User, request: GetPatientDocuments) -> Result<PatientDocuments, ToolError> {
    let patient = patients::owned(user, request.patient_id).await?;
    let links = ActiveLinks::of(&[patient.id]).await?;
    let links_allowed = signing_links::links_allowed_for(&patient);

    let document = |title: &str, signed_at: Option<Timestamp>, document_type: &'static str, model_id: i64| {
        Ok::<_, laravel::Error>(Document {
            title: title.to_owned(),
            status: match signed_at {
                Some(_) => DocumentStatus::Signed,
                None if links_allowed => DocumentStatus::Pending,
                None => DocumentStatus::MissingData,
            },
            signed_on: signed_at.map(day).transpose()?,
            has_live_link: signed_at.is_none()
                && links
                    .share(patient.id, document_type, model_id, title)
                    .issuance
                    .is_some(),
            procedure: None,
        })
    };

    let mut documents = Vec::new();

    for kind in BEFORE_FIRST_VISIT {
        let signed_at = PatientAgreement::current(&patient, kind)
            .await?
            .and_then(|agreement| agreement.signed_at);

        documents.push(document(kind.label(), signed_at, kind.print_type(), patient.id)?);
    }

    for contract in contracts(&patient).await? {
        documents.push(document(
            contract.kind.label(),
            contract.signed_at,
            contract.kind.print_type(),
            contract.id,
        )?);
    }

    for (procedure, signed_at) in consents(&patient).await? {
        documents.push(Document {
            procedure: Some(ConsentedProcedure::of(&procedure)),
            ..document(CONSENT_TERM, signed_at, "procedure", procedure.id)?
        });
    }

    Ok(PatientDocuments {
        patient_id: patient.id,
        missing_for_links: if links_allowed {
            Vec::new()
        } else {
            patient.missing_challenge_fields()
        },
        patient_name: patient.name,
        documents,
    })
}

/// The terms every patient signs before the first visit that this one hasn't.
pub async fn unsigned_terms(patient: &Patient) -> laravel::Result<Vec<PatientAgreementType>> {
    let mut pending = Vec::new();

    for kind in BEFORE_FIRST_VISIT {
        let signed = PatientAgreement::current(patient, kind)
            .await?
            .is_some_and(|agreement| agreement.is_signed());

        if !signed {
            pending.push(kind);
        }
    }

    Ok(pending)
}

/// The names of those terms.
pub async fn pending_terms(patient: &Patient) -> laravel::Result<Vec<&'static str>> {
    Ok(unsigned_terms(patient)
        .await?
        .into_iter()
        .map(PatientAgreementType::label)
        .collect())
}

pub async fn contracts(patient: &Patient) -> laravel::Result<Vec<PatientAgreement>> {
    PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .filter(PatientAgreement::superseded_at.is_null())
        .filter(!PatientAgreement::kind.is_in(PatientAgreementType::CLINICAL))
        .order_by(PatientAgreement::id.desc())
        .get()
        .await
}

/// Each procedure that has a consent term, latest first, with when the term
/// was signed.
pub async fn consents(patient: &Patient) -> laravel::Result<Vec<(Procedure, Option<Timestamp>)>> {
    let procedures = Procedure::query()
        .filter(Procedure::patient_id.eq(patient.id))
        .filter(Procedure::category.ne(ProcedureCategory::Other))
        .order_by(Procedure::procedure_date.desc())
        .order_by(Procedure::id.desc())
        .get()
        .await?;

    let procedure_ids: Vec<i64> = procedures.iter().map(|procedure| procedure.id).collect();
    let agreements = ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure_id.is_in(&procedure_ids))
        .filter(ProcedureAgreement::superseded_at.is_null())
        .get()
        .await?;

    Ok(procedures
        .into_iter()
        .map(|procedure| {
            let signed_at = agreements
                .iter()
                .filter(|agreement| agreement.procedure_id == procedure.id)
                .max_by_key(|agreement| (agreement.version, agreement.id))
                .and_then(|agreement| agreement.signed_at);

            (procedure, signed_at)
        })
        .collect())
}

fn day(moment: Timestamp) -> laravel::Result<String> {
    Ok(moment.in_tz(TIMEZONE)?.date().to_string())
}
