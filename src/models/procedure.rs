use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::{Timestamp, civil};
use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::{Patient, ProcedurePhoto, ProcedureReturn};
use crate::support::money::brl;

/// One aesthetic procedure performed on a patient.
#[model]
pub struct Procedure {
    pub id: i64,
    pub patient_id: i64,
    pub title: String,
    pub category: ProcedureCategory,
    pub description: Option<String>,
    pub face_drawing_data: Option<String>,
    pub markers: Option<serde_json::Value>,
    /// In cents.
    pub price: Option<i32>,
    pub payment_method: Option<PaymentMethod>,
    pub paid_at: Option<Timestamp>,
    pub procedure_date: civil::Date,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub patient: BelongsTo<Patient>,
    #[has_many]
    pub photos: HasMany<ProcedurePhoto>,
    #[has_many]
    pub returns: HasMany<ProcedureReturn>,
}

impl Procedure {
    /// `R$ 1.234,56`.
    pub fn formatted_price(&self) -> Option<String> {
        self.price.map(brl)
    }

    /// `paid_at` is the paid/pending state; there is no boolean column.
    pub fn is_paid(&self) -> bool {
        self.paid_at.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub enum ProcedureCategory {
    #[serde(rename = "toxina_botulinica")]
    BotulinumToxin,
    BioStimulator,
    LipsFilling,
    FacialFilling,
    Skinbooster,
    Microagulhamento,
    PdoLiso,
    PdoFarpado,
    Peel,
    Laser,
    Melasma,
    LipoEnzimatica,
    Other,
}

impl ProcedureCategory {
    pub const ALL: [Self; 13] = [
        Self::BotulinumToxin,
        Self::BioStimulator,
        Self::LipsFilling,
        Self::FacialFilling,
        Self::Skinbooster,
        Self::Microagulhamento,
        Self::PdoLiso,
        Self::PdoFarpado,
        Self::Peel,
        Self::Laser,
        Self::Melasma,
        Self::LipoEnzimatica,
        Self::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::BotulinumToxin => "Toxina Botulínica",
            Self::BioStimulator => "Bio-estimulador",
            Self::LipsFilling => "Preenchimento Labial",
            Self::FacialFilling => "Preenchimento Facial",
            Self::Skinbooster => "Skinbooster",
            Self::Microagulhamento => "Microagulhamento",
            Self::PdoLiso => "Fio de PDO Liso",
            Self::PdoFarpado => "Fio de PDO Farpado",
            Self::Peel => "Peeling",
            Self::Laser => "Laser / Energia",
            Self::Melasma => "Melasma",
            Self::LipoEnzimatica => "Lipo Enzimática",
            Self::Other => "Outro",
        }
    }

    /// The value stored in `procedures.category`.
    pub fn value(self) -> &'static str {
        match self {
            Self::BotulinumToxin => "toxina_botulinica",
            Self::BioStimulator => "bio_stimulator",
            Self::LipsFilling => "lips_filling",
            Self::FacialFilling => "facial_filling",
            Self::Skinbooster => "skinbooster",
            Self::Microagulhamento => "microagulhamento",
            Self::PdoLiso => "pdo_liso",
            Self::PdoFarpado => "pdo_farpado",
            Self::Peel => "peel",
            Self::Laser => "laser",
            Self::Melasma => "melasma",
            Self::LipoEnzimatica => "lipo_enzimatica",
            Self::Other => "other",
        }
    }

    /// How long the result usually lasts, which sets when the patient is due
    /// back. `Other` has no default.
    pub fn lifespan_months(self) -> Option<u8> {
        match self {
            Self::BotulinumToxin => Some(4),
            Self::BioStimulator | Self::FacialFilling | Self::PdoLiso => Some(12),
            Self::LipsFilling | Self::Skinbooster | Self::LipoEnzimatica => Some(6),
            Self::Microagulhamento | Self::Laser | Self::Melasma => Some(3),
            Self::PdoFarpado => Some(18),
            Self::Peel => Some(1),
            Self::Other => None,
        }
    }
}

/// How the money for a procedure arrived. Display-only.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub enum PaymentMethod {
    #[serde(rename = "pix")]
    Pix,
    #[serde(rename = "cartao")]
    Card,
    #[serde(rename = "parcelado")]
    Installments,
}

impl PaymentMethod {
    pub const ALL: [Self; 3] = [Self::Pix, Self::Card, Self::Installments];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pix => "Pix",
            Self::Card => "Cartão",
            Self::Installments => "Parcelado",
        }
    }
}

#[factory(Procedure)]
pub struct ProcedureFactory;

impl ProcedureFactory {
    /// Unpriced and unpaid, so nothing built here feeds the dashboard's money
    /// figures by accident.
    fn definition(fake: &mut Faker) -> impl IntoCreate<Procedure> {
        let category = *fake.pick(&ProcedureCategory::ALL);

        create!(Procedure {
            patient: Patient::factory(),
            title: category.label(),
            category: category,
            procedure_date: fake.past_date(730.days()),
        })
    }

    pub fn paid(self, cents: i32, method: PaymentMethod) -> Self {
        self.state(move |procedure, _| procedure.price(cents).payment_method(method).paid_at(laravel::now()))
    }
}
