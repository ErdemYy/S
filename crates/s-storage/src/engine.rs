//! Storage engine: user-granted roots (SQLite via s-persistence), one background scan at a time, a small in-memory
//! cache of explorable scan trees (at most `CACHE_TREES`), bounded summaries and volume history, project storage
//! from Phase 04 project records, and the confirmed (dry-run) cleanup flow. Nothing runs at start-up: every scan is
//! started by the user. Every path is re-validated against its root at the moment of use.
use crate::cleanup::{self, PlanRecord, ProjectMap};
use crate::fsx::{self, DriveKind};
use crate::model::*;
use crate::scan::{self, Limits, Progress};
use crate::tree::{MAX_DEPTH, ScanTree};
use s_persistence::Db;
use s_persistence::storage::{StorageScanRow, VOLUME_KEEP_MS};
use s_security::confirm::{ConfirmError, Confirmations};
use s_security::scope::{ScopeError, ScopedPath, canonical, is_within};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const CACHE_TREES: usize = 3;
pub const PLAN_TTL: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    NotFound,
    OutOfScope,
    Busy,
    NoDatabase,
    /// the explorable tree of this scan is no longer in memory — rescan
    NotLoaded,
    Unsupported,
    Db(String),
    Invalid(&'static str),
    Token(ConfirmError),
}

impl From<s_persistence::PersistError> for EngineError {
    fn from(e: s_persistence::PersistError) -> Self {
        EngineError::Db(e.to_string())
    }
}

pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Stored per scan (bounded; never a per-file index).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Summary {
    pub v: u32,
    pub label: String,
    pub counts: ScanCounts,
    pub measure: Option<MeasureInfo>,
    pub top: Vec<NamedSize>,
    pub categories: Vec<CatSize>,
    pub artifacts: Vec<NamedSize>,
    pub projects: Vec<ProjectSummary>,
    pub exts: Vec<ExtStat>,
    pub volume_total: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub total: Sizes,
    pub by_category: Vec<CatSize>,
    pub artifacts: Vec<NamedSize>,
    pub large_files: Vec<NamedSize>,
}

/// Called when a scan ends (the shell notifies the UI).
pub type ScanDone = Arc<dyn Fn(u32, Option<u32>, DataState) + Send + Sync>;

struct Job {
    root_id: i64,
    cancel: Arc<AtomicBool>,
    progress: Arc<Progress>,
    phase: Arc<Mutex<StorageScanPhase>>,
    started: Instant,
}

pub struct Engine {
    db: Option<Arc<Db>>,
    job: Mutex<Option<Job>>,
    cache: Mutex<Vec<Arc<ScanTree>>>,
    plans: Confirmations<PlanRecord>,
    clean_cancel: Arc<AtomicBool>,
    limits: Mutex<Limits>,
}

impl Engine {
    pub fn new(db: Option<Arc<Db>>) -> Self {
        Self {
            db,
            job: Mutex::new(None),
            cache: Mutex::new(Vec::new()),
            plans: Confirmations::new(PLAN_TTL),
            clean_cancel: Arc::new(AtomicBool::new(false)),
            limits: Mutex::new(Limits::default()),
        }
    }

    /// Test hook: smaller limits.
    pub fn set_limits(&self, l: Limits) {
        *lock(&self.limits) = l;
    }

    fn db(&self) -> Result<&Arc<Db>, EngineError> {
        self.db.as_ref().ok_or(EngineError::NoDatabase)
    }

    pub fn limits_info(&self) -> StorageLimits {
        let l = *lock(&self.limits);
        StorageLimits {
            max_nodes: l.max_nodes,
            max_file_nodes: l.max_file_nodes,
            scan_timeout_s: l.timeout.as_secs() as u32,
            verify_max_entries: cleanup::VERIFY_MAX_ENTRIES,
            scans_per_root: s_persistence::storage::SCANS_PER_ROOT as u32,
            volume_history_days: (VOLUME_KEEP_MS / 86_400_000) as u32,
        }
    }

    // ── roots ──
    pub fn roots(&self) -> Result<Vec<StorageRoot>, EngineError> {
        let db = self.db()?;
        let now = now_ms();
        let latest = db.storage_scans_list(None, 400)?;
        Ok(db
            .storage_roots_list()?
            .into_iter()
            .map(|r| {
                let last = latest
                    .iter()
                    .find(|s| s.root_id == r.id)
                    .map(|s| self.brief_of(s, now));
                StorageRoot {
                    id: r.id as u32,
                    kind: StorageRootKind::parse(&r.kind),
                    label: label_of(&r.path),
                    available: Path::new(&r.path).is_dir(),
                    path: r.path,
                    project_id: r.project_id,
                    added_at: r.added_at as f64,
                    last,
                }
            })
            .collect())
    }

    fn brief_of(&self, s: &StorageScanRow, now: f64) -> ScanBrief {
        let sum: Summary = serde_json::from_str(&s.summary).unwrap_or_default();
        let explorable = lock(&self.cache).iter().any(|t| t.scan_id == s.id as u32);
        ScanBrief {
            scan_id: s.id as u32,
            root_id: s.root_id as u32,
            state: DataState::parse(&s.state),
            started_at: s.started_at as f64,
            finished_at: s.finished_at as f64,
            sizes: Sizes {
                logical: s.logical as f64,
                allocated: s.allocated.map(|a| a as f64),
            },
            counts: sum.counts,
            measure: sum.measure.unwrap_or(MeasureInfo {
                allocated: "notMeasured".into(),
                hardlinks: "notMeasured".into(),
                filesystem: None,
                file_index_limited: false,
                timed_out: false,
            }),
            explorable,
            old: now - s.finished_at as f64 > 24.0 * 3600.0 * 1000.0,
        }
    }

    /// A folder the user picked in the native dialog. Drive roots go through `add_volume`; network paths refused.
    pub fn add_folder(&self, picked: &Path) -> Result<i64, EngineError> {
        let sp = ScopedPath::root(picked).map_err(|e| match e {
            ScopeError::NotFound => EngineError::NotFound,
            _ => EngineError::Invalid("errors.storage.rootNotAllowed"),
        })?;
        local_drive(sp.as_path())?;
        Ok(self
            .db()?
            .storage_root_add(&sp.as_path().to_string_lossy(), "folder", None)?)
    }

    /// A whole drive (`X:\`) the user chose explicitly: fixed or removable only.
    pub fn add_volume(&self, root: &str) -> Result<i64, EngineError> {
        let b = root.as_bytes();
        if !(b.len() == 3 && b[0].is_ascii_uppercase() && b[1] == b':' && b[2] == b'\\') {
            return Err(EngineError::Invalid("errors.input.not_allowed"));
        }
        match fsx::drive_kind(root) {
            DriveKind::Fixed | DriveKind::Removable => {}
            _ => return Err(EngineError::Unsupported),
        }
        if !Path::new(root).is_dir() {
            return Err(EngineError::NotFound);
        }
        Ok(self.db()?.storage_root_add(root, "volume", None)?)
    }

    /// A registered project (Phase 04 id). Its folder must still lie inside its granted project root.
    pub fn add_project(&self, project_id: &str) -> Result<i64, EngineError> {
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
        local_drive(sp.as_path())?;
        Ok(db.storage_root_add(&sp.as_path().to_string_lossy(), "project", Some(project_id))?)
    }

    /// Stop using a root: its scan stops, its cached tree and stored summaries are dropped. No file is touched.
    pub fn remove_root(&self, id: i64) -> Result<usize, EngineError> {
        if let Some(j) = lock(&self.job).as_ref()
            && j.root_id == id
        {
            j.cancel.store(true, Ordering::Relaxed);
        }
        lock(&self.cache).retain(|t| t.root_id as i64 != id);
        Ok(self.db()?.storage_root_remove(id)?)
    }

    fn root_row(&self, id: i64) -> Result<s_persistence::storage::StorageRootRow, EngineError> {
        self.db()?
            .storage_roots_list()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or(EngineError::NotFound)
    }

    /// Canonical, validated scan root for a stored root.
    fn resolve_root(
        &self,
        r: &s_persistence::storage::StorageRootRow,
    ) -> Result<PathBuf, EngineError> {
        let p = PathBuf::from(&r.path);
        match StorageRootKind::parse(&r.kind) {
            StorageRootKind::Volume => {
                if !matches!(
                    fsx::drive_kind(&r.path),
                    DriveKind::Fixed | DriveKind::Removable
                ) {
                    return Err(EngineError::Unsupported);
                }
                Ok(p)
            }
            StorageRootKind::Folder => {
                let sp = ScopedPath::root(&p).map_err(|e| match e {
                    ScopeError::NotFound => EngineError::NotFound,
                    _ => EngineError::OutOfScope,
                })?;
                // the stored root must still resolve to itself (not replaced by a junction)
                if !sp.as_path().to_string_lossy().eq_ignore_ascii_case(&r.path) {
                    return Err(EngineError::OutOfScope);
                }
                local_drive(sp.as_path())?;
                Ok(sp.into_path())
            }
            StorageRootKind::Project => {
                let pid = r.project_id.as_deref().ok_or(EngineError::NotFound)?;
                let db = self.db()?;
                let pr = db.project_get(pid)?.ok_or(EngineError::NotFound)?;
                let root = db
                    .roots_list()?
                    .into_iter()
                    .find(|x| x.id == pr.root_id)
                    .ok_or(EngineError::NotFound)?;
                let sp =
                    ScopedPath::new(&p, &[PathBuf::from(&root.path)]).map_err(|e| match e {
                        ScopeError::NotFound => EngineError::NotFound,
                        _ => EngineError::OutOfScope,
                    })?;
                if !sp.as_path().to_string_lossy().eq_ignore_ascii_case(&r.path) {
                    return Err(EngineError::OutOfScope);
                }
                Ok(sp.into_path())
            }
        }
    }

    // ── scanning ──
    pub fn status(&self) -> StorageScanStatus {
        match lock(&self.job).as_ref() {
            Some(j) => StorageScanStatus {
                phase: *lock(&j.phase),
                root_id: Some(j.root_id as u32),
                files: j.progress.files.load(Ordering::Relaxed),
                dirs: j.progress.dirs.load(Ordering::Relaxed),
                logical: j.progress.logical.load(Ordering::Relaxed) as f64,
                elapsed_ms: j.started.elapsed().as_millis() as u32,
            },
            None => StorageScanStatus {
                phase: StorageScanPhase::Idle,
                root_id: None,
                files: 0,
                dirs: 0,
                logical: 0.0,
                elapsed_ms: 0,
            },
        }
    }

    pub fn cancel(&self) -> bool {
        self.clean_cancel.store(true, Ordering::Relaxed);
        lock(&self.job)
            .as_ref()
            .map(|j| j.cancel.store(true, Ordering::Relaxed))
            .is_some()
    }

    /// Start scanning one root on a background thread. `volume` = drive capacity/used for volume roots.
    pub fn start_scan(
        self: &Arc<Self>,
        root_id: i64,
        volume: Option<(u64, u64)>,
        done: ScanDone,
    ) -> Result<(), EngineError> {
        let r = self.root_row(root_id)?;
        let path = self.resolve_root(&r)?;
        let mut job = lock(&self.job);
        if job.is_some() {
            return Err(EngineError::Busy);
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Progress::default());
        let phase = Arc::new(Mutex::new(StorageScanPhase::Walking));
        *job = Some(Job {
            root_id,
            cancel: cancel.clone(),
            progress: progress.clone(),
            phase: phase.clone(),
            started: Instant::now(),
        });
        drop(job);
        let me = self.clone();
        let spawned = std::thread::Builder::new()
            .name("s-storage-scan".into())
            .spawn(move || {
                let (scan_id, state) = me.run_scan(&r, &path, volume, &cancel, &progress, &phase);
                *lock(&me.job) = None;
                done(root_id as u32, scan_id, state);
            });
        if spawned.is_err() {
            *lock(&self.job) = None;
            return Err(EngineError::Db("thread".into()));
        }
        Ok(())
    }

    /// Synchronous scan (used by the job thread and by tests).
    pub fn run_scan(
        &self,
        r: &s_persistence::storage::StorageRootRow,
        path: &Path,
        volume: Option<(u64, u64)>,
        cancel: &AtomicBool,
        progress: &Progress,
        phase: &Mutex<StorageScanPhase>,
    ) -> (Option<u32>, DataState) {
        let started = now_ms();
        let kind = StorageRootKind::parse(&r.kind);
        let is_volume = kind == StorageRootKind::Volume;
        let drive = fsx::drive_root(path).unwrap_or_default();
        let fs = fsx::fs_name(&drive);
        let dedup = fs.as_deref() == Some("NTFS");
        let limits = *lock(&self.limits);
        let w = scan::walk(
            path,
            &label_of(&r.path),
            is_volume,
            dedup,
            limits,
            cancel,
            progress,
        );
        *lock(phase) = StorageScanPhase::Summarising;
        let state = if w.cancelled {
            DataState::Cancelled
        } else if w.root_denied {
            DataState::PermissionDenied
        } else if w.root_gone {
            DataState::Error
        } else if w.timed_out || w.counts.denied > 0 || w.counts.vanished > 0 {
            DataState::Partial
        } else {
            DataState::Available
        };
        let measure = MeasureInfo {
            allocated: if w.alloc_known {
                "dirIndex".into()
            } else {
                "notMeasured".into()
            },
            hardlinks: w.hardlinks.into(),
            filesystem: fs,
            file_index_limited: w.file_index_limited,
            timed_out: w.timed_out,
        };
        let mut tree = ScanTree {
            scan_id: 0,
            root_id: r.id as u32,
            root_path: path.to_path_buf(),
            volume: is_volume,
            nodes: w.nodes,
            counts: w.counts,
            measure,
            state,
            started_at: started,
            finished_at: now_ms(),
            exts: w.exts,
            alloc_known: w.alloc_known,
            volume_total: volume.map(|v| v.0),
            volume_used: volume.map(|v| v.1),
        };
        if tree.nodes.is_empty() {
            return (None, state);
        }
        let projects = self.project_map(&tree);
        let summary = self.summarise(&tree, &projects, &label_of(&r.path));
        let Ok(db) = self.db() else {
            return (None, state);
        };
        let row = StorageScanRow {
            id: 0,
            root_id: r.id,
            started_at: started as i64,
            finished_at: tree.finished_at as i64,
            state: state.as_str().into(),
            logical: tree.nodes[0].logical as i64,
            allocated: tree.alloc_known.then_some(tree.nodes[0].alloc as i64),
            files: tree.counts.files as i64,
            dirs: tree.counts.dirs as i64,
            summary: serde_json::to_string(&summary).unwrap_or_else(|_| "{}".into()),
        };
        let Ok(id) = db.storage_scan_insert(&row) else {
            return (None, DataState::Error);
        };
        tree.scan_id = id as u32;
        if state != DataState::Cancelled {
            let mut c = lock(&self.cache);
            c.retain(|t| t.root_id != tree.root_id);
            c.push(Arc::new(tree));
            while c.len() > CACHE_TREES {
                c.remove(0);
            }
        }
        (Some(id as u32), state)
    }

    /// Registered projects whose folder lies inside this scan → their node.
    fn project_map(&self, t: &ScanTree) -> ProjectMap {
        let mut m = ProjectMap::new();
        let Ok(db) = self.db() else { return m };
        let Ok(rows) = db.projects_list() else {
            return m;
        };
        for p in rows {
            let pp = Path::new(&p.path);
            if !is_within(pp, &t.root_path) {
                continue;
            }
            let rel: Vec<String> = pp
                .strip_prefix(&t.root_path)
                .ok()
                .map(|r| {
                    r.components()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                        .collect()
                })
                .or_else(|| {
                    // case-insensitive prefix
                    let n = t.root_path.components().count();
                    Some(
                        pp.components()
                            .skip(n)
                            .map(|c| c.as_os_str().to_string_lossy().into_owned())
                            .collect(),
                    )
                })
                .unwrap_or_default();
            if let Some(node) = t.find(&rel) {
                m.insert(
                    node,
                    ProjectRef {
                        id: p.id,
                        name: p.name,
                    },
                );
            }
        }
        m
    }

    fn summarise(&self, t: &ScanTree, projects: &ProjectMap, label: &str) -> Summary {
        let now = now_ms();
        let root = t.view(0, 1, 40);
        let top = root
            .children
            .iter()
            .filter(|c| c.kind == NodeKind::Dir)
            .map(|c| NamedSize {
                name: c.name.clone(),
                logical: c.sizes.logical,
                allocated: c.sizes.allocated,
                artifact: c.artifact,
            })
            .collect();
        let cands = cleanup::candidates(t, projects, &HashSet::new(), now);
        let artifacts = cands
            .iter()
            .filter(|c| !c.nested)
            .take(100)
            .map(|c| NamedSize {
                name: c.rel_path.clone(),
                logical: c.sizes.logical,
                allocated: c.sizes.allocated,
                artifact: Some(c.artifact),
            })
            .collect();
        let mut ps: Vec<ProjectSummary> = projects
            .iter()
            .map(|(&node, p)| ProjectSummary {
                id: p.id.clone(),
                name: p.name.clone(),
                total: t.sizes(node),
                by_category: t.categories(node),
                artifacts: cands
                    .iter()
                    .filter(|c| !c.nested && c.project.as_ref().is_some_and(|x| x.id == p.id))
                    .take(12)
                    .map(|c| NamedSize {
                        name: c.rel_path.clone(),
                        logical: c.sizes.logical,
                        allocated: c.sizes.allocated,
                        artifact: Some(c.artifact),
                    })
                    .collect(),
                large_files: t.large_files(node, 5),
            })
            .collect();
        ps.sort_by(|a, b| b.total.logical.total_cmp(&a.total.logical));
        ps.truncate(500);
        Summary {
            v: 1,
            label: label.into(),
            counts: t.counts.clone(),
            measure: Some(t.measure.clone()),
            top,
            categories: t.categories(0),
            artifacts,
            projects: ps,
            exts: t.exts.iter().take(30).cloned().collect(),
            volume_total: t.volume_total.map(|v| v as f64),
        }
    }

    // ── explorer queries (in-memory tree) ──
    pub fn tree(&self, scan_id: u32) -> Result<Arc<ScanTree>, EngineError> {
        lock(&self.cache)
            .iter()
            .find(|t| t.scan_id == scan_id)
            .cloned()
            .ok_or(EngineError::NotLoaded)
    }

    pub fn view(&self, scan_id: u32, node: u32, depth: u32) -> Result<TreeView, EngineError> {
        let t = self.tree(scan_id)?;
        if !t.valid(node) || t.nodes[node as usize].kind != scan::KIND_DIR {
            return Err(EngineError::Invalid("errors.input.out_of_range"));
        }
        Ok(TreeView {
            scan: t.brief(true, now_ms()),
            path: t.crumbs(node),
            node: t.view(node, depth.clamp(1, MAX_DEPTH), 40),
            volume_total: t.volume_total.map(|v| v as f64),
        })
    }

    pub fn files(&self, scan_id: u32, q: &FileQuery) -> Result<FilePage, EngineError> {
        let t = self.tree(scan_id)?;
        if !t.valid(q.node) {
            return Err(EngineError::Invalid("errors.input.out_of_range"));
        }
        Ok(t.files(q, now_ms()))
    }

    pub fn extensions(&self, scan_id: u32) -> Result<Vec<ExtStat>, EngineError> {
        Ok(self.tree(scan_id)?.exts.iter().take(200).cloned().collect())
    }

    pub fn candidates(
        &self,
        scan_id: u32,
        running: &HashSet<String>,
    ) -> Result<Vec<CleanupCandidate>, EngineError> {
        let t = self.tree(scan_id)?;
        let pm = self.project_map(&t);
        let mut v = cleanup::candidates(&t, &pm, running, now_ms());
        v.truncate(500);
        Ok(v)
    }

    /// Validated absolute path of a node (for "show in Explorer"); refused if anything on the way changed.
    pub fn node_path(&self, scan_id: u32, node: u32) -> Result<(ScopedPath, bool), EngineError> {
        let t = self.tree(scan_id)?;
        if !t.valid(node) {
            return Err(EngineError::Invalid("errors.input.out_of_range"));
        }
        let p = t.abs_path(node);
        let sp = ScopedPath::new(&p, std::slice::from_ref(&t.root_path)).map_err(|e| match e {
            ScopeError::NotFound => EngineError::NotFound,
            _ => EngineError::OutOfScope,
        })?;
        let c = canonical(&p).map_err(|_| EngineError::NotFound)?;
        if !c
            .to_string_lossy()
            .eq_ignore_ascii_case(&p.to_string_lossy())
        {
            return Err(EngineError::OutOfScope);
        }
        Ok((sp, t.nodes[node as usize].kind == scan::KIND_DIR))
    }

    // ── cleanup (dry run) ──
    pub fn plan_cleanup(
        &self,
        scan_id: u32,
        nodes: &[u32],
        running: &HashSet<String>,
    ) -> Result<CleanupPlan, EngineError> {
        if nodes.is_empty() || nodes.len() > cleanup::MAX_PLAN_ITEMS {
            return Err(EngineError::Invalid("errors.input.out_of_range"));
        }
        let t = self.tree(scan_id)?;
        self.clean_cancel.store(false, Ordering::Relaxed);
        let pm = self.project_map(&t);
        let (rec, items) = cleanup::plan(&t, nodes, &pm, running, now_ms(), &self.clean_cancel);
        let mut total = Sizes {
            logical: 0.0,
            allocated: t.alloc_known.then_some(0.0),
        };
        for p in &rec.items {
            total.logical += p.view.sizes.logical;
            total.allocated = total
                .allocated
                .zip(p.view.sizes.allocated)
                .map(|(a, b)| a + b);
        }
        let mut notes = vec![
            "st.note.dryRun".to_string(),
            "st.note.recycleSpace".to_string(),
        ];
        if items.iter().any(|i| i.status == ItemStatus::Changed) {
            notes.push("st.note.rescan".into());
        }
        let token = (!rec.items.is_empty()).then(|| self.plans.issue(rec));
        Ok(CleanupPlan {
            token,
            expires_in_ms: PLAN_TTL.as_millis() as u32,
            mode: CleanupMode::DryRun,
            items,
            total,
            notes,
        })
    }

    pub fn discard_plan(&self, token: &str) -> bool {
        self.plans.take(token).is_ok()
    }

    /// Single-use: the token is consumed even when verification fails.
    pub fn execute_cleanup(&self, token: &str) -> Result<CleanupResult, EngineError> {
        let rec = self.plans.take(token).map_err(EngineError::Token)?;
        self.clean_cancel.store(false, Ordering::Relaxed);
        Ok(cleanup::execute(&rec, &self.clean_cancel))
    }

    // ── history & projects ──
    pub fn scan_history(&self, root_id: Option<i64>) -> Result<Vec<ScanHistoryRow>, EngineError> {
        Ok(self
            .db()?
            .storage_scans_list(root_id, 60)?
            .into_iter()
            .map(|s| hist_row(&s))
            .collect())
    }

    /// Latest two scans of a root that both finished (not cancelled).
    pub fn compare(&self, root_id: i64) -> Result<Option<Comparison>, EngineError> {
        let rows: Vec<StorageScanRow> = self
            .db()?
            .storage_scans_list(Some(root_id), 30)?
            .into_iter()
            .filter(|s| {
                s.state != "cancelled" && s.state != "error" && s.state != "permissionDenied"
            })
            .take(2)
            .collect();
        if rows.len() < 2 {
            return Ok(None);
        }
        let (after, before) = (&rows[0], &rows[1]);
        let sa: Summary = serde_json::from_str(&after.summary).unwrap_or_default();
        let sb: Summary = serde_json::from_str(&before.summary).unwrap_or_default();
        let mut folders: Vec<Change> = sa
            .top
            .iter()
            .map(|a| Change {
                name: a.name.clone(),
                before: sb
                    .top
                    .iter()
                    .find(|b| b.name == a.name)
                    .map(|b| b.logical)
                    .unwrap_or(0.0),
                after: a.logical,
            })
            .chain(
                sb.top
                    .iter()
                    .filter(|b| !sa.top.iter().any(|a| a.name == b.name))
                    .map(|b| Change {
                        name: b.name.clone(),
                        before: b.logical,
                        after: 0.0,
                    }),
            )
            .filter(|c| c.before != c.after)
            .collect();
        folders.sort_by(|x, y| {
            (y.after - y.before)
                .abs()
                .total_cmp(&(x.after - x.before).abs())
        });
        folders.truncate(15);
        let categories = Category::ALL
            .iter()
            .filter_map(|c| {
                let f = |s: &Summary| {
                    s.categories
                        .iter()
                        .find(|x| x.category == *c)
                        .map(|x| x.logical)
                        .unwrap_or(0.0)
                };
                let (b, a) = (f(&sb), f(&sa));
                (a != 0.0 || b != 0.0).then(|| Change {
                    name: serde_json::to_value(c)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_string))
                        .unwrap_or_default(),
                    before: b,
                    after: a,
                })
            })
            .collect();
        Ok(Some(Comparison {
            root_id: root_id as u32,
            before: hist_row(before),
            after: hist_row(after),
            folders,
            categories,
        }))
    }

    /// Per-project storage from the newest scan covering each project, with the change since the previous one.
    pub fn project_storage(&self) -> Result<Vec<ProjectStorage>, EngineError> {
        let rows = self.db()?.storage_scans_list(None, 400)?;
        let mut out: Vec<ProjectStorage> = Vec::new();
        for s in rows.iter().filter(|s| s.state != "cancelled") {
            let sum: Summary = serde_json::from_str(&s.summary).unwrap_or_default();
            for p in sum.projects {
                if let Some(cur) = out.iter_mut().find(|x| x.project.id == p.id) {
                    if cur.delta.is_none() && cur.scan_id != s.id as u32 {
                        cur.delta = Some(cur.total.logical - p.total.logical);
                        cur.previous_at = Some(s.finished_at as f64);
                    }
                    continue;
                }
                out.push(ProjectStorage {
                    project: ProjectRef {
                        id: p.id,
                        name: p.name,
                    },
                    scan_id: s.id as u32,
                    root_id: s.root_id as u32,
                    measured_at: s.finished_at as f64,
                    state: DataState::parse(&s.state),
                    total: p.total,
                    by_category: p.by_category,
                    artifacts: p.artifacts,
                    large_files: p.large_files,
                    delta: None,
                    previous_at: None,
                });
            }
        }
        out.sort_by(|a, b| b.total.logical.total_cmp(&a.total.logical));
        Ok(out)
    }

    pub fn sample_volumes(&self, vols: &[(String, u64, u64)]) {
        if let Ok(db) = self.db() {
            let at = now_ms() as i64;
            for (v, total, free) in vols {
                let _ = db.storage_volume_sample(v, at, *total as i64, *free as i64);
            }
        }
    }

    pub fn volume_history(&self, volume: &str) -> Result<Vec<VolumePoint>, EngineError> {
        let b = volume.as_bytes();
        if !(b.len() == 3 && b[0].is_ascii_uppercase() && b[1] == b':' && b[2] == b'\\') {
            return Err(EngineError::Invalid("errors.input.not_allowed"));
        }
        let since = now_ms() as i64 - VOLUME_KEEP_MS;
        Ok(self
            .db()?
            .storage_volume_history(volume, since)?
            .into_iter()
            .map(|(at, total, free)| VolumePoint {
                at: at as f64,
                total: total as f64,
                free: free as f64,
            })
            .collect())
    }

    pub fn history_stats(&self) -> (u32, u32) {
        self.db()
            .ok()
            .and_then(|d| d.storage_history_stats().ok())
            .map(|(a, b)| (a as u32, b as u32))
            .unwrap_or((0, 0))
    }

    /// Delete stored summaries and volume samples; in-memory trees are dropped too. Roots stay.
    pub fn clear_history(&self) -> Result<usize, EngineError> {
        lock(&self.cache).clear();
        Ok(self.db()?.storage_history_clear()?)
    }
}

fn hist_row(s: &StorageScanRow) -> ScanHistoryRow {
    ScanHistoryRow {
        scan_id: s.id as u32,
        root_id: s.root_id as u32,
        started_at: s.started_at as f64,
        finished_at: s.finished_at as f64,
        state: DataState::parse(&s.state),
        sizes: Sizes {
            logical: s.logical as f64,
            allocated: s.allocated.map(|a| a as f64),
        },
        files: s.files as u32,
    }
}

/// Last path component (or the drive) for display.
pub fn label_of(path: &str) -> String {
    let t = path.trim_end_matches('\\');
    match t.rsplit_once('\\') {
        Some((_, last)) if !last.is_empty() => last.to_string(),
        _ => format!("{t}\\"),
    }
}

/// The folder must be on a local fixed or removable drive (network drives are never scanned).
fn local_drive(p: &Path) -> Result<(), EngineError> {
    let d = fsx::drive_root(p).ok_or(EngineError::Unsupported)?;
    match fsx::drive_kind(&d) {
        DriveKind::Fixed | DriveKind::Removable => Ok(()),
        DriveKind::Unknown if cfg!(not(windows)) => Ok(()),
        _ => Err(EngineError::Unsupported),
    }
}
