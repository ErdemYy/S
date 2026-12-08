//! Phase 18: the S Assistant's Personal Intelligence tools, bridged to `s-intelligence` (ADR-0028). They are
//! Local Intelligence only (never offered to or callable by a model). Reads summarise S's own records; the two
//! actions (remember / forget one record) are approval cards. Assistant-originated memories are refused for
//! credentials and every sensitive class (no acknowledgement path from a chat).
use crate::state::AppState;
use s_assistant::host::{HostError, Named, ToolData};
use s_assistant::model::{ContextKind, Row};
use s_assistant::tools::{Range as ARange, ToolCall};
use s_intelligence::model::{Category, MemState, MemoryInput, Origin, Range, Retention};
use s_intelligence::{ErrKind, IntError, Intel, MemFilter};
use serde_json::json;
use std::sync::Arc;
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
fn short(s: &str, n: usize) -> String {
    let mut o: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        o.push('…');
    }
    o
}

fn herr(e: IntError) -> HostError {
    match e.kind {
        ErrKind::NotFound => HostError::NotFound,
        ErrKind::Refused => HostError::Forbidden,
        ErrKind::Off | ErrKind::Limit => HostError::Unavailable,
        ErrKind::Invalid => HostError::Failed,
        ErrKind::Storage => HostError::Failed,
    }
}

pub fn is_intel(call: &ToolCall) -> bool {
    matches!(
        call,
        ToolCall::GetPersonalBriefing
            | ToolCall::GetProjectContinuity { .. }
            | ToolCall::RecallMemories { .. }
            | ToolCall::GetPersonalAnalytics { .. }
            | ToolCall::RememberMemory { .. }
            | ToolCall::ForgetMemory { .. }
    )
}

fn engine(app: &AppHandle) -> Result<Arc<Intel>, HostError> {
    let st = app.try_state::<AppState>().ok_or(HostError::Unavailable)?;
    let i = st.intel().cloned().ok_or(HostError::Unavailable)?;
    if !i.active() {
        return Err(HostError::Unavailable);
    }
    Ok(i)
}

fn data(value: serde_json::Value, rows: Vec<Row>, category: ContextKind) -> ToolData {
    ToolData {
        value,
        rows,
        sources: vec![],
        category,
        untrusted: false,
    }
}

pub fn read(app: &AppHandle, call: &ToolCall) -> Option<Result<ToolData, HostError>> {
    if !is_intel(call)
        || matches!(
            call,
            ToolCall::RememberMemory { .. } | ToolCall::ForgetMemory { .. }
        )
    {
        return None;
    }
    Some(read_inner(app, call))
}

fn read_inner(app: &AppHandle, call: &ToolCall) -> Result<ToolData, HostError> {
    let i = engine(app)?;
    match call {
        ToolCall::GetPersonalBriefing => {
            let b = i.briefing();
            if b.empty {
                return Ok(data(
                    json!({"empty": true}),
                    vec![row("asl.r.briefingEmpty", "")],
                    ContextKind::Activity,
                ));
            }
            let mut rows = vec![];
            if !b.priorities.is_empty() {
                rows.push(row(
                    "asl.r.dayPlans",
                    b.priorities
                        .iter()
                        .filter(|p| p.state == "planned")
                        .count()
                        .to_string(),
                ));
            }
            rows.push(row("asl.r.aiAwaiting", b.ai_awaiting.len().to_string()));
            rows.push(row("asl.r.aiRunning", b.ai_pending.len().to_string()));
            rows.push(row(
                "asl.r.focusToday",
                b.focus_minutes_today
                    .map(|m| m.to_string())
                    .unwrap_or_else(|| "—".into()),
            ));
            for c in b.projects.iter().take(3) {
                rows.push(lit(
                    c.project_name.clone(),
                    format!("asl.cont.{}", c.status),
                ));
            }
            for g in b.goals.iter().take(3) {
                rows.push(lit(
                    short(&g.goal.title, 60),
                    g.percent
                        .map(|p| format!("{p} %"))
                        .unwrap_or_else(|| "—".into()),
                ));
            }
            Ok(data(
                json!({"plans": b.priorities.len(), "aiAwaiting": b.ai_awaiting.len(), "aiRunning": b.ai_pending.len(),
                    "focusMinutesToday": b.focus_minutes_today, "projects": b.projects.len(), "goals": b.goals.len()}),
                rows,
                ContextKind::Activity,
            ))
        }
        ToolCall::GetProjectContinuity {
            project_id: Some(id),
        } => {
            let c = i.continuity(id).map_err(herr)?;
            let mut rows = vec![row("asl.r.status", format!("asl.cont.{}", c.status))];
            if let Some(g) = &c.git {
                rows.push(row(
                    "asl.r.branch",
                    g.branch.clone().unwrap_or_else(|| "—".into()),
                ));
                rows.push(row("asl.r.changes", g.changed.to_string()));
            }
            for s in c.plan.iter().take(6) {
                rows.push(lit(
                    short(&s.text, 80),
                    format!("asl.step.{}", s.key.trim_start_matches("int.step.")),
                ));
            }
            if c.plan.is_empty() {
                rows.push(row("asl.r.noOpenItems", ""));
            }
            Ok(data(
                json!({"status": c.status, "steps": c.plan.len()}),
                rows,
                ContextKind::Projects,
            ))
        }
        ToolCall::GetProjectContinuity { project_id: None } => {
            let list = i.continuity_list(5);
            let rows = if list.is_empty() {
                vec![row("asl.r.noContinuity", "")]
            } else {
                list.iter()
                    .map(|c| lit(c.project_name.clone(), format!("asl.cont.{}", c.status)))
                    .collect()
            };
            Ok(data(
                json!({"projects": list.len()}),
                rows,
                ContextKind::Projects,
            ))
        }
        ToolCall::RecallMemories {
            project_id,
            about_me,
        } => {
            let mut v = i.recall(project_id.as_deref(), None, 12);
            if *about_me {
                v.retain(|m| m.memory.project_id.is_none());
            }
            let rows = if v.is_empty() {
                vec![row("asl.r.noMemories", "")]
            } else {
                v.iter()
                    .map(|m| {
                        lit(
                            short(&m.memory.content, 120),
                            format!("asl.cat.{}", m.memory.category.key()),
                        )
                    })
                    .collect()
            };
            Ok(data(json!({"count": v.len()}), rows, ContextKind::Activity))
        }
        ToolCall::GetPersonalAnalytics { range } => {
            let a = i.analytics(match range {
                ARange::Today => Range::Day,
                ARange::Week => Range::Week,
            });
            let mut rows = vec![];
            if a.insufficient {
                rows.push(row("asl.r.insufficient", ""));
            }
            rows.push(row("asl.r.observedHours", format!("{}", a.observed_hours)));
            rows.push(row("asl.r.focusMin", a.focus_minutes.to_string()));
            for p in a.by_project.iter().take(6) {
                rows.push(lit(
                    p.name.clone().unwrap_or_else(|| "—".into()),
                    format!("{} min", p.minutes),
                ));
            }
            Ok(data(
                json!({"insufficient": a.insufficient, "focusMinutes": a.focus_minutes, "projects": a.by_project.len()}),
                rows,
                ContextKind::Activity,
            ))
        }
        _ => Err(HostError::Failed),
    }
}

/// (title, rows, warnings) for an approval card; nothing is stored here.
pub fn prepare(
    app: &AppHandle,
    call: &ToolCall,
) -> Result<(String, Vec<Row>, Vec<String>), HostError> {
    let i = engine(app)?;
    match call {
        ToolCall::RememberMemory {
            content,
            category,
            project_id,
        } => {
            let cat = Category::parse(category).ok_or(HostError::Failed)?;
            if let Some(k) = s_intelligence::guard::sensitive(content) {
                let _ = k;
                return Err(HostError::Forbidden);
            }
            let mut rows = vec![
                row("asl.r.memory", content.clone()),
                row("asl.r.category", format!("asl.cat.{}", cat.key())),
            ];
            if let Some(p) = project_id {
                let name = app
                    .state::<AppState>()
                    .projects
                    .get(p)
                    .map_err(|_| HostError::NotFound)?
                    .summary
                    .name;
                rows.push(row("asl.r.project", name));
            }
            let mut warnings = vec![];
            if s_intelligence::guard::instruction_like(content) {
                warnings.push("asl.w.instructionLike".into());
            }
            let _ = i;
            Ok((short(content, 60), rows, warnings))
        }
        ToolCall::ForgetMemory { memory_id } => {
            let m = i
                .list(&MemFilter {
                    state: Some(MemState::Active),
                    include_disabled: true,
                    limit: 500,
                    ..Default::default()
                })
                .into_iter()
                .find(|v| &v.memory.id == memory_id)
                .ok_or(HostError::NotFound)?;
            Ok((
                short(&m.memory.content, 60),
                vec![
                    row("asl.r.memory", m.memory.content.clone()),
                    row(
                        "asl.r.category",
                        format!("asl.cat.{}", m.memory.category.key()),
                    ),
                ],
                vec!["asl.w.forgetOnlyS".into()],
            ))
        }
        _ => Err(HostError::Failed),
    }
}

pub fn apply(app: &AppHandle, call: &ToolCall) -> Result<Vec<Row>, HostError> {
    let i = engine(app)?;
    let r = match call {
        ToolCall::RememberMemory {
            content,
            category,
            project_id,
        } => {
            let category = Category::parse(category).ok_or(HostError::Failed)?;
            let m = i
                .create(
                    MemoryInput {
                        category,
                        content: content.clone(),
                        project_id: project_id.clone(),
                        source_ref: None,
                        pinned: false,
                        assistant_use: true,
                        retention: Retention::Keep,
                    },
                    Origin::Assistant,
                    false,
                )
                .map_err(herr)?;
            vec![row("asl.r.remembered", short(&m.content, 80))]
        }
        ToolCall::ForgetMemory { memory_id } => {
            i.remove(memory_id).map_err(herr)?;
            vec![row("asl.r.forgotten", "")]
        }
        _ => return Err(HostError::Failed),
    };
    if let Some(st) = app.try_state::<AppState>() {
        // audit: the action only — never the memory text
        st.audit.record(
            "assistant.action",
            &format!("intel:{}", call.spec().name),
            "ok",
        );
    }
    Ok(r)
}

/// "forget …": the user's approved memories whose text matches every word (id + short excerpt).
pub fn find(app: &AppHandle, query: &str) -> Vec<Named> {
    let Ok(i) = engine(app) else { return vec![] };
    i.list(&MemFilter {
        query: Some(query.into()),
        state: Some(MemState::Active),
        include_disabled: true,
        limit: 50,
        ..Default::default()
    })
    .into_iter()
    .filter(|v| {
        let toks = s_intelligence::guard::tokens(query);
        let f = s_intelligence::guard::fold(&v.memory.content);
        let words: Vec<&str> = f.split(' ').collect();
        toks.iter().all(|t| {
            words
                .iter()
                .any(|w| s_intelligence::guard::word_match(w, t))
        })
    })
    .take(8)
    .map(|v| Named {
        id: v.memory.id,
        name: short(&v.memory.content, 80),
    })
    .collect()
}
