//! Phase 25 IPC shell for S Web Intelligence (ADR-0037). Rules live in `s-research` (plans, budgets, the SSRF-safe
//! fetcher, providers, extraction, citations, reports); model requests go through the Assistant's single-request API
//! (`visual_plan` / `visual_run`, text only, no tools) with the same approval the user already knows from S Vision.
//!
//! - Nothing leaves S except through `research_run` (an approved plan's token) and `research_ai_run` (an approved
//!   model request's token). Every other command only reads or edits S's own records.
//! - Drafts from the Assistant, Voice, Vision and S Browser are drafts: no token, no network.
//! - The engine is built idle: no thread, connection or model until an approved plan runs.
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::{AppState, lock};
use s_assistant::AsstError;
use s_assistant::model::ProviderId as AsstProvider;
use s_assistant::net::{Cancel, Loopback, Transport};
use s_assistant::visual::{VisualPlan, VisualRequest};
use s_core::{ErrorCode, SError};
use s_island::notify::NoticeKind;
use s_persistence::research::SessionFilter;
use s_research::contracts::ResearchEvent;
use s_research::engine::{Host, ResError, Research};
use s_research::model::*;
use s_research::prompt::AiTask;
use s_research::providers::Base;
use s_security::confirm::Confirmations;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub const EV_CHANGED: &str = "research://changed";
const MAX_EVENTS: usize = 30;

pub struct Res {
    pub engine: Arc<Research>,
    /// prepared model requests waiting for the user
    ai: Mutex<Vec<AiPending>>,
    ai_cancel: Mutex<Option<Cancel>>,
    deletes: Confirmations<Vec<String>>,
    clears: Confirmations<()>,
    collection_deletes: Confirmations<(String, bool)>,
    /// what happened since S started: kind and time only (Activity Center); never a question or an address
    events: Arc<Mutex<VecDeque<(f64, &'static str)>>>,
    test: bool,
}

struct AiPending {
    token: String,
    session: String,
    task: AiTask,
    provider: AsstProvider,
    model: String,
    external: bool,
}

struct ShellHost {
    app: AppHandle,
    events: Arc<Mutex<VecDeque<(f64, &'static str)>>>,
}

impl Host for ShellHost {
    fn parse_document(
        &self,
        bytes: &[u8],
        ext: &str,
        _cancel: &AtomicBool,
    ) -> Result<String, String> {
        use s_knowledge::helper::{Helper, ParseKind};
        if ext != "pdf" {
            return Err("res.err.contentType".into());
        }
        // the same isolated parser as Knowledge: Job Object, memory cap, timeout, no network
        let h = Helper::sibling(Duration::from_secs(60), 512 * 1024 * 1024)
            .ok_or("res.err.noParser")?;
        h.run(ParseKind::Pdf, bytes)
            .map(|p| p.text)
            .map_err(|_| "res.err.pdf".to_owned())
    }
    fn changed(&self, _session_id: &str) {
        let _ = self.app.emit_to(MAIN, EV_CHANGED, ());
    }
    fn event(&self, e: ResearchEvent) {
        let kind = match &e {
            ResearchEvent::Started { .. } => "started",
            ResearchEvent::Completed { partial: false, .. } => "completed",
            ResearchEvent::Completed { partial: true, .. } => "partial",
            ResearchEvent::Cancelled { .. } => "cancelled",
            ResearchEvent::Failed { .. } => "failed",
            ResearchEvent::SourceUpdated { .. } => return,
        };
        {
            let mut ev = lock(&self.events);
            if ev.len() >= MAX_EVENTS {
                ev.pop_front();
            }
            ev.push_back((s_research::now_ms() as f64, kind));
        }
        let Some(st) = self.app.try_state::<AppState>() else {
            return;
        };
        // Island: state only, never the question, a source or an address (optional, Research › Privacy)
        if kind != "started" && st.research.engine.settings().notify {
            let k = if kind == "failed" {
                NoticeKind::ResearchFailed
            } else {
                NoticeKind::ResearchDone
            };
            st.desktop
                .control_notice(k, crate::desktop_cmd::notice_key(k), "", None);
        }
        st.atlas.invalidate();
        st.desktop.refresh();
    }
}

pub fn build(app: &AppHandle, db: Option<Arc<s_persistence::Db>>, test: bool) -> Res {
    let version = env!("CARGO_PKG_VERSION");
    // QA test mode: fixture names reach the local fixture server only; a real name never resolves
    let (net, base): (s_research::net::Net, Base) = if test {
        let port = std::env::var("S_TEST_RESEARCH_PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .filter(|p| *p >= 1024)
            .unwrap_or(1);
        (
            s_research::net::Net::fixtures(version, port),
            Base::Fixture(port),
        )
    } else {
        (s_research::net::Net::new(version), Base::Real)
    };
    let test_key = if test {
        std::env::var(crate::datadir::ENV).ok()
    } else {
        None
    };
    let events = Arc::new(Mutex::new(VecDeque::new()));
    let host = Arc::new(ShellHost {
        app: app.clone(),
        events: events.clone(),
    });
    let engine = Arc::new(Research::new(
        db,
        Arc::new(net),
        base,
        Arc::new(s_research::cred::WinCred::new(test_key.as_deref())),
        host,
    ));
    Res {
        engine,
        ai: Mutex::new(Vec::new()),
        ai_cancel: Mutex::new(None),
        deletes: Confirmations::new(Duration::from_secs(300)),
        clears: Confirmations::new(Duration::from_secs(300)),
        collection_deletes: Confirmations::new(Duration::from_secs(300)),
        events,
        test,
    }
}

#[cfg(test)]
struct NoHost;
#[cfg(test)]
impl Host for NoHost {
    fn parse_document(&self, _b: &[u8], _e: &str, _c: &AtomicBool) -> Result<String, String> {
        Err("res.err.noParser".into())
    }
    fn changed(&self, _id: &str) {}
    fn event(&self, _e: ResearchEvent) {}
}

/// No database, no network (unit tests of the shell).
#[cfg(test)]
pub fn inert() -> Res {
    Res {
        engine: Arc::new(Research::new(
            None,
            Arc::new(s_research::net::Net::fixtures("test", 1)),
            Base::Fixture(1),
            Arc::new(s_research::cred::Memory::default()),
            Arc::new(NoHost),
        )),
        ai: Mutex::new(Vec::new()),
        ai_cancel: Mutex::new(None),
        deletes: Confirmations::new(Duration::from_secs(300)),
        clears: Confirmations::new(Duration::from_secs(300)),
        collection_deletes: Confirmations::new(Duration::from_secs(300)),
        events: Arc::new(Mutex::new(VecDeque::new())),
        test: true,
    }
}

impl Res {
    /// Kind and time of recent research events (Activity Center).
    pub fn events(&self) -> Vec<(f64, &'static str)> {
        lock(&self.events).iter().copied().collect()
    }
    /// Stop what runs (module switched off, S closing).
    pub fn stop(&self) {
        self.engine.cancel();
        if let Some(c) = lock(&self.ai_cancel).take() {
            c.cancel();
        }
    }
    fn via(&self, external: bool) -> Result<Option<Loopback>, SError> {
        if !self.test || !external {
            return Ok(None);
        }
        std::env::var("S_TEST_RESEARCH_AI_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .filter(|p| *p >= 1024)
            .map(|port| Some(Loopback { port }))
            .ok_or_else(|| SError::unavailable("res.err.testOnly"))
    }
}

fn map(e: ResError) -> SError {
    let code = match e {
        ResError::Invalid(_) | ResError::Plan(_) | ResError::Key => ErrorCode::InvalidInput,
        ResError::NotFound => ErrorCode::NotFound,
        ResError::Confirm => ErrorCode::ConfirmationInvalid,
        ResError::Storage => ErrorCode::Internal,
        _ => ErrorCode::Unavailable,
    };
    let mut s = SError::new(code, e.key());
    if let ResError::Invalid(f) | ResError::Plan(s_research::plan::PlanError::Field(f)) = e {
        s = s.with("field", f);
    }
    s
}

async fn work<T: Send + 'static>(
    window: &tauri::Window,
    f: impl FnOnce(&AppHandle, &AppState) -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    only(window, &[MAIN])?;
    let h = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || f(&h, &h.state::<AppState>()))
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

fn sid(id: &str) -> Result<(), SError> {
    if s_research::plan::valid_id(id, "rs") {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}
fn cid(id: &str) -> Result<(), SError> {
    if s_research::plan::valid_id(id, "rc") {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}
fn source_id(id: &str) -> Result<(), SError> {
    if (2..=4).contains(&id.len())
        && id.starts_with('S')
        && id[1..].bytes().all(|b| b.is_ascii_digit())
    {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "source"))
    }
}
fn project_ok(st: &AppState, p: &Option<String>) -> Result<(), SError> {
    if let Some(p) = p {
        crate::projects_cmd::check_id(p)?;
        st.projects
            .get(p)
            .map_err(|_| SError::new(ErrorCode::NotFound, "res.err.project"))?;
    }
    Ok(())
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub async fn research_get_status(window: tauri::Window) -> Result<Status, SError> {
    work(&window, |_, st| Ok(st.research.engine.status())).await
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "ResListQuery")]
pub struct ListQuery {
    pub collection_id: Option<String>,
    pub project_id: Option<String>,
    pub mode: Option<Mode>,
    pub offset: u32,
    pub limit: u32,
}

#[tauri::command]
#[specta::specta]
pub async fn research_list(window: tauri::Window, query: ListQuery) -> Result<SessionPage, SError> {
    if let Some(c) = &query.collection_id {
        cid(c)?;
    }
    if query.limit == 0 || query.limit > 100 || query.offset > 10_000 {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    work(&window, move |_, st| {
        if let Some(p) = &query.project_id {
            crate::projects_cmd::check_id(p)?;
        }
        let f = SessionFilter {
            collection_id: query.collection_id,
            project_id: query.project_id,
            mode: query.mode.map(|m| format!("{m:?}").to_lowercase()),
        };
        Ok(st.research.engine.list(f, query.offset, query.limit))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_get(window: tauri::Window, id: String) -> Result<Session, SError> {
    sid(&id)?;
    work(&window, move |_, st| {
        st.research.engine.session(&id).map_err(map)
    })
    .await
}

/// Kept text of one source (shown as plain text in the Source Library).
#[tauri::command]
#[specta::specta]
pub async fn research_get_source_text(
    window: tauri::Window,
    id: String,
    source: String,
) -> Result<Option<String>, SError> {
    sid(&id)?;
    source_id(&source)?;
    work(&window, move |_, st| {
        Ok(st.research.engine.text_of(&id, &source))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_list_collections(window: tauri::Window) -> Result<Vec<Collection>, SError> {
    work(&window, |_, st| Ok(st.research.engine.collections())).await
}

/// The report as text in a chosen format; the window saves it where the user chooses.
#[tauri::command]
#[specta::specta]
pub async fn research_export(
    window: tauri::Window,
    id: String,
    format: ExportFormat,
) -> Result<String, SError> {
    sid(&id)?;
    work(&window, move |_, st| {
        st.research.engine.export(&id, format).map_err(map)
    })
    .await
}

// ── LOW_RISK (S's own records; nothing is sent) ──

#[tauri::command]
#[specta::specta]
pub async fn research_set_settings(
    window: tauri::Window,
    settings: Settings,
) -> Result<Status, SError> {
    work(&window, move |_, st| {
        st.research.engine.set_settings(settings).map_err(map)?;
        Ok(st.research.engine.status())
    })
    .await
}

/// Store a provider key in Windows Credential Manager. The key is never returned.
#[tauri::command]
#[specta::specta]
pub async fn research_set_key(
    window: tauri::Window,
    provider: ProviderId,
    key: String,
) -> Result<Status, SError> {
    if !s_research::cred::valid_key(key.trim()) || !provider.takes_key() {
        return Err(SError::invalid("res.err.key", "key"));
    }
    work(&window, move |_, st| {
        st.research
            .engine
            .set_key(provider, key.trim())
            .map_err(map)?;
        st.audit.record("research.key", provider.as_str(), "set");
        Ok(st.research.engine.status())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_clear_key(
    window: tauri::Window,
    provider: ProviderId,
) -> Result<Status, SError> {
    work(&window, move |_, st| {
        st.research.engine.clear_key(provider).map_err(map)?;
        st.audit
            .record("research.key", provider.as_str(), "cleared");
        Ok(st.research.engine.status())
    })
    .await
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResPrepared")]
pub struct Prepared {
    pub session: Session,
    /// approval token bound to the plan's hash (None for drafts)
    pub token: Option<String>,
}

/// Build or rebuild a plan. Nothing is sent: the plan lists every query, provider, host and limit.
#[tauri::command]
#[specta::specta]
pub async fn research_prepare(
    window: tauri::Window,
    input: PlanInput,
    id: Option<String>,
    draft: bool,
) -> Result<Prepared, SError> {
    if let Some(i) = &id {
        sid(i)?;
    }
    work(&window, move |_, st| {
        project_ok(st, &input.project_id)?;
        let (session, token) = st
            .research
            .engine
            .prepare(&input, id.as_deref(), draft)
            .map_err(map)?;
        Ok(Prepared { session, token })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_cancel(window: tauri::Window) -> Result<bool, SError> {
    work(&window, |_, st| {
        let a = st.research.engine.cancel();
        if let Some(c) = lock(&st.research.ai_cancel).take() {
            c.cancel();
            return Ok(true);
        }
        Ok(a)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_mark_source(
    window: tauri::Window,
    id: String,
    source: String,
    mark: Option<Mark>,
) -> Result<Session, SError> {
    sid(&id)?;
    source_id(&source)?;
    work(&window, move |_, st| {
        st.research.engine.mark(&id, &source, mark).map_err(map)
    })
    .await
}

/// Adding an address widens the plan: a new approval is needed before it is opened.
#[tauri::command]
#[specta::specta]
pub async fn research_add_url(
    window: tauri::Window,
    id: String,
    url: String,
) -> Result<Prepared, SError> {
    sid(&id)?;
    if url.len() > s_research::limits::URL {
        return Err(SError::invalid("errors.input.too_long", "url"));
    }
    work(&window, move |_, st| {
        let (session, token) = st.research.engine.add_url(&id, &url).map_err(map)?;
        Ok(Prepared {
            session,
            token: Some(token),
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_set_notes(
    window: tauri::Window,
    id: String,
    notes: String,
) -> Result<Session, SError> {
    sid(&id)?;
    work(&window, move |_, st| {
        st.research.engine.set_notes(&id, &notes).map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_set_collection(
    window: tauri::Window,
    id: String,
    collection: Option<String>,
) -> Result<Session, SError> {
    sid(&id)?;
    if let Some(c) = &collection {
        cid(c)?;
    }
    work(&window, move |_, st| {
        st.research
            .engine
            .set_collection(&id, collection.as_deref())
            .map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_build_report(window: tauri::Window, id: String) -> Result<Report, SError> {
    sid(&id)?;
    work(&window, move |_, st| {
        st.research.engine.build_report(&id).map_err(map)
    })
    .await
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "ResReportEdit")]
pub struct ReportEdit {
    pub title: String,
    pub summary: String,
    pub conclusion: String,
    pub claims: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub async fn research_edit_report(
    window: tauri::Window,
    id: String,
    edit: ReportEdit,
) -> Result<Report, SError> {
    sid(&id)?;
    if edit.claims.len() > s_research::limits::CLAIMS {
        return Err(SError::invalid("errors.input.out_of_range", "claims"));
    }
    work(&window, move |_, st| {
        st.research
            .engine
            .edit_report(
                &id,
                &edit.title,
                &edit.summary,
                &edit.conclusion,
                edit.claims,
            )
            .map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_save_collection(
    window: tauri::Window,
    id: Option<String>,
    input: CollectionInput,
) -> Result<Collection, SError> {
    if let Some(i) = &id {
        cid(i)?;
    }
    work(&window, move |_, st| {
        project_ok(st, &input.project_id)?;
        st.research
            .engine
            .save_collection(id.as_deref(), &input)
            .map_err(map)
    })
    .await
}

/// The report becomes a Knowledge note, by the user's explicit action (sources listed with their addresses).
#[tauri::command]
#[specta::specta]
pub async fn research_save_to_knowledge(window: tauri::Window, id: String) -> Result<u32, SError> {
    sid(&id)?;
    work(&window, move |_, st| {
        if !st.modules.usable("knowledge") {
            return Err(SError::unavailable("res.err.knowledgeOff"));
        }
        let s = st.research.engine.session(&id).map_err(map)?;
        let body = st
            .research
            .engine
            .export(&id, ExportFormat::Markdown)
            .map_err(map)?;
        let body: String = body.chars().take(190_000).collect();
        let input = s_knowledge::model::NoteInput {
            title: s.plan.question.chars().take(200).collect(),
            body,
            project_id: s.plan.project_id.clone(),
            favorite: false,
            tags: vec!["s-research".into()],
        };
        crate::knowledge_cmd::check_note(&input)?;
        let n = st
            .knowledge
            .create_note(&input)
            .map_err(|_| SError::internal("res.err.knowledge"))?;
        st.research
            .engine
            .set_note_id(&id, Some(n.note.id.to_string()))
            .map_err(map)?;
        st.audit
            .record("research.note", &n.note.id.to_string(), "saved");
        st.atlas.invalidate();
        Ok(n.note.id as u32)
    })
    .await
}

// ── CONFIRMATION_REQUIRED ──

/// Run the plan the user approved. Only this command sends research queries and opens sources.
#[tauri::command]
#[specta::specta]
pub async fn research_run(window: tauri::Window, id: String, token: String) -> Result<(), SError> {
    sid(&id)?;
    if !s_security::confirm::valid_token(&token) {
        return Err(SError::new(
            ErrorCode::ConfirmationInvalid,
            "res.err.confirm",
        ));
    }
    work(&window, move |_, st| {
        let s = st.research.engine.session(&id).map_err(map)?;
        st.research.engine.run(&id, &token).map_err(map)?;
        // hosts only: never a query, an address or the question
        st.audit.record(
            "research.run",
            &s.plan
                .providers
                .iter()
                .map(|p| p.as_str())
                .collect::<Vec<_>>()
                .join(","),
            &format!("{} direct", s.plan.direct_hosts.len()),
        );
        Ok(())
    })
    .await
}

#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind", deny_unknown_fields)]
#[serde(rename = "ResAiTask")]
pub enum AiTaskInput {
    // written `Name {}` so that unknown fields are refused on them too (serde ignores extra keys on unit variants)
    PlanDraft {},
    Synthesize {},
    Ask { question: String },
    Compare { a: String, b: String },
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResAiPlan")]
pub struct AiPlan {
    pub request: VisualPlan,
    /// exactly what the model receives
    pub system: String,
    pub prompt: String,
    pub used: u32,
    pub allowed: u32,
}

fn chat_model(st: &AppState) -> Result<(AsstProvider, String), SError> {
    let set = st.assistant.settings();
    if set.provider == AsstProvider::Local {
        return Err(SError::unavailable("res.err.noModel"));
    }
    let model = set
        .providers
        .iter()
        .find(|p| p.id == set.provider)
        .and_then(|p| p.model.clone())
        .filter(|m| !m.is_empty())
        .ok_or_else(|| SError::unavailable("res.err.noModel"))?;
    Ok((set.provider, model))
}

fn asst(e: AsstError) -> SError {
    match e {
        AsstError::Confirm | AsstError::Changed | AsstError::Expired => {
            SError::new(ErrorCode::ConfirmationInvalid, "res.err.confirm")
        }
        AsstError::NoModel | AsstError::NoKey => SError::unavailable("res.err.noModel"),
        _ => SError::unavailable(e.key()),
    }
}

/// Prepare a model request: the exact texts, provider, model and host. Nothing is sent.
#[tauri::command]
#[specta::specta]
pub async fn research_ai_plan(
    window: tauri::Window,
    id: String,
    task: AiTaskInput,
) -> Result<AiPlan, SError> {
    sid(&id)?;
    let task = match task {
        AiTaskInput::PlanDraft {} => AiTask::PlanDraft,
        AiTaskInput::Synthesize {} => AiTask::Synthesize,
        AiTaskInput::Ask { question } => {
            if question.chars().count() > s_research::limits::QUESTION {
                return Err(SError::invalid("errors.input.too_long", "question"));
            }
            AiTask::Ask(question)
        }
        AiTaskInput::Compare { a, b } => {
            source_id(&a)?;
            source_id(&b)?;
            AiTask::Compare(a, b)
        }
    };
    work(&window, move |_, st| {
        if !st.modules.usable("assistant") {
            return Err(SError::unavailable("res.err.assistantOff"));
        }
        let (provider, model) = chat_model(st)?;
        let (system, prompt) = st.research.engine.ai_prompt(&id, &task).map_err(map)?;
        let s = st.research.engine.session(&id).map_err(map)?;
        let request = st
            .assistant
            .visual_plan(VisualRequest {
                provider,
                model: model.clone(),
                system: system.clone(),
                prompt: prompt.clone(),
                image: None,
            })
            .map_err(asst)?;
        let mut p = lock(&st.research.ai);
        // one prepared request per research; an older one is dropped
        p.retain(|x| {
            let keep = x.session != id;
            if !keep {
                st.assistant.visual_drop(&x.token);
            }
            keep
        });
        if p.len() >= 8 {
            let old = p.remove(0);
            st.assistant.visual_drop(&old.token);
        }
        p.push(AiPending {
            token: request.token.clone(),
            session: id.clone(),
            task,
            provider,
            model,
            external: request.external,
        });
        Ok(AiPlan {
            request,
            system,
            prompt,
            used: s.usage.ai_requests,
            allowed: s.plan.budget.ai_requests,
        })
    })
    .await
}

/// Send the model request the user confirmed, once. The result is checked and stored by the engine.
#[tauri::command]
#[specta::specta]
pub async fn research_ai_run(window: tauri::Window, token: String) -> Result<(), SError> {
    work(&window, move |app, st| {
        let invalid = || SError::new(ErrorCode::ConfirmationInvalid, "res.err.confirm");
        let p = {
            let mut list = lock(&st.research.ai);
            let i = list
                .iter()
                .position(|x| x.token == token)
                .ok_or_else(invalid)?;
            list.remove(i)
        };
        if lock(&st.research.ai_cancel).is_some() {
            st.assistant.visual_drop(&p.token);
            return Err(SError::unavailable("res.err.busy"));
        }
        let via = match st.research.via(p.external) {
            Ok(v) => v,
            Err(e) => {
                st.assistant.visual_drop(&p.token);
                return Err(e);
            }
        };
        if let Err(e) = st.research.engine.ai_begin(&p.session, &p.task) {
            st.assistant.visual_drop(&p.token);
            return Err(map(e));
        }
        let cancel = Cancel::new();
        *lock(&st.research.ai_cancel) = Some(cancel.clone());
        if p.external {
            // provider and model only: never the texts or the answer
            st.audit
                .record("research.share", p.provider.as_str(), &p.model);
        }
        let h = app.clone();
        let session = p.session.clone();
        let t = std::thread::Builder::new()
            .name("s-research-ai".into())
            .spawn(move || {
                let st = h.state::<AppState>();
                let r = st.assistant.visual_run(
                    via.as_ref().map(|l| l as &dyn Transport),
                    &p.token,
                    None,
                    &cancel,
                    &mut |_| {},
                );
                *lock(&st.research.ai_cancel) = None;
                match r {
                    Ok(a) if !cancel.is() => {
                        if st
                            .research
                            .engine
                            .ai_apply(
                                &p.session,
                                &p.task,
                                &a.text,
                                p.provider.as_str(),
                                &p.model,
                                p.external,
                            )
                            .is_err()
                        {
                            st.research.engine.ai_failed(&p.session);
                        }
                    }
                    _ => st.research.engine.ai_failed(&p.session),
                }
                st.atlas.invalidate();
                let _ = h.emit_to(MAIN, EV_CHANGED, ());
            });
        if t.is_err() {
            *lock(&st.research.ai_cancel) = None;
            st.research.engine.ai_failed(&session);
            return Err(SError::internal("errors.system.worker"));
        }
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_ai_drop(window: tauri::Window, token: String) -> Result<(), SError> {
    work(&window, move |_, st| {
        let mut list = lock(&st.research.ai);
        if let Some(i) = list.iter().position(|x| x.token == token) {
            let p = list.remove(i);
            st.assistant.visual_drop(&p.token);
        }
        Ok(())
    })
    .await
}

/// Deleting research: plan (what would go) → token → execute.
#[tauri::command]
#[specta::specta]
pub async fn research_plan_delete(
    window: tauri::Window,
    ids: Vec<String>,
) -> Result<String, SError> {
    if ids.is_empty() || ids.len() > 500 {
        return Err(SError::invalid("errors.input.out_of_range", "ids"));
    }
    for i in &ids {
        sid(i)?;
    }
    work(&window, move |_, st| Ok(st.research.deletes.issue(ids))).await
}

#[tauri::command]
#[specta::specta]
pub async fn research_execute_delete(window: tauri::Window, token: String) -> Result<u32, SError> {
    work(&window, move |_, st| {
        let ids = st
            .research
            .deletes
            .take(&token)
            .map_err(|_| SError::new(ErrorCode::ConfirmationInvalid, "res.err.confirm"))?;
        let n = st.research.engine.delete(&ids).map_err(map)?;
        st.atlas.invalidate();
        Ok(n)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_plan_clear_texts(window: tauri::Window) -> Result<String, SError> {
    work(&window, |_, st| Ok(st.research.clears.issue(()))).await
}

#[tauri::command]
#[specta::specta]
pub async fn research_execute_clear_texts(
    window: tauri::Window,
    token: String,
) -> Result<f64, SError> {
    work(&window, move |_, st| {
        st.research
            .clears
            .take(&token)
            .map_err(|_| SError::new(ErrorCode::ConfirmationInvalid, "res.err.confirm"))?;
        Ok(st.research.engine.clear_texts() as f64)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_plan_delete_collection(
    window: tauri::Window,
    id: String,
    with_sessions: bool,
) -> Result<String, SError> {
    cid(&id)?;
    work(&window, move |_, st| {
        st.research.engine.collection(&id).map_err(map)?;
        Ok(st.research.collection_deletes.issue((id, with_sessions)))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn research_execute_delete_collection(
    window: tauri::Window,
    token: String,
) -> Result<u32, SError> {
    work(&window, move |_, st| {
        let (id, with) = st
            .research
            .collection_deletes
            .take(&token)
            .map_err(|_| SError::new(ErrorCode::ConfirmationInvalid, "res.err.confirm"))?;
        let n = st
            .research
            .engine
            .delete_collection(&id, with)
            .map_err(map)?;
        st.atlas.invalidate();
        Ok(n)
    })
    .await
}

// ── drafts from other modules (no token, no network) ──

/// A page from S Browser as a draft (Page mode). `related`: the draft also plans one web search with the page's
/// title — shown in the plan, sent only after approval.
pub fn draft_page(
    st: &AppState,
    title: &str,
    url: &str,
    text: &str,
    related: bool,
    lang: &str,
) -> Result<String, SError> {
    if !st.modules.usable("research") {
        return Err(SError::unavailable("res.err.off"));
    }
    let title: String = title.chars().take(s_research::limits::TITLE).collect();
    let mut providers = Vec::new();
    if related {
        providers = s_research::plan::defaults(Mode::Standard, &st.research.engine.usable());
    }
    let input = PlanInput {
        question: if title.trim().is_empty() {
            s_research::urls::host_of(url)
        } else {
            title.clone()
        },
        purpose: String::new(),
        mode: Mode::Page,
        subtopics: Vec::new(),
        queries: if related && !providers.is_empty() {
            vec![title.clone()]
        } else {
            Vec::new()
        },
        providers,
        urls: Vec::new(),
        project_id: None,
        collection_id: None,
        lang: if lang == "tr" { "tr" } else { "en" }.into(),
        max_sources: None,
        max_minutes: None,
        page: Some(PageInput {
            url: url.to_owned(),
            title,
            text: text.chars().take(s_research::limits::PAGE_TEXT).collect(),
            private: false,
        }),
    };
    st.research
        .engine
        .prepare(&input, None, true)
        .map(|(s, _)| s.id)
        .map_err(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_are_closed_types() {
        assert!(serde_json::from_str::<AiTaskInput>(r#"{"kind":"shell","cmd":"x"}"#).is_err());
        assert!(serde_json::from_str::<AiTaskInput>(r#"{"kind":"synthesize","extra":1}"#).is_err());
        assert!(serde_json::from_str::<AiTaskInput>(r#"{"kind":"synthesize"}"#).is_ok());
        assert!(serde_json::from_str::<ListQuery>(r#"{"offset":0,"limit":10,"sql":"x"}"#).is_err());
        assert!(
            serde_json::from_str::<ReportEdit>(
                r#"{"title":"","summary":"","conclusion":"","claims":[],"html":"<b>"}"#
            )
            .is_err()
        );
        assert!(
            sid("rs0123456789abcdef").is_ok()
                && sid("../etc/passwd").is_err()
                && sid("rsZZZZ").is_err()
        );
        assert!(
            source_id("S12").is_ok() && source_id("S1;drop").is_err() && source_id("X1").is_err()
        );
    }
}
