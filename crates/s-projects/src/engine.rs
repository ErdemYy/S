//! Projects engine: records (SQLite via s-persistence), one background scan job at a time, Git cache with
//! in-flight de-duplication, runtime correlation and launch planning. Every path used for a project is
//! re-validated against its granted root at the moment of use (a folder replaced by a junction later is refused).
//! Nothing runs at start-up: scans are started only by the user.
use crate::detect;
use crate::git;
use crate::model::*;
use crate::runtime;
use crate::scan::{self, Limits, Progress};
use s_persistence::Db;
use s_persistence::projects::{ProjectRow, ProjectScanRow, ProjectUserPatch};
use s_security::launch::{self, LaunchError, LaunchPlan, ProjectCtx, ToolId};
use s_security::scope::{ScopeError, ScopedPath};
use s_system::model::RuntimeSnapshot;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const GIT_TTL: Duration = Duration::from_secs(20);
pub const MAX_NOTES: usize = 4000;
pub const MAX_CATEGORY: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    NotFound,
    OutOfScope,
    /// a scan is already running
    Busy,
    /// persistence unavailable (S runs without a database)
    NoDatabase,
    Db(String),
    Invalid(&'static str),
    Launch(LaunchError),
}

impl From<s_persistence::PersistError> for EngineError {
    fn from(e: s_persistence::PersistError) -> Self {
        EngineError::Db(e.to_string())
    }
}

fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

/// Called once per finished root (the shell notifies the UI).
pub type ScanDone = Arc<dyn Fn(i64, &ScanReport) + Send + Sync>;

struct Job {
    root_id: i64,
    cancel: Arc<AtomicBool>,
    progress: Arc<Progress>,
    phase: Arc<Mutex<ScanPhase>>,
}

pub struct Engine {
    db: Option<Arc<Db>>,
    job: Mutex<Option<Job>>,
    git_cache: Mutex<HashMap<String, (Instant, GitInfo)>>,
    git_inflight: Mutex<HashSet<String>>,
    limits: Limits,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Engine {
    pub fn new(db: Option<Arc<Db>>) -> Self {
        Self {
            db,
            job: Mutex::new(None),
            git_cache: Mutex::new(HashMap::new()),
            git_inflight: Mutex::new(HashSet::new()),
            limits: Limits::default(),
        }
    }

    fn db(&self) -> Result<&Arc<Db>, EngineError> {
        self.db.as_ref().ok_or(EngineError::NoDatabase)
    }

    // ── roots ──
    pub fn roots(&self) -> Result<Vec<RootInfo>, EngineError> {
        Ok(self
            .db()?
            .roots_list()?
            .into_iter()
            .map(|r| RootInfo {
                id: r.id as u32,
                available: Path::new(&r.path).is_dir(),
                path: r.path,
                kind: RootKind::parse(&r.kind),
                added_at: r.added_at as f64,
                last_scan: r.last_scan.map(|v| v as f64),
                last: serde_json::from_str(&r.last_result)
                    .ok()
                    .filter(|x: &ScanReport| x.dirs_visited > 0 || x.error.is_some()),
            })
            .collect())
    }

    /// Register a folder the user picked in the native dialog. Drive roots and network paths are refused.
    pub fn add_root(&self, picked: &Path, kind: RootKind) -> Result<i64, EngineError> {
        let sp = ScopedPath::root(picked).map_err(|e| match e {
            ScopeError::NotFound => EngineError::NotFound,
            _ => EngineError::Invalid("errors.projects.rootNotAllowed"),
        })?;
        Ok(self
            .db()?
            .root_add(&sp.as_path().to_string_lossy(), kind.as_str())?)
    }

    /// Remove a root: stops its scan and deletes S's records for its projects (never files).
    pub fn remove_root(&self, id: i64) -> Result<usize, EngineError> {
        if let Some(j) = lock(&self.job).as_ref()
            && j.root_id == id
        {
            j.cancel.store(true, Ordering::Relaxed);
        }
        let n = self.db()?.root_remove(id)?;
        lock(&self.git_cache).clear();
        Ok(n)
    }

    fn root_path(&self, id: i64) -> Result<(PathBuf, RootKind), EngineError> {
        let r = self
            .db()?
            .roots_list()?
            .into_iter()
            .find(|r| r.id == id)
            .ok_or(EngineError::NotFound)?;
        Ok((PathBuf::from(r.path), RootKind::parse(&r.kind)))
    }

    // ── scanning ──
    pub fn scan_status(&self) -> ScanStatus {
        match lock(&self.job).as_ref() {
            Some(j) => ScanStatus {
                phase: *lock(&j.phase),
                root_id: Some(j.root_id as u32),
                dirs_visited: j.progress.visited.load(Ordering::Relaxed),
                found: j.progress.found.load(Ordering::Relaxed),
            },
            None => ScanStatus {
                phase: ScanPhase::Idle,
                root_id: None,
                dirs_visited: 0,
                found: 0,
            },
        }
    }

    pub fn cancel_scan(&self) -> bool {
        lock(&self.job)
            .as_ref()
            .map(|j| j.cancel.store(true, Ordering::Relaxed))
            .is_some()
    }

    /// Start scanning `root_id` (or every root, one after another) on a background thread.
    /// `done` is called once per finished root (the shell uses it to notify the UI).
    pub fn start_scan(
        self: &Arc<Self>,
        root_id: Option<i64>,
        done: ScanDone,
    ) -> Result<(), EngineError> {
        let ids: Vec<i64> = match root_id {
            Some(id) => {
                self.root_path(id)?;
                vec![id]
            }
            None => self.db()?.roots_list()?.into_iter().map(|r| r.id).collect(),
        };
        let mut job = lock(&self.job);
        if job.is_some() {
            return Err(EngineError::Busy);
        }
        let Some(&first) = ids.first() else {
            return Ok(());
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Progress::default());
        let phase = Arc::new(Mutex::new(ScanPhase::Discovering));
        *job = Some(Job {
            root_id: first,
            cancel: cancel.clone(),
            progress: progress.clone(),
            phase: phase.clone(),
        });
        drop(job);
        let me = self.clone();
        let spawned = std::thread::Builder::new()
            .name("s-projects-scan".into())
            .spawn(move || {
                for id in ids {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Some(j) = lock(&me.job).as_mut() {
                        j.root_id = id;
                    }
                    *lock(&phase) = ScanPhase::Discovering;
                    let rep = me.scan_root(id, &cancel, &progress, &phase);
                    done(id, &rep);
                }
                *lock(&me.job) = None;
            });
        if spawned.is_err() {
            *lock(&self.job) = None;
            return Err(EngineError::Db("thread".into()));
        }
        Ok(())
    }

    fn scan_root(
        &self,
        id: i64,
        cancel: &AtomicBool,
        progress: &Arc<Progress>,
        phase: &Mutex<ScanPhase>,
    ) -> ScanReport {
        let Ok(db) = self.db() else {
            return ScanReport::default();
        };
        let (path, kind) = match self.root_path(id) {
            Ok(x) => x,
            Err(_) => {
                return ScanReport {
                    error: Some("errors.projects.rootMissing".into()),
                    ..Default::default()
                };
            }
        };
        let root = match ScopedPath::root(&path) {
            Ok(r) => r,
            Err(_) => {
                let rep = ScanReport {
                    error: Some("errors.projects.rootMissing".into()),
                    ..Default::default()
                };
                let _ = db.root_scanned(
                    id,
                    &serde_json::to_string(&rep).unwrap_or_else(|_| "{}".into()),
                );
                return rep;
            }
        };
        let (found, mut rep) = scan::discover(&root, kind, self.limits, cancel, progress);
        *lock(phase) = ScanPhase::Updating;
        let roots = [root.as_path().to_path_buf()];
        let mut seen = Vec::new();
        for dir in found {
            if cancel.load(Ordering::Relaxed) {
                rep.cancelled = true;
                break;
            }
            let Ok(sp) = ScopedPath::new(&dir, &roots) else {
                continue;
            };
            let status = match std::fs::read_dir(sp.as_path()) {
                Ok(_) => ProjectStatus::Available,
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    ProjectStatus::PermissionDenied
                }
                Err(_) => ProjectStatus::Error,
            };
            let mut info = if status == ProjectStatus::Available {
                detect::detect(sp.as_path())
            } else {
                ScanInfo::default()
            };
            // one Git read per repository per user-started scan (vetted, read-only) → cached state for cards
            if info.has_git && !cancel.load(Ordering::Relaxed) {
                info.git_summary =
                    GitSummary::from_info(&git::inspect(&sp, root.as_path(), now_ms()));
            }
            let id_ = scan::project_id(sp.as_path());
            let row = ProjectScanRow {
                id: id_.clone(),
                root_id: id,
                path: sp.as_path().to_string_lossy().into_owned(),
                name: scan::project_name(sp.as_path()),
                scan: serde_json::to_string(&info).unwrap_or_else(|_| "{}".into()),
                status: status.as_str().into(),
            };
            if db.project_upsert_scan(&row).is_ok() {
                seen.push(id_);
            }
        }
        // only a complete walk may conclude that a previously known project is gone
        if !(rep.cancelled || rep.timed_out || rep.truncated) {
            let _ = db.projects_mark_missing(id, &seen);
        }
        let _ = db.root_scanned(
            id,
            &serde_json::to_string(&rep).unwrap_or_else(|_| "{}".into()),
        );
        lock(&self.git_cache).clear();
        rep
    }

    // ── records ──
    fn summary(r: &ProjectRow, info: &ScanInfo) -> ProjectSummary {
        ProjectSummary {
            id: r.id.clone(),
            root_id: r.root_id as u32,
            name: r.name.clone(),
            path: r.path.clone(),
            status: ProjectStatus::parse(&r.status),
            techs: info.techs.clone(),
            languages: info.languages.clone(),
            description: info.description.clone(),
            has_git: info.has_git,
            git: info.git_summary.clone().or_else(|| {
                info.has_git.then_some(GitSummary {
                    state: GitState::Unknown,
                    changes: None,
                    at: 0.0,
                })
            }),
            favorite: r.favorite,
            archived: r.archived,
            hidden: r.hidden,
            category: r.category.clone(),
            last_interaction: r.last_interaction.map(|v| v as f64),
            last_scan: r.last_scan as f64,
        }
    }

    pub fn list(&self) -> Result<Vec<ProjectSummary>, EngineError> {
        Ok(self
            .db()?
            .projects_list()?
            .iter()
            .map(|r| Self::summary(r, &serde_json::from_str(&r.scan).unwrap_or_default()))
            .collect())
    }

    pub fn get(&self, id: &str) -> Result<ProjectDetail, EngineError> {
        let r = self.db()?.project_get(id)?.ok_or(EngineError::NotFound)?;
        let scan: ScanInfo = serde_json::from_str(&r.scan).unwrap_or_default();
        Ok(ProjectDetail {
            summary: Self::summary(&r, &scan),
            scan,
            notes: r.notes.clone(),
            first_seen: r.first_seen as f64,
        })
    }

    pub fn update(&self, id: &str, p: ProjectUserPatch) -> Result<(), EngineError> {
        if p.notes
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_NOTES)
            || p.category
                .as_ref()
                .is_some_and(|c| c.chars().count() > MAX_CATEGORY)
        {
            return Err(EngineError::Invalid("errors.input.too_long"));
        }
        if p.notes
            .as_ref()
            .is_some_and(|n| n.chars().any(|c| c.is_control() && c != '\n' && c != '\t'))
            || p.category
                .as_ref()
                .is_some_and(|c| c.chars().any(char::is_control))
        {
            return Err(EngineError::Invalid("errors.input.control_chars"));
        }
        if self.db()?.project_update_user(id, &p)? {
            Ok(())
        } else {
            Err(EngineError::NotFound)
        }
    }

    pub fn remove(&self, id: &str) -> Result<(), EngineError> {
        if self.db()?.project_remove(id)? {
            Ok(())
        } else {
            Err(EngineError::NotFound)
        }
    }

    pub fn touch(&self, id: &str) -> Result<(), EngineError> {
        Ok(self.db()?.project_touch(id)?)
    }

    /// The project folder as a `ScopedPath` inside its root, validated now.
    fn scoped(&self, id: &str) -> Result<(ScopedPath, PathBuf, ScanInfo), EngineError> {
        let r = self.db()?.project_get(id)?.ok_or(EngineError::NotFound)?;
        let (root, _) = self.root_path(r.root_id)?;
        let root_c = s_security::scope::canonical(&root).map_err(|_| EngineError::OutOfScope)?;
        let sp =
            ScopedPath::new(Path::new(&r.path), std::slice::from_ref(&root_c)).map_err(|e| {
                if e == ScopeError::NotFound {
                    EngineError::NotFound
                } else {
                    EngineError::OutOfScope
                }
            })?;
        Ok((
            sp,
            root_c,
            serde_json::from_str(&r.scan).unwrap_or_default(),
        ))
    }

    /// Phase 15 (ADR-0025): the project folder (validated now), its display name and — when it is a Git repository
    /// whose own configuration passes `vet_repo` — the proof S may run typed task git operations there, with the
    /// repository's common git directory. `Err(reason)` in `git` means "not a repository" or "not vetted".
    pub fn task_repo(&self, id: &str) -> Result<TaskRepo, EngineError> {
        let (sp, root, _) = self.scoped(id)?;
        let name = self
            .db()?
            .project_get(id)?
            .map(|r| r.name)
            .unwrap_or_default();
        let git = match git::git_dir(sp.as_path(), &root) {
            Err(_) => Err("notRepository".to_string()),
            Ok(gd) => {
                let common = git::common_dir(&gd);
                s_security::git::vet_repo(&gd, &common)
                    .map(|v| (v, common))
                    .map_err(|u| format!("unvetted:{}", u.0.chars().take(60).collect::<String>()))
            }
        };
        Ok(TaskRepo { dir: sp, name, git })
    }

    // ── Git ──
    pub fn git(&self, id: &str, force: bool) -> Result<GitInfo, EngineError> {
        if !force
            && let Some((t, g)) = lock(&self.git_cache).get(id)
            && t.elapsed() < GIT_TTL
        {
            return Ok(g.clone());
        }
        // one query per repository at a time: a concurrent caller gets the last known value (or waits briefly)
        if !lock(&self.git_inflight).insert(id.to_string()) {
            for _ in 0..40 {
                std::thread::sleep(Duration::from_millis(100));
                if let Some((_, g)) = lock(&self.git_cache).get(id) {
                    return Ok(g.clone());
                }
            }
            return Err(EngineError::Busy);
        }
        let res = self
            .scoped(id)
            .map(|(sp, root, _)| git::inspect(&sp, &root, now_ms()));
        lock(&self.git_inflight).remove(id);
        let g = res?;
        lock(&self.git_cache).insert(id.to_string(), (Instant::now(), g.clone()));
        self.store_git_summary(id, &g);
        Ok(g)
    }

    /// Keep the card-level Git state in step with the latest detailed read (no extra git call).
    fn store_git_summary(&self, id: &str, g: &GitInfo) {
        let Ok(db) = self.db() else { return };
        if let Ok(Some(r)) = db.project_get(id) {
            let mut info: ScanInfo = serde_json::from_str(&r.scan).unwrap_or_default();
            info.git_summary = GitSummary::from_info(g);
            if let Ok(js) = serde_json::to_string(&info) {
                let _ = db.project_set_scan(id, &js);
            }
        }
    }

    // ── runtime ──
    pub fn runtime(
        &self,
        id: &str,
        snap: &RuntimeSnapshot,
        image_path: &dyn Fn(u32) -> Option<String>,
    ) -> Result<RuntimeInfo, EngineError> {
        let (sp, _, info) = self.scoped(id)?;
        Ok(runtime::correlate(
            sp.as_path(),
            info.techs.contains(&Tech::DockerCompose),
            snap,
            image_path,
        ))
    }

    /// Runtime state of every available project from one snapshot (executable paths resolved once).
    pub fn running(
        &self,
        snap: &RuntimeSnapshot,
        image_path: &dyn Fn(u32) -> Option<String>,
    ) -> Result<Vec<RunningRow>, EngineError> {
        let mut paths: HashMap<u32, Option<String>> = HashMap::new();
        if let Some(procs) = &snap.procs {
            for p in procs.iter().filter(|p| p.pid > 4) {
                paths.insert(p.pid, image_path(p.pid));
            }
        }
        let cached = |pid: u32| paths.get(&pid).cloned().flatten();
        let mut out = Vec::new();
        for r in self
            .db()?
            .projects_list()?
            .iter()
            .filter(|r| r.status == "available")
        {
            let info: ScanInfo = serde_json::from_str(&r.scan).unwrap_or_default();
            let Ok((sp, _, _)) = self.scoped(&r.id) else {
                continue;
            };
            let rt = runtime::correlate(
                sp.as_path(),
                info.techs.contains(&Tech::DockerCompose),
                snap,
                &cached,
            );
            out.push(RunningRow {
                id: r.id.clone(),
                state: rt.state,
            });
        }
        Ok(out)
    }

    /// Phase 12 (System Atlas): the full runtime evidence of every available project from one snapshot, with
    /// executable paths resolved once (same rules as `runtime`; nothing new is collected).
    pub fn runtime_all(
        &self,
        snap: &RuntimeSnapshot,
        image_path: &dyn Fn(u32) -> Option<String>,
    ) -> Result<Vec<(String, RuntimeInfo)>, EngineError> {
        let mut paths: HashMap<u32, Option<String>> = HashMap::new();
        if let Some(procs) = &snap.procs {
            for p in procs.iter().filter(|p| p.pid > 4) {
                paths.insert(p.pid, image_path(p.pid));
            }
        }
        let cached = |pid: u32| paths.get(&pid).cloned().flatten();
        let mut out = Vec::new();
        for r in self
            .db()?
            .projects_list()?
            .iter()
            .filter(|r| r.status == "available")
        {
            let info: ScanInfo = serde_json::from_str(&r.scan).unwrap_or_default();
            let Ok((sp, _, _)) = self.scoped(&r.id) else {
                continue;
            };
            out.push((
                r.id.clone(),
                runtime::correlate(
                    sp.as_path(),
                    info.techs.contains(&Tech::DockerCompose),
                    snap,
                    &cached,
                ),
            ));
        }
        Ok(out)
    }

    // ── tools & launch ──
    fn ctx(&self, sp: &ScopedPath, info: &ScanInfo) -> ProjectCtx {
        ProjectCtx {
            unity_version: info.unity_version.clone(),
            solution: info
                .solution
                .as_ref()
                .and_then(|s| {
                    ScopedPath::new(&sp.as_path().join(s), &[sp.as_path().to_path_buf()]).ok()
                })
                .filter(|s| {
                    s.as_path()
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("sln"))
                }),
        }
    }

    pub fn tools(&self, id: &str) -> Result<Vec<ToolInfo>, EngineError> {
        let (sp, _, info) = self.scoped(id)?;
        let ctx = self.ctx(&sp, &info);
        Ok(launch::discover_all(&ctx)
            .into_iter()
            .filter(|t| t.id != ToolId::Unity || info.techs.contains(&Tech::Unity))
            .map(|t| ToolInfo {
                id: t.id,
                available: t.exe.is_some(),
                label: t.label,
                reason: t.reason.map(str::to_string),
            })
            .collect())
    }

    pub fn launch_plan(&self, id: &str, tool: ToolId) -> Result<LaunchPlan, EngineError> {
        let (sp, _, info) = self.scoped(id)?;
        let ctx = self.ctx(&sp, &info);
        launch::plan(tool, &sp, &ctx).map_err(EngineError::Launch)
    }
}

/// See [`Engine::task_repo`].
pub struct TaskRepo {
    pub dir: ScopedPath,
    pub name: String,
    pub git: Result<(s_security::git::VettedRepo, PathBuf), String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fixture(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("s-engine-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (f, c) in [
            ("alpha/package.json", r#"{"dependencies":{"react":"19"}}"#),
            ("beta/Cargo.toml", "[package]\nname='b'"),
            ("beta/.git/HEAD", "ref: refs/heads/main\n"),
            ("misc/readme.txt", ""),
        ] {
            let p = d.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, c).unwrap();
        }
        d
    }

    fn wait_idle(e: &Engine) {
        for _ in 0..200 {
            if e.scan_status().phase == ScanPhase::Idle {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("scan did not finish");
    }

    #[test]
    fn add_scan_update_remove_without_touching_files() {
        let d = fixture("flow");
        let before: Vec<_> = walk(&d);
        let e = Arc::new(Engine::new(Some(Arc::new(
            Db::open_in_memory("t").unwrap(),
        ))));
        assert!(
            matches!(
                e.add_root(Path::new(r"C:\"), RootKind::Parent),
                Err(EngineError::Invalid(_))
            ),
            "drive root refused"
        );
        let rid = e.add_root(&d, RootKind::Parent).unwrap();
        let reports = Arc::new(Mutex::new(Vec::new()));
        let r2 = reports.clone();
        e.start_scan(
            Some(rid),
            Arc::new(move |_, r| r2.lock().unwrap().push(r.clone())),
        )
        .unwrap();
        wait_idle(&e);
        let list = e.list().unwrap();
        let mut names: Vec<&str> = list.iter().map(|p| p.name.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["alpha", "beta"]);
        assert_eq!(reports.lock().unwrap()[0].projects, 2);
        let alpha = list.iter().find(|p| p.name == "alpha").unwrap();
        assert!(alpha.techs.contains(&Tech::React));
        e.update(
            &alpha.id,
            ProjectUserPatch {
                favorite: Some(true),
                notes: Some("not\nsatır".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(matches!(
            e.update(
                &alpha.id,
                ProjectUserPatch {
                    notes: Some("x".repeat(MAX_NOTES + 1)),
                    ..Default::default()
                }
            ),
            Err(EngineError::Invalid(_))
        ));
        assert!(matches!(
            e.update(
                &alpha.id,
                ProjectUserPatch {
                    category: Some("a\u{7}".into()),
                    ..Default::default()
                }
            ),
            Err(EngineError::Invalid(_))
        ));
        // rescan keeps user fields; a deleted folder becomes Missing (record kept)
        fs::remove_dir_all(d.join("alpha")).unwrap();
        e.start_scan(Some(rid), Arc::new(|_, _| {})).unwrap();
        wait_idle(&e);
        let a = e.get(&alpha.id).unwrap();
        assert!(
            a.summary.favorite
                && a.notes == "not\nsatır"
                && a.summary.status == ProjectStatus::Missing
        );
        let beta = e
            .list()
            .unwrap()
            .into_iter()
            .find(|p| p.name == "beta")
            .unwrap();
        let g = e.git(&beta.id, false).unwrap();
        assert_eq!(g.branch.as_deref(), Some("main"));
        // removing the root removes S's records only
        assert_eq!(e.remove_root(rid).unwrap(), 2);
        assert!(e.list().unwrap().is_empty());
        let mut after = walk(&d);
        after.retain(|(p, _)| !p.starts_with(d.join("alpha")));
        let mut b2 = before;
        b2.retain(|(p, _)| !p.starts_with(d.join("alpha")));
        assert_eq!(b2, after, "project folders unchanged by S");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn concurrent_scan_is_refused_and_unknown_ids_fail() {
        let d = fixture("busy");
        let e = Arc::new(Engine::new(Some(Arc::new(
            Db::open_in_memory("t").unwrap(),
        ))));
        let rid = e.add_root(&d, RootKind::Parent).unwrap();
        e.start_scan(
            Some(rid),
            Arc::new(|_, _| std::thread::sleep(Duration::from_millis(200))),
        )
        .unwrap();
        assert_eq!(
            e.start_scan(Some(rid), Arc::new(|_, _| {})),
            Err(EngineError::Busy)
        );
        wait_idle(&e);
        assert_eq!(
            e.get("p0000000000000000").unwrap_err(),
            EngineError::NotFound
        );
        assert_eq!(
            e.launch_plan("nope", ToolId::Folder).unwrap_err(),
            EngineError::NotFound
        );
        assert_eq!(
            Engine::new(None).list().unwrap_err(),
            EngineError::NoDatabase
        );
        let _ = fs::remove_dir_all(&d);
    }

    /// Opt-in measurement on a real folder (read-only, in-memory database, aggregate output only — no names):
    /// `S_PERF_ROOT=C:\path cargo test -p s-projects --release real_root_measurement -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_root_measurement() {
        let Some(root) = std::env::var_os("S_PERF_ROOT") else {
            return;
        };
        let e = Arc::new(Engine::new(Some(Arc::new(
            Db::open_in_memory("perf").unwrap(),
        ))));
        let rid = e.add_root(Path::new(&root), RootKind::Parent).unwrap();
        let rep = Arc::new(Mutex::new(None));
        let r2 = rep.clone();
        let t0 = Instant::now();
        e.start_scan(
            Some(rid),
            Arc::new(move |_, r| *r2.lock().unwrap() = Some(r.clone())),
        )
        .unwrap();
        while e.scan_status().phase != ScanPhase::Idle {
            std::thread::sleep(Duration::from_millis(20));
        }
        let wall = t0.elapsed().as_millis();
        let list = e.list().unwrap();
        let mut by: HashMap<Tech, u32> = HashMap::new();
        for p in &list {
            for t in &p.techs {
                *by.entry(*t).or_default() += 1;
            }
        }
        let unknown = list
            .iter()
            .filter(|p| p.techs.iter().all(|t| *t == Tech::Git))
            .count();
        let t1 = Instant::now();
        let mut git_ok = 0;
        for p in list.iter().filter(|p| p.has_git) {
            if e.git(&p.id, true)
                .map(|g| g.availability == GitAvailability::Available)
                .unwrap_or(false)
            {
                git_ok += 1;
            }
        }
        let git_ms = t1.elapsed().as_millis();
        let mut techs: Vec<_> = by.into_iter().collect();
        techs.sort();
        println!(
            "REAL-ROOT projects={} unknownType={} wall_ms={} report={:?}",
            list.len(),
            unknown,
            wall,
            rep.lock().unwrap()
        );
        println!("REAL-ROOT techs={techs:?}");
        println!(
            "REAL-ROOT git_repos={} git_ok={} git_total_ms={}",
            list.iter().filter(|p| p.has_git).count(),
            git_ok,
            git_ms
        );
    }

    fn walk(d: &Path) -> Vec<(PathBuf, u64)> {
        let mut out = Vec::new();
        let mut st = vec![d.to_path_buf()];
        while let Some(p) = st.pop() {
            for e in fs::read_dir(&p).unwrap().flatten() {
                let m = e.metadata().unwrap();
                if m.is_dir() {
                    st.push(e.path());
                } else {
                    out.push((e.path(), m.len()));
                }
            }
        }
        out.sort();
        out
    }
}
