//! AI Center records (schema v6, Phase 07): provider preferences, observed session metadata, a bounded event history
//! and privacy settings. Storage only — validation, state rules and correlation live in `s-ai`. Nothing here holds
//! prompts, responses, tool input/output, file contents, paths, transcripts or credentials.
use crate::{Db, PersistError, now_ms};
use rusqlite::{OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiPrefRow {
    pub provider: String,
    pub observe: bool,
    pub connect: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiSessionRow {
    /// S's own local id (`ais-…`); never shown as the provider's session id
    pub id: String,
    pub provider: String,
    /// the provider's own opaque session id, as reported by its official hook input
    pub provider_session: Option<String>,
    pub project_id: Option<String>,
    pub dept: Option<String>,
    pub state: String,
    /// a state the user set explicitly (e.g. `testing`)
    pub user_state: Option<String>,
    /// `hook` · `user`
    pub evidence: String,
    /// when S first observed the session (not the session start)
    pub first_seen: i64,
    /// set only when the provider reported a session start
    pub started_at: Option<i64>,
    pub last_event: i64,
    pub ended_at: Option<i64>,
    pub events: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiEventRow {
    pub id: i64,
    pub session_id: String,
    pub at: i64,
    pub kind: String,
    pub detail: Option<String>,
}

/// Retention limits (also enforced on insert).
pub const AI_EVENTS_MAX: i64 = 5_000;
pub const AI_SESSIONS_MAX: i64 = 500;
pub const AI_RETENTION_DAYS_DEFAULT: i64 = 14;
pub const AI_RETENTION_DAYS_MAX: i64 = 90;

const SESSION_COLS: &str = "id, provider, provider_session, project_id, dept, state, user_state, evidence, first_seen, started_at, last_event, ended_at, events";

fn session_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<AiSessionRow> {
    Ok(AiSessionRow {
        id: r.get(0)?,
        provider: r.get(1)?,
        provider_session: r.get(2)?,
        project_id: r.get(3)?,
        dept: r.get(4)?,
        state: r.get(5)?,
        user_state: r.get(6)?,
        evidence: r.get(7)?,
        first_seen: r.get(8)?,
        started_at: r.get(9)?,
        last_event: r.get(10)?,
        ended_at: r.get(11)?,
        events: r.get(12)?,
    })
}

impl Db {
    pub fn ai_prefs(&self) -> Result<Vec<AiPrefRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT provider, observe, connect FROM ai_provider_prefs ORDER BY provider",
        )?;
        let rows = st.query_map([], |r| {
            Ok(AiPrefRow {
                provider: r.get(0)?,
                observe: r.get::<_, i64>(1)? == 1,
                connect: r.get::<_, i64>(2)? == 1,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn ai_pref_set(
        &self,
        provider: &str,
        observe: bool,
        connect: bool,
    ) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO ai_provider_prefs (provider, observe, connect, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(provider) DO UPDATE SET observe = excluded.observe, connect = excluded.connect,
               updated_at = excluded.updated_at",
            params![provider, observe as i64, connect as i64, now_ms()],
        )?;
        Ok(())
    }

    pub fn ai_setting_get(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM ai_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn ai_setting_set(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO ai_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Insert or update a session record (keyed by S's local id); the oldest sessions beyond the limit are pruned.
    pub fn ai_session_put(&self, s: &AiSessionRow) -> Result<(), PersistError> {
        let c = self.c();
        c.execute(
            &format!(
                "INSERT INTO ai_sessions ({SESSION_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(id) DO UPDATE SET project_id = excluded.project_id, dept = excluded.dept,
                   state = excluded.state, user_state = excluded.user_state, evidence = excluded.evidence,
                   started_at = excluded.started_at, last_event = excluded.last_event,
                   ended_at = excluded.ended_at, events = excluded.events"
            ),
            params![
                s.id,
                s.provider,
                s.provider_session,
                s.project_id,
                s.dept,
                s.state,
                s.user_state,
                s.evidence,
                s.first_seen,
                s.started_at,
                s.last_event,
                s.ended_at,
                s.events
            ],
        )?;
        c.execute(
            "DELETE FROM ai_sessions WHERE id IN
               (SELECT id FROM ai_sessions ORDER BY last_event DESC LIMIT -1 OFFSET ?1)",
            params![AI_SESSIONS_MAX],
        )?;
        Ok(())
    }

    pub fn ai_sessions(&self, limit: u32) -> Result<Vec<AiSessionRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {SESSION_COLS} FROM ai_sessions ORDER BY last_event DESC LIMIT ?1"
        ))?;
        let rows = st.query_map(params![limit.min(AI_SESSIONS_MAX as u32)], session_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn ai_session_get(&self, id: &str) -> Result<Option<AiSessionRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {SESSION_COLS} FROM ai_sessions WHERE id = ?1"),
                params![id],
                session_row,
            )
            .optional()?)
    }

    pub fn ai_session_find(
        &self,
        provider: &str,
        provider_session: &str,
    ) -> Result<Option<AiSessionRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!(
                    "SELECT {SESSION_COLS} FROM ai_sessions WHERE provider = ?1 AND provider_session = ?2"
                ),
                params![provider, provider_session],
                session_row,
            )
            .optional()?)
    }

    pub fn ai_counts(&self) -> Result<(i64, i64), PersistError> {
        let c = self.c();
        let s = c.query_row("SELECT COUNT(*) FROM ai_sessions", [], |r| r.get(0))?;
        let e = c.query_row("SELECT COUNT(*) FROM ai_events", [], |r| r.get(0))?;
        Ok((s, e))
    }

    /// Append one event (metadata only); the history is kept within `AI_EVENTS_MAX` rows.
    pub fn ai_event_add(
        &self,
        session_id: &str,
        at: i64,
        kind: &str,
        detail: Option<&str>,
    ) -> Result<i64, PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO ai_events (session_id, at, kind, detail) VALUES (?1, ?2, ?3, ?4)",
            params![session_id, at, kind, detail],
        )?;
        let id = c.last_insert_rowid();
        if id % 50 == 0 {
            c.execute(
                "DELETE FROM ai_events WHERE id <= (SELECT id FROM ai_events ORDER BY id DESC LIMIT 1 OFFSET ?1)",
                params![AI_EVENTS_MAX],
            )?;
        }
        Ok(id)
    }

    /// Newest first; `before` pages backwards by event id; `session` filters one session.
    pub fn ai_events(
        &self,
        before: Option<i64>,
        limit: u32,
        session: Option<&str>,
    ) -> Result<Vec<AiEventRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, session_id, at, kind, detail FROM ai_events
             WHERE (?1 IS NULL OR id < ?1) AND (?2 IS NULL OR session_id = ?2) ORDER BY id DESC LIMIT ?3",
        )?;
        let rows = st.query_map(params![before, session, limit.min(200)], |r| {
            Ok(AiEventRow {
                id: r.get(0)?,
                session_id: r.get(1)?,
                at: r.get(2)?,
                kind: r.get(3)?,
                detail: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Drop events and sessions older than `days` (clamped to 1..=90); returns (sessions, events) removed.
    pub fn ai_prune(&self, days: i64) -> Result<(usize, usize), PersistError> {
        let cut = now_ms() - days.clamp(1, AI_RETENTION_DAYS_MAX) * 24 * 3600 * 1000;
        let c = self.c();
        let e = c.execute("DELETE FROM ai_events WHERE at < ?1", params![cut])?;
        let s = c.execute(
            "DELETE FROM ai_sessions WHERE last_event < ?1",
            params![cut],
        )?;
        Ok((s, e))
    }

    /// Clear the AI history (sessions and, by cascade, their events) for one provider or all. Preferences stay.
    pub fn ai_clear(&self, provider: Option<&str>) -> Result<usize, PersistError> {
        Ok(self.c().execute(
            "DELETE FROM ai_sessions WHERE (?1 IS NULL OR provider = ?1)",
            params![provider],
        )?)
    }
}
