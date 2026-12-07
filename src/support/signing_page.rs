//! The public signing page: what a signing link opens, how far the signer
//! has got, and what closes the link once they have signed.
//!
//! The signed URL is the only credential, so the page trusts nothing the
//! browser holds. Every request re-resolves the document from the identifiers
//! the signed route carries, and the steps already passed live in the session
//! under the link's own fingerprint, the way the Livewire page kept them in
//! locked properties.

use laravel::config::Section;
use laravel::model::{Fill, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::{Timestamp, civil};
use laravel::validation::Sometimes;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{
    GuardianRelationship, IdentityChallengeOutcome, Patient, PatientAgreement, PatientAgreementType, PendingSignature,
    Procedure, SignatureEvent, SignatureProvenance, SignerRole, SigningChannel, SigningLinkIssuance, User,
};
use crate::support::patient_agreements::{self, Guardian};
use crate::support::signatures::evidence::{Signable, SignatureRequest};
use crate::support::signatures::{archiver, content_hash, electronic_means_terms};
use crate::support::signing_links::Origin;
use crate::support::{identity, procedure_agreements, signing_links};

/// The identity challenge's ceiling: five wrong answers on one link from one
/// address lock it for ten minutes. Route throttling alone never reached the
/// Livewire action, so the challenge limits itself.
const MAX_ATTEMPTS: u32 = 5;
const DECAY_MINUTES: i64 = 10;

/// How long the download link handed over on completion stays open.
pub const DOWNLOAD_TTL_MINUTES: i64 = 15;

/// The fields the challenge proves, in the order the evidence lists them.
const CHALLENGE_FIELDS: [&str; 2] = ["cpf", "birth_date"];

/// The value a procedure term's events store in `document_type`.
const PROCEDURE_DOCUMENT_TYPE: &str = "procedure";

/// The PHP app's `signatures.links.require_issuance` and
/// `signatures.minors.mode`.
#[derive(Debug, Clone, Section)]
pub struct SigningPageSettings {
    /// Refuses links with no issuance row. Off until links issued before
    /// issuances were recorded have expired.
    #[env("SIGNATURES_REQUIRE_LINK_ISSUANCE", default = false)]
    pub require_issuance: bool,
    /// `guardian` takes a minor's signature from their legal guardian;
    /// `block` refuses it and sends them to the clinic.
    #[env("SIGNATURES_MINORS_MODE", default = "guardian")]
    pub minors_mode: String,
}

impl SigningPageSettings {
    fn blocks_minors() -> bool {
        laravel::config().section::<Self>().minors_mode == "block"
    }
}

/// A document the page can take a signature on, by the route's `type`
/// segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Document {
    ImageAuthorization,
    Anamnese,
    /// A procedure's consent term, addressed by the procedure's id.
    Procedure,
    /// The service contract the clinic prepared, addressed by the draft's id.
    ServiceContract,
    /// The withdrawal / interruption term the clinic prepared, addressed by
    /// the draft's id.
    WithdrawalTerm,
    /// The prepaid contract the clinic generated and the professional
    /// already signed, addressed by the contract's id.
    PrepaidContract,
}

impl Document {
    pub fn from_segment(segment: &str) -> Option<Self> {
        match segment {
            "image-authorization" => Some(Self::ImageAuthorization),
            "anamnese" => Some(Self::Anamnese),
            "procedure" => Some(Self::Procedure),
            "contrato-prestacao-servicos" => Some(Self::ServiceContract),
            "desistencia-interrupcao" => Some(Self::WithdrawalTerm),
            "contrato-pagamento-antecipado" => Some(Self::PrepaidContract),
            _ => None,
        }
    }

    pub fn segment(self) -> &'static str {
        match self {
            Self::ImageAuthorization => "image-authorization",
            Self::Anamnese => "anamnese",
            Self::Procedure => "procedure",
            Self::ServiceContract => "contrato-prestacao-servicos",
            Self::WithdrawalTerm => "desistencia-interrupcao",
            Self::PrepaidContract => "contrato-pagamento-antecipado",
        }
    }

    /// The patient document this is, or `None` for a procedure's term.
    pub fn kind(self) -> Option<PatientAgreementType> {
        match self {
            Self::ImageAuthorization => Some(PatientAgreementType::ImageAuthorization),
            Self::Anamnese => Some(PatientAgreementType::Anamnese),
            Self::Procedure => None,
            Self::ServiceContract => Some(PatientAgreementType::ContratoPrestacaoServicos),
            Self::WithdrawalTerm => Some(PatientAgreementType::DesistenciaInterrupcao),
            Self::PrepaidContract => Some(PatientAgreementType::ContratoPagamentoAntecipado),
        }
    }

    /// What the signature step is headed with.
    pub fn title(self) -> &'static str {
        match self {
            Self::ImageAuthorization => "Autorização de Uso de Imagem",
            Self::Anamnese => "Assinar Anamnese",
            Self::Procedure => "Termo de Consentimento",
            Self::ServiceContract => "Contrato de Prestação de Serviços",
            Self::WithdrawalTerm => "Desistência / Interrupção de Tratamento",
            Self::PrepaidContract => "Contrato com Pagamento Antecipado",
        }
    }

    /// The line under the signature step's title, when the document itself
    /// says nothing more specific.
    pub fn hint(self) -> Option<&'static str> {
        match self {
            Self::PrepaidContract => Some("Leia todo o contrato antes de assinar"),
            _ => None,
        }
    }

    /// Whether the professional signs too, before the patient does.
    pub fn is_co_signed(self) -> bool {
        self == Self::PrepaidContract
    }

    /// Whether the signer answers something before the signature, rather
    /// than signing a document the clinic prepared.
    pub fn asks_questions(self) -> bool {
        matches!(self, Self::ImageAuthorization | Self::Anamnese)
    }
}

/// What the link's id names: the patient a questionnaire is for, the
/// procedure whose term it is, or the draft the clinic prepared.
pub enum Subject {
    Patient,
    Procedure(Procedure),
    Draft(PatientAgreement),
}

impl Subject {
    /// The link's model and the patient behind it. An archived patient can no
    /// longer be signed for.
    async fn resolve(document: Document, model_id: i64) -> laravel::Result<Option<(Self, Patient)>> {
        let (subject, patient_id) = match document {
            Document::ImageAuthorization | Document::Anamnese => (Self::Patient, model_id),
            Document::Procedure => {
                let Some(procedure) = Procedure::find(model_id).await? else {
                    return Ok(None);
                };

                // `Other` has no term written, so there is nothing to sign...
                if procedure_agreements::document_view(procedure.category).is_none() {
                    return Ok(None);
                }

                let patient_id = procedure.patient_id;
                (Self::Procedure(procedure), patient_id)
            }
            Document::ServiceContract | Document::WithdrawalTerm | Document::PrepaidContract => {
                let Some(kind) = document.kind() else {
                    return Ok(None);
                };
                let draft = PatientAgreement::query()
                    .filter(PatientAgreement::id.eq(model_id))
                    .filter(PatientAgreement::kind.eq(kind))
                    .first()
                    .await?;
                let Some(draft) = draft else {
                    return Ok(None);
                };

                let patient_id = draft.patient_id;
                (Self::Draft(draft), patient_id)
            }
        };

        let patient = Patient::query()
            .filter(Patient::id.eq(patient_id))
            .filter(Patient::deleted_at.is_null())
            .first()
            .await?;

        Ok(patient.map(|patient| (subject, patient)))
    }
}

/// What the link is good for right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkStatus {
    /// The clinic cancelled the link before it expired.
    Revoked,
    AlreadySigned,
    /// A co-signed contract the professional has no signature waiting on, so
    /// the patient alone cannot complete it.
    ProfessionalSignatureMissing,
    Open,
}

/// A signing link resolved from its signed route.
pub struct SigningLink {
    pub document: Document,
    pub model_id: i64,
    pub subject: Subject,
    pub patient: Patient,
    /// Every archived document is filed under the owning professional.
    pub professional: User,
    pub fingerprint: String,
    pub expires_at: Option<Timestamp>,
    pub issuance_id: Option<i64>,
    pub status: LinkStatus,
    /// The professional's signature applied when a co-signed contract was
    /// generated, waiting for the patient's.
    pub professional_signature: Option<PendingSignature>,
}

/// Resolves a link: the document it points at, whether its issuance was
/// revoked, and whether the document is already signed. Opening an issued
/// link records the first time it was opened, once.
///
/// The identifiers come from the signed route, which is the trust boundary:
/// a public link is reachable without a professional, so there is no owner
/// to scope against.
pub async fn open(
    document_type: &str,
    model_id: &str,
    fingerprint: String,
    expires: Option<i64>,
) -> laravel::Result<SigningLink> {
    let document = Document::from_segment(document_type).ok_or_else(|| laravel::abort(404))?;
    let model_id: i64 = model_id.parse().map_err(|_| laravel::abort(404))?;

    let (subject, patient) = Subject::resolve(document, model_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let professional = patient.user().first().await?.ok_or_else(|| laravel::abort(404))?;
    let expires_at = expires.map(Timestamp::from_second).transpose()?;

    let issuance = SigningLinkIssuance::for_fingerprint(&fingerprint).await?;

    let mut link = SigningLink {
        document,
        model_id,
        subject,
        patient,
        professional,
        fingerprint,
        expires_at,
        issuance_id: None,
        status: LinkStatus::Open,
        professional_signature: None,
    };

    match issuance {
        Some(issuance) if issuance.is_revoked() => {
            link.status = LinkStatus::Revoked;

            return Ok(link);
        }
        Some(mut issuance) => {
            link.issuance_id = Some(issuance.id);

            if issuance.first_opened_at.is_none() {
                update!(issuance {
                    first_opened_at: Some(laravel::now().timestamp())
                })
                .await?;
            }
        }
        None => laravel::abort_if(laravel::config().section::<SigningPageSettings>().require_issuance, 404)?,
    }

    if link.is_signed().await? {
        link.status = LinkStatus::AlreadySigned;

        return Ok(link);
    }

    // A contract the professional never signed cannot be completed by the
    // patient alone, so the page says so before asking them for anything.
    if let (true, Subject::Draft(draft)) = (document.is_co_signed(), &link.subject) {
        link.professional_signature =
            patient_agreements::pending_professional_signature(draft, &link.professional).await?;

        if link.professional_signature.is_none() {
            link.status = LinkStatus::ProfessionalSignatureMissing;
        }
    }

    Ok(link)
}

impl SigningLink {
    async fn is_signed(&self) -> laravel::Result<bool> {
        match (&self.subject, self.document.kind()) {
            (Subject::Procedure(procedure), _) => Ok(procedure_agreements::current(procedure)
                .await?
                .is_some_and(|agreement| agreement.signed_at.is_some())),
            (Subject::Draft(draft), _) => Ok(draft.is_signed()),
            (Subject::Patient, Some(kind)) => Ok(PatientAgreement::current(&self.patient, kind)
                .await?
                .is_some_and(|agreement| agreement.is_signed())),
            (Subject::Patient, None) => Ok(false),
        }
    }

    /// The document as it will be printed: built from the signer's answers,
    /// from the figures the clinic prepared, or, for a procedure, with its
    /// face marking drawn in and nothing left to fill.
    pub fn preview(&self, answers: Option<&Value>) -> laravel::Result<String> {
        match (&self.subject, self.document.kind()) {
            (Subject::Procedure(procedure), _) => {
                Ok(procedure_agreements::preview(procedure, &self.patient, &self.professional)?.unwrap_or_default())
            }
            // The image applied when the contract was generated, not whatever
            // the account happens to hold today...
            (_, Some(kind)) => patient_agreements::preview_with(
                kind,
                &self.patient,
                &self.professional,
                self.form_data(answers).as_ref().unwrap_or(&Value::Null),
                match &self.professional_signature {
                    Some(pending) => serde_json::json!({ "professional_signature": pending.signature_data }),
                    None => Value::Null,
                },
            ),
            (_, None) => Ok(String::new()),
        }
    }

    /// What the signed document is built from and stores: the signer's own
    /// answers, or the prepared draft exactly as the clinic sent it, so a
    /// leaked link cannot alter a single figure.
    pub fn form_data(&self, answers: Option<&Value>) -> Option<Value> {
        match &self.subject {
            Subject::Draft(draft) => draft.form_data.clone(),
            _ => answers.cloned(),
        }
    }
}

/// The fingerprint a request's signed URL carries: the hash of its
/// `signature`, as the issuance recorded it.
pub fn fingerprint_of(request: &Request) -> String {
    signing_links::fingerprint(&request.full_url())
}

/// A query parameter as it arrived. The signed URL covers it, so the value is
/// the one the server signed.
pub fn query_param(request: &Request, name: &str) -> Option<String> {
    request
        .uri()
        .query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))
        .map(|value| {
            percent_encoding::percent_decode_str(value)
                .decode_utf8_lossy()
                .into_owned()
        })
}

/// How the signer proves who they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityMode {
    /// Both CPF and date of birth are on file and get compared.
    Challenge,
    /// One is on file and compared; the other is stated.
    Mixed,
    /// Neither is on file, so the signer states both.
    Declare,
}

/// The fields on file, which the signer proves rather than restates.
pub fn challenged_fields(patient: &Patient) -> Vec<&'static str> {
    let missing = patient.missing_challenge_fields();

    CHALLENGE_FIELDS
        .into_iter()
        .filter(|field| !missing.contains(field))
        .collect()
}

pub fn identity_mode(patient: &Patient) -> IdentityMode {
    match patient.missing_challenge_fields().len() {
        0 => IdentityMode::Challenge,
        1 => IdentityMode::Mixed,
        _ => IdentityMode::Declare,
    }
}

/// How strongly the identity step proved the signer.
pub fn outcome_of(challenged: &[&str]) -> IdentityChallengeOutcome {
    match challenged.len() {
        2 => IdentityChallengeOutcome::Verified,
        1 => IdentityChallengeOutcome::PartiallyVerified,
        _ => IdentityChallengeOutcome::Declared,
    }
}

/// The guardian who identified themselves on the link.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StatedGuardian {
    pub name: String,
    pub cpf: String,
    pub relationship: GuardianRelationship,
}

impl From<&StatedGuardian> for Guardian {
    fn from(guardian: &StatedGuardian) -> Self {
        Self {
            name: guardian.name.clone(),
            cpf: guardian.cpf.clone(),
            relationship: guardian.relationship,
        }
    }
}

/// The steps a signer has passed on one link, kept in their session.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Progress {
    pub identity: Option<IdentityChallengeOutcome>,
    pub attempts: i16,
    pub guardian: Option<StatedGuardian>,
    /// The document's answers, as they are printed and stored.
    pub answers: Option<Value>,
}

impl Progress {
    pub fn of(session: &Session, fingerprint: &str) -> Self {
        session.get(&key(fingerprint)).unwrap_or_default()
    }

    pub fn save(&self, session: &Session, fingerprint: &str) {
        session.put(&key(fingerprint), self);
    }

    pub fn forget(session: &Session, fingerprint: &str) {
        session.forget(&key(fingerprint));
    }
}

fn key(fingerprint: &str) -> String {
    format!("public_sign.{fingerprint}")
}

/// Handed to the page once, right after signing: the step after `complete`
/// is `already_signed`, and the download link is never shown again.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Completion {
    pub fingerprint: String,
    pub download_url: String,
}

const COMPLETION_KEY: &str = "public_sign_completed";

impl Completion {
    pub fn flash(&self, session: &Session) {
        session.flash(COMPLETION_KEY, self);
    }

    pub fn of(session: &Session, fingerprint: &str) -> Option<Self> {
        session
            .get::<Self>(COMPLETION_KEY)
            .filter(|completion| completion.fingerprint == fingerprint)
    }
}

/// Where the signer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Revoked,
    AlreadySigned,
    ProfessionalSignatureMissing,
    Identity,
    BlockedMinor,
    Guardian,
    Form,
    Signature,
    Complete,
}

/// The step the link opens at. The identity step is the second factor, so
/// it is never skipped.
pub fn step(link: &SigningLink, progress: &Progress) -> laravel::Result<Step> {
    match link.status {
        LinkStatus::Revoked => return Ok(Step::Revoked),
        LinkStatus::AlreadySigned => return Ok(Step::AlreadySigned),
        LinkStatus::ProfessionalSignatureMissing => return Ok(Step::ProfessionalSignatureMissing),
        LinkStatus::Open => {}
    }

    if progress.identity.is_none() {
        return Ok(Step::Identity);
    }

    // A minor cannot bind themselves (Código Civil art. 5º).
    if patient_agreements::requires_guardian(&link.patient)? {
        if SigningPageSettings::blocks_minors() {
            return Ok(Step::BlockedMinor);
        }

        if progress.guardian.is_none() {
            return Ok(Step::Guardian);
        }
    }

    if link.document.asks_questions() && progress.answers.is_none() {
        return Ok(Step::Form);
    }

    Ok(Step::Signature)
}

/// One comparison against the cadastro, for whichever fields are on file.
pub struct Challenge<'a> {
    pub on_file_cpf: Option<&'a str>,
    pub declared_cpf: Option<&'a str>,
    pub on_file_birth_date: Option<civil::Date>,
    pub declared_birth_date: Option<civil::Date>,
    /// The signer's own challenge clears the limiter on a match; the
    /// guardian's never has, which the PHP app keeps as it is.
    pub clears_limiter: bool,
}

pub enum ChallengeResult {
    Matched,
    Mismatched,
    TooManyAttempts { seconds: u64 },
}

/// Compares what the signer declared with what the clinic holds, behind a
/// limiter keyed by the link and the requester's address, so locking one
/// link never locks another link to the same patient.
pub async fn confirm(fingerprint: &str, ip: &str, challenge: Challenge<'_>) -> laravel::Result<ChallengeResult> {
    let key = format!("sign-identity:{fingerprint}|{ip}");
    let limit = Limit::per(MAX_ATTEMPTS, DECAY_MINUTES.minutes());

    if let Err(throttled) = rate_limit::check(&key, limit).await? {
        return Ok(ChallengeResult::TooManyAttempts {
            seconds: throttled.retry_after().as_secs().max(1),
        });
    }

    let cpf_matches = challenge.on_file_cpf.is_none_or(|on_file| {
        archiver::constant_time_eq(
            identity::digits_of(on_file).as_bytes(),
            identity::digits_of(challenge.declared_cpf.unwrap_or_default()).as_bytes(),
        )
    });
    let birth_date_matches = challenge
        .on_file_birth_date
        .is_none_or(|on_file| challenge.declared_birth_date == Some(on_file));

    if cpf_matches && birth_date_matches {
        if challenge.clears_limiter {
            rate_limit::clear(&key).await?;
        }

        return Ok(ChallengeResult::Matched);
    }

    rate_limit::hit(&key, limit).await?;

    Ok(ChallengeResult::Mismatched)
}

/// What the signer stated about themselves because the clinic did not hold
/// it.
#[derive(Default, Fill)]
#[fills(Patient)]
pub struct DeclaredIdentity {
    pub cpf: Sometimes<Option<String>>,
    pub birth_date: Sometimes<Option<civil::Date>>,
    pub cep: Sometimes<Option<String>>,
    pub logradouro: Sometimes<Option<String>>,
    pub numero: Sometimes<Option<String>>,
    pub bairro: Sometimes<Option<String>>,
    pub cidade: Sometimes<Option<String>>,
    pub uf: Sometimes<Option<String>>,
}

/// The statement as it may be written: only the fields that were genuinely
/// missing. A leaked link must never overwrite identification on file, even
/// for a field the signer sent a value for. `complemento` is never written,
/// since it is not a field a contract requires.
pub struct Declaration {
    pub cpf: Option<String>,
    pub birth_date: Option<civil::Date>,
    pub address: [(&'static str, Option<String>); 6],
}

pub async fn declare(patient: &mut Patient, declaration: Declaration) -> laravel::Result<()> {
    let missing_contract = patient.missing_contract_fields();
    let missing_challenge = patient.missing_challenge_fields();
    let present = |value: Option<String>| Sometimes::Present(value.filter(|value| !value.trim().is_empty()));

    let mut declared = DeclaredIdentity::default();
    let mut changed = false;

    if missing_contract.contains(&"cpf") && declaration.cpf.is_some() {
        declared.cpf = present(declaration.cpf);
        changed = true;
    }

    for (field, value) in declaration.address {
        if !missing_contract.contains(&field) || value.is_none() {
            continue;
        }

        let slot = match field {
            "cep" => &mut declared.cep,
            "logradouro" => &mut declared.logradouro,
            "numero" => &mut declared.numero,
            "bairro" => &mut declared.bairro,
            "cidade" => &mut declared.cidade,
            "uf" => &mut declared.uf,
            _ => continue,
        };

        *slot = present(value);
        changed = true;
    }

    if missing_challenge.contains(&"birth_date") && declaration.birth_date.is_some() {
        declared.birth_date = Sometimes::Present(declaration.birth_date);
        changed = true;
    }

    if changed {
        update!(patient { ..declared }).await?;
    }

    Ok(())
}

/// The evidence a public-link signature carries. Nobody from the clinic was
/// there, so nothing is attested; the identity is what the challenge proved.
pub fn public_request<'a>(
    link: &'a SigningLink,
    progress: &Progress,
    signature_data: String,
    origin: &Origin,
) -> laravel::Result<SignatureRequest<'a>> {
    let patient = &link.patient;
    let guardian = match patient_agreements::requires_guardian(patient)? {
        true => progress.guardian.as_ref(),
        false => None,
    };

    let (role, name) = match guardian {
        Some(guardian) => (SignerRole::LegalGuardian, guardian.name.clone()),
        None => (SignerRole::Patient, patient.name.clone()),
    };

    let document_type = match link.document.kind() {
        Some(kind) => kind_value(kind),
        None => PROCEDURE_DOCUMENT_TYPE.to_owned(),
    };

    let mut request = SignatureRequest::new(
        patient,
        &link.professional,
        document_type,
        signature_data,
        role,
        name,
        SigningChannel::PublicLink,
    );

    match &link.subject {
        Subject::Procedure(procedure) => request.document_subtype = Some(procedure.category.value().to_owned()),
        Subject::Draft(draft) => {
            request.signed_content_sha256 = Some(content_hash::of(draft.form_data.as_ref().unwrap_or(&Value::Null)));
        }
        Subject::Patient => {}
    }

    let challenged = challenged_fields(patient);

    request.identity_outcome = progress.identity.unwrap_or(IdentityChallengeOutcome::Unknown);
    request.challenged_fields =
        (!challenged.is_empty()).then(|| challenged.iter().map(|field| (*field).to_owned()).collect());
    request.identity_attempts = progress.attempts;
    request.link_fingerprint = Some(link.fingerprint.clone());
    request.link_issuance_id = link.issuance_id;
    request.link_expires_at = link.expires_at;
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

    Ok(request)
}

/// Closes the link out once the signature is recorded: the signing party's
/// own event, which the download link names, and the issuance marked as
/// consumed by it.
pub async fn consume(link: &SigningLink, signed: Signable) -> laravel::Result<SignatureEvent> {
    let event = SignatureEvent::query()
        .filter(SignatureEvent::signable_type.eq(signed.morph_type()))
        .filter(SignatureEvent::signable_id.eq(signed.id()))
        .filter(SignatureEvent::signer_role.is_in([SignerRole::Patient, SignerRole::LegalGuardian]))
        .filter(SignatureEvent::signing_channel.eq(SigningChannel::PublicLink))
        .filter(SignatureEvent::provenance.eq(SignatureProvenance::Live))
        .filter(SignatureEvent::link_fingerprint.eq(&link.fingerprint))
        .order_by(SignatureEvent::signed_at.desc())
        .first_or_fail()
        .await?;

    if let Some(issuance_id) = link.issuance_id {
        update!(SigningLinkIssuance::query().filter(SigningLinkIssuance::id.eq(issuance_id)) {
            consumed_at: Some(laravel::now().timestamp()),
            signature_event_id: Some(event.id),
        })
        .await?;
    }

    Ok(event)
}

/// The value the PHP app stores in `document_type`.
fn kind_value(kind: PatientAgreementType) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_types_open() {
        assert_eq!(
            Document::from_segment("image-authorization"),
            Some(Document::ImageAuthorization)
        );
        assert_eq!(Document::from_segment("anamnese"), Some(Document::Anamnese));
        assert_eq!(Document::from_segment("procedure"), Some(Document::Procedure));
        assert_eq!(
            Document::from_segment("contrato-prestacao-servicos"),
            Some(Document::ServiceContract)
        );
        assert_eq!(
            Document::from_segment("desistencia-interrupcao"),
            Some(Document::WithdrawalTerm)
        );
        assert_eq!(
            Document::from_segment("contrato-pagamento-antecipado"),
            Some(Document::PrepaidContract)
        );
        assert_eq!(Document::from_segment("contrato-servicos"), None);
        assert_eq!(Document::ImageAuthorization.segment(), "image-authorization");
    }

    #[test]
    fn every_document_answers_to_its_own_segment() {
        for document in [
            Document::ImageAuthorization,
            Document::Anamnese,
            Document::Procedure,
            Document::ServiceContract,
            Document::WithdrawalTerm,
            Document::PrepaidContract,
        ] {
            assert_eq!(Document::from_segment(document.segment()), Some(document));
        }
    }

    #[test]
    fn the_outcome_names_how_much_was_compared() {
        assert_eq!(outcome_of(&["cpf", "birth_date"]), IdentityChallengeOutcome::Verified);
        assert_eq!(outcome_of(&["cpf"]), IdentityChallengeOutcome::PartiallyVerified);
        assert_eq!(outcome_of(&[]), IdentityChallengeOutcome::Declared);
    }
}
