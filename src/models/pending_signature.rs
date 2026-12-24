use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::{ProfessionalCouncil, SignerRole, User};
use crate::support::signatures::{self, archiver, content_hash, professional_terms};
use crate::support::ulid::Ulid;

/// A signature applied to a document that is not finished yet.
///
/// Deliberately ordinary and mutable: this is not evidence until the document
/// is finalised and its contents are copied onto an append-only
/// `SignatureEvent`. Until then the clinic may still edit or discard the
/// draft, and a discarded draft takes its pending signature with it.
#[model]
pub struct PendingSignature {
    pub id: i64,
    pub ulid: Ulid,
    pub signable_type: String,
    pub signable_id: i64,
    pub user_id: i64,
    pub signer_role: SignerRole,
    pub signer_name: String,
    pub signer_cpf: Option<String>,
    pub signer_council: Option<ProfessionalCouncil>,
    pub signer_registry: Option<String>,
    #[serde(skip)]
    pub signature_data: String,
    pub signature_image_sha256: String,
    /// The hash of the figures the signature was given for.
    pub content_sha256: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub accepted_terms_key: Option<String>,
    pub accepted_terms_version: Option<String>,
    pub accepted_terms_hash: Option<String>,
    pub accepted_terms_text: Option<String>,
    pub standing_terms_accepted_at: Option<Timestamp>,
    pub standing_terms_version: Option<String>,
    pub applied_at: Timestamp,
    pub consumed_at: Option<Timestamp>,
    pub signature_event_id: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl PendingSignature {
    /// The signatures still waiting on one document. Order by
    /// `applied_at` descending to take the latest first.
    pub fn pending_for(signable_type: &str, signable_id: i64) -> Condition {
        PendingSignature::consumed_at.is_null()
            & PendingSignature::signable_type.eq(signable_type)
            & PendingSignature::signable_id.eq(signable_id)
    }

    /// Whether the document still holds the figures this signature was given
    /// for.
    pub fn matches(&self, content_sha256: &str) -> bool {
        archiver::constant_time_eq(self.content_sha256.as_bytes(), content_sha256.as_bytes())
    }

    /// The same check over raw form data, hashed exactly as it was when the
    /// signature was applied.
    pub fn matches_form_data(&self, form_data: &Value) -> bool {
        self.matches(&Self::hash_form_data(form_data))
    }

    /// The `content_sha256` a set of form data hashes to.
    pub fn hash_form_data(form_data: &Value) -> String {
        content_hash::of(form_data)
    }
}

#[factory(PendingSignature)]
pub struct PendingSignatureFactory;

impl PendingSignatureFactory {
    /// A professional's signature on an empty `PatientAgreement` draft. The
    /// signable id has no row behind it until agreements are ported.
    fn definition(fake: &mut Faker) -> impl IntoCreate<PendingSignature> {
        let signature = "data:image/png;base64,YXNzaW5hdHVyYS1kby1wcm9maXNzaW9uYWw=";

        create!(PendingSignature {
            ulid: Ulid::generate(),
            signable_type: r"App\Models\PatientAgreement",
            signable_id: fake.number(1..=99_999),
            user: User::factory(),
            signer_role: SignerRole::Professional,
            signer_name: fake.name(),
            signer_cpf: "529.982.247-25",
            signer_council: ProfessionalCouncil::Cro,
            signer_registry: "MG-069427",
            signature_data: signature,
            signature_image_sha256: signatures::hash(signature),
            content_sha256: content_hash::of(&Value::Null),
            ip_address: "203.0.113.10",
            user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)",
            accepted_terms_key: professional_terms::KEY,
            accepted_terms_version: professional_terms::CURRENT_VERSION,
            accepted_terms_hash: signatures::hash(professional_terms::CURRENT_TEXT),
            accepted_terms_text: professional_terms::CURRENT_TEXT,
            standing_terms_accepted_at: laravel::now(),
            standing_terms_version: professional_terms::CURRENT_VERSION,
            applied_at: laravel::now(),
        })
    }

    /// Applied to a given document over the given form data.
    pub fn for_document(self, signable_type: &'static str, signable_id: i64, form_data: &Value) -> Self {
        let content_sha256 = content_hash::of(form_data);

        self.state(move |pending, _| {
            pending
                .signable_type(signable_type)
                .signable_id(signable_id)
                .content_sha256(content_sha256.clone())
        })
    }
}
