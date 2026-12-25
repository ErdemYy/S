//! Phase 11 S Assistant commands (IPC_CONTRACTS §18). Risk labels: `commands::COMMAND_RISK`.
//! - Every input is typed and re-validated in `s-assistant` (ids, text bounds, provider/model names, endpoints,
//!   tokens). API keys travel only frontend → Credential Manager; no command returns them.
//! - A message to an external provider needs a consent token (`assistant_send` → preview → `assistant_confirm_send`).
//! - Actions run only from `assistant_approve` with a single-use, plan-bound token minted by the backend; the
//!   action itself goes through the owning engine's existing path (launch plans, scoped documents, workspace plans,
//!   automation runs with their own approvals, native Focus, granted storage roots).
//! - `ShellAssistantHost` is the only place the Assistant touches S data: typed reads of the engines' existing
//!   results with paths, remote URLs and other identifying fields left out.
use crate::automation_cmd::ShellHost;
use crate::state::AppState;
use s_assistant::host::{AssistantHost, HostError, Named, Prepared, ToolData};
use s_assistant::model::*;
use s_assistant::tools::{MediaVerb, Range, ToolCall};
use s_assistant::{Assistant, AsstError};
use s_automation::host::Host;
use s_core::{ErrorCode, SError};
use serde_json::{Value, json};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

pub const EV_ASSISTANT: &str = "assistant://event";

pub fn map(e: AsstError) -> SError {
    let k = e.key();
    match e {
        AsstError::Invalid(f) => SError::invalid(k, f),
        AsstError::NotFound => SError::new(ErrorCode::NotFound, k),
        AsstError::Confirm | AsstError::Expired => SError::new(ErrorCode::ConfirmationInvalid, k),
        AsstError::Changed => SError::new(ErrorCode::ConfirmationInvalid, k),
        AsstError::Busy | AsstError::Unavailable | AsstError::NoKey | AsstError::NoModel => {
            SError::unavailable(k)
        }
        AsstError::Provider(_) => SError::unavailable(k),
        AsstError::Storage => SError::internal(k),
    }
}

fn asst(state: &State<'_, AppState>) -> Arc<Assistant> {
    state.assistant.clone()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

// ── READ_ONLY ──

/// Provider list with capabilities and `keyStored` (never the key), local preferences, sharing policy.
#[tauri::command]
#[specta::specta]
pub fn assistant_get_settings(state: State<'_, AppState>) -> AssistantSettings {
    asst(&state).settings()
}

/// The typed tool registry (name, risk, approval, model-callable) for the UI's transparency panel.
#[tauri::command]
#[specta::specta]
pub fn assistant_list_tools(state: State<'_, AppState>) -> Vec<ToolInfo> {
    asst(&state).tools()
}

#[tauri::command]
#[specta::specta]
pub fn assistant_list_conversations(state: State<'_, AppState>) -> Vec<ConversationSummary> {
    asst(&state).list()
}

#[tauri::command]
#[specta::specta]
pub fn assistant_get_conversation(
    state: State<'_, AppState>,
    id: String,
) -> Result<Conversation, SError> {
    asst(&state).conversation(&id).map_err(map)
}

/// Running turns + pending approvals (in-app Island / Home indicator).
#[tauri::command]
#[specta::specta]
pub fn assistant_get_status(state: State<'_, AppState>) -> AssistantStatus {
    asst(&state).status()
}

// ── LOW_RISK ──

#[tauri::command]
#[specta::specta]
pub fn assistant_set_settings(
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<AssistantSettings, SError> {
    asst(&state).set_settings(&patch).map_err(map)
}

/// Store a key in Windows Credential Manager. The response says only that a key is stored.
#[tauri::command]
#[specta::specta]
pub fn assistant_set_key(
    state: State<'_, AppState>,
    provider: ProviderId,
    key: String,
) -> Result<AssistantSettings, SError> {
    let r = asst(&state).set_key(provider, &key).map_err(map);
    drop(key);
    state.audit.record(
        "assistant.key",
        provider.as_str(),
        if r.is_ok() { "stored" } else { "refused" },
    );
    state.voice.svc.notify(); // Settings › Voice shows whether a key is stored
    r
}

#[tauri::command]
#[specta::specta]
pub fn assistant_delete_key(
    state: State<'_, AppState>,
    provider: ProviderId,
) -> Result<AssistantSettings, SError> {
    let r = asst(&state).delete_key(provider).map_err(map);
    state.audit.record(
        "assistant.key",
        provider.as_str(),
        if r.is_ok() { "deleted" } else { "refused" },
    );
    state.voice.svc.notify(); // Settings › Voice shows whether a key is stored
    r
}

/// Connection test: lists the provider's models (no chat request, no tokens billed).
#[tauri::command]
#[specta::specta]
pub async fn assistant_check_provider(
    state: State<'_, AppState>,
    provider: ProviderId,
) -> Result<ProviderInfo, SError> {
    let a = asst(&state);
    blocking(move || a.check(provider).map_err(map)).await
}

/// Local provider / local model: starts a turn. External provider: returns a consent preview + token; nothing is
/// sent until `assistant_confirm_send`.
#[tauri::command]
#[specta::specta]
pub fn assistant_send(state: State<'_, AppState>, input: SendInput) -> Result<SendOutcome, SError> {
    asst(&state).send(input).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn assistant_stop(state: State<'_, AppState>, conversation_id: String) -> Result<(), SError> {
    asst(&state).stop(&conversation_id).map_err(map)
}

/// Retry the last model request of a conversation (never re-runs an action; external providers ask again).
#[tauri::command]
#[specta::specta]
pub fn assistant_retry(
    state: State<'_, AppState>,
    conversation_id: String,
    lang: Lang,
) -> Result<SendOutcome, SError> {
    asst(&state).retry(&conversation_id, lang).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn assistant_reject(state: State<'_, AppState>, token: String) -> Result<(), SError> {
    asst(&state).reject(&token).map_err(map)
}

/// One conversation (the UI asks first). Clearing everything is the two-step `plan_clear` / `execute_clear`.
#[tauri::command]
#[specta::specta]
pub fn assistant_delete_conversation(state: State<'_, AppState>, id: String) -> Result<(), SError> {
    asst(&state).delete(&id).map_err(map)
}

#[tauri::command]
#[specta::specta]
pub fn assistant_plan_clear(state: State<'_, AppState>) -> Result<ClearPreview, SError> {
    asst(&state).plan_clear().map_err(map)
}

// ── CONFIRMATION_REQUIRED ──

/// Send the previewed message to the external provider (single-use consent token, bound to provider + model).
#[tauri::command]
#[specta::specta]
pub fn assistant_confirm_send(
    state: State<'_, AppState>,
    token: String,
) -> Result<SendOutcome, SError> {
    let r = asst(&state).confirm_send(&token).map_err(map);
    state.audit.record(
        "assistant.external",
        "send",
        if r.is_ok() { "ok" } else { "refused" },
    );
    r
}

/// Run an approved card: the plan is re-resolved against live state and refused if it changed.
#[tauri::command]
#[specta::specta]
pub async fn assistant_approve(
    state: State<'_, AppState>,
    token: String,
) -> Result<PlanView, SError> {
    let a = asst(&state);
    blocking(move || a.approve(&token).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn assistant_execute_clear(state: State<'_, AppState>, token: String) -> Result<u32, SError> {
    let r = asst(&state).execute_clear(&token).map_err(map);
    state.audit.record(
        "assistant.clear",
        "history",
        if r.is_ok() { "ok" } else { "refused" },
    );
    r
}

// ── host: typed access to the engines ──

pub struct ShellAssistantHost {
    app: AppHandle,
    actions: ShellHost,
}

impl ShellAssistantHost {
    pub fn new(app: AppHandle, test: bool) -> Self {
        Self {
            actions: ShellHost::for_assistant(app.clone(), test),
            app,
        }
    }
    fn st(&self) -> Result<State<'_, AppState>, HostError> {
        self.app
            .try_state::<AppState>()
            .ok_or(HostError::Unavailable)
    }
}

pub(crate) fn row(k: &str, v: impl Into<String>) -> Row {
    Row {
        k: k.into(),
        v: v.into(),
        literal: false,
    }
}
fn lit(k: impl Into<String>, v: impl Into<String>) -> Row {
    Row {
        k: k.into(),
        v: v.into(),
        literal: true,
    }
}
fn short(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect()
}
fn gb(b: f64) -> String {
    format!("{:.1} GB", b / 1_073_741_824.0)
}
fn dash(v: Option<String>) -> String {
    v.unwrap_or_else(|| "—".into())
}
fn enum_str<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A cached metric's value, or `None` when it is missing, failed or stale (never shown as 0).
fn fresh(m: Option<&s_core::Metric>) -> Option<f64> {
    let m = m?;
    let now = s_persistence::now_ms() as f64;
    let limit = (m.interval_ms as f64 * 3.0).max(15_000.0);
    (m.status == s_core::MetricStatus::Available && now - m.at <= limit)
        .then_some(m.value)
        .flatten()
}

fn proj_err(e: s_projects::engine::EngineError) -> HostError {
    use s_projects::engine::EngineError as E;
    match e {
        E::NotFound => HostError::NotFound,
        E::OutOfScope => HostError::Forbidden,
        _ => HostError::Unavailable,
    }
}

fn act_err(e: s_automation::host::ActError) -> HostError {
    use s_automation::host::ActError as A;
    match e {
        A::NotFound => HostError::NotFound,
        A::Forbidden => HostError::Forbidden,
        A::Busy => HostError::Busy,
        A::Changed => HostError::Changed,
        A::Unavailable => HostError::Unavailable,
        _ => HostError::Failed,
    }
}

/// Local midnight `days_back` days ago .. now (the OS time zone, DST-aware), with the day key for a single day.
fn range_bounds(r: Range) -> (f64, f64, Option<String>) {
    use s_automation::sched::{Local, civil_from_days};
    let z = s_automation::sched::system_zone();
    let now = s_persistence::now_ms() as f64;
    let l = z.to_local(now);
    let back = if r == Range::Today { 0 } else { 6 };
    let (y, m, d) = civil_from_days(l.days() - back);
    let from = z
        .to_utc(Local {
            y,
            m,
            d,
            hh: 0,
            mm: 0,
        })
        .unwrap_or(now - (back as f64 + 1.0) * 86_400_000.0);
    let day = (r == Range::Today).then(|| format!("{:04}-{:02}-{:02}", l.y, l.m, l.d));
    (from, now, day)
}

impl ShellAssistantHost {
    fn project_name(&self, st: &AppState, id: &str) -> Option<String> {
        st.projects
            .list()
            .ok()?
            .into_iter()
            .find(|p| p.id == id)
            .map(|p| p.name)
    }

    /// The Assistant calls engines directly, not through IPC: a module the user turned off is refused here too.
    fn module_on(&self, call: &ToolCall) -> Result<(), HostError> {
        let id = match call {
            ToolCall::GetStorageSummary | ToolCall::PrepareStorageScan { .. } => "storage",
            ToolCall::GetAtlasRelationships { .. } => "atlas",
            c if crate::intel_assistant::is_intel(c) => "intelligence",
            c if crate::dev_assistant::is_dev(c) => crate::dev_assistant::module(c),
            _ => return Ok(()),
        };
        if self.st()?.modules.usable(id) {
            Ok(())
        } else {
            Err(HostError::Unavailable)
        }
    }
    fn read_inner(&self, call: &ToolCall) -> Result<ToolData, HostError> {
        let st = self.st()?;
        let data = |value: Value, rows: Vec<Row>, category: ContextKind| ToolData {
            value,
            rows,
            sources: vec![],
            category,
            untrusted: false,
        };
        match call {
            ToolCall::GetSystemSummary => {
                let v = st.system.cached_vitals();
                let (cpu, mem, avail) = (
                    fresh(v.cpu.as_ref()),
                    fresh(v.mem_used_pct.as_ref()),
                    fresh(v.mem_available.as_ref()),
                );
                let vols: Vec<f64> = v.volumes.iter().filter_map(|m| fresh(Some(m))).collect();
                let alerts = v.alerts.as_ref().map(|a| a.len());
                Ok(data(
                    json!({"cpuPct": cpu.map(|x| x.round()), "memUsedPct": mem.map(|x| x.round()),
                        "memAvailableGb": avail.map(|b| (b / 1_073_741_824.0 * 10.0).round() / 10.0),
                        "volumeUsedPct": vols.iter().map(|x| x.round()).collect::<Vec<_>>(),
                        "healthAlerts": alerts, "note": "null = not measured right now"}),
                    vec![
                        row("asl.r.cpu", dash(cpu.map(|x| format!("{x:.0} %")))),
                        row("asl.r.mem", dash(mem.map(|x| format!("{x:.0} %")))),
                        row("asl.r.memAvail", dash(avail.map(gb))),
                        row("asl.r.alerts", dash(alerts.map(|n| n.to_string()))),
                    ],
                    ContextKind::System,
                ))
            }
            ToolCall::GetResourceUsage => {
                let v = st.system.cached_vitals();
                let (cpu, mem) = (fresh(v.cpu.as_ref()), fresh(v.mem_used_pct.as_ref()));
                let top = v.top_memory.clone();
                let mut rows = vec![
                    row("asl.r.cpu", dash(cpu.map(|x| format!("{x:.0} %")))),
                    row("asl.r.mem", dash(mem.map(|x| format!("{x:.0} %")))),
                ];
                match &top {
                    Some(t) if !t.is_empty() => {
                        rows.extend(t.iter().map(|(n, b)| lit(short(n, 40), gb(*b))))
                    }
                    _ => rows.push(row("asl.r.topMemory", "—")),
                }
                Ok(data(
                    json!({"cpuPct": cpu.map(|x| x.round()), "memUsedPct": mem.map(|x| x.round()),
                        "topMemoryGroups": top.map(|t| t.iter().map(|(n, b)| json!({"app": short(n, 40),
                            "privateGb": (b / 1_073_741_824.0 * 10.0).round() / 10.0})).collect::<Vec<_>>()),
                        "note": "topMemoryGroups null = process list not sampled right now"}),
                    rows,
                    ContextKind::System,
                ))
            }
            ToolCall::ListRegisteredProjects { query } => {
                let q = query.as_deref().map(s_assistant::intent::fold);
                let list: Vec<_> = st
                    .projects
                    .list()
                    .map_err(proj_err)?
                    .into_iter()
                    .filter(|p| !p.hidden)
                    .filter(|p| {
                        q.as_ref()
                            .is_none_or(|q| s_assistant::intent::fold(&p.name).contains(q.as_str()))
                    })
                    .take(25)
                    .collect();
                let mut d = data(
                    json!({"projects": list.iter().map(|p| json!({"id": p.id, "name": short(&p.name, 80),
                        "status": p.status, "techs": p.techs, "hasGit": p.has_git, "favorite": p.favorite,
                        "archived": p.archived})).collect::<Vec<_>>()}),
                    list.iter()
                        .map(|p| lit(short(&p.name, 80), enum_str(&p.status)))
                        .collect(),
                    ContextKind::Projects,
                );
                d.sources = list
                    .iter()
                    .take(8)
                    .map(|p| SourceRef {
                        kind: "project".into(),
                        id: p.id.clone(),
                        title: short(&p.name, 80),
                        href: Some(format!("#/projects/{}", p.id)),
                    })
                    .collect();
                Ok(d)
            }
            ToolCall::GetProjectSummary { project_id } => {
                let p = st
                    .projects
                    .list()
                    .map_err(proj_err)?
                    .into_iter()
                    .find(|p| &p.id == project_id)
                    .ok_or(HostError::NotFound)?;
                let mut d = data(
                    json!({"id": p.id, "name": short(&p.name, 80), "status": p.status, "category": p.category,
                        "techs": p.techs, "languages": p.languages, "hasGit": p.has_git, "git": p.git,
                        "favorite": p.favorite, "archived": p.archived, "lastOpenedFromS": p.last_interaction,
                        "description": p.description.as_deref().map(|t| s_assistant::privacy::untrusted("project description", &short(t, 400)))}),
                    vec![
                        lit(short(&p.name, 80), enum_str(&p.status)),
                        row(
                            "asl.r.languages",
                            p.languages
                                .iter()
                                .take(5)
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(", "),
                        ),
                    ],
                    ContextKind::Projects,
                );
                d.untrusted = p.description.is_some();
                d.sources = vec![SourceRef {
                    kind: "project".into(),
                    id: p.id.clone(),
                    title: short(&p.name, 80),
                    href: Some(format!("#/projects/{}", p.id)),
                }];
                Ok(d)
            }
            ToolCall::GetProjectGitStatus { project_id } => {
                let g = st.projects.git(project_id, false).map_err(proj_err)?;
                let changes = match (g.staged, g.unstaged, g.untracked, g.conflicted) {
                    (Some(a), Some(b), Some(c), Some(x)) => Some(a + b + c + x),
                    _ => None,
                };
                let mut d = data(
                    // remotes (URLs may carry credentials) and the restricted-config detail are left out
                    json!({"availability": g.availability, "branch": g.branch, "detached": g.detached,
                        "head": g.head.as_deref().map(|h| short(h, 10)), "staged": g.staged, "unstaged": g.unstaged,
                        "untracked": g.untracked, "conflicted": g.conflicted, "operation": g.operation,
                        "upstream": g.upstream.as_deref().map(|u| short(u, 80)), "ahead": g.ahead, "behind": g.behind,
                        "lastCommitAt": g.commit_time, "lastFetchAt": g.last_fetch,
                        "lastCommitSubject": g.commit_subject.as_deref().map(|t| s_assistant::privacy::untrusted("commit subject", &short(t, 160))),
                        "note": "ahead/behind are relative to the last fetch; S never fetches"}),
                    vec![
                        row("asl.r.branch", dash(g.branch.clone())),
                        row("asl.r.changes", dash(changes.map(|n| n.to_string()))),
                        row(
                            "asl.r.aheadBehind",
                            match (g.ahead, g.behind) {
                                (Some(a), Some(b)) => format!("↑{a} ↓{b}"),
                                _ => "—".into(),
                            },
                        ),
                    ],
                    ContextKind::Projects,
                );
                d.untrusted = g.commit_subject.is_some();
                Ok(d)
            }
            ToolCall::GetVerifiedRuntime { project_id } => {
                let snap = st.system.runtime_snapshot();
                let r = st
                    .projects
                    .runtime(project_id, &snap, &s_system::win::procs::image_path)
                    .map_err(proj_err)?;
                let mut rows: Vec<Row> = r
                    .processes
                    .iter()
                    .take(12)
                    .map(|p| lit(short(&p.name, 60), format!("PID {}", p.pid)))
                    .collect();
                rows.extend(
                    r.ports
                        .iter()
                        .take(8)
                        .map(|p| row("asl.r.port", p.port.to_string())),
                );
                if rows.is_empty() {
                    rows.push(row("asl.r.runtime", enum_str(&r.state)));
                }
                Ok(data(
                    json!({"state": r.state, "processes": r.processes.iter().take(20).map(|p| json!({"name": short(&p.name, 60),
                        "pid": p.pid, "confidence": p.confidence, "evidence": p.evidence})).collect::<Vec<_>>(),
                        "ports": r.ports.iter().take(20).map(|p| p.port).collect::<Vec<_>>(),
                        "containers": r.containers.len(), "missingInputs": r.gaps}),
                    rows,
                    ContextKind::Projects,
                ))
            }
            ToolCall::GetWorkspaceSummary { workspace_id } => {
                let list = st.workspaces.list().map_err(|_| HostError::Unavailable)?;
                let list: Vec<_> = list
                    .into_iter()
                    .filter(|w| workspace_id.as_ref().is_none_or(|id| &w.id == id))
                    .filter(|w| !w.archived || workspace_id.is_some())
                    .take(20)
                    .collect();
                if workspace_id.is_some() && list.is_empty() {
                    return Err(HostError::NotFound);
                }
                let mut d = data(
                    json!({"workspaces": list.iter().map(|w| json!({"id": w.id, "name": short(&w.name, 80),
                        "category": w.category, "project": w.project.as_ref().and_then(|p| p.name.clone()),
                        "apps": w.spec.as_ref().map(|s| s.apps.len()), "state": w.state,
                        "lastActivatedAt": w.last_activated, "favorite": w.favorite})).collect::<Vec<_>>()}),
                    list.iter()
                        .map(|w| {
                            lit(
                                short(&w.name, 80),
                                w.project
                                    .as_ref()
                                    .and_then(|p| p.name.clone())
                                    .unwrap_or_default(),
                            )
                        })
                        .collect(),
                    ContextKind::Workspaces,
                );
                d.sources = list
                    .iter()
                    .take(6)
                    .map(|w| SourceRef {
                        kind: "workspace".into(),
                        id: w.id.clone(),
                        title: short(&w.name, 80),
                        href: Some(format!("#/workspaces/{}/{}", enum_str(&w.category), w.id)),
                    })
                    .collect();
                Ok(d)
            }
            ToolCall::GetBackupStatus => crate::backup_cmd::assistant(&st),
            ToolCall::GetStorageSummary => {
                let vols: Vec<_> = crate::storage_cmd::volumes()
                    .into_iter()
                    .filter(|v| v.kind == "fixed")
                    .collect();
                let mut projects = st
                    .storage()
                    .and_then(|s| s.project_storage().ok())
                    .unwrap_or_default();
                projects.sort_by(|a, b| b.total.logical.total_cmp(&a.total.logical));
                projects.truncate(5);
                let mut rows: Vec<Row> = vols
                    .iter()
                    .map(|v| {
                        lit(
                            v.root.trim_end_matches('\\').to_owned(),
                            match (v.total, v.free) {
                                (Some(t), Some(f)) if t > 0.0 => format!("{} / {}", gb(f), gb(t)),
                                _ => "—".into(),
                            },
                        )
                    })
                    .collect();
                rows.extend(
                    projects
                        .iter()
                        .map(|p| lit(short(&p.project.name, 60), gb(p.total.logical))),
                );
                Ok(data(
                    json!({"volumes": vols.iter().map(|v| json!({"drive": v.root.trim_end_matches('\\'),
                        "freeGb": v.free.map(|f| (f / 1_073_741_824.0).round()), "totalGb": v.total.map(|t| (t / 1_073_741_824.0).round())})).collect::<Vec<_>>(),
                        "largestMeasuredProjects": projects.iter().map(|p| json!({"project": short(&p.project.name, 60),
                            "logicalGb": (p.total.logical / 1_073_741_824.0 * 10.0).round() / 10.0, "measuredAt": p.measured_at,
                            "artifacts": p.artifacts.iter().take(3).map(|a| json!({"name": short(&a.name, 40), "gb": (a.logical / 1_073_741_824.0 * 10.0).round() / 10.0})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
                        "note": "project sizes come from the user's last scans only; cleanup in S is preview-only"}),
                    rows,
                    ContextKind::Storage,
                ))
            }
            ToolCall::SearchKnowledge { query, project_id } => {
                let hits = st
                    .knowledge
                    .retrieve(query, project_id.as_deref(), 5)
                    .map_err(|_| HostError::Unavailable)?;
                let kind = |k: &s_knowledge::model::HitKind| match k {
                    s_knowledge::model::HitKind::Document => "document",
                    s_knowledge::model::HitKind::Note => "note",
                };
                Ok(ToolData {
                    value: json!({"passages": hits.iter().map(|h| json!({"kind": kind(&h.kind), "id": h.id,
                        "title": short(&h.title, 120), "passage": short(&h.passage, 1200)})).collect::<Vec<_>>()}),
                    rows: hits
                        .iter()
                        .map(|h| lit(short(&h.title, 80), kind(&h.kind)))
                        .collect(),
                    sources: hits
                        .iter()
                        .map(|h| SourceRef {
                            kind: kind(&h.kind).into(),
                            id: h.id.to_string(),
                            title: short(&h.title, 120),
                            href: Some(match h.kind {
                                s_knowledge::model::HitKind::Document => {
                                    format!("#/knowledge/documents/{}", h.id)
                                }
                                s_knowledge::model::HitKind::Note => {
                                    crate::notes_cmd::note_href(&st, h.id)
                                }
                            }),
                        })
                        .collect(),
                    category: ContextKind::Knowledge,
                    untrusted: true,
                })
            }
            ToolCall::GetAuthorizedDocumentExcerpt { doc_id, .. } => {
                let d = st
                    .knowledge
                    .document(i64::from(*doc_id))
                    .map_err(|_| HostError::NotFound)?;
                let text = d.preview.ok_or(HostError::Unavailable)?;
                let title = short(d.doc.title.as_deref().unwrap_or(&d.doc.name), 120);
                Ok(ToolData {
                    value: json!({"docId": doc_id, "title": title, "kind": d.doc.kind,
                        "excerpt": short(&text, 6000), "truncated": d.preview_truncated || text.chars().count() > 6000}),
                    rows: vec![lit(
                        title.clone(),
                        format!("{} chars", text.chars().count()),
                    )],
                    sources: vec![SourceRef {
                        kind: "document".into(),
                        id: doc_id.to_string(),
                        title,
                        href: Some(format!("#/knowledge/documents/{doc_id}")),
                    }],
                    category: ContextKind::Knowledge,
                    untrusted: true,
                })
            }
            ToolCall::GetAiSessions => {
                let procs = st.system.runtime_snapshot().procs.map(|v| {
                    v.into_iter()
                        .map(|p| s_ai::detect::ProcSample {
                            pid: p.pid,
                            name: p.name,
                            cpu: p.cpu,
                            memory: p.private_ws,
                        })
                        .collect::<Vec<_>>()
                });
                let o = st
                    .ai
                    .overview(procs.as_deref())
                    .map_err(|_| HostError::Unavailable)?;
                let live: Vec<_> = o
                    .sessions
                    .iter()
                    .filter(|s| s.ended_at.is_none())
                    .take(12)
                    .collect();
                Ok(data(
                    json!({"sessions": live.iter().map(|s| json!({"provider": s.provider, "state": s.state,
                        "project": s.project_id.as_deref().and_then(|p| self.project_name(&st, p)),
                        "department": s.dept, "evidence": s.evidence, "firstSeenAt": s.first_seen,
                        "startedAt": s.started_at, "lastEventAt": s.last_event, "events": s.events})).collect::<Vec<_>>(),
                        "bridge": o.bridge, "note": "sessions are reported by the official hooks only"}),
                    if live.is_empty() {
                        vec![row("asl.r.aiSessions", "0")]
                    } else {
                        live.iter()
                            .map(|s| lit(enum_str(&s.provider), enum_str(&s.state)))
                            .collect()
                    },
                    ContextKind::Ai,
                ))
            }
            ToolCall::GetAutomationSummary => {
                let o = st.automation.overview();
                let list = st.automation.list();
                Ok(data(
                    json!({"workflows": list.iter().take(30).map(|w| json!({"id": w.id, "name": short(&w.name, 80),
                        "enabled": w.enabled, "valid": w.valid, "trigger": w.trigger, "maxRisk": w.max_risk,
                        "lastRun": w.last_run.as_ref().map(|r| json!({"status": r.status, "at": r.at})),
                        "nextFireAt": w.next_fire})).collect::<Vec<_>>(),
                        "running": o.running.len(), "pendingApprovals": o.pending.len(), "paused": o.paused}),
                    {
                        let mut rows = vec![
                            row("asl.r.workflows", list.len().to_string()),
                            row("asl.r.running", o.running.len().to_string()),
                            row("asl.r.pending", o.pending.len().to_string()),
                        ];
                        rows.extend(
                            list.iter().take(6).map(|w| {
                                lit(short(&w.name, 60), if w.enabled { "✓" } else { "–" })
                            }),
                        );
                        rows
                    },
                    ContextKind::Automation,
                ))
            }
            ToolCall::GetActivitySummary { range } => {
                let (from, to, day) = range_bounds(*range);
                let b = st
                    .activity
                    .summary(&s_activity::model::SummaryQuery {
                        buckets: vec![s_activity::model::Bucket { from, to, day }],
                        project_id: None,
                    })
                    .map_err(|_| HostError::Unavailable)?;
                let s = b.into_iter().next().ok_or(HostError::Unavailable)?;
                let min = |ms: f64| (ms / 60_000.0).round();
                let names: Vec<String> = s
                    .focus_by_project
                    .iter()
                    .take(5)
                    .filter_map(|sh| {
                        let v = serde_json::to_value(sh).ok()?;
                        let id = v.get("id")?.as_str()?.to_owned();
                        let ms = v.get("ms")?.as_f64()?;
                        Some(format!(
                            "{} {} min",
                            self.project_name(&st, &id).unwrap_or(id),
                            min(ms)
                        ))
                    })
                    .collect();
                Ok(data(
                    json!({"range": if *range == Range::Today { "today" } else { "last7days" }, "coverage": s.coverage,
                        "focusMinutes": min(s.focus_ms), "breakMinutes": min(s.break_ms),
                        "sessionsCompleted": s.sessions_completed, "sessionsCancelled": s.sessions_cancelled,
                        "sessionsInterrupted": s.sessions_interrupted, "aiSessionMinutes": min(s.ai_ms),
                        "aiSessions": s.ai_sessions, "automationRuns": s.automation_runs,
                        "workspaceActivations": s.workspace_activations, "projectOpens": s.project_opens,
                        "focusByProject": names,
                        "note": "S running time is not work time; AI time is never added to human time; notObserved ≠ zero"}),
                    vec![
                        row("asl.r.focusMin", format!("{}", min(s.focus_ms))),
                        row("asl.r.sessions", s.sessions_completed.to_string()),
                        row("asl.r.coverage", enum_str(&s.coverage)),
                        row("asl.r.aiMin", format!("{}", min(s.ai_ms))),
                    ],
                    ContextKind::Activity,
                ))
            }
            ToolCall::GetFocusState => {
                let f = st.activity.focus.status();
                Ok(data(
                    json!({"state": f.state, "mode": f.mode, "plannedMinutes": f.planned_ms.map(|m| (m / 60_000.0).round()),
                        "activeMinutes": (f.active_ms / 60_000.0).round(), "pauses": f.pauses,
                        "project": f.project_id.as_deref().and_then(|p| self.project_name(&st, p))}),
                    vec![
                        row("asl.r.focusState", enum_str(&f.state)),
                        row(
                            "asl.r.focusMin",
                            format!("{}", (f.active_ms / 60_000.0).round()),
                        ),
                    ],
                    ContextKind::Activity,
                ))
            }
            ToolCall::GetAtlasRelationships { project_id } => {
                let projects = st.projects.list().map_err(proj_err)?;
                let wss = st.workspaces.list().unwrap_or_default();
                let wfs = st.automation.list();
                let sizes = st
                    .storage()
                    .and_then(|s| s.project_storage().ok())
                    .unwrap_or_default();
                let sel: Vec<_> = projects
                    .iter()
                    .filter(|p| !p.hidden && project_id.as_ref().is_none_or(|id| &p.id == id))
                    .take(15)
                    .collect();
                if project_id.is_some() && sel.is_empty() {
                    return Err(HostError::NotFound);
                }
                let links: Vec<Value> = sel
                    .iter()
                    .map(|p| {
                        let ws: Vec<String> = wss
                            .iter()
                            .filter(|w| w.project.as_ref().is_some_and(|l| l.id == p.id))
                            .map(|w| short(&w.name, 60))
                            .collect();
                        let size = sizes
                            .iter()
                            .find(|s| s.project.id == p.id)
                            .map(|s| (s.total.logical / 1_073_741_824.0 * 10.0).round() / 10.0);
                        json!({"project": short(&p.name, 60), "workspaces": ws, "measuredGb": size, "techs": p.techs})
                    })
                    .collect();
                Ok(data(
                    json!({"projects": links, "workflows": wfs.len(), "note": "only links S has recorded"}),
                    sel.iter()
                        .map(|p| {
                            let n = wss
                                .iter()
                                .filter(|w| w.project.as_ref().is_some_and(|l| l.id == p.id))
                                .count();
                            lit(short(&p.name, 60), format!("{n} workspace"))
                        })
                        .collect(),
                    ContextKind::Projects,
                ))
            }
            _ => Err(HostError::Failed),
        }
    }
}

impl AssistantHost for ShellAssistantHost {
    fn read(&self, call: &ToolCall) -> Result<ToolData, HostError> {
        self.module_on(call)?;
        if let Some(r) = crate::control_assistant::read(&self.app, call) {
            return r;
        }
        if let Some(r) = crate::dev_assistant::read(&self.app, call) {
            return r;
        }
        if let Some(r) = crate::orch_assistant::read(&self.app, call) {
            return r;
        }
        if let Some(r) = crate::intel_assistant::read(&self.app, call) {
            return r;
        }
        self.read_inner(call)
    }

    fn prepare(&self, call: &ToolCall) -> Result<Prepared, HostError> {
        self.module_on(call)?;
        // Phase 18: remember / forget one Personal Intelligence record (no engine token)
        if crate::intel_assistant::is_intel(call) {
            let (title, rows, warnings) = crate::intel_assistant::prepare(&self.app, call)?;
            return Ok(Prepared {
                call: call.clone(),
                title,
                rows,
                warnings,
                engine_token: None,
            });
        }
        // Phase 22: an empty terminal, or a run profile the user confirmed before
        if crate::dev_assistant::is_dev(call) {
            let (title, rows, warnings, engine_token) =
                crate::dev_assistant::prepare(&self.app, call)?;
            return Ok(Prepared {
                call: call.clone(),
                title,
                rows,
                warnings,
                engine_token,
            });
        }
        // Phase 15: AI tasks — a draft (creation only) or a graceful cancel; no engine token is involved
        if crate::orch_assistant::is_orch(call) {
            let (title, rows, warnings) = crate::orch_assistant::prepare(&self.app, call)?;
            return Ok(Prepared {
                call: call.clone(),
                title,
                rows,
                warnings,
                engine_token: None,
            });
        }
        // Phase 14: Windows control → the Windows Control Engine's own plan (its token stays server-side)
        if crate::control_assistant::is_control(call) {
            let (title, rows, warnings, token) =
                crate::control_assistant::prepare(&self.app, call)?;
            return Ok(Prepared {
                call: call.clone(),
                title,
                rows,
                warnings,
                engine_token: Some(token),
            });
        }
        let st = self.st()?;
        let mk =
            |title: String, rows: Vec<Row>, warnings: Vec<String>, tok: Option<String>| Prepared {
                call: call.clone(),
                title,
                rows,
                warnings,
                engine_token: tok,
            };
        use s_activity::model::FocusState as F;
        match call {
            ToolCall::OpenRegisteredProject { project_id } => {
                // the same launch plan the Projects screen uses (scope check, no free path)
                st.projects
                    .launch_plan(project_id, s_security::launch::ToolId::Folder)
                    .map_err(proj_err)?;
                let name = self
                    .project_name(&st, project_id)
                    .ok_or(HostError::NotFound)?;
                Ok(mk(
                    short(&name, 80),
                    vec![row("asl.r.action", "asl.act.openFolder")],
                    vec![],
                    None,
                ))
            }
            ToolCall::OpenAuthorizedDocument { doc_id } => {
                let p = st
                    .knowledge
                    .doc_path(i64::from(*doc_id))
                    .map_err(|_| HostError::NotFound)?;
                if !s_security::launch::openable_document(p.as_path()) {
                    return Err(HostError::Forbidden);
                }
                let d = st
                    .knowledge
                    .document(i64::from(*doc_id))
                    .map_err(|_| HostError::NotFound)?;
                Ok(mk(
                    short(d.doc.title.as_deref().unwrap_or(&d.doc.name), 120),
                    vec![
                        row("asl.r.action", "asl.act.openDoc"),
                        row("asl.r.kind", enum_str(&d.doc.kind)),
                    ],
                    vec![],
                    None,
                ))
            }
            ToolCall::PrepareWorkspacePlan { workspace_id } => {
                let id = match workspace_id.strip_prefix("project:") {
                    Some(p) => self.workspace_for_project(p).ok_or(HostError::NotFound)?,
                    None => workspace_id.clone(),
                };
                use s_workspaces::engine::EngineError as W;
                let p = st.workspaces.plan_activation(&id).map_err(|e| match e {
                    W::NotFound => HostError::NotFound,
                    W::Busy => HostError::Busy,
                    _ => HostError::Unavailable,
                })?;
                let mut rows: Vec<Row> = p
                    .steps
                    .iter()
                    .take(20)
                    .map(|s| lit(short(&s.label, 60), enum_str(&s.action)))
                    .collect();
                if let Some(pr) = p.project.as_ref().and_then(|l| l.name.clone()) {
                    rows.insert(0, row("asl.r.project", short(&pr, 80)));
                }
                Ok(Prepared {
                    call: ToolCall::PrepareWorkspacePlan { workspace_id: id },
                    title: short(&p.workspace_name, 80),
                    rows,
                    warnings: p.warnings,
                    engine_token: Some(p.token),
                })
            }
            ToolCall::DraftAutomation { template, lang } => {
                let (name, description, graph, _) =
                    s_automation::templates::build(template, lang).ok_or(HostError::NotFound)?;
                Ok(Prepared {
                    call: call.clone(),
                    title: short(&name, 80),
                    rows: vec![
                        lit("", short(&description, 300)),
                        row("asl.r.steps", graph.nodes.len().to_string()),
                    ],
                    warnings: vec!["asl.w.automationDraft".into()],
                    engine_token: None,
                })
            }
            ToolCall::PrepareAutomationRun { workflow_id } => {
                let w = st
                    .automation
                    .get(workflow_id)
                    .map_err(|_| HostError::NotFound)?;
                let r = st
                    .automation
                    .dry_run(&w.graph, &w.policy)
                    .map_err(|_| HostError::Unavailable)?;
                if !r.valid {
                    return Err(HostError::Forbidden);
                }
                let mut rows = vec![
                    row("asl.r.steps", r.steps.len().to_string()),
                    row("asl.r.maxRisk", enum_str(&r.max_risk)),
                    row("asl.r.runApprovals", r.approvals.to_string()),
                ];
                rows.extend(
                    r.steps
                        .iter()
                        .take(12)
                        .map(|s| lit(short(&s.spec, 40), enum_str(&s.readiness))),
                );
                let mut warnings = vec!["asl.w.simulated".to_owned()];
                if r.approvals > 0 {
                    warnings.push("asl.w.runApprovals".into());
                }
                Ok(mk(short(&w.name, 80), rows, warnings, None))
            }
            ToolCall::StartFocus {
                minutes,
                project_id,
            } => {
                if matches!(
                    st.activity.focus.status().state,
                    F::Running | F::Paused | F::Break
                ) {
                    return Err(HostError::Busy);
                }
                let mut rows = vec![row(
                    "asl.r.minutes",
                    minutes.map(|m| m.to_string()).unwrap_or_else(|| "∞".into()),
                )];
                if let Some(p) = project_id {
                    rows.push(row(
                        "asl.r.project",
                        self.project_name(&st, p).ok_or(HostError::NotFound)?,
                    ));
                }
                Ok(mk("Focus".into(), rows, vec![], None))
            }
            ToolCall::PauseFocus | ToolCall::ResumeFocus | ToolCall::StopFocus => {
                let s = st.activity.focus.status().state;
                let ok = match call {
                    ToolCall::PauseFocus => s == F::Running,
                    ToolCall::ResumeFocus => s == F::Paused,
                    _ => matches!(s, F::Running | F::Paused | F::Break),
                };
                if !ok {
                    return Err(HostError::Unavailable);
                }
                Ok(mk(
                    "Focus".into(),
                    vec![row("asl.r.focusState", enum_str(&s))],
                    vec![],
                    None,
                ))
            }
            ToolCall::LaunchApplication { app, project_id } => {
                // Phase 13: registry key + registered project only; the executable is resolved here, never supplied
                let reg = st.workspaces.registry();
                let t =
                    s_workspaces::launcher::resolve(&reg, &st.projects, app, project_id.as_deref())
                        .map_err(launch_err)?;
                let mut rows = vec![row("asl.r.app", short(t.label(), 60))];
                if let Some((_, name)) = t.project() {
                    rows.push(row("asl.r.project", short(name, 80)));
                }
                rows.push(row("asl.r.action", "asl.act.launch"));
                let mut warnings = Vec::new();
                if t.ai() {
                    // S starts the tool; it never types into it
                    warnings.push("asl.w.noPrompt".to_owned());
                }
                Ok(mk(short(t.label(), 80), rows, warnings, None))
            }
            ToolCall::ControlMedia { action } => {
                let s = st.desktop.settings();
                if !s.media.enabled {
                    return Err(HostError::Unavailable);
                }
                let m = st.desktop.desk.media();
                let cur = m.current().ok_or(HostError::NotFound)?;
                let c = &cur.caps;
                let able = match action {
                    MediaVerb::Play => c.play || c.toggle,
                    MediaVerb::Pause => c.pause || c.toggle,
                    MediaVerb::Next => c.next,
                    MediaVerb::Previous => c.previous,
                };
                if !able {
                    return Err(HostError::Forbidden);
                }
                let mut rows = vec![
                    row("asl.r.app", short(&cur.app, 40)),
                    row("asl.r.action", format!("asl.media.{}", action.as_str())),
                ];
                if !s.island.privacy && !cur.title.is_empty() {
                    rows.push(lit(short(&cur.title, 60), short(&cur.artist, 40)));
                }
                Ok(mk(short(&cur.app, 40), rows, vec![], None))
            }
            ToolCall::SetSystemVolume { percent, muted } => {
                let a = st.desktop.desk.audio();
                if a.availability != s_desk::Avail::Available {
                    return Err(HostError::Unavailable);
                }
                let mut rows = Vec::new();
                if let Some(dev) = &a.device {
                    rows.push(row("asl.r.device", short(&dev.name, 60)));
                }
                if let Some(p) = percent {
                    rows.push(row(
                        "asl.r.volume",
                        format!(
                            "{} → {p}",
                            a.volume
                                .map(|v| v.to_string())
                                .unwrap_or_else(|| "?".into())
                        ),
                    ));
                }
                if let Some(m) = muted {
                    rows.push(row("asl.r.mute", if *m { "asl.v.on" } else { "asl.v.off" }));
                }
                Ok(mk("Volume".into(), rows, vec![], None))
            }
            ToolCall::PrepareStorageScan { root_id } => {
                let r = st
                    .storage()
                    .ok_or(HostError::Unavailable)?
                    .roots()
                    .map_err(|_| HostError::Unavailable)?
                    .into_iter()
                    .find(|r| r.id == *root_id)
                    .ok_or(HostError::NotFound)?;
                if !r.available {
                    return Err(HostError::Unavailable);
                }
                Ok(mk(
                    short(&r.label, 80),
                    vec![row("asl.r.action", "asl.act.scan")],
                    vec!["asl.w.readOnlyScan".into()],
                    None,
                ))
            }
            _ => Err(HostError::Failed),
        }
    }

    fn apply(&self, p: &Prepared) -> Result<Vec<Row>, HostError> {
        use s_automation::model::Spec;
        self.module_on(&p.call)?;
        if crate::intel_assistant::is_intel(&p.call) {
            return crate::intel_assistant::apply(&self.app, &p.call);
        }
        if crate::dev_assistant::is_dev(&p.call) {
            return crate::dev_assistant::apply(&self.app, &p.call, p.engine_token.as_deref());
        }
        if crate::orch_assistant::is_orch(&p.call) {
            return crate::orch_assistant::apply(&self.app, &p.call);
        }
        if crate::control_assistant::is_control(&p.call) {
            let r = p
                .engine_token
                .as_deref()
                .ok_or(HostError::Changed)
                .and_then(|t| crate::control_assistant::apply(&self.app, t));
            if let Ok(st) = self.st() {
                st.audit.record(
                    "assistant.action",
                    &format!("control:{}", p.call.spec().name),
                    if r.is_ok() { "ok" } else { "refused" },
                );
            }
            return r;
        }
        let st = self.st()?;
        let done = |k: &str| Ok(vec![row("asl.r.done", k)]);
        match &p.call {
            ToolCall::OpenRegisteredProject { project_id } => {
                self.actions
                    .perform(&Spec::OpenProjectFolder {
                        project_id: project_id.clone(),
                    })
                    .map_err(act_err)?;
                done("asl.act.openFolder")
            }
            ToolCall::OpenAuthorizedDocument { doc_id } => {
                self.actions
                    .perform(&Spec::OpenKnowledgeDoc { doc_id: *doc_id })
                    .map_err(act_err)?;
                done("asl.act.openDoc")
            }
            ToolCall::PrepareStorageScan { root_id } => {
                self.actions
                    .perform(&Spec::StorageScan { root_id: *root_id })
                    .map_err(act_err)?;
                done("asl.act.scan")
            }
            ToolCall::PrepareWorkspacePlan { .. } => {
                let tok = p.engine_token.as_deref().ok_or(HostError::Changed)?;
                self.actions.workspace_apply(tok).map_err(act_err)?;
                done("asl.act.workspace")
            }
            ToolCall::DraftAutomation { template, lang } => {
                let r = st.automation.create_from_template(template, lang);
                st.audit.record(
                    "assistant.action",
                    "automationDraft",
                    if r.is_ok() { "ok" } else { "refused" },
                );
                let w = r.map_err(|_| HostError::Failed)?;
                Ok(vec![
                    row("asl.r.done", "asl.act.automationDraft"),
                    lit("", short(&w.name, 80)),
                ])
            }
            ToolCall::PrepareAutomationRun { workflow_id } => {
                let r = st.automation.run(workflow_id);
                st.audit.record(
                    "assistant.action",
                    "automationRun",
                    if r.is_ok() { "ok" } else { "refused" },
                );
                let run = r.map_err(|e| match e {
                    s_automation::EngineError::NotFound => HostError::NotFound,
                    s_automation::EngineError::Busy => HostError::Busy,
                    _ => HostError::Failed,
                })?;
                Ok(vec![
                    row("asl.r.done", "asl.act.automation"),
                    lit("run", run),
                ])
            }
            ToolCall::StartFocus {
                minutes,
                project_id,
            } => {
                use s_activity::model::{Mode, StartInput};
                let input = StartInput {
                    mode: if minutes.is_some() {
                        Mode::Custom
                    } else {
                        Mode::Open
                    },
                    work_min: *minutes,
                    break_min: None,
                    project_id: project_id.clone(),
                    workspace_id: None,
                    plan_id: None,
                    note: None,
                };
                let r = st.activity.start_focus(&input);
                st.audit.record(
                    "assistant.action",
                    "focusStart",
                    if r.is_ok() { "ok" } else { "refused" },
                );
                r.map_err(|e| match e {
                    s_activity::ActError::Busy => HostError::Busy,
                    _ => HostError::Failed,
                })?;
                crate::activity_cmd::notify_focus(&self.app);
                done("asl.act.focusStart")
            }
            ToolCall::LaunchApplication { app, project_id } => {
                // re-resolved against live state right before the start (fingerprint / scope re-checked in spawn)
                let reg = st.workspaces.registry();
                let t =
                    s_workspaces::launcher::resolve(&reg, &st.projects, app, project_id.as_deref())
                        .map_err(launch_err)?;
                let r = s_workspaces::launcher::spawn(&t, &st.projects);
                st.audit.record(
                    "assistant.action",
                    &format!("launchApp:{}", t.key()),
                    if r.is_ok() { "ok" } else { "refused" },
                );
                let pid = r.map_err(launch_err)?;
                // honest result: the process was started; whether it is still running a moment later is checked,
                // not assumed (a console tool may exit at once, e.g. when it is not signed in)
                std::thread::sleep(std::time::Duration::from_millis(1200));
                let alive = s_window::is_alive(pid);
                Ok(vec![
                    row("asl.r.done", "asl.act.launched"),
                    row(
                        "asl.r.verify",
                        if alive {
                            "asl.v.running"
                        } else {
                            "asl.v.exited"
                        },
                    ),
                ])
            }
            ToolCall::ControlMedia { action } => {
                let m = st.desktop.desk.media();
                let token = m.selected.clone().ok_or(HostError::Changed)?;
                let a = match action {
                    MediaVerb::Play => s_desk::MediaAction::Play,
                    MediaVerb::Pause => s_desk::MediaAction::Pause,
                    MediaVerb::Next => s_desk::MediaAction::Next,
                    MediaVerb::Previous => s_desk::MediaAction::Previous,
                };
                let r = st.desktop.desk.media_control(&token, a);
                st.audit.record(
                    "assistant.action",
                    "media",
                    if r.is_ok() { "ok" } else { "refused" },
                );
                r.map_err(|e| match e {
                    s_desk::DeskError::StaleSession => HostError::Changed,
                    s_desk::DeskError::Unavailable => HostError::Unavailable,
                    _ => HostError::Failed,
                })?;
                done("asl.act.media")
            }
            ToolCall::SetSystemVolume { percent, muted } => {
                let d = &st.desktop.desk;
                let mut r = Ok(());
                if let Some(p) = percent {
                    r = d.set_volume(*p);
                }
                if r.is_ok()
                    && let Some(m) = muted
                {
                    r = d.set_mute(*m);
                }
                st.audit.record(
                    "assistant.action",
                    "volume",
                    if r.is_ok() { "ok" } else { "refused" },
                );
                r.map_err(|_| HostError::Unavailable)?;
                done("asl.act.volume")
            }
            ToolCall::PauseFocus | ToolCall::ResumeFocus | ToolCall::StopFocus => {
                let (r, what) = match &p.call {
                    ToolCall::PauseFocus => (st.activity.focus.pause(), "focusPause"),
                    ToolCall::ResumeFocus => (st.activity.focus.resume(), "focusResume"),
                    _ => (st.activity.focus.stop(), "focusStop"),
                };
                st.audit.record(
                    "assistant.action",
                    what,
                    if r.is_ok() { "ok" } else { "refused" },
                );
                r.map_err(|_| HostError::Changed)?;
                crate::activity_cmd::notify_focus(&self.app);
                done(match &p.call {
                    ToolCall::PauseFocus => "asl.act.focusPause",
                    ToolCall::ResumeFocus => "asl.act.focusResume",
                    _ => "asl.act.focusStop",
                })
            }
            _ => Err(HostError::Failed),
        }
    }

    fn discard(&self, p: &Prepared) {
        if crate::control_assistant::is_control(&p.call)
            && let Some(t) = &p.engine_token
        {
            crate::control_assistant::discard(&self.app, t);
        }
        if let (ToolCall::PrepareWorkspacePlan { .. }, Some(t)) = (&p.call, &p.engine_token) {
            self.actions.workspace_discard(t);
        }
    }

    fn find_memories(&self, query: &str) -> Vec<Named> {
        crate::intel_assistant::find(&self.app, query)
    }
    fn projects(&self) -> Vec<Named> {
        let Ok(st) = self.st() else { return vec![] };
        st.projects
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.hidden)
            .map(|p| Named {
                id: p.id,
                name: p.name,
            })
            .collect()
    }
    fn workspaces(&self) -> Vec<Named> {
        let Ok(st) = self.st() else { return vec![] };
        st.workspaces
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !w.archived)
            .map(|w| Named {
                id: w.id,
                name: w.name,
            })
            .collect()
    }
    fn workflows(&self) -> Vec<Named> {
        let Ok(st) = self.st() else { return vec![] };
        st.automation
            .list()
            .into_iter()
            .map(|w| Named {
                id: w.id,
                name: w.name,
            })
            .collect()
    }
    fn apps(&self) -> Vec<Named> {
        let Ok(st) = self.st() else { return vec![] };
        let reg = st.workspaces.registry();
        let mut out = Vec::new();
        for (key, label, _) in s_workspaces::launcher::launchable(&reg) {
            for a in app_aliases(&key) {
                out.push(Named {
                    id: key.clone(),
                    name: (*a).to_owned(),
                });
            }
            out.push(Named {
                id: key,
                name: label,
            });
        }
        out
    }
    fn workspace_for_project(&self, project_id: &str) -> Option<String> {
        let st = self.st().ok()?;
        let ws: Vec<_> = st
            .workspaces
            .list()
            .ok()?
            .into_iter()
            .filter(|w| !w.archived && w.project.as_ref().is_some_and(|l| l.id == project_id))
            .collect();
        (ws.len() == 1).then(|| ws[0].id.clone())
    }
    fn hardware(&self) -> Option<HardwareHint> {
        #[cfg(windows)]
        {
            use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
            let mut ms = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            let ok = unsafe { GlobalMemoryStatusEx(&mut ms) }.is_ok();
            let gpu = self
                .app
                .try_state::<AppState>()
                .and_then(|st| st.system.cached_frames().inventory)
                .and_then(|i| {
                    i.gpus
                        .into_iter()
                        .max_by(|a, b| a.dedicated_bytes.total_cmp(&b.dedicated_bytes))
                });
            Some(HardwareHint {
                ram_gb: ok.then(|| (ms.ullTotalPhys as f64 / 1_073_741_824.0).round()),
                // the inventory S already holds (Phase 03): nothing is sampled for this; unknown until it was read once
                gpu: gpu.as_ref().map(|g| g.name.clone()),
                vram_gb: gpu
                    .filter(|g| g.dedicated_bytes > 0.0)
                    .map(|g| (g.dedicated_bytes / 1_073_741_824.0 * 10.0).round() / 10.0),
            })
        }
        #[cfg(not(windows))]
        None
    }
}

/// Build the engine: Credential Manager (isolated target names in test mode), WinHTTP for HTTPS, Ollama on the
/// fixed loopback port (tests may point it at a synthetic local server).
pub fn build(app: &AppHandle, db: Option<Arc<s_persistence::Db>>, test: bool) -> Arc<Assistant> {
    let test_key = if test {
        std::env::var(crate::datadir::ENV).ok()
    } else {
        None
    };
    let port = if test {
        std::env::var("S_TEST_OLLAMA_PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .filter(|p| *p >= 1024)
            .unwrap_or(s_ai::ollama::PORT)
    } else {
        s_ai::ollama::PORT
    };
    let secrets: Box<dyn s_assistant::cred::SecretStore> =
        Box::new(s_assistant::cred::WinCred::new(test_key.as_deref()));
    let https: Arc<dyn s_assistant::net::Transport> = Arc::new(s_assistant::net::WinHttp::new());
    let a = Assistant::new(db, secrets, https, port);
    a.set_host(Arc::new(ShellAssistantHost::new(app.clone(), test)));
    let h = app.clone();
    a.on_event(Box::new(move |e| {
        use tauri::Emitter;
        let _ = h.emit(EV_ASSISTANT, e);
    }));
    a
}

/// Spoken names of known applications (Turkish / English); custom apps use their own label.
fn app_aliases(key: &str) -> &'static [&'static str] {
    match key {
        "k:claudeCli" => &["Claude", "Claude Code"],
        "k:codexCli" => &["Codex"],
        "k:vsCode" => &["VS Code", "VSCode", "Visual Studio Code"],
        "k:visualStudio" => &["Visual Studio"],
        "k:chrome" => &["Chrome", "Google Chrome"],
        "k:edge" => &["Edge", "Microsoft Edge"],
        "k:firefox" => &["Firefox"],
        "k:terminal" => &["Terminal", "Windows Terminal", "Terminali"],
        "k:explorer" => &["Explorer", "Dosya Gezgini", "File Explorer"],
        "k:unityHub" => &["Unity Hub", "Unity"],
        "k:notepadPlusPlus" => &["Notepad++"],
        "k:jetBrains" => &["JetBrains", "Rider", "IntelliJ"],
        _ => &[],
    }
}

fn launch_err(r: s_workspaces::launcher::Refusal) -> HostError {
    use s_workspaces::launcher::Refusal as R;
    match r {
        R::UnknownApp | R::ProjectMissing => HostError::NotFound,
        R::NotInstalled => HostError::Unavailable,
        R::Changed => HostError::Changed,
        R::NoProjectTool => HostError::Forbidden,
        R::Failed => HostError::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automation_templates_are_the_engines_own() {
        assert_eq!(
            s_assistant::tools::AUTOMATION_TEMPLATES,
            s_automation::templates::IDS
        );
    }

    #[test]
    fn errors_map_to_safe_keys_and_codes() {
        let e = map(AsstError::Confirm);
        assert_eq!(e.code, ErrorCode::ConfirmationInvalid);
        assert_eq!(e.message_key, "asl.err.approval");
        assert_eq!(
            map(AsstError::Invalid("text")).code,
            ErrorCode::InvalidInput
        );
        assert_eq!(
            map(AsstError::Provider("asl.err.auth")).message_key,
            "asl.err.auth"
        );
        assert_eq!(map(AsstError::NotFound).code, ErrorCode::NotFound);
    }

    #[test]
    fn inputs_are_strict() {
        // unknown fields are rejected before reaching the engine
        assert!(serde_json::from_value::<SettingsPatch>(json!({"apiKey": "sk-x"})).is_err());
        assert!(serde_json::from_value::<SendInput>(json!({"text": "x", "lang": "tr", "ephemeral": false,
            "context": {"projectId": null, "documents": [], "kinds": []}, "conversationId": null, "tool": "run_shell"})).is_err());
        assert!(serde_json::from_value::<ProviderId>(json!("shell")).is_err());
        assert!(serde_json::from_value::<ContextKind>(json!("files")).is_err());
    }

    #[test]
    fn week_range_starts_at_a_local_midnight_six_days_back() {
        let (f, t, d) = range_bounds(Range::Week);
        assert!(
            d.is_none() && t - f > 6.0 * 86_400_000.0 && t - f <= 7.0 * 86_400_000.0 + 3_600_000.0
        );
        let (f, t, d) = range_bounds(Range::Today);
        assert!(d.is_some() && t >= f && t - f <= 86_400_000.0 + 3_600_000.0);
    }
}
