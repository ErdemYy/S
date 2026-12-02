//! Project roots and project records (schema v3, Phase 04). Storage only — detection, scope checks and
//! business rules live in `s-projects`. Removing rows never touches the user's files.
use crate::{Db, PersistError, now_ms};
use rusqlite::{OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootRow {
    pub id: i64,
    pub path: String,
    /// `single` = the folder is one project; `parent` = projects are discovered below it
    pub kind: String,
    pub added_at: i64,
    pub last_scan: Option<i64>,
    pub last_result: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRow {
    pub id: String,
    pub root_id: i64,
    pub path: String,
    pub name: String,
    pub scan: String,
    pub status: String,
    pub favorite: bool,
    pub archived: bool,
    pub hidden: bool,
    pub category: String,
    pub notes: String,
    pub launch: String,
    pub first_seen: i64,
    pub last_scan: i64,
    pub last_interaction: Option<i64>,
}

/// What a scan writes; user fields are never part of it.
#[derive(Debug, Clone)]
pub struct ProjectScanRow {
    pub id: String,
    pub root_id: i64,
    pub path: String,
    pub name: String,
    pub scan: String,
    pub status: String,
}

/// User-editable fields; `None` = unchanged.
#[derive(Debug, Clone, Default)]
pub struct ProjectUserPatch {
    pub favorite: Option<bool>,
    pub archived: Option<bool>,
    pub hidden: Option<bool>,
    pub category: Option<String>,
    pub notes: Option<String>,
}

const PROJECT_COLS: &str = "id, root_id, path, name, scan, status, favorite, archived, hidden, category, notes, launch, first_seen, last_scan, last_interaction";

fn project_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectRow> {
    Ok(ProjectRow {
        id: r.get(0)?,
        root_id: r.get(1)?,
        path: r.get(2)?,
        name: r.get(3)?,
        scan: r.get(4)?,
        status: r.get(5)?,
        favorite: r.get::<_, i64>(6)? == 1,
        archived: r.get::<_, i64>(7)? == 1,
        hidden: r.get::<_, i64>(8)? == 1,
        category: r.get(9)?,
        notes: r.get(10)?,
        launch: r.get(11)?,
        first_seen: r.get(12)?,
        last_scan: r.get(13)?,
        last_interaction: r.get(14)?,
    })
}

impl Db {
    // ── roots ──
    pub fn roots_list(&self) -> Result<Vec<RootRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare("SELECT id, path, kind, added_at, last_scan, last_result FROM project_roots ORDER BY id")?;
        let rows = st.query_map([], |r| {
            Ok(RootRow {
                id: r.get(0)?,
                path: r.get(1)?,
                kind: r.get(2)?,
                added_at: r.get(3)?,
                last_scan: r.get(4)?,
                last_result: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Insert a root (or return the existing id for the same path).
    pub fn root_add(&self, path: &str, kind: &str) -> Result<i64, PersistError> {
        let c = self.c();
        c.execute(
            "INSERT INTO project_roots (path, kind, added_at) VALUES (?1, ?2, ?3) ON CONFLICT(path) DO NOTHING",
            params![path, kind, now_ms()],
        )?;
        Ok(c.query_row(
            "SELECT id FROM project_roots WHERE path = ?1",
            params![path],
            |r| r.get(0),
        )?)
    }

    /// Remove a root and (cascade) S's records of its projects. Returns the number of project records removed.
    pub fn root_remove(&self, id: i64) -> Result<usize, PersistError> {
        let c = self.c();
        let n: i64 = c.query_row(
            "SELECT COUNT(*) FROM projects WHERE root_id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        c.execute("DELETE FROM project_roots WHERE id = ?1", params![id])?;
        Ok(n as usize)
    }

    pub fn root_scanned(&self, id: i64, result_json: &str) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE project_roots SET last_scan = ?2, last_result = ?3 WHERE id = ?1",
            params![id, now_ms(), result_json],
        )?;
        Ok(())
    }

    // ── projects ──
    pub fn projects_list(&self) -> Result<Vec<ProjectRow>, PersistError> {
        let c = self.c();
        let mut st = c.prepare(&format!(
            "SELECT {PROJECT_COLS} FROM projects ORDER BY name COLLATE NOCASE"
        ))?;
        let rows = st.query_map([], project_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn project_get(&self, id: &str) -> Result<Option<ProjectRow>, PersistError> {
        Ok(self
            .c()
            .query_row(
                &format!("SELECT {PROJECT_COLS} FROM projects WHERE id = ?1"),
                params![id],
                project_row,
            )
            .optional()?)
    }

    /// Write a scan result; keeps every user field and `first_seen` of an existing record.
    pub fn project_upsert_scan(&self, p: &ProjectScanRow) -> Result<(), PersistError> {
        let now = now_ms();
        self.c().execute(
            "INSERT INTO projects (id, root_id, path, name, scan, status, first_seen, last_scan)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
             ON CONFLICT(id) DO UPDATE SET root_id = excluded.root_id, path = excluded.path, name = excluded.name,
               scan = excluded.scan, status = excluded.status, last_scan = excluded.last_scan",
            params![p.id, p.root_id, p.path, p.name, p.scan, p.status, now],
        )?;
        Ok(())
    }

    /// After a complete scan of `root_id`: records of that root not seen in this scan become `missing`
    /// (kept, so the user's notes survive a moved or temporarily unavailable folder).
    pub fn projects_mark_missing(
        &self,
        root_id: i64,
        seen: &[String],
    ) -> Result<usize, PersistError> {
        let c = self.c();
        let mut st =
            c.prepare("SELECT id FROM projects WHERE root_id = ?1 AND status != 'missing'")?;
        let ids: Vec<String> = st
            .query_map(params![root_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut n = 0;
        for id in ids.iter().filter(|i| !seen.contains(i)) {
            n += c.execute(
                "UPDATE projects SET status = 'missing' WHERE id = ?1",
                params![id],
            )?;
        }
        Ok(n)
    }

    pub fn project_update_user(
        &self,
        id: &str,
        p: &ProjectUserPatch,
    ) -> Result<bool, PersistError> {
        let c = self.c();
        let mut changed = 0;
        if let Some(v) = p.favorite {
            changed += c.execute(
                "UPDATE projects SET favorite = ?2 WHERE id = ?1",
                params![id, v as i64],
            )?;
        }
        if let Some(v) = p.archived {
            changed += c.execute(
                "UPDATE projects SET archived = ?2 WHERE id = ?1",
                params![id, v as i64],
            )?;
        }
        if let Some(v) = p.hidden {
            changed += c.execute(
                "UPDATE projects SET hidden = ?2 WHERE id = ?1",
                params![id, v as i64],
            )?;
        }
        if let Some(v) = &p.category {
            changed += c.execute(
                "UPDATE projects SET category = ?2 WHERE id = ?1",
                params![id, v],
            )?;
        }
        if let Some(v) = &p.notes {
            changed += c.execute(
                "UPDATE projects SET notes = ?2 WHERE id = ?1",
                params![id, v],
            )?;
        }
        Ok(changed > 0)
    }

    /// Replace the stored detection JSON (used to refresh the cached Git summary).
    pub fn project_set_scan(&self, id: &str, scan_json: &str) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE projects SET scan = ?2 WHERE id = ?1",
            params![id, scan_json],
        )?;
        Ok(())
    }

    /// An interaction S itself performed or observed (opened the project from S, launched a tool).
    pub fn project_touch(&self, id: &str) -> Result<(), PersistError> {
        self.c().execute(
            "UPDATE projects SET last_interaction = ?2 WHERE id = ?1",
            params![id, now_ms()],
        )?;
        Ok(())
    }

    /// Remove S's record only (the folder is untouched; a later scan of its root finds it again unless hidden).
    pub fn project_remove(&self, id: &str) -> Result<bool, PersistError> {
        Ok(self
            .c()
            .execute("DELETE FROM projects WHERE id = ?1", params![id])?
            > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(id: &str, root: i64, path: &str) -> ProjectScanRow {
        ProjectScanRow {
            id: id.into(),
            root_id: root,
            path: path.into(),
            name: id.into(),
            scan: "{}".into(),
            status: "available".into(),
        }
    }

    #[test]
    fn roots_projects_user_fields_survive_rescan() {
        let db = Db::open_in_memory("test").unwrap();
        let r = db.root_add(r"C:\Fixture", "parent").unwrap();
        assert_eq!(
            db.root_add(r"c:\fixture", "parent").unwrap(),
            r,
            "same path (case-insensitive) → same root"
        );
        db.project_upsert_scan(&scan("a", r, r"C:\Fixture\a"))
            .unwrap();
        db.project_upsert_scan(&scan("b", r, r"C:\Fixture\b"))
            .unwrap();
        db.project_update_user(
            "a",
            &ProjectUserPatch {
                favorite: Some(true),
                notes: Some("not".into()),
                ..Default::default()
            },
        )
        .unwrap();
        db.project_upsert_scan(&ProjectScanRow {
            name: "renamed".into(),
            ..scan("a", r, r"C:\Fixture\a")
        })
        .unwrap();
        let a = db.project_get("a").unwrap().unwrap();
        assert!(a.favorite && a.notes == "not" && a.name == "renamed");
        assert_eq!(db.projects_mark_missing(r, &["a".into()]).unwrap(), 1);
        assert_eq!(db.project_get("b").unwrap().unwrap().status, "missing");
        assert!(db.project_remove("b").unwrap());
        assert_eq!(db.root_remove(r).unwrap(), 1);
        assert!(
            db.projects_list().unwrap().is_empty(),
            "cascade removes S's records"
        );
        assert!(db.project_get("zzz").unwrap().is_none());
    }

    #[test]
    fn invalid_json_is_rejected_by_the_schema() {
        let db = Db::open_in_memory("test").unwrap();
        let r = db.root_add(r"C:\F", "single").unwrap();
        assert!(
            db.project_upsert_scan(&ProjectScanRow {
                scan: "{not json".into(),
                ..scan("x", r, r"C:\F")
            })
            .is_err()
        );
        assert!(
            db.root_add(r"C:\G", "everything").is_err(),
            "kind is constrained"
        );
    }
}
