//! Shared types of the persistence layer (kept apart so `lib` and `migrations` do not import each other).
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, thiserror::Error)]
pub enum PersistError {
    #[error("database could not be opened: {0}")]
    Open(String),
    #[error("database schema {found} is newer than this build supports ({supported})")]
    NewerSchema { found: i64, supported: i64 },
    #[error("migration to v{version} failed: {msg}")]
    Migration { version: i64, msg: String },
    #[error("backup before migration failed: {0}")]
    Backup(String),
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

/// How the database came up (shown in Settings › Privacy › Local data and in the phase report).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenReport {
    pub created: bool,
    pub from_version: i64,
    pub to_version: i64,
    pub backup: Option<PathBuf>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
