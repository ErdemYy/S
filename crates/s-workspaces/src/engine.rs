//! Workspaces engine: records, templates, registry, inventory, confirmed activation / restore, snapshots.
//! Rules (SECURITY_MODEL §17):
//! - Every activation is planned first; the plan is stored server-side behind a single-use token and re-validated
//!   (workspace revision, monitor topology, window identities, app fingerprints) when it is executed. A changed
//!   situation voids the confirmation — the scope of a confirmed plan is never widened.
//! - Apps start without arguments (or through the Phase 04 project tool); AI CLIs only when ticked in the dialog.
//! - Only windows of the workspace's apps are moved, and only after validation. Nothing is closed or minimised;
//!   cancelling stops further steps but does not close apps that already started.
use crate::model::*;
use crate::registry::{Registry, ResolvedApp, Tokens, display_path};
use crate::spec::{self, Invalid, check_input, parse_stored};
use s_core::text::clean;
use s_persistence::Db;
use s_persistence::workspaces::{ActivationRow, WorkspaceRow};
use s_projects::model::ProjectStatus;
use s_security::apps::{self, AppError, CustomExe};
use s_security::audit::Audit;
use s_security::confirm::{ConfirmError, Confirmations, random_hex};
use s_security::launch::ToolId;
use s_window::geom::{self, Monitor, MonitorMatch, Rect};
use s_window::layout::{self, Preset, PresetSlot};
use s_window::{Manage, RawWindow, WinError, WinState, WindowKey};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PLAN_TTL: Duration = Duration::from_secs(120);
const META_CURRENT: &str = "workspaces.current";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    NotFound,
    /// the stored record is damaged; it can be viewed and deleted, not activated
    Corrupt,
    Invalid(&'static str),
    /// another activation is running
    Busy,
    NoDatabase,
    Db,
    Confirm(ConfirmError),
    /// the situation changed after the plan was confirmed (record, monitors, windows): plan again
    Stale(&'static str),
    NoMonitor,
    Window(WinError),
    App(AppError),
}

impl From<s_persistence::PersistError> for EngineError {
    fn from(_: s_persistence::PersistError) -> Self {
        EngineError::Db
    }
}
impl From<Invalid> for EngineError {
    fn from(i: Invalid) -> Self {
        EngineError::Invalid(i.0)
    }
}

/// Requested slot: monitor, normalised rect, maximised, and (snapshots) the saved frame + work area.
type SlotReq = (MonitorRef, geom::NRect, bool, Option<(Rect, Rect)>);

pub type Notify = Arc<dyn Fn(&ActivationStatus) + Send + Sync>;

#[derive(Debug, Clone)]
enum LaunchSpec {
    App {
        exe: PathBuf,
        console: bool,
        custom: Option<CustomExe>,
    },
    Project {
        project_id: String,
        tool: ToolId,
    },
}

#[derive(Debug, Clone)]
struct StoredStep {
    public: PlanStep,
    launch: Option<LaunchSpec>,
    reuse: Option<WindowKey>,
    candidates: Vec<(String, WindowKey)>,
    app: ResolvedApp,
}

#[derive(Debug, Clone)]
struct StoredPlan {
    kind: PlanKind,
    workspace_id: String,
    workspace_name: String,
    revision: i64,
    snapshot_id: Option<i64>,
    topology: String,
    monitors: Vec<Monitor>,
    steps: Vec<StoredStep>,
    focus: FocusPref,
    /// Phase 26: the apps of a saved session, not of a workspace record (no history row, no "current" workspace)
    adhoc: bool,
}

pub struct Engine {
    db: Option<Arc<Db>>,
    projects: Arc<s_projects::engine::Engine>,
    audit: Audit,
    own_pid: u32,
    plans: Confirmations<StoredPlan>,
    apps_pending: Confirmations<CustomExe>,
    tokens: Tokens,
    status: Arc<Mutex<Option<ActivationStatus>>>,
    running: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    run_seq: AtomicU32,
    pending: Mutex<Option<String>>,
    /// how long S waits for a launched app's window (tests shorten it)
    pub launch_timeout: Duration,
}

impl Engine {
    pub fn new(
        db: Option<Arc<Db>>,
        projects: Arc<s_projects::engine::Engine>,
        audit: Audit,
    ) -> Self {
        Engine {
            db,
            projects,
            audit,
            own_pid: std::process::id(),
            plans: Confirmations::new(PLAN_TTL),
            apps_pending: Confirmations::new(PLAN_TTL),
            tokens: Tokens::default(),
            status: Arc::new(Mutex::new(None)),
            running: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(false)),
            run_seq: AtomicU32::new(0),
            pending: Mutex::new(None),
            launch_timeout: Duration::from_secs(20),
        }
    }

    fn db(&self) -> Result<&Db, EngineError> {
        self.db.as_deref().ok_or(EngineError::NoDatabase)
    }

    // ── records ──
    fn project_links(&self) -> Vec<(String, String, bool)> {
        self.projects
            .list()
            .map(|v| {
                v.into_iter()
                    .map(|p| (p.id, p.name, p.status == ProjectStatus::Available))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn to_dto(
        &self,
        r: WorkspaceRow,
        projects: &[(String, String, bool)],
        current: Option<&str>,
    ) -> Workspace {
        let spec = parse_stored(&r.spec);
        let live = self
            .status
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let pending = self
            .pending
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let state = match &live {
            Some(s) if s.workspace_id == r.id && s.finished_at.is_none() => s.state,
            _ if pending.as_deref() == Some(r.id.as_str()) => WsState::AwaitingConfirmation,
            _ => r
                .last_result
                .as_deref()
                .map(WsState::parse)
                .unwrap_or(WsState::Idle),
        };
        Workspace {
            project: r.project_id.as_ref().map(|pid| {
                let p = projects.iter().find(|x| &x.0 == pid);
                ProjectLink {
                    id: pid.clone(),
                    name: p.map(|x| x.1.clone()),
                    available: p.is_some_and(|x| x.2),
                }
            }),
            current: current == Some(r.id.as_str()),
            id: r.id,
            name: r.name,
            description: r.description,
            category: Room::parse(&r.category).unwrap_or(Room::Personal),
            favorite: r.favorite,
            archived: r.archived,
            revision: r.revision as u32,
            created_at: r.created_at as f64,
            updated_at: r.updated_at as f64,
            last_activated: r.last_activated.map(|x| x as f64),
            state,
            spec,
        }
    }

    pub fn list(&self) -> Result<Vec<Workspace>, EngineError> {
        let db = self.db()?;
        let projects = self.project_links();
        let current = db.meta_get(META_CURRENT).ok().flatten();
        Ok(db
            .workspaces_list()?
            .into_iter()
            .map(|r| self.to_dto(r, &projects, current.as_deref()))
            .collect())
    }

    /// Phase 19: the project of the workspace S activated most recently (one row; no list / project scan) — the
    /// shared active-project rule reads this on every Island turn.
    pub fn current_project_id(&self) -> Option<String> {
        let db = self.db().ok()?;
        let id = db
            .meta_get(META_CURRENT)
            .ok()
            .flatten()
            .filter(|x| !x.is_empty())?;
        db.workspace_get(&id)
            .ok()
            .flatten()
            .filter(|r| !r.archived)
            .and_then(|r| r.project_id)
    }

    pub fn get(&self, id: &str) -> Result<Workspace, EngineError> {
        let db = self.db()?;
        let r = db.workspace_get(id)?.ok_or(EngineError::NotFound)?;
        let current = db.meta_get(META_CURRENT).ok().flatten();
        Ok(self.to_dto(r, &self.project_links(), current.as_deref()))
    }

    fn check_refs(&self, i: &WorkspaceInput) -> Result<(), EngineError> {
        let db = self.db()?;
        let custom: Vec<String> = db.custom_apps_list()?.into_iter().map(|c| c.id).collect();
        for a in &i.spec.apps {
            if let AppRef::Custom(id) = &a.app
                && !custom.contains(id)
            {
                return Err(EngineError::Invalid("errors.workspaces.app"));
            }
        }
        if let Some(p) = &i.project_id
            && self.projects.get(p).is_err()
        {
            return Err(EngineError::Invalid("errors.workspaces.project"));
        }
        if i.spec.apps.iter().any(|a| a.with_project) && i.project_id.is_none() {
            return Err(EngineError::Invalid("errors.workspaces.projectTool"));
        }
        Ok(())
    }

    /// Create (`id = None`) or replace the editable fields. `revision` guards against overwriting a newer edit.
    pub fn save(
        &self,
        id: Option<&str>,
        input: WorkspaceInput,
        revision: Option<u32>,
    ) -> Result<String, EngineError> {
        check_input(&input)?;
        self.check_refs(&input)?;
        let db = self.db()?;
        let spec = serde_json::to_string(&input.spec).map_err(|_| EngineError::Db)?;
        match id {
            None => {
                let id = format!("w{}", random_hex(8));
                db.workspace_insert(&WorkspaceRow {
                    id: id.clone(),
                    name: input.name.trim().to_string(),
                    description: input.description,
                    category: input.category.as_str().into(),
                    project_id: input.project_id,
                    favorite: false,
                    archived: false,
                    spec,
                    revision: 1,
                    created_at: 0,
                    updated_at: 0,
                    last_activated: None,
                    last_result: None,
                })?;
                Ok(id)
            }
            Some(id) => {
                let cur = db.workspace_get(id)?.ok_or(EngineError::NotFound)?;
                if revision.is_some_and(|r| i64::from(r) != cur.revision) {
                    return Err(EngineError::Invalid("errors.workspaces.conflict"));
                }
                db.workspace_update(&WorkspaceRow {
                    name: input.name.trim().to_string(),
                    description: input.description,
                    category: input.category.as_str().into(),
                    project_id: input.project_id,
                    spec,
                    ..cur
                })?;
                Ok(id.to_string())
            }
        }
    }

    pub fn set_flags(&self, id: &str, f: WorkspaceFlags) -> Result<(), EngineError> {
        let db = self.db()?;
        let cur = db.workspace_get(id)?.ok_or(EngineError::NotFound)?;
        db.workspace_update(&WorkspaceRow {
            favorite: f.favorite.unwrap_or(cur.favorite),
            archived: f.archived.unwrap_or(cur.archived),
            ..cur
        })?;
        Ok(())
    }

    pub fn duplicate(&self, id: &str, name: &str) -> Result<String, EngineError> {
        let db = self.db()?;
        let cur = db.workspace_get(id)?.ok_or(EngineError::NotFound)?;
        if name.trim().is_empty() || name.len() > NAME_MAX || name.chars().any(char::is_control) {
            return Err(EngineError::Invalid("errors.workspaces.name"));
        }
        let new_id = format!("w{}", random_hex(8));
        db.workspace_insert(&WorkspaceRow {
            id: new_id.clone(),
            name: name.trim().into(),
            favorite: false,
            archived: false,
            ..cur
        })?;
        Ok(new_id)
    }

    /// Remove S's record only (snapshots and S's activation history go with it). No app, project or file is touched.
    pub fn delete(&self, id: &str) -> Result<(), EngineError> {
        let db = self.db()?;
        if self.running.load(Ordering::SeqCst)
            && self
                .status
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .is_some_and(|s| s.workspace_id == id)
        {
            return Err(EngineError::Busy);
        }
        if !db.workspace_delete(id)? {
            return Err(EngineError::NotFound);
        }
        if db.meta_get(META_CURRENT).ok().flatten().as_deref() == Some(id) {
            let _ = db.meta_set(META_CURRENT, "");
        }
        Ok(())
    }

    // ── registry / templates / inventory ──
    pub fn registry(&self) -> Registry {
        Registry::load(self.db.as_deref())
    }

    pub fn apps(&self) -> Vec<RegisteredApp> {
        let mons = s_window::monitors();
        let wins = s_window::enumerate(self.own_pid, &mons);
        self.registry().infos(Some(&wins))
    }

    pub fn templates(&self) -> Vec<Template> {
        let reg = self.registry();
        Room::ALL
            .into_iter()
            .map(|room| {
                let (apps, preset) = spec::template_apps(room);
                Template {
                    room,
                    preset,
                    apps: apps
                        .iter()
                        .map(|&k| {
                            let r = reg.get(&AppRef::Known(k));
                            TemplateApp {
                                app: k,
                                label: r.map(|x| x.label.clone()).unwrap_or_default(),
                                installed: r.is_some_and(|x| x.status == AppStatus::Available),
                            }
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// New workspace from a room template: only apps installed on this computer are added; the preset is laid out
    /// on the primary monitor for apps that have windows. Nothing is installed or started.
    pub fn create_from_template(
        &self,
        room: Room,
        name: &str,
        project_id: Option<String>,
    ) -> Result<String, EngineError> {
        let reg = self.registry();
        let mons = s_window::monitors();
        let primary = mons.iter().find(|m| m.primary).cloned();
        let (apps, preset) = spec::template_apps(room);
        let bound = project_id.is_some();
        let mut list: Vec<WsApp> = apps
            .iter()
            .filter(|&&k| {
                reg.get(&AppRef::Known(k))
                    .is_some_and(|r| r.status == AppStatus::Available)
            })
            // AI CLIs are suggestions in the template list, never pre-selected
            .filter(|k| !k.ai())
            .map(|&k| WsApp {
                app: AppRef::Known(k),
                with_project: bound
                    && k.project_tool().is_some()
                    && k != s_security::apps::KnownApp::Explorer,
                launch: true,
                slot: None,
            })
            .collect();
        if let (Some(p), Some(m)) = (preset, primary) {
            let slots = layout::slots(p, 0, 1);
            let mut it = slots.iter();
            for a in list
                .iter_mut()
                .filter(|a| !matches!(&a.app, AppRef::Known(k) if k.console()))
            {
                let Some(s) = it.next() else { break };
                a.slot = Some(Slot {
                    monitor: MonitorRef {
                        key: m.key.clone(),
                        index: m.index,
                        primary: true,
                    },
                    rect: s.rect,
                    maximized: false,
                });
            }
        }
        self.save(
            None,
            WorkspaceInput {
                name: name.into(),
                description: String::new(),
                category: room,
                project_id,
                spec: WorkspaceSpec {
                    apps: list,
                    preset,
                    ..Default::default()
                },
            },
            None,
        )
    }

    pub fn topology(&self) -> Topology {
        let monitors = s_window::monitors();
        let desktop = monitors
            .iter()
            .fold(None::<(i64, i64, i64, i64)>, |acc, m| {
                let b = m.bounds;
                let (x0, y0, x1, y1) = (b.x as i64, b.y as i64, b.right(), b.bottom());
                Some(match acc {
                    None => (x0, y0, x1, y1),
                    Some((a, b2, c, d)) => (a.min(x0), b2.min(y0), c.max(x1), d.max(y1)),
                })
            });
        let desktop = desktop
            .map(|(a, b, c, d)| Rect::new(a as i32, b as i32, (c - a) as i32, (d - b) as i32))
            .unwrap_or(Rect::new(0, 0, 0, 0));
        Topology { monitors, desktop }
    }

    pub fn preset_slots(&self, preset: Preset, monitor: u32) -> Vec<PresetSlot> {
        let n = s_window::monitors().len().max(1) as u32;
        layout::slots(preset, monitor.min(n - 1), n)
    }

    /// Manageable state of every visible app window (no titles), with temporary tokens.
    pub fn windows(&self) -> Vec<WindowInfo> {
        let mons = s_window::monitors();
        let wins = s_window::enumerate(self.own_pid, &mons);
        let reg = self.registry();
        let out: Vec<WindowInfo> = wins
            .iter()
            .map(|w| {
                let owner = w.exe.as_deref().and_then(|e| reg.owner_of(e));
                WindowInfo {
                    token: self.tokens.issue(w.key),
                    app: owner.map(|o| o.app.clone()),
                    app_label: owner.map(|o| o.label.clone()),
                    exe_name: w
                        .exe
                        .as_deref()
                        .and_then(|e| e.rsplit('\\').next())
                        .map(|s| clean(s, 80)),
                    pid: w.key.pid,
                    frame: w.frame,
                    monitor: w
                        .monitor
                        .as_ref()
                        .and_then(|k| mons.iter().find(|m| &m.key == k))
                        .map(|m| m.index),
                    state: w.state,
                    manage: w.manage,
                    resizable: w.resizable,
                }
            })
            .collect();
        self.tokens
            .retain(&wins.iter().map(|w| w.key).collect::<Vec<_>>());
        out
    }

    // ── custom apps (two-step) ──
    /// Step 1 after the native file dialog: vet the file and keep it behind a token until the user confirms.
    pub fn plan_add_app(
        &self,
        picked: &std::path::Path,
    ) -> Result<(String, String, String), EngineError> {
        let c = apps::vet_custom(picked).map_err(EngineError::App)?;
        let (name, loc) = (c.name.clone(), display_path(&c.path.to_string_lossy()));
        Ok((self.apps_pending.issue(c), name, loc))
    }

    pub fn execute_add_app(&self, token: &str) -> Result<AppRef, EngineError> {
        let c = self
            .apps_pending
            .take(token)
            .map_err(EngineError::Confirm)?;
        let now = apps::recheck(&c).map_err(EngineError::App)?;
        let id = self.db()?.custom_app_upsert(
            &format!("c{}", random_hex(8)),
            &clean(&now.name, NAME_MAX),
            &now.path.to_string_lossy(),
            now.size as i64,
            now.mtime,
        )?;
        self.audit
            .record("workspaces.app.add", &id, "user-selected executable");
        Ok(AppRef::Custom(id))
    }

    pub fn remove_app(&self, id: &str) -> Result<(), EngineError> {
        let db = self.db()?;
        let used = db.workspaces_list()?.iter().any(|w| {
            parse_stored(&w.spec)
                .is_some_and(|s| s.apps.iter().any(|a| a.app == AppRef::Custom(id.into())))
        });
        if used {
            return Err(EngineError::Invalid("errors.workspaces.appInUse"));
        }
        if !db.custom_app_remove(id)? {
            return Err(EngineError::NotFound);
        }
        self.audit
            .record("workspaces.app.remove", id, "record only");
        Ok(())
    }

    // ── planning ──
    fn project_ok(&self, pid: Option<&str>) -> Option<ProjectLink> {
        let pid = pid?;
        Some(match self.projects.get(pid) {
            Ok(d) => ProjectLink {
                id: pid.into(),
                name: Some(d.summary.name.clone()),
                available: d.summary.status == ProjectStatus::Available,
            },
            Err(_) => ProjectLink {
                id: pid.into(),
                name: None,
                available: false,
            },
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn plan_step(
        &self,
        idx: u32,
        app: &AppRef,
        with_project: bool,
        launch_allowed: bool,
        slot: Option<SlotReq>,
        reg: &Registry,
        wins: &[RawWindow],
        mons: &[Monitor],
        project: Option<&ProjectLink>,
        warnings: &mut Vec<String>,
    ) -> StoredStep {
        let ra = reg.get(app).cloned().unwrap_or_else(|| ResolvedApp {
            app: app.clone(),
            label: "?".into(),
            status: AppStatus::NotInstalled,
            res: None,
            custom: None,
        });
        let mut public = PlanStep {
            idx,
            app: app.clone(),
            label: ra.label.clone(),
            action: StepAction::Skip,
            with_project,
            slot: None,
            candidates: vec![],
            note: None,
            ai: ra.ai(),
        };
        let skip = |mut p: PlanStep, note: &str, ra: ResolvedApp| {
            p.action = StepAction::Skip;
            p.note = Some(note.into());
            StoredStep {
                public: p,
                launch: None,
                reuse: None,
                candidates: vec![],
                app: ra,
            }
        };
        match ra.status {
            AppStatus::Available => {}
            AppStatus::NotInstalled => return skip(public, "ws.r.notInstalled", ra),
            AppStatus::Changed => return skip(public, "ws.r.changed", ra),
        }
        let launch = if with_project {
            let (Some(p), Some(tool)) = (
                project,
                match app {
                    AppRef::Known(k) => k.project_tool(),
                    _ => None,
                },
            ) else {
                return skip(public, "ws.r.projectTool", ra);
            };
            if !p.available {
                return skip(public, "ws.r.projectMissing", ra);
            }
            if self.projects.launch_plan(&p.id, tool).is_err() {
                return skip(public, "ws.r.notInstalled", ra);
            }
            LaunchSpec::Project {
                project_id: p.id.clone(),
                tool,
            }
        } else {
            LaunchSpec::App {
                exe: ra.res.as_ref().unwrap().exe.clone(),
                console: ra.console(),
                custom: ra.custom.clone(),
            }
        };
        // layout target (never for console programs: their window belongs to the terminal host)
        if let Some((mref, rect, maximized, saved)) = slot
            && !ra.console()
        {
            match geom::resolve_monitor(&mref.key, mref.index, mref.primary, mons) {
                Some((mi, matched)) => {
                    let m = &mons[mi];
                    let target = match saved {
                        // snapshot on the same monitor with the same work area: the exact saved frame
                        Some((frame, work)) if matched == MonitorMatch::Exact && work == m.work => {
                            geom::clamp_into(frame, &m.work)
                        }
                        _ => geom::to_physical(&rect, &m.work),
                    };
                    if matched != MonitorMatch::Exact {
                        let w = "ws.w.monitorFallback".to_string();
                        if !warnings.contains(&w) {
                            warnings.push(w);
                        }
                    }
                    public.slot = Some(PlannedSlot {
                        monitor: m.index,
                        matched,
                        target,
                        maximized,
                    });
                }
                None => public.note = Some("ws.r.noMonitor".into()),
            }
        }
        if ra.console() {
            public.note = Some("ws.r.consoleNoLayout".into());
        }
        let owned: Vec<&RawWindow> = wins
            .iter()
            .filter(|w| w.manage == Manage::Manageable && reg.owns(&ra, w))
            .collect();
        // opening a project or a console program is always a new action; plain apps reuse an open window
        if with_project || ra.console() || owned.is_empty() {
            if !launch_allowed {
                return skip(public, "ws.r.notRunning", ra);
            }
            public.action = StepAction::Launch;
            return StoredStep {
                public,
                launch: Some(launch),
                reuse: None,
                candidates: vec![],
                app: ra,
            };
        }
        if owned.len() == 1 {
            public.action = StepAction::Reuse;
            return StoredStep {
                public,
                launch: None,
                reuse: Some(owned[0].key),
                candidates: vec![],
                app: ra,
            };
        }
        let cands: Vec<(String, WindowKey)> = owned
            .iter()
            .map(|w| (self.tokens.issue(w.key), w.key))
            .collect();
        public.candidates = owned
            .iter()
            .zip(&cands)
            .map(|(w, (t, _))| Candidate {
                token: t.clone(),
                frame: w.frame,
                monitor: w
                    .monitor
                    .as_ref()
                    .and_then(|k| mons.iter().find(|m| &m.key == k))
                    .map(|m| m.index),
                state: w.state,
            })
            .collect();
        public.action = StepAction::Choose;
        public.note = Some("ws.r.choose".into());
        StoredStep {
            public,
            launch: None,
            reuse: None,
            candidates: cands,
            app: ra,
        }
    }

    fn finish_plan(
        &self,
        sp: StoredPlan,
        project: Option<ProjectLink>,
        warnings: Vec<String>,
    ) -> ActivationPlan {
        let public = ActivationPlan {
            token: String::new(),
            kind: sp.kind,
            workspace_id: sp.workspace_id.clone(),
            workspace_name: sp.workspace_name.clone(),
            project,
            steps: sp.steps.iter().map(|s| s.public.clone()).collect(),
            warnings,
            expires_in_ms: PLAN_TTL.as_millis() as u32,
            focus: sp.focus,
        };
        if !sp.adhoc {
            *self.pending.lock().unwrap_or_else(|p| p.into_inner()) = Some(sp.workspace_id.clone());
        }
        ActivationPlan {
            token: self.plans.issue(sp),
            ..public
        }
    }

    /// Steps 1–5 of an activation: read the record, check the project, resolve apps and windows, show the plan.
    pub fn plan_activation(&self, id: &str) -> Result<ActivationPlan, EngineError> {
        let db = self.db()?;
        let row = db.workspace_get(id)?.ok_or(EngineError::NotFound)?;
        let spec = parse_stored(&row.spec).ok_or(EngineError::Corrupt)?;
        let mons = s_window::monitors();
        if mons.is_empty() {
            return Err(EngineError::NoMonitor);
        }
        let wins = s_window::enumerate(self.own_pid, &mons);
        let reg = self.registry();
        let project = self.project_ok(row.project_id.as_deref());
        let mut warnings = vec![];
        if project.as_ref().is_some_and(|p| !p.available) {
            warnings.push("ws.w.projectMissing".into());
        }
        let steps = spec
            .apps
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let slot = a
                    .slot
                    .as_ref()
                    .map(|s| (s.monitor.clone(), s.rect, s.maximized, None));
                self.plan_step(
                    i as u32,
                    &a.app,
                    a.with_project,
                    a.launch,
                    slot,
                    &reg,
                    &wins,
                    &mons,
                    project.as_ref(),
                    &mut warnings,
                )
            })
            .collect();
        let sp = StoredPlan {
            kind: PlanKind::Activate,
            workspace_id: row.id.clone(),
            workspace_name: row.name.clone(),
            revision: row.revision,
            snapshot_id: None,
            topology: geom::topology_signature(&mons),
            monitors: mons,
            steps,
            focus: spec.focus,
            adhoc: false,
        };
        Ok(self.finish_plan(sp, project, warnings))
    }

    /// Restore a saved window layout: reuse open windows; missing apps are launched only if `launch_missing`.
    pub fn plan_restore(
        &self,
        snapshot_id: i64,
        launch_missing: bool,
    ) -> Result<ActivationPlan, EngineError> {
        let db = self.db()?;
        let snap = db.snapshot_get(snapshot_id)?.ok_or(EngineError::NotFound)?;
        let items: Vec<SnapItem> =
            serde_json::from_str(&snap.data).map_err(|_| EngineError::Corrupt)?;
        if items.iter().any(|i| !i.rect.valid()) {
            return Err(EngineError::Corrupt);
        }
        let row = db
            .workspace_get(&snap.workspace_id)?
            .ok_or(EngineError::NotFound)?;
        let mons = s_window::monitors();
        if mons.is_empty() {
            return Err(EngineError::NoMonitor);
        }
        let wins = s_window::enumerate(self.own_pid, &mons);
        let reg = self.registry();
        let mut warnings = vec![];
        let steps = items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let slot = Some((
                    it.monitor.clone(),
                    it.rect,
                    it.maximized,
                    Some((it.frame, it.work)),
                ));
                self.plan_step(
                    i as u32,
                    &it.app,
                    false,
                    launch_missing,
                    slot,
                    &reg,
                    &wins,
                    &mons,
                    None,
                    &mut warnings,
                )
            })
            .collect();
        let sp = StoredPlan {
            kind: PlanKind::Restore,
            workspace_id: row.id.clone(),
            workspace_name: row.name.clone(),
            revision: row.revision,
            snapshot_id: Some(snapshot_id),
            topology: geom::topology_signature(&mons),
            monitors: mons,
            steps,
            focus: FocusPref::default(),
            adhoc: false,
        };
        Ok(self.finish_plan(sp, None, warnings))
    }

    /// Phase 26: plan the apps and window places of a saved session, with the same rules as a workspace (registry
    /// identities, live windows, monitors). Nothing is started; `execute` runs it once.
    pub fn plan_apps(
        &self,
        name: &str,
        project_id: Option<&str>,
        apps: &[WsApp],
    ) -> Result<ActivationPlan, EngineError> {
        if apps.is_empty() || apps.len() > MAX_APPS {
            return Err(EngineError::Invalid("errors.workspaces.snapshotSize"));
        }
        let mons = s_window::monitors();
        if mons.is_empty() {
            return Err(EngineError::NoMonitor);
        }
        let wins = s_window::enumerate(self.own_pid, &mons);
        let reg = self.registry();
        let project = self.project_ok(project_id);
        let mut warnings = vec![];
        let steps = apps
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let slot = a
                    .slot
                    .as_ref()
                    .filter(|s| s.rect.valid())
                    .map(|s| (s.monitor.clone(), s.rect, s.maximized, None));
                self.plan_step(
                    i as u32,
                    &a.app,
                    a.with_project,
                    a.launch,
                    slot,
                    &reg,
                    &wins,
                    &mons,
                    project.as_ref(),
                    &mut warnings,
                )
            })
            .collect();
        let sp = StoredPlan {
            kind: PlanKind::Activate,
            workspace_id: String::new(),
            workspace_name: clean(name, NAME_MAX),
            revision: 0,
            snapshot_id: None,
            topology: geom::topology_signature(&mons),
            monitors: mons,
            steps,
            focus: FocusPref::default(),
            adhoc: true,
        };
        Ok(self.finish_plan(sp, project, warnings))
    }

    /// Phase 26: window places of windows the user picked, as app entries of a session (places only, no titles).
    pub fn capture_apps(&self, picks: Vec<SnapPick>) -> Result<Vec<WsApp>, EngineError> {
        Ok(self
            .snap_items(picks)?
            .into_iter()
            .map(|i| WsApp {
                app: i.app,
                with_project: false,
                launch: true,
                slot: Some(Slot {
                    monitor: i.monitor,
                    rect: i.rect,
                    maximized: i.maximized,
                }),
            })
            .collect())
    }

    /// Drop a plan the user dismissed (its token can no longer be used).
    pub fn discard_plan(&self, token: &str) {
        let _ = self.plans.take(token);
        *self.pending.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }

    // ── execution ──
    pub fn status(&self) -> Option<ActivationStatus> {
        self.status
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn cancel(&self) -> bool {
        if self.running.load(Ordering::SeqCst) {
            self.cancel.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    /// Steps 6–10: validate the confirmation against the live situation, then launch and arrange in the background.
    pub fn execute(self: &Arc<Self>, c: Confirmation, notify: Notify) -> Result<u32, EngineError> {
        if self.running.load(Ordering::SeqCst) {
            return Err(EngineError::Busy);
        }
        let plan = self.plans.take(&c.token).map_err(EngineError::Confirm)?;
        *self.pending.lock().unwrap_or_else(|p| p.into_inner()) = None;
        let db = self.db()?;
        // the record must be exactly the one the user saw (a session's own record is checked by the session engine)
        if !plan.adhoc {
            let row = db
                .workspace_get(&plan.workspace_id)?
                .ok_or(EngineError::Stale("errors.workspaces.stale.record"))?;
            if row.revision != plan.revision {
                return Err(EngineError::Stale("errors.workspaces.stale.record"));
            }
        }
        if let Some(sid) = plan.snapshot_id
            && db.snapshot_get(sid)?.is_none()
        {
            return Err(EngineError::Stale("errors.workspaces.stale.record"));
        }
        if geom::topology_signature(&s_window::monitors()) != plan.topology {
            return Err(EngineError::Stale("errors.workspaces.stale.monitors"));
        }
        // choices must stay inside the confirmed plan
        let mut chosen: Vec<Option<WindowKey>> = vec![None; plan.steps.len()];
        for ch in &c.choices {
            let s = plan
                .steps
                .get(ch.idx as usize)
                .ok_or(EngineError::Invalid("errors.workspaces.choice"))?;
            if s.public.action != StepAction::Choose {
                return Err(EngineError::Invalid("errors.workspaces.choice"));
            }
            if let Some(t) = &ch.window {
                let k = s
                    .candidates
                    .iter()
                    .find(|(tok, _)| tok == t)
                    .map(|(_, k)| *k)
                    .ok_or(EngineError::Invalid("errors.workspaces.choice"))?;
                chosen[ch.idx as usize] = Some(k);
            }
        }
        for i in &c.approved_ai {
            if !plan
                .steps
                .get(*i as usize)
                .is_some_and(|s| s.public.ai && s.public.action == StepAction::Launch)
            {
                return Err(EngineError::Invalid("errors.workspaces.ai"));
            }
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(EngineError::Busy);
        }
        self.cancel.store(false, Ordering::SeqCst);
        let run = self.run_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let st = ActivationStatus {
            run,
            kind: plan.kind,
            workspace_id: plan.workspace_id.clone(),
            workspace_name: plan.workspace_name.clone(),
            state: WsState::Launching,
            steps: plan
                .steps
                .iter()
                .map(|s| StepResult {
                    idx: s.public.idx,
                    label: s.public.label.clone(),
                    status: StepStatus::Pending,
                    reason: None,
                    target: s.public.slot.as_ref().map(|x| x.target),
                    actual: None,
                })
                .collect(),
            started_at: s_persistence::now_ms() as f64,
            finished_at: None,
            focus: plan.focus,
        };
        *self.status.lock().unwrap_or_else(|p| p.into_inner()) = Some(st.clone());
        notify(&st);
        self.audit.record(
            if plan.kind == PlanKind::Activate {
                "workspaces.activate"
            } else {
                "workspaces.restore"
            },
            &plan.workspace_id,
            &format!("steps:{}", plan.steps.len()),
        );
        let me = self.clone();
        let approved = c.approved_ai.clone();
        std::thread::Builder::new()
            .name("s-workspace-activation".into())
            .spawn(move || {
                me.run(plan, chosen, approved, notify);
                me.running.store(false, Ordering::SeqCst);
            })
            .map_err(|_| {
                self.running.store(false, Ordering::SeqCst);
                EngineError::Busy
            })?;
        Ok(run)
    }

    fn update(&self, notify: &Notify, f: impl FnOnce(&mut ActivationStatus)) {
        let snap = {
            let mut g = self.status.lock().unwrap_or_else(|p| p.into_inner());
            let Some(s) = g.as_mut() else { return };
            f(s);
            s.clone()
        };
        notify(&snap);
    }

    fn set_step(
        &self,
        notify: &Notify,
        i: usize,
        status: StepStatus,
        reason: Option<&str>,
        actual: Option<Rect>,
    ) {
        self.update(notify, |s| {
            if let Some(x) = s.steps.get_mut(i) {
                x.status = status;
                x.reason = reason.map(str::to_string);
                if actual.is_some() {
                    x.actual = actual;
                }
            }
        });
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    fn run(
        &self,
        plan: StoredPlan,
        chosen: Vec<Option<WindowKey>>,
        approved_ai: Vec<u32>,
        notify: Notify,
    ) {
        let mons = plan.monitors.clone();
        let reg = self.registry();
        let mut keys: Vec<Option<WindowKey>> = vec![None; plan.steps.len()];
        // phase 1 — launch / reuse
        for (i, s) in plan.steps.iter().enumerate() {
            if self.cancelled() {
                break;
            }
            match s.public.action {
                StepAction::Skip => self.set_step(
                    &notify,
                    i,
                    StepStatus::Skipped,
                    s.public.note.as_deref(),
                    None,
                ),
                StepAction::Choose => match chosen[i] {
                    Some(k) => keys[i] = Some(k),
                    None => {
                        self.set_step(&notify, i, StepStatus::Skipped, Some("ws.r.noChoice"), None)
                    }
                },
                StepAction::Reuse => keys[i] = s.reuse,
                StepAction::Launch => {
                    if s.public.ai && !approved_ai.contains(&s.public.idx) {
                        self.set_step(
                            &notify,
                            i,
                            StepStatus::Skipped,
                            Some("ws.r.aiNotApproved"),
                            None,
                        );
                        continue;
                    }
                    self.set_step(&notify, i, StepStatus::Launching, None, None);
                    let baseline: Vec<WindowKey> = s_window::enumerate(self.own_pid, &mons)
                        .iter()
                        .filter(|w| reg.owns(&s.app, w))
                        .map(|w| w.key)
                        .collect();
                    let spawned = match s.launch.as_ref() {
                        Some(LaunchSpec::App {
                            exe,
                            console,
                            custom,
                        }) => {
                            if let Some(c) = custom
                                && apps::recheck(c).is_err()
                            {
                                self.set_step(
                                    &notify,
                                    i,
                                    StepStatus::Failed,
                                    Some("ws.r.changed"),
                                    None,
                                );
                                continue;
                            }
                            apps::spawn_app(exe, *console).map_err(|_| "ws.r.launchFailed")
                        }
                        Some(LaunchSpec::Project { project_id, tool }) => self
                            .projects
                            .launch_plan(project_id, *tool)
                            .map_err(|_| "ws.r.projectMissing")
                            .and_then(|p| p.spawn().map_err(|_| "ws.r.launchFailed")),
                        None => Err("ws.r.launchFailed"),
                    };
                    self.audit.record(
                        "workspaces.launch",
                        &plan.workspace_id,
                        &format!(
                            "{}:{}",
                            s.app.app.key(),
                            if spawned.is_ok() { "ok" } else { "refused" }
                        ),
                    );
                    let pid = match spawned {
                        Ok(p) => p,
                        Err(r) => {
                            self.set_step(&notify, i, StepStatus::Failed, Some(r), None);
                            continue;
                        }
                    };
                    if s.app.console() || s.public.slot.is_none() {
                        self.set_step(
                            &notify,
                            i,
                            StepStatus::Launched,
                            s.public.note.as_deref(),
                            None,
                        );
                        continue;
                    }
                    self.set_step(&notify, i, StepStatus::Waiting, None, None);
                    match self.wait_window(&reg, &s.app, pid, &baseline, &mons) {
                        Some(k) => keys[i] = Some(k),
                        None if self.cancelled() => break,
                        None => self.set_step(
                            &notify,
                            i,
                            StepStatus::Failed,
                            Some("ws.r.timeout"),
                            None,
                        ),
                    }
                }
            }
        }
        // phase 2 — arrange
        if !self.cancelled() {
            self.update(&notify, |s| s.state = WsState::Arranging);
        }
        for (i, s) in plan.steps.iter().enumerate() {
            if self.cancelled() {
                break;
            }
            let Some(k) = keys[i] else { continue };
            let Some(slot) = &s.public.slot else {
                self.set_step(&notify, i, StepStatus::Done, Some("ws.r.noLayout"), None);
                continue;
            };
            self.set_step(&notify, i, StepStatus::Placing, None, None);
            match s_window::place(&k, slot.target, slot.maximized, &mons) {
                Ok(p) if p.exact => {
                    self.set_step(&notify, i, StepStatus::Done, None, Some(p.actual))
                }
                Ok(p) => self.set_step(
                    &notify,
                    i,
                    StepStatus::Adjusted,
                    Some(if p.constrained {
                        "ws.r.minSize"
                    } else {
                        "ws.r.adjusted"
                    }),
                    Some(p.actual),
                ),
                Err(e) => self.set_step(&notify, i, StepStatus::Failed, Some(win_reason(e)), None),
            }
        }
        // result: the final record is written first, then published together with the end of the run (same lock),
        // so an observer that sees `finished_at` also sees the history row and an engine that is free again
        let cancelled = self.cancelled();
        let Some(mut st) = self.status() else {
            self.running.store(false, Ordering::SeqCst);
            return;
        };
        for x in st.steps.iter_mut() {
            if matches!(
                x.status,
                StepStatus::Pending
                    | StepStatus::Launching
                    | StepStatus::Waiting
                    | StepStatus::Placing
            ) {
                x.status = StepStatus::Cancelled;
                x.reason = Some("ws.r.cancelled".into());
            }
        }
        st.state = if cancelled {
            WsState::Cancelled
        } else {
            outcome(&st.steps)
        };
        st.finished_at = Some(s_persistence::now_ms() as f64);
        if let Some(db) = self.db.as_deref().filter(|_| !plan.adhoc) {
            let _ = db.activation_insert(&ActivationRow {
                id: 0,
                workspace_id: st.workspace_id.clone(),
                kind: if st.kind == PlanKind::Activate {
                    "activate".into()
                } else {
                    "restore".into()
                },
                started_at: st.started_at as i64,
                finished_at: st.finished_at.unwrap_or(st.started_at) as i64,
                result: st.state.as_str().into(),
                steps: serde_json::to_string(&st.steps).unwrap_or_else(|_| "[]".into()),
            });
            let _ =
                db.workspace_set_result(&st.workspace_id, st.started_at as i64, st.state.as_str());
            if matches!(st.state, WsState::Active | WsState::PartiallyActive) {
                let _ = db.meta_set(META_CURRENT, &st.workspace_id);
            }
        }
        self.update(&notify, |cur| {
            *cur = st;
            self.running.store(false, Ordering::SeqCst);
        });
    }

    /// Wait for the launched app's window: polls with backoff (150 ms → 600 ms) instead of one fixed sleep; ends on
    /// a new window owned by the app (or the started process), timeout, or cancel.
    fn wait_window(
        &self,
        reg: &Registry,
        app: &ResolvedApp,
        pid: u32,
        baseline: &[WindowKey],
        mons: &[Monitor],
    ) -> Option<WindowKey> {
        let deadline = Instant::now() + self.launch_timeout;
        let mut delay = Duration::from_millis(150);
        while Instant::now() < deadline {
            let step = delay.min(deadline.saturating_duration_since(Instant::now()));
            let t = Instant::now();
            while t.elapsed() < step {
                if self.cancelled() {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            let found = s_window::enumerate(self.own_pid, mons)
                .into_iter()
                .find(|w| {
                    !baseline.contains(&w.key)
                        && w.state != WinState::Minimized
                        && (w.key.pid == pid || reg.owns(app, w))
                });
            if let Some(w) = found {
                return Some(w.key);
            }
            delay = (delay * 3 / 2).min(Duration::from_millis(600));
        }
        None
    }

    // ── snapshots ──
    pub fn snapshots(&self, workspace_id: &str) -> Result<Vec<Snapshot>, EngineError> {
        Ok(self
            .db()?
            .snapshots_list(workspace_id)?
            .into_iter()
            .map(|r| Snapshot {
                id: r.id as u32,
                workspace_id: r.workspace_id,
                name: r.name,
                created_at: r.created_at as f64,
                items: serde_json::from_str::<Vec<SnapItem>>(&r.data)
                    .ok()
                    .filter(|v| v.iter().all(|i| i.rect.valid())),
            })
            .collect())
    }

    /// Save the geometry of windows the user picked (each must belong to the app it is saved for).
    pub fn snapshot_save(
        &self,
        workspace_id: &str,
        name: &str,
        picks: Vec<SnapPick>,
    ) -> Result<u32, EngineError> {
        let db = self.db()?;
        db.workspace_get(workspace_id)?
            .ok_or(EngineError::NotFound)?;
        if name.trim().is_empty() || name.len() > NAME_MAX || name.chars().any(char::is_control) {
            return Err(EngineError::Invalid("errors.workspaces.name"));
        }
        let items = self.snap_items(picks)?;
        let data = serde_json::to_string(&items).map_err(|_| EngineError::Db)?;
        Ok(db.snapshot_insert(workspace_id, name.trim(), &data)? as u32)
    }

    /// Geometry of picked windows; each must be manageable and belong to the app it is saved for.
    fn snap_items(&self, picks: Vec<SnapPick>) -> Result<Vec<SnapItem>, EngineError> {
        if picks.is_empty() || picks.len() > MAX_APPS {
            return Err(EngineError::Invalid("errors.workspaces.snapshotSize"));
        }
        let mons = s_window::monitors();
        let reg = self.registry();
        let mut items = vec![];
        let mut seen = vec![];
        for p in picks {
            let k = self
                .tokens
                .get(&p.window)
                .ok_or(EngineError::Invalid("errors.workspaces.window"))?;
            if seen.contains(&k) || items.iter().any(|i: &SnapItem| i.app == p.app) {
                return Err(EngineError::Invalid("errors.workspaces.duplicateApp"));
            }
            seen.push(k);
            let w = s_window::validate(&k, &mons).map_err(EngineError::Window)?;
            if w.manage != Manage::Manageable {
                return Err(EngineError::Window(WinError::NotManageable));
            }
            if w.state == WinState::Minimized {
                return Err(EngineError::Invalid("errors.workspaces.minimized"));
            }
            let ra = reg
                .get(&p.app)
                .ok_or(EngineError::Invalid("errors.workspaces.app"))?;
            if !reg.owns(ra, &w) {
                return Err(EngineError::Invalid("errors.workspaces.appMismatch"));
            }
            let m = geom::monitor_of(&w.frame, &mons).ok_or(EngineError::NoMonitor)?;
            items.push(SnapItem {
                app: p.app,
                monitor: MonitorRef {
                    key: m.key.clone(),
                    index: m.index,
                    primary: m.primary,
                },
                rect: geom::to_normalized(&w.frame, &m.work),
                frame: w.frame,
                work: m.work,
                maximized: w.state == WinState::Maximized,
            });
        }
        Ok(items)
    }

    pub fn snapshot_delete(&self, id: i64) -> Result<(), EngineError> {
        if !self.db()?.snapshot_delete(id)? {
            return Err(EngineError::NotFound);
        }
        Ok(())
    }

    pub fn history(
        &self,
        workspace_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ActivationRecord>, EngineError> {
        Ok(self
            .db()?
            .activations_list(workspace_id, limit)?
            .into_iter()
            .map(|r| ActivationRecord {
                id: r.id as u32,
                workspace_id: r.workspace_id,
                kind: if r.kind == "restore" {
                    PlanKind::Restore
                } else {
                    PlanKind::Activate
                },
                started_at: r.started_at as f64,
                finished_at: r.finished_at as f64,
                state: WsState::parse(&r.result),
                steps: serde_json::from_str(&r.steps).unwrap_or_default(),
            })
            .collect())
    }
}

pub fn win_reason(e: WinError) -> &'static str {
    match e {
        WinError::Gone => "ws.r.gone",
        WinError::Reused => "ws.r.reused",
        WinError::NotManageable => "ws.r.notManageable",
        WinError::PermissionDenied => "ws.r.permission",
        WinError::Hung => "ws.r.hung",
        WinError::Failed => "ws.r.failed",
        WinError::Unsupported => "ws.r.unsupported",
    }
}

/// Skips the user chose (no window picked, AI CLI not ticked, launch off) are not failures.
fn intentional(reason: Option<&str>) -> bool {
    matches!(
        reason,
        Some("ws.r.noChoice" | "ws.r.aiNotApproved" | "ws.r.notRunning")
    )
}

pub fn outcome(steps: &[StepResult]) -> WsState {
    let ok = steps
        .iter()
        .filter(|s| {
            matches!(
                s.status,
                StepStatus::Done | StepStatus::Launched | StepStatus::Adjusted
            )
        })
        .count();
    let bad = steps
        .iter()
        .filter(|s| {
            s.status == StepStatus::Failed
                || (s.status == StepStatus::Skipped && !intentional(s.reason.as_deref()))
        })
        .count();
    match (ok, bad) {
        (_, 0) => WsState::Active,
        (0, _) => WsState::Failed,
        _ => WsState::PartiallyActive,
    }
}
