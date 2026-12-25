use std::sync::atomic::Ordering;

use laravel::db::{self, AfterCommitError};
use sha2::{Digest, Sha256};

use super::error::ToolError;
use super::{Entry, Record, Subject, VisoCare};
use crate::models::{McpCall, McpCallStatus};

const SHORTEST_KEY: usize = 16;

/// A write Claude asked for, which happens once however often it is sent.
pub struct Write<'a> {
    server: &'a VisoCare,
    tool: &'a str,
    /// Hashed, as Claude could put a patient's name in a key. A change that
    /// comes to the same thing when repeated needs none.
    request_key: Option<String>,
    record_type: &'static str,
    /// `None` while the patient is what the write creates.
    patient_id: Option<i64>,
    earlier: Option<i64>,
}

/// The record a write left behind.
pub enum Written {
    Now(i64),
    /// An earlier call with the same key had saved it.
    Before(i64),
}

impl Written {
    pub fn id(&self) -> i64 {
        match self {
            Self::Now(id) | Self::Before(id) => *id,
        }
    }
}

impl VisoCare {
    pub(super) async fn write<'a>(
        &'a self,
        tool: &'a str,
        request_key: &str,
        record_type: &'static str,
        patient_id: Option<i64>,
    ) -> Result<Write<'a>, ToolError> {
        if request_key.trim().len() < SHORTEST_KEY {
            return Err(ToolError::refused(
                "invalid_request_key",
                "Send a random UUID as the request_key.",
            ));
        }

        let mut write = Write {
            server: self,
            tool,
            request_key: Some(hex::encode(Sha256::digest(request_key.trim()))),
            record_type,
            patient_id,
            earlier: None,
        };
        write.earlier = write.find_earlier().await?;

        if let Some(id) = patient_id {
            self.concerns(Subject::Patient(id));
        }

        Ok(write)
    }

    /// A change to the patient's own record that is safe to repeat.
    pub(super) fn change<'a>(&'a self, tool: &'a str, record_type: &'static str, patient_id: i64) -> Write<'a> {
        self.concerns(Subject::Patient(patient_id));

        Write {
            server: self,
            tool,
            request_key: None,
            record_type,
            patient_id: Some(patient_id),
            earlier: None,
        }
    }
}

impl Write<'_> {
    /// The record an earlier call with the same key saved.
    pub fn earlier(&self) -> Option<i64> {
        self.earlier
    }

    /// Saves the record and its line in the call log together, so no change
    /// goes unlogged. The unique key settles a race between two calls: the
    /// loser's record is rolled back and it answers with the winner's.
    pub async fn save(self, record: impl Future<Output = laravel::Result<i64>> + Send) -> Result<Written, ToolError> {
        if let Some(id) = self.earlier {
            return Ok(Written::Before(id));
        }

        // On the heap, as a record saved through transactions of its own would
        // otherwise overflow the worker thread's stack and abort the server.
        let record = Box::pin(record);

        let saved = db::transaction(async |_| {
            let id = record.await?;

            self.server
                .log(Entry {
                    tool: self.tool,
                    status: McpCallStatus::Ok,
                    error_code: None,
                    record: Some(Record {
                        kind: self.record_type,
                        id,
                        patient_id: self.patient_id.unwrap_or(id),
                        request_key: self.request_key.as_deref(),
                    }),
                })
                .await?;

            Ok(id)
        })
        .await;

        match saved {
            Ok(id) => {
                self.server.logged.store(true, Ordering::Relaxed);

                Ok(Written::Now(id))
            }
            // The record is saved. What failed is work queued for after it,
            // which the scheduled syncs pick up.
            Err(error) if error.is::<AfterCommitError>() => {
                self.server.logged.store(true, Ordering::Relaxed);
                tracing::error!("work that follows an MCP write failed: {error}");

                let id = self.find_earlier().await?.ok_or(error)?;

                Ok(Written::Now(id))
            }
            Err(error) if db::is_unique_violation(&error) => {
                let id = self.find_earlier().await?.ok_or(error)?;

                Ok(Written::Before(id))
            }
            Err(error) => Err(error.into()),
        }
    }

    async fn find_earlier(&self) -> Result<Option<i64>, ToolError> {
        let Some(request_key) = &self.request_key else {
            return Ok(None);
        };
        let Some(call) = McpCall::query()
            .filter(McpCall::user_id.eq(self.server.caller.user.id))
            .filter(McpCall::request_key.eq(request_key))
            .first()
            .await?
        else {
            return Ok(None);
        };

        // The record may be gone since, or belong to another tool or patient.
        let same = call.record_type.as_deref() == Some(self.record_type)
            && call.patient_id.is_some()
            && self.patient_id.is_none_or(|id| call.patient_id == Some(id));

        match call.record_id.filter(|_| same) {
            Some(id) => Ok(Some(id)),
            None => Err(ToolError::key_used()),
        }
    }
}
