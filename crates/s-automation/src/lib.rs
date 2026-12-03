//! S Automation engine (Phase 09, MODULE_CATALOG layer 5). Typed, versioned workflow definitions (finite DAGs)
//! with a closed node catalog, Kleene condition evaluation over cached facts, an allowlisted action set, backend
//! validation, read-only dry-run, approvals bound to run + node + version + parameters, a single coordinator with
//! bounded queue, time triggers and a low-frequency watcher, cancellable runs with timeouts and bounded history.
//! There is no script engine and no free command, path, URL or SQL anywhere in the model.
//!
//! The rest of S is reached only through the `host` traits (dependency inversion): the IPC shell implements them
//! with the real engines and their existing security boundaries.
pub mod catalog;
pub mod cond;
pub mod dry;
pub mod engine;
pub mod host;
pub mod model;
pub mod sched;
pub mod templates;
pub mod validate;

#[cfg(test)]
mod tests;

pub use engine::{Engine, EngineError, TokenError};
