//! Storage scan roots, bounded scan summaries and volume capacity history (schema v5, Phase 06). Storage only —
//! scanning, scope checks and classification live in `s-storage`. Deleting rows never touches the user's files.
use crate::{Db, PersistError, now_ms};
use rusqlite::{OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageRootRow {
    pub id: i64,
    pub path: String,
    /// `folder` (native folder dialog) · `volume` (a drive the user chose) · `project` (a registered project)
    pub kind: String,
    pub project_id: Option<String>,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageScanRow {
    pub id: i64,
    pub root_id: i64,
    pub started_at: i64,
    pub finished_at: i64,
    pub state: String,
    pub logical: i64,
    pub allocated: Option<i64>,
    pub files: i64,
    pub dirs: i64,
    /// bounded JSON summary (validated by the engine when read)
    pub summary: String,
}

/// Scan summaries kept per root and in total (oldest pruned on insert).
pub const SCANS_PER_ROOT: i64 = 30;
pub const SCANS_TOTAL: i64 = 400;
/// Volume history: one sample per volume at most every `VOLUME_MIN_GAP_MS`, kept for `VOLUME_KEEP_MS`.
pub const VOLUME_MIN_GAP_MS: i64 = 3 * 3600 * 1000;
pub const VOLUME_KEEP_MS: i64 = 180 * 24 * 3600 * 1000;
pub const VOLUME_ROWS_MAX: i64 = 20_000;

const SCAN_COLS: &str =
    "id, root_id, started_at, finished_at, state, logical, allocated, files, dirs, summary";

fn scan_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<StorageScanRow> {
    Ok(StorageScanRow {
        id: r.get(0)?,
        root_id: r.get(1)?,
        started_at: r.get(2)?,
        finished_at: r.get(3)?,
        state: r.get(4)?,
        logical: r.get(5)?,
        allocated: r.get(6)?,
        files: r.get(7)?,
        dirs: r.get(8)?,
        summary: r.get(9)?,
    })
}

impl Db {
    pub fn storage_roots_list(&self) -> Result<Vec<StorageRootRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, path, kind, project_id, added_at FROM storage_roots ORDER BY added_at, id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(StorageRootRow {
                id: r.get(0)?,
                path: r.get(1)?,
                kind: r.get(2)?,
                project_id: r.get(3)?,
                added_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Add a root (or return the id of the existing root with the same path).
    pub fn storage_root_add(
        &self,
        path: &str,
        kind: &str,
        project_id: Option<&str>,
    ) -> Result<i64, PersistError> {
        let c = self.c();
        if let Some(id) = c
            .query_row(
                "SELECT id FROM storage_roots WHERE path = ?1",
                params![path],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
        {
            return Ok(id);
        }
        c.execute(
            "INSERT INTO storage_roots (path, kind, project_id, added_at) VALUES (?1, ?2, ?3, ?4)",
            params![path, kind, project_id, now_ms()],
        )?;
        Ok(c.last_insert_rowid())
    }

    /// Remove a root and its scan summaries. Returns the number of summaries removed.
    pub fn storage_root_remove(&self, id: i64) -> Result<usize, PersistError> {
        let c = self.c();
        let n = c.execute("DELETE FROM storage_scans WHERE root_id = ?1", params![id])?;
        c.execute("DELETE FROM storage_roots WHERE id = ?1", params![id])?;
        Ok(n)
    }

    /// Store a finished scan summary and prune old ones (per root and in total). Returns the new id.
    pub fn storage_scan_insert(&self, s: &StorageScanRow) -> Result<i64, PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO storage_scans (root_id, started_at, finished_at, state, logical, allocated, files, dirs, summary)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![s.root_id, s.started_at, s.finished_at, s.state, s.logical, s.allocated, s.files, s.dirs, s.summary],
        )?;
        let id = c.last_insert_rowid();
        c.execute(
            "DELETE FROM storage_scans WHERE root_id = ?1 AND id NOT IN
             (SELECT id FROM storage_scans WHERE root_id = ?1 ORDER BY started_at DESC, id DESC LIMIT ?2)",
            params![s.root_id, SCANS_PER_ROOT],
        )?;
        c.execute(
            "DELETE FROM storage_scans WHERE id NOT IN
             (SELECT id FROM storage_scans ORDER BY started_at DESC, id DESC LIMIT ?1)",
            params![SCANS_TOTAL],
        )?;
        Ok(id)
    }

    /// Newest first. `root_id = None` lists every root.
    pub fn storage_scans_list(
        &self,
        root_id: Option<i64>,
        limit: u32,
    ) -> Result<Vec<StorageScanRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {SCAN_COLS} FROM storage_scans WHERE (?1 IS NULL OR root_id = ?1)
             ORDER BY started_at DESC, id DESC LIMIT ?2"
        ))?;
        let rows = st.query_map(params![root_id, limit], scan_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn storage_scan_get(&self, id: i64) -> Result<Option<StorageScanRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {SCAN_COLS} FROM storage_scans WHERE id = ?1"),
                params![id],
                scan_row,
            )
            .optional()?)
    }

    /// Record a volume capacity sample unless one was stored less than `VOLUME_MIN_GAP_MS` ago.
    /// Returns true when a row was written. Old rows are pruned (age and row cap).
    pub fn storage_volume_sample(
        &self,
        volume: &str,
        at: i64,
        total: i64,
        free: i64,
    ) -> Result<bool, PersistError> {
        let c = self.c();
        let last: Option<i64> = c.query_row(
            "SELECT MAX(at) FROM storage_volume_history WHERE volume = ?1",
            params![volume],
            |r| r.get(0),
        )?;
        if last.is_some_and(|l| at >= l && at - l < VOLUME_MIN_GAP_MS) {
            return Ok(false);
        }
        c.execute(
            "INSERT OR REPLACE INTO storage_volume_history (volume, at, total, free) VALUES (?1, ?2, ?3, ?4)",
            params![volume, at, total.max(0), free.max(0)],
        )?;
        c.execute(
            "DELETE FROM storage_volume_history WHERE at < ?1",
            params![at - VOLUME_KEEP_MS],
        )?;
        let n: i64 = c.query_row("SELECT COUNT(*) FROM storage_volume_history", [], |r| {
            r.get(0)
        })?;
        if n > VOLUME_ROWS_MAX {
            c.execute(
                "DELETE FROM storage_volume_history WHERE at <= (SELECT at FROM storage_volume_history ORDER BY at LIMIT 1 OFFSET ?1)",
                params![n - VOLUME_ROWS_MAX - 1],
            )?;
        }
        Ok(true)
    }

    /// `(at, total, free)`, oldest first.
    pub fn storage_volume_history(
        &self,
        volume: &str,
        since: i64,
    ) -> Result<Vec<(i64, i64, i64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT at, total, free FROM storage_volume_history WHERE volume = ?1 AND at >= ?2 ORDER BY at",
        )?;
        let rows = st.query_map(params![volume, since], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Delete every scan summary and volume sample (roots stay). Returns rows removed.
    pub fn storage_history_clear(&self) -> Result<usize, PersistError> {
        let c = self.c();
        let a = c.execute("DELETE FROM storage_scans", [])?;
        let b = c.execute("DELETE FROM storage_volume_history", [])?;
        Ok(a + b)
    }

    /// `(scan summaries, volume samples)`.
    pub fn storage_history_stats(&self) -> Result<(u64, u64), PersistError> {
        let c = self.c();
        let a: i64 = c.query_row("SELECT COUNT(*) FROM storage_scans", [], |r| r.get(0))?;
        let b: i64 = c.query_row("SELECT COUNT(*) FROM storage_volume_history", [], |r| {
            r.get(0)
        })?;
        Ok((a as u64, b as u64))
    }
}
