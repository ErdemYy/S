//! s-security — layer 2 (MODULE_CATALOG §1). Phase 03 scope only (no full framework yet):
//! - `command`: the `SafeCommand` allowlist (SECURITY_MODEL §4) — fixed program from System32, fixed typed
//!   arguments, no shell, hidden window, timeout.
//! - `policy`: which system data sources S reads, why, and whether the user can turn them off.
//! - `audit`: bounded audit log of security-relevant events (never per-sample metrics).
//! - `redact`: removes the user's profile path / name from strings before they reach IPC or logs.
//! - `scope` (Phase 04): `ScopedPath` — canonical paths inside user-granted roots; reparse-point detection.
//! - `git` (Phase 04): read-only, fixed-argument `git.exe` calls (status, last commit).
//! - `git_hub` (Phase 22): Git Center — bounded typed reads, and five plan-bound writes that cannot discard work.
//! - `launch` (Phase 04): typed project launcher (folder, terminal, IDEs, AI CLIs) — no free command lines.
//! - `apps` (Phase 05): workspace application registry boundary — known apps from fixed locations / App Paths,
//!   vetted user-selected executables pinned by fingerprint; always started without arguments.
//! - `confirm` (Phase 05): single-use, expiring confirmation tokens bound to a server-side plan.
//! - `console` (Phase 15, shared since Phase 22): Job Objects and Ctrl+C delivery for processes S itself started.
pub mod apps;
pub mod audit;
pub mod command;
pub mod confirm;
pub mod console;
pub mod git;
pub mod git_hub;
pub mod launch;
pub mod policy;
pub mod redact;
pub mod scope;
