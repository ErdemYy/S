//! s-terminal — layer 3 (MODULE_CATALOG §1), Phase 22, ADR-0032, docs/TERMINAL_SECURITY_MODEL.md.
//! - `spawn`: start one resolved executable with an argument *list* inside a Job Object, on a pseudoconsole or on
//!   pipes. Never a shell string; `.cmd` / `.bat` files are refused (their argument parsing cannot be quoted safely).
//! - `session`: interactive terminal sessions. Output is bounded in memory and never written anywhere else. Input is
//!   accepted only with the lease of the surface that is attached to the session right now.
//!
//! This crate knows nothing about the Assistant, automations, remote access or projects. Its input function is reached
//! only by the shell's `terminal_write` command, which is granted to the terminal window alone.
pub mod session;
#[cfg(windows)]
pub mod spawn;
pub use session::*;
