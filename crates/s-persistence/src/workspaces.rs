//! Workspaces, user-selected applications, layout snapshots and S's own activation history (schema v4, Phase 05).
//! Storage only — validation and rules live in `s-workspaces`. Deleting rows never touches apps, projects or files.
use crate::{Db, PersistError, now_ms};
use rusqlite::{OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub project_id: Option<String>,
    pub favorite: bool,
    pub archived: bool,
    /// JSON document (apps, layout, focus preference); parsed and validated by the engine
    pub spec: String,
    /// incremented on every change — a confirmed plan is bound to it
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_activated: Option<i64>,
    pub last_result: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomAppRow {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size: i64,
    pub mtime: i64,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRow {
    pub id: i64,
    pub workspace_id: String,
    pub name: String,
    pub created_at: i64,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivationRow {
    pub id: i64,
    pub workspace_id: String,
    pub kind: String,
    pub started_at: i64,
    pub finished_at: i64,
    pub result: String,
    pub steps: String,
}

/// Activation history kept per workspace (oldest rows pruned on insert).
pub const ACTIVATIONS_KEPT: i64 = 50;

const WS_COLS: &str = "id, name, description, category, project_id, favorite, archived, spec, revision, created_at, updated_at, last_activated, last_result";

fn ws_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<WorkspaceRow> {
    Ok(WorkspaceRow {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        category: r.get(3)?,
        project_id: r.get(4)?,
        favorite: r.get::<_, i64>(5)? == 1,
        archived: r.get::<_, i64>(6)? == 1,
        spec: r.get(7)?,
        revision: r.get(8)?,
        created_at: r.get(9)?,
        updated_at: r.get(10)?,
        last_activated: r.get(11)?,
        last_result: r.get(12)?,
    })
}

impl Db {
    // ── workspaces ──
    pub fn workspaces_list(&self) -> Result<Vec<WorkspaceRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {WS_COLS} FROM workspaces ORDER BY created_at, id"
        ))?;
        let rows = st.query_map([], ws_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn workspace_get(&self, id: &str) -> Result<Option<WorkspaceRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {WS_COLS} FROM workspaces WHERE id = ?1"),
                params![id],
                ws_row,
            )
            .optional()?)
    }

    pub fn workspace_insert(&self, w: &WorkspaceRow) -> Result<(), PersistError> {
        let now = now_ms();
        self.c().execute(
            "INSERT INTO workspaces (id, name, description, category, project_id, favorite, archived, spec, revision, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?9)",
            params![w.id, w.name, w.description, w.category, w.project_id, w.favorite as i64, w.archived as i64, w.spec, now],
        )?;
        Ok(())
    }

    /// Replace the editable fields; bumps `revision`. Returns false when the record does not exist.
    pub fn workspace_update(&self, w: &WorkspaceRow) -> Result<bool, PersistError> {
        let n = self.c().execute(
            "UPDATE workspaces SET name = ?2, description = ?3, category = ?4, project_id = ?5, favorite = ?6, archived = ?7,
             spec = ?8, revision = revision + 1, updated_at = ?9 WHERE id = ?1",
            params![w.id, w.name, w.description, w.category, w.project_id, w.favorite as i64, w.archived as i64, w.spec, now_ms()],
        )?;
        Ok(n == 1)
    }

    pub fn workspace_set_result(
        &self,
        id: &str,
        at: i64,
        result: &str,
    ) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE workspaces SET last_activated = ?2, last_result = ?3 WHERE id = ?1",
            params![id, at, result],
        )?;
        Ok(())
    }

    /// Delete S's record (and, by cascade, its snapshots and activation history).
    pub fn workspace_delete(&self, id: &str) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM workspaces WHERE id = ?1", params![id])?
            == 1)
    }

    // ── custom apps ──
    pub fn custom_apps_list(&self) -> Result<Vec<CustomAppRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, name, path, size, mtime, added_at FROM custom_apps ORDER BY added_at, id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(CustomAppRow {
                id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                size: r.get(3)?,
                mtime: r.get(4)?,
                added_at: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Insert or re-confirm (same path → new fingerprint, same id). Returns the id.
    pub fn custom_app_upsert(
        &self,
        id: &str,
        name: &str,
        path: &str,
        size: i64,
        mtime: i64,
    ) -> Result<String, PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO custom_apps (id, name, path, size, mtime, added_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(path) DO UPDATE SET size = excluded.size, mtime = excluded.mtime, name = excluded.name",
            params![id, name, path, size, mtime, now_ms()],
        )?;
        Ok(c.query_row(
            "SELECT id FROM custom_apps WHERE path = ?1",
            params![path],
            |r| r.get(0),
        )?)
    }

    pub fn custom_app_remove(&self, id: &str) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM custom_apps WHERE id = ?1", params![id])?
            == 1)
    }

    // ── snapshots ──
    pub fn snapshots_list(&self, workspace_id: &str) -> Result<Vec<SnapshotRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare("SELECT id, workspace_id, name, created_at, data FROM workspace_snapshots WHERE workspace_id = ?1 ORDER BY created_at DESC, id DESC")?;
        let rows = st.query_map(params![workspace_id], |r| {
            Ok(SnapshotRow {
                id: r.get(0)?,
                workspace_id: r.get(1)?,
                name: r.get(2)?,
                created_at: r.get(3)?,
                data: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn snapshot_get(&self, id: i64) -> Result<Option<SnapshotRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT id, workspace_id, name, created_at, data FROM workspace_snapshots WHERE id = ?1",
                params![id],
                |r| Ok(SnapshotRow { id: r.get(0)?, workspace_id: r.get(1)?, name: r.get(2)?, created_at: r.get(3)?, data: r.get(4)? }),
            )
            .optional()?)
    }

    pub fn snapshot_insert(
        &self,
        workspace_id: &str,
        name: &str,
        data: &str,
    ) -> Result<i64, PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO workspace_snapshots (workspace_id, name, created_at, data) VALUES (?1, ?2, ?3, ?4)",
            params![workspace_id, name, now_ms(), data],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn snapshot_delete(&self, id: i64) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM workspace_snapshots WHERE id = ?1", params![id])?
            == 1)
    }

    // ── activation history (S's own activations only) ──
    pub fn activation_insert(&self, a: &ActivationRow) -> Result<i64, PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO workspace_activations (workspace_id, kind, started_at, finished_at, result, steps) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![a.workspace_id, a.kind, a.started_at, a.finished_at, a.result, a.steps],
        )?;
        let id = c.last_insert_rowid();
        c.execute(
            "DELETE FROM workspace_activations WHERE workspace_id = ?1 AND id NOT IN
             (SELECT id FROM workspace_activations WHERE workspace_id = ?1 ORDER BY started_at DESC, id DESC LIMIT ?2)",
            params![a.workspace_id, ACTIVATIONS_KEPT],
        )?;
        Ok(id)
    }

    /// Most recent first, across workspaces (`None`) or for one workspace.
    pub fn activations_list(
        &self,
        workspace_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ActivationRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, workspace_id, kind, started_at, finished_at, result, steps FROM workspace_activations
             WHERE ?1 IS NULL OR workspace_id = ?1 ORDER BY started_at DESC, id DESC LIMIT ?2",
        )?;
        let rows = st.query_map(params![workspace_id, limit.min(500)], |r| {
            Ok(ActivationRow {
                id: r.get(0)?,
                workspace_id: r.get(1)?,
                kind: r.get(2)?,
                started_at: r.get(3)?,
                finished_at: r.get(4)?,
                result: r.get(5)?,
                steps: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
