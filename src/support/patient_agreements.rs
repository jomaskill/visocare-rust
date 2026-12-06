//! Taking a signature on one of the patient's own documents, in the clinic.
//!
//! Every agreement form shares this: the professional's standing guards, who
//! signs when the patient is a minor, the evidence the request carries, the
//! on-screen preview, and the signing itself. Signing archives the rendered
//! PDF, records the evidence and versions the row rather than overwriting it,
//! so a superseded signature stays on record and stays printable.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{
    GuardianRelationship, IdentityChallengeOutcome, IdentityDocumentType, Patient, PatientAgreement,
    PatientAgreementType, SignatureEvent, SignerRole, SigningChannel, User,
};
use crate::support::pdf::PdfRenderer;
use crate::support::signatures::archiver::{self, Seal};
use crate::support::signatures::evidence::{self, Signable, SignatureRequest};
use crate::support::signatures::{electronic_means_terms, professional_terms, terms_text};
use crate::support::signing_links::Origin;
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
    let mut data = document_data(patient, professional, form_data);
    data["agreement_layout"] = json!(PREVIEW_LAYOUT);
    data["blank_dates"] = json!(true);
    data["signature_data"] = Value::Null;

    Ok(view(kind.document_view(), data).render()?.into_string())
}

/// Signs the document: renders and archives the PDF, then, in one
/// transaction, fills in the clinic's unsigned draft, writes the first
/// version, or supersedes the signed one, and records the evidence.
pub async fn sign(signature: AgreementSignature<'_>) -> laravel::Result<PatientAgreement> {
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

    let seal = Seal::new().await?;
    let pdf = render(kind, &request, form_data.as_ref(), &seal, signed_at).await?;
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

                (draft, None)
            }
            None => (
                create_version(&request, kind, &archive, form_data.clone(), signed_at, 1).await?,
                None,
            ),
        };

        evidence::record(&request, &archive, &agreement, signed_at, supersedes.as_ref()).await?;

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

/// Renders the signed document once. Its bytes are what gets hashed and
/// archived, so the printed verification code and audit trail are drawn
/// before the render.
async fn render(
    kind: PatientAgreementType,
    request: &SignatureRequest<'_>,
    form_data: Option<&Value>,
    seal: &Seal,
    signed_at: Timestamp,
) -> laravel::Result<Vec<u8>> {
    let mut data = document_data(request.patient, request.owner, form_data.unwrap_or(&Value::Null));
    data["agreement_layout"] = json!(SIGNED_LAYOUT);
    data["blank_dates"] = json!(false);
    data["signature_data"] = json!(request.signature_data_uri);
    data["signed_at"] = json!(legal_time::legal(signed_at)?);

    let mut verification = serde_json::to_value(seal.verification())?;
    if let (Value::Object(verification), Value::Object(audit)) =
        (&mut verification, audit_trail(request, signed_at).await?)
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
fn document_data(patient: &Patient, professional: &User, form_data: &Value) -> Value {
    json!({
        "patient": {
            "id": patient.id,
            "name": patient.name,
            "cpf": patient.cpf,
        },
        "generated_by": {
            "name": professional.name,
            "title": professional.title,
            "registration": professional.professional_registration(),
        },
        "form_data": form_data,
    })
}

/// What the audit-trail page inside the PDF prints. Times are written in
/// Brasília with the zone named, and again in UTC. The document hash is
/// absent on purpose: a page cannot contain the hash of the file holding it.
async fn audit_trail(request: &SignatureRequest<'_>, signed_at: Timestamp) -> laravel::Result<Value> {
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

    Ok(json!({
        "signers": [{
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
        }],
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
