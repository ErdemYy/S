//! Phase 18 IPC shell for Personal Intelligence (`s-intelligence`, ADR-0028). Main window only. The engine reads the
//! rest of S through `ShellIntelSource`, which uses only the existing engines and their boundaries (registered
//! projects + vetted git, the Timeline / Focus store, S-orchestrated AI tasks, workflows, workspaces, granted
//! Knowledge records, the cached health alerts). Nothing here scans the disk, reads document text, the clipboard, the
//! microphone, terminals or another app's data, and nothing runs in the background.
//! Risk labels (`commands::COMMAND_RISK`): READ_ONLY (get/list/preview), LOW_RISK (settings, profile, memory and goal
//! edits the user makes on screen, dismiss), CONFIRMATION_REQUIRED (plan/execute clear: previewed, single-use token).
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::AppState;
use s_core::{ErrorCode, SError};
use s_intelligence::model::*;
use s_intelligence::source::{
    AiTask, DayPlan, Event, IntelSource, ProjectInfo, RefState, Session, Timeline, Workflow,
};
use s_intelligence::{ErrKind, IntError, Intel, MemFilter};
use s_persistence::Db;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

fn sval<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub struct ShellIntelSource {
    app: AppHandle,
}

impl ShellIntelSource {
    fn st(&self) -> Option<State<'_, AppState>> {
        self.app.try_state::<AppState>()
    }
}

impl IntelSource for ShellIntelSource {
    fn projects(&self) -> Vec<ProjectInfo> {
        let Some(st) = self.st() else { return vec![] };
        st.projects
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.hidden)
            .map(|p| ProjectInfo {
                id: p.id,
                name: p.name,
            })
            .collect()
    }
    fn git(&self, project_id: &str) -> Option<GitBrief> {
        let st = self.st()?;
        // cached vetted read (no fetch, fixed-argument git.exe behind `vet_repo`, ADR-0014)
        let g = st.projects.git(project_id, false).ok()?;
        let changed = match (g.staged, g.unstaged, g.untracked, g.conflicted) {
            (Some(a), Some(b), Some(c), Some(d)) => a + b + c + d,
            _ => {
                return g.branch.as_ref().map(|_| GitBrief {
                    branch: g.branch.clone(),
                    changed: 0,
                    ahead: g.ahead,
                    behind: g.behind,
                    at: g.at,
                });
            }
        };
        Some(GitBrief {
            branch: g.branch,
            changed,
            ahead: g.ahead,
            behind: g.behind,
            at: g.at,
        })
    }
    fn timeline(&self, from: f64, to: f64) -> Option<Timeline> {
        let st = self.st()?;
        let r = st
            .activity
            .timeline(&s_activity::model::TimelineQuery {
                from,
                to,
                kinds: vec![],
                project_id: None,
                workspace_id: None,
                text: None,
                limit: 5000,
            })
            .ok()?;
        Some(Timeline {
            events: r
                .events
                .into_iter()
                .map(|e| Event {
                    lane: sval(&e.kind),
                    event: e.event,
                    start: e.start,
                    end: e.end,
                    project_id: e.project_id,
                    workspace_id: e.workspace_id,
                    subject: e.subject,
                    state: e.state,
                })
                .collect(),
            coverage: r.coverage.into_iter().map(|s| (s.start, s.end)).collect(),
        })
    }
    fn sessions(&self, from: f64, to: f64) -> Vec<Session> {
        let Some(st) = self.st() else { return vec![] };
        st.activity
            .sessions(&s_activity::model::SessionQuery {
                from,
                to,
                project_id: None,
                limit: 500,
            })
            .unwrap_or_default()
            .into_iter()
            .map(|s| Session {
                id: s.id,
                project_id: s.project_id,
                started_at: s.started_at,
                active_ms: s.active_ms,
                planned_ms: s.planned_ms,
                state: s.state,
            })
            .collect()
    }
    fn day_plan(&self) -> Vec<DayPlan> {
        let Some(st) = self.st() else { return vec![] };
        let z = s_automation::sched::system_zone();
        let l = z.to_local(s_persistence::now_ms() as f64);
        let day = format!("{:04}-{:02}-{:02}", l.y, l.m, l.d);
        st.activity
            .plans(&day)
            .unwrap_or_default()
            .into_iter()
            .map(|p| DayPlan {
                title: p.title,
                planned_min: p.planned_min,
                state: p.state.as_str().into(),
                project_id: p.project_id,
            })
            .collect()
    }
    fn focus_goal(&self) -> Option<u32> {
        self.st().map(|st| st.activity.daily_goal())
    }
    fn focus_now(&self) -> Option<String> {
        let st = self.st()?;
        let f = st.activity.focus.status();
        let s = sval(&f.state);
        matches!(s.as_str(), "running" | "paused" | "break").then_some(s)
    }
    fn ai_tasks(&self) -> Vec<AiTask> {
        let Some(st) = self.st() else { return vec![] };
        st.orch
            .overview()
            .tasks
            .into_iter()
            .map(|t| AiTask {
                id: t.id,
                title: t.title,
                provider: sval(&t.provider),
                project_id: t.project_id,
                state: t.state.as_str().into(),
                review: t.review.as_ref().map(sval),
                created_at: t.created_at,
                updated_at: t.updated_at,
            })
            .collect()
    }
    fn workflows(&self) -> Vec<Workflow> {
        let Some(st) = self.st() else { return vec![] };
        st.automation
            .list()
            .into_iter()
            .map(|w| Workflow {
                id: w.id,
                name: w.name,
                enabled: w.enabled,
            })
            .collect()
    }
    fn workspaces(&self) -> Vec<ProjectInfo> {
        let Some(st) = self.st() else { return vec![] };
        st.workspaces
            .list()
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !w.archived)
            .map(|w| ProjectInfo {
                id: w.id,
                name: w.name,
            })
            .collect()
    }
    fn alerts(&self) -> Vec<String> {
        let Some(st) = self.st() else { return vec![] };
        st.system
            .active_alerts()
            .unwrap_or_default()
            .into_iter()
            .map(|(_, rule)| rule)
            .take(5)
            .collect()
    }
    fn ref_state(&self, kind: &str, id: &str) -> RefState {
        let Some(st) = self.st() else {
            return RefState::Unknown;
        };
        let gone = |found: bool| if found { RefState::Ok } else { RefState::Gone };
        match kind {
            "project" => gone(st.projects.get(id).is_ok_and(|p| !p.summary.hidden)),
            "workspace" => gone(st.workspaces.get(id).is_ok()),
            "automation" => gone(st.automation.get(id).is_ok()),
            "aiTask" => gone(st.orch.task(id).is_some()),
            "knowledge" => {
                // ids: src:N (a granted source), note:N, doc:N; a withdrawn source or a removed record is Gone
                let (k, n) = id.split_once(':').unwrap_or(("", ""));
                let Ok(n) = n.parse::<i64>() else {
                    return RefState::Gone;
                };
                match k {
                    "src" => match st.knowledge.sources() {
                        Ok(v) => gone(v.iter().any(|s| s.id as i64 == n)),
                        Err(_) => RefState::Unknown,
                    },
                    "note" => match st.knowledge.note(n) {
                        Ok(_) => RefState::Ok,
                        Err(s_knowledge::EngineError::NotFound) => RefState::Gone,
                        Err(_) => RefState::Unknown,
                    },
                    "doc" => match st.knowledge.document(n) {
                        Ok(_) => RefState::Ok,
                        Err(s_knowledge::EngineError::NotFound) => RefState::Gone,
                        Err(_) => RefState::Unknown,
                    },
                    _ => RefState::Gone,
                }
            }
            // goal steps and focus records are S's own; their lists are the source of truth
            "report" | "focus" => RefState::Ok,
            _ => RefState::Gone,
        }
    }
    fn utc_offset_min(&self) -> i32 {
        let z = s_automation::sched::system_zone();
        let now = s_persistence::now_ms() as f64;
        let l = z.to_local(now);
        let local_min = l.days() * 1440 + (l.hh * 60 + l.mm) as i64;
        (local_min - (now / 60_000.0).floor() as i64) as i32
    }
}

pub fn build(app: &AppHandle, db: Option<Arc<Db>>) -> Option<Arc<Intel>> {
    let db = db?;
    Some(Arc::new(Intel::new(
        db,
        Arc::new(ShellIntelSource { app: app.clone() }),
    )))
}

fn e(err: IntError) -> SError {
    match err.kind {
        ErrKind::Invalid => SError::invalid(err.key, "input"),
        ErrKind::NotFound => SError::new(ErrorCode::NotFound, err.key),
        ErrKind::Limit | ErrKind::Off => SError::unavailable(err.key),
        ErrKind::Refused => SError::new(ErrorCode::Forbidden, err.key),
        ErrKind::Storage => SError::internal(err.key),
    }
}

fn eng(state: &State<'_, AppState>) -> Result<Arc<Intel>, SError> {
    state
        .intel
        .clone()
        .ok_or_else(|| SError::unavailable("int.err.storage"))
}

async fn run<T: Send + 'static>(
    window: &tauri::Window,
    state: &State<'_, AppState>,
    f: impl FnOnce(&Intel) -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    only(window, &[MAIN])?;
    let i = eng(state)?;
    tauri::async_runtime::spawn_blocking(move || f(&i))
        .await
        .map_err(|_| SError::internal("errors.internal"))?
}

/// A change to personal records: the Atlas snapshot is dropped at once, so a disabled / removed memory or a turned
/// off layer is gone from the graph on the next view (Phase 19 permission revocation).
async fn run_mut<T: Send + 'static>(
    window: &tauri::Window,
    state: &State<'_, AppState>,
    f: impl FnOnce(&Intel) -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    let r = run(window, state, f).await;
    state.atlas.invalidate();
    r
}

fn check_text(s: &str, max: usize, field: &str) -> Result<(), SError> {
    if s.chars().count() > max {
        return Err(SError::invalid("errors.input.too_long", field));
    }
    // control characters are refused at the boundary (not silently stripped); line breaks and tabs are text
    if s.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t' | '\r'))
    {
        return Err(SError::invalid("errors.input.not_allowed", field));
    }
    Ok(())
}
fn check_pid(p: &Option<String>) -> Result<(), SError> {
    if let Some(p) = p
        && !s_intelligence::guard::valid_ref_id(p)
    {
        return Err(SError::invalid("errors.input.invalid", "projectId"));
    }
    Ok(())
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub async fn intel_get_overview(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Overview, SError> {
    run(&window, &state, |i| Ok(i.overview())).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_list_memories(
    window: tauri::Window,
    state: State<'_, AppState>,
    filter: MemFilter,
) -> Result<Vec<MemoryView>, SError> {
    if let Some(q) = &filter.query {
        check_text(q, 200, "query")?;
    }
    check_pid(&filter.project_id)?;
    run(&window, &state, move |i| Ok(i.list(&filter))).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_list_history(
    window: tauri::Window,
    state: State<'_, AppState>,
    limit: u32,
) -> Result<Vec<HistoryView>, SError> {
    run(&window, &state, move |i| Ok(i.history(limit.clamp(1, 500)))).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_get_briefing(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Briefing, SError> {
    run(&window, &state, |i| Ok(i.briefing())).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_list_continuity(
    window: tauri::Window,
    state: State<'_, AppState>,
    limit: u32,
) -> Result<Vec<Continuity>, SError> {
    run(&window, &state, move |i| {
        Ok(if i.active() {
            i.continuity_list(limit.clamp(1, 20) as usize)
        } else {
            vec![]
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_get_continuity(
    window: tauri::Window,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Continuity, SError> {
    check_pid(&Some(project_id.clone()))?;
    run(&window, &state, move |i| {
        if !i.active() {
            return Err(SError::unavailable("int.err.off"));
        }
        i.continuity(&project_id).map_err(e)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_get_analytics(
    window: tauri::Window,
    state: State<'_, AppState>,
    range: Range,
) -> Result<Analytics, SError> {
    run(&window, &state, move |i| Ok(i.analytics(range))).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_list_recommendations(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<Recommendation>, SError> {
    run(&window, &state, |i| Ok(i.recommendations())).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_list_proposals(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<AutomationProposal>, SError> {
    run(&window, &state, |i| Ok(i.automation_proposals())).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_list_goals(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Vec<GoalView>, SError> {
    run(&window, &state, |i| Ok(i.goals())).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_get_privacy(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<PrivacyReport, SError> {
    run(&window, &state, |i| Ok(i.privacy())).await
}

/// Context transparency: exactly what Personal Intelligence would add for this request (never sent anywhere here).
#[tauri::command]
#[specta::specta]
pub async fn intel_preview_context(
    window: tauri::Window,
    state: State<'_, AppState>,
    query: String,
    project_id: Option<String>,
) -> Result<ContextPack, SError> {
    check_text(&query, 2000, "query")?;
    check_pid(&project_id)?;
    run(&window, &state, move |i| {
        Ok(i.context(
            &query,
            project_id.as_deref(),
            s_intelligence::derive::CONTEXT_BUDGET,
        ))
    })
    .await
}

/// The user's own local export (the window saves it where the user chooses).
#[tauri::command]
#[specta::specta]
pub async fn intel_export(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<Export, SError> {
    run(&window, &state, |i| Ok(i.export())).await
}

// ── LOW_RISK ──

#[tauri::command]
#[specta::specta]
pub async fn intel_set_settings(
    window: tauri::Window,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, SError> {
    run_mut(&window, &state, move |i| {
        i.set_settings(settings).map_err(e)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_set_profile(
    window: tauri::Window,
    state: State<'_, AppState>,
    profile: Profile,
) -> Result<Profile, SError> {
    run_mut(&window, &state, move |i| i.set_profile(profile).map_err(e)).await
}

/// A memory the user types in Memory Studio. `sensitiveAck` = the user confirmed a sensitive (non-credential) entry.
#[tauri::command]
#[specta::specta]
pub async fn intel_create_memory(
    window: tauri::Window,
    state: State<'_, AppState>,
    input: MemoryInput,
    sensitive_ack: bool,
) -> Result<Memory, SError> {
    check_text(&input.content, MAX_CONTENT, "content")?;
    check_pid(&input.project_id)?;
    run_mut(&window, &state, move |i| {
        i.create(input, Origin::User, sensitive_ack).map_err(e)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_update_memory(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    patch: MemoryPatch,
    sensitive_ack: bool,
) -> Result<Memory, SError> {
    if let Some(c) = &patch.content {
        check_text(c, MAX_CONTENT, "content")?;
    }
    run_mut(&window, &state, move |i| {
        i.update(&id, patch, sensitive_ack).map_err(e)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_approve_memory(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    content: Option<String>,
) -> Result<Memory, SError> {
    if let Some(c) = &content {
        check_text(c, MAX_CONTENT, "content")?;
    }
    run_mut(&window, &state, move |i| i.approve(&id, content).map_err(e)).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_reject_memory(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    run_mut(&window, &state, move |i| i.reject(&id).map_err(e)).await
}

/// Removes S's own record only (the project, document or task it points at is never touched).
#[tauri::command]
#[specta::specta]
pub async fn intel_remove_memory(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    run_mut(&window, &state, move |i| i.remove(&id).map_err(e)).await
}

/// Opt-in, user-triggered: derive memory suggestions from S's own records (no background job, no AI call).
#[tauri::command]
#[specta::specta]
pub async fn intel_refresh_suggestions(
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<u32, SError> {
    run_mut(&window, &state, |i| i.refresh_suggestions().map_err(e)).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_dismiss(
    window: tauri::Window,
    state: State<'_, AppState>,
    key: String,
    days: Option<u32>,
) -> Result<(), SError> {
    check_text(&key, 120, "key")?;
    run_mut(&window, &state, move |i| i.dismiss(&key, days).map_err(e)).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_create_goal(
    window: tauri::Window,
    state: State<'_, AppState>,
    goal: GoalInput,
) -> Result<Goal, SError> {
    check_text(&goal.title, MAX_LABEL, "title")?;
    check_pid(&goal.project_id)?;
    run_mut(&window, &state, move |i| i.create_goal(goal).map_err(e)).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_update_goal(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
    goal: GoalInput,
) -> Result<Goal, SError> {
    check_text(&goal.title, MAX_LABEL, "title")?;
    check_pid(&goal.project_id)?;
    run_mut(&window, &state, move |i| {
        i.update_goal(&id, goal).map_err(e)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_delete_goal(
    window: tauri::Window,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), SError> {
    run_mut(&window, &state, move |i| i.delete_goal(&id).map_err(e)).await
}

// ── CONFIRMATION_REQUIRED ──

#[tauri::command]
#[specta::specta]
pub async fn intel_plan_clear(
    window: tauri::Window,
    state: State<'_, AppState>,
    input: ClearInput,
) -> Result<ClearPlan, SError> {
    check_text(&input.scope, 16, "scope")?;
    run(&window, &state, move |i| i.plan_clear(input).map_err(e)).await
}

#[tauri::command]
#[specta::specta]
pub async fn intel_execute_clear(
    window: tauri::Window,
    state: State<'_, AppState>,
    token: String,
) -> Result<u32, SError> {
    if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(SError::new(ErrorCode::ConfirmationInvalid, "int.err.token"));
    }
    run_mut(&window, &state, move |i| {
        i.execute_clear(&token).map_err(|x| {
            if x.key == "int.err.token" {
                SError::new(ErrorCode::ConfirmationInvalid, x.key)
            } else {
                e(x)
            }
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_map_to_closed_codes() {
        assert!(matches!(
            e(IntError::new(ErrKind::Refused, "int.err.credential")).code,
            ErrorCode::Forbidden
        ));
        assert!(matches!(
            e(IntError::new(ErrKind::NotFound, "int.err.notFound")).code,
            ErrorCode::NotFound
        ));
        assert!(matches!(
            e(IntError::new(ErrKind::Limit, "int.err.full")).code,
            ErrorCode::Unavailable
        ));
    }

    #[test]
    fn shell_checks_reject_bad_input_before_the_engine() {
        assert!(check_pid(&Some("..\\x".into())).is_err());
        assert!(check_pid(&Some("C:/Users".into())).is_err());
        assert!(check_pid(&Some("p1".into())).is_ok());
        assert!(check_text(&"x".repeat(MAX_CONTENT + 1), MAX_CONTENT, "content").is_err());
        assert!(check_text("a\u{0}b", MAX_CONTENT, "content").is_err());
        assert!(check_text("a\u{1b}[31m", MAX_CONTENT, "content").is_err());
        assert!(check_text("satır 1\nsatır 2\tsekme", MAX_CONTENT, "content").is_ok());
    }
}
