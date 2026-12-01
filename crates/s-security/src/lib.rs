//! s-security — layer 2 (MODULE_CATALOG §1). Phase 03 scope only (no full framework yet):
//! - `command`: the `SafeCommand` allowlist (SECURITY_MODEL §4) — fixed program from System32, fixed typed
//!   arguments, no shell, hidden window, timeout.
//! - `policy`: which system data sources S reads, why, and whether the user can turn them off.
//! - `audit`: bounded audit log of security-relevant events (never per-sample metrics).
//! - `redact`: removes the user's profile path / name from strings before they reach IPC or logs.
pub mod audit;
pub mod command;
pub mod policy;
pub mod redact;

