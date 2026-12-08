//! Personal Intelligence records (schema v12, Phase 18). Storage only: `s-intelligence` validates every document it
//! reads back and decides what may be stored (no secrets, no document bodies, nothing the user did not write or
//! approve except clearly marked suggestions). Every table is bounded here as a last line of defence.
use crate::{Db, PersistError};
use rusqlite::{OptionalExtension, params};

/// Hard caps (the engine enforces its own, lower limits first).
pub const MEMORIES_MAX: i64 = 2000;
pub const HISTORY_MAX: i64 = 2000;
pub const GOALS_MAX: i64 = 200;
pub const DISMISSALS_MAX: i64 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryRow {
    pub id: String,
    pub category: String,
    /// "active" | "suggested"
    pub state: String,
    pub project_id: Option<String>,
    pub updated_at: i64,
    pub json: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    pub memory_id: String,
    pub action: String,
    pub at: i64,
}

impl Db {
    // ── memories ──
    pub fn intel_mem_put(&self, r: &MemoryRow) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO intel_memories (id, category, state, project_id, updated_at, json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET category = excluded.category, state = excluded.state,
               project_id = excluded.project_id, updated_at = excluded.updated_at, json = excluded.json",
            params![r.id, r.category, r.state, r.project_id, r.updated_at, r.json],
        )?;
        Ok(())
    }
    pub fn intel_mem_get(&self, id: &str) -> Result<Option<MemoryRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT id, category, state, project_id, updated_at, json FROM intel_memories WHERE id = ?1",
                params![id],
                row,
            )
            .optional()?)
    }
    /// Newest first, bounded.
    pub fn intel_mem_list(&self) -> Result<Vec<MemoryRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, category, state, project_id, updated_at, json FROM intel_memories
             ORDER BY updated_at DESC LIMIT ?1",
        )?;
        let rows = st
            .query_map(params![MEMORIES_MAX], row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn intel_mem_count(&self) -> Result<i64, PersistError> {
        Ok(self
            .c()
            .query_row("SELECT COUNT(*) FROM intel_memories", [], |r| r.get(0))?)
    }
    pub fn intel_mem_delete(&self, id: &str) -> Result<usize, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM intel_memories WHERE id = ?1", params![id])?)
    }
    /// Approximate bytes held by the intelligence tables (documents only).
    pub fn intel_bytes(&self) -> Result<i64, PersistError> {
        Ok(self.c().query_row(
            "SELECT COALESCE((SELECT SUM(length(json)) FROM intel_memories), 0)
                  + COALESCE((SELECT SUM(length(json)) FROM intel_goals), 0)
                  + COALESCE((SELECT SUM(length(value)) FROM intel_settings), 0)
                  + COALESCE((SELECT COUNT(*) * 40 FROM intel_history), 0)",
            [],
            |r| r.get(0),
        )?)
    }

    // ── history (actions and times only) ──
    pub fn intel_hist_add(
        &self,
        memory_id: &str,
        action: &str,
        at: i64,
    ) -> Result<(), PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO intel_history (memory_id, action, at) VALUES (?1, ?2, ?3)",
            params![memory_id, action, at],
        )?;
        c.execute(
            "DELETE FROM intel_history WHERE seq <= (SELECT seq FROM intel_history ORDER BY seq DESC LIMIT 1 OFFSET ?1)",
            params![HISTORY_MAX],
        )?;
        Ok(())
    }
    pub fn intel_hist_list(&self, limit: u32) -> Result<Vec<HistoryRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT memory_id, action, at FROM intel_history ORDER BY seq DESC LIMIT ?1",
        )?;
        let rows = st
            .query_map(params![limit.min(HISTORY_MAX as u32)], |r| {
                Ok(HistoryRow {
                    memory_id: r.get(0)?,
                    action: r.get(1)?,
                    at: r.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn intel_hist_clear(&self) -> Result<usize, PersistError> {
        Ok(self.c().execute("DELETE FROM intel_history", [])?)
    }

    // ── goals ──
    pub fn intel_goal_put(&self, id: &str, json: &str, at: i64) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO intel_goals (id, json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
            params![id, json, at],
        )?;
        Ok(())
    }
    pub fn intel_goal_list(&self) -> Result<Vec<(String, String)>, PersistError> {
        let c = self.c();
        let mut st =
            c.prepare("SELECT id, json FROM intel_goals ORDER BY updated_at DESC LIMIT ?1")?;
        let rows = st
            .query_map(params![GOALS_MAX], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn intel_goal_count(&self) -> Result<i64, PersistError> {
        Ok(self
            .c()
            .query_row("SELECT COUNT(*) FROM intel_goals", [], |r| r.get(0))?)
    }
    pub fn intel_goal_delete(&self, id: &str) -> Result<usize, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM intel_goals WHERE id = ?1", params![id])?)
    }

    // ── recommendation / suggestion dismissals ──
    pub fn intel_dismiss_put(&self, key: &str, until_at: i64) -> Result<(), PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO intel_dismissals (key, until_at, count) VALUES (?1, ?2, 1)
             ON CONFLICT(key) DO UPDATE SET until_at = excluded.until_at, count = count + 1",
            params![key, until_at],
        )?;
        c.execute(
            "DELETE FROM intel_dismissals WHERE key IN
               (SELECT key FROM intel_dismissals ORDER BY until_at DESC LIMIT -1 OFFSET ?1)",
            params![DISMISSALS_MAX],
        )?;
        Ok(())
    }
    pub fn intel_dismiss_list(&self) -> Result<Vec<(String, i64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare("SELECT key, until_at FROM intel_dismissals LIMIT ?1")?;
        let rows = st
            .query_map(params![DISMISSALS_MAX], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn intel_dismiss_clear(&self) -> Result<usize, PersistError> {
        Ok(self.c().execute("DELETE FROM intel_dismissals", [])?)
    }

    // ── settings / profile documents ──
    pub fn intel_set_get(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM intel_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn intel_set_put(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO intel_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
    pub fn intel_set_delete(&self, key: &str) -> Result<usize, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM intel_settings WHERE key = ?1", params![key])?)
    }

    /// Delete every Personal Intelligence record (one transaction). Returns rows removed.
    pub fn intel_wipe(&self) -> Result<usize, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let mut n = 0;
        for t in [
            "intel_memories",
            "intel_history",
            "intel_goals",
            "intel_dismissals",
            "intel_settings",
        ] {
            n += tx.execute(&format!("DELETE FROM {t}"), [])?;
        }
        tx.commit()?;
        Ok(n)
    }
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryRow> {
    Ok(MemoryRow {
        id: r.get(0)?,
        category: r.get(1)?,
        state: r.get(2)?,
        project_id: r.get(3)?,
        updated_at: r.get(4)?,
        json: r.get(5)?,
    })
}
