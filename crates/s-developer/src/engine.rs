//! The Developer Hub engine: ties the parts to registered projects, keeps profiles and results, and holds approvals.
use crate::docker::{ContainerId, Docker, DockerAction};
use crate::env::{Dependency, ProjectEnv};
use crate::gitc::{GitChange, GitPlan, Pending, Repo};
use crate::github::RepoName;
use crate::ports::{LocalPort, Owned, PortCheck};
use crate::results::Parser;
use crate::runs::{
    Job, Origin, PROFILES_MAX, Profile, ProfileInput, RESULTS_MAX, Resolved, RunInfo, RunKind,
    RunOutput, RunState, Runs, resolve, validate,
};
use crate::shells::{ShellOption, ShellRequest};
use crate::tools::{DevTool, Finder, ToolRow};
use crate::{lock, now_ms, refuse};
use s_core::{ErrorCode, SError};
use s_persistence::Db;
use s_projects::engine::{Engine as Projects, TaskRepo};
use s_security::audit::Audit;
use s_security::confirm::{Confirmations, random_hex};
use s_security::scope::{ScopedPath, canonical};
use s_terminal::spawn::Spec;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const META: &str = "developer.v1";
const TTL: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Doc {
    profiles: Vec<Profile>,
    /// newest first
    results: Vec<RunInfo>,
    prefs: DevPrefs,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default, rename_all = "camelCase")]
pub struct DevPrefs {
    /// the user allowed S to ask github.com through `gh`
    pub github: bool,
    /// the Island may say that a test, a build or a service ended (name only)
    pub notify: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevRunPlan")]
pub struct RunPlan {
    pub token: String,
    /// this exact start was approved before; the screen may continue without asking again
    pub approved: bool,
    pub name: String,
    pub project: String,
    pub program: String,
    pub args: Vec<String>,
    pub folder: String,
    pub env: Vec<String>,
    /// text of the manifest script this starts
    pub script: Option<String>,
    pub timeout_secs: u32,
    pub warnings: Vec<String>,
    /// expected ports something else already listens on
    pub busy_ports: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevStopResult")]
pub struct StopResult {
    pub ended: bool,
    /// present when the program ignored the request: confirms ending it by force, once
    pub force_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockerPlan {
    pub token: String,
    pub action: DockerAction,
    pub name: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevRunList")]
pub struct RunList {
    pub profiles: Vec<Profile>,
    /// running and queued
    pub live: Vec<RunInfo>,
    /// ended, newest first
    pub results: Vec<RunInfo>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GithubState {
    pub installed: bool,
    pub allowed: bool,
    /// owner/name from the project's remotes, when one is on github.com
    pub repository: Option<String>,
}

enum Plan {
    Run {
        profile: String,
        fingerprint: String,
    },
    Git(Pending),
    Docker {
        id: ContainerId,
        name: String,
        state: String,
        action: DockerAction,
    },
    Kill(String),
}

pub struct Developer {
    db: Option<Arc<Db>>,
    projects: Arc<Projects>,
    audit: Audit,
    doc: Arc<Mutex<Option<Doc>>>,
    plans: Confirmations<Plan>,
    runs: Runs,
    docker: Docker,
    tools: Mutex<Option<Vec<ToolRow>>>,
}

fn load(db: &Option<Arc<Db>>) -> Doc {
    let mut d: Doc = db
        .as_ref()
        .and_then(|d| d.meta_get(META).ok().flatten())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    // stored while running and never finished: S ended first
    for r in d.results.iter_mut().filter(|r| r.state.live()) {
        r.state = RunState::Interrupted;
    }
    d
}

fn edit<R>(
    db: &Option<Arc<Db>>,
    doc: &Mutex<Option<Doc>>,
    f: impl FnOnce(&mut Doc) -> R,
) -> Result<R, SError> {
    let mut g = lock(doc);
    let old = g.get_or_insert_with(|| load(db)).clone();
    let mut new = old;
    let r = f(&mut new);
    if let Some(db) = db {
        let js = serde_json::to_string(&new).map_err(|_| SError::internal("errors.internal"))?;
        db.meta_set(META, &js)
            .map_err(|_| SError::internal("errors.db"))?;
    }
    *g = Some(new);
    Ok(r)
}

impl Developer {
    /// `docker_pipe`: synthetic engine, test mode only. `on_run`: told about every change of a run.
    pub fn new(
        db: Option<Arc<Db>>,
        projects: Arc<Projects>,
        audit: Audit,
        docker_pipe: Option<String>,
        on_run: crate::runs::OnEnd,
    ) -> Self {
        let doc: Arc<Mutex<Option<Doc>>> = Arc::default();
        let (db2, doc2) = (db.clone(), doc.clone());
        let runs = Runs::new(Arc::new(move |r: &RunInfo| {
            // the row is written when it starts (so an unexpected end of S is visible later) and when it ends
            let _ = edit(&db2, &doc2, |d| {
                d.results.retain(|x| x.id != r.id);
                d.results.insert(0, r.clone());
                d.results.truncate(RESULTS_MAX);
            });
            on_run(r);
        }));
        Self {
            db,
            projects,
            audit,
            doc,
            plans: Confirmations::new(TTL),
            runs,
            docker: Docker::new(docker_pipe),
            tools: Mutex::new(None),
        }
    }
    fn view<R>(&self, f: impl FnOnce(&Doc) -> R) -> R {
        f(lock(&self.doc).get_or_insert_with(|| load(&self.db)))
    }
    fn edit<R>(&self, f: impl FnOnce(&mut Doc) -> R) -> Result<R, SError> {
        edit(&self.db, &self.doc, f)
    }

    // ── projects and tools ──

    /// The project folder, validated now: a removed or moved root ends access immediately.
    fn repo(&self, id: &str) -> Result<TaskRepo, SError> {
        self.projects
            .task_repo(id)
            .map_err(|_| SError::new(ErrorCode::NotFound, "dev.err.project"))
    }
    fn project_dirs(&self) -> Vec<(String, PathBuf)> {
        self.projects
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|p| Some((p.id, canonical(std::path::Path::new(&p.path)).ok()?)))
            .collect()
    }
    fn finder(&self) -> Finder {
        Finder::new(
            &self
                .project_dirs()
                .into_iter()
                .map(|p| p.1)
                .collect::<Vec<_>>(),
        )
    }
    /// `refresh`: run the version checks. Otherwise the last result, or a files-only list.
    pub fn tools(&self, refresh: bool) -> Vec<ToolRow> {
        if !refresh && let Some(t) = lock(&self.tools).clone() {
            return t;
        }
        let dirs: Vec<_> = self.project_dirs().into_iter().map(|p| p.1).collect();
        let t = crate::tools::inventory(&dirs, refresh);
        *lock(&self.tools) = Some(t.clone());
        t
    }
    pub fn environment(&self, id: &str) -> Result<ProjectEnv, SError> {
        Ok(crate::env::scan(&self.repo(id)?.dir, &self.finder()).0)
    }
    pub fn dependencies(&self, id: &str) -> Result<Vec<Dependency>, SError> {
        Ok(crate::env::scan(&self.repo(id)?.dir, &self.finder()).1)
    }
    pub fn graph(&self, id: &str) -> Result<crate::graph::GraphInfo, SError> {
        Ok(crate::graph::summary(&self.repo(id)?.dir))
    }

    // ── Git ──

    pub fn git_overview(&self, id: &str) -> Result<crate::gitc::GitOverview, SError> {
        Repo::new(&self.repo(id)?)?.overview()
    }
    pub fn git_diff(
        &self,
        id: &str,
        staged: bool,
        path: Option<&str>,
    ) -> Result<crate::gitc::GitPatch, SError> {
        Repo::new(&self.repo(id)?)?.diff(staged, path)
    }
    pub fn git_commit(&self, id: &str, commit: &str) -> Result<crate::gitc::CommitDetail, SError> {
        Repo::new(&self.repo(id)?)?.commit(commit)
    }
    pub fn git_plan(&self, id: &str, c: &GitChange) -> Result<GitPlan, SError> {
        let r = self.repo(id)?;
        let repo = Repo::new(&r)?;
        let (write, files, warnings) = repo.prepare(c)?;
        let state = repo.state(&write)?;
        let command = write.args();
        let token = self.plans.issue(Plan::Git(Pending {
            project_id: id.into(),
            write,
            state,
        }));
        Ok(GitPlan {
            token,
            project: r.name.clone(),
            repository: s_security::redact::redact(&r.dir.as_path().to_string_lossy()),
            command,
            files,
            warnings,
        })
    }
    fn take(&self, token: &str) -> Result<Plan, SError> {
        self.plans
            .take(token)
            .map_err(|_| SError::new(ErrorCode::Forbidden, "dev.err.token"))
    }
    pub fn git_execute(&self, token: &str) -> Result<(), SError> {
        let Plan::Git(p) = self.take(token)? else {
            return Err(SError::new(ErrorCode::Forbidden, "dev.err.token"));
        };
        let r = self.repo(&p.project_id)?;
        let res = Repo::new(&r)?.apply(&p);
        let what = p.write.args().first().cloned().unwrap_or_default();
        let how = if res.is_ok() { "done" } else { "refused" };
        self.audit
            .record("developer.git", &p.project_id, &format!("{what}: {how}"));
        res
    }

    // ── GitHub ──

    fn gh_repo(&self, id: &str) -> Result<RepoName, SError> {
        self.repo(id)?;
        let g = self
            .projects
            .git(id, false)
            .map_err(|_| refuse("dev.err.notRepo"))?;
        let mut r = g.remotes;
        r.sort_by_key(|r| r.name != "origin");
        r.iter()
            .find_map(|r| RepoName::from_url(&r.url))
            .ok_or_else(|| refuse("dev.err.notGithub"))
    }
    fn gh(&self) -> Result<PathBuf, SError> {
        if !self.view(|d| d.prefs.github) {
            return Err(SError::new(ErrorCode::Forbidden, "dev.err.ghConsent"));
        }
        self.finder()
            .find(DevTool::Gh)
            .ok_or_else(|| refuse("dev.err.ghMissing"))
    }
    /// Local facts only; asks nobody.
    pub fn github_state(&self, id: Option<&str>) -> GithubState {
        GithubState {
            installed: self.finder().find(DevTool::Gh).is_some(),
            allowed: self.view(|d| d.prefs.github),
            repository: id.and_then(|i| self.gh_repo(i).ok()).map(|r| r.full()),
        }
    }
    pub fn prefs(&self) -> DevPrefs {
        self.view(|d| d.prefs.clone())
    }
    pub fn set_prefs(&self, p: DevPrefs) -> Result<(), SError> {
        let on = p.github;
        if self.edit(|d| std::mem::replace(&mut d.prefs, p).github)? != on {
            self.audit
                .record("developer.github", "access", if on { "on" } else { "off" });
        }
        Ok(())
    }
    pub fn github_signed_in(&self) -> Result<Option<bool>, SError> {
        Ok(crate::github::signed_in(&self.gh()?))
    }
    pub fn github_overview(&self, id: &str) -> Result<crate::github::GhOverview, SError> {
        let gh = self.gh()?; // the user's permission comes first
        crate::github::overview(&gh, &self.gh_repo(id)?)
    }
    pub fn github_run(&self, id: &str, run: &str) -> Result<Vec<crate::github::GhJob>, SError> {
        let gh = self.gh()?;
        crate::github::run_jobs(&gh, &self.gh_repo(id)?, run)
    }

    // ── run profiles ──

    pub fn runs(&self, project: Option<&str>) -> RunList {
        let mine = |id: &str| project.is_none_or(|p| p == id);
        let live: Vec<RunInfo> = self
            .runs
            .live()
            .into_iter()
            .filter(|r| mine(&r.project_id))
            .collect();
        self.view(|d| RunList {
            profiles: d
                .profiles
                .iter()
                .filter(|p| mine(&p.project_id))
                .cloned()
                .collect(),
            results: d
                .results
                .iter()
                .filter(|r| mine(&r.project_id) && !r.state.live())
                .cloned()
                .collect(),
            live,
        })
    }
    pub fn running(&self) -> usize {
        self.runs.live().len()
    }
    pub fn profile(&self, id: &str) -> Result<Profile, SError> {
        self.view(|d| d.profiles.iter().find(|p| p.id == id).cloned())
            .ok_or_else(|| SError::new(ErrorCode::NotFound, "dev.err.profile"))
    }
    /// Create (`id` = None) or change a profile. A change drops the approval.
    pub fn profile_save(
        &self,
        id: Option<&str>,
        project: &str,
        input: ProfileInput,
    ) -> Result<Profile, SError> {
        self.repo(project)?;
        validate(&input)?;
        self.edit(|d| {
            if let Some(id) = id {
                let p = d
                    .profiles
                    .iter_mut()
                    .find(|p| p.id == id && p.project_id == project)
                    .ok_or_else(|| SError::new(ErrorCode::NotFound, "dev.err.profile"))?;
                if p.input != input {
                    (p.approved, p.approved_at) = (None, None);
                }
                p.input = input;
                return Ok(p.clone());
            }
            if d.profiles.len() >= PROFILES_MAX {
                return Err(refuse("dev.err.profileLimit"));
            }
            let p = Profile {
                id: format!("rp{}", random_hex(8)),
                project_id: project.into(),
                input,
                approved: None,
                approved_at: None,
                created_at: now_ms(),
            };
            d.profiles.push(p.clone());
            Ok(p)
        })?
    }
    pub fn profile_delete(&self, id: &str) -> Result<(), SError> {
        if self.runs.live().iter().any(|r| r.profile_id == id) {
            return Err(refuse("dev.err.alreadyRunning"));
        }
        self.edit(|d| d.profiles.retain(|p| p.id != id))
    }
    fn resolved(&self, p: &Profile) -> Result<(TaskRepo, Resolved), SError> {
        let r = self.repo(&p.project_id)?;
        let x = resolve(&p.input, &r.dir, &self.finder())?;
        Ok((r, x))
    }
    pub fn run_plan(&self, id: &str) -> Result<RunPlan, SError> {
        let p = self.profile(id)?;
        let (repo, x) = self.resolved(&p)?;
        let busy = crate::ports::listening();
        let red = |s: &str| s_security::redact::redact(s);
        Ok(RunPlan {
            approved: p.approved.as_ref() == Some(&x.fingerprint),
            token: self.plans.issue(Plan::Run {
                profile: p.id.clone(),
                fingerprint: x.fingerprint,
            }),
            name: p.input.name.clone(),
            project: repo.name,
            program: red(&x.spec.exe.to_string_lossy()),
            args: x
                .spec
                .args
                .iter()
                .map(|a| red(&a.to_string_lossy()))
                .collect(),
            folder: red(&x.spec.cwd.to_string_lossy()),
            env: p
                .input
                .env
                .iter()
                .map(|e| format!("{}={}", e.name, e.value))
                .collect(),
            script: x.script,
            timeout_secs: p.input.timeout_secs,
            warnings: x.warnings,
            busy_ports: p
                .input
                .ports
                .iter()
                .copied()
                .filter(|p| busy.contains(p))
                .collect(),
        })
    }
    /// The user confirmed the plan: remember the approval and start.
    pub fn run_execute(&self, token: &str) -> Result<RunInfo, SError> {
        let Plan::Run {
            profile,
            fingerprint,
        } = self.take(token)?
        else {
            return Err(SError::new(ErrorCode::Forbidden, "dev.err.token"));
        };
        let p = self.profile(&profile)?;
        let (repo, x) = self.resolved(&p)?;
        if x.fingerprint != fingerprint {
            return Err(refuse("dev.err.planChanged"));
        }
        self.edit(|d| {
            if let Some(q) = d.profiles.iter_mut().find(|q| q.id == profile) {
                (q.approved, q.approved_at) = (Some(fingerprint), Some(now_ms()));
            }
        })?;
        self.launch(&p, &repo, x, Origin::User)
    }
    /// Is this profile approved exactly as it would run now? (Assistant and automations use nothing else.)
    pub fn ready(&self, id: &str) -> Result<Profile, SError> {
        let p = self.profile(id)?;
        let (_, x) = self.resolved(&p)?;
        if p.approved.as_ref() == Some(&x.fingerprint) {
            Ok(p)
        } else {
            Err(SError::new(ErrorCode::Forbidden, "dev.err.notApproved"))
        }
    }
    /// Start a profile for the Assistant or an automation, after *their* approval. It must already have been approved
    /// by the user in the Developer Hub; there is no way to pass a program or arguments.
    pub fn run_approved(&self, id: &str, origin: Origin) -> Result<RunInfo, SError> {
        let p = self.profile(id)?;
        let (repo, x) = self.resolved(&p)?;
        if p.approved.as_ref() != Some(&x.fingerprint) {
            return Err(SError::new(ErrorCode::Forbidden, "dev.err.notApproved"));
        }
        self.launch(&p, &repo, x, origin)
    }
    fn launch(
        &self,
        p: &Profile,
        repo: &TaskRepo,
        x: Resolved,
        origin: Origin,
    ) -> Result<RunInfo, SError> {
        let (commit, dirty) = Repo::new(repo).map(|r| r.stamp()).unwrap_or((None, None));
        let t = p.input.timeout_secs;
        let r = self.runs.start(Job {
            info: RunInfo {
                id: format!("rn{}", random_hex(8)),
                profile_id: p.id.clone(),
                project_id: p.project_id.clone(),
                name: p.input.name.clone(),
                kind: p.input.kind,
                origin,
                state: RunState::Queued,
                exit_code: None,
                counts: None,
                commit,
                dirty,
                ports: p.input.ports.clone(),
                queued_at: now_ms(),
                started_at: None,
                ended_at: None,
            },
            spec: x.spec,
            parser: if p.input.kind == RunKind::Test {
                p.input.parser
            } else {
                Parser::None
            },
            timeout: (t > 0).then(|| Duration::from_secs(t.into())),
        })?;
        self.audit
            .record("developer.run", &p.id, &format!("{origin:?}"));
        Ok(r)
    }
    pub fn run_output(&self, id: &str) -> RunOutput {
        self.runs.output(id)
    }
    /// Graceful stop. Blocks up to the grace time.
    pub fn run_stop(&self, id: &str) -> Result<StopResult, SError> {
        let ended = self.runs.stop(id)?;
        Ok(StopResult {
            ended,
            force_token: (!ended).then(|| self.plans.issue(Plan::Kill(id.into()))),
        })
    }
    pub fn run_kill(&self, token: &str) -> Result<(), SError> {
        let Plan::Kill(id) = self.take(token)? else {
            return Err(SError::new(ErrorCode::Forbidden, "dev.err.token"));
        };
        self.audit.record("developer.run", &id, "ended by force");
        self.runs.kill(&id)
    }

    // ── ports ──

    /// Ports the user registered in Developer Hub profiles (no scanning).
    pub fn registered_ports(&self) -> Vec<u16> {
        self.registered()
    }
    fn registered(&self) -> Vec<u16> {
        self.view(|d| {
            d.profiles
                .iter()
                .flat_map(|p| p.input.ports.clone())
                .collect()
        })
    }
    /// Process trees of the runs S started.
    pub fn owned(&self) -> Vec<Owned> {
        self.runs.owned()
    }
    pub fn ports(&self, terminals: Vec<Owned>) -> Option<Vec<LocalPort>> {
        let mut o = self.runs.owned();
        o.extend(terminals);
        crate::ports::list(&o, &self.project_dirs(), &self.registered())
    }
    fn check_registered(&self, port: u16) -> Result<(), SError> {
        if self.registered().contains(&port) {
            Ok(())
        } else {
            Err(SError::new(
                ErrorCode::Forbidden,
                "dev.err.portUnregistered",
            ))
        }
    }
    pub fn port_check(&self, port: u16) -> Result<PortCheck, SError> {
        self.check_registered(port)?;
        Ok(crate::ports::check(port))
    }
    pub fn port_open(&self, port: u16) -> Result<(), SError> {
        self.check_registered(port)?;
        s_security::launch::open_local(port).map_err(|_| refuse("dev.err.browser"))
    }

    // ── Docker ──

    pub fn docker(&self) -> &Docker {
        &self.docker
    }
    pub fn docker_plan(&self, id: &str, action: DockerAction) -> Result<DockerPlan, SError> {
        let (id, name, state) = self.docker.find(id)?;
        Ok(DockerPlan {
            token: self.plans.issue(Plan::Docker {
                id,
                name: name.clone(),
                state: state.clone(),
                action,
            }),
            action,
            name,
            state,
        })
    }
    pub fn docker_execute(&self, token: &str) -> Result<(), SError> {
        let Plan::Docker {
            id,
            name,
            state,
            action,
        } = self.take(token)?
        else {
            return Err(SError::new(ErrorCode::Forbidden, "dev.err.token"));
        };
        let now = self.docker.find(id.as_str())?;
        if (&now.1, &now.2) != (&name, &state) {
            return Err(refuse("dev.err.containerChanged"));
        }
        let r = self.docker.act(&id, action);
        let how = if r.is_ok() { "done" } else { "failed" };
        self.audit
            .record("developer.docker", &name, &format!("{action:?}: {how}"));
        r
    }

    // ── terminals ──

    pub fn shells(&self, distros: &[String]) -> Vec<ShellOption> {
        crate::shells::options(&self.finder(), distros)
    }
    /// (start specification, project name)
    pub fn shell_spec(
        &self,
        r: &ShellRequest,
        distros: &[String],
    ) -> Result<(Spec, Option<String>), SError> {
        let repo = r.project_id.as_deref().map(|p| self.repo(p)).transpose()?;
        let venv = match (&r.venv, &repo) {
            (None, _) => None,
            (Some(v), Some(p)) => {
                let known = crate::env::scan(&p.dir, &self.finder()).0.venvs;
                if !known.iter().any(|k| &k.dir == v) {
                    return Err(refuse("dev.err.venv"));
                }
                let root = p.dir.as_path().to_path_buf();
                let d = ScopedPath::new(&root.join(v.replace('/', "\\")), &[root]);
                Some(d.map_err(|_| refuse("dev.err.venv"))?.into_path())
            }
            _ => return Err(SError::invalid("dev.err.needProject", "projectId")),
        };
        let dir = repo.as_ref().map(|p| p.dir.as_path());
        let s = crate::shells::spec(r, &self.finder(), dir, venv.as_deref(), distros)?;
        Ok((s, repo.map(|p| p.name)))
    }

    /// S is quitting or the module was switched off.
    pub fn shutdown(&self) {
        self.runs.shutdown();
    }
}
