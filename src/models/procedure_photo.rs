use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Procedure;

/// A photo taken at a procedure, kept in object storage.
#[model]
pub struct ProcedurePhoto {
    pub id: i64,
    pub procedure_id: i64,
    pub storage_path: String,
    pub storage_url: String,
    pub label: PhotoLabel,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub procedure: BelongsTo<Procedure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
pub enum PhotoLabel {
    #[serde(rename = "antes")]
    Before,
    #[serde(rename = "depois")]
    After,
    #[serde(rename = "marcacao")]
    Marking,
    #[serde(rename = "retorno_15d")]
    FollowUp15Days,
}

impl PhotoLabel {
    pub const ALL: [Self; 4] = [Self::Before, Self::After, Self::Marking, Self::FollowUp15Days];

    pub fn value(self) -> &'static str {
        match self {
            Self::Before => "antes",
            Self::After => "depois",
            Self::Marking => "marcacao",
            Self::FollowUp15Days => "retorno_15d",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Before => "Antes",
            Self::After => "Depois",
            Self::Marking => "Marcação",
            Self::FollowUp15Days => "Retorno 15 dias",
        }
    }
}

#[factory(ProcedurePhoto)]
pub struct ProcedurePhotoFactory;

impl ProcedurePhotoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProcedurePhoto> {
        let path = format!("user_test/patients/test/procedures/{}.jpg", fake.slug());

        create!(ProcedurePhoto {
            procedure: Procedure::factory(),
            storage_url: format!("https://pub-example.r2.dev/{path}"),
            storage_path: path,
            label: *fake.pick(&PhotoLabel::ALL),
        })
    }
}
