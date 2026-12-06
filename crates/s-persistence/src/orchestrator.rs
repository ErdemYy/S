//! AI task orchestration records (schema v11, Phase 15). Storage only: `s-orchestrator` validates every document it
//! reads back and decides what may be stored (no tokens, no credentials, no transcripts unless the user opted in).
use crate::{Db, PersistError};
use rusqlite::{OptionalExtension, params};

/// Hard caps on top of the user's retention days.
pub const TASKS_MAX: i64 = 500;
pub const AGENTS_MAX: i64 = 64;
pub const TEAMS_MAX: i64 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRow {
    pub id: String,
    pub project_id: Option<String>,
    pub provider: String,
    pub state: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub started_at: Option<i64>,
    pub json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceRow {
    pub task_id: String,
    pub project_id: String,
    pub dir: String,
    pub branch: String,
    pub base: String,
    pub created_at: i64,
}

impl Db {
    // ── agents / teams (small documents) ──
    pub fn orch_doc_put(
        &self,
        table: DocTable,
        id: &str,
        json: &str,
        at: i64,
    ) -> Result<(), PersistError> {
        let sql = format!(
            "INSERT INTO {} (id, json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
            table.name()
        );
        self.c().execute(&sql, params![id, json, at])?;
        Ok(())
    }
    pub fn orch_doc_list(&self, table: DocTable) -> Result<Vec<(String, String)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT id, json FROM {} ORDER BY updated_at DESC LIMIT ?1",
            table.name()
        ))?;
        let rows = st
            .query_map(params![table.max()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn orch_doc_count(&self, table: DocTable) -> Result<i64, PersistError> {
        Ok(self
            .c()
            .query_row(&format!("SELECT COUNT(*) FROM {}", table.name()), [], |r| {
                r.get(0)
            })?)
    }
    pub fn orch_doc_delete(&self, table: DocTable, id: &str) -> Result<usize, PersistError> {
        Ok(self.c().execute(
            &format!("DELETE FROM {} WHERE id = ?1", table.name()),
            params![id],
        )?)
    }

    // ── tasks ──
    /// Upsert a task with its dependency edges (one transaction).
    pub fn orch_task_put(
        &self,
        r: &TaskRow,
        deps: &[(String, String)],
    ) -> Result<(), PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute(
            "INSERT INTO orch_tasks (id, project_id, provider, state, created_at, updated_at, started_at, json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET project_id = excluded.project_id, provider = excluded.provider,
               state = excluded.state, updated_at = excluded.updated_at, started_at = excluded.started_at,
               json = excluded.json",
            params![
                r.id,
                r.project_id,
                r.provider,
                r.state,
                r.created_at,
                r.updated_at,
                r.started_at,
                r.json
            ],
        )?;
        tx.execute(
            "DELETE FROM orch_task_deps WHERE task_id = ?1",
            params![r.id],
        )?;
        for (dep, kind) in deps {
            tx.execute(
                "INSERT INTO orch_task_deps (task_id, dep_id, kind) VALUES (?1, ?2, ?3)",
                params![r.id, dep, kind],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn orch_task_list(&self) -> Result<Vec<TaskRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, project_id, provider, state, created_at, updated_at, started_at, json FROM orch_tasks
             ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = st
            .query_map(params![TASKS_MAX], |r| {
                Ok(TaskRow {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    provider: r.get(2)?,
                    state: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                    started_at: r.get(6)?,
                    json: r.get(7)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn orch_task_deps(&self) -> Result<Vec<(String, String, String)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare("SELECT task_id, dep_id, kind FROM orch_task_deps")?;
        let rows = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn orch_task_delete(&self, id: &str) -> Result<usize, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM orch_tasks WHERE id = ?1", params![id])?)
    }
    /// Tasks started at or after `since` (S's own daily start counter — not a provider quota).
    pub fn orch_started_since(&self, since: i64) -> Result<i64, PersistError> {
        Ok(self.c().query_row(
            "SELECT COUNT(*) FROM orch_tasks WHERE started_at IS NOT NULL AND started_at >= ?1",
            params![since],
            |r| r.get(0),
        )?)
    }
    /// Retention: finished tasks last updated before `before` (their results, edges and workspace rows cascade).
    /// Draft / queued / running tasks are never pruned.
    pub fn orch_prune(&self, before: i64) -> Result<usize, PersistError> {
        Ok(self.c().execute(
            "DELETE FROM orch_tasks WHERE updated_at < ?1
               AND state IN ('completed', 'failed', 'cancelled', 'interrupted', 'unknown')",
            params![before],
        )?)
    }
    /// Delete every finished task record (user's "clear history"); unfinished tasks stay.
    pub fn orch_clear_finished(&self) -> Result<usize, PersistError> {
        self.orch_prune(i64::MAX)
    }

    // ── results ──
    pub fn orch_result_put(&self, task: &str, json: &str, at: i64) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO orch_results (task_id, json, at) VALUES (?1, ?2, ?3)
             ON CONFLICT(task_id) DO UPDATE SET json = excluded.json, at = excluded.at",
            params![task, json, at],
        )?;
        Ok(())
    }
    pub fn orch_result_get(&self, task: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT json FROM orch_results WHERE task_id = ?1",
                params![task],
                |r| r.get(0),
            )
            .optional()?)
    }

    // ── workspaces ──
    pub fn orch_ws_put(&self, r: &WorkspaceRow) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT OR REPLACE INTO orch_workspaces (task_id, project_id, dir, branch, base, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![r.task_id, r.project_id, r.dir, r.branch, r.base, r.created_at],
        )?;
        Ok(())
    }
    pub fn orch_ws_list(&self) -> Result<Vec<WorkspaceRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT task_id, project_id, dir, branch, base, created_at FROM orch_workspaces",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(WorkspaceRow {
                    task_id: r.get(0)?,
                    project_id: r.get(1)?,
                    dir: r.get(2)?,
                    branch: r.get(3)?,
                    base: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    // ── settings ──
    pub fn orch_setting_get(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM orch_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn orch_setting_put(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT OR REPLACE INTO orch_settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }
}

/// The two small document tables (closed set: the table name is never caller text).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocTable {
    Agents,
    Teams,
}

impl DocTable {
    fn name(self) -> &'static str {
        match self {
            DocTable::Agents => "orch_agents",
            DocTable::Teams => "orch_teams",
        }
    }
    fn max(self) -> i64 {
        match self {
            DocTable::Agents => AGENTS_MAX,
            DocTable::Teams => TEAMS_MAX,
        }
    }
}
