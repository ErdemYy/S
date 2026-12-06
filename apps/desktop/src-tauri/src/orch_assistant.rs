//! Phase 15: the S Assistant's AI task tools, bridged to the orchestrator (ADR-0025). Creating and running are two
//! permissions: the Assistant's approval card only creates a read-only DRAFT (`Origin::Assistant`); the task runs
//! only after the user approves an execution plan in the AI Task Studio, which says the Assistant proposed it.
//! The cancel tool is user-only and graceful (queued → never starts; running → Ctrl+C).
use crate::state::AppState;
use s_ai::model::ProviderId;
use s_assistant::host::{HostError, ToolData};
use s_assistant::model::{ContextKind, Row};
use s_assistant::tools::ToolCall;
use s_orchestrator::{Draft, Gate, OrchError, Origin, Scope, TaskState, TaskType};
use serde_json::json;
use tauri::{AppHandle, Manager};

fn row(k: &str, v: impl Into<String>) -> Row {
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

fn herr(e: OrchError) -> HostError {
    match e {
        OrchError::NotFound => HostError::NotFound,
        OrchError::NotAllowed(_) => HostError::Forbidden,
        OrchError::Unsupported(_) | OrchError::Limit(_) => HostError::Unavailable,
        OrchError::Stale | OrchError::Token | OrchError::Expired => HostError::Changed,
        _ => HostError::Failed,
    }
}

fn provider(p: &str) -> Option<ProviderId> {
    match p {
        "claude" => Some(ProviderId::Claude),
        "codex" => Some(ProviderId::Codex),
        _ => None,
    }
}

fn task_type(t: &str) -> TaskType {
    serde_json::from_value(json!(t)).unwrap_or(TaskType::General)
}

pub fn is_orch(call: &ToolCall) -> bool {
    matches!(
        call,
        ToolCall::GetAiTasks | ToolCall::DraftAiTask { .. } | ToolCall::CancelAiTask { .. }
    )
}

pub fn read(app: &AppHandle, call: &ToolCall) -> Option<Result<ToolData, HostError>> {
    if !matches!(call, ToolCall::GetAiTasks) {
        return None;
    }
    let st = app.state::<AppState>();
    let ov = st.orch.overview();
    let project = |id: &Option<String>| {
        id.as_deref()
            .and_then(|p| st.projects.get(p).ok())
            .map(|p| p.summary.name)
    };
    let shown: Vec<_> = ov
        .tasks
        .iter()
        .filter(|t| {
            !t.state.finished()
                || t.ended_at
                    .is_some_and(|e| e > s_persistence::now_ms() as f64 - 86_400_000.0)
        })
        .take(12)
        .collect();
    let value = json!({
        "tasks": shown.iter().map(|t| json!({
            "id": t.id, "title": t.title, "provider": t.provider, "state": t.state, "project": project(&t.project_id),
            "department": t.dept, "waiting": t.waiting, "error": t.error, "startedAt": t.started_at, "endedAt": t.ended_at,
        })).collect::<Vec<_>>(),
        "active": ov.active, "awaitingApproval": ov.awaiting_approval, "paused": ov.paused,
        "note": "states come from S's own process supervision; a provider's text is never verification",
    });
    let rows = if shown.is_empty() {
        vec![row("asl.r.aiTasks", "0")]
    } else {
        shown
            .iter()
            .map(|t| {
                lit(
                    t.title.chars().take(60).collect::<String>(),
                    format!("ot.st.{}", t.state.as_str()),
                )
            })
            .collect()
    };
    Some(Ok(ToolData {
        value,
        rows,
        sources: Vec::new(),
        category: ContextKind::Ai,
        untrusted: false,
    }))
}

/// Resolve a controlled AI task tool against live state: (title, rows, warnings).
pub fn prepare(
    app: &AppHandle,
    call: &ToolCall,
) -> Result<(String, Vec<Row>, Vec<String>), HostError> {
    let st = app.state::<AppState>();
    match call {
        ToolCall::DraftAiTask {
            provider: p,
            project_id,
            task_type: ty,
            title,
            instructions,
        } => {
            let pid = provider(p).ok_or(HostError::Forbidden)?;
            let caps = st.orch.overview().providers;
            let c = caps
                .iter()
                .find(|c| c.provider == pid)
                .ok_or(HostError::Unavailable)?;
            if !c.dispatch {
                return Err(HostError::Unavailable);
            }
            let mut rows = vec![lit(c.name.clone(), "")];
            if let Some(id) = project_id {
                let pr = st.projects.get(id).map_err(|_| HostError::NotFound)?;
                rows.push(row("asl.r.project", pr.summary.name));
            }
            rows.push(row("asl.r.taskType", format!("ot.ty.{ty}")));
            rows.push(row("asl.r.access", "ot.sc.readOnly"));
            rows.push(lit("", instructions.chars().take(600).collect::<String>()));
            Ok((
                title.chars().take(80).collect(),
                rows,
                vec!["asl.w.aiDraftOnly".into(), "asl.w.aiUsage".into()],
            ))
        }
        ToolCall::CancelAiTask { task_id } => {
            let t = target(&st, task_id.as_deref())?;
            Ok((
                t.title.chars().take(80).collect(),
                vec![row("asl.r.state", format!("ot.st.{}", t.state.as_str()))],
                vec!["asl.w.aiCancelGraceful".into()],
            ))
        }
        _ => Err(HostError::Failed),
    }
}

fn target(st: &AppState, id: Option<&str>) -> Result<s_orchestrator::Task, HostError> {
    let open = st.orch.open_tasks();
    let cancellable = |t: &s_orchestrator::Task| {
        !t.cancel_requested
            && !matches!(t.state, TaskState::AwaitingApproval)
            && !t.state.finished()
    };
    match id {
        Some(id) => open
            .into_iter()
            .find(|t| t.id == id && cancellable(t))
            .ok_or(HostError::NotFound),
        None => {
            let mut c: Vec<_> = open.into_iter().filter(cancellable).collect();
            // exactly one: never a guess between several running tasks
            if c.len() == 1 {
                Ok(c.remove(0))
            } else if c.is_empty() {
                Err(HostError::NotFound)
            } else {
                Err(HostError::Busy)
            }
        }
    }
}

pub fn apply(app: &AppHandle, call: &ToolCall) -> Result<Vec<Row>, HostError> {
    let st = app.state::<AppState>();
    match call {
        ToolCall::DraftAiTask {
            provider: p,
            project_id,
            task_type: ty,
            title,
            instructions,
        } => {
            let d = Draft {
                id: None,
                title: title.clone(),
                objective: String::new(),
                instructions: instructions.clone(),
                provider: provider(p).ok_or(HostError::Forbidden)?,
                agent_id: None,
                model: None,
                project_id: project_id.clone(),
                dept: None,
                task_type: task_type(ty),
                scope: Scope::ReadOnly,
                deps: Vec::new(),
                gate: Gate::Auto,
                max_minutes: 0,
            };
            let t = st.orch.save_draft(d, Origin::Assistant).map_err(herr)?;
            st.audit.record("assistant.action", "aiTaskDraft", "ok");
            Ok(vec![
                row("asl.act.aiTaskDraft", ""),
                lit(t.title, format!("#/ai/tasks/{}", t.id)),
            ])
        }
        ToolCall::CancelAiTask { task_id } => {
            let t = target(&st, task_id.as_deref())?;
            let r = st.orch.cancel(&t.id).map_err(herr);
            st.audit.record(
                "assistant.action",
                "aiTaskCancel",
                if r.is_ok() { "ok" } else { "refused" },
            );
            r?;
            Ok(vec![row("asl.act.aiTaskCancel", "")])
        }
        _ => Err(HostError::Failed),
    }
}
