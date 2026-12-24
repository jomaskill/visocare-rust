use rmcp::ErrorData;
use rmcp::model::ErrorCode;
use serde_json::json;

/// Why a tool gave no result.
pub enum ToolError {
    /// The call broke a rule. The code goes to the call log and the message to
    /// Claude; neither may hold patient data.
    Refused {
        code: &'static str,
        message: &'static str,
    },
    Failed(laravel::Error),
}

impl ToolError {
    pub fn refused(code: &'static str, message: &'static str) -> Self {
        Self::Refused { code, message }
    }

    pub fn key_used() -> Self {
        Self::refused(
            "request_key_used",
            "This request_key was already used for something else. Send a new one.",
        )
    }
}

impl From<laravel::Error> for ToolError {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error)
    }
}

impl From<ToolError> for ErrorData {
    fn from(error: ToolError) -> Self {
        match error {
            ToolError::Refused { code, message } => Self::invalid_params(message, Some(json!({ "code": code }))),
            ToolError::Failed(error) => {
                tracing::error!("an MCP tool failed: {error}");

                unexpected_failure()
            }
        }
    }
}

pub fn unexpected_failure() -> ErrorData {
    ErrorData::internal_error("The tool failed unexpectedly.", None)
}

/// The code a refusal was given above, or `None` for an error `rmcp` raised.
pub fn refusal_code(error: &ErrorData) -> Option<&str> {
    if error.code != ErrorCode::INVALID_PARAMS {
        return None;
    }

    error.data.as_ref()?.get("code")?.as_str()
}
