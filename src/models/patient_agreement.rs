use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Patient;

/// A document the patient signs at the clinic, outside any one procedure.
#[model]
pub struct PatientAgreement {
    pub id: i64,
    pub patient_id: i64,
    #[column("type")]
    pub kind: PatientAgreementType,
    pub form_data: Option<serde_json::Value>,
    pub signature_data: Option<String>,
    pub signed_at: Option<Timestamp>,
    pub storage_path: Option<String>,
    pub storage_url: Option<String>,
    pub document_sha256: Option<String>,
    pub storage_disk: Option<String>,
    #[default]
    pub version: i32,
    pub superseded_at: Option<Timestamp>,
    pub superseded_by_id: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub patient: BelongsTo<Patient>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PatientAgreementType {
    ImageAuthorization,
    Anamnese,
    ContratoPrestacaoServicos,
    ContratoPagamentoAntecipado,
    DesistenciaInterrupcao,
}

impl PatientAgreementType {
    /// The types that belong to the prontuário; the rest are contracts.
    pub const CLINICAL: [Self; 2] = [Self::ImageAuthorization, Self::Anamnese];
}

#[factory(PatientAgreement)]
pub struct PatientAgreementFactory;

impl PatientAgreementFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<PatientAgreement> {
        create!(PatientAgreement {
            patient: Patient::factory(),
            kind: PatientAgreementType::Anamnese,
        })
    }
}
