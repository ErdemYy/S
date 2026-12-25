//! s-persistence — layer 1. SQLite access for S. Every query is parameterised; there is no API that accepts
//! SQL text from a caller. Migrations are forward-only, transactional and preceded by a backup of an existing
//! database. Nothing here ever deletes or resets user data automatically: a database that cannot be opened or
//! migrated is left untouched on disk and the caller runs without persistence (reported as Unavailable).
pub mod activity;
pub mod ai;
pub mod assistant;
pub mod automation;
pub mod backup;
mod error;
pub mod intel;
pub mod knowledge;
mod migrations;
pub mod notes;
pub mod orchestrator;
pub mod projects;
pub mod research;
pub mod sessions;
pub mod storage;
pub mod workspaces;

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
use std::sync::Mutex;

pub use error::{OpenReport, PersistError, now_ms};
pub use migrations::LATEST_VERSION;

#[derive(Debug, Clone, PartialEq)]
pub struct WindowGeom {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
    pub monitor: Option<String>,
    pub scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    User,
    Demo,
}
impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Demo => "demo",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "user" => Some(Scope::User),
            "demo" => Some(Scope::Demo),
            _ => None,
        }
    }
}

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// Open (or create) the database at `path` and bring it to the latest schema.
    pub fn open(path: &Path, app_version: &str) -> Result<(Self, OpenReport), PersistError> {
        let existed = path.exists();
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )
        .map_err(|e| PersistError::Open(e.to_string()))?;
        // a file that is not a database fails here (SQLITE_NOTADB) and is left as it is
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| PersistError::Open(e.to_string()))?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_millis(2000))?;
        let report = migrations::migrate(&conn, path, existed, app_version)?;
        Ok((
            Self {
                conn: Mutex::new(conn),
            },
            report,
        ))
    }

    /// In-memory database (tests and fallback diagnostics).
    pub fn open_in_memory(app_version: &str) -> Result<Self, PersistError> {
        let conn = Connection::open_in_memory()?;
        migrations::migrate(&conn, Path::new(":memory:"), false, app_version)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        // a poisoned lock only means another thread panicked mid-call; the connection itself is still valid
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn schema_version(&self) -> Result<i64, PersistError> {
        Ok(self
            .c()
            .query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    // ── app_meta ──
    pub fn meta_get(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM app_meta WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn meta_set(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO app_meta (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now_ms()],
        )?;
        Ok(())
    }

    // ── preferences (single validated document) ──
    pub fn prefs_get(&self) -> Result<Option<(i64, String)>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT schema_version, document FROM preferences WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }
    pub fn prefs_put(&self, schema_version: i64, document: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO preferences (id, schema_version, document, updated_at) VALUES (1, ?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET schema_version = excluded.schema_version, document = excluded.document, updated_at = excluded.updated_at",
            params![schema_version, document, now_ms()],
        )?;
        Ok(())
    }
    pub fn prefs_delete(&self) -> Result<(), PersistError> {
        self.c()
            .execute("DELETE FROM preferences WHERE id = 1", [])?;
        Ok(())
    }

    // ── window_state ──
    pub fn window_get(&self, label: &str) -> Result<Option<WindowGeom>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT x, y, width, height, maximized, monitor, scale FROM window_state WHERE label = ?1",
                params![label],
                |r| {
                    Ok(WindowGeom {
                        x: r.get(0)?,
                        y: r.get(1)?,
                        width: r.get(2)?,
                        height: r.get(3)?,
                        maximized: r.get::<_, i64>(4)? != 0,
                        monitor: r.get(5)?,
                        scale: r.get(6)?,
                    })
                },
            )
            .optional()?)
    }
    pub fn window_put(&self, label: &str, g: &WindowGeom) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO window_state (label, x, y, width, height, maximized, monitor, scale, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(label) DO UPDATE SET x = excluded.x, y = excluded.y, width = excluded.width, height = excluded.height,
               maximized = excluded.maximized, monitor = excluded.monitor, scale = excluded.scale, updated_at = excluded.updated_at",
            params![label, g.x, g.y, g.width, g.height, g.maximized as i64, g.monitor, g.scale, now_ms()],
        )?;
        Ok(())
    }

    // ── local_state (key/value; scope separates real user state from demo fixture state) ──
    pub fn state_all(&self) -> Result<Vec<(String, Scope, String)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare("SELECT key, scope, value FROM local_state ORDER BY key")?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (k, s, v) = row?;
            if let Some(scope) = Scope::parse(&s) {
                out.push((k, scope, v));
            }
        }
        Ok(out)
    }
    pub fn state_set(&self, key: &str, scope: Scope, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO local_state (key, scope, value, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(key) DO UPDATE SET scope = excluded.scope, value = excluded.value, updated_at = excluded.updated_at",
            params![key, scope.as_str(), value, now_ms()],
        )?;
        Ok(())
    }
    pub fn state_remove(&self, key: &str) -> Result<(), PersistError> {
        self.c()
            .execute("DELETE FROM local_state WHERE key = ?1", params![key])?;
        Ok(())
    }
    /// Remove every entry of one scope (`None` = both). Only called after an explicit user confirmation.
    pub fn state_clear(&self, scope: Option<Scope>) -> Result<usize, PersistError> {
        let n = match scope {
            Some(s) => self.c().execute(
                "DELETE FROM local_state WHERE scope = ?1",
                params![s.as_str()],
            )?,
            None => self.c().execute("DELETE FROM local_state", [])?,
        };
        Ok(n)
    }

    // ── metric_history (Phase 03: downsampled buckets only) ──
    /// Insert or merge closed buckets in one transaction. Merging keeps a bucket correct if it is flushed twice.
    pub fn history_put(&self, rows: &[HistoryRow]) -> Result<(), PersistError> {
        if rows.is_empty() {
            return Ok(());
        }
        let mut c = self.c();
        let tx = c.transaction()?;
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO metric_history (metric, res_s, bucket, avg, min, max, n) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(metric, res_s, bucket) DO UPDATE SET
                   avg = (avg * n + excluded.avg * excluded.n) / (n + excluded.n),
                   min = MIN(min, excluded.min), max = MAX(max, excluded.max), n = n + excluded.n",
            )?;
            for r in rows {
                st.execute(params![
                    r.metric, r.res_s, r.bucket, r.avg, r.min, r.max, r.n
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    /// Buckets of one metric at one resolution with `bucket >= from`, oldest first, at most `limit` rows.
    pub fn history_get(
        &self,
        metric: &str,
        res_s: i64,
        from: i64,
        limit: u32,
    ) -> Result<Vec<HistoryRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare_cached(
            "SELECT metric, res_s, bucket, avg, min, max, n FROM metric_history
             WHERE metric = ?1 AND res_s = ?2 AND bucket >= ?3 ORDER BY bucket LIMIT ?4",
        )?;
        let rows = st.query_map(params![metric, res_s, from, limit], |r| {
            Ok(HistoryRow {
                metric: r.get(0)?,
                res_s: r.get(1)?,
                bucket: r.get(2)?,
                avg: r.get(3)?,
                min: r.get(4)?,
                max: r.get(5)?,
                n: r.get(6)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
    /// Retention: drop buckets older than `before` (unix seconds) and keep at most `max_rows` newest rows.
    pub fn history_prune(&self, before: i64, max_rows: u32) -> Result<usize, PersistError> {
        let c = self.c();
        let mut n = c.execute(
            "DELETE FROM metric_history WHERE bucket < ?1",
            params![before],
        )?;
        // size cap: everything at or before the bucket of the (max_rows+1)-th newest row goes
        let cut: Option<i64> = c
            .query_row(
                "SELECT bucket FROM metric_history ORDER BY bucket DESC LIMIT 1 OFFSET ?1",
                params![max_rows],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(b) = cut {
            n += c.execute("DELETE FROM metric_history WHERE bucket <= ?1", params![b])?;
        }
        Ok(n)
    }
    pub fn history_clear(&self) -> Result<usize, PersistError> {
        Ok(self.c().execute("DELETE FROM metric_history", [])?)
    }
    /// (rows, oldest bucket) — shown in Settings so the user sees what is stored.
    pub fn history_stats(&self) -> Result<(u64, Option<i64>), PersistError> {
        Ok(self.c().query_row(
            "SELECT COUNT(*), MIN(bucket) FROM metric_history",
            [],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?)),
        )?)
    }

    // ── audit_log (bounded; never per-sample events) ──
    pub fn audit_append(
        &self,
        kind: &str,
        subject: &str,
        detail: &str,
        keep: u32,
    ) -> Result<(), PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO audit_log (at, kind, subject, detail) VALUES (?1, ?2, ?3, ?4)",
            params![now_ms(), kind, subject, detail],
        )?;
        c.execute(
            "DELETE FROM audit_log WHERE id <= (SELECT MAX(id) FROM audit_log) - ?1",
            params![keep],
        )?;
        Ok(())
    }
    pub fn audit_list(&self, limit: u32) -> Result<Vec<AuditRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, at, kind, subject, detail FROM audit_log ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = st.query_map(params![limit], |r| {
            Ok(AuditRow {
                id: r.get(0)?,
                at: r.get(1)?,
                kind: r.get(2)?,
                subject: r.get(3)?,
                detail: r.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }
}

/// One downsampled metric bucket. `bucket` = unix seconds of the bucket start; `res_s` = bucket width.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRow {
    pub metric: String,
    pub res_s: i64,
    pub bucket: i64,
    pub avg: f64,
    pub min: f64,
    pub max: f64,
    pub n: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditRow {
    pub id: i64,
    pub at: i64,
    pub kind: String,
    pub subject: String,
    pub detail: String,
}

#[cfg(test)]
mod backup_tests;
#[cfg(test)]
mod tests;
