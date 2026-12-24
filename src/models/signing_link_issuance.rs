use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Patient, User};
use crate::support::signing_links::{self, ShareLink};
use crate::support::ulid::Ulid;

/// One signing link, and what became of it: evidence of how the chance to
/// sign reached the person who took it, not of the signature itself.
///
/// The URL is never stored. A signed URL is reproducible from its document
/// and expiry, so [`SigningLinkIssuance::signed_url`] rebuilds it instead of
/// keeping a bearer credential for a clinical document in a column.
#[model]
pub struct SigningLinkIssuance {
    pub id: i64,
    pub ulid: Ulid,
    pub issued_by_user_id: Option<i64>,
    pub patient_id: Option<i64>,
    pub document_type: String,
    pub model_id: i64,
    pub link_fingerprint: String,
    pub expires_at: Timestamp,
    pub delivery_channel: Option<LinkDeliveryChannel>,
    pub recipient_phone_masked: Option<String>,
    pub recipient_phone_sha256: Option<String>,
    pub delivered_at: Option<Timestamp>,
    pub first_opened_at: Option<Timestamp>,
    pub consumed_at: Option<Timestamp>,
    pub signature_event_id: Option<i64>,
    pub revoked_at: Option<Timestamp>,
    pub revoked_by_user_id: Option<i64>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "issued_by_user_id")]
    pub issued_by: BelongsTo<Option<User>>,
    #[belongs_to]
    pub patient: BelongsTo<Option<Patient>>,
    #[belongs_to(foreign_key = "revoked_by_user_id")]
    pub revoked_by: BelongsTo<Option<User>>,
}

impl SigningLinkIssuance {
    /// The links that still work, the query-side twin of [`Self::is_usable`].
    pub fn active() -> Condition {
        SigningLinkIssuance::revoked_at.is_null()
            & SigningLinkIssuance::consumed_at.is_null()
            & SigningLinkIssuance::expires_at.gt(laravel::now().timestamp())
    }

    /// The links issued for one document of one patient.
    pub fn for_document(patient_id: i64, document_type: &str, model_id: i64) -> Condition {
        SigningLinkIssuance::patient_id.eq(patient_id)
            & SigningLinkIssuance::document_type.eq(document_type)
            & SigningLinkIssuance::model_id.eq(model_id)
    }

    pub fn is_revoked(&self) -> bool {
        self.revoked_at.is_some()
    }

    pub fn is_usable(&self) -> bool {
        !self.is_revoked() && self.consumed_at.is_none() && self.expires_at.is_future()
    }

    /// The signing link itself, rebuilt from what was recorded.
    pub fn signed_url(&self) -> laravel::Result<String> {
        signing_links::signed_url(&self.document_type, self.model_id, self.expires_at)
    }

    /// Everything the share buttons work from, and nothing else.
    pub fn share_link(&self) -> laravel::Result<ShareLink> {
        Ok(ShareLink {
            ulid: self.ulid.to_string(),
            url: self.signed_url()?,
        })
    }

    /// The issuance a signing page's fingerprint belongs to.
    pub async fn for_fingerprint(fingerprint: &str) -> laravel::Result<Option<Self>> {
        SigningLinkIssuance::query()
            .filter(SigningLinkIssuance::link_fingerprint.eq(fingerprint))
            .first()
            .await
    }
}

/// How a signing link reached the person who signed with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum LinkDeliveryChannel {
    Displayed,
    Copy,
    Share,
    WhatsApp,
}

impl LinkDeliveryChannel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Displayed => "Exibido na tela da clínica",
            Self::Copy => "Link copiado pela clínica",
            Self::Share => "Compartilhado pelo dispositivo da clínica",
            Self::WhatsApp => "Enviado por WhatsApp",
        }
    }

    /// How far the link demonstrably travelled, strongest last: addressed to
    /// a known number beats the OS share sheet, which beats the clipboard,
    /// which beats the clinic's own screen.
    pub fn rank(self) -> u8 {
        match self {
            Self::Displayed => 1,
            Self::Copy => 2,
            Self::Share => 3,
            Self::WhatsApp => 4,
        }
    }

    /// Whether recording this channel over `other` would lower what is claimed.
    pub fn is_weaker_than(self, other: Option<Self>) -> bool {
        other.is_some_and(|other| self.rank() < other.rank())
    }

    /// Showing a URL on the clinic's own screen has not reached the patient,
    /// so `Displayed` stays for rows that already carry it but is never
    /// written again: a fabricated delivery is worse than a missing one.
    pub fn records_delivery(self) -> bool {
        self != Self::Displayed
    }
}

#[factory(SigningLinkIssuance)]
pub struct SigningLinkIssuanceFactory;

impl SigningLinkIssuanceFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SigningLinkIssuance> {
        create!(SigningLinkIssuance {
            ulid: Ulid::generate(),
            issued_by: User::factory(),
            patient: Patient::factory(),
            document_type: "image-authorization",
            model_id: 1,
            link_fingerprint: crate::support::signatures::hash(&fake.uuid().to_string()),
            expires_at: laravel::now().plus(7.days()).timestamp(),
            ip_address: "203.0.113.10",
            user_agent: "Mozilla/5.0",
        })
    }

    pub fn revoked(self) -> Self {
        self.state(|issuance, _| {
            issuance
                .revoked_at(laravel::now().timestamp())
                .revoked_by(User::factory())
        })
    }
}
