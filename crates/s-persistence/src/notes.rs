//! Note Studio records (schema v15, Phase 27). The note itself is the Phase 08 `knowledge_notes` row (one source of
//! truth for Knowledge, Vision, Research, S Browser and Note Studio); this file holds what Note Studio adds: places,
//! trash, revisions, bound links, templates and attachments. Storage only: `s-notes` validates everything first.
use crate::{Db, PersistError, now_ms};
use rusqlite::{OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRow {
    pub id: i64,
    pub title: String,
    pub project_id: Option<String>,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub space_id: Option<String>,
    pub folder_id: Option<String>,
    pub pinned: bool,
    pub archived: bool,
    pub trashed_at: Option<i64>,
    pub revision: i64,
    pub daily: Option<String>,
    pub template_id: Option<String>,
    pub sources: String,
    /// first characters of the body (lists never read whole bodies)
    pub excerpt: String,
    pub chars: i64,
}
const COLS: &str = "n.id, n.title, n.project_id, n.favorite, n.created_at, n.updated_at, n.space_id, n.folder_id, n.pinned, n.archived, n.trashed_at, n.revision, n.daily, n.template_id, n.sources, substr(n.body, 1, 240), length(n.body)";
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<NoteRow> {
    Ok(NoteRow {
        id: r.get(0)?,
        title: r.get(1)?,
        project_id: r.get(2)?,
        favorite: r.get(3)?,
        created_at: r.get(4)?,
        updated_at: r.get(5)?,
        space_id: r.get(6)?,
        folder_id: r.get(7)?,
        pinned: r.get(8)?,
        archived: r.get(9)?,
        trashed_at: r.get(10)?,
        revision: r.get(11)?,
        daily: r.get(12)?,
        template_id: r.get(13)?,
        sources: r.get(14)?,
        excerpt: r.get(15)?,
        chars: r.get(16)?,
    })
}

/// Closed filter set (all optional).
#[derive(Debug, Clone, Default)]
pub struct NoteFilter<'a> {
    pub trash: bool,
    pub archived: Option<bool>,
    pub favorite: Option<bool>,
    pub pinned: Option<bool>,
    pub daily: Option<bool>,
    pub space_id: Option<&'a str>,
    pub folder_id: Option<&'a str>,
    pub project_id: Option<&'a str>,
    pub tag: Option<&'a str>,
    pub from: Option<i64>,
    pub to: Option<i64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteSort {
    Updated,
    Created,
    Title,
    Daily,
}
/// Parameters ?1…?11.
const WHERE: &str = "(n.trashed_at IS NOT NULL) = ?1
    AND (?2 IS NULL OR n.archived = ?2) AND (?3 IS NULL OR n.favorite = ?3) AND (?4 IS NULL OR n.pinned = ?4)
    AND (?5 IS NULL OR (n.daily IS NOT NULL) = ?5) AND (?6 IS NULL OR n.space_id = ?6) AND (?7 IS NULL OR n.folder_id = ?7)
    AND (?8 IS NULL OR n.project_id = ?8)
    AND (?9 IS NULL OR EXISTS (SELECT 1 FROM knowledge_note_tags t JOIN knowledge_tags g ON g.id = t.tag_id WHERE t.note_id = n.id AND g.name = ?9))
    AND (?10 IS NULL OR n.updated_at >= ?10) AND (?11 IS NULL OR n.updated_at <= ?11)";
macro_rules! filter {
    ($f:expr $(, $x:expr)*) => {
        params![$f.trash, $f.archived, $f.favorite, $f.pinned, $f.daily, $f.space_id, $f.folder_id, $f.project_id, $f.tag, $f.from, $f.to $(, $x)*]
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceRow {
    pub id: String,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub created_at: i64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderRow {
    pub id: String,
    pub space_id: String,
    pub parent_id: Option<String>,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRevRow {
    pub id: i64,
    pub revision: i64,
    pub created_at: i64,
    pub title: String,
    pub body: String,
    pub reason: String,
    pub label: String,
    pub chars: i64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteLinkRow {
    pub note_id: i64,
    pub key: String,
    pub label: String,
    pub target: Option<i64>,
    pub ambiguous: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateRow {
    pub id: String,
    pub name: String,
    pub body: String,
    pub base: Option<String>,
    pub updated_at: i64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentRow {
    pub id: String,
    pub note_id: i64,
    pub name: String,
    pub mime: String,
    pub size: i64,
    pub sha256: String,
    /// `copy` (bytes in `note_files`) or `reference` (`path` of the user's own file)
    pub kind: String,
    pub path: Option<String>,
    pub created_at: i64,
}
const ATT: &str = "id, note_id, name, mime, size, sha256, kind, path, created_at";
fn att(r: &rusqlite::Row<'_>) -> rusqlite::Result<AttachmentRow> {
    Ok(AttachmentRow {
        id: r.get(0)?,
        note_id: r.get(1)?,
        name: r.get(2)?,
        mime: r.get(3)?,
        size: r.get(4)?,
        sha256: r.get(5)?,
        kind: r.get(6)?,
        path: r.get(7)?,
        created_at: r.get(8)?,
    })
}
fn link(r: &rusqlite::Row<'_>) -> rusqlite::Result<NoteLinkRow> {
    Ok(NoteLinkRow {
        note_id: r.get(0)?,
        key: r.get(1)?,
        label: r.get(2)?,
        target: r.get(3)?,
        ambiguous: r.get(4)?,
    })
}

/// Fields that are not content.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotePatch<'a> {
    pub favorite: Option<bool>,
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
    pub project_id: Option<Option<&'a str>>,
    /// (space, folder)
    pub place: Option<(Option<&'a str>, Option<&'a str>)>,
    pub sources: Option<&'a str>,
    pub daily: Option<Option<&'a str>>,
    pub template_id: Option<&'a str>,
}

/// How a save treats the history.
#[derive(Debug, Clone, Copy)]
pub struct Keep<'a> {
    pub reason: &'a str,
    /// keep what is overwritten even if a revision was kept a moment ago
    pub always: bool,
    pub every_ms: i64,
    pub max: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveResult {
    Saved(i64),
    /// somebody wrote the note since: its current revision
    Conflict(i64),
    Missing,
}

impl Db {
    // ── notes ──
    pub fn n_get(&self, id: i64) -> Result<Option<(NoteRow, String)>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {COLS}, n.body FROM knowledge_notes n WHERE n.id = ?1"),
                params![id],
                |r| Ok((row(r)?, r.get(17)?)),
            )
            .optional()?)
    }
    /// `(page, total)`; pinned notes first (not in the trash).
    pub fn n_list(
        &self,
        f: &NoteFilter<'_>,
        sort: NoteSort,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<NoteRow>, i64), PersistError> {
        let order = match sort {
            NoteSort::Updated if f.trash => "n.trashed_at DESC, n.id DESC",
            NoteSort::Updated => "n.pinned DESC, n.updated_at DESC, n.id DESC",
            NoteSort::Created => "n.pinned DESC, n.created_at DESC, n.id DESC",
            NoteSort::Title => "n.pinned DESC, n.title COLLATE NOCASE, n.id",
            NoteSort::Daily => "n.daily DESC, n.id DESC",
        };
        let c = self.c();
        let total = c.query_row(
            &format!("SELECT count(*) FROM knowledge_notes n WHERE {WHERE}"),
            filter!(f),
            |r| r.get(0),
        )?;
        let mut st = c.prepare(&format!(
            "SELECT {COLS} FROM knowledge_notes n WHERE {WHERE} ORDER BY {order} LIMIT ?12 OFFSET ?13"
        ))?;
        let rows = st
            .query_map(filter!(f, limit.clamp(1, 1000), offset.max(0)), row)?
            .collect::<Result<_, _>>()?;
        Ok((rows, total))
    }
    /// Full-text hits `(id, score)` under the same filters. Needs the attached index.
    pub fn n_search(
        &self,
        expr: &str,
        f: &NoteFilter<'_>,
        cap: i64,
    ) -> Result<Vec<(i64, f64)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT n.id, bm25(note_fts, 6.0, 1.0) AS score FROM kx.note_fts JOIN knowledge_notes n ON n.id = note_fts.rowid
             WHERE note_fts MATCH ?12 AND {WHERE} ORDER BY score LIMIT ?13"
        ))?;
        let rows = st
            .query_map(filter!(f, expr, cap.clamp(1, 500)), |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    /// `(id, title)` of every note outside the trash, newest first.
    pub fn n_titles(&self) -> Result<Vec<(i64, String)>, PersistError> {
        self.pairs("SELECT id, title FROM knowledge_notes WHERE trashed_at IS NULL ORDER BY updated_at DESC LIMIT 100000", [])
    }
    /// `[all, favourites, pinned, daily, archived, trash]`.
    pub fn n_counts(&self) -> Result<[i64; 6], PersistError> {
        Ok(self.c().query_row(
            "SELECT coalesce(sum(trashed_at IS NULL AND archived = 0), 0), coalesce(sum(trashed_at IS NULL AND favorite), 0),
                    coalesce(sum(trashed_at IS NULL AND pinned), 0), coalesce(sum(trashed_at IS NULL AND daily IS NOT NULL), 0),
                    coalesce(sum(trashed_at IS NULL AND archived), 0), coalesce(sum(trashed_at IS NOT NULL), 0) FROM knowledge_notes",
            [],
            |r| {
                Ok([
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ])
            },
        )?)
    }
    /// Notes per space id and per folder id (outside the trash).
    pub fn n_place_counts(&self) -> Result<Vec<(String, i64)>, PersistError> {
        self.pairs(
            "SELECT space_id, count(*) FROM knowledge_notes WHERE trashed_at IS NULL AND space_id IS NOT NULL GROUP BY space_id
             UNION ALL SELECT folder_id, count(*) FROM knowledge_notes WHERE trashed_at IS NULL AND folder_id IS NOT NULL GROUP BY folder_id",
            [],
        )
    }
    fn pairs<A: rusqlite::types::FromSql, B: rusqlite::types::FromSql>(
        &self,
        sql: &'static str,
        p: impl rusqlite::Params,
    ) -> Result<Vec<(A, B)>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(sql)?;
        let rows = st
            .query_map(p, |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    /// Save title and body only if the note is still at `base`. In the same transaction what is overwritten becomes
    /// a revision when `keep` says so, and the oldest revisions beyond its limit go.
    pub fn n_save(
        &self,
        id: i64,
        base: i64,
        title: &str,
        body: &str,
        keep: Keep<'_>,
    ) -> Result<SaveResult, PersistError> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        type Cur = (i64, String, String, Option<i64>);
        let cur: Option<Cur> = tx
            .query_row(
                "SELECT revision, title, body, trashed_at FROM knowledge_notes WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((rev, old_title, old_body, None)) = cur else {
            return Ok(SaveResult::Missing);
        };
        if rev != base {
            return Ok(SaveResult::Conflict(rev));
        }
        if old_title == title && old_body == body {
            return Ok(SaveResult::Saved(rev));
        }
        let now = now_ms();
        let last: Option<i64> = tx.query_row(
            "SELECT max(created_at) FROM note_revisions WHERE note_id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        if old_body != body
            && !old_body.is_empty()
            && (keep.always || last.is_none_or(|t| now - t >= keep.every_ms))
        {
            let old = (rev, old_title.as_str(), old_body.as_str());
            keep_revision(&tx, id, old, keep.reason, keep.max)?;
        }
        tx.execute(
            "UPDATE knowledge_notes SET title = ?2, body = ?3, updated_at = ?4, revision = revision + 1 WHERE id = ?1",
            params![id, title, body, now],
        )?;
        tx.commit()?;
        Ok(SaveResult::Saved(rev + 1))
    }
    /// Keep the note's present content as a revision. Returns the revision's id.
    pub fn n_snapshot(
        &self,
        id: i64,
        reason: &str,
        max: i64,
    ) -> Result<Option<i64>, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let cur: Option<(i64, String, String)> = tx
            .query_row(
                "SELECT revision, title, body FROM knowledge_notes WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((rev, title, body)) = cur else {
            return Ok(None);
        };
        let rid = keep_revision(&tx, id, (rev, &title, &body), reason, max)?;
        tx.commit()?;
        Ok(Some(rid))
    }
    /// Change fields that are not content. Never touches `updated_at` (the user wrote nothing).
    pub fn n_patch(&self, id: i64, p: &NotePatch<'_>) -> Result<bool, PersistError> {
        Ok(self.c().execute(
            "UPDATE knowledge_notes SET favorite = coalesce(?2, favorite), pinned = coalesce(?3, pinned), archived = coalesce(?4, archived),
               project_id = CASE WHEN ?5 THEN ?6 ELSE project_id END,
               space_id = CASE WHEN ?7 THEN ?8 ELSE space_id END, folder_id = CASE WHEN ?7 THEN ?9 ELSE folder_id END,
               sources = coalesce(?10, sources), daily = CASE WHEN ?11 THEN ?12 ELSE daily END, template_id = coalesce(?13, template_id)
             WHERE id = ?1",
            params![
                id,
                p.favorite,
                p.pinned,
                p.archived,
                p.project_id.is_some(),
                p.project_id.flatten(),
                p.place.is_some(),
                p.place.and_then(|x| x.0),
                p.place.and_then(|x| x.1),
                p.sources,
                p.daily.is_some(),
                p.daily.flatten(),
                p.template_id
            ],
        )? == 1)
    }
    pub fn n_daily(&self, day: &str) -> Result<Option<i64>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT id FROM knowledge_notes WHERE daily = ?1 AND trashed_at IS NULL",
                params![day],
                |r| r.get(0),
            )
            .optional()?)
    }
    /// `(day, id)` of the daily notes of a month (`YYYY-MM`).
    pub fn n_daily_month(&self, month: &str) -> Result<Vec<(String, i64)>, PersistError> {
        self.pairs(
            "SELECT daily, id FROM knowledge_notes WHERE substr(daily, 1, 7) = ?1 AND trashed_at IS NULL ORDER BY daily",
            params![month],
        )
    }

    // ── trash ──
    /// Move to / out of the trash. Leaving it: a daily note whose day was taken meanwhile becomes an ordinary note.
    pub fn n_trash(&self, id: i64, trash: bool) -> Result<bool, PersistError> {
        let attached = self.kx_attached();
        let c = self.c();
        if trash {
            let n = c.execute(
                "UPDATE knowledge_notes SET trashed_at = ?2 WHERE id = ?1 AND trashed_at IS NULL",
                params![id, now_ms()],
            )?;
            if n == 1 && attached {
                c.execute("DELETE FROM kx.note_fts WHERE rowid = ?1", params![id])?;
            }
            return Ok(n == 1);
        }
        c.execute(
            "UPDATE knowledge_notes SET daily = NULL WHERE id = ?1 AND daily IN
               (SELECT daily FROM knowledge_notes WHERE id <> ?1 AND trashed_at IS NULL AND daily IS NOT NULL)",
            params![id],
        )?;
        Ok(c.execute(
            "UPDATE knowledge_notes SET trashed_at = NULL WHERE id = ?1 AND trashed_at IS NOT NULL",
            params![id],
        )? == 1)
    }
    /// Delete notes that are in the trash, for good (revisions, links, tags and copied files go with them).
    pub fn n_purge(&self, ids: &[i64]) -> Result<usize, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let mut n = 0;
        for id in ids {
            n += tx.execute(
                "DELETE FROM knowledge_notes WHERE id = ?1 AND trashed_at IS NOT NULL",
                params![id],
            )?;
        }
        tx.execute(
            "DELETE FROM knowledge_tags WHERE id NOT IN (SELECT tag_id FROM knowledge_note_tags) AND id NOT IN (SELECT tag_id FROM knowledge_doc_tags)",
            [],
        )?;
        tx.commit()?;
        Ok(n)
    }
    /// Notes in the trash since before `at` (`None` = all of them).
    pub fn n_trashed(&self, before: Option<i64>) -> Result<Vec<i64>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id FROM knowledge_notes WHERE trashed_at IS NOT NULL AND (?1 IS NULL OR trashed_at < ?1) LIMIT 100000",
        )?;
        let rows = st
            .query_map(params![before], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    // ── spaces and folders ──
    pub fn n_spaces(&self) -> Result<Vec<SpaceRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, name, color, icon, created_at FROM note_spaces ORDER BY created_at, id LIMIT 100",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(SpaceRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    icon: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn n_space_put(&self, s: &SpaceRow) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO note_spaces (id, name, color, icon, created_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, color = excluded.color, icon = excluded.icon",
            params![s.id, s.name, s.color, s.icon, s.created_at],
        )?;
        Ok(())
    }
    /// Removes the space and its folders; its notes stay, without a place. Returns how many notes lost their place.
    pub fn n_space_remove(&self, id: &str) -> Result<usize, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let n = tx.execute(
            "UPDATE knowledge_notes SET space_id = NULL, folder_id = NULL WHERE space_id = ?1",
            params![id],
        )?;
        tx.execute("DELETE FROM note_spaces WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(n)
    }
    pub fn n_folders(&self) -> Result<Vec<FolderRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, space_id, parent_id, name FROM note_folders ORDER BY name COLLATE NOCASE, id LIMIT 2000",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(FolderRow {
                    id: r.get(0)?,
                    space_id: r.get(1)?,
                    parent_id: r.get(2)?,
                    name: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn n_folder_put(&self, f: &FolderRow) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO note_folders (id, space_id, parent_id, name) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET parent_id = excluded.parent_id, name = excluded.name",
            params![f.id, f.space_id, f.parent_id, f.name],
        )?;
        Ok(())
    }
    /// Removes one folder: its notes and subfolders move to its parent (or the space's root).
    pub fn n_folder_remove(&self, id: &str) -> Result<usize, PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        let parent: Option<String> = tx
            .query_row(
                "SELECT parent_id FROM note_folders WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let n = tx.execute(
            "UPDATE knowledge_notes SET folder_id = ?2 WHERE folder_id = ?1",
            params![id, parent],
        )?;
        tx.execute(
            "UPDATE note_folders SET parent_id = ?2 WHERE parent_id = ?1",
            params![id, parent],
        )?;
        tx.execute("DELETE FROM note_folders WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(n)
    }

    // ── revisions ──
    /// Newest first, without bodies.
    pub fn n_revisions(&self, note: i64) -> Result<Vec<NoteRevRow>, PersistError> {
        self.revs("note_id = ?1 AND ?2 IS NULL", "''", note, None)
    }
    pub fn n_revision(&self, note: i64, id: i64) -> Result<Option<NoteRevRow>, PersistError> {
        Ok(self
            .revs("note_id = ?1 AND id = ?2", "body", note, Some(id))?
            .pop())
    }
    fn revs(
        &self,
        w: &'static str,
        body: &'static str,
        note: i64,
        id: Option<i64>,
    ) -> Result<Vec<NoteRevRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT id, revision, created_at, title, {body}, reason, label, length(body) FROM note_revisions WHERE {w} ORDER BY id DESC LIMIT 200"
        ))?;
        let rows = st
            .query_map(params![note, id], |r| {
                Ok(NoteRevRow {
                    id: r.get(0)?,
                    revision: r.get(1)?,
                    created_at: r.get(2)?,
                    title: r.get(3)?,
                    body: r.get(4)?,
                    reason: r.get(5)?,
                    label: r.get(6)?,
                    chars: r.get(7)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn n_revision_label(&self, note: i64, id: i64, label: &str) -> Result<bool, PersistError> {
        Ok(self.c().execute(
            "UPDATE note_revisions SET label = ?3 WHERE note_id = ?1 AND id = ?2",
            params![note, id, label],
        )? == 1)
    }

    // ── links ──
    pub fn n_links_of(&self, note: i64) -> Result<Vec<NoteLinkRow>, PersistError> {
        self.link_rows("note_id = ?1", params![note])
    }
    pub fn n_links_to(&self, note: i64) -> Result<Vec<NoteLinkRow>, PersistError> {
        self.link_rows("target_id = ?1", params![note])
    }
    pub fn n_links_all(&self) -> Result<Vec<NoteLinkRow>, PersistError> {
        self.link_rows("1", [])
    }
    fn link_rows(
        &self,
        w: &'static str,
        p: impl rusqlite::Params,
    ) -> Result<Vec<NoteLinkRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT note_id, title_key, label, target_id, ambiguous FROM note_links WHERE {w} LIMIT 50000"
        ))?;
        let rows = st.query_map(p, link)?.collect::<Result<_, _>>()?;
        Ok(rows)
    }
    /// The links of one note become exactly `rows`.
    pub fn n_links_set(&self, note: i64, rows: &[NoteLinkRow]) -> Result<(), PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute("DELETE FROM note_links WHERE note_id = ?1", params![note])?;
        for l in rows {
            tx.execute(
                "INSERT OR IGNORE INTO note_links (note_id, title_key, label, target_id, ambiguous) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![note, l.key, l.label, l.target, l.ambiguous],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    /// Unresolved links that name `key`: bound to `target` (`None` = several notes have that title).
    pub fn n_links_resolve(&self, key: &str, target: Option<i64>) -> Result<usize, PersistError> {
        Ok(self.c().execute(
            "UPDATE note_links SET target_id = ?2, ambiguous = (?2 IS NULL)
              WHERE title_key = ?1 AND target_id IS NULL AND (?2 IS NULL OR note_id <> ?2)",
            params![key, target],
        )?)
    }
    pub fn n_link_bind(&self, note: i64, key: &str, target: i64) -> Result<bool, PersistError> {
        Ok(self.c().execute(
            "UPDATE note_links SET target_id = ?3, ambiguous = 0 WHERE note_id = ?1 AND title_key = ?2",
            params![note, key, target],
        )? == 1)
    }
    /// Notes whose body holds a `[[` (for the one-time link index).
    pub fn n_with_wiki(&self) -> Result<Vec<i64>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id FROM knowledge_notes WHERE trashed_at IS NULL AND instr(body, '[[') > 0",
        )?;
        let rows = st
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    // ── templates ──
    pub fn n_templates(&self) -> Result<Vec<TemplateRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(
            "SELECT id, name, body, base, updated_at FROM note_templates ORDER BY name COLLATE NOCASE, id LIMIT 100",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(TemplateRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    body: r.get(2)?,
                    base: r.get(3)?,
                    updated_at: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn n_template_put(&self, t: &TemplateRow) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO note_templates (id, name, body, base, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, body = excluded.body, updated_at = excluded.updated_at",
            params![t.id, t.name, t.body, t.base, t.updated_at],
        )?;
        Ok(())
    }
    pub fn n_template_remove(&self, id: &str) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM note_templates WHERE id = ?1", params![id])?
            == 1)
    }

    // ── attachments ──
    pub fn n_attachments(&self, note: i64) -> Result<Vec<AttachmentRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {ATT} FROM note_attachments WHERE note_id = ?1 ORDER BY created_at, id LIMIT 200"
        ))?;
        let rows = st
            .query_map(params![note], att)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }
    pub fn n_attachment(&self, id: &str) -> Result<Option<AttachmentRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {ATT} FROM note_attachments WHERE id = ?1"),
                params![id],
                att,
            )
            .optional()?)
    }
    /// Copied bytes of every attachment together.
    pub fn n_attachment_bytes(&self) -> Result<i64, PersistError> {
        Ok(self.c().query_row(
            "SELECT coalesce(sum(size), 0) FROM note_attachments WHERE kind = 'copy'",
            [],
            |r| r.get(0),
        )?)
    }
    pub fn n_attachment_add(
        &self,
        a: &AttachmentRow,
        data: Option<&[u8]>,
    ) -> Result<(), PersistError> {
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute(
            &format!(
                "INSERT INTO note_attachments ({ATT}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"
            ),
            params![
                a.id,
                a.note_id,
                a.name,
                a.mime,
                a.size,
                a.sha256,
                a.kind,
                a.path,
                a.created_at
            ],
        )?;
        if let Some(d) = data {
            tx.execute(
                "INSERT INTO note_files (attachment_id, data) VALUES (?1, ?2)",
                params![a.id, d],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn n_attachment_data(&self, id: &str) -> Result<Option<Vec<u8>>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT data FROM note_files WHERE attachment_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn n_attachment_remove(&self, id: &str) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM note_attachments WHERE id = ?1", params![id])?
            == 1)
    }

    // ── settings ──
    pub fn n_setting(&self, key: &str) -> Result<Option<String>, PersistError> {
        Ok(self
            .c()
            .query_row(
                "SELECT value FROM note_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn n_setting_put(&self, key: &str, value: &str) -> Result<(), PersistError> {
        self.c().execute(
            "INSERT INTO note_settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

/// Characters of one note's kept revisions together.
pub const MAX_HISTORY: i64 = 4_000_000;

/// Adds a revision, then drops the oldest unlabelled ones beyond `max` and everything beyond a total size.
fn keep_revision(
    tx: &rusqlite::Transaction<'_>,
    id: i64,
    (rev, title, body): (i64, &str, &str),
    reason: &str,
    max: i64,
) -> rusqlite::Result<i64> {
    tx.execute(
        "INSERT INTO note_revisions (note_id, revision, created_at, title, body, reason, label) VALUES (?1, ?2, ?3, ?4, ?5, ?6, '')",
        params![id, rev, now_ms(), title, body, reason],
    )?;
    let new = tx.last_insert_rowid();
    tx.execute(
        "DELETE FROM note_revisions WHERE note_id = ?1 AND id <> ?3 AND id NOT IN
           (SELECT id FROM note_revisions WHERE note_id = ?1 ORDER BY (id = ?3) DESC, (label <> '') DESC, id DESC LIMIT ?2)",
        params![id, max.clamp(1, 100), new],
    )?;
    // a long note's history stays below MAX_HISTORY characters (the newest one is always kept)
    tx.execute(
        "DELETE FROM note_revisions WHERE id IN (SELECT id FROM
           (SELECT id, sum(length(body)) OVER (ORDER BY id DESC) AS total, row_number() OVER (ORDER BY id DESC) AS pos
              FROM note_revisions WHERE note_id = ?1) WHERE total > ?2 AND pos > 1)",
        params![id, MAX_HISTORY],
    )?;
    Ok(new)
}
