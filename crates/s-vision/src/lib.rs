//! s-vision — layer 4 (MODULE_CATALOG §1), Phase 23, ADR-0034/0035, docs/VISION_ARCHITECTURE.md.
//!
//! Holds at most **one** image, in memory. The shell captures a single frame through Windows Control (`s-control`) or
//! reads a file the user picked, and hands the pixels over; this crate never captures the screen and never connects to
//! a network. What leaves S is always a newly rendered image: redactions are painted into its pixels, metadata does
//! not exist. Constructing the engine starts no thread and loads no recogniser.
pub mod contract;
pub mod decode;
pub mod engine;
pub mod helper;
pub mod hints;
pub mod history;
pub mod img;
pub mod model;
pub mod ocr;
pub mod prompt;
pub mod region;
#[cfg(windows)]
mod win;

#[cfg(test)]
mod tests;

use s_core::{ErrorCode, SError};

pub(crate) fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}
pub(crate) fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn refuse(key: &str) -> SError {
    SError::new(ErrorCode::Unavailable, key)
}
pub fn sha(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
