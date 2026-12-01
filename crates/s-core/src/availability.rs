//! ADR-0007: a value that cannot be read is never shown as 0 — it is Unknown / Unavailable / PermissionRequired.
use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Availability<T> {
    Available { value: T },
    Unknown { reason: String },
    Unavailable { reason: String },
    PermissionRequired { permission: String },
}

impl<T> Availability<T> {
    pub fn available(value: T) -> Self {
        Self::Available { value }
    }
    pub fn unavailable(reason: &str) -> Self {
        Self::Unavailable {
            reason: reason.to_owned(),
        }
    }
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available { .. })
    }
}
