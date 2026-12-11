//! Web Intelligence records (schema v13, Phase 25). Storage only: `s-research` validates every document it reads
//! back. A research is one JSON document plus a small summary for lists; kept page text lives in its own table so it
//! can be turned off, cleared and left out of backups. Every table is bounded here as a last line of defence.
use crate::{Db, PersistError};
use rusqlite::{OptionalExtension, params};

pub const SESSIONS_MAX: i64 = 500;
pub const COLLECTIONS_MAX: i64 = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub id: String,
    pub collection_id: Option<String>,
    pub project_id: Option<String>,
    pub mode: String,
    pub stage: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub summary: String,
    pub json: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionFilter {
    pub collection_id: Option<String>,
    pub project_id: Option<String>,
    pub mode: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionRow {
    pub id: String,
    pub project_id: Option<String>,
    pub updated_at: i64,
    pub json: String,
}

impl Db {
    /// `false`: the limit of kept research is reached (nothing was written).
    pub fn res_session_put(&self, r: &SessionRow) -> Result<bool, PersistError> {
        let c = self.c();
        let exists: bool = c
            .query_row(
                "SELECT 1 FROM research_sessions WHERE id = ?1",
                params![r.id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            let n: i64 = c.query_row("SELECT count(*) FROM research_sessions", [], |x| x.get(0))?;
            if n >= SESSIONS_MAX {
                return Ok(false);
            }
        }
        c.execute(
            "INSERT INTO research_sessions (id, collection_id, project_id, mode, stage, created_at, updated_at, summary, json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET collection_id = excluded.collection_id, project_id = excluded.project_id,
               mode = excluded.mode, stage = excluded.stage, updated_at = excluded.updated_at,
               summary = excluded.summary, json = excluded.json",
            params![
                r.id,
                r.collection_id,
                r.project_id,
                r.mode,
                r.stage,
                r.created_at,
                r.updated_at,
                r.summary,
                r.json
            ],
        )?;
        Ok(true)
    }
    pub fn res_session_get(&self, id: &str) -> Result<Option<SessionRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT id, collection_id, project_id, mode, stage, created_at, updated_at, summary, json
                 FROM research_sessions WHERE id = ?1",
                params![id],
                session_row,
            )
            .optional()?)
    }
    /// Summaries only (no document), newest first.
    pub fn res_session_list(
        &self,
        f: &SessionFilter,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<String>, i64), PersistError> {
        let c = self.c();
        let w = "(?1 IS NULL OR collection_id = ?1) AND (?2 IS NULL OR project_id = ?2) AND (?3 IS NULL OR mode = ?3)";
        let total: i64 = c.query_row(
            &format!("SELECT count(*) FROM research_sessions WHERE {w}"),
            params![f.collection_id, f.project_id, f.mode],
            |x| x.get(0),
        )?;
        let mut st = c.prepare(&format!(
            "SELECT summary FROM research_sessions WHERE {w} ORDER BY updated_at DESC, id LIMIT ?4 OFFSET ?5"
        ))?;
        let rows = st
            .query_map(
                params![
                    f.collection_id,
                    f.project_id,
                    f.mode,
                    limit.clamp(1, 200),
                    offset.max(0)
                ],
                |r| r.get::<_, String>(0),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((rows, total))
    }
    pub fn res_session_ids_before(&self, at: i64) -> Result<Vec<String>, PersistError> {
        let c = self.c();
        let mut st =
            c.prepare("SELECT id FROM research_sessions WHERE updated_at < ?1 LIMIT 1000")?;
        let rows = st
            .query_map(params![at], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn res_session_ids_in(&self, collection_id: &str) -> Result<Vec<String>, PersistError> {
        let c = self.c();
        let mut st =
            c.prepare("SELECT id FROM research_sessions WHERE collection_id = ?1 LIMIT 1000")?;
        let rows = st
            .query_map(params![collection_id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn res_session_delete(&self, id: &str) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM research_sessions WHERE id = ?1", params![id])?
            > 0)
    }
    pub fn res_session_count(&self) -> Result<i64, PersistError> {
        Ok(self
            .c()
            .query_row("SELECT count(*) FROM research_sessions", [], |x| x.get(0))?)
    }

    // ── kept page text ──
    pub fn res_text_put(
        &self,
        session: &str,
        source: &str,
        text: &str,
    ) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO research_texts (session_id, source_id, text) VALUES (?1, ?2, ?3)
             ON CONFLICT(session_id, source_id) DO UPDATE SET text = excluded.text",
            params![session, source, text],
        )?;
        Ok(())
    }
    pub fn res_text_get(
        &self,
        session: &str,
        source: &str,
    ) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT text FROM research_texts WHERE session_id = ?1 AND source_id = ?2",
                params![session, source],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn res_text_delete(&self, session: &str, source: Option<&str>) -> Result<(), PersistError> {
        self.c().execute(
            "DELETE FROM research_texts WHERE session_id = ?1 AND (?2 IS NULL OR source_id = ?2)",
            params![session, source],
        )?;
        Ok(())
    }
    pub fn res_text_clear(&self) -> Result<u64, PersistError> {
        Ok(self.c().execute("DELETE FROM research_texts", [])? as u64)
    }
    pub fn res_text_bytes(&self) -> Result<i64, PersistError> {
        Ok(self.c().query_row(
            "SELECT coalesce(sum(length(CAST(text AS BLOB))), 0) FROM research_texts",
            [],
            |x| x.get(0),
        )?)
    }

    // ── collections ──
    pub fn res_collection_put(&self, r: &CollectionRow) -> Result<bool, PersistError> {
        let c = self.c();
        let exists: bool = c
            .query_row(
                "SELECT 1 FROM research_collections WHERE id = ?1",
                params![r.id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            let n: i64 = c.query_row("SELECT count(*) FROM research_collections", [], |x| {
                x.get(0)
            })?;
            if n >= COLLECTIONS_MAX {
                return Ok(false);
            }
        }
        c.execute(
            "INSERT INTO research_collections (id, project_id, updated_at, json) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET project_id = excluded.project_id, updated_at = excluded.updated_at,
               json = excluded.json",
            params![r.id, r.project_id, r.updated_at, r.json],
        )?;
        Ok(true)
    }
    pub fn res_collection_get(&self, id: &str) -> Result<Option<CollectionRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT id, project_id, updated_at, json FROM research_collections WHERE id = ?1",
                params![id],
                collection_row,
            )
            .optional()?)
    }
    pub fn res_collection_list(&self) -> Result<Vec<CollectionRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, project_id, updated_at, json FROM research_collections ORDER BY updated_at DESC LIMIT 200",
        )?;
        let rows = st
            .query_map([], collection_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    pub fn res_collection_delete(&self, id: &str) -> Result<bool, PersistError> {
        Ok(self.c().execute(
            "DELETE FROM research_collections WHERE id = ?1",
            params![id],
        )? > 0)
    }

    // ── settings ──
    pub fn res_setting(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM research_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn res_setting_put(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO research_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

fn session_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRow> {
    Ok(SessionRow {
        id: r.get(0)?,
        collection_id: r.get(1)?,
        project_id: r.get(2)?,
        mode: r.get(3)?,
        stage: r.get(4)?,
        created_at: r.get(5)?,
        updated_at: r.get(6)?,
        summary: r.get(7)?,
        json: r.get(8)?,
    })
}
fn collection_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<CollectionRow> {
    Ok(CollectionRow {
        id: r.get(0)?,
        project_id: r.get(1)?,
        updated_at: r.get(2)?,
        json: r.get(3)?,
    })
}
