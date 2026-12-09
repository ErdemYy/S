//! s-assistant — layer 5. S Assistant & Personal Intelligence (Phase 11, ADR-0021).
//!
//! - **Local Intelligence** (default): deterministic TR/EN intents over S's own engines; no model, never presented
//!   as one; unknown requests are not guessed.
//! - **Model providers** (optional): Ollama on loopback; OpenAI, Anthropic, Gemini and an explicitly configured
//!   OpenAI-compatible endpoint over HTTPS. Capability-based adapters; keys only in Windows Credential Manager.
//! - **Tools**: a closed, typed registry; reads go through the shell's `Host` (each engine's existing boundary);
//!   actions only through single-use, parameter-bound, expiring approvals the user gives.
//! - No filesystem, shell, SQL or general HTTP access of its own.
pub mod context;
pub mod cred;
pub mod engine;
pub mod host;
pub mod intent;
pub mod model;
pub mod net;
pub mod privacy;
pub mod provider;
pub mod tools;
pub mod transcribe;
pub mod visual;

pub use engine::{Assistant, AsstError};

#[cfg(test)]
mod tests;
