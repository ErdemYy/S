//! s-knowledge — layer 4 (MODULE_CATALOG). Phase 08 Knowledge engine (ADR-0018): user-granted content sources,
//! bounded discovery, verified reads, text extraction (complex formats in the isolated `s-knowledge-parse` helper),
//! a local SQLite FTS5 keyword index (Turkish-aware folding), notes, tags, stated links, project knowledge and a
//! bounded graph. Keyword search only — nothing here is semantic or AI-based, and nothing is sent anywhere.
pub mod discover;
pub mod engine;
pub mod fold;
pub mod fsx;
pub mod graph;
pub mod helper;
pub mod links;
pub mod model;
pub mod rules;

pub use engine::{Engine, EngineError};

#[cfg(test)]
mod tests;
