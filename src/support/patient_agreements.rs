//! Taking a signature on one of the patient's own documents, in the clinic.
//!
//! Every agreement form shares this: the professional's standing guards, who
//! signs when the patient is a minor, the evidence the request carries, the
//! on-screen preview, and the signing itself. Signing archives the rendered
//! PDF, records the evidence and versions the row rather than overwriting it,
//! so a superseded signature stays on record and stays printable.
//!
//! The contracts add the clinic's side: the CONTRATANTE must be identified by
//! CPF and address, and the clinic may prepare the document as an unsigned
//! draft and send the patient a link to sign that very draft. A contract the
//! professional counter-signs carries their signature from the moment it is
//! generated, and finalising it evidences both signers on the same bytes.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::{
    GuardianRelationship, IdentityChallengeOutcome, IdentityDocumentType, Patient, PatientAgreement,
    PatientAgreementType, PendingSignature, ProfessionalCouncil, SignatureEvent, SignerRole, SigningChannel, User,
};
use crate::rules::Cpf;
use crate::support::address::Uf;
use crate::support::pdf::PdfRenderer;
use crate::support::signatures::archiver::{self, Seal};
use crate::support::signatures::evidence::{self, Signable, SignatureRequest};
use crate::support::signatures::{self, content_hash, electronic_means_terms, professional_terms, terms_text};
use crate::support::signing_links::{self, Origin, ShareLink, SigningLinkSettings};
use crate::support::ulid::Ulid;
use crate::support::{dates, identity, legal_time, storage};

/// The layout a document is written on while the clinic fills it in.
const PREVIEW_LAYOUT: &str = "agreements.preview-layout";

/// The layout the signed PDF is printed on. It belongs to the renderer (F4).
const SIGNED_LAYOUT: &str = "agreements.layout";

/// Who signs for a patient who cannot bind themselves (Código Civil art. 5º).
#[derive(Clone, Debug)]
pub struct Guardian {
    pub name: String,
    pub cpf: String,
    pub relationship: GuardianRelationship,
}

/// One signature on one patient document, with what the document is built
/// from.
pub struct AgreementSignature<'a> {
    pub kind: PatientAgreementType,
    pub request: SignatureRequest<'a>,
    /// The choices as they are printed and stored in `form_data`.
    pub form_data: Option<Value>,
    /// Set by "Assinar nova via": a signed document is only ever replaced on
    /// purpose.
    pub replaces_existing: bool,
    /// An existing unsigned row to fill in, rather than a new version.
    pub target_agreement_id: Option<i64>,
}

/// The document already holds a signature and nobody asked for a new via.
#[derive(Debug, thiserror::Error)]
#[error("[{0}] is already signed.")]
pub struct DocumentAlreadySigned(pub &'static str);

/// The patient was a minor when they signed, so their signature alone would
/// be void or voidable (Código Civil arts. 166, I and 171, I).
#[derive(Debug, thiserror::Error)]
#[error("[{0}] cannot sign for themselves.")]
pub struct SignerLacksCapacity(pub String);

/// The patient's age on today's date in Brasília decides who signs.
pub fn requires_guardian(patient: &Patient) -> laravel::Result<bool> {
    Ok(patient.is_minor_at(today()?))
}

/// A signature attributes the document to the professional's registration
/// and binds the clinic's side of it, so neither may be missing. Both are
/// snapshotted onto append-only evidence and could never be corrected after.
pub fn guard_professional(user: &User) -> laravel::Result<()> {
    if user.professional_registration().is_none() {
        invalid!(professional_registry => "Informe seu conselho e registro profissional em Configurações antes de assinar documentos.");
    }

    if !user.has_accepted_electronic_terms(professional_terms::CURRENT_VERSION) {
        invalid!(professional_terms => "Antes de assinar, aceite o termo de assinatura eletrônica em Configurações.");
    }

    Ok(())
}

/// The evidence an in-clinic signature carries: the patient signs for
/// themselves, or the guardian signs with the patient recorded as the person
/// represented. The professional had the signer in front of them and attests
/// they checked a photo ID.
pub fn in_clinic_request<'a>(
    patient: &'a Patient,
    professional: &'a User,
    kind: PatientAgreementType,
    signature_data: String,
    guardian: Option<&Guardian>,
    identity_document_type: Option<IdentityDocumentType>,
    origin: &Origin,
) -> SignatureRequest<'a> {
    let (role, name) = match guardian {
        Some(guardian) => (SignerRole::LegalGuardian, guardian.name.clone()),
        None => (SignerRole::Patient, patient.name.clone()),
    };

    let mut request = SignatureRequest::new(
        patient,
        professional,
        kind_value(kind),
        signature_data,
        role,
        name,
        SigningChannel::InClinic,
    );

    request.identity_outcome = IdentityChallengeOutcome::AttestedInPerson;
    request.operator_user_id = Some(professional.id);
    request.identity_attested_by_user_id = Some(professional.id);
    request.identity_document_type = identity_document_type;
    request.terms_key = Some(electronic_means_terms::KEY.to_owned());
    request.terms_version = Some(electronic_means_terms::CURRENT_VERSION.to_owned());
    request.ip_address = Some(origin.ip_address.clone());
    request.user_agent = origin.user_agent.clone();

    match guardian {
        Some(guardian) => {
            request.signer_cpf = Some(guardian.cpf.clone());
            request.represented_name = Some(patient.name.clone());
            request.represented_cpf = patient.cpf.clone();
            request.represented_birth_date = patient.birth_date;
            request.guardian_relationship = Some(guardian.relationship);
        }
        None => {
            request.signer_cpf = patient.cpf.clone();
            request.signer_birth_date = patient.birth_date;
        }
    }

    request
}

/// Keeps the guardian on the patient record, so a returning minor is not
/// identified from scratch and a link can challenge the guardian.
pub async fn remember_guardian(patient: &mut Patient, guardian: &Guardian) -> laravel::Result<()> {
    update!(patient {
        guardian_name: Some(guardian.name.clone()),
        guardian_cpf: Some(guardian.cpf.clone()),
        guardian_relationship: Some(guardian.relationship),
    })
    .await?;

    Ok(())
}

/// The CPF and domicile a contract identifies the CONTRATANTE by, filled in
/// on the contract page itself. The birth date rides along because the
/// shared fields show it, and a link can only challenge a patient who has
/// one; it stays optional, as most records predate it.
#[laravel::input]
#[validate(authenticated)]
pub struct ContractIdentity {
    #[validate(required.message("Informe o CPF do paciente."), max_length(14).message("O campo :attribute não deve conter mais de :max caracteres."), Cpf)]
    pub cpf: String,
    #[validate(
        date.message("Informe uma data de nascimento válida."),
        before_today.message("A data de nascimento deve ser anterior a hoje."),
    )]
    pub birth_date: Option<civil::Date>,
    #[validate(required.message("Informe o CEP."), max_length(9).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub cep: String,
    #[validate(required.message("Informe o logradouro."), max_length(255).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub logradouro: String,
    #[validate(required.message("Informe o número."), max_length(20).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub numero: String,
    #[validate(max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub complemento: Option<String>,
    #[validate(required.message("Informe o bairro."), max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub bairro: String,
    #[validate(required.message("Informe a cidade."), max_length(100).message("O campo :attribute não deve conter mais de :max caracteres."))]
    pub cidade: String,
    #[validate(required.message("Informe a UF."), invalid = "Selecione uma UF válida.")]
    pub uf: Uf,
}

/// A summary of the draft a contract page is holding, and the live link that
/// points at it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedDraft {
    pub id: i64,
    pub form_data: Option<Value>,
    /// The live issuance's ulid; the URL itself is only handed out on a tap.
    pub issuance: Option<String>,
}

/// The contract identifies the CONTRATANTE by CPF and domicile, so it can
/// neither be prepared nor signed while either is missing.
pub fn guard_contract_data(patient: &Patient) -> laravel::Result<()> {
    if !patient.has_contract_data() {
        invalid!(patient_identity => "Preencha o CPF e o endereço do paciente antes de continuar.");
    }

    Ok(())
}

pub async fn save_identity(patient: &mut Patient, details: ContractIdentity) -> laravel::Result<()> {
    if details.birth_date.is_some_and(|born| born < civil::date(1900, 1, 1)) {
        invalid!(birth_date => "Informe uma data de nascimento válida.");
    }

    update!(patient {
        cpf: Some(details.cpf),
        birth_date: details.birth_date,
        cep: Some(details.cep),
        logradouro: Some(details.logradouro),
        numero: Some(details.numero),
        complemento: details.complemento.filter(|complemento| !complemento.is_empty()),
        bairro: Some(details.bairro),
        cidade: Some(details.cidade),
        uf: Some(details.uf.code()),
    })
    .await
}

/// The unsigned document the clinic prepared for a single-copy contract.
pub async fn prepared_draft(
    patient: &Patient,
    kind: PatientAgreementType,
) -> laravel::Result<Option<PatientAgreement>> {
    PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .filter(PatientAgreement::kind.eq(kind))
        .filter(PatientAgreement::signed_at.is_null())
        .filter(PatientAgreement::superseded_at.is_null())
        .order_by(PatientAgreement::id.desc())
        .first()
        .await
}

/// The prepared draft as a contract page shows it, with its live link.
pub async fn prepared_draft_props(
    patient: &Patient,
    kind: PatientAgreementType,
) -> laravel::Result<Option<PreparedDraft>> {
    let Some(draft) = prepared_draft(patient, kind).await? else {
        return Ok(None);
    };

    let issuance = signing_links::latest_active(patient.id, kind.print_type(), draft.id)
        .await?
        .map(|issuance| issuance.ulid.to_string());

    Ok(Some(PreparedDraft {
        id: draft.id,
        form_data: draft.form_data,
        issuance,
    }))
}

/// Saves the contract as the clinic filled it in. The same unsigned row is
/// rewritten on repeat, so editing before anyone signs never leaves a trail
/// of half-finished contracts. A draft prepared over a signed contract is its
/// next version, and replaces it once signed.
pub async fn prepare_draft(
    patient: &Patient,
    kind: PatientAgreementType,
    form_data: Value,
) -> laravel::Result<PatientAgreement> {
    if let Some(mut draft) = prepared_draft(patient, kind).await? {
        update!(draft {
            form_data: Some(form_data)
        })
        .await?;

        return Ok(draft);
    }

    let version = match PatientAgreement::current(patient, kind).await? {
        Some(signed) => signed.version + 1,
        None => 1,
    };

    create!(PatientAgreement {
        patient_id: patient.id,
        kind: kind,
        version: version,
        form_data: Some(form_data),
    })
    .await
}

/// Prepares the contract and hands back the link to it, so the patient reads
/// and signs on their own device what the clinic filled in, and nothing
/// else: a leaked link cannot alter a single figure. The live link is reused
/// rather than minting a second one.
pub async fn prepare_for_remote_signing(
    professional: &User,
    patient: &Patient,
    kind: PatientAgreementType,
    form_data: Value,
    origin: &Origin,
) -> laravel::Result<(PatientAgreement, ShareLink)> {
    guard_challengeable(patient)?;

    let draft = prepare_draft(patient, kind, form_data).await?;
    let link = signing_links::issue_or_reuse(professional, patient, kind.print_type(), draft.id, origin).await?;

    Ok((draft, link))
}

/// A patient the clinic cannot challenge would be taken at their word, so the
/// link would prove only that somebody held it.
fn guard_challengeable(patient: &Patient) -> laravel::Result<()> {
    let required = laravel::config()
        .section::<SigningLinkSettings>()
        .require_challenge_data;

    if required && !patient.can_be_challenged() {
        invalid!(patient_identity => "Preencha o CPF e a data de nascimento do paciente para enviar um link de assinatura.");
    }

    Ok(())
}

/// A professional's signature applied over other figures than the ones the
/// document is being finalised with. Finalising it would put their name on
/// terms they never saw.
#[derive(Debug, thiserror::Error)]
#[error("The professional signed figures [{expected}], not [{actual}].")]
pub struct ProfessionalSignatureIsStale {
    pub expected: String,
    pub actual: String,
}

/// The professional's side of a counter-signed document, as it actually
/// happened: their moment, address, device and accepted wording, never the
/// patient's.
#[derive(Clone, Debug)]
pub struct CoSigner {
    pub user_id: i64,
    pub name: String,
    pub cpf: Option<String>,
    pub council: Option<ProfessionalCouncil>,
    pub registry: Option<String>,
    pub signature_data_uri: String,
    pub signed_at: Timestamp,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub terms_key: Option<String>,
    pub terms_version: Option<String>,
    pub standing_terms_accepted_at: Option<Timestamp>,
    pub standing_terms_version: Option<String>,
    pub content_sha256: Option<String>,
    /// The pending signature this evidence is taken from, consumed once it
    /// becomes an event.
    pub pending_signature_id: Option<i64>,
}

impl CoSigner {
    /// The signature applied when the document was generated, waiting for the
    /// patient. Nothing here is re-read from the present moment.
    pub fn from_pending(pending: &PendingSignature) -> Self {
        Self {
            user_id: pending.user_id,
            name: pending.signer_name.clone(),
            cpf: pending.signer_cpf.clone(),
            council: pending.signer_council,
            registry: pending.signer_registry.clone(),
            signature_data_uri: pending.signature_data.clone(),
            signed_at: pending.applied_at,
            ip_address: pending.ip_address.clone(),
            user_agent: pending.user_agent.clone(),
            terms_key: pending.accepted_terms_key.clone(),
            terms_version: pending.accepted_terms_version.clone(),
            standing_terms_accepted_at: pending.standing_terms_accepted_at,
            standing_terms_version: pending.standing_terms_version.clone(),
            content_sha256: Some(pending.content_sha256.clone()),
            pending_signature_id: Some(pending.id),
        }
    }

    /// The professional signing now, in the session they are signed in to.
    pub fn from_current_request(professional: &User, content_sha256: String, origin: &Origin) -> Self {
        Self {
            user_id: professional.id,
            name: professional.name.clone(),
            cpf: professional.cpf.clone(),
            council: professional.council,
            registry: professional.council_registration.clone(),
            signature_data_uri: professional.signature_data.clone().unwrap_or_default(),
            signed_at: laravel::now().timestamp(),
            ip_address: Some(origin.ip_address.clone()),
            user_agent: origin.user_agent.clone(),
            terms_key: Some(professional_terms::KEY.to_owned()),
            terms_version: professional.electronic_terms_version.clone(),
            standing_terms_accepted_at: professional.electronic_terms_accepted_at,
            standing_terms_version: professional.electronic_terms_version.clone(),
            content_sha256: Some(content_sha256),
            pending_signature_id: None,
        }
    }

    /// The pending signature when it still covers these figures, or the
    /// professional's own session otherwise.
    pub fn for_figures(
        pending: Option<&PendingSignature>,
        professional: &User,
        form_data: &Value,
        origin: &Origin,
    ) -> Self {
        let content_sha256 = PendingSignature::hash_form_data(form_data);

        match pending {
            Some(pending) if pending.matches(&content_sha256) => Self::from_pending(pending),
            _ => Self::from_current_request(professional, content_sha256, origin),
        }
    }

    fn guard_still_signed(&self, request: &SignatureRequest<'_>) -> laravel::Result<()> {
        let (Some(expected), Some(actual)) = (&self.content_sha256, &request.signed_content_sha256) else {
            return Ok(());
        };

        if !archiver::constant_time_eq(expected.as_bytes(), actual.as_bytes()) {
            return Err(ProfessionalSignatureIsStale {
                expected: expected.clone(),
                actual: actual.clone(),
            }
            .into());
        }

        Ok(())
    }

    /// The same document seen from the professional's side: only the
    /// document is borrowed from the signer's request.
    fn request<'a>(&self, signer: &SignatureRequest<'a>) -> SignatureRequest<'a> {
        let mut request = SignatureRequest::new(
            signer.patient,
            signer.owner,
            signer.document_type.clone(),
            self.signature_data_uri.clone(),
            SignerRole::Professional,
            self.name.clone(),
            SigningChannel::AuthenticatedSession,
        );

        request.document_subtype = signer.document_subtype.clone();
        request.identity_outcome = IdentityChallengeOutcome::AuthenticatedUser;
        request.signer_cpf = self.cpf.clone();
        request.signer_council = self.council;
        request.signer_registry = self.registry.clone();
        request.operator_user_id = Some(self.user_id);
        request.terms_key = self.terms_key.clone();
        request.terms_version = self.terms_version.clone();
        request.ip_address = self.ip_address.clone();
        request.user_agent = self.user_agent.clone();
        request.signed_content_sha256 = self.content_sha256.clone();
        request.standing_terms_accepted_at = self.standing_terms_accepted_at;
        request.standing_terms_version = self.standing_terms_version.clone();

        request
    }

    /// The professional's event, at the moment they actually signed, and the
    /// pending signature it came from marked as spent.
    async fn record(
        &self,
        signer: &SignatureRequest<'_>,
        archive: &archiver::SignedArchive,
        agreement: &PatientAgreement,
        signed_at: Timestamp,
    ) -> laravel::Result<()> {
        let event = evidence::record_co_signature(&self.request(signer), archive, agreement, self.signed_at).await?;

        if let Some(id) = self.pending_signature_id {
            update!(PendingSignature::query().filter(PendingSignature::id.eq(id)) {
                consumed_at: Some(signed_at),
                signature_event_id: Some(event.id),
            })
            .await?;
        }

        Ok(())
    }

    fn audit_entry(&self) -> laravel::Result<Value> {
        let formatted_registry = match (self.council, &self.registry) {
            (Some(council), Some(registry)) => Some(council.formatted_registration(registry)),
            _ => None,
        };

        Ok(json!({
            "name": self.name,
            "role": SignerRole::Professional.label(),
            "cpf": self.cpf.as_deref().and_then(identity::mask),
            "registry": self.registry,
            "formatted_registry": formatted_registry,
            "channel": SigningChannel::AuthenticatedSession.label(),
            "identity": IdentityChallengeOutcome::AuthenticatedUser.label(),
            "ip": self.ip_address,
            "signed_at": legal_time::legal(self.signed_at)?,
            "signed_at_iso": legal_time::iso(self.signed_at),
        }))
    }
}

/// A counter-signed contract carries the professional's signature image, so
/// they must have one on file as well as meet the standing guards.
pub fn guard_co_signer(professional: &User) -> laravel::Result<()> {
    let unsigned = professional
        .signature_data
        .as_deref()
        .is_none_or(|signature| signature.trim().is_empty());

    // The registration is reported first, as the Livewire page did.
    if unsigned && professional.professional_registration().is_some() {
        invalid!(professional_identity => "Cadastre sua assinatura em Configurações antes de gerar o contrato.");
    }

    guard_professional(professional)
}

/// Generates a counter-signed contract: the draft PDF with the professional's
/// signature on it is archived, the unsigned row is written, and their
/// signature is recorded at the moment it is applied. The patient may sign
/// days later from their own phone. While nobody has signed, generating
/// again rewrites the same row and replaces the superseded PDF.
pub async fn generate_counter_signed(
    professional: &User,
    patient: &Patient,
    kind: PatientAgreementType,
    form_data: Value,
    agreement_id: Option<i64>,
    origin: &Origin,
) -> laravel::Result<PatientAgreement> {
    let now = laravel::now().timestamp();

    // The draft carries the patient's CPF, address and payment plan, so it is
    // archived on the private disk like the signed copy.
    let mut data = document_data(patient, professional, &form_data);
    data["agreement_layout"] = json!(SIGNED_LAYOUT);
    data["blank_dates"] = json!(true);
    data["signature_data"] = Value::Null;
    data["professional_signature"] = json!(professional.signature_data);

    let pdf = laravel::resolve::<PdfRenderer>()
        .await?
        .render(kind.document_view(), data)
        .await?;
    let filename = format!(
        "{}_rascunho_{}.pdf",
        kind.filename_prefix(),
        now.strftime("%Y%m%d_%H%M%S")
    );
    let uploaded = storage::archive_document(&pdf, professional, patient, "agreements", &filename).await?;

    let existing = match agreement_id {
        Some(id) => unsigned_contract(patient, kind, id).await?,
        None => None,
    };

    let (contract, superseded) = db::transaction(async |_| {
        let (contract, superseded) = match existing {
            Some(mut contract) => {
                let superseded = contract
                    .storage_path
                    .clone()
                    .map(|path| (contract.storage_disk.clone(), path));

                update!(contract {
                    form_data: Some(form_data.clone()),
                    storage_disk: Some(uploaded.storage_disk.to_owned()),
                    storage_path: Some(uploaded.storage_path.clone()),
                    storage_url: None,
                })
                .await?;

                (contract, superseded)
            }
            None => (
                create!(PatientAgreement {
                    patient_id: patient.id,
                    kind: kind,
                    version: 1,
                    form_data: Some(form_data.clone()),
                    storage_disk: Some(uploaded.storage_disk.to_owned()),
                    storage_path: Some(uploaded.storage_path.clone()),
                })
                .await?,
                None,
            ),
        };

        apply_professional_signature(&contract, &form_data, professional, origin).await?;

        Ok((contract, superseded))
    })
    .await?;

    // The previous PDF no longer represents the contract.
    if let Some((disk, path)) = superseded.filter(|(_, path)| !path.is_empty() && *path != uploaded.storage_path) {
        storage::delete_document(disk.as_deref().unwrap_or(storage::PHOTOS), &path).await?;
    }

    Ok(contract)
}

/// One of the patient's contracts of `kind` that nobody has signed yet.
pub async fn unsigned_contract(
    patient: &Patient,
    kind: PatientAgreementType,
    id: i64,
) -> laravel::Result<Option<PatientAgreement>> {
    PatientAgreement::query()
        .filter(PatientAgreement::id.eq(id))
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .filter(PatientAgreement::kind.eq(kind))
        .filter(PatientAgreement::signed_at.is_null())
        .first()
        .await
}

/// The professional's signature still waiting on a document.
pub async fn pending_professional_signature(
    agreement: &PatientAgreement,
    professional: &User,
) -> laravel::Result<Option<PendingSignature>> {
    PendingSignature::query()
        .filter(PendingSignature::pending_for(Signable::PATIENT_AGREEMENT, agreement.id))
        .filter(PendingSignature::user_id.eq(professional.id))
        .order_by(PendingSignature::applied_at.desc())
        .first()
        .await
}

/// Throws away an unsigned counter-signed contract: its stored PDF, the
/// signatures waiting on it, and the row.
pub async fn discard_counter_signed(contract: PatientAgreement) -> laravel::Result<()> {
    if let Some(path) = contract.storage_path.as_deref().filter(|path| !path.is_empty()) {
        // Rows from before the disk was recorded live on the PHP app's default disk.
        storage::delete_document(contract.storage_disk.as_deref().unwrap_or(storage::PHOTOS), path).await?;
    }

    PendingSignature::query()
        .filter(PendingSignature::pending_for(Signable::PATIENT_AGREEMENT, contract.id))
        .delete()
        .await?;

    contract.delete().await?;

    Ok(())
}

/// Records the professional's signature at the moment they apply it. The
/// image is a snapshot: changing the account signature later must not
/// rewrite what was applied to a document already generated.
async fn apply_professional_signature(
    contract: &PatientAgreement,
    form_data: &Value,
    professional: &User,
    origin: &Origin,
) -> laravel::Result<()> {
    PendingSignature::query()
        .filter(PendingSignature::pending_for(Signable::PATIENT_AGREEMENT, contract.id))
        .filter(PendingSignature::user_id.eq(professional.id))
        .delete()
        .await?;

    let signature = professional.signature_data.clone().unwrap_or_default();
    let terms_version = professional.electronic_terms_version.clone();
    let terms = terms_version
        .as_deref()
        .and_then(|version| terms_text(professional_terms::KEY, version));

    create!(PendingSignature {
        ulid: Ulid::generate(),
        signable_type: Signable::PATIENT_AGREEMENT,
        signable_id: contract.id,
        user_id: professional.id,
        signer_role: SignerRole::Professional,
        signer_name: &professional.name,
        signer_cpf: professional.cpf.clone(),
        signer_council: professional.council,
        signer_registry: professional.council_registration.clone(),
        signature_image_sha256: content_hash::of_raw(&signature),
        signature_data: signature,
        content_sha256: PendingSignature::hash_form_data(form_data),
        ip_address: Some(origin.ip_address.clone()),
        user_agent: origin.user_agent.clone(),
        accepted_terms_key: professional_terms::KEY,
        accepted_terms_version: terms_version.clone(),
        accepted_terms_hash: terms.map(signatures::hash),
        accepted_terms_text: terms,
        standing_terms_accepted_at: professional.electronic_terms_accepted_at,
        standing_terms_version: terms_version,
        applied_at: laravel::now(),
    })
    .await?;

    Ok(())
}

/// What every agreement page hands its signature pad: who signs, the
/// guardian on file, the signer's terms in full, and the professional the
/// privacy notice names.
pub fn signing_props(patient: &Patient, professional: &User) -> laravel::Result<Value> {
    let relationships = [
        GuardianRelationship::Mae,
        GuardianRelationship::Pai,
        GuardianRelationship::Tutor,
        GuardianRelationship::Curador,
        GuardianRelationship::Outro,
    ]
    .map(|relationship| json!({ "value": relationship, "label": capitalized(relationship.label()) }));

    let identity_documents = [
        IdentityDocumentType::Rg,
        IdentityDocumentType::Cnh,
        IdentityDocumentType::Passaporte,
        IdentityDocumentType::Outro,
    ]
    .map(|document| json!({ "value": document, "label": document.label() }));

    Ok(json!({
        "requiresGuardian": requires_guardian(patient)?,
        "guardian": {
            "name": patient.guardian_name.clone().unwrap_or_default(),
            "cpf": patient.guardian_cpf.clone().unwrap_or_default(),
            "relationship": patient.guardian_relationship,
        },
        "relationships": relationships,
        "identityDocuments": identity_documents,
        "electronicTerms": electronic_means_terms::CURRENT_TEXT,
        "dateLine": legal_time::date_line(laravel::now().timestamp())?,
        "professional": {
            "name": professional.name,
            "registration": professional.professional_registration(),
        },
    }))
}

/// `07 de setembro de 2026 às 19:30`, on the Brasília clock.
pub fn signed_on(moment: Timestamp) -> laravel::Result<String> {
    let local = moment.in_tz(legal_time::TIMEZONE)?;

    Ok(format!("{} às {}", dates::long(local.date()), local.format("%H:%M")))
}

/// The document as the clinic sees it while filling it in: the same template
/// the PDF is printed from, on the preview layout, with blank dates and no
/// signature.
pub fn preview(
    kind: PatientAgreementType,
    patient: &Patient,
    professional: &User,
    form_data: &Value,
) -> laravel::Result<String> {
    preview_with(kind, patient, professional, form_data, Value::Null)
}

/// The preview with what a document needs beyond the shared data, such as the
/// professional's signature on a counter-signed contract.
pub fn preview_with(
    kind: PatientAgreementType,
    patient: &Patient,
    professional: &User,
    form_data: &Value,
    extra: Value,
) -> laravel::Result<String> {
    let mut data = document_data(patient, professional, form_data);
    data["agreement_layout"] = json!(PREVIEW_LAYOUT);
    data["blank_dates"] = json!(true);
    data["signature_data"] = Value::Null;

    if let (Value::Object(data), Value::Object(extra)) = (&mut data, extra) {
        data.extend(extra);
    }

    Ok(view(kind.document_view(), data).render()?.into_string())
}

/// Signs the document: renders and archives the PDF, then, in one
/// transaction, fills in the clinic's unsigned draft, writes the first
/// version, or supersedes the signed one, and records the evidence.
pub async fn sign(signature: AgreementSignature<'_>) -> laravel::Result<PatientAgreement> {
    sign_with_co_signer(signature, None).await
}

/// Signs a document the professional counter-signs: the signer's evidence
/// and the professional's are two events on the same archived bytes, each
/// with its own moment, address and accepted wording. A professional
/// signature applied over other figures never reaches the document.
pub async fn sign_with_co_signer(
    signature: AgreementSignature<'_>,
    co_signer: Option<CoSigner>,
) -> laravel::Result<PatientAgreement> {
    let AgreementSignature {
        kind,
        request,
        form_data,
        replaces_existing,
        target_agreement_id,
    } = signature;
    let signed_at = Timestamp::from_second(laravel::now().timestamp().as_second())?;

    let current = current_agreement(request.patient, kind, target_agreement_id).await?;

    if current.as_ref().is_some_and(PatientAgreement::is_signed) && !replaces_existing {
        return Err(DocumentAlreadySigned(kind.label()).into());
    }

    // Before anything is rendered or uploaded, so a refusal leaves nothing behind...
    if request.signer_role == SignerRole::Patient && request.patient.is_minor_at(local_date(signed_at)?) {
        return Err(SignerLacksCapacity(request.patient.name.clone()).into());
    }

    if let Some(co_signer) = &co_signer {
        co_signer.guard_still_signed(&request)?;
    }

    let seal = Seal::new().await?;
    let pdf = render(kind, &request, form_data.as_ref(), co_signer.as_ref(), &seal, signed_at).await?;
    let archive = archiver::archive(
        seal,
        &pdf,
        request.owner,
        request.patient,
        kind.filename_prefix(),
        signed_at,
    )
    .await?;

    let draft = current
        .as_ref()
        .filter(|agreement| !agreement.is_signed())
        .and_then(|agreement| Some((agreement.storage_disk.clone(), agreement.storage_path.clone()?)));

    let agreement = db::transaction(async |_| {
        let (agreement, supersedes) = match current {
            Some(mut previous) if previous.is_signed() => {
                let agreement = create_version(
                    &request,
                    kind,
                    &archive,
                    form_data.clone(),
                    signed_at,
                    previous.version + 1,
                )
                .await?;
                let supersedes = signer_event(&previous).await?;

                update!(previous {
                    superseded_at: Some(signed_at),
                    superseded_by_id: Some(agreement.id),
                })
                .await?;

                (agreement, supersedes)
            }
            Some(mut draft) => {
                let supersedes = match signed_sibling(&draft).await? {
                    Some(mut previous) => {
                        let supersedes = signer_event(&previous).await?;

                        update!(previous {
                            superseded_at: Some(signed_at),
                            superseded_by_id: Some(draft.id),
                        })
                        .await?;

                        if draft.version <= previous.version {
                            update!(draft {
                                version: previous.version + 1
                            })
                            .await?;
                        }

                        supersedes
                    }
                    None => None,
                };

                update!(draft {
                    signature_data: Some(request.signature_data_uri.clone()),
                    signed_at: Some(signed_at),
                    storage_disk: Some(archive.disk.to_owned()),
                    storage_path: Some(archive.path.clone()),
                    storage_url: None,
                    document_sha256: Some(archive.sha256.clone()),
                })
                .await?;

                if let Some(form_data) = form_data.clone() {
                    update!(draft {
                        form_data: Some(form_data)
                    })
                    .await?;
                }

                (draft, supersedes)
            }
            None => (
                create_version(&request, kind, &archive, form_data.clone(), signed_at, 1).await?,
                None,
            ),
        };

        evidence::record(&request, &archive, &agreement, signed_at, supersedes.as_ref()).await?;

        if let Some(co_signer) = &co_signer {
            co_signer.record(&request, &archive, &agreement, signed_at).await?;
        }

        Ok(agreement)
    })
    .await?;

    // The unsigned draft carries the same personal data as the signed PDF that replaces it...
    if let Some((disk, path)) = draft.filter(|(_, path)| !path.is_empty() && *path != archive.path) {
        storage::delete_document(disk.as_deref().unwrap_or(storage::PHOTOS), &path).await?;
    }

    Ok(agreement)
}

/// The row a signature acts on: the draft a link names, or the type's
/// current version. A type held several times at once always starts a new
/// row.
async fn current_agreement(
    patient: &Patient,
    kind: PatientAgreementType,
    target_agreement_id: Option<i64>,
) -> laravel::Result<Option<PatientAgreement>> {
    if let Some(id) = target_agreement_id {
        return PatientAgreement::query()
            .filter(PatientAgreement::patient_id.eq(patient.id))
            .filter(PatientAgreement::kind.eq(kind))
            .filter(PatientAgreement::id.eq(id))
            .first()
            .await;
    }

    if kind.allows_multiple() {
        return Ok(None);
    }

    PatientAgreement::current(patient, kind).await
}

async fn create_version(
    request: &SignatureRequest<'_>,
    kind: PatientAgreementType,
    archive: &archiver::SignedArchive,
    form_data: Option<Value>,
    signed_at: Timestamp,
    version: i32,
) -> laravel::Result<PatientAgreement> {
    create!(PatientAgreement {
        patient_id: request.patient.id,
        kind: kind,
        version: version,
        form_data: form_data,
        signature_data: Some(request.signature_data_uri.clone()),
        signed_at: Some(signed_at),
        storage_disk: Some(archive.disk.to_owned()),
        storage_path: Some(archive.path.clone()),
        document_sha256: Some(archive.sha256.clone()),
    })
    .await
}

/// The patient's or guardian's event on the version being replaced, which
/// the new event names as the one it supersedes.
async fn signer_event(agreement: &PatientAgreement) -> laravel::Result<Option<SignatureEvent>> {
    SignatureEvent::query()
        .filter(SignatureEvent::signable_type.eq(Signable::PATIENT_AGREEMENT))
        .filter(SignatureEvent::signable_id.eq(agreement.id))
        .filter(SignatureEvent::signer_role.is_in([SignerRole::Patient, SignerRole::LegalGuardian]))
        .order_by(SignatureEvent::signed_at.desc())
        .order_by(SignatureEvent::id.desc())
        .first()
        .await
}

/// The signed version a draft of a single-copy document takes over from: a
/// clinic that prepares a new via of a signed contract replaces that contract
/// once the draft is signed.
async fn signed_sibling(draft: &PatientAgreement) -> laravel::Result<Option<PatientAgreement>> {
    if draft.kind.allows_multiple() {
        return Ok(None);
    }

    PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(draft.patient_id))
        .filter(PatientAgreement::kind.eq(draft.kind))
        .filter(PatientAgreement::id.ne(draft.id))
        .filter(PatientAgreement::signed_at.is_not_null())
        .filter(PatientAgreement::superseded_at.is_null())
        .order_by(PatientAgreement::version.desc())
        .order_by(PatientAgreement::id.desc())
        .first()
        .await
}

/// Renders the signed document once. Its bytes are what gets hashed and
/// archived, so the printed verification code and audit trail are drawn
/// before the render.
async fn render(
    kind: PatientAgreementType,
    request: &SignatureRequest<'_>,
    form_data: Option<&Value>,
    co_signer: Option<&CoSigner>,
    seal: &Seal,
    signed_at: Timestamp,
) -> laravel::Result<Vec<u8>> {
    let mut data = document_data(request.patient, request.owner, form_data.unwrap_or(&Value::Null));
    data["agreement_layout"] = json!(SIGNED_LAYOUT);
    data["blank_dates"] = json!(false);
    data["signature_data"] = json!(request.signature_data_uri);
    data["signed_at"] = json!(legal_time::legal(signed_at)?);
    data["date_line"] = json!(legal_time::date_line(signed_at)?);
    data["professional_signature"] = json!(co_signer.map(|co_signer| &co_signer.signature_data_uri));

    let mut verification = serde_json::to_value(seal.verification())?;
    if let (Value::Object(verification), Value::Object(audit)) =
        (&mut verification, audit_trail(request, co_signer, signed_at).await?)
    {
        verification.extend(audit);
    }
    data["verification"] = verification;

    laravel::resolve::<PdfRenderer>()
        .await?
        .render(kind.document_view(), data)
        .await
}

/// What every document view is handed: the patient, the professional who
/// generated it, and the choices filled in.
pub fn document_data(patient: &Patient, professional: &User, form_data: &Value) -> Value {
    json!({
        "patient": {
            "id": patient.id,
            "name": patient.name,
            "cpf": patient.cpf,
            "address": patient.full_address(),
        },
        "generated_by": {
            "name": professional.name,
            "title": professional.title,
            "registration": professional.professional_registration(),
        },
        "form_data": form_data,
        "schedule": schedule(form_data),
    })
}

/// A payment schedule as the contract prints it, one row per instalment that
/// has a date or an amount: `20/08/2026 (quinta-feira)`, on the date typed.
fn schedule(form_data: &Value) -> Vec<Value> {
    let Some(Value::Array(parcelas)) = form_data.get("parcelas") else {
        return Vec::new();
    };

    parcelas
        .iter()
        .filter(|parcela| filled(parcela.get("vencimento")).is_some() || filled(parcela.get("valor")).is_some())
        .map(|parcela| {
            let due = filled(parcela.get("vencimento")).map(|due| match due.parse::<civil::Date>() {
                Ok(date) => format!("{} ({})", date.strftime("%d/%m/%Y"), weekday(date)),
                Err(_) => due.to_owned(),
            });

            json!({ "vencimento": due, "valor": filled(parcela.get("valor")) })
        })
        .collect()
}

fn filled(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).filter(|text| !text.is_empty())
}

fn weekday(date: civil::Date) -> &'static str {
    match date.weekday() {
        laravel::time::Weekday::Monday => "segunda-feira",
        laravel::time::Weekday::Tuesday => "terça-feira",
        laravel::time::Weekday::Wednesday => "quarta-feira",
        laravel::time::Weekday::Thursday => "quinta-feira",
        laravel::time::Weekday::Friday => "sexta-feira",
        laravel::time::Weekday::Saturday => "sábado",
        laravel::time::Weekday::Sunday => "domingo",
    }
}

/// What the audit-trail page inside the PDF prints. Times are written in
/// Brasília with the zone named, and again in UTC. The document hash is
/// absent on purpose: a page cannot contain the hash of the file holding it.
async fn audit_trail(
    request: &SignatureRequest<'_>,
    co_signer: Option<&CoSigner>,
    signed_at: Timestamp,
) -> laravel::Result<Value> {
    let attested_by = match request.identity_attested_by_user_id {
        Some(id) => User::find(id).await?.map(|user| user.name),
        None => None,
    };

    let represents = request
        .represented_name
        .as_ref()
        .map(|name| match request.guardian_relationship {
            Some(relationship) => format!("{name} (na qualidade de {})", relationship.label()),
            None => name.clone(),
        });

    let terms = match (&request.terms_key, &request.terms_version) {
        (Some(key), Some(version)) => terms_text(key, version),
        _ => None,
    };

    let mut signers = vec![json!({
            "name": request.signer_name,
            "role": request.signer_role.label(),
            "cpf": request.signer_cpf.as_deref().and_then(identity::mask),
            "channel": request.channel.label(),
            "identity": request.identity_outcome.label(),
            "ip": request.ip_address,
            "signed_at": legal_time::legal(signed_at)?,
            "signed_at_iso": legal_time::iso(signed_at),
            "identity_attested_by": attested_by,
            "identity_document": request.identity_document_type.map(IdentityDocumentType::label),
            "represents": represents,
    })];

    if let Some(co_signer) = co_signer {
        signers.push(co_signer.audit_entry()?);
    }

    Ok(json!({
        "signers": signers,
        "content_sha256": request.signed_content_sha256,
        "terms": terms,
        "terms_version": request.terms_version,
        "signed_at": legal_time::legal(signed_at)?,
        "signed_at_iso": legal_time::iso(signed_at),
    }))
}

/// The value the PHP app stores in `type` and `document_type`.
fn kind_value(kind: PatientAgreementType) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();

    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn today() -> laravel::Result<civil::Date> {
    local_date(laravel::now().timestamp())
}

fn local_date(moment: Timestamp) -> laravel::Result<civil::Date> {
    Ok(moment.in_tz(legal_time::TIMEZONE)?.date())
}
