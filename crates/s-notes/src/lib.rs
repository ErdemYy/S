//! S Note Studio engine (Phase 27, ADR-0039, docs/NOTE_STUDIO_ARCHITECTURE.md).
pub mod ai;
pub mod contracts;
pub mod diff;
pub mod engine;
pub mod files;
pub mod md;
pub mod model;
pub mod templates;
#[cfg(test)]
mod tests;

pub use engine::Notes;
