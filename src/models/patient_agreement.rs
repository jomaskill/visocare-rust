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

impl PatientAgreement {
    /// The version of a single-copy document in force: the newest one no later
    /// signature has replaced, signed or not.
    pub async fn current(patient: &Patient, kind: PatientAgreementType) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::patient_id.eq(patient.id))
            .filter(Self::kind.eq(kind))
            .filter(Self::superseded_at.is_null())
            .order_by(Self::version.desc())
            .order_by(Self::id.desc())
            .first()
            .await
    }

    pub fn is_signed(&self) -> bool {
        self.signed_at.is_some()
    }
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

    pub fn label(self) -> &'static str {
        match self {
            Self::ImageAuthorization => "Autorização de Uso de Imagem",
            Self::Anamnese => "Anamnese",
            Self::ContratoPrestacaoServicos => "Contrato de Prestação de Serviços",
            Self::ContratoPagamentoAntecipado => "Contrato com Pagamento Antecipado",
            Self::DesistenciaInterrupcao => "Desistência / Interrupção de Tratamento",
        }
    }

    /// The `type` segment the document uses on the print and public signing
    /// routes.
    pub fn print_type(self) -> &'static str {
        match self {
            Self::ImageAuthorization => "image-authorization",
            Self::Anamnese => "anamnese",
            Self::ContratoPrestacaoServicos => "contrato-prestacao-servicos",
            Self::ContratoPagamentoAntecipado => "contrato-pagamento-antecipado",
            Self::DesistenciaInterrupcao => "desistencia-interrupcao",
        }
    }

    /// Where the clinic fills the document in and takes the signature.
    pub fn form_path(self, patient_id: i64) -> String {
        let form = match self {
            Self::ContratoPrestacaoServicos => "contrato-servicos",
            other => other.print_type(),
        };

        format!("/patients/{patient_id}/agreements/{form}")
    }

    /// The template the document is written in. It extends whichever layout
    /// the caller names: the on-screen preview, or the signed PDF's.
    pub fn document_view(self) -> &'static str {
        match self {
            Self::ImageAuthorization => "agreements.patient.image-authorization",
            Self::Anamnese => "agreements.patient.anamnese",
            Self::ContratoPrestacaoServicos => "agreements.patient.contrato-prestacao-servicos",
            Self::ContratoPagamentoAntecipado => "agreements.patient.contrato-pagamento-antecipado",
            Self::DesistenciaInterrupcao => "agreements.patient.desistencia-interrupcao",
        }
    }

    /// The filename stem the signed PDF is archived under.
    pub fn filename_prefix(self) -> &'static str {
        match self {
            Self::ImageAuthorization => "autorizacao_imagem",
            Self::Anamnese => "anamnese",
            Self::ContratoPrestacaoServicos => "contrato_servicos",
            Self::ContratoPagamentoAntecipado => "contrato_pagamento_antecipado",
            Self::DesistenciaInterrupcao => "desistencia_interrupcao",
        }
    }

    /// Only the prepaid contract may be held several times at once, one per
    /// procedure being paid off; re-signing any other type supersedes it.
    pub fn allows_multiple(self) -> bool {
        self == Self::ContratoPagamentoAntecipado
    }

    /// The contracts carry figures only the clinic can state, so the clinic
    /// fills them in before the patient signs; the questionnaires the patient
    /// fills in.
    pub fn requires_clinic_draft(self) -> bool {
        !matches!(self, Self::Anamnese | Self::ImageAuthorization)
    }

    /// The questionnaires are "assinada", the contracts "assinado".
    pub fn signed_word(self) -> &'static str {
        match self {
            Self::Anamnese | Self::ImageAuthorization => "Assinada",
            _ => "Assinado",
        }
    }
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
