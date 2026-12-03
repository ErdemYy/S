//! Automation records (schema v8, Phase 09): workflow definitions, a bounded revision log, execution history and
//! trigger state. Storage only — validation, scheduling and execution live in `s-automation`, which re-validates
//! every definition it reads. Approval tokens are never written here.
use crate::{Db, PersistError, now_ms};
use rusqlite::{OptionalExtension, params};

/// Retention (enforced on insert): newest runs per database, run age, revisions per workflow.
pub const RUNS_MAX: i64 = 500;
pub const RUN_RETENTION_DAYS: i64 = 30;
pub const REVISIONS_MAX: i64 = 20;
pub const STEPS_MAX: i64 = 96;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowRow {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub version: i64,
    pub schema: i64,
    pub template: Option<String>,
    /// JSON `{ graph, policy }` (untrusted on read)
    pub definition: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRow {
    pub id: String,
    pub workflow_id: String,
    pub workflow_version: i64,
    pub workflow_name: String,
    pub origin: String,
    pub trigger_kind: String,
    pub evidence: String,
    pub status: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRow {
    pub seq: i64,
    pub node_id: String,
    pub spec: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub result: Option<String>,
    pub error: Option<String>,
    pub approval: String,
    pub evidence: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TriggerRow {
    pub last_fired: Option<i64>,
    pub day: i64,
    pub fired_today: i64,
    pub missed: i64,
}

const WF_COLS: &str =
    "id, name, description, enabled, version, schema, template, definition, created_at, updated_at";
const RUN_COLS: &str = "id, workflow_id, workflow_version, workflow_name, origin, trigger_kind, evidence, status, started_at, ended_at, error";

fn wf_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<WorkflowRow> {
    Ok(WorkflowRow {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        enabled: r.get::<_, i64>(3)? == 1,
        version: r.get(4)?,
        schema: r.get(5)?,
        template: r.get(6)?,
        definition: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
    })
}
fn run_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RunRow> {
    Ok(RunRow {
        id: r.get(0)?,
        workflow_id: r.get(1)?,
        workflow_version: r.get(2)?,
        workflow_name: r.get(3)?,
        origin: r.get(4)?,
        trigger_kind: r.get(5)?,
        evidence: r.get(6)?,
        status: r.get(7)?,
        started_at: r.get(8)?,
        ended_at: r.get(9)?,
        error: r.get(10)?,
    })
}

impl Db {
    // ── workflows ──
    pub fn auto_wf_list(&self) -> Result<Vec<WorkflowRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {WF_COLS} FROM automation_workflows ORDER BY created_at, id LIMIT 500"
        ))?;
        let rows = st.query_map([], wf_row)?.collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn auto_wf_get(&self, id: &str) -> Result<Option<WorkflowRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {WF_COLS} FROM automation_workflows WHERE id = ?1"),
                params![id],
                wf_row,
            )
            .optional()?)
    }
    /// Insert or replace a workflow and append its revision (bounded) in one transaction.
    pub fn auto_wf_put(&self, w: &WorkflowRow) -> Result<(), PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute(
            &format!(
                "INSERT INTO automation_workflows ({WF_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, description = excluded.description,
                   enabled = excluded.enabled, version = excluded.version, schema = excluded.schema,
                   template = excluded.template, definition = excluded.definition, updated_at = excluded.updated_at"
            ),
            params![
                w.id,
                w.name,
                w.description,
                w.enabled as i64,
                w.version,
                w.schema,
                w.template,
                w.definition,
                w.created_at,
                w.updated_at
            ],
        )?;
        tx.execute(
            "INSERT OR REPLACE INTO automation_revisions (workflow_id, version, definition, saved_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![w.id, w.version, w.definition, w.updated_at],
        )?;
        tx.execute(
            "DELETE FROM automation_revisions WHERE workflow_id = ?1 AND version NOT IN
               (SELECT version FROM automation_revisions WHERE workflow_id = ?1 ORDER BY version DESC LIMIT ?2)",
            params![w.id, REVISIONS_MAX],
        )?;
        tx.commit()?;
        Ok(())
    }
    /// Enable flag only (no new revision).
    pub fn auto_wf_set_enabled(&self, id: &str, enabled: bool) -> Result<bool, PersistError> {
        Ok(self.c().execute(
            "UPDATE automation_workflows SET enabled = ?2 WHERE id = ?1",
            params![id, enabled as i64],
        )? == 1)
    }
    /// Delete a workflow with its revisions, trigger state and execution history.
    pub fn auto_wf_delete(&self, id: &str) -> Result<bool, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute(
            "DELETE FROM automation_runs WHERE workflow_id = ?1",
            params![id],
        )?;
        let n = tx.execute(
            "DELETE FROM automation_workflows WHERE id = ?1",
            params![id],
        )?;
        tx.commit()?;
        Ok(n == 1)
    }
    pub fn auto_wf_count(&self) -> Result<i64, PersistError> {
        Ok(self
            .c()
            .query_row("SELECT count(*) FROM automation_workflows", [], |r| {
                r.get(0)
            })?)
    }
    /// (version, saved_at, definition) newest first.
    pub fn auto_revisions(&self, id: &str) -> Result<Vec<(i64, i64, String)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT version, saved_at, definition FROM automation_revisions WHERE workflow_id = ?1
             ORDER BY version DESC LIMIT ?2",
        )?;
        let rows = st
            .query_map(params![id, REVISIONS_MAX], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    // ── runs ──
    /// Insert or update a run; inserting also applies retention (count + age).
    pub fn auto_run_put(&self, r: &RunRow) -> Result<(), PersistError> {
        let c = self.c();
        let n = c.execute(
            "UPDATE automation_runs SET status = ?2, ended_at = ?3, error = ?4 WHERE id = ?1",
            params![r.id, r.status, r.ended_at, r.error],
        )?;
        if n == 0 {
            c.execute(
                &format!(
                    "INSERT INTO automation_runs ({RUN_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"
                ),
                params![
                    r.id,
                    r.workflow_id,
                    r.workflow_version,
                    r.workflow_name,
                    r.origin,
                    r.trigger_kind,
                    r.evidence,
                    r.status,
                    r.started_at,
                    r.ended_at,
                    r.error
                ],
            )?;
            let cutoff = now_ms() - RUN_RETENTION_DAYS * 86_400_000;
            c.execute(
                "DELETE FROM automation_runs WHERE id <> ?1 AND (started_at < ?2 OR id NOT IN
                   (SELECT id FROM automation_runs ORDER BY started_at DESC LIMIT ?3))",
                params![r.id, cutoff, RUNS_MAX],
            )?;
        }
        Ok(())
    }
    pub fn auto_step_put(&self, run_id: &str, s: &StepRow) -> Result<(), PersistError> {
        if s.seq >= STEPS_MAX {
            return Ok(());
        }
        self.c().execute(
            "INSERT OR REPLACE INTO automation_steps
               (run_id, seq, node_id, spec, started_at, ended_at, result, error, approval, evidence, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                run_id,
                s.seq,
                s.node_id,
                s.spec,
                s.started_at,
                s.ended_at,
                s.result,
                s.error,
                s.approval,
                s.evidence,
                s.note
            ],
        )?;
        Ok(())
    }
    pub fn auto_runs(
        &self,
        workflow_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<RunRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {RUN_COLS} FROM automation_runs WHERE (?1 IS NULL OR workflow_id = ?1)
             ORDER BY started_at DESC, id DESC LIMIT ?2"
        ))?;
        let rows = st
            .query_map(params![workflow_id, limit.clamp(1, RUNS_MAX)], run_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn auto_run_get(&self, id: &str) -> Result<Option<(RunRow, Vec<StepRow>)>, PersistError> {
        let c = self.c();
        let Some(run) = c
            .query_row(
                &format!("SELECT {RUN_COLS} FROM automation_runs WHERE id = ?1"),
                params![id],
                run_row,
            )
            .optional()?
        else {
            return Ok(None);
        };
        let mut st = c.prepare(
            "SELECT seq, node_id, spec, started_at, ended_at, result, error, approval, evidence, note
             FROM automation_steps WHERE run_id = ?1 ORDER BY seq",
        )?;
        let steps = st
            .query_map(params![id], |r| {
                Ok(StepRow {
                    seq: r.get(0)?,
                    node_id: r.get(1)?,
                    spec: r.get(2)?,
                    started_at: r.get(3)?,
                    ended_at: r.get(4)?,
                    result: r.get(5)?,
                    error: r.get(6)?,
                    approval: r.get(7)?,
                    evidence: r.get(8)?,
                    note: r.get(9)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(Some((run, steps)))
    }
    /// Runs left non-terminal by a crash or exit become `interrupted` (never resumed).
    pub fn auto_runs_interrupt_open(&self, now: i64) -> Result<usize, PersistError> {
        Ok(self.c().execute(
            "UPDATE automation_runs SET status = 'interrupted', ended_at = ?1, error = 'interrupted'
             WHERE status NOT IN ('completed', 'partiallyCompleted', 'failed', 'cancelled', 'interrupted')",
            params![now],
        )?)
    }
    pub fn auto_runs_clear(&self, workflow_id: Option<&str>) -> Result<usize, PersistError> {
        Ok(self.c().execute(
            "DELETE FROM automation_runs WHERE (?1 IS NULL OR workflow_id = ?1)
             AND status IN ('completed', 'partiallyCompleted', 'failed', 'cancelled', 'interrupted')",
            params![workflow_id],
        )?)
    }
    pub fn auto_run_count(&self) -> Result<i64, PersistError> {
        Ok(self
            .c()
            .query_row("SELECT count(*) FROM automation_runs", [], |r| r.get(0))?)
    }

    // ── trigger state ──
    pub fn auto_trigger_get(&self, id: &str) -> Result<TriggerRow, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT last_fired, day, fired_today, missed FROM automation_trigger_state WHERE workflow_id = ?1",
                params![id],
                |r| {
                    Ok(TriggerRow {
                        last_fired: r.get(0)?,
                        day: r.get(1)?,
                        fired_today: r.get(2)?,
                        missed: r.get(3)?,
                    })
                },
            )
            .optional()?
            .unwrap_or_default())
    }
    pub fn auto_trigger_put(&self, id: &str, t: &TriggerRow) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO automation_trigger_state (workflow_id, last_fired, day, fired_today, missed)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(workflow_id) DO UPDATE SET last_fired = excluded.last_fired, day = excluded.day,
               fired_today = excluded.fired_today, missed = excluded.missed",
            params![id, t.last_fired, t.day, t.fired_today, t.missed],
        )?;
        Ok(())
    }
}
