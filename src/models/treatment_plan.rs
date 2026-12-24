use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Patient, TreatmentPlanAnswer, User};
use crate::support::money::brl;

/// An orçamento visual: the treatments proposed to a patient, marked on a
/// photo of their face, with the price they add up to.
#[model]
pub struct TreatmentPlan {
    pub id: i64,
    pub patient_id: i64,
    pub user_id: i64,
    pub title: String,
    pub background_image_path: Option<String>,
    #[default]
    pub markers: serde_json::Value,
    /// In cents.
    #[default]
    pub total_price: i32,
    #[default]
    pub status: TreatmentPlanStatus,
    pub public_token: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub patient: BelongsTo<Patient>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_one]
    pub answer: HasOne<Option<TreatmentPlanAnswer>>,
}

impl TreatmentPlan {
    pub fn for_user(user: &User) -> Condition {
        TreatmentPlan::user_id.eq(user.id)
    }

    /// The patient's name or the plan's title containing the term.
    pub fn matching(term: &str) -> Condition {
        TreatmentPlan::patient.exists_where(Patient::name_like(term)) | TreatmentPlan::title.contains(term)
    }

    pub fn is_owned_by(&self, user: &User) -> bool {
        self.user_id == user.id
    }

    /// `R$ 1.234,56`.
    pub fn formatted_total(&self) -> String {
        brl(self.total_price)
    }
}

/// Where the plan stands with the patient. The list only offers the next
/// step from each state, but any state may be set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TreatmentPlanStatus {
    #[default]
    Draft,
    Sent,
    Approved,
    Rejected,
    Archived,
}

impl TreatmentPlanStatus {
    pub const ALL: [Self; 5] = [Self::Draft, Self::Sent, Self::Approved, Self::Rejected, Self::Archived];

    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Rascunho",
            Self::Sent => "Enviado",
            Self::Approved => "Aprovado",
            Self::Rejected => "Rejeitado",
            Self::Archived => "Arquivado",
        }
    }

    /// Copied links work before the professional marks the plan as sent.
    pub fn can_be_accepted(self) -> bool {
        matches!(self, Self::Draft | Self::Sent)
    }
}

#[factory(TreatmentPlan)]
pub struct TreatmentPlanFactory;

impl TreatmentPlanFactory {
    /// Pass `.recycle(&user)` so the plan and its patient share a professional.
    fn definition(fake: &mut Faker) -> impl IntoCreate<TreatmentPlan> {
        create!(TreatmentPlan {
            patient: Patient::factory(),
            user: User::factory(),
            title: format!("Plano {}", fake.word()),
        })
    }
}
