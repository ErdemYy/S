//! Phase 26 IPC shell for S Session Studio (ADR-0038, docs/SESSION_SECURITY_MODEL.md). Rules live in `s-session`; this
//! file connects a session's references to the engines that own them:
//! - apps and window places → the Workspaces engine's own confirmed plan (registry identities, live windows),
//! - browser tabs → a typed command to SBrowser.exe (normal window only, lazy),
//! - terminals → the Developer Hub's fixed shell kinds (never a command),
//! - services → a Developer Hub run plan with its own approval, AI tasks / knowledge / research / focus → links.
//!
//! No command takes a program, a path or a command line, and nothing is read until the user opens a view that needs it.
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::{AppState, lock};
use s_core::{ErrorCode, SError};
use s_developer::shells::ShellRequest;
use s_developer::tools::DevTool;
use s_island::notify::NoticeKind;
use s_session::contracts::SessionEvent;
use s_session::engine::{Ask, Host, Outcome, Preview, SesError, Sessions, valid_id};
use s_session::model::*;
use s_terminal::{ShellKind, TermState};
use s_workspaces::model as ws;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const EV_CHANGED: &str = "session://changed";
const MAX_EVENTS: usize = 30;
type Events = Arc<Mutex<VecDeque<(f64, &'static str)>>>;

pub struct Ses {
    pub engine: Arc<Sessions>,
    /// kind and time only (Activity Center); never a name, an address or a note
    events: Events,
}
impl Ses {
    pub fn events(&self) -> Vec<(f64, &'static str)> {
        lock(&self.events).iter().copied().collect()
    }
    pub fn stop(&self) {
        self.engine.stop();
    }
}

struct ShellHost {
    app: AppHandle,
    events: Events,
}

pub fn build(
    app: &AppHandle,
    db: Option<Arc<s_persistence::Db>>,
    audit: s_security::audit::Audit,
) -> Ses {
    let events: Events = Default::default();
    let host = Arc::new(ShellHost {
        app: app.clone(),
        events: events.clone(),
    });
    Ses {
        engine: Arc::new(Sessions::new(db, host, audit)),
        events,
    }
}

#[cfg(test)]
pub fn inert() -> Ses {
    struct NoHost;
    impl Host for NoHost {
        fn preview(&self, _: &Doc, _: &[String]) -> Preview {
            Preview::default()
        }
        fn drop_apps(&self, _: &str) {}
        fn run_apps(
            &self,
            _: &str,
            _: &[PlanStep],
            _: &[Choice],
            _: &[String],
            _: &AtomicBool,
            _: &dyn Fn(&str, Outcome),
        ) -> Result<(), &'static str> {
            Err("ses.err.off")
        }
        fn run_step(&self, _: &Doc, _: &PlanStep, _: &AtomicBool) -> Outcome {
            Outcome::new(StepState::Failed, None)
        }
        fn ask(&self, _: &Doc, _: &str) -> Result<Ask, &'static str> {
            Err("ses.err.off")
        }
        fn approve(&self, _: &Doc, _: &str, _: Option<&str>) -> Outcome {
            Outcome::new(StepState::Failed, None)
        }
        fn memory_load(&self) -> Option<u32> {
            None
        }
        fn changed(&self) {}
        fn event(&self, _: SessionEvent) {}
    }
    Ses {
        engine: Arc::new(Sessions::new(
            None,
            Arc::new(NoHost),
            s_security::audit::Audit::new(None),
        )),
        events: Default::default(),
    }
}

fn sval<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}
fn shell_kind(s: &str) -> Option<ShellKind> {
    serde_json::from_value(serde_json::Value::String(s.into())).ok()
}
fn shell_request(t: &Terminal) -> Option<ShellRequest> {
    Some(ShellRequest {
        // signing in is never part of a session
        shell: shell_kind(&t.shell).filter(|k| *k != ShellKind::GithubLogin)?,
        project_id: t.project_id.clone(),
        distro: t.distro.clone(),
        venv: t.venv.clone(),
    })
}
fn ai_shell(s: &str) -> bool {
    matches!(
        shell_kind(s),
        Some(ShellKind::ClaudeCli | ShellKind::CodexCli)
    )
}

/// The apps of a linked workspace (read now) and of the session itself, each once.
/// `Err` = the linked workspace no longer exists.
fn merged_apps(st: &AppState, d: &Doc) -> (Vec<(String, ws::WsApp)>, Vec<App>, bool) {
    let mut out: Vec<(String, ws::WsApp)> = vec![];
    let mut missing = false;
    if let Some(id) = &d.workspace_id {
        match st.workspaces.get(id).ok().and_then(|w| w.spec) {
            Some(s) => out.extend(s.apps.into_iter().map(|a| (a.app.key(), a))),
            None => missing = true,
        }
    }
    let mut unknown = vec![];
    for a in &d.apps {
        let Some(app) = s_workspaces::launcher::parse_key(&a.key) else {
            unknown.push(a.clone());
            continue;
        };
        let slot = a.slot.as_ref().and_then(|s| {
            serde_json::to_value(s)
                .ok()
                .and_then(|v| serde_json::from_value::<ws::Slot>(v).ok())
        });
        let x = ws::WsApp {
            app,
            with_project: a.with_project,
            launch: a.launch,
            slot,
        };
        match out.iter_mut().find(|(k, _)| *k == a.key) {
            Some(e) => e.1 = x,
            None => out.push((a.key.clone(), x)),
        }
    }
    out.truncate(ws::MAX_APPS);
    (out, unknown, missing)
}

fn apps_preview(st: &AppState, d: &Doc, exclude: &[String], p: &mut Preview) {
    let (apps, unknown, missing) = merged_apps(st, d);
    if missing {
        p.steps.push(
            PlanStep::new(
                "workspace".into(),
                Category::Apps,
                "Workspace",
                Action::None,
            )
            .unavailable("ses.r.workspaceGone"),
        );
    }
    for a in unknown {
        p.steps.push(
            PlanStep::new(
                format!("app:{}", a.key),
                Category::Apps,
                &a.label,
                Action::None,
            )
            .unavailable("ses.r.appGone"),
        );
    }
    let key = |k: &str| format!("app:{k}");
    let chosen: Vec<&(String, ws::WsApp)> = apps
        .iter()
        .filter(|(k, _)| !exclude.contains(&key(k)))
        .collect();
    let list: Vec<ws::WsApp> = chosen.iter().map(|x| x.1.clone()).collect();
    let reg = st.workspaces.registry();
    let label = |a: &ws::WsApp| reg.get(&a.app).map(|r| r.label.clone());
    let plan = if list.is_empty() {
        None
    } else {
        match st
            .workspaces
            .plan_apps(&d.name, d.project_id.as_deref(), &list)
        {
            Ok(x) => Some(x),
            Err(_) => {
                p.warnings.push("ses.w.windows".into());
                None
            }
        }
    };
    for (k, a) in &apps {
        let name = label(a)
            .or_else(|| d.apps.iter().find(|x| x.key == *k).map(|x| x.label.clone()))
            .unwrap_or_else(|| k.clone());
        let mut s = PlanStep::new(key(k), Category::Apps, &name, Action::Launch);
        let at = chosen.iter().position(|x| x.0 == *k);
        match (&plan, at) {
            (Some(pl), Some(i)) => {
                let x = &pl.steps[i];
                s.idx = x.idx;
                s.ai = x.ai;
                s.reason = x.note.clone();
                s.action = match x.action {
                    ws::StepAction::Reuse => Action::Reuse,
                    ws::StepAction::Launch => Action::Launch,
                    ws::StepAction::Choose => Action::Choose,
                    ws::StepAction::Skip => Action::None,
                };
                if x.action == ws::StepAction::Skip {
                    s.ready = if x.note.as_deref() == Some("ws.r.notRunning") {
                        Ready::Already
                    } else {
                        Ready::Unavailable
                    };
                }
                if let Some(t) = &x.slot {
                    s.details.push(Detail::new(
                        "window",
                        format!("#{} · {}×{}", t.monitor + 1, t.target.w, t.target.h),
                    ));
                    if t.matched != s_window::geom::MonitorMatch::Exact {
                        s.details.push(Detail::new("otherMonitor", ""));
                    }
                }
                s.candidates = x
                    .candidates
                    .iter()
                    .enumerate()
                    .map(|(n, c)| Candidate {
                        token: c.token.clone(),
                        label: format!(
                            "{} · #{} · {}×{}",
                            n + 1,
                            c.monitor.unwrap_or(0) + 1,
                            c.frame.w,
                            c.frame.h
                        ),
                    })
                    .collect();
            }
            // selected, but there is no plan for it now
            (None, Some(_)) => s = s.unavailable("ses.w.windows"),
            _ => s.action = Action::None,
        }
        p.steps.push(s);
    }
    if let Some(pl) = plan {
        for w in pl.warnings {
            if !p.warnings.contains(&w) {
                p.warnings.push(w);
            }
        }
        p.apps = Some(pl.token);
    }
}

fn service_details(st: &AppState, id: &str) -> Result<(Vec<Detail>, Vec<String>, String), SError> {
    let r = st.developer.run_plan(id)?;
    let mut d = vec![
        Detail::new("program", r.program),
        Detail::new("args", r.args.join(" ")),
        Detail::new("folder", r.folder),
        Detail::new("project", r.project),
    ];
    let ports = st
        .developer
        .profile(id)
        .map(|p| p.input.ports)
        .unwrap_or_default();
    let list = |v: &[u16]| v.iter().map(u16::to_string).collect::<Vec<_>>().join(", ");
    if !ports.is_empty() {
        d.push(Detail::new("ports", list(&ports)));
    }
    if !r.busy_ports.is_empty() {
        d.push(Detail::new("busyPorts", list(&r.busy_ports)));
    }
    if let Some(s) = r.script {
        d.push(Detail::new("script", s));
    }
    d.push(Detail::new(
        if r.approved {
            "approvedBefore"
        } else {
            "firstApproval"
        },
        "",
    ));
    Ok((d, r.warnings, r.token))
}

/// Containers and image downloads are never part of a restore (the user starts them in the Developer Hub).
fn manual_only(p: &s_developer::runs::Profile) -> bool {
    p.input.tool == DevTool::Compose
}

fn rest_preview(st: &AppState, d: &Doc, p: &mut Preview) {
    let on = |m: &str| st.modules.usable(m);
    if let Some(b) = d.browser.as_ref().filter(|b| !b.tabs.is_empty()) {
        let mut s = PlanStep::new(
            "browser".into(),
            Category::Browser,
            "S Browser",
            Action::Open,
        );
        if let Some(x) = &b.space {
            s.details.push(Detail::new("space", x));
        }
        s.details
            .extend(b.tabs.iter().map(|t| Detail::new("tab", &t.url)));
        if !on("browser") || !crate::browser_cmd::installed() {
            s = s.unavailable("ses.r.browserOff");
        }
        p.steps.push(s);
    }
    let shells = if d.terminals.is_empty() {
        vec![]
    } else {
        st.developer.shells(&crate::terminal_cmd::distros(st))
    };
    for (i, t) in d.terminals.iter().enumerate() {
        let mut s = PlanStep::new(
            format!("term:{i}"),
            Category::Terminals,
            &t.name,
            Action::Open,
        );
        let kind = shell_request(t).map(|r| r.shell);
        s.details.push(Detail::new(
            "shell",
            kind.map_or(t.shell.clone(), |k| {
                s_developer::shells::label(k).to_owned()
            }),
        ));
        if let Some(pid) = &t.project_id {
            match st.projects.get(pid) {
                Ok(x) => s.details.push(Detail::new("project", x.summary.name)),
                Err(_) => {
                    p.steps.push(s.unavailable("ses.r.projectGone"));
                    continue;
                }
            }
        }
        let open = st.terminal.sessions.list().into_iter().any(|x| {
            x.state == TermState::Running
                && Some(x.shell) == kind
                && x.project_id == t.project_id
                && x.title == t.name
        });
        s = if !on("terminal") {
            s.unavailable("ses.r.moduleOff")
        } else if !shells.iter().any(|x| Some(x.shell) == kind && x.available) {
            s.unavailable("ses.r.shellGone")
        } else if open {
            s.ready = Ready::Already;
            s.action = Action::Reuse;
            s.reason = Some("ses.r.termOpen".into());
            s
        } else if ai_shell(&t.shell) {
            s.ready = Ready::NeedsApproval;
            s.reason = Some("ses.r.aiShell".into());
            s
        } else {
            s
        };
        p.steps.push(s);
    }
    let live = if d.services.is_empty() || !on("developer") {
        vec![]
    } else {
        st.developer.runs(None).live
    };
    for r in &d.services {
        let mut s = PlanStep::new(
            format!("svc:{}", r.id),
            Category::Services,
            &r.label,
            Action::Start,
        );
        s.href = Some("#/developer/runs".into());
        if !on("developer") {
            p.steps.push(s.unavailable("ses.r.moduleOff"));
            continue;
        }
        let Ok(x) = st.developer.profile(&r.id) else {
            p.steps.push(s.unavailable("ses.r.profileGone"));
            continue;
        };
        s.label = x.input.name.clone();
        s.href = Some(format!("#/developer/runs/{}", x.project_id));
        s.ready = Ready::NeedsApproval;
        if live.iter().any(|l| l.profile_id == r.id && l.state.live()) {
            s.ready = Ready::Already;
            s.action = Action::Reuse;
            s.reason = Some("ses.r.svcRunning".into());
        } else if manual_only(&x) {
            s.ready = Ready::Already;
            s.action = Action::None;
            s.reason = Some("ses.r.compose".into());
        } else {
            match service_details(st, &r.id) {
                Ok((det, _, _)) => {
                    if det.iter().any(|x| x.k == "busyPorts") {
                        s.reason = Some("ses.r.portBusy".into());
                    }
                    s.details = det;
                }
                Err(_) => s = s.unavailable("ses.r.svcBroken"),
            }
        }
        p.steps.push(s);
    }
    for a in &d.ai {
        let mut s = PlanStep::new(
            format!("ai:{}", a.id),
            Category::Ai,
            &a.label,
            Action::Present,
        );
        match st.orch.task(&a.id).filter(|_| on("ai")) {
            Some(t) => {
                s.label = t.title;
                s.href = Some(format!("#/ai/tasks/{}", t.id));
                s.details.push(Detail::new("provider", sval(&t.provider)));
                s.details.push(Detail::new("state", sval(&t.state)));
                let resume = st.orch.detail(&t.id).is_ok_and(|x| x.can_resume);
                s.reason = Some(
                    if resume {
                        "ses.r.aiResume"
                    } else {
                        "ses.r.aiManual"
                    }
                    .into(),
                );
            }
            None => s = s.unavailable("ses.r.taskGone"),
        }
        p.steps.push(s);
    }
    for k in &d.knowledge {
        let mut s = PlanStep::new(
            format!("know:{}:{}", sval(&k.kind), k.id),
            Category::Knowledge,
            &k.label,
            Action::Present,
        );
        let found = on("knowledge")
            && match k.kind {
                KnowKind::Note => st.knowledge.note(k.id as i64).is_ok(),
                // still inside a source the user grants now; the name must be the one the user saved (index ids are
                // reused after the index is rebuilt)
                KnowKind::Document => {
                    st.knowledge.doc_path(k.id as i64).is_ok()
                        && st
                            .knowledge
                            .document(k.id as i64)
                            .is_ok_and(|x| x.doc.name == k.label)
                }
            };
        s.href = Some(match k.kind {
            KnowKind::Note => format!("#/knowledge/notes/{}", k.id),
            KnowKind::Document => format!("#/knowledge/documents/{}", k.id),
        });
        if !found {
            s.href = None;
            s = s.unavailable("ses.r.docGone");
        }
        p.steps.push(s);
    }
    for r in &d.research {
        let mut s = PlanStep::new(
            format!("res:{}", r.id),
            Category::Research,
            &r.label,
            Action::Present,
        );
        let e = &st.research.engine;
        let found = on("research")
            && match r.kind {
                ResKind::Session => e.session(&r.id).is_ok(),
                ResKind::Collection => e.collections().iter().any(|c| c.id == r.id),
            };
        if found {
            s.href = Some(match r.kind {
                ResKind::Session => format!("#/research/session/{}", r.id),
                ResKind::Collection => format!("#/research/sessions/{}", r.id),
            });
        } else {
            s = s.unavailable("ses.r.researchGone");
        }
        p.steps.push(s);
    }
    if let Some(f) = d.focus {
        let mut s = PlanStep::new("focus".into(), Category::Focus, "Focus", Action::Present);
        s.details
            .push(Detail::new("minutes", f.minutes.to_string()));
        s.href = Some("#/focus".into());
        p.steps.push(s);
    }
}

impl ShellHost {
    fn st(&self) -> Option<tauri::State<'_, AppState>> {
        self.app.try_state::<AppState>()
    }
}

impl Host for ShellHost {
    fn preview(&self, d: &Doc, exclude: &[String]) -> Preview {
        let mut p = Preview::default();
        let Some(st) = self.st() else { return p };
        apps_preview(&st, d, exclude, &mut p);
        rest_preview(&st, d, &mut p);
        if d.project_id
            .as_ref()
            .is_some_and(|x| st.projects.get(x).is_err())
        {
            p.warnings.push("ses.r.projectGone".into());
        }
        p
    }

    fn drop_apps(&self, token: &str) {
        if let Some(st) = self.st() {
            st.workspaces.discard_plan(token);
        }
    }

    fn run_apps(
        &self,
        token: &str,
        steps: &[PlanStep],
        choices: &[Choice],
        ai: &[String],
        cancel: &AtomicBool,
        report: &dyn Fn(&str, Outcome),
    ) -> Result<(), &'static str> {
        let st = self.st().ok_or("ses.err.off")?;
        let idx = |k: &str| steps.iter().find(|s| s.key == k).map(|s| s.idx);
        let c = ws::Confirmation {
            token: token.to_owned(),
            choices: choices
                .iter()
                .filter_map(|c| {
                    Some(ws::Choice {
                        idx: idx(&c.key)?,
                        window: Some(c.window.clone()),
                    })
                })
                .collect(),
            approved_ai: ai.iter().filter_map(|k| idx(k)).collect(),
        };
        let run = st
            .workspaces
            .execute(c, Arc::new(|_| {}))
            .map_err(|e| match e {
                s_workspaces::engine::EngineError::Busy => "ses.r.windowsBusy",
                s_workspaces::engine::EngineError::Stale(_) => "ses.r.windowsChanged",
                _ => "ses.r.noResult",
            })?;
        let end = Instant::now() + Duration::from_secs(20 * 13);
        let mut told = false;
        let mut sent: Vec<Option<ws::StepStatus>> = vec![None; steps.len()];
        loop {
            let s = st
                .workspaces
                .status()
                .filter(|s| s.run == run)
                .ok_or("ses.r.noResult")?;
            for (n, p) in steps.iter().enumerate() {
                let Some(x) = s.steps.iter().find(|x| x.idx == p.idx) else {
                    continue;
                };
                // an app the plan already left out keeps the reason the user saw
                if matches!(p.ready, Ready::Unavailable | Ready::Already)
                    || sent[n] == Some(x.status)
                {
                    continue;
                }
                use ws::StepStatus as W;
                let state = match x.status {
                    W::Done | W::Launched | W::Adjusted => StepState::Completed,
                    W::Skipped => StepState::Skipped,
                    W::Failed => StepState::Failed,
                    W::Cancelled => StepState::Cancelled,
                    _ => continue,
                };
                sent[n] = Some(x.status);
                report(&p.key, Outcome::new(state, x.reason.as_deref()));
            }
            if s.finished_at.is_some() {
                return Ok(());
            }
            if (cancel.load(Ordering::SeqCst) || Instant::now() > end) && !told {
                st.workspaces.cancel();
                told = true;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    }

    fn run_step(&self, d: &Doc, s: &PlanStep, cancel: &AtomicBool) -> Outcome {
        let fail = |k: &str| Outcome::new(StepState::Failed, Some(k));
        let Some(st) = self.st() else {
            return fail("ses.err.off");
        };
        if s.key == "browser" {
            let Some(b) = &d.browser else {
                return fail("ses.r.noResult");
            };
            return open_tabs(&st, b, cancel);
        }
        match s
            .key
            .strip_prefix("term:")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|i| d.terminals.get(i))
        {
            Some(t) if !ai_shell(&t.shell) => open_terminal(&self.app, &st, t),
            _ => fail("ses.r.noResult"),
        }
    }

    fn ask(&self, d: &Doc, key: &str) -> Result<Ask, &'static str> {
        let st = self.st().ok_or("ses.err.off")?;
        if let Some(id) = key.strip_prefix("svc:") {
            if !d.services.iter().any(|s| s.id == id) || !st.modules.usable("developer") {
                return Err("ses.err.notFound");
            }
            let p = st.developer.profile(id).map_err(|_| "ses.r.profileGone")?;
            if manual_only(&p) {
                return Err("ses.r.compose");
            }
            let (details, warnings, token) =
                service_details(&st, id).map_err(|_| "ses.r.svcBroken")?;
            return Ok(Ask {
                details,
                warnings,
                token: Some(token),
            });
        }
        let t = terminal_of(d, key).ok_or("ses.err.notFound")?;
        Ok(Ask {
            details: vec![Detail::new(
                "shell",
                shell_kind(&t.shell).map_or("?", s_developer::shells::label),
            )],
            warnings: vec![],
            token: None,
        })
    }

    fn approve(&self, d: &Doc, key: &str, token: Option<&str>) -> Outcome {
        let fail = |k: &str| Outcome::new(StepState::Failed, Some(k));
        let Some(st) = self.st() else {
            return fail("ses.err.off");
        };
        if let Some(id) = key.strip_prefix("svc:") {
            let Some(t) = token.filter(|_| st.modules.usable("developer")) else {
                return fail("ses.err.confirm");
            };
            // started meanwhile (by the user, another restore): not a second time
            if st
                .developer
                .runs(None)
                .live
                .iter()
                .any(|l| l.profile_id == id && l.state.live())
            {
                return Outcome::new(StepState::Skipped, Some("ses.r.svcRunning"));
            }
            // the Developer Hub resolves the program again and refuses anything that differs from what was shown
            return match st.developer.run_execute(t) {
                Ok(_) => Outcome::new(StepState::Completed, Some("ses.r.svcStarted")),
                Err(_) => fail("ses.r.svcRefused"),
            };
        }
        match terminal_of(d, key) {
            Some(t) => open_terminal(&self.app, &st, t),
            None => fail("ses.r.noResult"),
        }
    }

    fn memory_load(&self) -> Option<u32> {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: `m` is a correctly sized structure owned by this frame.
        unsafe { GlobalMemoryStatusEx(&mut m) }
            .ok()
            .map(|()| m.dwMemoryLoad)
    }

    fn changed(&self) {
        let _ = self.app.emit_to(MAIN, EV_CHANGED, ());
        if let Some(st) = self.st() {
            st.atlas.invalidate();
        }
    }

    fn event(&self, e: SessionEvent) {
        let (kind, ok) = match &e {
            SessionEvent::RestoreCompleted { partial: false, .. } => ("restored", true),
            SessionEvent::RestoreCompleted { partial: true, .. } => ("partial", true),
            SessionEvent::RestoreFailed { .. } => ("failed", false),
            _ => return,
        };
        {
            let mut ev = lock(&self.events);
            if ev.len() >= MAX_EVENTS {
                ev.pop_front();
            }
            ev.push_back((s_session::now_ms() as f64, kind));
        }
        let Some(st) = self.st() else { return };
        let set = st.session.engine.settings();
        if set.island {
            let k = if ok {
                NoticeKind::SessionDone
            } else {
                NoticeKind::SessionFailed
            };
            st.desktop
                .control_notice(k, crate::desktop_cmd::notice_key(k), "", None);
        }
        if set.timeline && ok {
            let at = s_session::now_ms();
            let _ = st.activity.ingest(s_activity::model::Ingest {
                kind: s_activity::model::IngestKind::Session,
                at,
                duration_ms: None,
                project_id: None,
                workspace_id: None,
                session_id: None,
                subject: "S Session".into(),
                dedup: format!("session:{at}"),
            });
        }
    }
}

fn terminal_of<'a>(d: &'a Doc, key: &str) -> Option<&'a Terminal> {
    let i: usize = key.strip_prefix("term:")?.parse().ok()?;
    d.terminals.get(i)
}

/// Opens an empty shell in its project folder. Nothing is typed into it.
fn open_terminal(app: &AppHandle, st: &AppState, t: &Terminal) -> Outcome {
    let fail = |k: &str| Outcome::new(StepState::Failed, Some(k));
    if !st.modules.usable("terminal") {
        return fail("ses.r.moduleOff");
    }
    let Some(r) = shell_request(t) else {
        return fail("ses.r.shellGone");
    };
    match crate::terminal_cmd::open(st, &r, 100, 30) {
        Ok(x) => {
            if x.title != t.name && !t.name.trim().is_empty() {
                let _ = st.terminal.sessions.rename(&x.id, &t.name);
            }
            crate::terminal_cmd::show(app, Some(x.id));
            Outcome::done()
        }
        Err(_) => fail("ses.r.termRefused"),
    }
}

fn open_tabs(st: &AppState, b: &Browser, cancel: &AtomicBool) -> Outcome {
    use s_browser::gateway::{CmdReply, Command, SetGroup, SetTab, TabSet};
    let fail = |k: &str| Outcome::new(StepState::Failed, Some(k));
    if !st.modules.usable("browser") {
        return fail("ses.r.moduleOff");
    }
    let set = TabSet {
        space: b.space.clone(),
        tabs: b
            .tabs
            .iter()
            .map(|t| SetTab {
                url: t.url.clone(),
                pinned: t.pinned,
                group: t.group,
            })
            .collect(),
        groups: b
            .groups
            .iter()
            .map(|g| SetGroup {
                name: g.name.clone(),
                color: g.color.clone(),
            })
            .collect(),
        active: b.active,
        split: b.split,
    };
    let cmd = Command::RestoreTabs { set };
    if !cmd.valid() {
        return fail("ses.r.noResult");
    }
    match crate::browser_cmd::ask(st, &cmd, true, cancel) {
        Some(CmdReply::Restored { refused: 0, .. }) => Outcome::done(),
        Some(CmdReply::Restored { .. }) => fail("ses.r.tabsSome"),
        _ if cancel.load(Ordering::SeqCst) => Outcome::new(StepState::Cancelled, None),
        _ => fail("ses.r.browserNoAnswer"),
    }
}

/// S is quitting: S's own open terminals and services, only for a session whose user allowed it.
pub fn on_exit(st: &AppState) {
    if !st.modules.usable("sessions") {
        return;
    }
    let terms = open_terminals(st);
    let services = st
        .developer
        .runs(None)
        .live
        .into_iter()
        .filter(|r| r.kind == s_developer::runs::RunKind::Service)
        .map(|r| Ref {
            id: r.profile_id,
            label: r.name,
        })
        .collect();
    st.session.engine.auto_update(terms, services);
}

fn open_terminals(st: &AppState) -> Vec<Terminal> {
    st.terminal
        .sessions
        .list()
        .into_iter()
        .filter(|t| {
            t.state == TermState::Running
                && t.shell != ShellKind::GithubLogin
                // its distribution is not recorded by the session; opening "some" distribution would be a guess
                && t.shell != ShellKind::Wsl
        })
        .take(TERMINALS_MAX)
        .map(|t| Terminal {
            name: t.title.chars().take(NAME_MAX).collect(),
            shell: sval(&t.shell),
            project_id: t.project_id,
            distro: None,
            venv: None,
        })
        .collect()
}

// ── helpers ──

fn map(e: SesError) -> SError {
    let code = match &e {
        SesError::Invalid(_) | SesError::Limit => ErrorCode::InvalidInput,
        SesError::NotFound => ErrorCode::NotFound,
        SesError::Confirm | SesError::Stale => ErrorCode::ConfirmationInvalid,
        SesError::Storage => ErrorCode::Internal,
        _ => ErrorCode::Unavailable,
    };
    let s = SError::new(code, e.key());
    match e {
        SesError::Invalid(f) => s.with("field", f),
        _ => s,
    }
}

async fn work<T: Send + 'static>(
    window: &tauri::Window,
    f: impl FnOnce(&AppState, &Arc<Sessions>) -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    only(window, &[MAIN])?;
    let h = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = h.state::<AppState>();
        f(&st, &st.session.engine)
    })
    .await
    .map_err(|_| SError::internal("errors.system.worker"))?
}

fn sid(id: &str) -> Result<(), SError> {
    if valid_id(id, "se") {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}
fn rid(id: &str) -> Result<(), SError> {
    if valid_id(id, "sr") {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "run"))
    }
}
fn key_ok(k: &str) -> Result<(), SError> {
    if k.len() <= 100 && !k.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "key"))
    }
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub async fn session_get_status(window: tauri::Window) -> Result<Status, SError> {
    work(&window, |_, e| Ok(e.status())).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_list(window: tauri::Window) -> Result<Vec<Summary>, SError> {
    work(&window, |_, e| e.list().map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_get(window: tauri::Window, id: String) -> Result<Full, SError> {
    sid(&id)?;
    work(&window, move |_, e| e.get(&id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_get_revisions(
    window: tauri::Window,
    id: String,
) -> Result<Vec<Revision>, SError> {
    sid(&id)?;
    work(&window, move |_, e| e.revisions(&id).map_err(map)).await
}

/// Restores of one session, or of all of them, newest first.
#[tauri::command]
#[specta::specta]
pub async fn session_get_history(
    window: tauri::Window,
    id: Option<String>,
) -> Result<Vec<Run>, SError> {
    if let Some(i) = &id {
        sid(i)?;
    }
    work(&window, move |_, e| e.runs(id.as_deref()).map_err(map)).await
}

/// The restore that runs now or ran last in this run of S.
#[tauri::command]
#[specta::specta]
pub async fn session_get_run(window: tauri::Window) -> Result<Option<Run>, SError> {
    work(&window, |_, e| Ok(e.status_run())).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_compare(
    window: tauri::Window,
    left: Point,
    right: Point,
) -> Result<Comparison, SError> {
    sid(&left.id)?;
    sid(&right.id)?;
    work(&window, move |_, e| e.compare(&left, &right).map_err(map)).await
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesWindow")]
pub struct CapWindow {
    /// temporary handle; useless after S restarts
    pub token: String,
    /// registry key; `None` = not an app S knows (it cannot be saved)
    pub key: Option<String>,
    pub label: String,
    pub monitor: Option<u32>,
    pub minimized: bool,
    pub capturable: bool,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesSource")]
pub struct CapItem {
    pub id: String,
    pub label: String,
    /// project, state, provider … as shown
    pub detail: String,
    pub project_id: Option<String>,
    /// in use now (a running service, the current workspace)
    pub active: bool,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesSources")]
pub struct Sources {
    pub windows: Vec<CapWindow>,
    pub apps: Vec<CapItem>,
    pub workspaces: Vec<CapItem>,
    /// only when asked for: addresses of S Browser's normal window
    pub browser: Option<Browser>,
    pub browser_left_out: u32,
    /// S Browser is not open, not installed or did not answer
    pub browser_reason: Option<String>,
    pub terminals: Vec<Terminal>,
    pub services: Vec<CapItem>,
    pub ai: Vec<AiRef>,
    pub notes: Vec<CapItem>,
    pub documents: Vec<CapItem>,
    pub research: Vec<CapItem>,
    pub collections: Vec<CapItem>,
    pub active_project: Option<String>,
}

/// What could go into a session right now. Read once, when the user opens the capture view. Window titles are never
/// read into it; browser addresses only with `browser: true`.
#[tauri::command]
#[specta::specta]
pub async fn session_list_sources(window: tauri::Window, browser: bool) -> Result<Sources, SError> {
    work(&window, move |st, _| Ok(sources(st, browser))).await
}

fn sources(st: &AppState, browser: bool) -> Sources {
    let on = |m: &str| st.modules.usable(m);
    let wins = st.workspaces.windows();
    let windows = wins
        .into_iter()
        .map(|w| {
            let minimized = w.state == s_window::WinState::Minimized;
            CapWindow {
                capturable: w.app.is_some()
                    && !minimized
                    && w.manage == s_window::Manage::Manageable,
                key: w.app.as_ref().map(ws::AppRef::key),
                label: w.app_label.or(w.exe_name).unwrap_or_default(),
                token: w.token,
                monitor: w.monitor,
                minimized,
            }
        })
        .collect();
    let item = |id: String, label: String| CapItem {
        id,
        label,
        detail: String::new(),
        project_id: None,
        active: false,
    };
    let (mut tabs, mut left_out, mut reason) = (None, 0, None);
    if browser {
        use s_browser::gateway::{CmdReply, Command};
        match crate::browser_cmd::ask(st, &Command::TabList {}, false, &AtomicBool::new(false)) {
            Some(CmdReply::Tabs { set, left_out: n }) => {
                left_out = n;
                tabs = Some(Browser {
                    space: set.space,
                    tabs: set
                        .tabs
                        .into_iter()
                        .map(|t| Tab {
                            url: t.url,
                            pinned: t.pinned,
                            group: t.group,
                        })
                        .collect(),
                    groups: set
                        .groups
                        .into_iter()
                        .map(|g| TabGroup {
                            name: g.name,
                            color: g.color,
                        })
                        .collect(),
                    active: set.active,
                    split: set.split,
                });
            }
            _ => reason = Some("ses.cap.browserClosed".to_owned()),
        }
    }
    let project_name = |id: &str| {
        st.projects
            .get(id)
            .map(|p| p.summary.name)
            .unwrap_or_default()
    };
    let (mut services, mut ai, mut notes, mut documents) = (vec![], vec![], vec![], vec![]);
    if on("developer") {
        let r = st.developer.runs(None);
        services = r
            .profiles
            .into_iter()
            .filter(|p| p.input.kind == s_developer::runs::RunKind::Service)
            .map(|p| CapItem {
                detail: project_name(&p.project_id),
                active: r
                    .live
                    .iter()
                    .any(|l| l.profile_id == p.id && l.state.live()),
                project_id: Some(p.project_id),
                ..item(p.id, p.input.name)
            })
            .collect();
    }
    if on("ai") {
        ai = st
            .orch
            .overview()
            .tasks
            .into_iter()
            .take(REFS_MAX)
            .map(|t| AiRef {
                label: t.title.chars().take(120).collect(),
                provider: sval(&t.provider),
                last_state: sval(&t.state),
                id: t.id,
                wants_continue: false,
            })
            .collect();
    }
    if on("knowledge") {
        notes = st
            .knowledge
            .notes(None, None, None)
            .unwrap_or_default()
            .into_iter()
            .take(60)
            .map(|n| CapItem {
                project_id: n.project_id,
                ..item(n.id.to_string(), n.title)
            })
            .collect();
        documents = st
            .knowledge
            .documents(&s_knowledge::model::DocQuery {
                source_id: None,
                project_id: None,
                kind: None,
                state: None,
                tag: None,
                sort: s_knowledge::model::DocSort::Recent,
                offset: 0,
                limit: 60,
            })
            .map(|p| p.docs)
            .unwrap_or_default()
            .into_iter()
            .map(|x| CapItem {
                project_id: x.project_id,
                ..item(x.id.to_string(), x.name)
            })
            .collect();
    }
    let (mut research, mut collections) = (vec![], vec![]);
    if on("research") {
        let e = &st.research.engine;
        research = e
            .list(Default::default(), 0, 60)
            .items
            .into_iter()
            .map(|s| CapItem {
                project_id: s.project_id,
                ..item(s.id, s.title)
            })
            .collect();
        collections = e
            .collections()
            .into_iter()
            .take(60)
            .map(|c| CapItem {
                project_id: c.project_id,
                ..item(c.id, c.title)
            })
            .collect();
    }
    Sources {
        windows,
        apps: st
            .workspaces
            .registry()
            .infos(None)
            .into_iter()
            .filter(|a| a.status == ws::AppStatus::Available)
            .map(|a| CapItem {
                // an AI command-line tool is never preselected anywhere
                detail: if a.ai { "ai".into() } else { String::new() },
                ..item(a.app.key(), a.label)
            })
            .collect(),
        workspaces: st
            .workspaces
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !w.archived && w.spec.is_some())
            .map(|w| CapItem {
                project_id: w.project.map(|p| p.id),
                active: w.current,
                ..item(w.id, w.name)
            })
            .collect(),
        browser: tabs,
        browser_left_out: left_out,
        browser_reason: reason,
        terminals: if on("terminal") {
            open_terminals(st)
        } else {
            vec![]
        },
        services,
        ai,
        notes,
        documents,
        research,
        collections,
        active_project: st.workspaces.current_project_id(),
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesTemplate")]
pub struct Template {
    /// i18n suffix
    pub id: String,
    pub kind: Kind,
    pub icon: Icon,
    pub color: Color,
    pub focus: Option<u32>,
    /// suggestions of the matching Workspaces room; `active` = installed here
    pub apps: Vec<CapItem>,
}

/// Starting points. Nothing is installed or preselected; an app that is not here is said to be missing.
#[tauri::command]
#[specta::specta]
pub async fn session_list_templates(window: tauri::Window) -> Result<Vec<Template>, SError> {
    work(&window, |st, _| {
        use ws::Room as R;
        let rooms = st.workspaces.templates();
        let t = |id: &str, kind, icon, color, focus, room: Option<R>| Template {
            id: id.into(),
            kind,
            icon,
            color,
            focus,
            apps: room
                .and_then(|r| rooms.iter().find(|x| x.room == r))
                .map(|x| {
                    x.apps
                        .iter()
                        .map(|a| CapItem {
                            id: ws::AppRef::Known(a.app).key(),
                            label: a.label.clone(),
                            detail: if a.app.ai() {
                                "ai".into()
                            } else {
                                String::new()
                            },
                            project_id: None,
                            active: a.installed,
                        })
                        .collect()
                })
                .unwrap_or_default(),
        };
        Ok(vec![
            t(
                "development",
                Kind::Project,
                Icon::Code,
                Color::Blue,
                None,
                Some(R::Development),
            ),
            t(
                "aiCoding",
                Kind::Project,
                Icon::Bot,
                Color::Amber,
                None,
                Some(R::Development),
            ),
            t(
                "research",
                Kind::Research,
                Icon::Book,
                Color::Green,
                Some(50),
                Some(R::Study),
            ),
            t(
                "design",
                Kind::Custom,
                Icon::Palette,
                Color::Red,
                None,
                Some(R::Creative),
            ),
            t(
                "focus",
                Kind::Focus,
                Icon::Target,
                Color::Neutral,
                Some(25),
                None,
            ),
            t(
                "general",
                Kind::General,
                Icon::Grid,
                Color::Neutral,
                None,
                Some(R::Personal),
            ),
        ])
    })
    .await
}

// ── LOW_RISK: S's own records ──

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesPick")]
pub struct Pick {
    pub window: String,
    pub key: String,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesSave")]
pub struct Save {
    pub id: Option<String>,
    /// the revision the editor opened
    pub revision: Option<u32>,
    pub template: bool,
    pub doc: Doc,
    /// open windows the user picked: their places are read now
    pub picks: Vec<Pick>,
    /// keep the part of browser addresses after `?` and `#`
    pub keep_query: bool,
    /// keep the current content as a revision first
    pub snapshot: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn session_save(window: tauri::Window, input: Save) -> Result<String, SError> {
    if let Some(i) = &input.id {
        sid(i)?;
    }
    if input.picks.len() > APPS_MAX {
        return Err(SError::invalid("errors.input.out_of_range", "picks"));
    }
    work(&window, move |st, e| save(st, e, input)).await
}

fn save(st: &AppState, e: &Arc<Sessions>, input: Save) -> Result<String, SError> {
    let mut d = input.doc;
    if let Some(p) = &d.project_id {
        crate::projects_cmd::check_id(p)?;
    }
    if let Some(b) = &mut d.browser
        && !input.keep_query
    {
        for t in &mut b.tabs {
            t.url = strip_query(&t.url);
        }
    }
    if d.browser.as_ref().is_some_and(|b| b.tabs.is_empty()) {
        d.browser = None;
    }
    if !input.picks.is_empty() {
        let picks = input
            .picks
            .iter()
            .map(|p| {
                Ok(ws::SnapPick {
                    window: p.window.clone(),
                    app: s_workspaces::launcher::parse_key(&p.key)
                        .ok_or_else(|| SError::invalid("errors.input.invalid", "picks"))?,
                })
            })
            .collect::<Result<Vec<_>, SError>>()?;
        let got = st
            .workspaces
            .capture_apps(picks)
            .map_err(crate::workspaces_cmd::map)?;
        let reg = st.workspaces.registry();
        for a in got {
            let key = a.app.key();
            let slot = a
                .slot
                .and_then(|s| serde_json::to_value(s).ok())
                .and_then(|v| serde_json::from_value::<Slot>(v).ok());
            match d.apps.iter_mut().find(|x| x.key == key) {
                Some(x) => x.slot = slot,
                None => d.apps.push(App {
                    label: reg.get(&a.app).map(|r| r.label.clone()).unwrap_or_default(),
                    key,
                    with_project: false,
                    launch: true,
                    slot,
                }),
            }
        }
    }
    // an app entry must name something in the registry's format
    if d.apps
        .iter()
        .any(|a| s_workspaces::launcher::parse_key(&a.key).is_none())
        || d.terminals.iter().any(|t| shell_request(t).is_none())
    {
        return Err(SError::invalid("ses.err.invalid", "apps"));
    }
    if input.snapshot
        && let Some(id) = &input.id
    {
        e.snapshot(id, "").map_err(map)?;
    }
    e.save(input.id.as_deref(), d, input.revision, input.template)
        .map_err(map)
}

#[tauri::command]
#[specta::specta]
pub async fn session_set_flags(
    window: tauri::Window,
    id: String,
    flags: Flags,
) -> Result<(), SError> {
    sid(&id)?;
    work(&window, move |_, e| e.flags(&id, flags).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_duplicate(
    window: tauri::Window,
    id: String,
    name: String,
    template: bool,
) -> Result<String, SError> {
    sid(&id)?;
    work(&window, move |_, e| {
        e.duplicate(&id, &name, template).map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn session_snapshot(
    window: tauri::Window,
    id: String,
    note: String,
) -> Result<u32, SError> {
    sid(&id)?;
    work(&window, move |_, e| e.snapshot(&id, &note).map_err(map)).await
}

/// Make a kept revision the current content (what was there becomes a revision first).
#[tauri::command]
#[specta::specta]
pub async fn session_revert(window: tauri::Window, id: String, number: u32) -> Result<(), SError> {
    sid(&id)?;
    work(&window, move |_, e| e.revert(&id, number).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_set_settings(window: tauri::Window, settings: Settings) -> Result<(), SError> {
    work(&window, move |_, e| e.set_settings(settings).map_err(map)).await
}

// ── restore ──

/// What a restore would do now. Starts nothing; an earlier preview loses its approval.
#[tauri::command]
#[specta::specta]
pub async fn session_prepare_restore(
    window: tauri::Window,
    point: Point,
    exclude: Vec<String>,
    resume: Option<String>,
) -> Result<Plan, SError> {
    sid(&point.id)?;
    if let Some(r) = &resume {
        rid(r)?;
    }
    if exclude.len() > 200 {
        return Err(SError::invalid("errors.input.out_of_range", "exclude"));
    }
    for k in &exclude {
        key_ok(k)?;
    }
    work(&window, move |_, e| {
        e.plan(&point, &exclude, resume.as_deref()).map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn session_drop_restore(window: tauri::Window) -> Result<(), SError> {
    work(&window, |_, e| {
        e.drop_plan();
        Ok(())
    })
    .await
}

/// Runs the plan the user approved (single-use token + digest of what was shown).
#[tauri::command]
#[specta::specta]
pub async fn session_restore(window: tauri::Window, approval: Approval) -> Result<Run, SError> {
    if approval.choices.len() > APPS_MAX || approval.ai.len() > APPS_MAX {
        return Err(SError::invalid("errors.input.out_of_range", "approval"));
    }
    work(&window, move |_, e| e.execute(&approval).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_cancel_restore(window: tauri::Window) -> Result<bool, SError> {
    work(&window, |_, e| Ok(e.cancel())).await
}

/// Exactly what a waiting step (a service, an AI terminal) would start.
#[tauri::command]
#[specta::specta]
pub async fn session_prepare_step(
    window: tauri::Window,
    run: String,
    key: String,
) -> Result<StepPlan, SError> {
    rid(&run)?;
    key_ok(&key)?;
    work(&window, move |_, e| e.step_plan(&run, &key).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_run_step(window: tauri::Window, token: String) -> Result<Run, SError> {
    work(&window, move |_, e| e.step_approve(&token).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_skip_step(
    window: tauri::Window,
    run: String,
    key: String,
) -> Result<Run, SError> {
    rid(&run)?;
    key_ok(&key)?;
    work(&window, move |_, e| e.step_skip(&run, &key).map_err(map)).await
}

/// An interrupted restore becomes history. Nothing runs.
#[tauri::command]
#[specta::specta]
pub async fn session_dismiss_run(window: tauri::Window, run: String) -> Result<(), SError> {
    rid(&run)?;
    work(&window, move |_, e| e.dismiss(&run).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn session_plan_delete(window: tauri::Window, id: String) -> Result<String, SError> {
    sid(&id)?;
    work(&window, move |_, e| e.plan_delete(&id).map_err(map)).await
}

/// Removes S's own session record and its revisions. Projects, files, tabs and apps stay as they are.
#[tauri::command]
#[specta::specta]
pub async fn session_execute_delete(window: tauri::Window, token: String) -> Result<(), SError> {
    work(&window, move |_, e| e.delete(&token).map_err(map)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_are_closed_types() {
        assert!(sid("se0123456789abcdef").is_ok());
        for bad in [
            "",
            "se",
            "rs0123456789abcdef",
            "../se23456789abcdef",
            "se0123456789ABCDEF",
        ] {
            assert!(sid(bad).is_err(), "{bad}");
        }
        // an approval carries a token, a digest and ticks; never steps, programs or commands
        assert!(
            serde_json::from_str::<Approval>(r#"{"token":"x","digest":"y","choices":[],"ai":[]}"#)
                .is_ok()
        );
        for bad in [
            r#"{"token":"x","digest":"y","choices":[],"ai":[],"steps":[]}"#,
            r#"{"token":"x","digest":"y","choices":[{"key":"a","window":"w","exe":"c"}],"ai":[]}"#,
            r#"{"token":"x","digest":"y","choices":[],"ai":[],"services":["rp1"]}"#,
        ] {
            assert!(serde_json::from_str::<Approval>(bad).is_err(), "{bad}");
        }
        assert!(
            serde_json::from_str::<Pick>(r#"{"window":"w","key":"k:vsCode","hwnd":1}"#).is_err()
        );
    }

    #[test]
    fn a_session_names_shells_only_by_kind() {
        let t = |s: &str| Terminal {
            name: "x".into(),
            shell: s.into(),
            project_id: None,
            distro: None,
            venv: None,
        };
        assert!(shell_request(&t("powerShell")).is_some());
        for bad in ["githubLogin", "cmd /c calc", "bash -c id", r"C:\x.exe", ""] {
            assert!(shell_request(&t(bad)).is_none(), "{bad}");
        }
        assert!(ai_shell("claudeCli") && ai_shell("codexCli") && !ai_shell("cmd"));
    }

    #[test]
    fn slots_have_the_shape_workspaces_stores() {
        let s = Slot {
            monitor: Monitor {
                key: "m".into(),
                index: 1,
                primary: false,
            },
            rect: Rect {
                x: 0.1,
                y: 0.0,
                w: 0.5,
                h: 1.0,
            },
            maximized: true,
        };
        let w: ws::Slot = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        let back: Slot = serde_json::from_value(serde_json::to_value(&w).unwrap()).unwrap();
        assert_eq!(s, back);
    }
}
