//! S AI Integration engine (MODULE_CATALOG layer 4; ADR-0017).
//!
//! What S does with AI tools in Phase 07: detect installations (file existence), show what each provider
//! officially supports, let the user install/remove S's own hook entries (preview → confirmation → reversible),
//! accept metadata-only events through a local, user-only, accept-only bridge, and keep a bounded history.
//! What S never does: run prompts or tasks, answer approvals, bypass permissions, read transcripts, history,
//! accounts, credentials or quotas, scan session files, download models or start inference.
pub mod bridge;
pub mod detect;
pub mod engine;
pub mod hooks;
pub mod model;
pub mod ollama;
pub mod pipe;
pub mod wire;

pub use engine::{AiError, Engine, Reject};
