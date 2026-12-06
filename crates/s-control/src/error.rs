//! The engine's typed error (kept apart so adapters and the engine do not depend on each other).
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind", content = "detail")]
#[serde(rename = "CtlError")]
pub enum CtlError {
    /// field name
    Invalid(String),
    /// i18n reason key
    Unsupported(String),
    PermissionRequired(String),
    /// the target changed or disappeared since the plan was made
    Stale,
    /// this origin may not request this action
    NotAllowed,
    /// a plan + approval is required
    NeedsApproval,
    /// token unknown, used or malformed
    Token,
    Expired,
    NotFound,
    /// i18n key of the OS failure
    Failed(String),
}

impl CtlError {
    pub fn key(&self) -> String {
        match self {
            CtlError::Invalid(f) => format!("ctl.err.invalid:{f}"),
            CtlError::Unsupported(r) | CtlError::PermissionRequired(r) | CtlError::Failed(r) => {
                r.clone()
            }
            CtlError::Stale => "ctl.err.stale".into(),
            CtlError::NotAllowed => "ctl.err.notAllowed".into(),
            CtlError::NeedsApproval => "ctl.err.needsApproval".into(),
            CtlError::Token => "ctl.err.token".into(),
            CtlError::Expired => "ctl.err.expired".into(),
            CtlError::NotFound => "ctl.err.notFound".into(),
        }
    }
}
