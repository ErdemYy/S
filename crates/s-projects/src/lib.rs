//! s-projects — layer 4 (MODULE_CATALOG §1, Phase 04). Depends on s-core, s-persistence, s-security, s-system.
//! - `detect`: technologies from manifests / file signatures (data only, nothing executed).
//! - `scan`: bounded discovery below user-granted roots (no reparse points, excluded folders, limits, cancel).
//! - `git`: read-only Git facts (`.git` files + fixed-argument `git status` / `git log -1`).
//! - `runtime`: evidence-based links to running processes, ports and containers (Phase 03 sampler caches).
//! - `engine`: records, scan jobs and caches; the IPC shell only validates and forwards.
//!
//! Project folders are never written to.
pub mod detect;
pub mod engine;
pub mod git;
pub mod model;
pub mod runtime;
pub mod scan;
