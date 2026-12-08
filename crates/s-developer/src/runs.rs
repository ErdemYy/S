//! Run profiles and their execution.
//!
//! A profile names one of S's known tools, an argument *list*, a folder inside its project and a few variables. It can
//! run only while its approval matches: the approval is a fingerprint of the resolved program file, the arguments, the
//! folder, the variables and, for npm / pnpm, the `scripts` of the manifest that will be used. Anything different
//! needs the user's approval again. Output stays in memory (bounded); results without output are stored.
use crate::env::read;
use crate::results::{Counts, Parser, counts, plain};
use crate::shells::venv_env;
use crate::tools::{DevTool, Finder};
use crate::{line, lock, now_ms, refuse, sha};
use s_core::SError;
use s_security::console;
use s_security::scope::ScopedPath;
use s_terminal::spawn::{Child, Spec, on_pipe};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{BTreeMap, VecDeque};
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const PROFILES_MAX: usize = 200;
pub const RESULTS_MAX: usize = 100;
const RUNNING_MAX: usize = 4;
const QUEUE_MAX: usize = 10;
const OUT_MAX: usize = 1024 * 1024;
/// kept after a run ended, for the last few runs
const OUT_KEEP: usize = 256 * 1024;
const OUT_RUNS: usize = 10;
pub const GRACE: Duration = Duration::from_secs(5);

/// Tools a profile may use. There is no shell among them.
pub const RUNNABLE: [DevTool; 13] = [
    DevTool::Cargo,
    DevTool::Node,
    DevTool::Npm,
    DevTool::Pnpm,
    DevTool::Python,
    DevTool::Uv,
    DevTool::Dotnet,
    DevTool::Go,
    DevTool::Cmake,
    DevTool::Java,
    DevTool::Compose,
    DevTool::Graphify,
    DevTool::ArduinoCli,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevRunKind")]
pub enum RunKind {
    /// runs until it is stopped
    Service,
    Test,
    Build,
    Task,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevEnvVar")]
pub struct EnvVar {
    pub name: String,
    pub value: String,
}

/// What the user edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevProfileInput")]
pub struct ProfileInput {
    pub name: String,
    pub kind: RunKind,
    pub tool: DevTool,
    /// Python only: use the interpreter of this environment folder of the project
    pub venv: Option<String>,
    pub args: Vec<String>,
    /// relative to the project, "" = the project folder
    pub dir: String,
    pub env: Vec<EnvVar>,
    pub ports: Vec<u16>,
    pub parser: Parser,
    /// 0 = no limit (services only)
    pub timeout_secs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevProfile")]
pub struct Profile {
    pub id: String,
    pub project_id: String,
    #[serde(flatten)]
    pub input: ProfileInput,
    /// fingerprint the user approved
    pub approved: Option<String>,
    pub approved_at: Option<f64>,
    pub created_at: f64,
}

fn rel_dir(d: &str) -> bool {
    d.is_empty()
        || d.len() <= 300
            && !d.contains(['\\', ':'])
            && !d.chars().any(char::is_control)
            && d.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
}

/// Variable names that usually hold secrets: S stores profiles in its database, so it refuses them.
fn secret_name(n: &str) -> bool {
    let n = n.to_ascii_uppercase();
    [
        "SECRET",
        "TOKEN",
        "PASSWORD",
        "PASSWD",
        "CREDENTIAL",
        "PRIVATE",
        "API_KEY",
        "APIKEY",
        "ACCESS_KEY",
    ]
    .iter()
    .any(|w| n.contains(w))
}

pub fn validate(p: &ProfileInput) -> Result<(), SError> {
    let bad = |f: &str| Err(SError::invalid("errors.input.invalid", f));
    if p.name.trim().is_empty()
        || p.name.chars().count() > 80
        || p.name.chars().any(char::is_control)
    {
        return bad("name");
    }
    if !RUNNABLE.contains(&p.tool) {
        return bad("tool");
    }
    if p.args.len() > 60
        || p.args
            .iter()
            .any(|a| a.len() > 2000 || a.chars().any(char::is_control))
    {
        return bad("args");
    }
    if !rel_dir(&p.dir) {
        return bad("dir");
    }
    if p.venv
        .as_deref()
        .is_some_and(|v| v.is_empty() || !rel_dir(v) || p.tool != DevTool::Python)
    {
        return bad("venv");
    }
    if p.env.len() > 30 || p.ports.len() > 10 || p.ports.contains(&0) {
        return bad(if p.env.len() > 30 { "env" } else { "ports" });
    }
    for e in &p.env {
        let name_ok = (1..=80).contains(&e.name.len())
            && e.name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && !e.name.starts_with(|c: char| c.is_ascii_digit());
        if !name_ok || e.value.len() > 2000 || e.value.chars().any(char::is_control) {
            return bad("env");
        }
        if secret_name(&e.name) {
            return Err(SError::invalid("dev.err.secretEnv", "env"));
        }
        // the search path decides which programs run; a virtual environment is the supported way to change it
        if ["PATH", "PATHEXT", "COMSPEC", "SYSTEMROOT"]
            .iter()
            .any(|r| e.name.eq_ignore_ascii_case(r))
        {
            return Err(SError::invalid("dev.err.reservedEnv", "env"));
        }
    }
    if p.timeout_secs > 6 * 3600 || (p.timeout_secs == 0 && p.kind != RunKind::Service) {
        return bad("timeoutSecs");
    }
    if p.tool == DevTool::Compose {
        compose_args(&p.args)?;
    }
    Ok(())
}

/// Compose can do far more than start services. Only these forms are accepted; `up` never builds or pulls.
fn compose_args(a: &[String]) -> Result<Vec<String>, SError> {
    let err = || SError::invalid("dev.err.compose", "args");
    let (cmd, rest) = a.split_first().ok_or_else(err)?;
    if !["up", "start", "stop", "restart", "ps"].contains(&cmd.as_str()) {
        return Err(err());
    }
    let service = |s: &String| {
        s.starts_with(|c: char| c.is_ascii_alphanumeric())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    let mut out = vec![cmd.clone()];
    if cmd == "up" {
        out.extend(["--no-build", "--pull", "never"].map(String::from));
    }
    for r in rest {
        match r.as_str() {
            "-d" | "--detach" if cmd == "up" => out.push("--detach".into()),
            "--no-build" if cmd == "up" => {}
            _ if service(r) => out.push(r.clone()),
            _ => return Err(err()),
        }
    }
    Ok(out)
}

/// A profile resolved against the computer and the project as they are now.
pub struct Resolved {
    pub spec: Spec,
    pub fingerprint: String,
    /// the manifest script this starts, as written
    pub script: Option<String>,
    pub warnings: Vec<String>,
}

pub fn resolve(p: &ProfileInput, project: &ScopedPath, f: &Finder) -> Result<Resolved, SError> {
    validate(p)?;
    let root = project.as_path();
    let inside = |rel: &str| {
        ScopedPath::new(&root.join(rel.replace('/', "\\")), &[root.to_path_buf()])
            .map(ScopedPath::into_path)
            .ok()
            .filter(|d| d.is_dir())
            .ok_or_else(|| refuse("dev.err.folder"))
    };
    let cwd = if p.dir.is_empty() {
        root.to_path_buf()
    } else {
        inside(&p.dir)?
    };
    let mut env: Vec<(String, Option<String>)> = [
        // a run never installs a toolchain or package manager on its own
        ("RUSTUP_AUTO_INSTALL", "0"),
        ("npm_config_manage_package_manager_versions", "false"),
        ("npm_config_update_notifier", "false"),
        ("COREPACK_ENABLE_AUTO_PIN", "0"),
        ("NO_COLOR", "1"),
        ("PYTHONUNBUFFERED", "1"),
        ("PYTHONIOENCODING", "utf-8"),
        ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
        ("DOTNET_CLI_UI_LANGUAGE", "en"),
    ]
    .map(|(k, v)| (k.to_owned(), Some(v.to_owned())))
    .to_vec();
    let missing = || refuse("dev.err.toolMissing").with("tool", crate::tools::name(p.tool));
    let mut pre: Vec<std::ffi::OsString> = vec![];
    let mut args = p.args.clone();
    let exe = match (p.tool, &p.venv) {
        (DevTool::Npm, _) => {
            let (node, js) = f.script_cli().ok_or_else(missing)?;
            pre.push(js.into());
            node
        }
        (DevTool::Compose, _) => {
            args = compose_args(&args)?;
            f.find(DevTool::Compose).ok_or_else(missing)?;
            pre.push("compose".into());
            f.find(DevTool::Docker).ok_or_else(missing)?
        }
        (DevTool::Python, Some(v)) => {
            let d = inside(v)?;
            if !d.join("pyvenv.cfg").is_file() {
                return Err(refuse("dev.err.venv"));
            }
            env.extend(venv_env(&d));
            d.join(r"Scripts\python.exe")
        }
        (t, _) => f.find(t).ok_or_else(missing)?,
    };
    let meta = std::fs::metadata(&exe).map_err(|_| missing())?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis());
    let (script, scripts) = node_script(p, &cwd);
    env.extend(
        p.env
            .iter()
            .map(|e| (e.name.clone(), Some(e.value.clone()))),
    );
    let mut warnings = vec!["dev.runw.projectCode".to_owned()];
    if installs(p) {
        warnings.push("dev.runw.installs".into());
    }
    if p.tool == DevTool::Compose {
        warnings.push("dev.runw.compose".into());
    }
    if p.venv.is_some() {
        warnings.push("dev.runw.venv".into());
    }
    let args: Vec<std::ffi::OsString> = pre
        .into_iter()
        .chain(args.into_iter().map(Into::into))
        .collect();
    let fp = serde_json::to_vec(&(
        exe.to_string_lossy(),
        meta.len(),
        mtime as u64,
        args.iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>(),
        cwd.to_string_lossy(),
        &p.env,
        p.kind,
        p.timeout_secs,
    ))
    .map_err(|_| SError::internal("errors.internal"))?;
    Ok(Resolved {
        fingerprint: sha(&[&fp, scripts.as_bytes()]),
        spec: Spec {
            exe,
            args,
            cwd,
            env,
        },
        script,
        warnings,
    })
}

/// (the script that will run, every script of that manifest: pre/post hooks and nested calls use them too)
fn node_script(p: &ProfileInput, cwd: &Path) -> (Option<String>, String) {
    if !matches!(p.tool, DevTool::Npm | DevTool::Pnpm) {
        return (None, String::new());
    }
    let v = read(&cwd.join("package.json"), 1024 * 1024)
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .unwrap_or_default();
    let scripts = &v["scripts"];
    let mut words = p.args.iter().filter(|a| !a.starts_with('-'));
    let name = match words.next().map(String::as_str) {
        Some("run" | "run-script") => words.next().map(String::as_str),
        x => x,
    };
    let text = name.and_then(|n| scripts[n].as_str()).map(|s| line(s, 500));
    (text, scripts.to_string())
}

fn installs(p: &ProfileInput) -> bool {
    const W: [&str; 12] = [
        "install", "i", "ci", "add", "remove", "update", "upgrade", "sync", "pip", "restore",
        "get", "dlx",
    ];
    p.args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .take(2)
        .any(|a| W.contains(&a.as_str()))
}

// ── execution ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevRunState")]
pub enum RunState {
    Queued,
    Running,
    /// Ctrl+C was sent
    Stopping,
    /// tests: a summary was read and nothing failed · builds and tasks: exit code 0
    Passed,
    Failed,
    /// a test program ended with 0 but gave no summary S can read
    Finished,
    Cancelled,
    TimedOut,
    /// S ended while it ran
    Interrupted,
}
impl RunState {
    pub fn live(self) -> bool {
        matches!(
            self,
            RunState::Queued | RunState::Running | RunState::Stopping
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevOrigin")]
pub enum Origin {
    User,
    Assistant,
    Automation,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevRunInfo")]
pub struct RunInfo {
    pub id: String,
    pub profile_id: String,
    pub project_id: String,
    pub name: String,
    pub kind: RunKind,
    pub origin: Origin,
    pub state: RunState,
    pub exit_code: Option<i32>,
    pub counts: Option<Counts>,
    /// repository state when it started; `None` = not a repository S reads
    pub commit: Option<String>,
    pub dirty: Option<bool>,
    pub ports: Vec<u16>,
    pub queued_at: f64,
    pub started_at: Option<f64>,
    pub ended_at: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevRunOutput")]
pub struct RunOutput {
    pub text: String,
    /// the beginning is no longer kept
    pub cut: bool,
    /// output of this run is not in memory (S was restarted, or many runs followed)
    pub gone: bool,
}

pub struct Job {
    pub info: RunInfo,
    pub spec: Spec,
    pub parser: Parser,
    pub timeout: Option<Duration>,
}

#[derive(Default)]
struct Buf {
    b: VecDeque<u8>,
    cut: bool,
}
impl Buf {
    fn push(&mut self, d: &[u8], max: usize) {
        self.b.extend(d);
        if self.b.len() > max {
            let n = self.b.len() - max;
            self.b.drain(..n);
            self.cut = true;
        }
    }
    fn text(&self) -> String {
        let v: Vec<u8> = self.b.iter().copied().collect();
        let from = if self.cut {
            v.iter().position(|c| *c == b'\n').map_or(0, |i| i + 1)
        } else {
            0
        };
        plain(&String::from_utf8_lossy(&v[from..]))
    }
}

struct Live {
    info: RunInfo,
    child: Option<Arc<Child>>,
    out: Arc<Mutex<Buf>>,
    stop: bool,
}

#[derive(Default)]
struct State {
    queue: VecDeque<Job>,
    live: BTreeMap<String, Live>,
    /// output of ended runs, oldest first
    old: VecDeque<(String, Arc<Mutex<Buf>>)>,
    closed: bool,
}

pub type OnEnd = Arc<dyn Fn(&RunInfo) + Send + Sync>;

#[derive(Clone)]
pub struct Runs {
    st: Arc<(Mutex<State>, Condvar)>,
    /// called for every state change; an ended run is stored by the engine
    on_change: OnEnd,
}

impl Runs {
    pub fn new(on_change: OnEnd) -> Self {
        Self {
            st: Arc::default(),
            on_change,
        }
    }
    pub fn live(&self) -> Vec<RunInfo> {
        lock(&self.st.0)
            .live
            .values()
            .map(|l| l.info.clone())
            .collect()
    }
    /// Process trees of running runs.
    pub fn owned(&self) -> Vec<crate::ports::Owned> {
        lock(&self.st.0)
            .live
            .values()
            .filter_map(|l| {
                Some(crate::ports::Owned {
                    pids: l.child.as_ref()?.job.pids(),
                    run_id: Some(l.info.id.clone()),
                    terminal_id: None,
                    project_id: Some(l.info.project_id.clone()),
                })
            })
            .collect()
    }

    pub fn start(&self, mut job: Job) -> Result<RunInfo, SError> {
        let mut s = lock(&self.st.0);
        if s.closed || s.queue.len() >= QUEUE_MAX {
            return Err(refuse("dev.err.queueFull"));
        }
        // one instance of a profile at a time
        if s.live
            .values()
            .any(|l| l.info.profile_id == job.info.profile_id)
        {
            return Err(refuse("dev.err.alreadyRunning"));
        }
        job.info.state = RunState::Queued;
        let info = job.info.clone();
        s.live.insert(
            info.id.clone(),
            Live {
                info: info.clone(),
                child: None,
                out: Arc::default(),
                stop: false,
            },
        );
        s.queue.push_back(job);
        drop(s);
        (self.on_change)(&info);
        self.pump();
        Ok(info)
    }

    fn pump(&self) {
        loop {
            let mut s = lock(&self.st.0);
            let running = s
                .live
                .values()
                .filter(|l| l.info.state != RunState::Queued)
                .count();
            if s.closed || running >= RUNNING_MAX {
                return;
            }
            let Some(job) = s.queue.pop_front() else {
                return;
            };
            if let Some(l) = s.live.get_mut(&job.info.id) {
                l.info.state = RunState::Running;
                l.info.started_at = Some(now_ms());
            }
            drop(s);
            let (me, id) = (self.clone(), job.info.id.clone());
            let t = std::thread::Builder::new()
                .name("s-dev-run".into())
                .spawn(move || me.run(job));
            if t.is_err() {
                self.finish(&id, RunState::Failed, None, None);
            }
        }
    }

    fn run(&self, job: Job) {
        let id = job.info.id.clone();
        let Ok((child, mut out)) = on_pipe(&job.spec) else {
            self.finish(&id, RunState::Failed, None, None);
            return;
        };
        let child = Arc::new(child);
        let (buf, info, stop) = {
            let mut s = lock(&self.st.0);
            let Some(l) = s.live.get_mut(&id) else { return };
            l.child = Some(child.clone());
            (l.out.clone(), l.info.clone(), l.stop)
        };
        if stop {
            // asked to stop while it was being started
            console::ctrl_c(child.pid);
        }
        (self.on_change)(&info);
        let b2 = buf.clone();
        let reader = std::thread::Builder::new()
            .name("s-dev-out".into())
            .spawn(move || {
                let mut b = [0u8; 16 * 1024];
                while let Ok(n) = out.read(&mut b) {
                    if n == 0 {
                        break;
                    }
                    lock(&b2).push(&b[..n], OUT_MAX);
                }
            });
        let t0 = Instant::now();
        let mut late: Option<Instant> = None;
        let code = loop {
            if let Some(c) = child.wait(250) {
                break Some(c);
            }
            match (late, job.timeout) {
                // the limit was part of the approved plan
                (None, Some(t)) if t0.elapsed() > t => {
                    console::ctrl_c(child.pid);
                    late = Some(Instant::now());
                }
                (Some(l), _) if l.elapsed() > GRACE => child.job.terminate(),
                _ => {}
            }
        };
        // whatever the program left behind belongs to this run
        child.job.terminate();
        if let Ok(r) = reader {
            let _ = r.join();
        }
        let (text, cut) = {
            let b = lock(&buf);
            (b.text(), b.cut)
        };
        // some summaries are added up over the whole output; with a missing beginning the sum would be wrong
        let sums = matches!(
            job.parser,
            Parser::CargoTest | Parser::GoTest | Parser::DotnetTest
        );
        let c = if cut && sums {
            None
        } else {
            counts(job.parser, &text)
        };
        let stop = lock(&self.st.0).live.get(&id).is_some_and(|l| l.stop);
        let state = if late.is_some() {
            RunState::TimedOut
        } else if stop {
            RunState::Cancelled
        } else {
            verdict(job.info.kind, code, c)
        };
        self.finish(&id, state, code, c);
    }

    fn finish(&self, id: &str, state: RunState, code: Option<i32>, c: Option<Counts>) {
        let mut s = lock(&self.st.0);
        let Some(mut l) = s.live.remove(id) else {
            return;
        };
        l.info.state = state;
        l.info.exit_code = code;
        l.info.counts = c;
        l.info.ended_at = Some(now_ms());
        lock(&l.out).push(&[], OUT_KEEP);
        s.old.push_back((id.to_owned(), l.out));
        while s.old.len() > OUT_RUNS {
            s.old.pop_front();
        }
        drop(s);
        self.st.1.notify_all();
        (self.on_change)(&l.info);
        self.pump();
    }

    pub fn output(&self, id: &str) -> RunOutput {
        let s = lock(&self.st.0);
        let b = s
            .live
            .get(id)
            .map(|l| l.out.clone())
            .or_else(|| s.old.iter().find(|o| o.0 == id).map(|o| o.1.clone()));
        drop(s);
        match b {
            Some(b) => {
                let b = lock(&b);
                let t = b.text();
                let skip = t.chars().count().saturating_sub(OUT_KEEP);
                RunOutput {
                    cut: b.cut || skip > 0,
                    text: t.chars().skip(skip).collect(),
                    gone: false,
                }
            }
            None => RunOutput {
                text: String::new(),
                cut: false,
                gone: true,
            },
        }
    }

    /// Ask a run to end (Ctrl+C) and wait a few seconds. `false`: it is still running; ending it by force is a
    /// separate, confirmed step.
    pub fn stop(&self, id: &str) -> Result<bool, SError> {
        let mut s = lock(&self.st.0);
        let l = s
            .live
            .get_mut(id)
            .ok_or_else(|| refuse("dev.err.notRunning"))?;
        l.stop = true;
        let Some(child) = l.child.clone() else {
            let queued = l.info.state == RunState::Queued;
            s.queue.retain(|j| j.info.id != id);
            drop(s);
            if queued {
                self.finish(id, RunState::Cancelled, None, None);
            }
            return Ok(queued);
        };
        l.info.state = RunState::Stopping;
        drop(s);
        console::ctrl_c(child.pid);
        Ok(self.ended(id, GRACE))
    }
    fn ended(&self, id: &str, within: Duration) -> bool {
        let g = lock(&self.st.0);
        let r = self
            .st
            .1
            .wait_timeout_while(g, within, |s| s.live.contains_key(id));
        !r.unwrap_or_else(|e| e.into_inner()).1.timed_out()
    }
    /// The confirmed way: ends exactly the tree S started for this run.
    pub fn kill(&self, id: &str) -> Result<(), SError> {
        let child = lock(&self.st.0).live.get(id).and_then(|l| l.child.clone());
        if let Some(c) = child {
            c.job.terminate();
            self.ended(id, GRACE);
        }
        Ok(())
    }

    /// S is quitting.
    pub fn shutdown(&self) {
        let (kids, queued) = {
            let mut s = lock(&self.st.0);
            s.closed = true;
            s.live.values_mut().for_each(|l| l.stop = true);
            let q: Vec<String> = s.queue.drain(..).map(|j| j.info.id).collect();
            (
                s.live
                    .values()
                    .filter_map(|l| l.child.clone())
                    .collect::<Vec<_>>(),
                q,
            )
        };
        for id in queued {
            self.finish(&id, RunState::Cancelled, None, None);
        }
        kids.iter().for_each(|c| {
            console::ctrl_c(c.pid);
        });
        let wait = |d| {
            let g = lock(&self.st.0);
            let _ = self.st.1.wait_timeout_while(g, d, |s| !s.live.is_empty());
        };
        wait(Duration::from_secs(3));
        kids.iter().for_each(|c| c.job.terminate());
        wait(Duration::from_secs(1));
    }
}

fn verdict(k: RunKind, code: Option<i32>, c: Option<Counts>) -> RunState {
    match (code, k, c) {
        (Some(0), RunKind::Test, Some(c)) if c.failed > 0 => RunState::Failed,
        (Some(0), RunKind::Test, Some(c)) if c.passed > 0 => RunState::Passed,
        // a compiler or bundler reports its result with the exit code; for anything else it only says "ended normally"
        (Some(0), RunKind::Build, _) => RunState::Passed,
        (Some(0), _, _) => RunState::Finished,
        _ => RunState::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn input(tool: DevTool, args: &[&str]) -> ProfileInput {
        ProfileInput {
            name: "t".into(),
            kind: RunKind::Task,
            tool,
            venv: None,
            args: args.iter().map(|s| s.to_string()).collect(),
            dir: String::new(),
            env: vec![],
            ports: vec![],
            parser: Parser::None,
            timeout_secs: 60,
        }
    }

    #[test]
    fn profiles_are_checked() {
        assert!(validate(&input(DevTool::Cargo, &["test"])).is_ok());
        for t in [
            DevTool::PowerShell,
            DevTool::Wsl,
            DevTool::Git,
            DevTool::Docker,
            DevTool::Claude,
        ] {
            assert!(validate(&input(t, &[])).is_err(), "{t:?} is not runnable");
        }
        let with = |f: &dyn Fn(&mut ProfileInput)| {
            let mut p = input(DevTool::Cargo, &["test"]);
            f(&mut p);
            validate(&p).is_err()
        };
        assert!(with(&|p| p.dir = "../x".into()));
        assert!(with(&|p| p.dir = "C:/x".into()));
        assert!(with(&|p| p.args = vec!["a\nb".into()]));
        assert!(with(&|p| p.timeout_secs = 0));
        assert!(with(&|p| p.ports = vec![0]));
        assert!(with(&|p| p.venv = Some(".venv".into())), "only Python");
        for n in ["GITHUB_TOKEN", "db_password", "PATH", "1X", "A=B", ""] {
            let e = EnvVar {
                name: n.into(),
                value: "x".into(),
            };
            assert!(with(&|p| p.env = vec![e.clone()]), "{n}");
        }
        for bad in [
            &["down", "-v"][..],
            &["up", "--build"],
            &["up", "--pull", "always"],
            &["run", "x"],
            &["exec", "x"],
            &["-f", "../x.yml", "up"],
            &["start", "--x"],
            &[],
        ] {
            assert!(validate(&input(DevTool::Compose, bad)).is_err(), "{bad:?}");
        }
        let up = compose_args(&["up".into(), "-d".into(), "web".into()]).unwrap();
        assert_eq!(
            up,
            ["up", "--no-build", "--pull", "never", "--detach", "web"]
        );
    }

    #[test]
    fn exit_code_zero_is_not_a_test_result() {
        let c = |passed, failed| {
            Some(Counts {
                passed,
                failed,
                skipped: 0,
            })
        };
        assert_eq!(verdict(RunKind::Test, Some(0), None), RunState::Finished);
        assert_eq!(verdict(RunKind::Test, Some(0), c(0, 0)), RunState::Finished);
        assert_eq!(verdict(RunKind::Test, Some(0), c(3, 0)), RunState::Passed);
        assert_eq!(verdict(RunKind::Test, Some(0), c(3, 1)), RunState::Failed);
        assert_eq!(verdict(RunKind::Test, Some(1), c(3, 0)), RunState::Failed);
        assert_eq!(verdict(RunKind::Build, Some(0), None), RunState::Passed);
        assert_eq!(verdict(RunKind::Service, Some(0), None), RunState::Finished);
        assert_eq!(verdict(RunKind::Task, Some(0), None), RunState::Finished);
        assert_eq!(verdict(RunKind::Build, None, None), RunState::Failed);
    }

    #[test]
    fn changed_scripts_need_a_new_approval() {
        let f = Finder::new(&[]);
        if f.script_cli().is_none() {
            return; // Node.js is not installed here
        }
        let d = std::env::temp_dir().join(format!("s-test-dev-fp-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let w = |s: &str| std::fs::write(d.join("package.json"), s).unwrap();
        let sp = ScopedPath::root(&d).unwrap();
        w(r#"{"scripts":{"dev":"vite","pretest":"x","test":"node a.js"}}"#);
        let mut p = input(DevTool::Npm, &["run", "test"]);
        let a = resolve(&p, &sp, &f).unwrap();
        assert_eq!(a.script.as_deref(), Some("node a.js"));
        assert_eq!(a.fingerprint, resolve(&p, &sp, &f).unwrap().fingerprint);
        w(r#"{"scripts":{"dev":"vite","pretest":"evil","test":"node a.js"}}"#);
        assert_ne!(
            a.fingerprint,
            resolve(&p, &sp, &f).unwrap().fingerprint,
            "a pre-script changed"
        );
        w(r#"{"scripts":{"dev":"vite","pretest":"x","test":"node a.js"}}"#);
        p.args.push("--watch".into());
        assert_ne!(a.fingerprint, resolve(&p, &sp, &f).unwrap().fingerprint);
        assert!(a.spec.exe.ends_with("node.exe"), "never a .cmd wrapper");
        p.dir = "missing".into();
        assert!(resolve(&p, &sp, &f).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
