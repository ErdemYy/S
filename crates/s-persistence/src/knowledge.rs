//! Knowledge records (schema v7, Phase 08) and the derived knowledge index.
//!
//! - **User-authored data** lives in the main database (v7): content-access sources, notes, tags, doc tags and
//!   user links. Doc tags and note → document links are keyed by `(source_id, rel_path)`, so they survive a
//!   re-index or clearing the index.
//! - **Derived data** (document metadata, extracted text, the full-text index, markdown references) lives in a
//!   separate file, `knowledge-index.db`, attached to the same connection as schema `kx`. It can be deleted and
//!   rebuilt at any time; main-database backups (`VACUUM main INTO`) never contain document text. The index runs
//!   with `secure_delete = ON` (freed pages are zeroed) and is checkpointed after removals.
//!
//! Storage only — validation, folding, query building and permissions live in `s-knowledge`. Every statement is
//! parameterised; the FTS expression passed to `MATCH` is bound as a parameter and is built by `s-knowledge`
//! from quoted tokens only.
use crate::{Db, PersistError, now_ms};
use rusqlite::{OptionalExtension, params};
use std::path::Path;

/// Version of the derived index schema (`PRAGMA kx.user_version`). A different version is rebuilt (derived data).
pub const KX_VERSION: i64 = 1;

const KX_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS kx.docs (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id  INTEGER NOT NULL,
    rel_path   TEXT    NOT NULL COLLATE NOCASE,
    name       TEXT    NOT NULL,
    ext        TEXT    NOT NULL,
    kind       TEXT    NOT NULL,
    category   TEXT    NOT NULL,
    size       INTEGER NOT NULL,
    mtime      INTEGER NOT NULL,
    hash       TEXT,
    state      TEXT    NOT NULL,
    text_len   INTEGER NOT NULL DEFAULT 0,
    truncated  INTEGER NOT NULL DEFAULT 0,
    title      TEXT,
    meta       TEXT,
    indexed_at INTEGER,
    seen_at    INTEGER NOT NULL,
    UNIQUE (source_id, rel_path)
);
CREATE INDEX IF NOT EXISTS kx.docs_source ON docs(source_id);
CREATE INDEX IF NOT EXISTS kx.docs_mtime ON docs(mtime);
CREATE TABLE IF NOT EXISTS kx.doc_text (
    doc_id INTEGER PRIMARY KEY,
    text   TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS kx.doc_refs (
    from_doc INTEGER NOT NULL,
    to_doc   INTEGER NOT NULL,
    PRIMARY KEY (from_doc, to_doc)
) WITHOUT ROWID;
CREATE VIRTUAL TABLE IF NOT EXISTS kx.doc_fts USING fts5(
    name, body, content='', contentless_delete=1, tokenize='unicode61 remove_diacritics 2');
CREATE VIRTUAL TABLE IF NOT EXISTS kx.note_fts USING fts5(
    name, body, content='', contentless_delete=1, tokenize='unicode61 remove_diacritics 2');
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KSourceRow {
    pub id: i64,
    pub kind: String,
    pub path: String,
    pub project_id: Option<String>,
    pub scope: String,
    pub added_at: i64,
    pub last_indexed: Option<i64>,
    pub last_result: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KDocRow {
    pub id: i64,
    pub source_id: i64,
    pub rel_path: String,
    pub name: String,
    pub ext: String,
    pub kind: String,
    pub category: String,
    pub size: i64,
    pub mtime: i64,
    pub hash: Option<String>,
    pub state: String,
    pub text_len: i64,
    pub truncated: bool,
    pub title: Option<String>,
    pub meta: Option<String>,
    pub indexed_at: Option<i64>,
    pub seen_at: i64,
}

/// Metadata of a discovered file (no content).
#[derive(Debug, Clone)]
pub struct KDocMeta<'a> {
    pub source_id: i64,
    pub rel_path: &'a str,
    pub name: &'a str,
    pub ext: &'a str,
    pub kind: &'a str,
    pub category: &'a str,
    pub size: i64,
    pub mtime: i64,
}

/// Result of extracting one document. `text`/`fold` are `None` when nothing may be stored (unsupported,
/// protected, sensitive, failed …); the previous text and index rows are then removed.
#[derive(Debug, Clone)]
pub struct KDocContent<'a> {
    pub state: &'a str,
    pub hash: Option<&'a str>,
    pub text: Option<&'a str>,
    /// folded (search form) of `name` and `text`, same order
    pub fold: Option<(&'a str, &'a str)>,
    pub truncated: bool,
    pub title: Option<&'a str>,
    pub meta: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KNoteRow {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub project_id: Option<String>,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KLinkRow {
    pub id: i64,
    pub note_id: i64,
    pub target_note: Option<i64>,
    pub target_source: Option<i64>,
    pub target_path: Option<String>,
    pub created_at: i64,
}

/// Filters for a document search or listing (all optional; `None` = any).
#[derive(Debug, Clone, Default)]
pub struct KFilter<'a> {
    pub project_id: Option<&'a str>,
    pub kind: Option<&'a str>,
    pub source_id: Option<i64>,
    pub tag: Option<&'a str>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub state: Option<&'a str>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KIndexStats {
    pub docs: i64,
    pub indexed: i64,
    pub failed: i64,
    pub text_bytes: i64,
    pub file_bytes: i64,
}

const SRC_COLS: &str = "id, kind, path, project_id, scope, added_at, last_indexed, last_result";
fn src_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<KSourceRow> {
    Ok(KSourceRow {
        id: r.get(0)?,
        kind: r.get(1)?,
        path: r.get(2)?,
        project_id: r.get(3)?,
        scope: r.get(4)?,
        added_at: r.get(5)?,
        last_indexed: r.get(6)?,
        last_result: r.get(7)?,
    })
}

const DOC_COLS: &str = "d.id, d.source_id, d.rel_path, d.name, d.ext, d.kind, d.category, d.size, d.mtime, d.hash, d.state, d.text_len, d.truncated, d.title, d.meta, d.indexed_at, d.seen_at";
fn doc_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<KDocRow> {
    Ok(KDocRow {
        id: r.get(0)?,
        source_id: r.get(1)?,
        rel_path: r.get(2)?,
        name: r.get(3)?,
        ext: r.get(4)?,
        kind: r.get(5)?,
        category: r.get(6)?,
        size: r.get(7)?,
        mtime: r.get(8)?,
        hash: r.get(9)?,
        state: r.get(10)?,
        text_len: r.get(11)?,
        truncated: r.get::<_, i64>(12)? != 0,
        title: r.get(13)?,
        meta: r.get(14)?,
        indexed_at: r.get(15)?,
        seen_at: r.get(16)?,
    })
}

const NOTE_COLS: &str = "id, title, body, project_id, favorite, created_at, updated_at";
fn note_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<KNoteRow> {
    Ok(KNoteRow {
        id: r.get(0)?,
        title: r.get(1)?,
        body: r.get(2)?,
        project_id: r.get(3)?,
        favorite: r.get::<_, i64>(4)? != 0,
        created_at: r.get(5)?,
        updated_at: r.get(6)?,
    })
}

/// Shared WHERE fragment for document filters. Parameters ?2…?8 (see `filter_params`).
const DOC_FILTER: &str = "(?2 IS NULL OR s.project_id = ?2)
    AND (?3 IS NULL OR d.kind = ?3)
    AND (?4 IS NULL OR d.source_id = ?4)
    AND (?5 IS NULL OR d.mtime >= ?5)
    AND (?6 IS NULL OR d.mtime <= ?6)
    AND (?7 IS NULL OR EXISTS (SELECT 1 FROM knowledge_doc_tags t JOIN knowledge_tags g ON g.id = t.tag_id
         WHERE t.source_id = d.source_id AND t.rel_path = d.rel_path AND g.name = ?7))
    AND (?8 IS NULL OR d.state = ?8)";

impl Db {
    // ── derived index (kx) ──

    /// Attach (create if missing) the derived index at `path`. Returns `true` when the index was (re)created
    /// empty — the caller then rebuilds the note index. A file from a newer S or one that is not a database is
    /// left untouched and an error is returned (knowledge search is then unavailable).
    pub fn kx_attach(&self, path: &Path) -> Result<bool, PersistError> {
        let c = self.c();
        let attached: bool = c
            .query_row(
                "SELECT count(*) FROM pragma_database_list WHERE name = 'kx'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)?;
        if attached {
            return Ok(false);
        }
        c.execute("ATTACH DATABASE ?1 AS kx", params![path.to_string_lossy()])
            .map_err(|e| PersistError::Open(e.to_string()))?;
        let setup = || -> Result<bool, PersistError> {
            let v: i64 = c
                .query_row("PRAGMA kx.user_version", [], |r| r.get(0))
                .map_err(|e| PersistError::Open(e.to_string()))?;
            if v > KX_VERSION {
                return Err(PersistError::NewerSchema {
                    found: v,
                    supported: KX_VERSION,
                });
            }
            // synchronous is per schema: an ATTACHed database does not inherit the main connection's NORMAL and would
            // fsync on every per-document commit. NORMAL in WAL mode cannot corrupt; a crash loses at most the last
            // commits of this derived, rebuildable index (the next run re-reads them).
            c.execute_batch(
                "PRAGMA kx.journal_mode = WAL; PRAGMA kx.synchronous = NORMAL; PRAGMA kx.secure_delete = ON;",
            )?;
            let fresh = v < KX_VERSION;
            if fresh {
                // derived data only: an older index is rebuilt from scratch
                c.execute_batch(
                    "DROP TABLE IF EXISTS kx.doc_fts; DROP TABLE IF EXISTS kx.note_fts;
                     DROP TABLE IF EXISTS kx.doc_refs; DROP TABLE IF EXISTS kx.doc_text;
                     DROP TABLE IF EXISTS kx.docs;",
                )?;
                c.execute_batch(KX_SCHEMA)?;
                c.pragma_update(Some("kx"), "user_version", KX_VERSION)?;
            }
            Ok(fresh)
        };
        match setup() {
            Ok(f) => Ok(f),
            Err(e) => {
                let _ = c.execute("DETACH DATABASE kx", []);
                Err(e)
            }
        }
    }

    pub fn kx_attached(&self) -> bool {
        self.c()
            .query_row(
                "SELECT count(*) FROM pragma_database_list WHERE name = 'kx'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    /// Size of the index file in bytes (page_count × page_size).
    pub fn kx_size(&self) -> Result<i64, PersistError> {
        let c = self.c();
        let pc: i64 = c.query_row("PRAGMA kx.page_count", [], |r| r.get(0))?;
        let ps: i64 = c.query_row("PRAGMA kx.page_size", [], |r| r.get(0))?;
        Ok(pc * ps)
    }

    /// Fold pending WAL frames into the index file and truncate the WAL (after removals).
    pub fn kx_checkpoint(&self) {
        let _ = self
            .c()
            .query_row("PRAGMA kx.wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    }

    pub fn kx_stats(&self) -> Result<KIndexStats, PersistError> {
        Ok(self.c().query_row(
            "SELECT count(*),
                    coalesce(sum(state = 'indexed'), 0),
                    coalesce(sum(state IN ('corrupt', 'failed', 'timeout', 'denied')), 0),
                    coalesce(sum(text_len), 0),
                    coalesce(sum(size), 0)
             FROM kx.docs",
            [],
            |r| {
                Ok(KIndexStats {
                    docs: r.get(0)?,
                    indexed: r.get(1)?,
                    failed: r.get(2)?,
                    text_bytes: r.get(3)?,
                    file_bytes: r.get(4)?,
                })
            },
        )?)
    }

    pub fn kx_source_stats(&self, source_id: i64) -> Result<KIndexStats, PersistError> {
        Ok(self.c().query_row(
            "SELECT count(*),
                    coalesce(sum(state = 'indexed'), 0),
                    coalesce(sum(state IN ('corrupt', 'failed', 'timeout', 'denied')), 0),
                    coalesce(sum(text_len), 0),
                    coalesce(sum(size), 0)
             FROM kx.docs WHERE source_id = ?1",
            params![source_id],
            |r| {
                Ok(KIndexStats {
                    docs: r.get(0)?,
                    indexed: r.get(1)?,
                    failed: r.get(2)?,
                    text_bytes: r.get(3)?,
                    file_bytes: r.get(4)?,
                })
            },
        )?)
    }

    /// Delete every derived row (documents, text, references, both FTS indexes) and compact the index file.
    /// Sources, notes, tags and links stay. Returns the number of documents removed.
    pub fn kx_clear(&self) -> Result<usize, PersistError> {
        let c = self.c();
        let n: i64 = c.query_row("SELECT count(*) FROM kx.docs", [], |r| r.get(0))?;
        c.execute_batch(
            "BEGIN IMMEDIATE;
             DELETE FROM kx.doc_refs; DELETE FROM kx.doc_text; DELETE FROM kx.docs;
             INSERT INTO kx.doc_fts(doc_fts) VALUES ('delete-all');
             INSERT INTO kx.note_fts(note_fts) VALUES ('delete-all');
             UPDATE knowledge_sources SET last_indexed = NULL, last_result = NULL;
             COMMIT;",
        )?;
        c.execute_batch("VACUUM kx;")?;
        drop(c);
        self.kx_checkpoint();
        Ok(n as usize)
    }

    // ── sources (main) ──
    pub fn k_source_add(
        &self,
        kind: &str,
        path: &str,
        project_id: Option<&str>,
        scope: &str,
    ) -> Result<i64, PersistError> {
        let c = self.c();
        if let Some(id) = c
            .query_row(
                "SELECT id FROM knowledge_sources WHERE path = ?1 AND scope = ?2",
                params![path, scope],
                |r| r.get(0),
            )
            .optional()?
        {
            return Ok(id);
        }
        c.execute(
            "INSERT INTO knowledge_sources (kind, path, project_id, scope, added_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kind, path, project_id, scope, now_ms()],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn k_sources(&self) -> Result<Vec<KSourceRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {SRC_COLS} FROM knowledge_sources ORDER BY id"
        ))?;
        let rows = st.query_map([], src_row)?.collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn k_source(&self, id: i64) -> Result<Option<KSourceRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {SRC_COLS} FROM knowledge_sources WHERE id = ?1"),
                params![id],
                src_row,
            )
            .optional()?)
    }

    pub fn k_source_set_result(&self, id: i64, at: i64, result: &str) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE knowledge_sources SET last_indexed = ?2, last_result = ?3 WHERE id = ?1",
            params![id, at, result],
        )?;
        Ok(())
    }

    /// Revoke a source: its derived rows (documents, text, references, FTS entries) are deleted, the FTS index is
    /// optimised (rewritten without the deleted entries), the WAL is truncated, then the source row goes (its doc
    /// tags and note → document links cascade). Returns the number of documents removed.
    pub fn k_source_remove(&self, id: i64) -> Result<usize, PersistError> {
        let n = if self.kx_attached() {
            let c = self.c();
            let tx = c.unchecked_transaction()?;
            tx.execute(
                "DELETE FROM kx.doc_fts WHERE rowid IN (SELECT id FROM kx.docs WHERE source_id = ?1)",
                params![id],
            )?;
            tx.execute(
                "DELETE FROM kx.doc_refs WHERE from_doc IN (SELECT id FROM kx.docs WHERE source_id = ?1)
                    OR to_doc IN (SELECT id FROM kx.docs WHERE source_id = ?1)",
                params![id],
            )?;
            tx.execute(
                "DELETE FROM kx.doc_text WHERE doc_id IN (SELECT id FROM kx.docs WHERE source_id = ?1)",
                params![id],
            )?;
            let n = tx.execute("DELETE FROM kx.docs WHERE source_id = ?1", params![id])?;
            tx.commit()?;
            c.execute("INSERT INTO kx.doc_fts(doc_fts) VALUES ('optimize')", [])?;
            n
        } else {
            0
        };
        self.kx_checkpoint();
        self.c()
            .execute("DELETE FROM knowledge_sources WHERE id = ?1", params![id])?;
        Ok(n)
    }

    // ── documents (kx) ──

    /// Insert or update a document's metadata (never its content). Returns `(id, changed)` where `changed` is
    /// true for a new document or when size/mtime differ from the stored row.
    pub fn kx_doc_upsert(&self, m: &KDocMeta<'_>) -> Result<(i64, bool), PersistError> {
        let c = self.c();
        let now = now_ms();
        let existing: Option<(i64, i64, i64, String)> = c
            .query_row(
                "SELECT id, size, mtime, state FROM kx.docs WHERE source_id = ?1 AND rel_path = ?2",
                params![m.source_id, m.rel_path],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        match existing {
            Some((id, size, mtime, state)) => {
                let changed = size != m.size || mtime != m.mtime || state == "missing";
                c.execute(
                    "UPDATE kx.docs SET name = ?2, ext = ?3, kind = ?4, category = ?5, size = ?6, mtime = ?7, seen_at = ?8
                     WHERE id = ?1",
                    params![id, m.name, m.ext, m.kind, m.category, m.size, m.mtime, now],
                )?;
                Ok((id, changed))
            }
            None => {
                c.execute(
                    "INSERT INTO kx.docs (source_id, rel_path, name, ext, kind, category, size, mtime, state, seen_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9)",
                    params![m.source_id, m.rel_path, m.name, m.ext, m.kind, m.category, m.size, m.mtime, now],
                )?;
                Ok((c.last_insert_rowid(), true))
            }
        }
    }

    /// Store the extraction result of one document in one transaction (metadata state, text, FTS row).
    pub fn kx_doc_set_content(&self, id: i64, x: &KDocContent<'_>) -> Result<(), PersistError> {
        let c = self.c();
        let tx = c.unchecked_transaction()?;
        tx.execute("DELETE FROM kx.doc_fts WHERE rowid = ?1", params![id])?;
        tx.execute("DELETE FROM kx.doc_text WHERE doc_id = ?1", params![id])?;
        let len = x.text.map(|t| t.len() as i64).unwrap_or(0); // UTF-8 bytes (index budget unit)
        if let (Some(t), Some((fname, fbody))) = (x.text, x.fold) {
            tx.execute(
                "INSERT INTO kx.doc_text (doc_id, text) VALUES (?1, ?2)",
                params![id, t],
            )?;
            tx.execute(
                "INSERT INTO kx.doc_fts (rowid, name, body) VALUES (?1, ?2, ?3)",
                params![id, fname, fbody],
            )?;
        }
        tx.execute(
            "UPDATE kx.docs SET state = ?2, hash = ?3, text_len = ?4, truncated = ?5, title = ?6, meta = ?7, indexed_at = ?8
             WHERE id = ?1",
            params![id, x.state, x.hash, len, x.truncated as i64, x.title, x.meta, now_ms()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Same content (hash unchanged after a metadata change): keep text, refresh state timestamp only.
    pub fn kx_doc_touch(&self, id: i64) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE kx.docs SET indexed_at = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        Ok(())
    }

    /// Documents of `source_id` not seen since `since` become `missing`; their text and index rows are removed
    /// (the row stays so links and tags show a missing target). Returns how many were marked.
    pub fn kx_mark_missing(&self, source_id: i64, since: i64) -> Result<usize, PersistError> {
        let c = self.c();
        let tx = c.unchecked_transaction()?;
        let sel =
            "SELECT id FROM kx.docs WHERE source_id = ?1 AND seen_at < ?2 AND state <> 'missing'";
        tx.execute(
            &format!("DELETE FROM kx.doc_fts WHERE rowid IN ({sel})"),
            params![source_id, since],
        )?;
        tx.execute(
            &format!("DELETE FROM kx.doc_text WHERE doc_id IN ({sel})"),
            params![source_id, since],
        )?;
        tx.execute(
            &format!("DELETE FROM kx.doc_refs WHERE from_doc IN ({sel})"),
            params![source_id, since],
        )?;
        let n = tx.execute(
            "UPDATE kx.docs SET state = 'missing', text_len = 0, truncated = 0
             WHERE source_id = ?1 AND seen_at < ?2 AND state <> 'missing'",
            params![source_id, since],
        )?;
        tx.commit()?;
        Ok(n)
    }

    pub fn kx_doc(&self, id: i64) -> Result<Option<KDocRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {DOC_COLS} FROM kx.docs d WHERE d.id = ?1"),
                params![id],
                doc_row,
            )
            .optional()?)
    }

    pub fn kx_doc_by_path(
        &self,
        source_id: i64,
        rel_path: &str,
    ) -> Result<Option<KDocRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!(
                    "SELECT {DOC_COLS} FROM kx.docs d WHERE d.source_id = ?1 AND d.rel_path = ?2"
                ),
                params![source_id, rel_path],
                doc_row,
            )
            .optional()?)
    }

    pub fn kx_doc_text(&self, id: i64) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT text FROM kx.doc_text WHERE doc_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Filtered, sorted page of documents. `sort`: `name` · `mtime` · `size` (descending except name).
    pub fn kx_docs(
        &self,
        f: &KFilter<'_>,
        sort: &str,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<KDocRow>, i64), PersistError> {
        let order = match sort {
            "name" => "d.name COLLATE NOCASE ASC",
            "size" => "d.size DESC",
            _ => "d.mtime DESC",
        };
        let c = self.c();
        let total: i64 = c.query_row(
            &format!(
                "SELECT count(*) FROM kx.docs d JOIN knowledge_sources s ON s.id = d.source_id
                 WHERE ?1 IS NULL AND {DOC_FILTER}"
            ),
            params![
                Option::<i64>::None,
                f.project_id,
                f.kind,
                f.source_id,
                f.from,
                f.to,
                f.tag,
                f.state
            ],
            |r| r.get(0),
        )?;
        let mut st = c.prepare(&format!(
            "SELECT {DOC_COLS} FROM kx.docs d JOIN knowledge_sources s ON s.id = d.source_id
             WHERE ?1 IS NULL AND {DOC_FILTER} ORDER BY {order}, d.id LIMIT ?9 OFFSET ?10"
        ))?;
        let rows = st
            .query_map(
                params![
                    Option::<i64>::None,
                    f.project_id,
                    f.kind,
                    f.source_id,
                    f.from,
                    f.to,
                    f.tag,
                    f.state,
                    limit,
                    offset
                ],
                doc_row,
            )?
            .collect::<Result<_, _>>()?;
        Ok((rows, total))
    }

    /// Full-text search over documents: `(doc id, bm25 score)` best first (lower = better), at most `cap` rows.
    /// `expr` is an FTS5 expression built from quoted tokens by `s-knowledge`; it is bound, never concatenated.
    pub fn kx_search_docs(
        &self,
        expr: &str,
        f: &KFilter<'_>,
        cap: i64,
    ) -> Result<Vec<(i64, f64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT d.id, bm25(doc_fts, 6.0, 1.0) AS score
             FROM kx.doc_fts JOIN kx.docs d ON d.id = doc_fts.rowid
             JOIN knowledge_sources s ON s.id = d.source_id
             WHERE doc_fts MATCH ?1 AND {DOC_FILTER}
             ORDER BY score LIMIT ?9"
        ))?;
        let rows = st
            .query_map(
                params![
                    expr,
                    f.project_id,
                    f.kind,
                    f.source_id,
                    f.from,
                    f.to,
                    f.tag,
                    f.state,
                    cap
                ],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Full-text search over notes (project/tag/date filters apply; kind/source do not).
    pub fn kx_search_notes(
        &self,
        expr: &str,
        f: &KFilter<'_>,
        cap: i64,
    ) -> Result<Vec<(i64, f64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT n.id, bm25(note_fts, 6.0, 1.0) AS score
             FROM kx.note_fts JOIN knowledge_notes n ON n.id = note_fts.rowid
             WHERE note_fts MATCH ?1 AND n.trashed_at IS NULL
               AND (?2 IS NULL OR n.project_id = ?2)
               AND (?3 IS NULL OR n.updated_at >= ?3)
               AND (?4 IS NULL OR n.updated_at <= ?4)
               AND (?5 IS NULL OR EXISTS (SELECT 1 FROM knowledge_note_tags t JOIN knowledge_tags g ON g.id = t.tag_id
                    WHERE t.note_id = n.id AND g.name = ?5))
             ORDER BY score LIMIT ?6",
        )?;
        let rows = st
            .query_map(params![expr, f.project_id, f.from, f.to, f.tag, cap], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Replace the outgoing markdown references of `from` (targets are verified documents of the same source).
    pub fn kx_set_refs(&self, from: i64, to: &[i64]) -> Result<(), PersistError> {
        let c = self.c();
        let tx = c.unchecked_transaction()?;
        tx.execute("DELETE FROM kx.doc_refs WHERE from_doc = ?1", params![from])?;
        for t in to {
            if *t != from {
                tx.execute(
                    "INSERT OR IGNORE INTO kx.doc_refs (from_doc, to_doc) VALUES (?1, ?2)",
                    params![from, t],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// All document references `(from, to)` (bounded by the caller's graph limits).
    pub fn kx_refs(&self) -> Result<Vec<(i64, i64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare("SELECT from_doc, to_doc FROM kx.doc_refs")?;
        let rows = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn kx_refs_of(&self, id: i64) -> Result<(Vec<i64>, Vec<i64>), PersistError> {
        let c = self.c();
        let mut out = c.prepare("SELECT to_doc FROM kx.doc_refs WHERE from_doc = ?1")?;
        let o = out
            .query_map(params![id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut inc = c.prepare("SELECT from_doc FROM kx.doc_refs WHERE to_doc = ?1")?;
        let i = inc
            .query_map(params![id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok((o, i))
    }

    // ── notes (main) + note index (kx) ──
    pub fn k_note_create(
        &self,
        title: &str,
        body: &str,
        project_id: Option<&str>,
        favorite: bool,
    ) -> Result<i64, PersistError> {
        let c = self.c();
        let now = now_ms();
        c.execute(
            "INSERT INTO knowledge_notes (title, body, project_id, favorite, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![title, body, project_id, favorite as i64, now],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn k_note_update(
        &self,
        id: i64,
        title: &str,
        body: &str,
        project_id: Option<&str>,
        favorite: bool,
    ) -> Result<bool, PersistError> {
        Ok(self.c().execute(
            "UPDATE knowledge_notes SET title = ?2, body = ?3, project_id = ?4, favorite = ?5, updated_at = ?6, revision = revision + 1 WHERE id = ?1 AND trashed_at IS NULL",
            params![id, title, body, project_id, favorite as i64, now_ms()],
        )? == 1)
    }

    pub fn k_note_set_favorite(&self, id: i64, favorite: bool) -> Result<bool, PersistError> {
        Ok(self.c().execute(
            "UPDATE knowledge_notes SET favorite = ?2 WHERE id = ?1",
            params![id, favorite as i64],
        )? == 1)
    }

    /// Delete S's own note record (tags and links cascade; its index row is removed). Never touches files.
    pub fn k_note_delete(&self, id: i64) -> Result<bool, PersistError> {
        let attached = self.kx_attached();
        let c = self.c();
        if attached {
            c.execute("DELETE FROM kx.note_fts WHERE rowid = ?1", params![id])?;
        }
        Ok(c.execute("DELETE FROM knowledge_notes WHERE id = ?1", params![id])? == 1)
    }

    pub fn k_note(&self, id: i64) -> Result<Option<KNoteRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {NOTE_COLS} FROM knowledge_notes WHERE id = ?1 AND trashed_at IS NULL"),
                params![id],
                note_row,
            )
            .optional()?)
    }

    /// Notes, newest first (bounded by `limit`).
    pub fn k_notes(
        &self,
        project_id: Option<&str>,
        favorite: Option<bool>,
        tag: Option<&str>,
        limit: i64,
    ) -> Result<Vec<KNoteRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {NOTE_COLS} FROM knowledge_notes n
             WHERE n.trashed_at IS NULL AND (?1 IS NULL OR n.project_id = ?1) AND (?2 IS NULL OR n.favorite = ?2)
               AND (?3 IS NULL OR EXISTS (SELECT 1 FROM knowledge_note_tags t JOIN knowledge_tags g ON g.id = t.tag_id
                    WHERE t.note_id = n.id AND g.name = ?3))
             ORDER BY n.updated_at DESC, n.id DESC LIMIT ?4"
        ))?;
        let rows = st
            .query_map(
                params![project_id, favorite.map(|f| f as i64), tag, limit],
                note_row,
            )?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn k_note_count(&self) -> Result<i64, PersistError> {
        Ok(self
            .c()
            .query_row("SELECT count(*) FROM knowledge_notes WHERE trashed_at IS NULL", [], |r| r.get(0))?)
    }

    /// Replace the index row of a note (folded title/body). No-op without an attached index.
    pub fn kx_note_index(&self, id: i64, fname: &str, fbody: &str) -> Result<(), PersistError> {
        if !self.kx_attached() {
            return Ok(());
        }
        let c = self.c();
        c.execute("DELETE FROM kx.note_fts WHERE rowid = ?1", params![id])?;
        c.execute(
            "INSERT INTO kx.note_fts (rowid, name, body) VALUES (?1, ?2, ?3)",
            params![id, fname, fbody],
        )?;
        Ok(())
    }

    // ── tags ──
    fn tag_id(c: &rusqlite::Connection, name: &str) -> rusqlite::Result<i64> {
        c.execute(
            "INSERT OR IGNORE INTO knowledge_tags (name) VALUES (?1)",
            params![name],
        )?;
        c.query_row(
            "SELECT id FROM knowledge_tags WHERE name = ?1",
            params![name],
            |r| r.get(0),
        )
    }

    pub fn k_note_set_tags(&self, note_id: i64, tags: &[String]) -> Result<(), PersistError> {
        let c = self.c();
        let tx = c.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM knowledge_note_tags WHERE note_id = ?1",
            params![note_id],
        )?;
        for t in tags {
            let id = Self::tag_id(&tx, t)?;
            tx.execute(
                "INSERT OR IGNORE INTO knowledge_note_tags (note_id, tag_id) VALUES (?1, ?2)",
                params![note_id, id],
            )?;
        }
        tx.execute(
            "DELETE FROM knowledge_tags WHERE id NOT IN (SELECT tag_id FROM knowledge_note_tags)
               AND id NOT IN (SELECT tag_id FROM knowledge_doc_tags)",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn k_doc_set_tags(
        &self,
        source_id: i64,
        rel_path: &str,
        tags: &[String],
    ) -> Result<(), PersistError> {
        let c = self.c();
        let tx = c.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM knowledge_doc_tags WHERE source_id = ?1 AND rel_path = ?2",
            params![source_id, rel_path],
        )?;
        for t in tags {
            let id = Self::tag_id(&tx, t)?;
            tx.execute(
                "INSERT OR IGNORE INTO knowledge_doc_tags (source_id, rel_path, tag_id) VALUES (?1, ?2, ?3)",
                params![source_id, rel_path, id],
            )?;
        }
        tx.execute(
            "DELETE FROM knowledge_tags WHERE id NOT IN (SELECT tag_id FROM knowledge_note_tags)
               AND id NOT IN (SELECT tag_id FROM knowledge_doc_tags)",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn k_note_tags(&self, note_id: i64) -> Result<Vec<String>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT g.name FROM knowledge_note_tags t JOIN knowledge_tags g ON g.id = t.tag_id
             WHERE t.note_id = ?1 ORDER BY g.name COLLATE NOCASE",
        )?;
        let rows = st
            .query_map(params![note_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    pub fn k_doc_tags(&self, source_id: i64, rel_path: &str) -> Result<Vec<String>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT g.name FROM knowledge_doc_tags t JOIN knowledge_tags g ON g.id = t.tag_id
             WHERE t.source_id = ?1 AND t.rel_path = ?2 ORDER BY g.name COLLATE NOCASE",
        )?;
        let rows = st
            .query_map(params![source_id, rel_path], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// `(tag, notes, documents)` for every tag in use.
    pub fn k_tags(&self) -> Result<Vec<(String, i64, i64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT g.name,
                    (SELECT count(*) FROM knowledge_note_tags t JOIN knowledge_notes n ON n.id = t.note_id WHERE t.tag_id = g.id AND n.trashed_at IS NULL),
                    (SELECT count(*) FROM knowledge_doc_tags t WHERE t.tag_id = g.id)
             FROM knowledge_tags g ORDER BY g.name COLLATE NOCASE",
        )?;
        let rows = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// `(tag, note ids)` and `(tag, (source, rel_path))` pairs for the graph.
    pub fn k_tag_edges(&self) -> Result<KTagEdges, PersistError> {
        let c = self.c();
        let mut a = c.prepare(
            "SELECT g.name, t.note_id FROM knowledge_note_tags t JOIN knowledge_tags g ON g.id = t.tag_id
             JOIN knowledge_notes n ON n.id = t.note_id WHERE n.trashed_at IS NULL",
        )?;
        let notes = a
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut b = c.prepare(
            "SELECT g.name, t.source_id, t.rel_path FROM knowledge_doc_tags t JOIN knowledge_tags g ON g.id = t.tag_id",
        )?;
        let docs = b
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        Ok((notes, docs))
    }

    // ── user links (main) ──
    pub fn k_link_add(
        &self,
        note_id: i64,
        target_note: Option<i64>,
        target_doc: Option<(i64, &str)>,
    ) -> Result<i64, PersistError> {
        let c = self.c();
        let (ts, tp) = match target_doc {
            Some((s, p)) => (Some(s), Some(p)),
            None => (None, None),
        };
        if let Some(id) = c
            .query_row(
                "SELECT id FROM knowledge_links WHERE note_id = ?1 AND ifnull(target_note, 0) = ifnull(?2, 0)
                   AND ifnull(target_source, 0) = ifnull(?3, 0) AND ifnull(target_path, '') = ifnull(?4, '')",
                params![note_id, target_note, ts, tp],
                |r| r.get(0),
            )
            .optional()?
        {
            return Ok(id);
        }
        c.execute(
            "INSERT INTO knowledge_links (note_id, target_note, target_source, target_path, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![note_id, target_note, ts, tp, now_ms()],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn k_link_remove(&self, id: i64) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM knowledge_links WHERE id = ?1", params![id])?
            == 1)
    }

    pub fn k_links(&self) -> Result<Vec<KLinkRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, note_id, target_note, target_source, target_path, created_at FROM knowledge_links ORDER BY id",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(KLinkRow {
                    id: r.get(0)?,
                    note_id: r.get(1)?,
                    target_note: r.get(2)?,
                    target_source: r.get(3)?,
                    target_path: r.get(4)?,
                    created_at: r.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
}

/// `(tag, note id)` pairs and `(tag, source id, rel_path)` triples.
pub type KTagEdges = (Vec<(String, i64)>, Vec<(String, i64, String)>);
