use laravel::model::{Faker, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[model]
pub struct Lead {
    pub id: i64,
    pub name: String,
    pub whatsapp: String,
    pub email: String,
    pub profession: LeadProfession,
    #[default]
    pub interested_in_nudges: bool,
    #[default]
    pub status: LeadStatus,
    pub consent_accepted_at: Timestamp,
    pub consent_version: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub invited_at: Option<Timestamp>,
    pub invited_by_user_id: Option<i64>,
    pub invite_expires_at: Option<Timestamp>,
    pub registered_at: Option<Timestamp>,
    pub user_id: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Lead {
    /// How long an invite may stay open, in hours: the PHP
    /// `InviteLead::ALLOWED_EXPIRY_HOURS`.
    pub const INVITE_EXPIRY_HOURS: [i64; 4] = [24, 72, 168, 720];

    pub const DEFAULT_INVITE_EXPIRY_HOURS: i64 = 72;

    /// Stamps the lead as invited by `admin` until `hours` from now. Only the
    /// lead moves: minting and mailing the link is [`invitations::send`]'s
    /// job. A lead that already registered keeps that status.
    ///
    /// [`invitations::send`]: crate::support::invitations::send
    pub async fn invite(&mut self, admin: &User, hours: i64) -> laravel::Result<()> {
        Self::ensure_invite_expiry(hours)?;

        let now = laravel::now();
        let status = match self.status {
            LeadStatus::Registered => LeadStatus::Registered,
            _ => LeadStatus::Invited,
        };

        update!(self {
            status: status,
            invited_at: now.timestamp(),
            invited_by_user_id: admin.id,
            invite_expires_at: now.plus(hours.hours()).timestamp(),
        })
        .await?;

        Ok(())
    }

    pub fn ensure_invite_expiry(hours: i64) -> laravel::Result<()> {
        if Self::INVITE_EXPIRY_HOURS.contains(&hours) {
            return Ok(());
        }

        Err(laravel::Error::msg(format!(
            "Expiry hours must be one of: {:?}",
            Self::INVITE_EXPIRY_HOURS
        )))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
pub enum LeadProfession {
    #[serde(rename = "dentista")]
    Dentist,
    #[serde(rename = "medico")]
    Doctor,
    #[serde(rename = "biomedico")]
    Biomedical,
    #[serde(rename = "enfermeiro")]
    Nurse,
    #[serde(rename = "outro")]
    Other,
}

impl LeadProfession {
    pub const ALL: [Self; 5] = [Self::Dentist, Self::Doctor, Self::Biomedical, Self::Nurse, Self::Other];

    pub fn value(self) -> &'static str {
        match self {
            Self::Dentist => "dentista",
            Self::Doctor => "medico",
            Self::Biomedical => "biomedico",
            Self::Nurse => "enfermeiro",
            Self::Other => "outro",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dentist => "Dentista",
            Self::Doctor => "Médico(a)",
            Self::Biomedical => "Biomédico(a)",
            Self::Nurse => "Enfermeiro(a)",
            Self::Other => "Outro",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
pub enum LeadStatus {
    #[default]
    #[serde(rename = "novo")]
    New,
    #[serde(rename = "convidado")]
    Invited,
    #[serde(rename = "cadastrado")]
    Registered,
}

impl LeadStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::New => "Novo",
            Self::Invited => "Convidado",
            Self::Registered => "Cadastrado",
        }
    }
}

#[factory(Lead)]
pub struct LeadFactory;

impl LeadFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Lead> {
        create!(Lead {
            name: fake.name(),
            whatsapp: format!("5531{}", fake.unique().number(900_000_000..=999_999_999)),
            email: fake.unique().email(),
            profession: LeadProfession::Dentist,
            consent_accepted_at: laravel::now(),
            consent_version: "2026-09",
        })
    }
}
