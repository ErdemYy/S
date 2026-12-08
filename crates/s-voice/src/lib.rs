//! S Voice Intelligence (Phase 16, ADR-0026).
//!
//! Boundaries:
//! - the microphone opens only from an explicit user action (Push-to-Talk, a button, an enabled wake word);
//! - raw audio lives in memory only and is dropped when a session ends — never SQLite, logs, audit or crash data;
//! - the voice engine never acts: a final transcript is handed to the existing Assistant as text, and every action
//!   still goes through the Assistant's capability and approval paths;
//! - a spoken "yes" never approves anything (`policy::spoken_approval_allowed` is always false);
//! - models and the inference runtime are never bundled and never downloaded without a separate approval.
pub mod catalog;
pub mod install;
pub mod model;
pub mod names;
pub mod pcm;
pub mod policy;
pub mod service;
pub mod session;
pub mod sherpa;
pub mod source;
pub mod wav;
pub mod worker;

#[cfg(windows)]
pub mod win;

#[cfg(test)]
mod cloud_tests;
#[cfg(test)]
mod tests;
