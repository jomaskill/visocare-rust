use laravel::db::Json;
use laravel::model::{BelongsTo, Changes, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::models::{
    GuardianRelationship, Patient, PatientAgreementType, ProcedureCategory, ProfessionalCouncil, User,
};
use crate::support::identity;
use crate::support::signatures::{self, TEMPLATE_VERSION, archiver, electronic_means_terms, verification_code};
use crate::support::storage::DOCUMENTS;
use crate::support::ulid::Ulid;

/// One electronic signature and the evidence gathered the moment it happened.
///
/// A document signed by two people is two rows sharing one `document_sha256`.
/// Identity is a snapshot, never re-read from the patient, so correcting a
/// record later cannot rewrite history. Rows are append-only: the model
/// refuses every update and delete, and the patient key restricts deletes, so
/// the only way past is a deliberate bulk query in the sanctioned purge.
#[model(hooks)]
pub struct SignatureEvent {
    pub id: i64,
    pub ulid: Ulid,
    pub verification_code: String,
    pub signable_type: String,
    pub signable_id: i64,
    pub patient_id: Option<i64>,
    pub user_id: Option<i64>,
    pub operator_user_id: Option<i64>,
    pub signer_role: SignerRole,
    pub signer_name: String,
    pub signer_cpf: Option<String>,
    pub signer_birth_date: Option<civil::Date>,
    pub signer_council: Option<ProfessionalCouncil>,
    pub signer_registry: Option<String>,
    /// Who a legal guardian signed for (Código Civil art. 5º).
    pub represented_name: Option<String>,
    pub represented_cpf: Option<String>,
    pub represented_birth_date: Option<civil::Date>,
    pub guardian_relationship: Option<GuardianRelationship>,
    pub document_type: String,
    pub document_subtype: Option<String>,
    pub document_version: String,
    pub document_sha256: String,
    pub document_byte_size: i32,
    pub storage_disk: String,
    pub storage_path: String,
    pub signature_image_sha256: Option<String>,
    /// What the signer's document was built from, so an edit between signing
    /// and finalising is detectable.
    pub signed_content_sha256: Option<String>,
    pub signing_channel: SigningChannel,
    pub link_fingerprint: Option<String>,
    pub link_expires_at: Option<Timestamp>,
    pub link_issuance_id: Option<i64>,
    pub identity_challenge: IdentityChallengeOutcome,
    pub identity_challenge_fields: Option<Json<Vec<String>>>,
    #[default]
    pub identity_challenge_attempts: i16,
    pub identity_attested_by_user_id: Option<i64>,
    pub identity_document_type: Option<IdentityDocumentType>,
    pub accepted_terms_key: Option<String>,
    pub accepted_terms_version: Option<String>,
    pub accepted_terms_hash: Option<String>,
    pub accepted_terms_text: Option<String>,
    pub signer_standing_terms_accepted_at: Option<Timestamp>,
    pub signer_standing_terms_version: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    #[default]
    pub provenance: SignatureProvenance,
    pub supersedes_id: Option<i64>,
    pub signed_at: Timestamp,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub patient: BelongsTo<Option<Patient>>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to(foreign_key = "operator_user_id")]
    pub operator: BelongsTo<Option<User>>,
    #[belongs_to(foreign_key = "identity_attested_by_user_id")]
    pub identity_attested_by: BelongsTo<Option<User>>,
}

impl SignatureEvent {
    pub const MORPH_TYPE: &str = r"App\Models\SignatureEvent";

    /// Whether the signature meets the "avançada" bar of Lei 14.063/2020 art.
    /// 4º, II — the one place the application may make that claim.
    ///
    /// That law governs dealings with public bodies, so the bar is the
    /// standard the evidence is built to meet, not the governing law. What
    /// binds the parties is MP 2.200-2/2001 art. 10 § 2º, hence the recorded
    /// acceptance of the electronic means. Backfilled evidence never qualifies:
    /// a hash computed long after the fact proves nothing about the signing.
    pub fn is_advanced(&self) -> bool {
        self.provenance == SignatureProvenance::Live
            && self.accepted_terms_version.is_some()
            && (self.signing_channel == SigningChannel::InClinic || self.identity_challenge.is_verified())
    }

    /// "Ana Clara Silva" -> "Ana C. S."
    pub fn masked_signer_name(&self) -> String {
        mask_name(&self.signer_name)
    }

    /// The person signed for, masked the same way the signer is.
    pub fn masked_represented_name(&self) -> Option<String> {
        self.represented_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .map(mask_name)
    }

    pub fn masked_cpf(&self) -> Option<String> {
        self.signer_cpf.as_deref().and_then(identity::mask)
    }

    /// `CRO MG-069427`, when the signer is a registered professional.
    pub fn formatted_signer_registry(&self) -> Option<String> {
        let council = self.signer_council?;
        let registry = self
            .signer_registry
            .as_deref()
            .filter(|registry| !registry.trim().is_empty())?;

        Some(council.formatted_registration(registry))
    }

    /// `XXXX-XXXX-XXXX`, so it can be read out loud without losing your place.
    pub fn formatted_verification_code(&self) -> String {
        verification_code::format(&self.verification_code)
    }

    pub fn verification_url(&self) -> String {
        archiver::verification_url(&self.verification_code)
    }

    /// The document's name as the agreement screens title it, falling back to
    /// the raw type for one this app no longer knows.
    pub fn document_label(&self) -> String {
        if self.document_type == "procedure" {
            return match self
                .document_subtype
                .as_deref()
                .and_then(from_column::<ProcedureCategory>)
            {
                Some(category) => format!("Termo de Consentimento — {}", category.label()),
                None => "Termo de Consentimento".to_owned(),
            };
        }

        from_column::<PatientAgreementType>(&self.document_type)
            .map_or_else(|| self.document_type.clone(), |kind| agreement_label(kind).to_owned())
    }
}

/// Evidence is append-only: a row that can be edited after the fact proves
/// nothing. Bulk query writes skip hooks, which is how the sanctioned purge of
/// a patient past retention removes rows.
impl Hooks for SignatureEvent {
    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        Err(SignatureEvidenceIsImmutable { id: self.id }.into())
    }

    async fn deleting(&self) -> laravel::Result<()> {
        Err(SignatureEvidenceIsImmutable { id: self.id }.into())
    }
}

#[derive(Debug, thiserror::Error)]
#[error(r"Signature evidence [App\Models\SignatureEvent#{id}] is append-only and cannot be modified or deleted.")]
pub struct SignatureEvidenceIsImmutable {
    pub id: i64,
}

fn from_column<T: serde::de::DeserializeOwned>(value: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(value.to_owned())).ok()
}

fn agreement_label(kind: PatientAgreementType) -> &'static str {
    match kind {
        PatientAgreementType::ImageAuthorization => "Autorização de Uso de Imagem",
        PatientAgreementType::Anamnese => "Anamnese",
        PatientAgreementType::ContratoPrestacaoServicos => "Contrato de Prestação de Serviços",
        PatientAgreementType::ContratoPagamentoAntecipado => "Contrato com Pagamento Antecipado",
        PatientAgreementType::DesistenciaInterrupcao => "Desistência / Interrupção de Tratamento",
    }
}

fn mask_name(name: &str) -> String {
    let mut parts = name.split_whitespace();

    let Some(first) = parts.next() else {
        return "—".to_owned();
    };

    let initials: Vec<String> = parts
        .filter_map(|part| part.chars().next())
        .map(|initial| format!("{}.", initial.to_uppercase()))
        .collect();

    format!("{first} {}", initials.join(" ")).trim_end().to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SignerRole {
    Patient,
    Professional,
    Witness,
    LegalGuardian,
}

impl SignerRole {
    pub fn label(self) -> &'static str {
        match self {
            Self::Patient => "Paciente",
            Self::Professional => "Profissional responsável",
            Self::Witness => "Testemunha",
            Self::LegalGuardian => "Responsável legal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SigningChannel {
    InClinic,
    PublicLink,
    AuthenticatedSession,
}

impl SigningChannel {
    pub fn label(self) -> &'static str {
        match self {
            Self::InClinic => "Presencial, no dispositivo da clínica",
            Self::PublicLink => "Remoto, por link de assinatura",
            Self::AuthenticatedSession => "No sistema, em sessão autenticada do profissional",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum IdentityChallengeOutcome {
    Verified,
    PartiallyVerified,
    Declared,
    AttestedInPerson,
    AuthenticatedUser,
    NotApplicable,
    Unknown,
}

impl IdentityChallengeOutcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Verified => "Identificação conferida com o cadastro",
            Self::PartiallyVerified => "Identificação parcialmente conferida com o cadastro",
            Self::Declared => "Identificação declarada pelo signatário",
            Self::AttestedInPerson => {
                "Identidade conferida presencialmente pelo profissional, mediante documento oficial com foto"
            }
            Self::AuthenticatedUser => "Profissional autenticado na plataforma, com aceite prévio do meio eletrônico",
            Self::NotApplicable => "Assinatura presencial, sem registro de conferência documental",
            Self::Unknown => "Sem registro de conferência de identidade",
        }
    }

    /// Whether the signer proved more than holding the link: data the clinic
    /// already held, a document checked in person, or an authenticated
    /// account. A declared identity proves none of that.
    pub fn is_verified(self) -> bool {
        matches!(
            self,
            Self::Verified | Self::PartiallyVerified | Self::AttestedInPerson | Self::AuthenticatedUser
        )
    }
}

/// The document a professional checked before attesting a signer's identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum IdentityDocumentType {
    Rg,
    Cnh,
    Passaporte,
    Outro,
}

impl IdentityDocumentType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rg => "RG",
            Self::Cnh => "CNH",
            Self::Passaporte => "Passaporte",
            Self::Outro => "Outro documento oficial com foto",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum SignatureProvenance {
    Live,
    Backfilled,
}

impl SignatureProvenance {
    pub fn label(self) -> &'static str {
        match self {
            Self::Live => "Evidências registradas no momento da assinatura",
            Self::Backfilled => "Registro de evidências criado retroativamente",
        }
    }
}

#[factory(SignatureEvent)]
pub struct SignatureEventFactory;

impl SignatureEventFactory {
    /// A patient's in-clinic signature on an image authorization. The signable
    /// is a `PatientAgreement` id with no row behind it until agreements are
    /// ported; morph columns carry no foreign key.
    fn definition(fake: &mut Faker) -> impl IntoCreate<SignatureEvent> {
        let bytes = format!("%PDF-1.4 arquivo assinado {}", fake.uuid());

        create!(SignatureEvent {
            ulid: Ulid::generate(),
            verification_code: verification_code::random(),
            signable_type: r"App\Models\PatientAgreement",
            signable_id: fake.number(1..=99_999),
            patient: Patient::factory(),
            signer_role: SignerRole::Patient,
            signer_name: fake.name(),
            signer_cpf: "529.982.247-25",
            signer_birth_date: civil::date(1990, 5, 17),
            document_type: "image_authorization",
            document_version: TEMPLATE_VERSION,
            document_sha256: hex::encode(Sha256::digest(&bytes)),
            document_byte_size: bytes.len() as i32,
            storage_disk: DOCUMENTS,
            storage_path: format!("user_test/patients/test/agreements/agreement_{}.pdf", fake.uuid()),
            signature_image_sha256: signatures::hash("fake-signature"),
            signing_channel: SigningChannel::InClinic,
            identity_challenge: IdentityChallengeOutcome::NotApplicable,
            accepted_terms_key: electronic_means_terms::KEY,
            accepted_terms_version: electronic_means_terms::CURRENT_VERSION,
            accepted_terms_hash: signatures::hash(electronic_means_terms::CURRENT_TEXT),
            accepted_terms_text: electronic_means_terms::CURRENT_TEXT,
            ip_address: fake.ipv4(),
            user_agent: "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)",
            provenance: SignatureProvenance::Live,
            signed_at: laravel::now(),
        })
    }

    /// Signed remotely, with the cadastral challenge passed.
    pub fn through_public_link(self) -> Self {
        self.state(|event, _| {
            event
                .signing_channel(SigningChannel::PublicLink)
                .link_fingerprint(signatures::hash("fake-signed-link"))
                .link_expires_at(laravel::now() + 7.days())
                .identity_challenge(IdentityChallengeOutcome::Verified)
                .identity_challenge_fields(Json(vec!["cpf".to_owned(), "birth_date".to_owned()]))
        })
    }

    /// Evidence reconstructed after the fact, which never counts as advanced.
    pub fn backfilled(self) -> Self {
        self.state(|event, _| {
            event
                .provenance(SignatureProvenance::Backfilled)
                .identity_challenge(IdentityChallengeOutcome::Unknown)
                .accepted_terms_key(None::<String>)
                .accepted_terms_version(None::<String>)
                .accepted_terms_hash(None::<String>)
                .accepted_terms_text(None::<String>)
                .ip_address(None::<String>)
                .user_agent(None::<String>)
                .signature_image_sha256(None::<String>)
        })
    }

    pub fn professional(self) -> Self {
        self.state(|event, _| {
            event
                .signer_role(SignerRole::Professional)
                .signer_council(ProfessionalCouncil::Cro)
                .signer_registry("MG-069427")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_masked_to_initials() {
        assert_eq!(mask_name("Ana Clara Silva"), "Ana C. S.");
        assert_eq!(mask_name("  ana   clara  "), "ana C.");
        assert_eq!(mask_name("Ana"), "Ana");
        assert_eq!(mask_name("José élvio"), "José É.");
        assert_eq!(mask_name("   "), "—");
    }

    #[test]
    fn only_proven_identities_count_as_verified() {
        assert!(IdentityChallengeOutcome::Verified.is_verified());
        assert!(IdentityChallengeOutcome::AttestedInPerson.is_verified());
        assert!(!IdentityChallengeOutcome::Declared.is_verified());
        assert!(!IdentityChallengeOutcome::NotApplicable.is_verified());
    }
}
