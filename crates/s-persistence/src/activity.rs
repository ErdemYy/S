//! Activity, Focus and day-plan records (schema v9, Phase 10). Storage only: validation, the Focus state machine,
//! interval arithmetic and privacy rules live in `s-activity`, which validates every row it reads back.
//! The `src_*` readers expose the history other engines already keep (AI sessions, workspace activations,
//! storage scans, automation runs) so the Timeline reuses it instead of copying it.
use crate::{Db, PersistError};
use rusqlite::{OptionalExtension, params};

/// Hard caps (enforced by `act_prune`, on top of the user's retention days).
pub const EVENTS_MAX: i64 = 20_000;
pub const FOCUS_MAX: i64 = 5_000;
pub const APPS_MAX: i64 = 50_000;
pub const UPTIME_MAX: i64 = 5_000;
pub const PLANS_MAX: i64 = 2_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventRow {
    pub id: String,
    pub kind: String,
    pub source: String,
    pub at: i64,
    pub duration_ms: Option<i64>,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub session_id: Option<String>,
    pub evidence: String,
    pub confidence: String,
    pub subject: String,
    pub dedup: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusRow {
    pub id: String,
    pub mode: String,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub plan_id: Option<String>,
    pub planned_ms: Option<i64>,
    pub break_planned_ms: Option<i64>,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub active_ms: i64,
    pub break_ms: i64,
    pub state: String,
    pub note: String,
    pub last_seen: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalRow {
    pub seq: i64,
    pub kind: String,
    pub start_at: i64,
    pub end_at: Option<i64>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRow {
    pub id: String,
    pub day: String,
    pub title: String,
    pub start_at: Option<i64>,
    pub planned_min: i64,
    pub mode: String,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    pub state: String,
    pub session_id: Option<String>,
    pub created_at: i64,
}

/// One span of another engine's own history (read-only view for the Timeline).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSpan {
    pub id: String,
    pub start: i64,
    pub end: Option<i64>,
    pub project_id: Option<String>,
    pub workspace_id: Option<String>,
    /// a display name S owns (workspace / workflow name) or a closed-set label (provider, root kind)
    pub subject: String,
    pub state: String,
    /// provider-specific extra (AI user state "testing", automation origin)
    pub extra: Option<String>,
}

/// What a "clear history" covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearScope {
    All,
    Events,
    Focus,
    Apps,
    Uptime,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActCounts {
    pub events: i64,
    pub focus_sessions: i64,
    pub app_intervals: i64,
    pub uptime: i64,
    pub plans: i64,
}

const EV_COLS: &str = "id, kind, source, at, duration_ms, project_id, workspace_id, session_id, evidence, confidence, subject, dedup";
const FS_COLS: &str = "id, mode, project_id, workspace_id, plan_id, planned_ms, break_planned_ms, started_at, ended_at, active_ms, break_ms, state, note, last_seen";
const PL_COLS: &str = "id, day, title, start_at, planned_min, mode, project_id, workspace_id, state, session_id, created_at";

fn ev_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EventRow> {
    Ok(EventRow {
        id: r.get(0)?,
        kind: r.get(1)?,
        source: r.get(2)?,
        at: r.get(3)?,
        duration_ms: r.get(4)?,
        project_id: r.get(5)?,
        workspace_id: r.get(6)?,
        session_id: r.get(7)?,
        evidence: r.get(8)?,
        confidence: r.get(9)?,
        subject: r.get(10)?,
        dedup: r.get(11)?,
    })
}
fn fs_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<FocusRow> {
    Ok(FocusRow {
        id: r.get(0)?,
        mode: r.get(1)?,
        project_id: r.get(2)?,
        workspace_id: r.get(3)?,
        plan_id: r.get(4)?,
        planned_ms: r.get(5)?,
        break_planned_ms: r.get(6)?,
        started_at: r.get(7)?,
        ended_at: r.get(8)?,
        active_ms: r.get(9)?,
        break_ms: r.get(10)?,
        state: r.get(11)?,
        note: r.get(12)?,
        last_seen: r.get(13)?,
    })
}
fn iv_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<IntervalRow> {
    Ok(IntervalRow {
        seq: r.get(0)?,
        kind: r.get(1)?,
        start_at: r.get(2)?,
        end_at: r.get(3)?,
        reason: r.get(4)?,
    })
}
fn pl_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<PlanRow> {
    Ok(PlanRow {
        id: r.get(0)?,
        day: r.get(1)?,
        title: r.get(2)?,
        start_at: r.get(3)?,
        planned_min: r.get(4)?,
        mode: r.get(5)?,
        project_id: r.get(6)?,
        workspace_id: r.get(7)?,
        state: r.get(8)?,
        session_id: r.get(9)?,
        created_at: r.get(10)?,
    })
}

impl Db {
    // ── activity events (idempotent: the unique `dedup` key makes a repeated event a no-op) ──
    /// Returns how many rows were new.
    pub fn act_events_insert(&self, rows: &[EventRow]) -> Result<usize, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let mut n = 0;
        {
            let mut st = tx.prepare(&format!(
                "INSERT OR IGNORE INTO activity_events ({EV_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"
            ))?;
            for e in rows {
                n += st.execute(params![
                    e.id,
                    e.kind,
                    e.source,
                    e.at,
                    e.duration_ms,
                    e.project_id,
                    e.workspace_id,
                    e.session_id,
                    e.evidence,
                    e.confidence,
                    e.subject,
                    e.dedup
                ])?;
            }
        }
        tx.commit()?;
        Ok(n)
    }
    pub fn act_events_range(
        &self,
        from: i64,
        to: i64,
        limit: u32,
    ) -> Result<Vec<EventRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {EV_COLS} FROM activity_events WHERE at >= ?1 AND at < ?2 ORDER BY at, id LIMIT ?3"
        ))?;
        let rows = st
            .query_map(params![from, to, limit], ev_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    // ── focus sessions ──
    pub fn focus_put(&self, f: &FocusRow) -> Result<(), PersistError> {
        self.c().execute(
            &format!(
                "INSERT INTO focus_sessions ({FS_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(id) DO UPDATE SET project_id = excluded.project_id, workspace_id = excluded.workspace_id,
                   planned_ms = excluded.planned_ms, break_planned_ms = excluded.break_planned_ms,
                   ended_at = excluded.ended_at, active_ms = excluded.active_ms, break_ms = excluded.break_ms,
                   state = excluded.state, note = excluded.note, last_seen = excluded.last_seen"
            ),
            params![
                f.id,
                f.mode,
                f.project_id,
                f.workspace_id,
                f.plan_id,
                f.planned_ms,
                f.break_planned_ms,
                f.started_at,
                f.ended_at,
                f.active_ms,
                f.break_ms,
                f.state,
                f.note,
                f.last_seen
            ],
        )?;
        Ok(())
    }
    /// Insert or update one interval of a session (seq is the order within the session).
    pub fn focus_interval_put(&self, session: &str, i: &IntervalRow) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO focus_intervals (session_id, seq, kind, start_at, end_at, reason) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(session_id, seq) DO UPDATE SET end_at = excluded.end_at, reason = excluded.reason",
            params![session, i.seq, i.kind, i.start_at, i.end_at, i.reason],
        )?;
        Ok(())
    }
    pub fn focus_get(
        &self,
        id: &str,
    ) -> Result<Option<(FocusRow, Vec<IntervalRow>)>, PersistError> {
        let c = self.c();
        let Some(f) = c
            .query_row(
                &format!("SELECT {FS_COLS} FROM focus_sessions WHERE id = ?1"),
                params![id],
                fs_row,
            )
            .optional()?
        else {
            return Ok(None);
        };
        let mut st = c.prepare(
            "SELECT seq, kind, start_at, end_at, reason FROM focus_intervals WHERE session_id = ?1 ORDER BY seq LIMIT 2000",
        )?;
        let iv = st
            .query_map(params![id], iv_row)?
            .collect::<Result<_, _>>()?;
        Ok(Some((f, iv)))
    }
    /// Sessions overlapping [from, to) (an open session counts up to its last observation).
    pub fn focus_range(
        &self,
        from: i64,
        to: i64,
        limit: u32,
    ) -> Result<Vec<FocusRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {FS_COLS} FROM focus_sessions WHERE started_at < ?2 AND COALESCE(ended_at, last_seen) >= ?1
             ORDER BY started_at, id LIMIT ?3"
        ))?;
        let rows = st
            .query_map(params![from, to, limit], fs_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    /// Intervals of sessions overlapping [from, to), with their session id.
    pub fn focus_intervals_range(
        &self,
        from: i64,
        to: i64,
        limit: u32,
    ) -> Result<Vec<(String, IntervalRow)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT session_id, seq, kind, start_at, end_at, reason FROM focus_intervals
             WHERE start_at < ?2 AND COALESCE(end_at, start_at) >= ?1 ORDER BY start_at, session_id, seq LIMIT ?3",
        )?;
        let rows = st
            .query_map(params![from, to, limit], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    IntervalRow {
                        seq: r.get(1)?,
                        kind: r.get(2)?,
                        start_at: r.get(3)?,
                        end_at: r.get(4)?,
                        reason: r.get(5)?,
                    },
                ))
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    /// Sessions that were still open when S last ran (running / paused / break).
    pub fn focus_open(&self) -> Result<Vec<FocusRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {FS_COLS} FROM focus_sessions WHERE state IN ('running', 'paused', 'break') LIMIT 50"
        ))?;
        let rows = st.query_map([], fs_row)?.collect::<Result<_, _>>()?;
        Ok(rows)
    }
    /// Close every open interval of a session at `at` (never before its start).
    pub fn focus_close_intervals(&self, session: &str, at: i64) -> Result<usize, PersistError> {
        Ok(self.c().execute(
            "UPDATE focus_intervals SET end_at = MAX(start_at, ?2) WHERE session_id = ?1 AND end_at IS NULL",
            params![session, at],
        )?)
    }
    pub fn focus_set_note(&self, id: &str, note: &str) -> Result<bool, PersistError> {
        Ok(self.c().execute(
            "UPDATE focus_sessions SET note = ?2 WHERE id = ?1",
            params![id, note],
        )? == 1)
    }

    // ── daily goals (local day key YYYY-MM-DD) ──
    pub fn focus_goal_set(&self, day: &str, minutes: Option<i64>) -> Result<(), PersistError> {
        let c = self.c();
        match minutes {
            Some(m) => c.execute(
                "INSERT INTO focus_goals (day, minutes) VALUES (?1, ?2) ON CONFLICT(day) DO UPDATE SET minutes = excluded.minutes",
                params![day, m],
            )?,
            None => c.execute("DELETE FROM focus_goals WHERE day = ?1", params![day])?,
        };
        Ok(())
    }
    pub fn focus_goals_between(
        &self,
        first: &str,
        last: &str,
    ) -> Result<Vec<(String, i64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT day, minutes FROM focus_goals WHERE day >= ?1 AND day <= ?2 ORDER BY day LIMIT 400",
        )?;
        let rows = st
            .query_map(params![first, last], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    // ── day plans ──
    pub fn plan_put(&self, p: &PlanRow) -> Result<(), PersistError> {
        let c = self.c();
        c.execute(
            &format!(
                "INSERT INTO focus_plans ({PL_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                 ON CONFLICT(id) DO UPDATE SET day = excluded.day, title = excluded.title, start_at = excluded.start_at,
                   planned_min = excluded.planned_min, mode = excluded.mode, project_id = excluded.project_id,
                   workspace_id = excluded.workspace_id, state = excluded.state, session_id = excluded.session_id"
            ),
            params![
                p.id,
                p.day,
                p.title,
                p.start_at,
                p.planned_min,
                p.mode,
                p.project_id,
                p.workspace_id,
                p.state,
                p.session_id,
                p.created_at
            ],
        )?;
        c.execute(
            "DELETE FROM focus_plans WHERE id NOT IN (SELECT id FROM focus_plans ORDER BY created_at DESC LIMIT ?1)",
            params![PLANS_MAX],
        )?;
        Ok(())
    }
    pub fn plan_get(&self, id: &str) -> Result<Option<PlanRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {PL_COLS} FROM focus_plans WHERE id = ?1"),
                params![id],
                pl_row,
            )
            .optional()?)
    }
    pub fn plans_for_day(&self, day: &str) -> Result<Vec<PlanRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {PL_COLS} FROM focus_plans WHERE day = ?1 ORDER BY COALESCE(start_at, created_at), id LIMIT 50"
        ))?;
        let rows = st
            .query_map(params![day], pl_row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn plan_count_for_day(&self, day: &str) -> Result<i64, PersistError> {
        Ok(self.c().query_row(
            "SELECT COUNT(*) FROM focus_plans WHERE day = ?1",
            params![day],
            |r| r.get(0),
        )?)
    }
    pub fn plan_delete(&self, id: &str) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM focus_plans WHERE id = ?1", params![id])?
            == 1)
    }

    // ── S's own run time (coverage) ──
    pub fn uptime_start(&self, at: i64) -> Result<i64, PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO activity_uptime (start_at, last_seen, end_reason) VALUES (?1, ?1, NULL)",
            params![at],
        )?;
        Ok(c.last_insert_rowid())
    }
    pub fn uptime_touch(&self, id: i64, at: i64) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE activity_uptime SET last_seen = MAX(start_at, ?2) WHERE id = ?1",
            params![id, at],
        )?;
        Ok(())
    }
    pub fn uptime_end(&self, id: i64, at: i64, reason: &str) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE activity_uptime SET last_seen = MAX(start_at, ?2), end_reason = ?3 WHERE id = ?1",
            params![id, at, reason],
        )?;
        Ok(())
    }
    pub fn uptime_range(&self, from: i64, to: i64) -> Result<Vec<(i64, i64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT start_at, last_seen FROM activity_uptime WHERE start_at < ?2 AND last_seen >= ?1 ORDER BY start_at LIMIT 5000",
        )?;
        let rows = st
            .query_map(params![from, to], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    // ── optional foreground-app intervals ──
    pub fn app_insert(&self, app: &str, start: i64, end: i64) -> Result<i64, PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO app_intervals (app, start_at, end_at) VALUES (?1, ?2, ?3)",
            params![app, start, end.max(start)],
        )?;
        Ok(c.last_insert_rowid())
    }
    pub fn app_extend(&self, id: i64, end: i64) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE app_intervals SET end_at = MAX(start_at, ?2) WHERE id = ?1",
            params![id, end],
        )?;
        Ok(())
    }
    pub fn app_range(&self, from: i64, to: i64) -> Result<Vec<(String, i64, i64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT app, start_at, end_at FROM app_intervals WHERE start_at < ?2 AND end_at >= ?1 ORDER BY start_at LIMIT 20000",
        )?;
        let rows = st
            .query_map(params![from, to], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    // ── settings ──
    pub fn act_setting_get(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM activity_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn act_setting_set(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO activity_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ── counts, clearing, retention ──
    /// Rows a clear of `scope` within [from, to) would remove (all time when the range is None).
    pub fn act_count(
        &self,
        scope: ClearScope,
        range: Option<(i64, i64)>,
    ) -> Result<ActCounts, PersistError> {
        let c = self.c();
        let (a, b) = range.unwrap_or((i64::MIN, i64::MAX));
        let q = |sql: &str| -> Result<i64, PersistError> {
            Ok(c.query_row(sql, params![a, b], |r| r.get(0))?)
        };
        let all = scope == ClearScope::All;
        Ok(ActCounts {
            events: if all || scope == ClearScope::Events {
                q("SELECT COUNT(*) FROM activity_events WHERE at >= ?1 AND at < ?2")?
            } else {
                0
            },
            focus_sessions: if all || scope == ClearScope::Focus {
                q(
                    "SELECT COUNT(*) FROM focus_sessions WHERE started_at >= ?1 AND started_at < ?2 AND state NOT IN ('running', 'paused', 'break')",
                )?
            } else {
                0
            },
            app_intervals: if all || scope == ClearScope::Apps {
                q("SELECT COUNT(*) FROM app_intervals WHERE start_at >= ?1 AND start_at < ?2")?
            } else {
                0
            },
            uptime: if all || scope == ClearScope::Uptime {
                q(
                    "SELECT COUNT(*) FROM activity_uptime WHERE start_at >= ?1 AND start_at < ?2 AND end_reason IS NOT NULL",
                )?
            } else {
                0
            },
            plans: if all || scope == ClearScope::Focus {
                q("SELECT COUNT(*) FROM focus_plans WHERE created_at >= ?1 AND created_at < ?2")?
            } else {
                0
            },
        })
    }
    /// Delete what `act_count` counted. An open Focus session and the current uptime row are never removed.
    pub fn act_clear(
        &self,
        scope: ClearScope,
        range: Option<(i64, i64)>,
    ) -> Result<ActCounts, PersistError> {
        let mut c = self.c();
        let (a, b) = range.unwrap_or((i64::MIN, i64::MAX));
        let all = scope == ClearScope::All;
        let tx = c.transaction()?;
        let mut n = ActCounts::default();
        if all || scope == ClearScope::Events {
            n.events = tx.execute(
                "DELETE FROM activity_events WHERE at >= ?1 AND at < ?2",
                params![a, b],
            )? as i64;
        }
        if all || scope == ClearScope::Focus {
            n.focus_sessions = tx.execute(
                "DELETE FROM focus_sessions WHERE started_at >= ?1 AND started_at < ?2 AND state NOT IN ('running', 'paused', 'break')",
                params![a, b],
            )? as i64;
            n.plans = tx.execute(
                "DELETE FROM focus_plans WHERE created_at >= ?1 AND created_at < ?2",
                params![a, b],
            )? as i64;
        }
        if all || scope == ClearScope::Apps {
            n.app_intervals = tx.execute(
                "DELETE FROM app_intervals WHERE start_at >= ?1 AND start_at < ?2",
                params![a, b],
            )? as i64;
        }
        if all || scope == ClearScope::Uptime {
            n.uptime = tx.execute(
                "DELETE FROM activity_uptime WHERE start_at >= ?1 AND start_at < ?2 AND end_reason IS NOT NULL",
                params![a, b],
            )? as i64;
        }
        tx.commit()?;
        Ok(n)
    }
    /// Retention: rows older than `before` and rows beyond the hard caps (oldest first) are removed.
    pub fn act_prune(&self, before: i64) -> Result<ActCounts, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let mut n = ActCounts {
            events: tx.execute("DELETE FROM activity_events WHERE at < ?1", params![before])?
                as i64,
            ..Default::default()
        };
        n.events += tx.execute(
            "DELETE FROM activity_events WHERE id NOT IN (SELECT id FROM activity_events ORDER BY at DESC LIMIT ?1)",
            params![EVENTS_MAX],
        )? as i64;
        n.focus_sessions = tx.execute(
            "DELETE FROM focus_sessions WHERE started_at < ?1 AND state NOT IN ('running', 'paused', 'break')",
            params![before],
        )? as i64;
        n.focus_sessions += tx.execute(
            "DELETE FROM focus_sessions WHERE state NOT IN ('running', 'paused', 'break')
               AND id NOT IN (SELECT id FROM focus_sessions ORDER BY started_at DESC LIMIT ?1)",
            params![FOCUS_MAX],
        )? as i64;
        n.app_intervals = tx.execute(
            "DELETE FROM app_intervals WHERE end_at < ?1",
            params![before],
        )? as i64;
        n.app_intervals += tx.execute(
            "DELETE FROM app_intervals WHERE id NOT IN (SELECT id FROM app_intervals ORDER BY start_at DESC LIMIT ?1)",
            params![APPS_MAX],
        )? as i64;
        n.uptime = tx.execute(
            "DELETE FROM activity_uptime WHERE last_seen < ?1 AND end_reason IS NOT NULL",
            params![before],
        )? as i64;
        n.uptime += tx.execute(
            "DELETE FROM activity_uptime WHERE end_reason IS NOT NULL
               AND id NOT IN (SELECT id FROM activity_uptime ORDER BY start_at DESC LIMIT ?1)",
            params![UPTIME_MAX],
        )? as i64;
        n.plans = tx.execute(
            "DELETE FROM focus_plans WHERE created_at < ?1",
            params![before],
        )? as i64;
        tx.commit()?;
        Ok(n)
    }
    pub fn act_totals(&self) -> Result<(ActCounts, Option<i64>), PersistError> {
        let c = self.c();
        let one =
            |sql: &str| -> Result<i64, PersistError> { Ok(c.query_row(sql, [], |r| r.get(0))?) };
        let counts = ActCounts {
            events: one("SELECT COUNT(*) FROM activity_events")?,
            focus_sessions: one("SELECT COUNT(*) FROM focus_sessions")?,
            app_intervals: one("SELECT COUNT(*) FROM app_intervals")?,
            uptime: one("SELECT COUNT(*) FROM activity_uptime")?,
            plans: one("SELECT COUNT(*) FROM focus_plans")?,
        };
        let oldest: Option<i64> = c.query_row(
            "SELECT MIN(x) FROM (SELECT MIN(at) AS x FROM activity_events UNION ALL SELECT MIN(started_at) FROM focus_sessions
               UNION ALL SELECT MIN(start_at) FROM app_intervals UNION ALL SELECT MIN(start_at) FROM activity_uptime)",
            [],
            |r| r.get(0),
        )?;
        Ok((counts, oldest))
    }

    // ── read-only views of other engines' own history (no copies) ──
    pub fn src_ai(&self, from: i64, to: i64, limit: u32) -> Result<Vec<SourceSpan>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, COALESCE(started_at, first_seen), ended_at, project_id, provider, state, user_state, last_event
             FROM ai_sessions WHERE COALESCE(started_at, first_seen) < ?2 AND COALESCE(ended_at, last_event) >= ?1
             ORDER BY 2 LIMIT ?3",
        )?;
        let rows = st
            .query_map(params![from, to, limit], |r| {
                let end: Option<i64> = r.get(2)?;
                let last: i64 = r.get(7)?;
                let state: String = r.get(5)?;
                Ok(SourceSpan {
                    id: r.get(0)?,
                    start: r.get(1)?,
                    // an ended session has its end; an open one only up to the last verified event
                    end: Some(end.unwrap_or(last)),
                    project_id: r.get(3)?,
                    workspace_id: None,
                    subject: r.get(4)?,
                    state,
                    extra: r.get(6)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn src_workspaces(
        &self,
        from: i64,
        to: i64,
        limit: u32,
    ) -> Result<Vec<SourceSpan>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT a.id, a.started_at, a.finished_at, w.project_id, a.workspace_id, w.name, a.result, a.kind
             FROM workspace_activations a JOIN workspaces w ON w.id = a.workspace_id
             WHERE a.started_at < ?2 AND a.finished_at >= ?1 ORDER BY a.started_at LIMIT ?3",
        )?;
        let rows = st
            .query_map(params![from, to, limit], |r| {
                Ok(SourceSpan {
                    id: format!("wa{}", r.get::<_, i64>(0)?),
                    start: r.get(1)?,
                    end: Some(r.get(2)?),
                    project_id: r.get(3)?,
                    workspace_id: Some(r.get(4)?),
                    subject: r.get(5)?,
                    state: r.get(6)?,
                    extra: r.get(7)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn src_storage(
        &self,
        from: i64,
        to: i64,
        limit: u32,
    ) -> Result<Vec<SourceSpan>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT s.id, s.started_at, s.finished_at, r.project_id, r.kind, s.state
             FROM storage_scans s JOIN storage_roots r ON r.id = s.root_id
             WHERE s.started_at < ?2 AND s.finished_at >= ?1 ORDER BY s.started_at LIMIT ?3",
        )?;
        let rows = st
            .query_map(params![from, to, limit], |r| {
                Ok(SourceSpan {
                    id: format!("ss{}", r.get::<_, i64>(0)?),
                    start: r.get(1)?,
                    end: Some(r.get(2)?),
                    project_id: r.get(3)?,
                    workspace_id: None,
                    subject: r.get(4)?,
                    state: r.get(5)?,
                    extra: None,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn src_automation(
        &self,
        from: i64,
        to: i64,
        limit: u32,
    ) -> Result<Vec<SourceSpan>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, started_at, ended_at, workflow_name, status, origin, workflow_id
             FROM automation_runs WHERE started_at < ?2 AND COALESCE(ended_at, started_at) >= ?1
             ORDER BY started_at LIMIT ?3",
        )?;
        let rows = st
            .query_map(params![from, to, limit], |r| {
                Ok(SourceSpan {
                    id: r.get(0)?,
                    start: r.get(1)?,
                    end: r.get(2)?,
                    project_id: None,
                    workspace_id: None,
                    subject: r.get(3)?,
                    state: r.get(4)?,
                    extra: Some(format!(
                        "{}:{}",
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?
                    )),
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
}
