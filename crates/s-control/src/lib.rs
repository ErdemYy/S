//! S Windows Control Engine (Phase 14, ADR-0024). See `docs/WINDOWS_CONTROL_CAPABILITIES.md` for the API research:
//! every control uses a documented Windows API with normal user rights, or S only opens the matching Windows
//! Settings page. Layers:
//! - `model`: capability registry contract and observed state;
//! - `action`: typed actions, validation, backend risk classification, origin rules;
//! - `engine`: dispatcher, plans, single-use approvals, stale-target refusal, display revert, power countdown;
//! - `os`: the adapter seams (`Os` here, `Host` provided by the shell);
//! - `win`: the real Windows adapters; `synth`: test-mode adapter (real reads, simulated changes).
pub mod action;
pub mod engine;
pub mod error;
pub mod files;
pub mod model;
pub mod os;
pub mod profiles;
pub mod registry;
pub mod store;
pub mod synth;

#[cfg(windows)]
pub mod win;

#[cfg(test)]
mod tests;

pub use action::*;
pub use engine::*;
pub use model::*;
