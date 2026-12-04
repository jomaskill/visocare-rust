use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{ProcedureCategory, User};

/// A professional's own answer to "when is the patient due back" for one
/// procedure category. Categories without a row use the built-in lifespan.
#[model]
pub struct UserReturnInterval {
    pub id: i64,
    pub user_id: i64,
    pub category: ProcedureCategory,
    /// Off means the category never projects a return.
    #[default]
    pub tracked: bool,
    pub amount: Option<i16>,
    #[default]
    pub unit: ReturnIntervalUnit,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ReturnIntervalUnit {
    #[default]
    Months,
    Weeks,
}

impl ReturnIntervalUnit {
    pub fn label(self) -> &'static str {
        match self {
            Self::Months => "meses",
            Self::Weeks => "semanas",
        }
    }

    pub fn max_amount(self) -> i16 {
        match self {
            Self::Months => 36,
            Self::Weeks => 52,
        }
    }
}

#[factory(UserReturnInterval)]
pub struct UserReturnIntervalFactory;

impl UserReturnIntervalFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<UserReturnInterval> {
        create!(UserReturnInterval {
            user: User::factory(),
            category: ProcedureCategory::BotulinumToxin,
            tracked: true,
            amount: 2,
            unit: ReturnIntervalUnit::Months,
        })
    }

    pub fn off(self) -> Self {
        self.state(|interval, _| interval.tracked(false))
    }

    pub fn weeks(self, amount: i16) -> Self {
        self.state(move |interval, _| interval.unit(ReturnIntervalUnit::Weeks).amount(amount))
    }
}
