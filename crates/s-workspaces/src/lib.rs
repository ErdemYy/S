//! S Workspaces engine (MODULE_CATALOG layer 5, Phase 05).
//! - `model`: records, plans, progress, snapshots (IPC types).
//! - `spec`: input / stored-spec validation and room templates (suggestions only).
//! - `registry`: application registry (known apps + vetted user-selected executables) and window tokens.
//! - `engine`: CRUD, inventory, confirmed activation / restore (launch → wait → arrange), snapshots, history.
//!
//! Never closes, kills, minimises or focuses anything; never reads window titles or content.
pub mod engine;
pub mod launcher;
pub mod model;
pub mod registry;
pub mod spec;

#[cfg(test)]
mod tests;
