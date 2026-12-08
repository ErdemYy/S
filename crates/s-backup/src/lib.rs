//! s-backup — layer 4 (ADR-0030). Backs up and restores S's own data. It never reads other files of the user, never
//! opens Windows Credential Manager, never uses the network and never runs anything from an archive.
pub mod archive;
pub mod crypto;
mod engine;
pub mod model;
mod store;
pub mod win;

pub use engine::{BootOutcome, Engine, Fail, Host, boot, next_due};

#[cfg(test)]
mod tests;
