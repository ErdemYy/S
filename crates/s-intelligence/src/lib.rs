//! S Personal Intelligence (Phase 18, ADR-0028). See the crate description and `docs/PERSONAL_INTELLIGENCE.md`.
pub mod derive;
pub mod engine;
pub mod guard;
pub mod model;
pub mod source;
pub mod unified;

pub use engine::{ErrKind, IntError, Intel, MemFilter};

#[cfg(test)]
mod tests;
