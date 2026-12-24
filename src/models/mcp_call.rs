use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{McpToken, Patient, User};

/// One tool call Claude made on a professional's behalf.
///
/// Says which tool ran and how it ended, never what was asked or answered.
#[model]
pub struct McpCall {
    pub id: i64,
    pub user_id: Option<i64>,
    pub mcp_token_id: Option<i64>,
    pub tool: String,
    pub status: McpCallStatus,
    /// A fixed code, never a message: a message could hold patient data.
    pub error_code: Option<String>,
    pub patient_id: Option<i64>,
    pub patient_count: Option<i32>,
    pub record_type: Option<String>,
    pub record_id: Option<i64>,
    pub request_key: Option<String>,
    pub duration_ms: Option<i32>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub created_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub mcp_token: BelongsTo<Option<McpToken>>,
    #[belongs_to]
    pub patient: BelongsTo<Option<Patient>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum McpCallStatus {
    Ok,
    Refused,
    Failed,
}

#[factory(McpCall)]
pub struct McpCallFactory;

impl McpCallFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<McpCall> {
        create!(McpCall {
            user: User::factory(),
            tool: "whoami",
            status: McpCallStatus::Ok,
        })
    }
}
