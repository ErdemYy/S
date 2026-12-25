//! Phase 21 module registry (ADR-0031): the built-in modules of S, registered with the same contract later phases use.
//!
//! - Everything here is compiled in. There is no way to add a module at run time, from a file or from the frontend.
//! - Turning an optional module off has a real effect: its IPC commands are refused before they reach the engine
//!   ([`Modules::blocked`], wrapped around the whole invoke handler), in-process readers (Assistant, Automation, Atlas,
//!   Activity Center) no longer get the engine, and what it runs is stopped ([`apply`]). Its data stays.
//! - Core modules have no switch. Remote stays `locked` here *and* by its own fail-closed lock; this registry cannot
//!   open it.
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::AppState;
use s_core::{ErrorCode, SError};
use s_modules::{ModuleConsent as C, ModulePolicy as P, ModuleRisk as R, ModuleScope as S, *};
use std::sync::{Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, State};

pub const EV_CHANGED: &str = "modules://changed";
const KEY: &str = "modules.off";

/// Capabilities that exist in S, with the least risk and consent each one has.
const CATALOG: Catalog = &[
    ("projects.read", R::Read, C::None),
    ("projects.scan", R::Low, C::EachTime),
    ("workspaces.activate", R::Confirm, C::EachTime),
    ("system.read", R::Read, C::None),
    ("storage.scan", R::Low, C::EachTime),
    ("ai.observe", R::Low, C::OptIn),
    ("ai.run-task", R::Confirm, C::EachTime),
    ("knowledge.index", R::Low, C::OptIn),
    ("automations.run", R::Confirm, C::OptIn),
    ("timeline.record", R::Low, C::None),
    ("assistant.provider", R::Low, C::OptIn),
    ("atlas.read", R::Read, C::None),
    ("island.notify", R::Low, C::None),
    ("control.windows", R::Confirm, C::EachTime),
    ("voice.listen", R::Low, C::OptIn),
    ("intelligence.memory", R::Low, C::OptIn),
    ("remote.listen", R::Confirm, C::OptIn),
    ("backup.create", R::Low, C::EachTime),
    ("backup.restore", R::Confirm, C::EachTime),
    ("developer.read", R::Read, C::None),
    ("developer.git-write", R::Confirm, C::EachTime),
    ("developer.run", R::Confirm, C::EachTime),
    ("developer.docker", R::Confirm, C::EachTime),
    ("developer.github", R::Low, C::OptIn),
    ("terminal.interactive", R::Low, C::EachTime),
    ("vision.capture", R::Low, C::EachTime),
    ("vision.read-text", R::Low, C::EachTime),
    ("vision.share", R::Confirm, C::EachTime),
    ("browser.link", R::Low, C::OptIn),
    ("research.read", R::Read, C::None),
    ("research.search", R::Confirm, C::EachTime),
    ("research.share", R::Confirm, C::EachTime),
    ("sessions.read", R::Read, C::None),
    ("sessions.restore", R::Confirm, C::EachTime),
    ("notes.write", R::Low, C::None),
    ("notes.files", R::Low, C::EachTime),
    ("notes.share", R::Confirm, C::EachTime),
];

struct Def {
    id: &'static str,
    policy: P,
    /// required, optional
    deps: (&'static [&'static str], &'static [&'static str]),
    perms: &'static [(&'static str, R, S, C)],
    routes: &'static [&'static str],
    settings: &'static [&'static str],
    events: &'static [ModuleEvent],
    resources: &'static [&'static str],
    commands: &'static [&'static str],
    /// declared budget: active MB, idle MB, helper processes
    budget: (u32, u32, u8),
}
const D: Def = Def {
    id: "",
    policy: P::Core,
    deps: (&[], &[]),
    perms: &[],
    routes: &[],
    settings: &[],
    events: &[],
    resources: &[],
    commands: &[],
    budget: (20, 0, 0),
};

const BUILT_IN: &[Def] = &[
    Def {
        id: "projects",
        perms: &[
            ("projects.read", R::Read, S::Projects, C::None),
            ("projects.scan", R::Low, S::GrantedPaths, C::EachTime),
        ],
        routes: &["#/projects"],
        commands: &["projects_"],
        ..D
    },
    Def {
        id: "workspaces",
        deps: (&["projects"], &[]),
        perms: &[("workspaces.activate", R::Confirm, S::Windows, C::EachTime)],
        routes: &["#/workspaces"],
        commands: &["workspaces_"],
        ..D
    },
    Def {
        id: "system",
        perms: &[("system.read", R::Read, S::Windows, C::None)],
        routes: &["#/system"],
        commands: &["system_"],
        ..D
    },
    Def {
        id: "storage",
        policy: P::Optional,
        deps: (&[], &["projects"]),
        perms: &[("storage.scan", R::Low, S::GrantedPaths, C::EachTime)],
        routes: &["#/storage"],
        commands: &["storage_"],
        budget: (150, 0, 0),
        ..D
    },
    Def {
        id: "ai",
        deps: (&["projects"], &[]),
        perms: &[
            ("ai.observe", R::Low, S::OwnData, C::OptIn),
            ("ai.run-task", R::Confirm, S::Projects, C::EachTime),
        ],
        routes: &["#/ai"],
        resources: &["s-ai-hook"],
        commands: &["ai_", "orch_"],
        budget: (60, 0, 4),
        ..D
    },
    Def {
        id: "knowledge",
        perms: &[("knowledge.index", R::Low, S::GrantedPaths, C::OptIn)],
        routes: &["#/knowledge"],
        resources: &["s-knowledge-parse"],
        commands: &["knowledge_"],
        budget: (80, 0, 1),
        ..D
    },
    Def {
        id: "automations",
        perms: &[("automations.run", R::Confirm, S::Windows, C::OptIn)],
        routes: &["#/automations"],
        events: &[ModuleEvent::FocusChanged],
        commands: &["automation_"],
        ..D
    },
    Def {
        id: "timeline",
        perms: &[("timeline.record", R::Low, S::OwnData, C::None)],
        routes: &["#/timeline"],
        commands: &["activity_"],
        ..D
    },
    Def {
        id: "focus",
        deps: (&["timeline"], &[]),
        perms: &[("timeline.record", R::Low, S::OwnData, C::None)],
        routes: &["#/focus"],
        commands: &["focus_"],
        ..D
    },
    Def {
        id: "assistant",
        perms: &[("assistant.provider", R::Low, S::Network, C::OptIn)],
        routes: &["#/assistant"],
        events: &[ModuleEvent::ActiveProjectChanged],
        commands: &["assistant_"],
        ..D
    },
    Def {
        id: "atlas",
        policy: P::Optional,
        deps: (&["projects"], &["storage", "intelligence"]),
        perms: &[("atlas.read", R::Read, S::OwnData, C::None)],
        routes: &["#/atlas"],
        commands: &["atlas_"],
        budget: (200, 0, 0),
        ..D
    },
    Def {
        id: "island",
        perms: &[("island.notify", R::Low, S::Windows, C::None)],
        events: &[ModuleEvent::PreferencesChanged, ModuleEvent::BackupFinished],
        commands: &["desktop_"],
        ..D
    },
    Def {
        id: "control",
        perms: &[("control.windows", R::Confirm, S::Windows, C::EachTime)],
        routes: &["#/control"],
        commands: &["control_"],
        ..D
    },
    Def {
        id: "voice",
        policy: P::Optional,
        deps: (&["assistant"], &[]),
        perms: &[("voice.listen", R::Low, S::Microphone, C::OptIn)],
        resources: &["s-voice-worker", "speech-models"],
        commands: &["voice_"],
        budget: (600, 0, 1),
        ..D
    },
    Def {
        id: "intelligence",
        policy: P::Optional,
        perms: &[("intelligence.memory", R::Low, S::OwnData, C::OptIn)],
        routes: &["#/intelligence"],
        commands: &["intel_"],
        ..D
    },
    Def {
        id: "center",
        deps: (&["timeline"], &["intelligence"]),
        perms: &[("timeline.record", R::Low, S::OwnData, C::None)],
        routes: &["#/center"],
        commands: &["unified_"],
        ..D
    },
    Def {
        id: "remote",
        policy: P::Locked,
        perms: &[("remote.listen", R::Confirm, S::Network, C::OptIn)],
        // no command binding: its status panel must stay readable, and `s-remote` refuses to listen by itself
        settings: &["remote"],
        ..D
    },
    Def {
        id: "backup",
        deps: (&["automations"], &[]),
        perms: &[
            ("backup.create", R::Low, S::GrantedPaths, C::EachTime),
            ("backup.restore", R::Confirm, S::OwnData, C::EachTime),
        ],
        routes: &["#/backup"],
        commands: &["backup_"],
        budget: (90, 1, 0),
        ..D
    },
    Def {
        id: "developer",
        policy: P::Optional,
        deps: (&["projects", "system"], &[]),
        perms: &[
            ("developer.read", R::Read, S::Projects, C::None),
            ("developer.git-write", R::Confirm, S::Projects, C::EachTime),
            ("developer.run", R::Confirm, S::Projects, C::EachTime),
            ("developer.docker", R::Confirm, S::Windows, C::EachTime),
            ("developer.github", R::Low, S::Network, C::OptIn),
        ],
        routes: &["#/developer"],
        commands: &["developer_"],
        // what the user's own programs need is not part of S's budget
        budget: (60, 0, 0),
        ..D
    },
    Def {
        id: "terminal",
        policy: P::Optional,
        deps: (&["projects"], &[]),
        // granted to the terminal window only; no other module can declare it
        perms: &[("terminal.interactive", R::Low, S::Windows, C::EachTime)],
        commands: &["terminal_"],
        budget: (120, 0, 0),
        ..D
    },
    Def {
        id: "vision",
        policy: P::Optional,
        deps: (&["control", "assistant"], &["projects", "knowledge", "ai"]),
        perms: &[
            ("vision.capture", R::Low, S::Windows, C::EachTime),
            ("vision.read-text", R::Low, S::OwnData, C::EachTime),
            ("vision.share", R::Confirm, S::Network, C::EachTime),
        ],
        routes: &["#/vision"],
        resources: &["s-vision-decode"],
        commands: &["vision_"],
        // a 4K frame with its edited copy and the recogniser's enlarged copy; nothing without an image
        budget: (200, 0, 1),
        ..D
    },
    Def {
        // Phase 24: S Browser is a separate program; inside S only the gateway (an idle pipe listener) exists
        id: "browser",
        policy: P::Optional,
        deps: (
            &[],
            &["assistant", "vision", "knowledge", "projects", "developer"],
        ),
        perms: &[("browser.link", R::Low, S::OwnData, C::OptIn)],
        resources: &["sbrowser", "browser-link-pipe"],
        commands: &["browser_"],
        budget: (2, 0, 0),
        ..D
    },
    Def {
        // Phase 25: S Web Intelligence — idle until a user-approved plan runs; one research at a time
        id: "research",
        policy: P::Optional,
        deps: (
            &[],
            &["assistant", "knowledge", "projects", "browser", "vision"],
        ),
        perms: &[
            ("research.read", R::Read, S::OwnData, C::None),
            ("research.search", R::Confirm, S::Network, C::EachTime),
            ("research.share", R::Confirm, S::Network, C::EachTime),
        ],
        routes: &["#/research"],
        resources: &["s-knowledge-parse"],
        commands: &["research_"],
        // a running research holds at most its sources' text (capped) and 3 download buffers
        budget: (60, 0, 1),
        ..D
    },
    Def {
        // Phase 26: S Session Studio — references only; a restore runs through the engines that own them
        id: "sessions",
        policy: P::Optional,
        deps: (
            &["workspaces"],
            &[
                "developer",
                "terminal",
                "browser",
                "ai",
                "knowledge",
                "research",
            ],
        ),
        perms: &[
            ("sessions.read", R::Read, S::OwnData, C::None),
            ("sessions.restore", R::Confirm, S::Windows, C::EachTime),
        ],
        routes: &["#/sessions"],
        commands: &["session_"],
        budget: (10, 0, 0),
        ..D
    },
    Def {
        // Phase 27: S Note Studio — the note is the Knowledge note; files only from a Windows dialog
        id: "notes",
        policy: P::Optional,
        deps: (
            &["knowledge"],
            &["assistant", "projects", "vision", "sessions", "voice", "browser", "research"],
        ),
        perms: &[
            ("notes.write", R::Low, S::OwnData, C::None),
            ("notes.files", R::Low, S::GrantedPaths, C::EachTime),
            ("notes.share", R::Confirm, S::Network, C::EachTime),
        ],
        routes: &["#/notes"],
        commands: &["notes_"],
        // one open note with its editor; an import holds one file at a time
        budget: (40, 0, 0),
        ..D
    },
    Def {
        id: "settings",
        routes: &["#/settings"],
        settings: &["modules"],
        ..D
    },
];

fn manifest(d: &Def) -> ModuleManifest {
    let v = env!("CARGO_PKG_VERSION");
    let own = |x: &[&str]| x.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let dep = |id: &str, optional| ModuleDependency {
        id: id.to_owned(),
        min_version: v.into(),
        optional,
    };
    let (need, like) = d.deps;
    ModuleManifest {
        id: d.id.into(),
        name: format!("mod.n.{}", d.id),
        // built-in modules are released with S
        version: v.into(),
        requires_s: v.into(),
        dependencies: need
            .iter()
            .map(|i| dep(i, false))
            .chain(like.iter().map(|i| dep(i, true)))
            .collect(),
        provides: CATALOG
            .iter()
            .filter(|c| c.0.split('.').next() == Some(d.id))
            .map(|c| c.0.to_owned())
            .collect(),
        permissions: d
            .perms
            .iter()
            .map(|p| ModulePermission {
                capability: p.0.into(),
                risk: p.1,
                scope: p.2,
                consent: p.3,
            })
            .collect(),
        routes: own(d.routes),
        settings: own(d.settings),
        events: d.events.to_vec(),
        resources: own(d.resources),
        policy: d.policy,
        budget: ModuleBudget {
            active_mb: d.budget.0,
            idle_mb: d.budget.1,
            processes: d.budget.2,
        },
        platforms: vec![ModulePlatform::Windows],
    }
}

pub struct Modules(Mutex<Registry>);

impl Modules {
    pub fn new(off: &[String]) -> Self {
        let mut r = Registry::new(CATALOG, env!("CARGO_PKG_VERSION"));
        for d in BUILT_IN {
            let b = Binding {
                commands: d.commands,
            };
            if let Err(e) = r.register(manifest(d), b) {
                // a test registers every built-in module; a refused one stays off instead of stopping S
                eprintln!("[S] module {} refused: {e:?}", d.id);
            }
        }
        r.resolve(off);
        for d in BUILT_IN.iter().filter(|d| d.policy == P::Core) {
            // the engines of core modules are built at start-up
            let _ = r.set_state(d.id, ModuleState::Initializing);
            let _ = r.set_state(d.id, ModuleState::Ready);
        }
        Self(Mutex::new(r))
    }
    pub fn load(db: Option<&s_persistence::Db>) -> Self {
        let off: Vec<String> = db
            .and_then(|d| d.meta_get(KEY).ok().flatten())
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default();
        Self::new(&off)
    }
    fn lock(&self) -> MutexGuard<'_, Registry> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn usable(&self, id: &str) -> bool {
        self.lock().usable(id)
    }
    /// The gate in front of every IPC command. The first use of an optional module moves it to `Ready`.
    pub fn blocked(&self, command: &str) -> bool {
        let mut r = self.lock();
        if r.blocked(command) {
            return true;
        }
        if let Some(id) = r.owner(command).map(str::to_owned)
            && r.set_state(&id, ModuleState::Initializing).is_ok()
        {
            let _ = r.set_state(&id, ModuleState::Ready);
        }
        false
    }
    /// Active / Ready follow what the engine really does; an unused module is not shown as started.
    fn mark(&self, id: &str, active: bool) {
        let mut r = self.lock();
        if active {
            for s in [
                ModuleState::Initializing,
                ModuleState::Ready,
                ModuleState::Active,
            ] {
                let _ = r.set_state(id, s);
            }
        } else if r
            .list()
            .iter()
            .any(|m| m.manifest.id == id && m.state == ModuleState::Active)
        {
            let _ = r.set_state(id, ModuleState::Ready);
        }
    }
}

/// Bring the engines in line with the switches (start-up and after a change).
pub fn apply(st: &AppState) {
    let on = |id| st.modules.usable(id);
    st.voice.svc.set_suspended(!on("voice"));
    if !on("storage") {
        st.storage.cancel();
    }
    if !on("vision") {
        st.vision.stop();
    }
    if !on("research") {
        st.research.stop();
    }
    if !on("sessions") {
        st.session.stop();
    }
    if !on("notes") {
        st.notes.stop();
    }
    // drops the cached graph: an Atlas that is off holds nothing, and layers of other modules are read again
    st.atlas.invalidate();
    st.desktop.refresh();
}

fn list(st: &AppState) -> Vec<ModuleInfo> {
    let m = &st.modules;
    if m.usable("storage") {
        m.mark("storage", {
            st.storage.status().phase != s_storage::model::StorageScanPhase::Idle
        });
    }
    if m.usable("voice") {
        let v = st.voice.svc.status();
        m.mark("voice", v.mic_open || v.speaking || v.worker.running);
    }
    if m.usable("developer") {
        m.mark("developer", st.developer.running() > 0);
    }
    if m.usable("vision") {
        m.mark("vision", st.vision.engine.phase().active());
    }
    if m.usable("research") {
        m.mark("research", st.research.engine.active().is_some());
    }
    if m.usable("sessions") {
        m.mark("sessions", st.session.engine.active());
    }
    if m.usable("notes") {
        m.mark("notes", st.notes.active());
    }
    if m.usable("terminal") {
        m.mark("terminal", st.terminal.sessions.running() > 0);
    }
    if let Some(b) = &st.backup {
        m.mark("backup", b.status().op.is_some());
    }
    m.lock().list()
}

#[tauri::command]
#[specta::specta]
pub fn modules_list(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<ModuleInfo>, SError> {
    only(&window, &[MAIN])?;
    Ok(list(&state))
}

fn map(e: RegError) -> SError {
    match e {
        RegError::NotFound => SError::new(ErrorCode::NotFound, "errors.module.unknown"),
        RegError::NoSwitch => SError::new(ErrorCode::Forbidden, "errors.module.noSwitch"),
        RegError::NeededBy => SError::new(ErrorCode::Unavailable, "errors.module.neededBy"),
        RegError::Needs => SError::new(ErrorCode::Unavailable, "errors.module.needs"),
        _ => SError::internal("errors.module.state"),
    }
}

/// Turn an optional module on or off. Its data and settings are kept.
#[tauri::command]
#[specta::specta]
pub fn modules_set_enabled(
    window: tauri::Window,
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<Vec<ModuleInfo>, SError> {
    only(&window, &[MAIN])?;
    // a running program is never ended as a side effect of a switch
    let busy = match id.as_str() {
        "developer" => state.developer.running() > 0,
        "terminal" => state.terminal.sessions.running() > 0,
        _ => false,
    };
    if busy && !enabled {
        return Err(SError::unavailable("errors.module.busy"));
    }
    if id == "terminal" && !enabled {
        crate::terminal_cmd::release(&app);
    }
    let off = state
        .modules
        .lock()
        .set_enabled(&id, enabled)
        .map_err(map)?;
    apply(&state);
    let what = if enabled { "on" } else { "off" };
    state.audit.record("module.switch", &id, what);
    let _ = app.emit(EV_CHANGED, ());
    if let Some(db) = &state.db {
        let v = serde_json::to_string(&off).unwrap_or_default();
        db.meta_set(KEY, &v)
            .map_err(|_| SError::internal("errors.module.save"))?;
    }
    Ok(list(&state))
}

/// Error of a command whose module is off.
pub fn off_error() -> SError {
    SError::new(ErrorCode::Forbidden, "errors.module.off")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_module_registers_and_every_command_has_an_owner() {
        let m = Modules::new(&[]);
        let l = m.lock().list();
        assert_eq!(l.len(), BUILT_IN.len());
        for i in &l {
            let want = match i.manifest.policy {
                P::Locked => ModuleState::Disabled,
                P::Optional => ModuleState::Available,
                P::Core => ModuleState::Ready,
            };
            assert_eq!(i.state, want, "{}", i.manifest.id);
        }
        // S's own commands: never gated
        let own = [
            "app", "settings", "state", "window", "security", "modules", "remote",
        ];
        for (c, _) in crate::commands::COMMAND_RISK {
            let p = c.split('_').next().unwrap();
            assert_eq!(m.lock().owner(c).is_none(), own.contains(&p), "{c}");
        }
    }

    #[test]
    fn off_blocks_exactly_the_commands_of_that_module() {
        let m = Modules::new(&["storage".into(), "projects".into(), "remote".into()]);
        for (c, _) in crate::commands::COMMAND_RISK {
            assert_eq!(m.blocked(c), c.starts_with("storage_"), "{c}");
        }
        assert!(!m.usable("storage") && m.usable("projects") && !m.usable("remote"));
        assert!(m.lock().set_enabled("remote", true).is_err());
        m.lock().set_enabled("storage", true).unwrap();
        assert!(!m.blocked("storage_list_roots"));
    }
}
