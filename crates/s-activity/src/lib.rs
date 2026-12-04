//! s-activity — layer 5. Timeline & Focus Intelligence (Phase 10, ADR-0020): S's own observed activity, the native
//! Focus engine, explainable summaries and day plans. No keystrokes, screenshots, window titles, documents, URLs,
//! clipboard or AI conversation content are ever read; the foreground-app observer is opt-in and records an
//! application id only.
pub mod apps;
pub mod clock;
pub mod engine;
pub mod focus;
pub mod hub;
pub mod insights;
pub mod interval;
pub mod model;
pub mod query;

pub use engine::{ActError, Activity};

#[cfg(test)]
mod tests;
