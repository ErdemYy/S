//! S Session Studio engine (Phase 26, ADR-0038, docs/SESSION_ARCHITECTURE.md).
//!
//! A session is a *list of references* to things S already knows (an app of the registry, a run profile, a research, a
//! note) plus the few values only a session has (window places, chosen browser addresses, notes). It grants nothing:
//! every reference is resolved and checked again by the engine that owns it, when a restore is planned and when it
//! runs. Nothing here reads the screen, process memory, clipboard, shell history or terminal output.
pub mod compare;
pub mod contracts;
pub mod engine;
pub mod model;
#[cfg(test)]
mod tests;

pub fn now_ms() -> i64 {
    s_persistence::now_ms()
}
