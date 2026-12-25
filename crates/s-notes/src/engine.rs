//! Note Studio engine. A note is a Knowledge note (one record, one search index); this engine adds places, trash,
//! history, bound links, templates and attachments, and refuses a save that would overwrite somebody else's.
//! No thread, no timer, no network, no command: everything happens inside a call the user caused.
use crate::diff::{self, Diff};
use crate::files::{ExportPlan, ImportPlan};
use crate::model::*;
use crate::templates;
use s_knowledge::fold;
use s_persistence::Db;
use s_persistence::notes::*;
use s_security::confirm::{Confirmations, random_hex};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const GRAPH_NODES: usize = 220;

pub struct Notes {
    db: Option<Arc<Db>>,
    pub(crate) kn: Arc<s_knowledge::Engine>,
    purges: Confirmations<Vec<i64>>,
    pub(crate) imports: Confirmations<ImportPlan>,
    pub(crate) exports: Confirmations<ExportPlan>,
    pub(crate) running: AtomicBool,
    pub(crate) cancel: AtomicBool,
}

pub(crate) fn new_id(prefix: &str) -> String {
    format!("{prefix}{}", random_hex(8))
}
fn name_ok(s: &str) -> Res<String> {
    let t = s.trim();
    let n = t.chars().count();
    if n == 0 || n > MAX_NAME || t.chars().any(char::is_control) {
        return Err(NoteError::Invalid("nt.err.name"));
    }
    Ok(t.into())
}
pub const COLORS: [&str; 5] = ["neutral", "green", "amber", "blue", "red"];
pub const ICONS: [&str; 8] = [
    "note", "book", "code", "globe", "target", "star", "file", "grid",
];
/// A body as it is stored: `\n` line ends, no control characters.
pub fn clean_body(s: &str) -> String {
    let s = s.strip_prefix('\u{feff}').unwrap_or(s);
    s.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}
pub(crate) fn check_title(t: &str) -> Res<String> {
    let t = t.trim();
    let n = t.chars().count();
    if n == 0 || n > MAX_TITLE || t.chars().any(char::is_control) {
        return Err(NoteError::Invalid("nt.err.title"));
    }
    Ok(t.into())
}
pub(crate) fn check_body(b: &str) -> Res<()> {
    if b.chars().count() > MAX_BODY {
        return Err(NoteError::Limit("nt.err.tooLong"));
    }
    if b.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
    {
        return Err(NoteError::Invalid("nt.err.body"));
    }
    Ok(())
}

impl Notes {
    pub fn new(db: Option<Arc<Db>>, kn: Arc<s_knowledge::Engine>) -> Self {
        let c = || Duration::from_secs(300);
        Notes {
            db,
            kn,
            purges: Confirmations::new(c()),
            imports: Confirmations::new(Duration::from_secs(900)),
            exports: Confirmations::new(c()),
            running: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }
    }
    pub(crate) fn db(&self) -> Res<&Arc<Db>> {
        self.db.as_ref().ok_or(NoteError::NoDatabase)
    }

    // ── settings, status ──
    pub fn settings(&self) -> Settings {
        self.db
            .as_ref()
            .and_then(|d| d.n_setting("settings").ok().flatten())
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .unwrap_or_default()
            .clamped()
    }
    pub fn set_settings(&self, s: Settings) -> Res<Settings> {
        let s = s.clamped();
        let text = serde_json::to_string(&s).map_err(|e| NoteError::Storage(e.to_string()))?;
        self.db()?.n_setting_put("settings", &text)?;
        Ok(s)
    }
    pub fn status(&self) -> Res<Status> {
        let db = self.db()?;
        let settings = self.settings();
        if settings.trash_days > 0 {
            // the user switched this on (off by default)
            let at = s_persistence::now_ms() - i64::from(settings.trash_days) * 86_400_000;
            let old = db.n_trashed(Some(at))?;
            if !old.is_empty() {
                db.n_purge(&old)?;
            }
        }
        let n = db.n_counts()?.map(|x| x as u32);
        let count: HashMap<String, i64> = db.n_place_counts()?.into_iter().collect();
        let of = |id: &str| count.get(id).copied().unwrap_or(0) as u32;
        Ok(Status {
            all: n[0],
            favorites: n[1],
            pinned: n[2],
            daily: n[3],
            archived: n[4],
            trash: n[5],
            spaces: db
                .n_spaces()?
                .into_iter()
                .map(|s| Space {
                    notes: of(&s.id),
                    id: s.id,
                    name: s.name,
                    color: s.color,
                    icon: s.icon,
                })
                .collect(),
            folders: db
                .n_folders()?
                .into_iter()
                .map(|f| Folder {
                    notes: of(&f.id),
                    id: f.id,
                    space_id: f.space_id,
                    parent_id: f.parent_id,
                    name: f.name,
                })
                .collect(),
            tags: db
                .k_tags()?
                .into_iter()
                .filter(|t| t.1 > 0)
                .take(500)
                .map(|t| Tag {
                    name: t.0,
                    notes: t.1 as u32,
                })
                .collect(),
            settings,
            file_bytes: db.n_attachment_bytes()? as f64,
            file_limit: MAX_FILES_TOTAL as f64,
        })
    }

    // ── library ──
    fn summary(&self, r: &NoteRow) -> Summary {
        let tags = self
            .db
            .as_ref()
            .and_then(|d| d.k_note_tags(r.id).ok())
            .unwrap_or_default();
        Summary {
            id: r.id as u32,
            title: r.title.clone(),
            project_id: r.project_id.clone(),
            favorite: r.favorite,
            pinned: r.pinned,
            archived: r.archived,
            trashed_at: r.trashed_at.map(|t| t as f64),
            created_at: r.created_at as f64,
            updated_at: r.updated_at as f64,
            space_id: r.space_id.clone(),
            folder_id: r.folder_id.clone(),
            daily: r.daily.clone(),
            tags,
            excerpt: r
                .excerpt
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .take(200)
                .collect(),
            chars: r.chars as u32,
            revision: r.revision as u32,
            hits: vec![],
        }
    }

    pub fn list(&self, q: &Query) -> Res<Page> {
        let db = self.db()?;
        let is = |v| (q.view == v).then_some(true);
        let f = NoteFilter {
            trash: q.view == View::Trash,
            archived: match q.view {
                View::Archived => Some(true),
                View::All => Some(false),
                _ => None,
            },
            favorite: is(View::Favorites),
            pinned: is(View::Pinned),
            daily: is(View::Daily),
            space_id: q.space_id.as_deref(),
            folder_id: q.folder_id.as_deref(),
            project_id: q.project_id.as_deref(),
            tag: q.tag.as_deref(),
            from: q.from.map(|x| x as i64),
            to: q.to.map(|x| x as i64),
        };
        let limit = q.limit.clamp(1, MAX_PAGE);
        if q.text.trim().is_empty() {
            let sort = match q.sort {
                _ if q.view == View::Daily => NoteSort::Daily,
                Sort::Updated => NoteSort::Updated,
                Sort::Created => NoteSort::Created,
                Sort::Title => NoteSort::Title,
            };
            let (rows, total) = db.n_list(&f, sort, q.offset.into(), limit.into())?;
            return Ok(Page {
                items: rows.iter().map(|r| self.summary(r)).collect(),
                total: total as u32,
                capped: false,
            });
        }
        let p = fold::parse_query(&q.text).map_err(|e| match e {
            fold::QueryError::Empty => NoteError::Invalid("errors.knowledge.queryEmpty"),
            fold::QueryError::TooLong => NoteError::Invalid("errors.knowledge.queryTooLong"),
            fold::QueryError::TooManyTerms => NoteError::Invalid("errors.knowledge.queryTooMany"),
        })?;
        let needles = p.needles();
        // everything but the trash is searched, archived notes too
        let f = NoteFilter {
            archived: (q.view == View::Archived).then_some(true),
            trash: false,
            ..f
        };
        let hits =
            self.kn
                .note_index()?
                .n_search(&fold::fts_expr(&p), &f, SEARCH_CAP)?;
        let total = hits.len();
        let mut items = Vec::new();
        for (id, _) in hits.into_iter().skip(q.offset as usize).take(limit as usize) {
            let Some((r, body)) = db.n_get(id)? else {
                continue;
            };
            items.push(Summary {
                hits: fold::snippet(&body, &needles, 220),
                ..self.summary(&r)
            });
        }
        Ok(Page {
            items,
            total: total as u32,
            capped: total as i64 >= SEARCH_CAP,
        })
    }

    /// Titles for link completion: those that contain `text` (Turkish-aware), newest first.
    pub fn titles(&self, text: &str) -> Res<Vec<Ref>> {
        let k = fold::fold(text);
        let db = self.db()?;
        let mut out = Vec::new();
        for (id, title) in db.n_titles()? {
            if k.is_empty() || fold::fold(&title).contains(&k) {
                out.push(Ref {
                    id: id as u32,
                    title,
                    updated_at: 0.0,
                });
                if out.len() >= 20 {
                    break;
                }
            }
        }
        Ok(out)
    }

    fn reference(&self, id: i64) -> Option<Ref> {
        let (r, _) = self.db().ok()?.n_get(id).ok()??;
        Some(Ref {
            id: r.id as u32,
            title: r.title,
            updated_at: r.updated_at as f64,
        })
    }

    pub fn get(&self, id: i64) -> Res<Detail> {
        let _ = self.kn.note_index();
        let db = self.db()?;
        let (r, body) = db.n_get(id)?.ok_or(NoteError::NotFound)?;
        let mut links = Vec::new();
        let mut same: Option<HashMap<String, Vec<i64>>> = None;
        for l in db.n_links_of(id)? {
            let target = match l.target {
                Some(t) => db.n_get(t)?.map(|x| x.0),
                None => None,
            };
            let candidates = if l.ambiguous {
                let m = same.get_or_insert_with(|| {
                    let mut m: HashMap<String, Vec<i64>> = HashMap::new();
                    for (i, t) in db.n_titles().unwrap_or_default() {
                        m.entry(fold::fold(&t)).or_default().push(i);
                    }
                    m
                });
                m.get(&l.key)
                    .into_iter()
                    .flatten()
                    .filter(|x| **x != id)
                    .take(20)
                    .filter_map(|x| self.reference(*x))
                    .collect()
            } else {
                vec![]
            };
            links.push(Link {
                state: match &target {
                    Some(t) if t.trashed_at.is_some() => LinkState::Trashed,
                    Some(t) if t.archived => LinkState::Archived,
                    Some(_) => LinkState::Ok,
                    None if l.ambiguous => LinkState::Ambiguous,
                    None => LinkState::Broken,
                },
                target_id: target.as_ref().map(|t| t.id as u32),
                target_title: target.map(|t| t.title),
                key: l.key,
                label: l.label,
                candidates,
            });
        }
        let mut backlinks: Vec<Ref> = Vec::new();
        for l in db.n_links_to(id)? {
            if l.note_id != id
                && let Some((x, _)) = db.n_get(l.note_id)?
                && x.trashed_at.is_none()
            {
                backlinks.push(Ref {
                    id: x.id as u32,
                    title: x.title,
                    updated_at: x.updated_at as f64,
                });
            }
        }
        // user links made in Knowledge; a note in the trash has no Knowledge page
        let mut knowledge = vec![];
        if let Ok(k) = self.kn.note(id) {
            for b in k.backlinks {
                if b.link_id != 0 && !backlinks.iter().any(|x| x.id == b.id) {
                    backlinks.push(Ref {
                        id: b.id,
                        title: b.title,
                        updated_at: 0.0,
                    });
                }
            }
            knowledge = k
                .links
                .into_iter()
                .filter(|l| l.origin == s_knowledge::model::LinkOrigin::User)
                .collect();
        }
        let note = self.summary(&r);
        Ok(Detail {
            related: self.related(id)?,
            body,
            links,
            backlinks,
            knowledge,
            attachments: db
                .n_attachments(id)?
                .into_iter()
                .map(|a| self.attachment(a))
                .collect(),
            sources: sources(&r),
            template_id: r.template_id,
            note,
        })
    }

    fn related(&self, id: i64) -> Res<Vec<Ref>> {
        let db = self.db()?;
        let (pairs, _) = db.k_tag_edges()?;
        let mine: HashSet<&str> = pairs
            .iter()
            .filter(|p| p.1 == id)
            .map(|p| p.0.as_str())
            .collect();
        if mine.is_empty() {
            return Ok(vec![]);
        }
        let mut score: HashMap<i64, u32> = HashMap::new();
        for (t, n) in &pairs {
            if *n != id && mine.contains(t.as_str()) {
                *score.entry(*n).or_default() += 1;
            }
        }
        let mut v: Vec<(i64, u32)> = score.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0)));
        Ok(v.into_iter()
            .take(6)
            .filter_map(|x| self.reference(x.0))
            .collect())
    }

    // ── writing ──
    /// (space, folder) that exist and belong together.
    fn place(&self, space: &Option<String>, folder: &Option<String>) -> Res<()> {
        let db = self.db()?;
        if let Some(s) = space
            && !db.n_spaces()?.iter().any(|x| x.id == *s)
        {
            return Err(NoteError::Invalid("nt.err.place"));
        }
        if let Some(f) = folder
            && !db
                .n_folders()?
                .iter()
                .any(|x| x.id == *f && Some(&x.space_id) == space.as_ref())
        {
            return Err(NoteError::Invalid("nt.err.place"));
        }
        Ok(())
    }
    fn project(&self, p: &Option<String>) -> Res<()> {
        if let Some(p) = p
            && (p.len() > 64 || self.db()?.project_get(p)?.is_none())
        {
            return Err(NoteError::Invalid("nt.err.project"));
        }
        Ok(())
    }

    pub fn create(&self, n: &New) -> Res<u32> {
        let title = check_title(&n.title)?;
        check_body(&n.body)?;
        let tags = s_knowledge::engine::clean_tags(&n.tags)?;
        if n.sources.len() > MAX_SOURCES || !n.sources.iter().all(Source::valid) {
            return Err(NoteError::Invalid("nt.err.source"));
        }
        self.place(&n.space_id, &n.folder_id)?;
        self.project(&n.project_id)?;
        let db = self.db()?;
        let id = db.k_note_create(&title, &n.body, n.project_id.as_deref(), false)?;
        db.k_note_set_tags(id, &tags)?;
        let src = serde_json::to_string(&n.sources).unwrap_or_else(|_| "[]".into());
        db.n_patch(
            id,
            &NotePatch {
                place: Some((n.space_id.as_deref(), n.folder_id.as_deref())),
                sources: Some(&src),
                ..NotePatch::default()
            },
        )?;
        self.kn.note_written(id, &title, &n.body, true)?;
        Ok(id as u32)
    }

    pub fn save(&self, s: &Save) -> Res<Saved> {
        self.save_as(s, if s.keep { "save" } else { "auto" })
    }
    fn save_as(&self, s: &Save, reason: &str) -> Res<Saved> {
        let title = check_title(&s.title)?;
        check_body(&s.body)?;
        let db = self.db()?;
        let set = self.settings();
        let id = i64::from(s.id);
        let old = db.n_get(id)?.ok_or(NoteError::NotFound)?.0;
        let r = db.n_save(
            id,
            s.base.into(),
            &title,
            &s.body,
            Keep {
                reason,
                always: s.keep,
                every_ms: i64::from(set.revision_minutes) * 60_000,
                max: set.revision_keep.into(),
            },
        )?;
        let (revision, conflict) = match r {
            SaveResult::Missing => return Err(NoteError::NotFound),
            SaveResult::Conflict(n) => (n, true),
            SaveResult::Saved(n) => {
                if n != old.revision {
                    self.kn.note_written(id, &title, &s.body, old.title != title)?;
                }
                (n, false)
            }
        };
        let at = db.n_get(id)?.map_or(0, |x| x.0.updated_at);
        Ok(Saved {
            revision: revision as u32,
            updated_at: at as f64,
            conflict,
        })
    }

    pub fn change(&self, id: i64, c: &Change) -> Res<()> {
        let db = self.db()?;
        let (r, _) = db.n_get(id)?.ok_or(NoteError::NotFound)?;
        if r.trashed_at.is_some() {
            return Err(NoteError::Invalid("nt.err.trashed"));
        }
        let mut p = NotePatch::default();
        let text;
        match c {
            Change::Favorite { on } => p.favorite = Some(*on),
            Change::Pinned { on } => p.pinned = Some(*on),
            Change::Archived { on } => p.archived = Some(*on),
            Change::Project { id } => {
                self.project(id)?;
                p.project_id = Some(id.as_deref());
            }
            Change::Place { space, folder } => {
                self.place(space, folder)?;
                p.place = Some((space.as_deref(), folder.as_deref()));
            }
            Change::Tags { tags } => {
                return Ok(db.k_note_set_tags(id, &s_knowledge::engine::clean_tags(tags)?)?);
            }
            Change::AddSource { source } => {
                let mut v = sources(&r);
                if !source.valid() {
                    return Err(NoteError::Invalid("nt.err.source"));
                }
                if v.len() >= MAX_SOURCES {
                    return Err(NoteError::Limit("nt.err.tooMany"));
                }
                v.push(source.clone());
                text = serde_json::to_string(&v).unwrap_or_default();
                p.sources = Some(&text);
            }
            Change::RemoveSource { index } => {
                let mut v = sources(&r);
                if (*index as usize) >= v.len() {
                    return Err(NoteError::NotFound);
                }
                v.remove(*index as usize);
                text = serde_json::to_string(&v).unwrap_or_default();
                p.sources = Some(&text);
            }
        }
        db.n_patch(id, &p)?;
        Ok(())
    }

    /// Choose which of several notes with the same title a link means.
    pub fn bind(&self, id: i64, key: &str, target: i64) -> Res<()> {
        let db = self.db()?;
        if id == target || self.kn.note(target).is_err() {
            return Err(NoteError::Invalid("nt.err.link"));
        }
        if !db.n_link_bind(id, key, target)? {
            return Err(NoteError::NotFound);
        }
        Ok(())
    }

    // ── daily ──
    /// The note of a day: the one that exists, or a new one from the daily template.
    pub fn daily(&self, day: &str, lang: &str, vars: &Vars) -> Res<u32> {
        if !valid_day(day) {
            return Err(NoteError::Invalid("nt.err.day"));
        }
        let db = self.db()?;
        if let Some(id) = db.n_daily(day)? {
            return Ok(id as u32);
        }
        let t = self
            .templates(lang)?
            .into_iter()
            .find(|t| t.base.as_deref() == Some("daily"))
            .ok_or(NoteError::NotFound)?;
        let mut v = check_vars(vars)?;
        v.title = day.into();
        let id = self.create(&New {
            title: day.into(),
            body: templates::fill(&t.body, &v),
            space_id: None,
            folder_id: None,
            project_id: None,
            tags: vec![],
            sources: vec![],
        })?;
        db.n_patch(
            id.into(),
            &NotePatch {
                daily: Some(Some(day)),
                template_id: Some("daily"),
                ..NotePatch::default()
            },
        )?;
        Ok(id)
    }
    pub fn daily_month(&self, month: &str) -> Res<Vec<Day>> {
        if !valid_day(&format!("{month}-01")) {
            return Err(NoteError::Invalid("nt.err.day"));
        }
        Ok(self
            .db()?
            .n_daily_month(month)?
            .into_iter()
            .map(|(day, id)| Day { day, id: id as u32 })
            .collect())
    }

    // ── templates ──
    /// The user's templates and the built-in ones they did not replace.
    pub fn templates(&self, lang: &str) -> Res<Vec<Template>> {
        let own = self.db()?.n_templates()?;
        let mut out: Vec<Template> = Vec::new();
        for (key, tr, en) in templates::BUILT_IN {
            let (name, body) = if lang == "en" { en } else { tr };
            out.push(match own.iter().find(|t| t.base.as_deref() == Some(key)) {
                Some(t) => Template {
                    id: Some(t.id.clone()),
                    base: t.base.clone(),
                    name: t.name.clone(),
                    body: t.body.clone(),
                },
                None => Template {
                    id: None,
                    base: Some(key.into()),
                    name: name.into(),
                    body: body.into(),
                },
            });
        }
        out.extend(own.into_iter().filter(|t| t.base.is_none()).map(|t| {
            Template {
                id: Some(t.id),
                base: None,
                name: t.name,
                body: t.body,
            }
        }));
        Ok(out)
    }
    pub fn save_template(&self, t: &TemplateInput) -> Res<String> {
        let db = self.db()?;
        let name = name_ok(&t.name)?;
        check_body(&t.body)?;
        if t.body.chars().count() > MAX_TEMPLATE {
            return Err(NoteError::Limit("nt.err.tooLong"));
        }
        let own = db.n_templates()?;
        let built = |k: &str| templates::BUILT_IN.iter().any(|b| b.0 == k);
        if t.base.as_deref().is_some_and(|b| !built(b)) {
            return Err(NoteError::Invalid("nt.err.template"));
        }
        let id = match &t.id {
            Some(i) if own.iter().any(|x| x.id == *i) => i.clone(),
            Some(_) => return Err(NoteError::NotFound),
            None if t.base.is_some() && own.iter().any(|x| x.base == t.base) => {
                return Err(NoteError::Invalid("nt.err.template"));
            }
            None if own.len() >= MAX_TEMPLATES => return Err(NoteError::Limit("nt.err.tooMany")),
            None => new_id("nt"),
        };
        db.n_template_put(&TemplateRow {
            id: id.clone(),
            name,
            body: t.body.clone(),
            base: t.base.clone(),
            updated_at: s_persistence::now_ms(),
        })?;
        Ok(id)
    }
    /// Removes the user's template (a replaced built-in one comes back).
    pub fn remove_template(&self, id: &str) -> Res<()> {
        if self.db()?.n_template_remove(id)? {
            Ok(())
        } else {
            Err(NoteError::NotFound)
        }
    }
    /// A template's text with its variables filled in.
    pub fn fill(&self, body: &str, vars: &Vars) -> Res<String> {
        check_body(body)?;
        if body.chars().count() > MAX_TEMPLATE {
            return Err(NoteError::Limit("nt.err.tooLong"));
        }
        Ok(templates::fill(body, &check_vars(vars)?))
    }

    // ── spaces and folders ──
    pub fn save_space(&self, s: &SpaceInput) -> Res<String> {
        let db = self.db()?;
        let name = name_ok(&s.name)?;
        if !COLORS.contains(&s.color.as_str()) || !ICONS.contains(&s.icon.as_str()) {
            return Err(NoteError::Invalid("nt.err.name"));
        }
        let all = db.n_spaces()?;
        let (id, created_at) = match &s.id {
            Some(i) => {
                let x = all.iter().find(|x| x.id == *i).ok_or(NoteError::NotFound)?;
                (i.clone(), x.created_at)
            }
            None if all.len() >= MAX_SPACES => return Err(NoteError::Limit("nt.err.tooMany")),
            None => (new_id("ns"), s_persistence::now_ms()),
        };
        db.n_space_put(&SpaceRow {
            id: id.clone(),
            name,
            color: s.color.clone(),
            icon: s.icon.clone(),
            created_at,
        })?;
        Ok(id)
    }
    /// The space and its folders go; the notes stay. Returns how many lost their place.
    pub fn remove_space(&self, id: &str) -> Res<u32> {
        Ok(self.db()?.n_space_remove(id)? as u32)
    }
    pub fn save_folder(&self, f: &FolderInput) -> Res<String> {
        let db = self.db()?;
        let name = name_ok(&f.name)?;
        self.place(&Some(f.space_id.clone()), &f.parent_id)?;
        let all = db.n_folders()?;
        let parent = |id: &str| {
            all.iter()
                .find(|x| x.id == id)
                .and_then(|x| x.parent_id.clone())
        };
        let id = match &f.id {
            Some(i) => {
                let x = all.iter().find(|x| x.id == *i).ok_or(NoteError::NotFound)?;
                if x.space_id != f.space_id {
                    return Err(NoteError::Invalid("nt.err.place"));
                }
                i.clone()
            }
            None if all.len() >= MAX_FOLDERS => return Err(NoteError::Limit("nt.err.tooMany")),
            None => new_id("nf"),
        };
        // a folder may not end up inside itself
        let (mut up, mut above) = (f.parent_id.clone(), 0);
        while let Some(p) = up {
            above += 1;
            if p == id {
                return Err(NoteError::Invalid("nt.err.cycle"));
            }
            if above >= MAX_DEPTH {
                return Err(NoteError::Limit("nt.err.depth"));
            }
            up = parent(&p);
        }
        // what is below it moves with it
        fn below(all: &[FolderRow], id: &str, left: usize) -> usize {
            if left == 0 {
                return 0;
            }
            all.iter()
                .filter(|x| x.parent_id.as_deref() == Some(id))
                .map(|x| 1 + below(all, &x.id, left - 1))
                .max()
                .unwrap_or(0)
        }
        if above + 1 + below(&all, &id, MAX_DEPTH) > MAX_DEPTH {
            return Err(NoteError::Limit("nt.err.depth"));
        }
        db.n_folder_put(&FolderRow {
            id: id.clone(),
            space_id: f.space_id.clone(),
            parent_id: f.parent_id.clone(),
            name,
        })?;
        Ok(id)
    }
    pub fn remove_folder(&self, id: &str) -> Res<u32> {
        Ok(self.db()?.n_folder_remove(id)? as u32)
    }

    // ── trash ──
    pub fn trash(&self, id: i64) -> Res<()> {
        let _ = self.kn.note_index();
        if self.db()?.n_trash(id, true)? {
            Ok(())
        } else {
            Err(NoteError::NotFound)
        }
    }
    /// Back from the trash, to its old place if that still exists.
    pub fn restore(&self, id: i64) -> Res<()> {
        let db = self.db()?;
        if !db.n_trash(id, false)? {
            return Err(NoteError::NotFound);
        }
        let (r, body) = db.n_get(id)?.ok_or(NoteError::NotFound)?;
        if self.place(&r.space_id, &r.folder_id).is_err() {
            let space = r
                .space_id
                .as_deref()
                .filter(|s| db.n_spaces().is_ok_and(|v| v.iter().any(|x| x.id == *s)));
            db.n_patch(
                id,
                &NotePatch {
                    place: Some((space, None)),
                    ..NotePatch::default()
                },
            )?;
        }
        self.kn.note_written(id, &r.title, &body, true)?;
        Ok(())
    }
    /// What a permanent deletion would remove: `(token, titles)`. `None` = the whole trash.
    pub fn plan_purge(&self, id: Option<i64>) -> Res<(String, Vec<String>)> {
        let db = self.db()?;
        let mut ids = db.n_trashed(None)?;
        if let Some(i) = id {
            ids.retain(|x| *x == i);
        }
        if ids.is_empty() {
            return Err(NoteError::NotFound);
        }
        let titles = ids
            .iter()
            .filter_map(|i| self.reference(*i))
            .map(|r| r.title)
            .take(50)
            .collect();
        Ok((self.purges.issue(ids), titles))
    }
    pub fn purge(&self, token: &str) -> Res<u32> {
        let ids = self.purges.take(token).map_err(|_| NoteError::Confirm)?;
        Ok(self.db()?.n_purge(&ids)? as u32)
    }

    // ── history ──
    pub fn revisions(&self, id: i64) -> Res<Vec<Revision>> {
        Ok(self
            .db()?
            .n_revisions(id)?
            .into_iter()
            .map(|r| Revision {
                id: r.id as u32,
                revision: r.revision as u32,
                created_at: r.created_at as f64,
                title: r.title,
                reason: r.reason,
                label: r.label,
                chars: r.chars as u32,
            })
            .collect())
    }
    /// `0` = the note as it is now.
    pub fn text(&self, id: i64, rev: i64) -> Res<RevisionText> {
        let db = self.db()?;
        if rev == 0 {
            let (r, body) = db.n_get(id)?.ok_or(NoteError::NotFound)?;
            return Ok(RevisionText {
                title: r.title,
                body,
            });
        }
        let r = db.n_revision(id, rev)?.ok_or(NoteError::NotFound)?;
        Ok(RevisionText {
            title: r.title,
            body: r.body,
        })
    }
    pub fn compare(&self, id: i64, a: i64, b: i64) -> Res<Diff> {
        Ok(diff::diff(&self.text(id, a)?.body, &self.text(id, b)?.body))
    }
    /// Name a revision; `0` keeps the note as it is now under that name.
    pub fn label(&self, id: i64, rev: i64, label: &str) -> Res<()> {
        let l = label.trim();
        if l.chars().count() > 80 || l.chars().any(char::is_control) {
            return Err(NoteError::Invalid("nt.err.name"));
        }
        let db = self.db()?;
        let rev = if rev == 0 {
            db.n_snapshot(id, "label", self.settings().revision_keep.into())?
                .ok_or(NoteError::NotFound)?
        } else {
            rev
        };
        if db.n_revision_label(id, rev, l)? {
            Ok(())
        } else {
            Err(NoteError::NotFound)
        }
    }
    /// An older text becomes the newest one; the text it replaces stays in the history.
    pub fn revert(&self, id: i64, rev: i64, base: u32) -> Res<Saved> {
        let r = self.text(id, rev)?;
        self.save_as(
            &Save {
                id: id as u32,
                base,
                title: r.title,
                body: r.body,
                keep: true,
            },
            "restore",
        )
    }

    // ── graph ──
    /// Notes and what they are really connected to. Bounded: best-connected first.
    pub fn graph(&self, scope: &GraphScope) -> Res<Graph> {
        self.kn.note_index()?;
        let db = self.db()?;
        let f = NoteFilter {
            space_id: match scope {
                GraphScope::Space { id } => Some(id),
                _ => None,
            },
            ..NoteFilter::default()
        };
        let (rows, _) = db.n_list(&f, NoteSort::Updated, 0, 1000)?;
        let key = |id: i64| format!("n:{id}");
        let mut nodes: HashMap<String, GraphNode> = HashMap::new();
        let mut edges: Vec<GraphEdge> = Vec::new();
        let node = |m: &mut HashMap<String, GraphNode>, id: &str, kind: &str, label: &str, r: &str| {
            m.entry(id.into()).or_insert_with(|| GraphNode {
                id: id.into(),
                kind: kind.into(),
                label: label.chars().take(80).collect(),
                ref_id: r.into(),
                degree: 0,
            });
        };
        let edge = |v: &mut Vec<GraphEdge>, a: &str, b: &str, rel: &str| {
            if a != b && !v.iter().any(|e| e.a == a && e.b == b) {
                v.push(GraphEdge {
                    a: a.into(),
                    b: b.into(),
                    rel: rel.into(),
                });
            }
        };
        let only: HashSet<i64> = match scope {
            GraphScope::Note { id } => {
                // the note, what it links to and what links to it
                let id = i64::from(*id);
                let mut s = HashSet::from([id]);
                for l in db.n_links_of(id)? {
                    s.extend(l.target);
                }
                s.extend(db.n_links_to(id)?.into_iter().map(|l| l.note_id));
                s
            }
            _ => rows.iter().map(|r| r.id).collect(),
        };
        let mut shown: Vec<NoteRow> = rows.into_iter().filter(|r| only.contains(&r.id)).collect();
        for id in &only {
            // a linked note beyond the newest thousand
            if matches!(scope, GraphScope::Note { .. })
                && !shown.iter().any(|r| r.id == *id)
                && let Some((r, _)) = db.n_get(*id)?
                && r.trashed_at.is_none()
            {
                shown.push(r);
            }
        }
        let ids: HashSet<i64> = shown.iter().map(|r| r.id).collect();
        for r in &shown {
            let k = key(r.id);
            node(&mut nodes, &k, "note", &r.title, &r.id.to_string());
            if let Some(p) = &r.project_id
                && let Ok(Some(x)) = db.project_get(p)
            {
                let pk = format!("p:{p}");
                node(&mut nodes, &pk, "project", &x.name, p);
                edge(&mut edges, &k, &pk, "project");
            }
            for s in sources(r) {
                let (id, kind, label, rf) = match &s {
                    Source::Research { id, title } => {
                        (format!("r:{id}"), "research", title.clone(), id.clone())
                    }
                    Source::Web { title, url, .. } => {
                        let label = if title.is_empty() { url } else { title };
                        (format!("w:{url}"), "web", label.clone(), String::new())
                    }
                    _ => continue,
                };
                node(&mut nodes, &id, kind, &label, &rf);
                edge(&mut edges, &k, &id, "cites");
            }
        }
        for l in db.n_links_all()? {
            if let Some(t) = l.target
                && ids.contains(&l.note_id)
                && ids.contains(&t)
            {
                edge(&mut edges, &key(l.note_id), &key(t), "links");
            }
        }
        for l in db.k_links()? {
            if !ids.contains(&l.note_id) {
                continue;
            }
            if let Some(t) = l.target_note.filter(|t| ids.contains(t)) {
                edge(&mut edges, &key(l.note_id), &key(t), "links");
            } else if let (Some(s), Some(p)) = (l.target_source, &l.target_path) {
                let id = format!("d:{s}:{p}");
                node(
                    &mut nodes,
                    &id,
                    "document",
                    p.rsplit('/').next().unwrap_or(p),
                    "",
                );
                edge(&mut edges, &key(l.note_id), &id, "links");
            }
        }
        for (t, n) in db.k_tag_edges()?.0 {
            if ids.contains(&n) {
                let id = format!("t:{t}");
                node(&mut nodes, &id, "tag", &t, &t);
                edge(&mut edges, &key(n), &id, "tagged");
            }
        }
        for e in &edges {
            for x in [&e.a, &e.b] {
                if let Some(n) = nodes.get_mut(x) {
                    n.degree += 1;
                }
            }
        }
        let total = nodes.len() as u32;
        let mut list: Vec<GraphNode> = nodes.into_values().collect();
        let center = match scope {
            GraphScope::Note { id } => key(i64::from(*id)),
            _ => String::new(),
        };
        list.sort_by(|a, b| {
            (b.id == center)
                .cmp(&(a.id == center))
                .then(b.degree.cmp(&a.degree))
                .then(a.id.cmp(&b.id))
        });
        list.truncate(GRAPH_NODES);
        let kept: HashSet<&str> = list.iter().map(|n| n.id.as_str()).collect();
        edges.retain(|e| kept.contains(e.a.as_str()) && kept.contains(e.b.as_str()));
        Ok(Graph {
            nodes: list,
            edges,
            total,
        })
    }
}

/// A record S cannot read is shown as having no sources, never guessed.
fn sources(r: &NoteRow) -> Vec<Source> {
    serde_json::from_str::<Vec<Source>>(&r.sources)
        .unwrap_or_default()
        .into_iter()
        .filter(Source::valid)
        .collect()
}

fn check_vars(v: &Vars) -> Res<Vars> {
    for s in [&v.date, &v.time, &v.title, &v.project] {
        if s.chars().count() > MAX_TITLE || s.chars().any(char::is_control) {
            return Err(NoteError::Invalid("nt.err.template"));
        }
    }
    Ok(v.clone())
}
