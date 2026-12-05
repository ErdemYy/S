//! S Unified System Atlas (Phase 12, ADR-0022). A thin layer over S's engines: the shell implements
//! [`AtlasSource`] with the engines' existing readers (no new collectors), this crate turns one snapshot into a
//! canonical graph (stable ids, merged duplicates, evidence / confidence, staleness) and answers bounded queries.
//! It owns no filesystem, process, network or database access.
pub mod graph;
pub mod ids;
pub mod model;
pub mod query;

#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use graph::{Builder, EdgeIn, Graph, NodeIn};
pub use model::*;
pub use query::QueryError;

/// Fills a builder from S's engines. Must only report what S has (read, cached, recorded) — never sample,
/// scan, or contact anything because the Atlas asked.
pub trait AtlasSource: Send + Sync {
    fn collect(&self, b: &mut Builder);
    /// how old an observed runtime fact may be before it is shown as stale (ms)
    fn fresh_ms(&self) -> f64 {
        30_000.0
    }
}

/// How long one graph snapshot answers queries before it is rebuilt.
const CACHE: Duration = Duration::from_millis(1500);

pub struct Atlas {
    source: Arc<dyn AtlasSource>,
    clock: fn() -> f64,
    cache: Mutex<Option<(Instant, Arc<Graph>)>>,
}

fn wall_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

impl Atlas {
    pub fn new(source: Arc<dyn AtlasSource>) -> Self {
        Self::with_clock(source, wall_ms)
    }
    pub fn with_clock(source: Arc<dyn AtlasSource>, clock: fn() -> f64) -> Self {
        Atlas {
            source,
            clock,
            cache: Mutex::new(None),
        }
    }

    /// A fresh snapshot (or the cached one if it is younger than the cache window).
    pub fn snapshot(&self) -> Arc<Graph> {
        let mut c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, g)) = c.as_ref()
            && at.elapsed() < CACHE
        {
            return g.clone();
        }
        let t0 = Instant::now();
        let mut b = Builder::new();
        self.source.collect(&mut b);
        let mut g = b.finish((self.clock)(), self.source.fresh_ms());
        g.build_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let g = Arc::new(g);
        *c = Some((Instant::now(), g.clone()));
        g
    }

    /// Drop the cached snapshot (a permission was revoked, a project removed, …).
    pub fn invalidate(&self) {
        *self.cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn view(&self, q: &Query) -> Result<View, QueryError> {
        query::validate(q)?;
        query::view(&self.snapshot(), q)
    }

    pub fn node(&self, id: &str) -> Result<NodeDetail, QueryError> {
        if !ids::valid(id) {
            return Err(QueryError::Invalid("id"));
        }
        query::detail(&self.snapshot(), id)
    }
}
