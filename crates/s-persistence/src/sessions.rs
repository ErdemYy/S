//! Session Studio records (schema v14, Phase 26). Storage only: `s-session` validates every document it reads back.
//! Every table is bounded here as a last line of defence.
use crate::{Db, PersistError};
use rusqlite::{OptionalExtension, params};

pub const SESSIONS_MAX: i64 = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub id: String,
    pub project_id: Option<String>,
    pub favorite: bool,
    pub archived: bool,
    pub template: bool,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_restored: Option<i64>,
    pub last_result: Option<String>,
    pub json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionRow {
    pub session_id: String,
    pub number: i64,
    pub created_at: i64,
    pub note: String,
    pub changes: String,
    pub json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreRow {
    pub id: String,
    pub session_id: String,
    pub started_at: i64,
    pub state: String,
    pub json: String,
}

const COLS: &str = "id, project_id, favorite, archived, template, revision, created_at, updated_at, last_restored, last_result, json";

fn session(r: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRow> {
    Ok(SessionRow {
        id: r.get(0)?,
        project_id: r.get(1)?,
        favorite: r.get(2)?,
        archived: r.get(3)?,
        template: r.get(4)?,
        revision: r.get(5)?,
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
        last_restored: r.get(8)?,
        last_result: r.get(9)?,
        json: r.get(10)?,
    })
}
fn revision(r: &rusqlite::Row<'_>) -> rusqlite::Result<RevisionRow> {
    Ok(RevisionRow {
        session_id: r.get(0)?,
        number: r.get(1)?,
        created_at: r.get(2)?,
        note: r.get(3)?,
        changes: r.get(4)?,
        json: r.get(5)?,
    })
}

impl Db {
    /// `false`: the limit of kept sessions is reached (nothing was written).
    pub fn ses_put(&self, r: &SessionRow) -> Result<bool, PersistError> {
        let c = self.c();
        let exists = c
            .query_row(
                "SELECT 1 FROM work_sessions WHERE id = ?1",
                params![r.id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            let n: i64 = c.query_row("SELECT count(*) FROM work_sessions", [], |x| x.get(0))?;
            if n >= SESSIONS_MAX {
                return Ok(false);
            }
        }
        c.execute(
            "INSERT INTO work_sessions (id, project_id, favorite, archived, template, revision, created_at, updated_at, last_restored, last_result, json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET project_id = excluded.project_id, favorite = excluded.favorite,
               archived = excluded.archived, template = excluded.template, revision = excluded.revision,
               updated_at = excluded.updated_at, json = excluded.json",
            params![
                r.id,
                r.project_id,
                r.favorite,
                r.archived,
                r.template,
                r.revision,
                r.created_at,
                r.updated_at,
                r.last_restored,
                r.last_result,
                r.json
            ],
        )?;
        Ok(true)
    }
    pub fn ses_get(&self, id: &str) -> Result<Option<SessionRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {COLS} FROM work_sessions WHERE id = ?1"),
                params![id],
                session,
            )
            .optional()?)
    }
    /// Newest first.
    pub fn ses_list(&self) -> Result<Vec<SessionRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {COLS} FROM work_sessions ORDER BY updated_at DESC, id LIMIT {SESSIONS_MAX}"
        ))?;
        let rows = st.query_map([], session)?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn ses_delete(&self, id: &str) -> Result<bool, PersistError> {
        let c = self.c();
        c.execute(
            "DELETE FROM work_session_restores WHERE session_id = ?1",
            params![id],
        )?;
        Ok(c.execute("DELETE FROM work_sessions WHERE id = ?1", params![id])? > 0)
    }
    /// How the last restore ended; `completed_at` only when all of it succeeded.
    pub fn ses_result(
        &self,
        id: &str,
        completed_at: Option<i64>,
        result: &str,
    ) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE work_sessions SET last_result = ?2, last_restored = coalesce(?3, last_restored) WHERE id = ?1",
            params![id, result, completed_at],
        )?;
        Ok(())
    }

    // ── revisions ──
    /// Adds a revision and drops the oldest beyond `keep`.
    pub fn ses_revision_put(&self, r: &RevisionRow, keep: i64) -> Result<(), PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO work_session_revisions (session_id, number, created_at, note, changes, json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![r.session_id, r.number, r.created_at, r.note, r.changes, r.json],
        )?;
        c.execute(
            "DELETE FROM work_session_revisions WHERE session_id = ?1 AND number <= ?2",
            params![r.session_id, r.number - keep.clamp(1, 50)],
        )?;
        Ok(())
    }
    /// Newest first.
    pub fn ses_revisions(&self, id: &str) -> Result<Vec<RevisionRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT session_id, number, created_at, note, changes, json FROM work_session_revisions WHERE session_id = ?1 ORDER BY number DESC LIMIT 50",
        )?;
        let rows = st
            .query_map(params![id], revision)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn ses_revision(&self, id: &str, number: i64) -> Result<Option<RevisionRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT session_id, number, created_at, note, changes, json FROM work_session_revisions WHERE session_id = ?1 AND number = ?2",
                params![id, number],
                revision,
            )
            .optional()?)
    }

    // ── restore journal ──
    pub fn ses_restore_put(&self, r: &RestoreRow, keep: i64) -> Result<(), PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO work_session_restores (id, session_id, started_at, state, json) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET state = excluded.state, json = excluded.json",
            params![r.id, r.session_id, r.started_at, r.state, r.json],
        )?;
        c.execute(
            "DELETE FROM work_session_restores WHERE id NOT IN (SELECT id FROM work_session_restores ORDER BY started_at DESC, id LIMIT ?1)",
            params![keep.clamp(1, 200)],
        )?;
        Ok(())
    }
    /// Newest first.
    pub fn ses_restores(&self, limit: i64) -> Result<Vec<RestoreRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, session_id, started_at, state, json FROM work_session_restores ORDER BY started_at DESC, id LIMIT ?1",
        )?;
        let rows = st
            .query_map(params![limit.clamp(1, 200)], |r| {
                Ok(RestoreRow {
                    id: r.get(0)?,
                    session_id: r.get(1)?,
                    started_at: r.get(2)?,
                    state: r.get(3)?,
                    json: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    // ── settings ──
    pub fn ses_setting(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM work_session_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn ses_setting_put(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO work_session_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}
