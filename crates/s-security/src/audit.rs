//! Bounded audit log. Records security-relevant events only: permission/source changes, history clears,
//! retention changes and the *first* access failure of a source per session. Metrics are never audited.
use s_persistence::Db;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

pub const KEEP: u32 = 500;

#[derive(Clone)]
pub struct Audit {
    db: Option<Arc<Db>>,
    seen: Arc<Mutex<HashSet<String>>>,
}

impl Audit {
    pub fn new(db: Option<Arc<Db>>) -> Self {
        Self {
            db,
            seen: Arc::new(Mutex::new(HashSet::new())),
        }
    }
    /// `detail` must already be redacted (no paths, no user content).
    pub fn record(&self, kind: &str, subject: &str, detail: &str) {
        if let Some(db) = &self.db {
            let _ = db.audit_append(kind, subject, &crate::redact::redact(detail), KEEP);
        }
    }
    /// Record an access failure once per (subject, reason) per session.
    pub fn access_failure_once(&self, subject: &str, reason: &str) {
        let key = format!("{subject}|{reason}");
        let first = self.seen.lock().map(|mut s| s.insert(key)).unwrap_or(false);
        if first {
            self.record("access_failure", subject, reason);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_failures_are_deduplicated() {
        let db = Arc::new(Db::open_in_memory("t").unwrap());
        let a = Audit::new(Some(db.clone()));
        for _ in 0..5 {
            a.access_failure_once("docker", "sys.reason.permissionDenied");
        }
        a.access_failure_once("docker", "sys.reason.timeout");
        a.record("permission", "processes", "enabled -> disabled");
        let rows = db.audit_list(10).unwrap();
        assert_eq!(rows.len(), 3);
    }
}
