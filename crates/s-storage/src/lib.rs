//! S Storage Intelligence (Phase 06, MODULE_CATALOG layer 4; depends on core, persistence, security).
//! - scans only user-granted roots (folder dialog, an explicitly chosen local drive, or a registered project), on
//!   user request, one at a time, cancellable, metadata only (`fsx`);
//! - bounded in-memory tree and paginated queries (`tree`), developer-aware classification (`classify`);
//! - cleanup: candidates with reasons and risk, server-side verified plans, single-use confirmation and a
//!   **dry-run** execution that never moves or deletes anything (`cleanup`);
//! - bounded history in S's own database (`engine`).
pub mod classify;
pub mod cleanup;
pub mod engine;
pub mod fsx;
pub mod model;
pub mod scan;
pub mod tree;

#[cfg(test)]
mod tests;
