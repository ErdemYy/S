//! Phase 22: what the S Assistant may do with the Developer Hub (ADR-0033). It reads S's own summaries, opens an empty
//! terminal after a card, and starts a run profile the user has already confirmed. It has no way to write into a
//! terminal, to name a program or to pass arguments, and a model can call none of these tools.
use crate::assistant_cmd::row;
use crate::state::{AppState, lock};
use s_assistant::host::{HostError, ToolData};
use s_assistant::model::{ContextKind, Row};
use s_assistant::tools::ToolCall;
use s_core::{ErrorCode, SError};
use s_developer::runs::{Origin, Profile, RunInfo, RunKind};
use s_developer::shells::ShellRequest;
use s_developer::tools::ToolState;
use s_terminal::ShellKind;
use serde_json::json;
use tauri::{AppHandle, Manager};

fn lit(k: impl Into<String>, v: impl Into<String>) -> Row {
    Row {
        k: k.into(),
        v: v.into(),
        literal: true,
    }
}
fn herr(e: SError) -> HostError {
    match e.code {
        ErrorCode::NotFound => HostError::NotFound,
        ErrorCode::Forbidden => HostError::Forbidden,
        ErrorCode::Unavailable => HostError::Unavailable,
        _ => HostError::Failed,
    }
}

pub fn is_dev(call: &ToolCall) -> bool {
    matches!(
        call,
        ToolCall::GetDeveloperStatus { .. }
            | ToolCall::OpenTerminal { .. }
            | ToolCall::RunDevProfile { .. }
    )
}
pub fn module(call: &ToolCall) -> &'static str {
    if matches!(call, ToolCall::OpenTerminal { .. }) {
        "terminal"
    } else {
        "developer"
    }
}

pub fn read(app: &AppHandle, call: &ToolCall) -> Option<Result<ToolData, HostError>> {
    let ToolCall::GetDeveloperStatus { topic } = call else {
        return None;
    };
    let st = app.state::<AppState>();
    Some(rows(&st, topic).map(|rows| ToolData {
        value: json!({"topic": topic, "rows": rows.len()}),
        rows,
        sources: vec![],
        category: ContextKind::Projects,
        untrusted: false,
    }))
}

fn rows(st: &AppState, topic: &str) -> Result<Vec<Row>, HostError> {
    let sys = s_core::prefs::system(&lock(&st.prefs));
    let mut out: Vec<Row> = match topic {
        "ports" => {
            if !sys.ports {
                return Err(HostError::Unavailable);
            }
            st.developer
                .ports(st.terminal.owned())
                .ok_or(HostError::Unavailable)?
                .into_iter()
                .filter(|p| p.proto == "tcp")
                .take(20)
                .map(|p| {
                    lit(
                        format!(":{}", p.port),
                        p.process.unwrap_or_else(|| format!("PID {}", p.pid)),
                    )
                })
                .collect()
        }
        "docker" => {
            if !sys.docker {
                return Err(HostError::Unavailable);
            }
            let d = st.developer.docker().overview();
            if d.state != "running" {
                return Ok(vec![row("asl.r.docker", format!("dev.dk.{}", d.state))]);
            }
            d.containers
                .into_iter()
                .take(20)
                .map(|c| lit(c.name, c.state))
                .collect()
        }
        "runs" => {
            let l = st.developer.runs(None);
            l.live.iter().chain(&l.results).take(6).map(line).collect()
        }
        _ => st
            .developer
            .tools(false)
            .into_iter()
            .filter(|t| t.state == ToolState::Installed)
            .map(|t| lit(t.name, t.version.unwrap_or_default()))
            .collect(),
    };
    if out.is_empty() {
        out.push(row("asl.r.devNone", ""));
    }
    Ok(out)
}
/// Profile name → state and, only when the tool reported them, counts.
fn line(r: &RunInfo) -> Row {
    let state = serde_json::to_value(r.state)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    row(&r.name, format!("dev.rs.{state}"))
}

fn kind(k: &str) -> RunKind {
    match k {
        "build" => RunKind::Build,
        "service" => RunKind::Service,
        _ => RunKind::Test,
    }
}
fn profile(st: &AppState, project: &str, k: &str) -> Result<Profile, HostError> {
    let mut v: Vec<_> = st
        .developer
        .runs(Some(project))
        .profiles
        .into_iter()
        .filter(|p| p.input.kind == kind(k))
        .collect();
    match v.len() {
        0 => Err(HostError::NotFound),
        1 => Ok(v.remove(0)),
        _ => Err(HostError::Ambiguous),
    }
}
fn shell(st: &AppState) -> Result<ShellKind, HostError> {
    let have = st.developer.shells(&[]);
    [ShellKind::Pwsh, ShellKind::PowerShell, ShellKind::Cmd]
        .into_iter()
        .find(|k| have.iter().any(|o| o.shell == *k && o.available))
        .ok_or(HostError::Unavailable)
}

/// title, rows, warnings, what exactly `apply` will use
type Prepared = (String, Vec<Row>, Vec<String>, Option<String>);
pub fn prepare(app: &AppHandle, call: &ToolCall) -> Result<Prepared, HostError> {
    let st = app.state::<AppState>();
    match call {
        ToolCall::OpenTerminal { project_id } => {
            let mut rows = vec![lit(s_developer::shells::label(shell(&st)?), "")];
            if let Some(id) = project_id {
                let p = st.projects.get(id).map_err(|_| HostError::NotFound)?;
                rows.push(row("asl.r.project", p.summary.name));
            }
            Ok((
                "S Terminal".into(),
                rows,
                vec!["asl.w.terminal".into()],
                None,
            ))
        }
        ToolCall::RunDevProfile { project_id, kind } => {
            let p = profile(&st, project_id, kind)?;
            // only a start the user has confirmed in the Developer Hub, unchanged since
            st.developer
                .ready(&p.id)
                .map_err(|_| HostError::Forbidden)?;
            let project = st
                .projects
                .get(project_id)
                .map_err(|_| HostError::NotFound)?;
            let rows = vec![
                row("asl.r.project", project.summary.name),
                lit(
                    s_developer::tools::name(p.input.tool),
                    p.input.args.join(" "),
                ),
            ];
            Ok((
                p.input.name.clone(),
                rows,
                vec!["dev.runw.projectCode".into()],
                Some(p.id),
            ))
        }
        _ => Err(HostError::Failed),
    }
}

pub fn apply(
    app: &AppHandle,
    call: &ToolCall,
    target: Option<&str>,
) -> Result<Vec<Row>, HostError> {
    let st = app.state::<AppState>();
    match call {
        ToolCall::OpenTerminal { project_id } => {
            let r = ShellRequest {
                shell: shell(&st)?,
                project_id: project_id.clone(),
                distro: None,
                venv: None,
            };
            let t = crate::terminal_cmd::open(&st, &r, 100, 30).map_err(herr)?;
            crate::terminal_cmd::show(app, Some(t.id));
            Ok(vec![lit("S Terminal", t.title)])
        }
        ToolCall::RunDevProfile { .. } => {
            let id = target.ok_or(HostError::Changed)?;
            let r = st
                .developer
                .run_approved(id, Origin::Assistant)
                .map_err(herr)?;
            Ok(vec![line(&r)])
        }
        _ => Err(HostError::Failed),
    }
}
