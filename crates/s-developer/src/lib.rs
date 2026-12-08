//! s-developer — layer 5 (MODULE_CATALOG §1), Phase 22, ADR-0033, docs/DEVELOPER_HUB_ARCHITECTURE.md.
//! Constructing the engine starts no thread, process or scan. Project files are read as data and only inside projects
//! the user registered; nothing found in a project runs before the user approved exactly that program and argument
//! list. No function takes a command line.
pub mod docker;
pub mod engine;
pub mod env;
pub mod exec;
pub mod gitc;
pub mod github;
pub mod graph;
pub mod ports;
pub mod results;
pub mod runs;
pub mod shells;
pub mod tools;

use s_core::{ErrorCode, SError};

pub(crate) fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}
pub(crate) fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
/// The state of things does not allow the request (not a wrong input).
pub(crate) fn refuse(key: &str) -> SError {
    SError::new(ErrorCode::Unavailable, key)
}
/// Text from files and programs: visible characters only, one line, bounded.
pub(crate) fn line(s: &str, max: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}
pub(crate) fn sha(parts: &[&[u8]]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
