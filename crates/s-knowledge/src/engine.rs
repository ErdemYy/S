//! Knowledge engine: sources (explicit, previewed content-access grants), one cancellable indexing job at a time
//! with a small worker pool, the local keyword index, notes, tags, links, project knowledge and a bounded graph.
//!
//! Rules (ADR-0018):
//! - Nothing is read at start-up. The derived index file is attached lazily on first use.
//! - A source is added only through `plan_*` (metadata-only preview + single-use token) → `add_source(token)`.
//!   Registering a project does **not** grant content access.
//! - Every read is re-validated at the moment of use (`ScopedPath` + final-path check in `fsx::read_verified`).
//! - PDF/Office are parsed by the isolated helper; text/Markdown in-process with size limits.
//! - Sensitive-looking documents (by name or content) are not indexed and nothing of them is stored.
//! - Removing a source deletes its derived rows and optimises the index; notes are never touched by indexing.
use crate::discover::{self, Found, Limits, WalkStats};
use crate::fold::{self, fold, fts_expr, parse_query, snippet};
use crate::fsx::{self, ReadError};
use crate::helper::{Helper, HelperError, ParseKind};
use crate::links;
use crate::model::*;
use crate::rules;
use s_persistence::Db;
use s_persistence::knowledge::{KDocContent, KDocMeta, KDocRow, KFilter, KNoteRow, KSourceRow};
use s_security::confirm::{ConfirmError, Confirmations};
use s_security::scope::{ScopeError, ScopedPath, canonical, is_within};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::time::{Duration, Instant};

pub const PLAN_TTL: Duration = Duration::from_secs(300);
pub const INDEX_FILE: &str = "knowledge-index.db";
const PREVIEW_CHARS: usize = 40_000;
const SEARCH_CAP: i64 = 500;
pub const MAX_NOTE_BODY: usize = 200_000;
pub const MAX_TAGS: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    NotFound,
    OutOfScope,
    Busy,
    NoDatabase,
    /// the index file could not be used (i18n key)
    Unavailable(&'static str),
    Invalid(&'static str),
    Token(ConfirmError),
    Db(String),
}

impl From<s_persistence::PersistError> for EngineError {
    fn from(e: s_persistence::PersistError) -> Self {
        EngineError::Db(e.to_string())
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Revisions kept per note by default (Note Studio may keep fewer or more).
pub const NOTE_REVISIONS: i64 = 30;

pub fn now_ms() -> i64 {
    s_persistence::now_ms()
}

/// What a confirmed plan grants.
#[derive(Debug, Clone)]
pub struct PlanRecord {
    scope: SourceScope,
    path: PathBuf,
    project_id: Option<String>,
}

/// Called when an indexing job ends (the shell notifies the UI).
pub type Done = Arc<dyn Fn(Option<u32>, &str) + Send + Sync>;

struct Progress {
    discovered: AtomicU32,
    processed: AtomicU32,
    indexed: AtomicU32,
    unchanged: AtomicU32,
    skipped: AtomicU32,
    failed: AtomicU32,
    sources_left: AtomicU32,
    source: Mutex<Option<u32>>,
    extracting: AtomicBool,
}

struct Job {
    cancel: Arc<AtomicBool>,
    progress: Arc<Progress>,
    started: Instant,
    sources: Vec<i64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kx {
    Unattached,
    Ready,
    Failed(&'static str),
}

pub struct Engine {
    db: Option<Arc<Db>>,
    index_path: PathBuf,
    kx: Mutex<Kx>,
    job: Mutex<Option<Job>>,
    plans: Confirmations<PlanRecord>,
    limits: Mutex<Limits>,
    helper: Mutex<Option<Helper>>,
    /// Automated QA only (the shell sets it when its test data dir is valid): `s-test-*` folders directly in this
    /// folder (the system temp folder, which lies inside AppData) may be granted. Nothing else is relaxed.
    test_base: Mutex<Option<PathBuf>>,
}

/// Item queued for content extraction.
struct Work {
    doc_id: i64,
    path: PathBuf,
    root: PathBuf,
    kind: DocKind,
    name: String,
    rel: String,
    old_hash: Option<String>,
    old_state: String,
}

impl Engine {
    pub fn new(db: Option<Arc<Db>>, data_dir: &Path) -> Self {
        let limits = Limits::default();
        Engine {
            db,
            index_path: data_dir.join(INDEX_FILE),
            kx: Mutex::new(Kx::Unattached),
            job: Mutex::new(None),
            plans: Confirmations::new(PLAN_TTL),
            helper: Mutex::new(Helper::sibling(limits.timeout, limits.memory)),
            limits: Mutex::new(limits),
            test_base: Mutex::new(None),
        }
    }

    /// See `test_base`. The shell calls this only in validated test mode.
    pub fn allow_test_roots_in(&self, base: Option<PathBuf>) {
        *lock(&self.test_base) = base.and_then(|b| canonical(&b).ok());
    }

    /// `rules::forbidden_root`, except a test-mode `s-test-*` folder directly in the test base.
    pub fn forbidden(&self, p: &Path) -> bool {
        if !rules::forbidden_root(p) {
            return false;
        }
        let tb = lock(&self.test_base);
        let test_ok = tb.as_ref().is_some_and(|b| {
            p.strip_prefix(b)
                .ok()
                .and_then(|r| r.components().next())
                .is_some_and(|c| {
                    c.as_os_str()
                        .to_str()
                        .is_some_and(|n| n.starts_with("s-test-") && n.len() > 7)
                })
        });
        !test_ok
    }

    /// Test hook / shell: limits and helper location.
    pub fn set_limits(&self, l: Limits) {
        if let Some(h) = lock(&self.helper).as_mut() {
            h.timeout = l.timeout;
            h.memory = l.memory;
        }
        *lock(&self.limits) = l;
    }
    pub fn set_helper(&self, exe: Option<PathBuf>) {
        let l = lock(&self.limits).clone();
        *lock(&self.helper) = exe.map(|exe| Helper {
            exe,
            timeout: l.timeout,
            memory: l.memory,
        });
    }
    pub fn limits(&self) -> Limits {
        lock(&self.limits).clone()
    }

    fn db(&self) -> Result<&Arc<Db>, EngineError> {
        self.db.as_ref().ok_or(EngineError::NoDatabase)
    }

    /// The database with the derived index attached (lazily; a fresh index gets the note rows rebuilt).
    fn ix(&self) -> Result<&Arc<Db>, EngineError> {
        let db = self.db()?;
        let mut k = lock(&self.kx);
        match *k {
            Kx::Ready => return Ok(db),
            Kx::Failed(r) => return Err(EngineError::Unavailable(r)),
            Kx::Unattached => {}
        }
        match db.kx_attach(&self.index_path) {
            Ok(fresh) => {
                *k = Kx::Ready;
                drop(k);
                // a restore (S Backup) changed note rows while the index was not open
                let dirty = s_persistence::backup::NOTES_DIRTY;
                let restored = db.meta_get(dirty).ok().flatten().is_some_and(|v| v == "1");
                if fresh || restored {
                    self.reindex_notes();
                }
                if restored {
                    let _ = db.meta_set(dirty, "0");
                }
                Ok(db)
            }
            Err(s_persistence::PersistError::NewerSchema { .. }) => {
                *k = Kx::Failed("errors.knowledge.indexNewer");
                Err(EngineError::Unavailable("errors.knowledge.indexNewer"))
            }
            Err(_) => {
                *k = Kx::Failed("errors.knowledge.indexUnavailable");
                Err(EngineError::Unavailable(
                    "errors.knowledge.indexUnavailable",
                ))
            }
        }
    }

    fn reindex_notes(&self) {
        let Some(db) = self.db.as_ref() else { return };
        if let Ok(notes) = db.k_notes(None, None, None, 100_000) {
            for n in notes {
                let _ = db.kx_note_index(n.id, &fold(&n.title), &fold(&n.body));
            }
        }
        self.relink_all();
    }

    // ── links between notes (Phase 27) ──
    // A `[[Title]]` is bound to the note it names once, by id: renaming that note later does not break the link.

    /// Rebuild what is not bound yet, for every note that has a link.
    fn relink_all(&self) {
        let Some(db) = self.db.as_ref() else { return };
        for id in db.n_with_wiki().unwrap_or_default() {
            if let Ok(Some(n)) = db.k_note(id) {
                let _ = self.sync_links(id, &n.body);
            }
        }
        let _ = db.n_setting_put("links", "1");
    }

    /// The first use after an update from a version without the link table.
    fn ensure_links(&self) {
        if let Some(db) = self.db.as_ref()
            && !db.n_setting("links").ok().flatten().is_some_and(|v| v == "1")
        {
            self.relink_all();
        }
    }

    fn titles(&self) -> HashMap<String, Vec<i64>> {
        let mut m: HashMap<String, Vec<i64>> = HashMap::new();
        if let Some(db) = self.db.as_ref() {
            for (id, t) in db.n_titles().unwrap_or_default() {
                m.entry(fold(&t)).or_default().push(id);
            }
        }
        m
    }

    /// Bring the stored links of a note in line with its text. A link that is bound stays bound.
    pub fn sync_links(&self, id: i64, body: &str) -> Result<(), EngineError> {
        let db = self.db()?;
        let names = links::wiki_titles(body, 200);
        if names.is_empty() {
            return Ok(db.n_links_set(id, &[])?);
        }
        let old: HashMap<String, Option<i64>> = db
            .n_links_of(id)?
            .into_iter()
            .map(|l| (l.key, l.target))
            .collect();
        let mut titles: Option<HashMap<String, Vec<i64>>> = None;
        let mut rows: Vec<s_persistence::notes::NoteLinkRow> = Vec::new();
        for name in names {
            let key = fold(&name);
            if rows.iter().any(|r| r.key == key) {
                continue;
            }
            let (mut target, mut ambiguous) = (old.get(&key).copied().flatten(), false);
            if target.is_none() {
                let found = titles.get_or_insert_with(|| self.titles()).get(&key);
                let found: Vec<i64> = found
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|t| *t != id)
                    .collect();
                ambiguous = found.len() > 1;
                target = match found[..] {
                    [one] => Some(one),
                    _ => None,
                };
            }
            rows.push(s_persistence::notes::NoteLinkRow {
                note_id: id,
                key,
                label: name,
                target,
                ambiguous,
            });
        }
        Ok(db.n_links_set(id, &rows)?)
    }

    /// A note was written: search index, its own links, and (a new or changed title) links that were waiting for it.
    pub fn note_written(
        &self,
        id: i64,
        title: &str,
        body: &str,
        new_title: bool,
    ) -> Result<(), EngineError> {
        let db = self.db()?;
        if self.ix().is_ok() {
            db.kx_note_index(id, &fold(title), &fold(body))?;
        }
        self.sync_links(id, body)?;
        if new_title {
            let key = fold(title);
            let same = self.titles().remove(&key).unwrap_or_default();
            match same[..] {
                [one] => db.n_links_resolve(&key, Some(one))?,
                [] => 0,
                _ => db.n_links_resolve(&key, None)?,
            };
        }
        Ok(())
    }

    /// The database with the search index attached (Note Studio searches the same index).
    pub fn note_index(&self) -> Result<&Arc<Db>, EngineError> {
        self.ensure_links();
        self.ix()
    }

    // ── sources ──

    fn project_name(&self, id: &str) -> Option<String> {
        self.db
            .as_ref()?
            .project_get(id)
            .ok()
            .flatten()
            .map(|p| p.name)
    }

    fn source_of(&self, r: &KSourceRow) -> KnowledgeSource {
        let p = PathBuf::from(&r.path);
        let st = self
            .ix()
            .ok()
            .and_then(|db| db.kx_source_stats(r.id).ok())
            .unwrap_or_default();
        let scope = SourceScope::parse(&r.scope).unwrap_or(SourceScope::Folder);
        KnowledgeSource {
            id: r.id as u32,
            kind: scope.kind(),
            scope,
            label: p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| r.path.clone()),
            location: s_security::redact::redact(&r.path),
            project_id: r.project_id.clone(),
            project_name: r.project_id.as_deref().and_then(|id| self.project_name(id)),
            added_at: r.added_at as f64,
            last_indexed: r.last_indexed.map(|v| v as f64),
            last_result: r.last_result.clone(),
            docs: st.docs as u32,
            indexed: st.indexed as u32,
            failed: st.failed as u32,
            text_bytes: st.text_bytes as f64,
            file_bytes: st.file_bytes as f64,
            available: self.validated_root(r).is_ok(),
        }
    }

    pub fn sources(&self) -> Result<Vec<KnowledgeSource>, EngineError> {
        Ok(self
            .db()?
            .k_sources()?
            .iter()
            .map(|r| self.source_of(r))
            .collect())
    }

    /// The granted location as it is **now**: it must still exist, resolve to exactly the stored path (a folder
    /// replaced by a junction resolves elsewhere and is refused) and — for projects — lie inside the project's
    /// granted root.
    fn validated_root(&self, r: &KSourceRow) -> Result<PathBuf, EngineError> {
        let stored = PathBuf::from(&r.path);
        let c = canonical(&stored).map_err(|e| match e {
            ScopeError::NotFound => EngineError::NotFound,
            _ => EngineError::OutOfScope,
        })?;
        if !is_within(&c, &stored) || !is_within(&stored, &c) {
            return Err(EngineError::OutOfScope);
        }
        if let Some(pid) = &r.project_id {
            let db = self.db()?;
            let p = db.project_get(pid)?.ok_or(EngineError::NotFound)?;
            let root = db
                .roots_list()?
                .into_iter()
                .find(|x| x.id == p.root_id)
                .ok_or(EngineError::NotFound)?;
            ScopedPath::new(&c, &[PathBuf::from(&root.path)])
                .map_err(|_| EngineError::OutOfScope)?;
        }
        Ok(c)
    }

    fn preview(
        &self,
        scope: SourceScope,
        path: PathBuf,
        project_id: Option<String>,
    ) -> Result<SourcePlan, EngineError> {
        let l = self.limits();
        let (mut out, mut st) = (Vec::new(), WalkStats::default());
        let no = AtomicBool::new(false);
        discover::walk(
            &path,
            scope,
            &l,
            &no,
            Some(Instant::now() + l.preview_budget),
            &mut out,
            &mut st,
        );
        let mut by: HashMap<DocKind, u32> = HashMap::new();
        for f in &out {
            *by.entry(f.kind).or_default() += 1;
        }
        let mut by_kind: Vec<KindCount> = by
            .into_iter()
            .map(|(k, n)| KindCount {
                kind: Some(k),
                count: n,
            })
            .collect();
        by_kind.sort_by_key(|k| std::cmp::Reverse(k.count));
        let path_s = path.to_string_lossy().into_owned();
        let already = self
            .db()?
            .k_sources()?
            .iter()
            .any(|s| s.path.eq_ignore_ascii_case(&path_s) && s.scope == scope.as_str());
        let included = if scope == SourceScope::ProjectDocs {
            fsx::list_dir(&path)
                .map(|es| {
                    let mut v: Vec<String> = es
                        .iter()
                        .filter(|e| {
                            e.is_dir() && !e.is_reparse() && rules::project_docs_top(&e.name, true)
                        })
                        .map(|e| e.name.clone())
                        .collect();
                    v.sort();
                    v
                })
                .unwrap_or_default()
        } else {
            vec![]
        };
        let label = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let plan = SourcePlan {
            token: String::new(),
            kind: scope.kind(),
            scope,
            label,
            location: s_security::redact::redact(&path_s),
            project_name: project_id.as_deref().and_then(|id| self.project_name(id)),
            project_id: project_id.clone(),
            broad: scope == SourceScope::Folder && rules::broad_folder(&path),
            already,
            documents: out.len() as u32,
            by_kind,
            metadata_only: st.metadata_only,
            excluded_dirs: st.excluded_dirs,
            sensitive: st.sensitive,
            cloud_only: st.cloud,
            links_skipped: st.links,
            too_large: st.too_large,
            limited: st.limited,
            included,
            expires_ms: PLAN_TTL.as_millis() as f64,
        };
        let token = self.plans.issue(PlanRecord {
            scope,
            path,
            project_id,
        });
        Ok(SourcePlan { token, ..plan })
    }

    /// A folder the user picked in the native dialog. Drive roots, the profile root, Windows, program folders
    /// and AppData are refused; network paths are refused by `ScopedPath`.
    pub fn plan_folder(&self, picked: &Path) -> Result<SourcePlan, EngineError> {
        let sp = ScopedPath::root(picked).map_err(|e| match e {
            ScopeError::NotFound => EngineError::NotFound,
            _ => EngineError::Invalid("errors.knowledge.rootForbidden"),
        })?;
        if self.forbidden(sp.as_path()) || !sp.as_path().is_dir() {
            return Err(EngineError::Invalid("errors.knowledge.rootForbidden"));
        }
        self.preview(SourceScope::Folder, sp.into_path(), None)
    }

    /// One document the user picked in the native file dialog (supported type, not a sensitive name).
    pub fn plan_file(&self, picked: &Path) -> Result<SourcePlan, EngineError> {
        let c = canonical(picked).map_err(|e| match e {
            ScopeError::NotFound => EngineError::NotFound,
            _ => EngineError::Invalid("errors.knowledge.fileNotAllowed"),
        })?;
        let name = c
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = name
            .rsplit_once('.')
            .map(|x| x.1.to_ascii_lowercase())
            .unwrap_or_default();
        let ok_kind = rules::kind_of(&ext).is_some_and(|k| k != DocKind::Other);
        if !c.is_file()
            || !ok_kind
            || rules::sensitive_name(&name)
            || c.parent().is_none_or(|d| self.forbidden(d))
        {
            return Err(EngineError::Invalid("errors.knowledge.fileNotAllowed"));
        }
        self.preview(SourceScope::File, c, None)
    }

    /// Content access for a registered project (README/docs scope by default). The project's folder must still lie
    /// inside its granted Phase 04 root.
    pub fn plan_project(&self, project_id: &str, all: bool) -> Result<SourcePlan, EngineError> {
        let db = self.db()?;
        let p = db.project_get(project_id)?.ok_or(EngineError::NotFound)?;
        let root = db
            .roots_list()?
            .into_iter()
            .find(|r| r.id == p.root_id)
            .ok_or(EngineError::NotFound)?;
        let sp = ScopedPath::new(Path::new(&p.path), &[PathBuf::from(&root.path)]).map_err(
            |e| match e {
                ScopeError::NotFound => EngineError::NotFound,
                _ => EngineError::OutOfScope,
            },
        )?;
        let scope = if all {
            SourceScope::ProjectAll
        } else {
            SourceScope::ProjectDocs
        };
        self.preview(scope, sp.into_path(), Some(project_id.to_string()))
    }

    pub fn discard_plan(&self, token: &str) -> bool {
        self.plans.take(token).is_ok()
    }

    /// Grant content access from a confirmed preview. The location is validated again.
    pub fn add_source(&self, token: &str) -> Result<KnowledgeSource, EngineError> {
        let p = self.plans.take(token).map_err(EngineError::Token)?;
        let c = canonical(&p.path).map_err(|_| EngineError::NotFound)?;
        if !is_within(&c, &p.path) || !is_within(&p.path, &c) {
            return Err(EngineError::OutOfScope);
        }
        let kind = match p.scope.kind() {
            SourceKind::File => "file",
            SourceKind::Folder => "folder",
            SourceKind::Project => "project",
        };
        let db = self.db()?;
        let id = db.k_source_add(
            kind,
            &c.to_string_lossy(),
            p.project_id.as_deref(),
            p.scope.as_str(),
        )?;
        let row = db.k_source(id)?.ok_or(EngineError::NotFound)?;
        Ok(self.source_of(&row))
    }

    /// Revoke a source: indexing of it stops, its documents, extracted text and index entries are deleted.
    pub fn remove_source(&self, id: i64) -> Result<usize, EngineError> {
        let db = self.db()?;
        db.k_source(id)?.ok_or(EngineError::NotFound)?;
        if let Some(j) = lock(&self.job).as_ref()
            && j.sources.contains(&id)
        {
            j.cancel.store(true, Ordering::Relaxed);
        }
        // wait (bounded) for a running job to let go of this source
        let t = Instant::now();
        while self.running() && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.ix();
        Ok(db.k_source_remove(id)?)
    }

    // ── indexing ──

    fn running(&self) -> bool {
        lock(&self.job).is_some()
    }

    pub fn status(&self) -> IndexStatus {
        match lock(&self.job).as_ref() {
            None => IndexStatus {
                phase: IndexPhase::Idle,
                source_id: None,
                sources_left: 0,
                discovered: 0,
                processed: 0,
                indexed: 0,
                unchanged: 0,
                skipped: 0,
                failed: 0,
                elapsed_ms: 0.0,
                cancelling: false,
            },
            Some(j) => {
                let p = &j.progress;
                IndexStatus {
                    phase: if p.extracting.load(Ordering::Relaxed) {
                        IndexPhase::Extracting
                    } else {
                        IndexPhase::Discovering
                    },
                    source_id: *lock(&p.source),
                    sources_left: p.sources_left.load(Ordering::Relaxed),
                    discovered: p.discovered.load(Ordering::Relaxed),
                    processed: p.processed.load(Ordering::Relaxed),
                    indexed: p.indexed.load(Ordering::Relaxed),
                    unchanged: p.unchanged.load(Ordering::Relaxed),
                    skipped: p.skipped.load(Ordering::Relaxed),
                    failed: p.failed.load(Ordering::Relaxed),
                    elapsed_ms: j.started.elapsed().as_millis() as f64,
                    cancelling: j.cancel.load(Ordering::Relaxed),
                }
            }
        }
    }

    pub fn cancel(&self) -> bool {
        match lock(&self.job).as_ref() {
            Some(j) => {
                j.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    /// Start indexing one source (or all when `None`) on a background thread.
    pub fn start_index(
        self: &Arc<Self>,
        source: Option<i64>,
        done: Done,
    ) -> Result<(), EngineError> {
        self.ix()?;
        let db = self.db()?;
        let ids: Vec<i64> = match source {
            Some(id) => {
                db.k_source(id)?.ok_or(EngineError::NotFound)?;
                vec![id]
            }
            None => db.k_sources()?.iter().map(|s| s.id).collect(),
        };
        if ids.is_empty() {
            return Err(EngineError::Invalid("errors.knowledge.noSources"));
        }
        let mut job = lock(&self.job);
        if job.is_some() {
            return Err(EngineError::Busy);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Progress {
            discovered: AtomicU32::new(0),
            processed: AtomicU32::new(0),
            indexed: AtomicU32::new(0),
            unchanged: AtomicU32::new(0),
            skipped: AtomicU32::new(0),
            failed: AtomicU32::new(0),
            sources_left: AtomicU32::new(ids.len() as u32),
            source: Mutex::new(None),
            extracting: AtomicBool::new(false),
        });
        *job = Some(Job {
            cancel: cancel.clone(),
            progress: progress.clone(),
            started: Instant::now(),
            sources: ids.clone(),
        });
        drop(job);
        let me = self.clone();
        std::thread::Builder::new()
            .name("s-knowledge-index".into())
            .spawn(move || {
                let mut last = "ok";
                let single = ids.len() == 1;
                for id in &ids {
                    *lock(&progress.source) = Some(*id as u32);
                    let r = me.index_source(*id, &cancel, &progress);
                    progress.sources_left.fetch_sub(1, Ordering::Relaxed);
                    if r != "ok" {
                        last = r;
                    }
                    if cancel.load(Ordering::Relaxed) {
                        last = "cancelled";
                        break;
                    }
                }
                *lock(&me.job) = None;
                done(single.then(|| ids[0] as u32), last);
            })
            .map_err(|_| {
                *lock(&self.job) = None;
                EngineError::Busy
            })?;
        Ok(())
    }

    /// Index one source synchronously (the job thread calls this). Returns the result word.
    fn index_source(
        &self,
        id: i64,
        cancel: &Arc<AtomicBool>,
        progress: &Arc<Progress>,
    ) -> &'static str {
        let Ok(db) = self.ix() else { return "failed" };
        let Ok(Some(row)) = db.k_source(id) else {
            return "failed";
        };
        let root = match self.validated_root(&row) {
            Ok(r) => r,
            Err(_) => {
                let _ = db.k_source_set_result(id, now_ms(), "unavailable");
                return "unavailable";
            }
        };
        let scope = SourceScope::parse(&row.scope).unwrap_or(SourceScope::Folder);
        let l = self.limits();
        let walk_started = now_ms();
        progress.extracting.store(false, Ordering::Relaxed);
        let (mut found, mut st) = (Vec::new(), WalkStats::default());
        discover::walk(&root, scope, &l, cancel, None, &mut found, &mut st);
        progress
            .discovered
            .fetch_add(found.len() as u32, Ordering::Relaxed);
        // the root a document path is checked against: the folder, or for a single file its folder
        let base = if scope == SourceScope::File {
            root.parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| root.clone())
        } else {
            root.clone()
        };
        let mut queue: Vec<Work> = Vec::new();
        for f in &found {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let cat = rules::category(&f.rel, &f.name);
            let meta = KDocMeta {
                source_id: id,
                rel_path: &f.rel,
                name: &f.name,
                ext: &f.ext,
                kind: f.kind.as_str(),
                category: cat.as_str(),
                size: f.size as i64,
                mtime: f.mtime,
            };
            let Ok((doc_id, changed)) = db.kx_doc_upsert(&meta) else {
                progress.failed.fetch_add(1, Ordering::Relaxed);
                continue;
            };
            if let Some(state) = static_state(f) {
                // metadata-only documents are rewritten only when the file or its classification changed
                let same = !changed
                    && db
                        .kx_doc(doc_id)
                        .ok()
                        .flatten()
                        .is_some_and(|d| d.state == state);
                if !same {
                    let _ = db.kx_doc_set_content(doc_id, &empty_content(state));
                }
                progress.skipped.fetch_add(1, Ordering::Relaxed);
                progress.processed.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let old = db.kx_doc(doc_id).ok().flatten();
            let old_state = old.as_ref().map(|d| d.state.clone()).unwrap_or_default();
            let retry = matches!(
                old_state.as_str(),
                "pending" | "failed" | "timeout" | "denied" | "missing"
            );
            if !changed && !retry {
                progress.unchanged.fetch_add(1, Ordering::Relaxed);
                progress.processed.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            let path = if scope == SourceScope::File {
                root.clone()
            } else {
                f.rel.split('/').fold(root.clone(), |p, s| p.join(s))
            };
            queue.push(Work {
                doc_id,
                path,
                root: base.clone(),
                kind: f.kind,
                name: f.name.clone(),
                rel: f.rel.clone(),
                old_hash: old.and_then(|d| d.hash),
                old_state,
            });
        }
        progress.extracting.store(true, Ordering::Relaxed);
        let md_refs: Mutex<Vec<(i64, String, Vec<String>)>> = Mutex::new(Vec::new());
        let budget_hit = AtomicBool::new(false);
        let budget = AtomicI64::new(db.kx_stats().map(|s| s.text_bytes).unwrap_or(0));
        let helper = lock(&self.helper).clone();
        let (tx, rx) = mpsc::channel::<Work>();
        let rx = Mutex::new(rx);
        std::thread::scope(|s| {
            for _ in 0..l.workers.max(1) {
                s.spawn(|| {
                    loop {
                        let w = { lock(&rx).recv() };
                        let Ok(w) = w else { break };
                        if cancel.load(Ordering::Relaxed) {
                            continue;
                        }
                        let r =
                            extract(db, &w, &l, helper.as_ref(), &budget_hit, &budget, &md_refs);
                        match r {
                            Outcome::Indexed => progress.indexed.fetch_add(1, Ordering::Relaxed),
                            Outcome::Unchanged => {
                                progress.unchanged.fetch_add(1, Ordering::Relaxed)
                            }
                            Outcome::Skipped => progress.skipped.fetch_add(1, Ordering::Relaxed),
                            Outcome::Failed => progress.failed.fetch_add(1, Ordering::Relaxed),
                        };
                        progress.processed.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
            for w in queue {
                if tx.send(w).is_err() {
                    break;
                }
            }
            drop(tx);
        });
        // verified relative Markdown links between indexed documents of this source
        for (from, rel, raw) in lock(&md_refs).drain(..) {
            let targets: Vec<i64> = raw
                .iter()
                .filter_map(|t| links::resolve(&rel, t))
                .filter_map(|r| db.kx_doc_by_path(id, &r).ok().flatten())
                .filter(|d| d.state != "missing")
                .map(|d| d.id)
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            let _ = db.kx_set_refs(from, &targets);
        }
        let cancelled = cancel.load(Ordering::Relaxed);
        // missing documents are inferred only from a complete walk
        if !cancelled && !st.limited {
            let _ = db.kx_mark_missing(id, walk_started);
        }
        db.kx_checkpoint();
        let result = if cancelled {
            "cancelled"
        } else if st.limited || budget_hit.load(Ordering::Relaxed) {
            "limit"
        } else {
            "ok"
        };
        let _ = db.k_source_set_result(id, now_ms(), result);
        result
    }

    // ── search ──

    pub fn search(&self, q: &SearchQuery) -> Result<SearchPage, EngineError> {
        let t0 = Instant::now();
        let parsed = parse_query(&q.text).map_err(|e| match e {
            fold::QueryError::Empty => EngineError::Invalid("errors.knowledge.queryEmpty"),
            fold::QueryError::TooLong => EngineError::Invalid("errors.knowledge.queryTooLong"),
            fold::QueryError::TooManyTerms => EngineError::Invalid("errors.knowledge.queryTooMany"),
        })?;
        let expr = fts_expr(&parsed);
        let needles = parsed.needles();
        let db = self.ix()?;
        let tag = q.tag.as_deref().map(str::trim);
        let f = KFilter {
            project_id: q.project_id.as_deref(),
            kind: q.kind.map(DocKind::as_str),
            source_id: q.source_id.map(i64::from),
            tag,
            from: q.from.map(|v| v as i64),
            to: q.to.map(|v| v as i64),
            state: None,
        };
        let mut rows: Vec<(HitKind, i64, f64)> = Vec::new();
        if q.scope != SearchScope::Notes {
            rows.extend(
                db.kx_search_docs(&expr, &f, SEARCH_CAP)?
                    .into_iter()
                    .map(|(id, s)| (HitKind::Document, id, s)),
            );
        }
        if q.scope != SearchScope::Documents && q.kind.is_none() && q.source_id.is_none() {
            rows.extend(
                db.kx_search_notes(&expr, &f, SEARCH_CAP)?
                    .into_iter()
                    .map(|(id, s)| (HitKind::Note, id, s)),
            );
        }
        rows.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        let total = rows.len() as u32;
        let capped = rows.len() as i64 >= SEARCH_CAP;
        let mut hits = Vec::new();
        for (kind, id, score) in rows
            .into_iter()
            .skip(q.offset as usize)
            .take(q.limit as usize)
        {
            match kind {
                HitKind::Document => {
                    let Some(d) = db.kx_doc(id)? else { continue };
                    let text = db.kx_doc_text(id)?.unwrap_or_default();
                    let title = d.title.clone().unwrap_or_else(|| d.name.clone());
                    hits.push(SearchHit {
                        kind,
                        id: id as u32,
                        title_segs: snippet(&title, &needles, 160),
                        title,
                        doc_kind: Some(DocKind::parse(&d.kind)),
                        category: Some(DocCategory::parse(&d.category)),
                        project_id: self.doc_project(&d),
                        mtime: d.mtime as f64,
                        score: -score,
                        snippet: snippet(&text, &needles, 220),
                    });
                }
                HitKind::Note => {
                    let Some(n) = db.k_note(id)? else { continue };
                    hits.push(SearchHit {
                        kind,
                        id: id as u32,
                        title_segs: snippet(&n.title, &needles, 160),
                        title: n.title.clone(),
                        doc_kind: None,
                        category: None,
                        project_id: n.project_id.clone(),
                        mtime: n.updated_at as f64,
                        score: -score,
                        snippet: snippet(&n.body, &needles, 220),
                    });
                }
            }
        }
        Ok(SearchPage {
            hits,
            total,
            capped,
            took_ms: t0.elapsed().as_secs_f64() * 1000.0,
            terms: needles,
        })
    }

    /// Phase 11 adapter (local only, typed, bounded): best passages for a question. Nothing is sent anywhere —
    /// a future assistant must still ask the user before any passage leaves the computer.
    pub fn retrieve(
        &self,
        question: &str,
        project_id: Option<&str>,
        k: usize,
    ) -> Result<Vec<RetrievedPassage>, EngineError> {
        let page = self.search(&SearchQuery {
            text: question.chars().take(fold::MAX_QUERY_CHARS).collect(),
            scope: SearchScope::All,
            project_id: project_id.map(str::to_string),
            kind: None,
            tag: None,
            source_id: None,
            from: None,
            to: None,
            offset: 0,
            limit: k.clamp(1, 10) as u32,
        })?;
        Ok(page
            .hits
            .into_iter()
            .map(|h| RetrievedPassage {
                kind: h.kind,
                id: h.id,
                passage: h
                    .snippet
                    .iter()
                    .map(|s| s.text.as_str())
                    .collect::<String>()
                    .chars()
                    .take(600)
                    .collect(),
                title: h.title,
                score: h.score,
                project_id: h.project_id,
            })
            .collect())
    }

    // ── documents ──

    fn source_project(&self, source_id: i64) -> Option<String> {
        self.db
            .as_ref()?
            .k_source(source_id)
            .ok()
            .flatten()?
            .project_id
    }
    fn doc_project(&self, d: &KDocRow) -> Option<String> {
        self.source_project(d.source_id)
    }

    fn summary(&self, d: &KDocRow) -> DocSummary {
        let tags = self
            .db
            .as_ref()
            .and_then(|db| db.k_doc_tags(d.source_id, &d.rel_path).ok())
            .unwrap_or_default();
        DocSummary {
            id: d.id as u32,
            source_id: d.source_id as u32,
            name: d.name.clone(),
            rel_path: d.rel_path.clone(),
            kind: DocKind::parse(&d.kind),
            category: DocCategory::parse(&d.category),
            state: DocState::parse(&d.state),
            size: d.size as f64,
            mtime: d.mtime as f64,
            indexed_at: d.indexed_at.map(|v| v as f64),
            project_id: self.doc_project(d),
            title: d.title.clone(),
            text_len: d.text_len.clamp(0, u32::MAX as i64) as u32,
            truncated: d.truncated,
            tags,
        }
    }

    pub fn documents(&self, q: &DocQuery) -> Result<DocPage, EngineError> {
        let db = self.ix()?;
        let f = KFilter {
            project_id: q.project_id.as_deref(),
            kind: q.kind.map(DocKind::as_str),
            source_id: q.source_id.map(i64::from),
            tag: q.tag.as_deref(),
            from: None,
            to: None,
            state: q.state.map(DocState::as_str),
        };
        let sort = match q.sort {
            DocSort::Name => "name",
            DocSort::Size => "size",
            DocSort::Recent => "mtime",
        };
        let (rows, total) = db.kx_docs(&f, sort, q.offset as i64, q.limit as i64)?;
        Ok(DocPage {
            docs: rows.iter().map(|d| self.summary(d)).collect(),
            total: total as u32,
        })
    }

    fn doc_ref(&self, id: i64) -> Option<DocRef> {
        let d = self.db.as_ref()?.kx_doc(id).ok()??;
        Some(DocRef {
            id: d.id as u32,
            name: d.title.clone().unwrap_or(d.name),
            kind: DocKind::parse(&d.kind),
            state: DocState::parse(&d.state),
        })
    }

    pub fn document(&self, id: i64) -> Result<DocDetail, EngineError> {
        let db = self.ix()?;
        let d = db.kx_doc(id)?.ok_or(EngineError::NotFound)?;
        let src = db.k_source(d.source_id)?.ok_or(EngineError::NotFound)?;
        let text = db.kx_doc_text(id)?;
        let (preview, preview_truncated) = match text {
            Some(t) => {
                let n = t.chars().count();
                (
                    Some(t.chars().take(PREVIEW_CHARS).collect::<String>()),
                    n > PREVIEW_CHARS,
                )
            }
            None => (None, false),
        };
        let (out, inc) = db.kx_refs_of(id)?;
        let notes = db
            .k_links()?
            .into_iter()
            .filter(|l| {
                l.target_source == Some(d.source_id)
                    && l.target_path
                        .as_deref()
                        .is_some_and(|p| p.eq_ignore_ascii_case(&d.rel_path))
            })
            .filter_map(|l| {
                db.k_note(l.note_id).ok().flatten().map(|n| NoteRef {
                    id: n.id as u32,
                    title: n.title,
                    link_id: l.id as u32,
                })
            })
            .collect();
        let meta: DocMeta = d
            .meta
            .as_deref()
            .and_then(|m| serde_json::from_str(m).ok())
            .unwrap_or_default();
        let can_open = self.doc_path(id).is_ok();
        Ok(DocDetail {
            doc: self.summary(&d),
            meta,
            source_label: Path::new(&src.path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            preview,
            preview_truncated,
            refs: out.into_iter().filter_map(|i| self.doc_ref(i)).collect(),
            backrefs: inc.into_iter().filter_map(|i| self.doc_ref(i)).collect(),
            notes,
            can_open,
        })
    }

    /// The validated location of a document, for "open" / "show in Explorer": its source must still be valid,
    /// the file must exist inside it, and its type must be a supported document (never macro-enabled, legacy
    /// binary or sensitive files).
    pub fn doc_path(&self, id: i64) -> Result<ScopedPath, EngineError> {
        let db = self.ix()?;
        let d = db.kx_doc(id)?.ok_or(EngineError::NotFound)?;
        let kind = DocKind::parse(&d.kind);
        let state = DocState::parse(&d.state);
        if kind == DocKind::Other || matches!(state, DocState::Sensitive | DocState::Missing) {
            return Err(EngineError::Invalid("errors.knowledge.cannotOpen"));
        }
        let src = db.k_source(d.source_id)?.ok_or(EngineError::NotFound)?;
        let root = self.validated_root(&src)?;
        let scope = SourceScope::parse(&src.scope).unwrap_or(SourceScope::Folder);
        let (path, within) = if scope == SourceScope::File {
            (
                root.clone(),
                root.parent().map(Path::to_path_buf).unwrap_or_default(),
            )
        } else {
            (
                d.rel_path.split('/').fold(root.clone(), |p, s| p.join(s)),
                root,
            )
        };
        let sp = ScopedPath::new(&path, &[within]).map_err(|e| match e {
            ScopeError::NotFound => EngineError::NotFound,
            _ => EngineError::OutOfScope,
        })?;
        if !sp.as_path().is_file() {
            return Err(EngineError::NotFound);
        }
        Ok(sp)
    }

    pub fn set_doc_tags(&self, id: i64, tags: &[String]) -> Result<Vec<String>, EngineError> {
        let tags = clean_tags(tags)?;
        let db = self.ix()?;
        let d = db.kx_doc(id)?.ok_or(EngineError::NotFound)?;
        db.k_doc_set_tags(d.source_id, &d.rel_path, &tags)?;
        Ok(db.k_doc_tags(d.source_id, &d.rel_path)?)
    }

    pub fn tags(&self) -> Result<Vec<TagCount>, EngineError> {
        Ok(self
            .db()?
            .k_tags()?
            .into_iter()
            .map(|(name, n, d)| TagCount {
                name,
                notes: n as u32,
                docs: d as u32,
            })
            .collect())
    }

    // ── notes ──

    fn note_summary(&self, n: &KNoteRow) -> NoteSummary {
        let tags = self
            .db
            .as_ref()
            .and_then(|db| db.k_note_tags(n.id).ok())
            .unwrap_or_default();
        NoteSummary {
            id: n.id as u32,
            title: n.title.clone(),
            project_id: n.project_id.clone(),
            favorite: n.favorite,
            created_at: n.created_at as f64,
            updated_at: n.updated_at as f64,
            tags,
            excerpt: n
                .body
                .chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .take(160)
                .collect(),
        }
    }

    pub fn notes(
        &self,
        project_id: Option<&str>,
        favorite: Option<bool>,
        tag: Option<&str>,
    ) -> Result<Vec<NoteSummary>, EngineError> {
        Ok(self
            .db()?
            .k_notes(project_id, favorite, tag, 500)?
            .iter()
            .map(|n| self.note_summary(n))
            .collect())
    }

    fn check_note(&self, input: &NoteInput) -> Result<(String, Vec<String>), EngineError> {
        let title = input.title.trim().to_string();
        let n = title.chars().count();
        if n == 0 || n > 200 || title.chars().any(char::is_control) {
            return Err(EngineError::Invalid("errors.knowledge.noteTitle"));
        }
        if input.body.chars().count() > MAX_NOTE_BODY
            || input
                .body
                .chars()
                .any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r')
        {
            return Err(EngineError::Invalid("errors.knowledge.noteBody"));
        }
        if let Some(p) = &input.project_id
            && self.db()?.project_get(p)?.is_none()
        {
            return Err(EngineError::Invalid("errors.knowledge.noteProject"));
        }
        Ok((title, clean_tags(&input.tags)?))
    }

    pub fn create_note(&self, input: &NoteInput) -> Result<NoteDetail, EngineError> {
        let (title, tags) = self.check_note(input)?;
        let db = self.db()?;
        let id = db.k_note_create(
            &title,
            &input.body,
            input.project_id.as_deref(),
            input.favorite,
        )?;
        db.k_note_set_tags(id, &tags)?;
        self.note_written(id, &title, &input.body, true)?;
        self.note(id)
    }

    pub fn update_note(&self, id: i64, input: &NoteInput) -> Result<NoteDetail, EngineError> {
        let (title, tags) = self.check_note(input)?;
        let db = self.db()?;
        let old = db.k_note(id)?.ok_or(EngineError::NotFound)?;
        if old.body != input.body && !old.body.is_empty() {
            // the Knowledge screen has no conflict check: what it overwrites stays in the note's history
            db.n_snapshot(id, "knowledge", NOTE_REVISIONS)?;
        }
        if !db.k_note_update(
            id,
            &title,
            &input.body,
            input.project_id.as_deref(),
            input.favorite,
        )? {
            return Err(EngineError::NotFound);
        }
        db.k_note_set_tags(id, &tags)?;
        self.note_written(id, &title, &input.body, old.title != title)?;
        self.note(id)
    }

    pub fn set_favorite(&self, id: i64, favorite: bool) -> Result<(), EngineError> {
        if self.db()?.k_note_set_favorite(id, favorite)? {
            Ok(())
        } else {
            Err(EngineError::NotFound)
        }
    }

    /// Moves S's own note to the Note Studio trash (Phase 27). No file is touched.
    pub fn delete_note(&self, id: i64) -> Result<(), EngineError> {
        let _ = self.ix();
        if self.db()?.n_trash(id, true)? {
            Ok(())
        } else {
            Err(EngineError::NotFound)
        }
    }

    pub fn note(&self, id: i64) -> Result<NoteDetail, EngineError> {
        let db = self.db()?;
        let n = db.k_note(id)?.ok_or(EngineError::NotFound)?;
        let _ = self.ix();
        let mut links_out = Vec::new();
        let all_links = db.k_links()?;
        for l in all_links.iter().filter(|l| l.note_id == id) {
            if let Some(t) = l.target_note {
                let tn = db.k_note(t)?;
                links_out.push(NoteLink {
                    id: l.id as u32,
                    kind: TargetKind::Note,
                    target_id: Some(t as u32),
                    title: tn.as_ref().map(|x| x.title.clone()).unwrap_or_default(),
                    origin: LinkOrigin::User,
                    broken: tn.is_none(),
                });
            } else if let (Some(s), Some(p)) = (l.target_source, &l.target_path) {
                let d = db.kx_doc_by_path(s, p).ok().flatten();
                links_out.push(NoteLink {
                    id: l.id as u32,
                    kind: TargetKind::Document,
                    target_id: d.as_ref().map(|d| d.id as u32),
                    title: d
                        .as_ref()
                        .map(|d| d.title.clone().unwrap_or(d.name.clone()))
                        .unwrap_or_else(|| p.rsplit('/').next().unwrap_or(p).to_string()),
                    origin: LinkOrigin::User,
                    broken: d.as_ref().is_none_or(|d| d.state == "missing"),
                });
            }
        }
        self.ensure_links();
        for w in db.n_links_of(id)? {
            let t = w.target.filter(|t| db.k_note(*t).ok().flatten().is_some());
            links_out.push(NoteLink {
                id: 0,
                kind: TargetKind::Note,
                target_id: t.map(|v| v as u32),
                title: w.label,
                origin: LinkOrigin::Wiki,
                broken: t.is_none(),
            });
        }
        // backlinks: user links to this note + wiki links naming it
        let mut back: Vec<NoteRef> = all_links
            .iter()
            .filter(|l| l.target_note == Some(id))
            .filter_map(|l| {
                db.k_note(l.note_id).ok().flatten().map(|x| NoteRef {
                    id: x.id as u32,
                    title: x.title,
                    link_id: l.id as u32,
                })
            })
            .collect();
        for l in db.n_links_to(id)? {
            if l.note_id != id
                && !back.iter().any(|b| b.id == l.note_id as u32)
                && let Some(other) = db.k_note(l.note_id)?
            {
                back.push(NoteRef {
                    id: other.id as u32,
                    title: other.title,
                    link_id: 0,
                });
            }
        }
        Ok(NoteDetail {
            note: self.note_summary(&n),
            body: n.body,
            links: links_out,
            backlinks: back,
        })
    }

    /// A user link from a note to another note or to a document.
    pub fn link(&self, note_id: i64, kind: TargetKind, target: i64) -> Result<u32, EngineError> {
        let db = self.db()?;
        db.k_note(note_id)?.ok_or(EngineError::NotFound)?;
        let id = match kind {
            TargetKind::Note => {
                if target == note_id {
                    return Err(EngineError::Invalid("errors.knowledge.linkSelf"));
                }
                db.k_note(target)?.ok_or(EngineError::NotFound)?;
                db.k_link_add(note_id, Some(target), None)?
            }
            TargetKind::Document => {
                let d = self.ix()?.kx_doc(target)?.ok_or(EngineError::NotFound)?;
                db.k_link_add(note_id, None, Some((d.source_id, &d.rel_path)))?
            }
        };
        Ok(id as u32)
    }

    pub fn unlink(&self, link_id: i64) -> Result<(), EngineError> {
        if self.db()?.k_link_remove(link_id)? {
            Ok(())
        } else {
            Err(EngineError::NotFound)
        }
    }

    // ── overview, projects, graph, maintenance ──

    pub fn overview(&self) -> Result<KnowledgeOverview, EngineError> {
        let db = self.db()?;
        let (available, reason) = match self.ix() {
            Ok(_) => (true, None),
            Err(EngineError::Unavailable(r)) => (false, Some(r.to_string())),
            Err(e) => return Err(e),
        };
        let st = if available {
            db.kx_stats()?
        } else {
            Default::default()
        };
        let sources = self.sources()?;
        let last = sources
            .iter()
            .filter_map(|s| s.last_indexed)
            .fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a| a.max(b))));
        let recent = if available {
            self.documents(&DocQuery {
                source_id: None,
                project_id: None,
                kind: None,
                state: Some(DocState::Indexed),
                tag: None,
                sort: DocSort::Recent,
                offset: 0,
                limit: 6,
            })?
            .docs
        } else {
            vec![]
        };
        let l = self.limits();
        Ok(KnowledgeOverview {
            available,
            reason,
            status: self.status(),
            docs: st.docs as u32,
            indexed: st.indexed as u32,
            failed: st.failed as u32,
            notes: db.k_note_count()? as u32,
            tags: db.k_tags()?.len() as u32,
            index_bytes: if available {
                db.kx_size().unwrap_or(0) as f64
            } else {
                0.0
            },
            text_bytes: st.text_bytes as f64,
            last_indexed: last,
            limits: KnowledgeLimits {
                max_docs_per_source: l.max_docs as u32,
                max_file_mb: (l.max_file / (1024 * 1024)) as u32,
                max_text_chars: l.max_text_chars as u32,
                max_index_mb: (l.max_index_bytes / (1024 * 1024)) as u32,
                parse_timeout_s: l.timeout.as_secs() as u32,
                workers: l.workers as u32,
            },
            recent,
            favorite_notes: self
                .notes(None, Some(true), None)?
                .into_iter()
                .take(6)
                .collect(),
            sources,
        })
    }

    pub fn project(&self, project_id: &str) -> Result<ProjectKnowledge, EngineError> {
        let db = self.db()?;
        db.project_get(project_id)?.ok_or(EngineError::NotFound)?;
        let sources: Vec<KnowledgeSource> = self
            .sources()?
            .into_iter()
            .filter(|s| s.project_id.as_deref() == Some(project_id))
            .collect();
        let q = |cat: Option<DocCategory>, limit: u32| -> Result<Vec<DocSummary>, EngineError> {
            let page = self.documents(&DocQuery {
                source_id: None,
                project_id: Some(project_id.to_string()),
                kind: None,
                state: None,
                tag: None,
                sort: DocSort::Recent,
                offset: 0,
                limit: if cat.is_some() { 400 } else { limit },
            })?;
            Ok(page
                .docs
                .into_iter()
                .filter(|d| cat.is_none_or(|c| d.category == c))
                .take(limit as usize)
                .collect())
        };
        let ready = self.ix().is_ok();
        let (docs, indexed) = sources
            .iter()
            .fold((0, 0), |a, s| (a.0 + s.docs, a.1 + s.indexed));
        Ok(ProjectKnowledge {
            project_id: project_id.to_string(),
            docs,
            indexed,
            adrs: if ready {
                q(Some(DocCategory::Adr), 30)?
            } else {
                vec![]
            },
            reports: if ready {
                q(Some(DocCategory::Report), 30)?
            } else {
                vec![]
            },
            recent: if ready { q(None, 8)? } else { vec![] },
            notes: self.notes(Some(project_id), None, None)?,
            sources,
        })
    }

    /// Delete every derived row and compact the index file. Sources, notes, tags and links stay.
    pub fn clear_index(&self) -> Result<usize, EngineError> {
        if self.running() {
            return Err(EngineError::Busy);
        }
        let n = self.ix()?.kx_clear()?;
        self.reindex_notes();
        Ok(n)
    }

    pub fn graph(
        &self,
        project_id: Option<&str>,
        max_nodes: usize,
    ) -> Result<KnowledgeGraph, EngineError> {
        crate::graph::build(self, project_id, max_nodes)
    }

    // accessors for graph building
    pub(crate) fn graph_db(&self) -> Result<&Arc<Db>, EngineError> {
        self.ix()
    }
    pub(crate) fn graph_project_name(&self, id: &str) -> Option<String> {
        self.project_name(id)
    }
    pub(crate) fn graph_wiki_targets(&self) -> Vec<(i64, i64)> {
        self.ensure_links();
        let Some(db) = self.db.as_ref() else {
            return vec![];
        };
        db.n_links_all()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|l| l.target.filter(|t| *t != l.note_id).map(|t| (l.note_id, t)))
            .collect()
    }
}

pub fn clean_tags(tags: &[String]) -> Result<Vec<String>, EngineError> {
    if tags.len() > MAX_TAGS {
        return Err(EngineError::Invalid("errors.knowledge.tags"));
    }
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = t.trim();
        let n = t.chars().count();
        if n == 0
            || n > 40
            || !t
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ' | '.'))
        {
            return Err(EngineError::Invalid("errors.knowledge.tags"));
        }
        if !out.iter().any(|o| fold(o) == fold(t)) {
            out.push(t.to_string());
        }
    }
    Ok(out)
}

/// A state known from metadata alone (nothing is read).
fn static_state(f: &Found) -> Option<&'static str> {
    if f.kind == DocKind::Other {
        Some("unsupported")
    } else if f.sensitive {
        Some("sensitive")
    } else if f.cloud {
        Some("cloudOnly")
    } else if f.too_large {
        Some("tooLarge")
    } else {
        None
    }
}

fn empty_content(state: &str) -> KDocContent<'_> {
    KDocContent {
        state,
        hash: None,
        text: None,
        fold: None,
        truncated: false,
        title: None,
        meta: None,
    }
}

enum Outcome {
    Indexed,
    Unchanged,
    Skipped,
    Failed,
}

/// Decode a text file: UTF-8 (BOM removed), UTF-16 with BOM, otherwise lossy UTF-8.
fn decode_text(b: &[u8]) -> String {
    if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(r).into_owned();
    }
    if let Some(r) = b.strip_prefix(&[0xFF, 0xFE]) {
        return String::from_utf16_lossy(
            &r.as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes(*c))
                .collect::<Vec<_>>(),
        );
    }
    if let Some(r) = b.strip_prefix(&[0xFE, 0xFF]) {
        return String::from_utf16_lossy(
            &r.as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect::<Vec<_>>(),
        );
    }
    String::from_utf8_lossy(b).into_owned()
}

/// First Markdown heading (`# Title`) as the document title.
fn md_title(text: &str) -> Option<String> {
    text.lines()
        .take(40)
        .find_map(|l| l.strip_prefix("# "))
        .map(|t| t.trim().chars().take(200).collect::<String>())
        .filter(|t| !t.is_empty())
}

fn extract(
    db: &Db,
    w: &Work,
    l: &Limits,
    helper: Option<&Helper>,
    budget_hit: &AtomicBool,
    budget: &AtomicI64,
    md_refs: &Mutex<Vec<(i64, String, Vec<String>)>>,
) -> Outcome {
    let max = if w.kind.isolated() {
        l.max_file
    } else {
        l.max_text_file
    };
    let bytes = match fsx::read_verified(&w.path, &w.root, max) {
        Ok(b) => b,
        Err(e) => {
            let state = match e {
                ReadError::Denied => "denied",
                ReadError::CloudOnly => "cloudOnly",
                ReadError::TooLarge => "tooLarge",
                ReadError::Gone => "missing",
                ReadError::OutOfScope | ReadError::Link => "denied",
                ReadError::Other => "failed",
            };
            let _ = db.kx_doc_set_content(w.doc_id, &empty_content(state));
            return if matches!(state, "failed" | "denied") {
                Outcome::Failed
            } else {
                Outcome::Skipped
            };
        }
    };
    let hash = fsx::sha256_hex(&bytes);
    if hash.is_some() && hash == w.old_hash && w.old_state == "indexed" {
        let _ = db.kx_doc_touch(w.doc_id);
        return Outcome::Unchanged;
    }
    let (state, text, title, meta, truncated): (
        &str,
        String,
        Option<String>,
        Option<DocMeta>,
        bool,
    ) = if w.kind.isolated() {
        let Some(h) = helper else {
            let _ = db.kx_doc_set_content(w.doc_id, &empty_content("unsupported"));
            return Outcome::Skipped;
        };
        let kind = match w.kind {
            DocKind::Pdf => ParseKind::Pdf,
            DocKind::Docx => ParseKind::Docx,
            DocKind::Pptx => ParseKind::Pptx,
            _ => ParseKind::Xlsx,
        };
        match h.run(kind, &bytes) {
            Ok(p) => {
                let st: &str = match p.state.as_str() {
                    "ok" => "indexed",
                    "noText" => "noText",
                    "passwordProtected" => "passwordProtected",
                    "unsupported" => "unsupported",
                    "tooLarge" => "tooLarge",
                    _ => "corrupt",
                };
                let meta = DocMeta {
                    pages: p.pages,
                    slides: p.slides,
                    sheets: p.sheets,
                    words: None,
                };
                (st, p.text, p.title, Some(meta), p.truncated)
            }
            Err(HelperError::Timeout) => ("timeout", String::new(), None, None, false),
            Err(HelperError::Missing) => ("unsupported", String::new(), None, None, false),
            Err(_) => ("failed", String::new(), None, None, false),
        }
    } else {
        let t = decode_text(&bytes);
        let title = (w.kind == DocKind::Markdown)
            .then(|| md_title(&t))
            .flatten();
        ("indexed", t, title, None, false)
    };
    drop(bytes);
    if state != "indexed" {
        let _ = db.kx_doc_set_content(
            w.doc_id,
            &KDocContent {
                hash: hash.as_deref(),
                ..empty_content(state)
            },
        );
        return if matches!(state, "failed" | "timeout" | "corrupt") {
            Outcome::Failed
        } else {
            Outcome::Skipped
        };
    }
    if text.trim().is_empty() {
        let _ = db.kx_doc_set_content(
            w.doc_id,
            &KDocContent {
                hash: hash.as_deref(),
                ..empty_content("empty")
            },
        );
        return Outcome::Skipped;
    }
    // content check: what looks like secrets is not indexed and not stored
    if rules::looks_sensitive(&text) {
        let _ = db.kx_doc_set_content(w.doc_id, &empty_content("sensitive"));
        return Outcome::Skipped;
    }
    let mut truncated = truncated;
    let text: String = if text.chars().count() > l.max_text_chars {
        truncated = true;
        text.chars().take(l.max_text_chars).collect()
    } else {
        text
    };
    // total index budget: reserve atomically (workers run in parallel); a replaced text's old size is not credited
    // back during the job, which only errs on the safe side
    let need = text.len() as i64;
    if budget.fetch_add(need, Ordering::SeqCst) + need > l.max_index_bytes {
        budget.fetch_sub(need, Ordering::SeqCst);
        budget_hit.store(true, Ordering::Relaxed);
        let _ = db.kx_doc_set_content(w.doc_id, &empty_content("tooLarge"));
        return Outcome::Skipped;
    }
    let words = text.split_whitespace().count() as u32;
    let meta = DocMeta {
        words: Some(words),
        ..meta.unwrap_or_default()
    };
    let meta_json = serde_json::to_string(&meta).ok();
    let fname = fold(
        title
            .as_deref()
            .map(|t| format!("{} {t}", w.name))
            .as_deref()
            .unwrap_or(&w.name),
    );
    let fbody = fold(&text);
    let r = db.kx_doc_set_content(
        w.doc_id,
        &KDocContent {
            state: "indexed",
            hash: hash.as_deref(),
            text: Some(&text),
            fold: Some((&fname, &fbody)),
            truncated,
            title: title.as_deref(),
            meta: meta_json.as_deref(),
        },
    );
    if r.is_err() {
        return Outcome::Failed;
    }
    if w.kind == DocKind::Markdown {
        // only the raw link targets are kept until the source is done (bounded), never the text
        lock(md_refs).push((w.doc_id, w.rel.clone(), links::md_targets(&text, 200)));
    }
    Outcome::Indexed
}
