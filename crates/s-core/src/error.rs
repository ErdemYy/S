//! IPC error envelope (IPC_CONTRACTS §3). Every command returns `Result<T, SError>`.
use serde::Serialize;
use specta::Type;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    InvalidInput,
    OutOfScope,
    PermissionRequired,
    ConfirmationInvalid,
    NotFound,
    Unavailable,
    Cancelled,
    Timeout,
    Internal,
    Forbidden,
}

/// Error returned over IPC. `details` is always redacted (no paths, no secrets, no user content).
#[derive(Debug, Clone, Serialize, Type, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{code:?}: {message_key}")]
pub struct SError {
    pub code: ErrorCode,
    /// i18n key, e.g. `errors.input.too_long`
    pub message_key: String,
    pub details: BTreeMap<String, String>,
    pub retryable: bool,
}

impl SError {
    pub fn new(code: ErrorCode, message_key: &str) -> Self {
        Self {
            code,
            message_key: message_key.to_owned(),
            details: BTreeMap::new(),
            retryable: false,
        }
    }
    pub fn invalid(message_key: &str, field: &str) -> Self {
        Self::new(ErrorCode::InvalidInput, message_key).with("field", field)
    }
    pub fn unavailable(message_key: &str) -> Self {
        Self::new(ErrorCode::Unavailable, message_key)
    }
    pub fn internal(message_key: &str) -> Self {
        let mut e = Self::new(ErrorCode::Internal, message_key);
        e.retryable = true;
        e
    }
    pub fn with(mut self, k: &str, v: &str) -> Self {
        self.details.insert(k.to_owned(), v.to_owned());
        self
    }
}
