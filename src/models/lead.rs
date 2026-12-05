use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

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
    pub invite_expires_at: Option<Timestamp>,
    pub registered_at: Option<Timestamp>,
    pub user_id: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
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
