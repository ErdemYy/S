//! s-research — layer 4 (MODULE_CATALOG §1), Phase 25, ADR-0037, docs/WEB_INTELLIGENCE_ARCHITECTURE.md.
//!
//! S Web Intelligence: research plans with fixed budgets and an approval bound to the plan's hash, typed provider
//! adapters (web search, scholarly metadata, GitHub), an SSRF-safe fetcher that pins the connection to the address it
//! validated, bounded extraction, a source and evidence registry with explainable observations, citation checks,
//! deterministic and model-written reports, exports, collections. Model requests go through the Assistant's
//! single-request API in the shell; this crate only prepares and checks them. Nothing runs until a user-approved
//! plan runs; no crawler, scheduler, monitor or model of its own.
pub mod contracts;
pub mod cred;
pub mod engine;
pub mod extract;
pub mod limits;
pub mod model;
pub mod net;
pub mod plan;
pub mod prompt;
pub mod providers;
pub mod quality;
pub mod report;
pub mod urls;

#[cfg(test)]
mod tests;

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
