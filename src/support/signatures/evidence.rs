//! The append-only evidence row written for one signature.
//!
//! The accepted-terms wording is stored verbatim alongside its hash, so the
//! record stands on its own even if the wording is later revised. The
//! signature image is hashed apart from the PDF, so swapping the agreement's
//! `signature_data` column is detectable without re-reading the archive.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::db::Json;
use laravel::model::create;
use laravel::time::{Timestamp, civil};
use sha2::{Digest, Sha256};

use super::archiver::{Seal, SignedArchive};
use super::{TEMPLATE_VERSION, terms_text};
use crate::models::{
    GuardianRelationship, IdentityChallengeOutcome, IdentityDocumentType, Patient, PatientAgreement,
    ProcedureAgreement, ProfessionalCouncil, SignatureEvent, SignatureProvenance, SignerRole, SigningChannel, User,
};

const MAX_USER_AGENT_CHARS: usize = 512;

/// Everything a signature records, gathered where it happened.
///
/// Identity is a snapshot rather than a reference: the record is what the
/// signer was at the moment of signing, and correcting a cadastro afterwards
/// must not rewrite it.
#[derive(Clone, Debug)]
pub struct SignatureRequest<'a> {
    pub patient: &'a Patient,
    pub owner: &'a User,
    pub document_type: String,
    pub document_subtype: Option<String>,
    pub signature_data_uri: String,
    pub signer_role: SignerRole,
    pub signer_name: String,
    pub signer_cpf: Option<String>,
    pub signer_birth_date: Option<civil::Date>,
    pub signer_council: Option<ProfessionalCouncil>,
    pub signer_registry: Option<String>,
    pub channel: SigningChannel,
    /// Starts as `Unknown`, which never counts as a verified identity, so a
    /// caller that forgets to say how identity was checked claims nothing.
    pub identity_outcome: IdentityChallengeOutcome,
    pub operator_user_id: Option<i64>,
    pub link_fingerprint: Option<String>,
    pub link_issuance_id: Option<i64>,
    pub link_expires_at: Option<Timestamp>,
    pub challenged_fields: Option<Vec<String>>,
    pub identity_attempts: i16,
    pub terms_key: Option<String>,
    pub terms_version: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    /// What this signer's document was built from, if it can be hashed.
    pub signed_content_sha256: Option<String>,
    pub identity_attested_by_user_id: Option<i64>,
    pub identity_document_type: Option<IdentityDocumentType>,
    /// The professional's acceptance is standing rather than per document, so
    /// the event names when it was given and which version.
    pub standing_terms_accepted_at: Option<Timestamp>,
    pub standing_terms_version: Option<String>,
    /// When a legal guardian signs, the signer fields describe them and these
    /// describe the patient they signed for (Código Civil art. 5º).
    pub represented_name: Option<String>,
    pub represented_cpf: Option<String>,
    pub represented_birth_date: Option<civil::Date>,
    pub guardian_relationship: Option<GuardianRelationship>,
}

impl<'a> SignatureRequest<'a> {
    pub fn new(
        patient: &'a Patient,
        owner: &'a User,
        document_type: impl Into<String>,
        signature_data_uri: impl Into<String>,
        signer_role: SignerRole,
        signer_name: impl Into<String>,
        channel: SigningChannel,
    ) -> Self {
        Self {
            patient,
            owner,
            document_type: document_type.into(),
            document_subtype: None,
            signature_data_uri: signature_data_uri.into(),
            signer_role,
            signer_name: signer_name.into(),
            signer_cpf: None,
            signer_birth_date: None,
            signer_council: None,
            signer_registry: None,
            channel,
            identity_outcome: IdentityChallengeOutcome::Unknown,
            operator_user_id: None,
            link_fingerprint: None,
            link_issuance_id: None,
            link_expires_at: None,
            challenged_fields: None,
            identity_attempts: 0,
            terms_key: None,
            terms_version: None,
            ip_address: None,
            user_agent: None,
            signed_content_sha256: None,
            identity_attested_by_user_id: None,
            identity_document_type: None,
            standing_terms_accepted_at: None,
            standing_terms_version: None,
            represented_name: None,
            represented_cpf: None,
            represented_birth_date: None,
            guardian_relationship: None,
        }
    }
}

/// The agreement row a signature event belongs to, by the class name the PHP
/// app stores in `signable_type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signable {
    PatientAgreement(i64),
    ProcedureAgreement(i64),
}

impl Signable {
    pub const PATIENT_AGREEMENT: &str = r"App\Models\PatientAgreement";
    pub const PROCEDURE_AGREEMENT: &str = r"App\Models\ProcedureAgreement";

    pub fn morph_type(self) -> &'static str {
        match self {
            Self::PatientAgreement(_) => Self::PATIENT_AGREEMENT,
            Self::ProcedureAgreement(_) => Self::PROCEDURE_AGREEMENT,
        }
    }

    pub fn id(self) -> i64 {
        match self {
            Self::PatientAgreement(id) | Self::ProcedureAgreement(id) => id,
        }
    }
}

impl From<&PatientAgreement> for Signable {
    fn from(agreement: &PatientAgreement) -> Self {
        Self::PatientAgreement(agreement.id)
    }
}

impl From<&ProcedureAgreement> for Signable {
    fn from(agreement: &ProcedureAgreement) -> Self {
        Self::ProcedureAgreement(agreement.id)
    }
}

/// The request names a terms version that was never on offer, so there is no
/// wording to store with it.
#[derive(Debug, thiserror::Error)]
#[error("Signature terms [{key}] have no version [{version}].")]
pub struct UnknownTermsVersion {
    pub key: String,
    pub version: String,
}

/// Records the signer's evidence against the archived document, under the
/// identifiers printed inside it. `supersedes` is the event of the version
/// this signature replaces.
pub async fn record(
    request: &SignatureRequest<'_>,
    archive: &SignedArchive,
    signable: impl Into<Signable>,
    signed_at: Timestamp,
    supersedes: Option<&SignatureEvent>,
) -> laravel::Result<SignatureEvent> {
    let seal = Seal {
        ulid: archive.ulid.clone(),
        verification_code: archive.verification_code.clone(),
    };

    insert(request, archive, seal, signable.into(), signed_at, supersedes).await
}

/// Records a second signer on the same archived bytes. The event gets
/// identifiers of its own, since one document signed by two people is two
/// rows sharing one `document_sha256`.
pub async fn record_co_signature(
    request: &SignatureRequest<'_>,
    archive: &SignedArchive,
    signable: impl Into<Signable>,
    signed_at: Timestamp,
) -> laravel::Result<SignatureEvent> {
    insert(request, archive, Seal::new().await?, signable.into(), signed_at, None).await
}

async fn insert(
    request: &SignatureRequest<'_>,
    archive: &SignedArchive,
    seal: Seal,
    signable: Signable,
    signed_at: Timestamp,
    supersedes: Option<&SignatureEvent>,
) -> laravel::Result<SignatureEvent> {
    let (terms_text, terms_hash) = accepted_terms(request)?;

    create!(SignatureEvent {
        ulid: seal.ulid,
        verification_code: seal.verification_code,
        signable_type: signable.morph_type(),
        signable_id: signable.id(),
        patient_id: request.patient.id,
        user_id: request.owner.id,
        operator_user_id: request.operator_user_id,
        signer_role: request.signer_role,
        signer_name: &request.signer_name,
        signer_cpf: request.signer_cpf.clone(),
        signer_birth_date: request.signer_birth_date,
        signer_council: request.signer_council,
        signer_registry: request.signer_registry.clone(),
        represented_name: request.represented_name.clone(),
        represented_cpf: request.represented_cpf.clone(),
        represented_birth_date: request.represented_birth_date,
        guardian_relationship: request.guardian_relationship,
        document_type: &request.document_type,
        document_subtype: request.document_subtype.clone(),
        document_version: TEMPLATE_VERSION,
        document_sha256: &archive.sha256,
        document_byte_size: i32::try_from(archive.byte_size)?,
        storage_disk: archive.disk,
        storage_path: &archive.path,
        signature_image_sha256: signature_image_sha256(&request.signature_data_uri),
        signed_content_sha256: request.signed_content_sha256.clone(),
        signing_channel: request.channel,
        link_fingerprint: request.link_fingerprint.clone(),
        link_issuance_id: request.link_issuance_id,
        link_expires_at: request.link_expires_at,
        identity_challenge: request.identity_outcome,
        identity_challenge_fields: request.challenged_fields.clone().map(Json),
        identity_challenge_attempts: request.identity_attempts,
        accepted_terms_key: request.terms_key.clone(),
        accepted_terms_version: request.terms_version.clone(),
        accepted_terms_hash: terms_hash,
        accepted_terms_text: terms_text,
        signer_standing_terms_accepted_at: request.standing_terms_accepted_at,
        signer_standing_terms_version: request.standing_terms_version.clone(),
        identity_attested_by_user_id: request.identity_attested_by_user_id,
        identity_document_type: request.identity_document_type,
        ip_address: request.ip_address.clone(),
        user_agent: request
            .user_agent
            .as_deref()
            .map(|agent| agent.chars().take(MAX_USER_AGENT_CHARS).collect::<String>()),
        provenance: SignatureProvenance::Live,
        supersedes_id: supersedes.map(|event| event.id),
        signed_at,
    })
    .await
}

/// The verbatim wording the signer accepted and its hash, or neither when the
/// request names no terms.
fn accepted_terms(request: &SignatureRequest<'_>) -> laravel::Result<(Option<String>, Option<String>)> {
    let (Some(key), Some(version)) = (&request.terms_key, &request.terms_version) else {
        return Ok((None, None));
    };

    let text = terms_text(key, version).ok_or_else(|| UnknownTermsVersion {
        key: key.clone(),
        version: version.clone(),
    })?;

    Ok((Some(text.to_owned()), Some(super::hash(text))))
}

/// The hash of the decoded PNG, not of the data URI wrapping it.
pub fn signature_image_sha256(data_uri: &str) -> Option<String> {
    let (_, encoded) = data_uri.split_once(',')?;
    let decoded = STANDARD.decode(encoded).ok()?;

    Some(hex::encode(Sha256::digest(decoded)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_is_hashed_without_its_data_uri_wrapper() {
        assert_eq!(
            signature_image_sha256("data:image/png;base64,YXNzaW5hdHVyYQ=="),
            Some(hex::encode(Sha256::digest(b"assinatura")))
        );
    }

    #[test]
    fn an_image_that_does_not_decode_has_no_hash() {
        assert_eq!(signature_image_sha256("assinatura"), None);
        assert_eq!(signature_image_sha256("data:image/png;base64,não é base64"), None);
    }

    #[test]
    fn signables_carry_the_php_class_names() {
        assert_eq!(
            Signable::PatientAgreement(7).morph_type(),
            r"App\Models\PatientAgreement"
        );
        assert_eq!(
            Signable::ProcedureAgreement(7).morph_type(),
            r"App\Models\ProcedureAgreement"
        );
        assert_eq!(Signable::ProcedureAgreement(7).id(), 7);
    }
}
