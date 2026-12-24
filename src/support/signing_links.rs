//! Signing links: the signed URL a patient opens to sign a document away from
//! the clinic, and the record of who issued it and how it was sent.
//!
//! The link is the only thing standing between a stranger and a signature in
//! someone else's name, so every link is issued here and recorded as a
//! [`SigningLinkIssuance`]. The fingerprint stored with it is the value the
//! public signing page captures, which traces a signature back to the link
//! that produced it.

use std::collections::HashMap;

use laravel::config::Section;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::models::{
    LinkDeliveryChannel, Patient, PatientAgreement, PatientAgreementType, Procedure, ProcedureAgreement,
    SigningLinkIssuance, User,
};
use crate::support::ulid::Ulid;

/// How long a freshly issued link stays open.
pub const LIFETIME_DAYS: i64 = 7;

/// How many one-second expiry shifts to try before giving up on a free
/// fingerprint.
const FINGERPRINT_ATTEMPTS: usize = 5;

/// The PHP app's `signatures.require_challenge_data_for_links`: a patient
/// whose CPF and birth date are not on file cannot be challenged, so their
/// signature would prove only that somebody held the link. Refused unless a
/// clinic turns it off.
#[derive(Debug, Clone, Section)]
pub struct SigningLinkSettings {
    #[env("SIGNATURES_REQUIRE_CHALLENGE_DATA", default = true)]
    pub require_challenge_data: bool,
}

/// What the share buttons are handed: the issuance to report against and the
/// URL to send. The URL reaches the browser only as this answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShareLink {
    pub ulid: String,
    pub url: String,
}

/// Where a request came from, kept with a link issuance or an MCP call as
/// evidence.
pub struct Origin {
    pub ip_address: String,
    pub user_agent: Option<String>,
}

impl Origin {
    pub fn of(request: &Request) -> Self {
        Self {
            ip_address: request.ip().to_string(),
            user_agent: request
                .header("user-agent")
                .map(|agent| agent.chars().take(512).collect()),
        }
    }
}

/// `/assinar/{type}/{modelId}?expires=…&signature=…`, signed with `APP_KEY`
/// exactly as Laravel's `URL::temporarySignedRoute('public.sign', …)` signs
/// it, so either app accepts the links the other mints. The route itself
/// belongs to the public signing page.
pub fn signed_url(document_type: &str, model_id: i64, expires_at: Timestamp) -> laravel::Result<String> {
    let unsigned = laravel::url::to(&format!(
        "/assinar/{document_type}/{model_id}?expires={}",
        expires_at.as_second()
    ));

    let key = laravel::config()
        .app
        .key
        .clone()
        .filter(|key| !key.is_empty())
        .ok_or_else(|| laravel::Error::msg("signing links can't be signed without an `APP_KEY`"))?;

    let signature = hex::encode(hmac_sha256(key.as_bytes(), unsigned.as_bytes()));

    Ok(format!("{unsigned}&signature={signature}"))
}

/// The signed URL's own signature, hashed: the link's identity.
pub fn fingerprint(url: &str) -> String {
    let signature = url
        .split_once('?')
        .map(|(_, query)| query)
        .unwrap_or_default()
        .split('&')
        .find_map(|pair| pair.strip_prefix("signature="))
        .unwrap_or_default();

    hex::encode(Sha256::digest(signature))
}

/// `(31) 9****-4321`: enough to show which line a link went to, not a second
/// copy of the patient's number.
pub fn mask_phone(phone: Option<&str>) -> Option<String> {
    let phone = phone.filter(|phone| !phone.is_empty())?;
    let digits: String = phone.chars().filter(char::is_ascii_digit).collect();

    if digits.len() < 8 {
        return Some("***".to_owned());
    }

    Some(format!(
        "({}) {}****-{}",
        &digits[..2],
        &digits[2..3],
        &digits[digits.len() - 4..]
    ))
}

/// Mints a new link for a document and records where it came from.
///
/// Re-sharing within the same second signs the same URL, which is the same
/// link and keeps its row. A row that has since been revoked, consumed or
/// delivered is not the same link any more, so the expiry shifts by a second
/// to sign a different one rather than rewrite that row's evidence.
pub async fn issue(
    issuer: &User,
    patient: &Patient,
    document_type: &str,
    model_id: i64,
    origin: &Origin,
) -> laravel::Result<(SigningLinkIssuance, String)> {
    let mut expires_at = Timestamp::from_second(laravel::now().timestamp().as_second())?.plus(LIFETIME_DAYS.days());

    for _ in 0..=FINGERPRINT_ATTEMPTS {
        let url = signed_url(document_type, model_id, expires_at)?;
        let link_fingerprint = fingerprint(&url);

        let Some(mut issuance) = SigningLinkIssuance::for_fingerprint(&link_fingerprint).await? else {
            let issuance = create!(SigningLinkIssuance {
                ulid: Ulid::generate(),
                issued_by_user_id: issuer.id,
                patient_id: patient.id,
                document_type,
                model_id,
                link_fingerprint,
                expires_at,
                ip_address: &origin.ip_address,
                user_agent: origin.user_agent.as_deref(),
            })
            .await?;

            return Ok((issuance, url));
        };

        if is_untouched(&issuance) {
            update!(issuance {
                issued_by_user_id: issuer.id,
                patient_id: patient.id,
                ip_address: &origin.ip_address,
                user_agent: origin.user_agent.as_deref(),
            })
            .await?;

            return Ok((issuance, url));
        }

        expires_at = expires_at.plus(1.second());
    }

    Err(laravel::Error::msg(
        "Could not issue a signing link: every candidate fingerprint belongs to a link that has already been used.",
    ))
}

/// Records how the link actually reached the patient.
///
/// A recorded channel never moves down the rank: a copy reported after a
/// WhatsApp send would otherwise erase the stronger claim. A same-channel
/// report refreshes the moment but never trades a recorded number for none.
pub async fn record_delivery(
    issuance: &mut SigningLinkIssuance,
    channel: LinkDeliveryChannel,
    recipient_phone: Option<&str>,
) -> laravel::Result<()> {
    if channel.is_weaker_than(issuance.delivery_channel) {
        return Ok(());
    }

    let masked = mask_phone(recipient_phone).or_else(|| issuance.recipient_phone_masked.clone());
    let sha256 = match recipient_phone {
        Some(phone) => Some(hex::encode(Sha256::digest(
            phone.chars().filter(char::is_ascii_digit).collect::<String>(),
        ))),
        None => issuance.recipient_phone_sha256.clone(),
    };

    update!(issuance {
        delivery_channel: channel,
        delivered_at: laravel::now().timestamp(),
        recipient_phone_masked: masked,
        recipient_phone_sha256: sha256,
    })
    .await
}

/// The link for a document: the one already in circulation, or a new one
/// when there is none. Every extra link is another bearer credential nothing
/// can take back, so issuing always asks first.
pub async fn issue_or_reuse(
    issuer: &User,
    patient: &Patient,
    document_type: &str,
    model_id: i64,
    origin: &Origin,
) -> laravel::Result<ShareLink> {
    if let Some(alive) = latest_active(patient.id, document_type, model_id).await? {
        return alive.share_link();
    }

    let (issuance, url) = issue(issuer, patient, document_type, model_id, origin).await?;

    Ok(ShareLink {
        ulid: issuance.ulid.to_string(),
        url,
    })
}

/// The newest link for a document that still works.
pub async fn latest_active(
    patient_id: i64,
    document_type: &str,
    model_id: i64,
) -> laravel::Result<Option<SigningLinkIssuance>> {
    SigningLinkIssuance::query()
        .filter(SigningLinkIssuance::for_document(patient_id, document_type, model_id))
        .filter(SigningLinkIssuance::active())
        .order_by(SigningLinkIssuance::id.desc())
        .first()
        .await
}

/// The issuance behind a ulid the browser sent, when it belongs to one of the
/// professional's patients. A foreign or unknown ulid answers `None` rather
/// than confirming that it exists.
pub async fn owned_issuance(user: &User, ulid: &str) -> laravel::Result<Option<(SigningLinkIssuance, Patient)>> {
    let Ok(ulid) = ulid.parse::<Ulid>() else {
        return Ok(None);
    };

    let Some(issuance) = SigningLinkIssuance::query()
        .filter(SigningLinkIssuance::ulid.eq(ulid))
        .first()
        .await?
    else {
        return Ok(None);
    };

    let Some(patient) = issuance.patient().first().await? else {
        return Ok(None);
    };

    Ok(patient.is_active_for(user).then_some((issuance, patient)))
}

/// Whether the clinic may send a link for this document of this patient, and
/// what the professional must be told first.
pub enum ShareVerdict {
    /// The document is already signed; there is nothing left to send.
    Signed,
    Allowed {
        notice: Option<&'static str>,
    },
}

/// Shown when a clinic that does not require challenge data shares a link for
/// a cadastro without it.
pub const INCOMPLETE_CADASTRO_NOTICE: &str =
    "Cadastro incompleto: o paciente vai declarar CPF e data de nascimento, o que enfraquece a assinatura.";

/// The PHP app's `AuthorizeShareLink` as the agreement pages ask it: the
/// document must be this patient's, a clinic-prepared contract must be an
/// unsigned draft, and the cadastro must support a challenge unless the
/// clinic relaxed that. Refusals abort the request.
pub async fn authorize(patient: &Patient, document_type: &str, model_id: i64) -> laravel::Result<ShareVerdict> {
    let signed = if document_type == "procedure" {
        let procedure = Procedure::query()
            .filter(Procedure::id.eq(model_id))
            .filter(Procedure::patient_id.eq(patient.id))
            .first()
            .await?;
        let Some(procedure) = procedure else {
            return Err(laravel::abort(403));
        };

        procedure_is_signed(&procedure).await?
    } else {
        let Some(kind) = agreement_type(document_type) else {
            return Err(laravel::abort(404));
        };

        if requires_clinic_draft(kind) {
            let draft = PatientAgreement::query()
                .filter(PatientAgreement::id.eq(model_id))
                .filter(PatientAgreement::patient_id.eq(patient.id))
                .filter(PatientAgreement::kind.eq(kind))
                .filter(PatientAgreement::signed_at.is_null())
                .exists()
                .await?;
            laravel::abort_unless(draft, 403)?;

            false
        } else {
            laravel::abort_unless(patient.id == model_id, 403)?;

            agreement_is_signed(patient, kind).await?
        }
    };

    verdict(patient, signed)
}

/// The four document types the documents centre offers a share button for.
const DOCUMENTS_CENTRE_TYPES: [&str; 4] = [
    "anamnese",
    "image-authorization",
    "procedure",
    "contrato-pagamento-antecipado",
];

/// The PHP app's `AuthorizeShareLink` as the documents centre asks it. That
/// page has no patient bound, so the patient is resolved from the document
/// itself, among the professional's own patients. Every refusal is a 404, as
/// the Livewire page answered.
pub async fn authorize_from_documents(
    user: &User,
    document_type: &str,
    model_id: i64,
) -> laravel::Result<(Patient, ShareVerdict)> {
    laravel::abort_unless(DOCUMENTS_CENTRE_TYPES.contains(&document_type), 404)?;

    let (patient, signed) = match document_type {
        "procedure" => {
            let procedure = Procedure::query()
                .filter(Procedure::id.eq(model_id))
                .first()
                .await?
                .ok_or_else(|| laravel::abort(404))?;
            let patient = owned_patient(user, procedure.patient_id).await?;

            (patient, procedure_is_signed(&procedure).await?)
        }
        // A prepaid contract is shared per contract, and only while unsigned.
        "contrato-pagamento-antecipado" => {
            let contract = PatientAgreement::query()
                .filter(PatientAgreement::id.eq(model_id))
                .filter(PatientAgreement::kind.eq(PatientAgreementType::ContratoPagamentoAntecipado))
                .filter(PatientAgreement::signed_at.is_null())
                .first()
                .await?
                .ok_or_else(|| laravel::abort(404))?;

            (owned_patient(user, contract.patient_id).await?, false)
        }
        _ => {
            let patient = owned_patient(user, model_id).await?;
            let kind = agreement_type(document_type).ok_or_else(|| laravel::abort(404))?;
            let signed = agreement_is_signed(&patient, kind).await?;

            (patient, signed)
        }
    };

    let verdict = verdict(&patient, signed)?;

    Ok((patient, verdict))
}

/// The PHP app's `SigningLinkPredicates::linksAllowedFor`: whether a row may
/// offer copy and WhatsApp at all. Both document pages ask this, so they
/// cannot disagree about which rows are sendable.
pub fn links_allowed_for(patient: &Patient) -> bool {
    patient.can_be_challenged()
        || !laravel::config()
            .section::<SigningLinkSettings>()
            .require_challenge_data
}

/// A document's share icons as a page row hands them to the browser: which
/// document, under what name, and the live issuance when there is one. The
/// URL is never part of it; a tap asks for that.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowShare {
    pub document_type: &'static str,
    pub model_id: i64,
    pub label: String,
    pub issuance: Option<String>,
}

/// Every live link of a set of patients, keyed by the document it opens, in
/// one query however many rows a page lists.
pub struct ActiveLinks(HashMap<(i64, String, i64), String>);

impl ActiveLinks {
    pub async fn of(patient_ids: &[i64]) -> laravel::Result<Self> {
        if patient_ids.is_empty() {
            return Ok(Self(HashMap::new()));
        }

        let links = SigningLinkIssuance::query()
            .filter(SigningLinkIssuance::patient_id.is_in(patient_ids))
            .filter(SigningLinkIssuance::active())
            .order_by(SigningLinkIssuance::created_at.asc())
            .order_by(SigningLinkIssuance::id.asc())
            .get()
            .await?;

        // Ascending, so the newest live link for a document is the one kept:
        // the one a tap would reach for.
        Ok(Self(
            links
                .into_iter()
                .filter_map(|link| {
                    let patient_id = link.patient_id?;

                    Some(((patient_id, link.document_type, link.model_id), link.ulid.to_string()))
                })
                .collect(),
        ))
    }

    pub fn share(
        &self,
        patient_id: i64,
        document_type: &'static str,
        model_id: i64,
        label: impl Into<String>,
    ) -> RowShare {
        RowShare {
            document_type,
            model_id,
            label: label.into(),
            issuance: self.0.get(&(patient_id, document_type.to_owned(), model_id)).cloned(),
        }
    }
}

fn verdict(patient: &Patient, signed: bool) -> laravel::Result<ShareVerdict> {
    if signed {
        return Ok(ShareVerdict::Signed);
    }

    if patient.can_be_challenged() {
        return Ok(ShareVerdict::Allowed { notice: None });
    }

    laravel::abort_if(
        laravel::config()
            .section::<SigningLinkSettings>()
            .require_challenge_data,
        403,
    )?;

    Ok(ShareVerdict::Allowed {
        notice: Some(INCOMPLETE_CADASTRO_NOTICE),
    })
}

/// The professional's patient, still in daily use, or a 404.
async fn owned_patient(user: &User, patient_id: i64) -> laravel::Result<Patient> {
    Patient::query()
        .filter(Patient::for_user(user))
        .filter(Patient::id.eq(patient_id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

async fn agreement_is_signed(patient: &Patient, kind: PatientAgreementType) -> laravel::Result<bool> {
    Ok(current_agreement(patient, kind)
        .await?
        .is_some_and(|agreement| agreement.signed_at.is_some()))
}

async fn procedure_is_signed(procedure: &Procedure) -> laravel::Result<bool> {
    Ok(current_procedure_agreement(procedure)
        .await?
        .is_some_and(|agreement| agreement.signed_at.is_some()))
}

/// The agreement type a public signing `type` segment names, or `None` for a
/// procedure consent or anything unknown.
pub fn agreement_type(document_type: &str) -> Option<PatientAgreementType> {
    Some(match document_type {
        "image-authorization" => PatientAgreementType::ImageAuthorization,
        "anamnese" => PatientAgreementType::Anamnese,
        "contrato-prestacao-servicos" => PatientAgreementType::ContratoPrestacaoServicos,
        "contrato-pagamento-antecipado" => PatientAgreementType::ContratoPagamentoAntecipado,
        "desistencia-interrupcao" => PatientAgreementType::DesistenciaInterrupcao,
        _ => return None,
    })
}

/// Contracts carry figures only the clinic can state, so the link points at
/// one prepared draft; the questionnaires the patient fills in themselves.
pub fn requires_clinic_draft(kind: PatientAgreementType) -> bool {
    !matches!(
        kind,
        PatientAgreementType::Anamnese | PatientAgreementType::ImageAuthorization
    )
}

/// RFC 2104 over SHA-256, written out because the `hmac` crate this app
/// depends on is built for a newer `digest` than `sha2`...
fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;

    let mut padded = [0u8; BLOCK];
    if key.len() > BLOCK {
        padded[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        padded[..key.len()].copy_from_slice(key);
    }

    let inner = Sha256::new()
        .chain_update(padded.map(|byte| byte ^ 0x36))
        .chain_update(message)
        .finalize();

    Sha256::new()
        .chain_update(padded.map(|byte| byte ^ 0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

fn is_untouched(issuance: &SigningLinkIssuance) -> bool {
    issuance.is_usable() && issuance.delivered_at.is_none()
}

async fn current_agreement(patient: &Patient, kind: PatientAgreementType) -> laravel::Result<Option<PatientAgreement>> {
    PatientAgreement::query()
        .filter(PatientAgreement::patient_id.eq(patient.id))
        .filter(PatientAgreement::kind.eq(kind))
        .filter(PatientAgreement::superseded_at.is_null())
        .order_by(PatientAgreement::version.desc())
        .first()
        .await
}

async fn current_procedure_agreement(procedure: &Procedure) -> laravel::Result<Option<ProcedureAgreement>> {
    ProcedureAgreement::query()
        .filter(ProcedureAgreement::procedure_id.eq(procedure.id))
        .filter(ProcedureAgreement::superseded_at.is_null())
        .order_by(ProcedureAgreement::version.desc())
        .first()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_hashes_the_signature_parameter() {
        let url = "http://localhost/assinar/anamnese/7?expires=2000000000&signature=abc123";

        assert_eq!(fingerprint(url), hex::encode(Sha256::digest("abc123")));
        assert_eq!(fingerprint("http://localhost/assinar"), hex::encode(Sha256::digest("")));
    }

    #[test]
    fn hmac_matches_rfc_4231() {
        assert_eq!(
            hex::encode(hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex::encode(hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn the_masked_number_keeps_only_what_identifies_the_line() {
        assert_eq!(mask_phone(Some("(31) 98765-4321")).as_deref(), Some("(31) 9****-4321"));
        assert_eq!(mask_phone(Some("123")).as_deref(), Some("***"));
        assert_eq!(mask_phone(Some("")), None);
        assert_eq!(mask_phone(None), None);
    }

    #[test]
    fn the_rank_says_how_far_the_link_travelled() {
        use LinkDeliveryChannel::*;

        assert!(Copy.is_weaker_than(Some(WhatsApp)));
        assert!(Copy.is_weaker_than(Some(Share)));
        assert!(!Copy.is_weaker_than(Some(Copy)));
        assert!(!Copy.is_weaker_than(None));
        assert!(!WhatsApp.is_weaker_than(Some(Share)));
        assert!(!Displayed.records_delivery());
        assert!(Copy.records_delivery());
    }

    #[test]
    fn public_signing_types_name_agreement_types() {
        assert_eq!(agreement_type("anamnese"), Some(PatientAgreementType::Anamnese));
        assert_eq!(
            agreement_type("contrato-pagamento-antecipado"),
            Some(PatientAgreementType::ContratoPagamentoAntecipado)
        );
        assert_eq!(agreement_type("procedure"), None);
        assert!(!requires_clinic_draft(PatientAgreementType::ImageAuthorization));
        assert!(requires_clinic_draft(PatientAgreementType::DesistenciaInterrupcao));
    }
}
