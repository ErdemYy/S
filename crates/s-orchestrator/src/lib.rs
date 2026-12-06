//! S AI Task Orchestration engine (MODULE_CATALOG layer 5; ADR-0025).
//!
//! - `model`: tasks, agents, teams, results, limits, privacy (typed, validated);
//! - `provider`: capability matrix, vetted executables (never PATH / shell wrappers), typed argv, prompt wrapper;
//! - `events`: Claude Code stream-json / Codex JSONL → normalised events, sanitised and bounded;
//! - `dag`: finite dependency graph (cycles, depth, plan size, readiness);
//! - `proc`: S's own task processes (hidden console, Job Object, graceful Ctrl+C);
//! - `engine`: registry, plan-bound single-use approvals, queue, runner, cancellation, results, worktrees.
//!
//! What it never does: run a shell, pass a permission-bypass flag, answer a provider's permission prompt, read a
//! provider's credentials / transcripts / session files, merge, push, reset, stash or delete branches, start a task
//! the user did not approve (including tasks proposed by a model or found in agent output).
pub mod dag;
pub mod engine;
pub mod events;
pub mod model;
pub mod proc;
pub mod provider;

pub use engine::{Engine, Host, OrchError, ProjectRepo};
pub use model::*;

#[cfg(test)]
mod tests;
