//! Phase 08 knowledge commands (IPC_CONTRACTS §15). Thin shell: input checks here, rules in `s-knowledge`.
//! Risk labels: `commands::COMMAND_RISK`.
//! - No command accepts a filesystem path. A content source is created only from the native folder/file dialog or
//!   a registered project id, previewed (metadata only) and confirmed with a single-use token
//!   (`knowledge_add_source`). Registering a project grants no content access.
//! - Documents, notes, sources and links are addressed by S-issued ids and re-validated in Rust; "open" and
//!   "show in Explorer" rebuild the path from the source and refuse anything outside it or of a non-document type.
//! - Nothing is indexed at start-up; indexing is user-started, one job at a time, cancellable.
//! - Nothing is sent anywhere: search, graph and the retrieval adapter are local. Audit entries carry ids and
//!   counts only (no paths, titles or text).
use crate::state::AppState;
use s_core::{ErrorCode, SError};
use s_knowledge::engine::{Engine, EngineError};
use s_knowledge::model::*;
use s_security::confirm::ConfirmError;
use serde::Serialize;
use specta::Type;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

pub const EV_INDEX_DONE: &str = "knowledge://index-done";

fn map(e: EngineError) -> SError {
    match e {
        EngineError::NotFound => SError::new(ErrorCode::NotFound, "errors.knowledge.notFound"),
        EngineError::OutOfScope => {
            SError::new(ErrorCode::OutOfScope, "errors.knowledge.outOfScope")
        }
        EngineError::Busy => SError::new(ErrorCode::Unavailable, "errors.knowledge.busy"),
        EngineError::NoDatabase => SError::unavailable("errors.knowledge.noDatabase"),
        EngineError::Unavailable(k) => SError::unavailable(k),
        EngineError::Invalid(k) => SError::new(ErrorCode::InvalidInput, k),
        EngineError::Db(_) => SError::internal("errors.knowledge.db"),
        EngineError::Token(ConfirmError::Expired) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.knowledge.confirmExpired",
        ),
        EngineError::Token(_) => SError::new(
            ErrorCode::ConfirmationInvalid,
            "errors.knowledge.confirmInvalid",
        ),
    }
}

fn engine(state: &State<'_, AppState>) -> Arc<Engine> {
    state.knowledge.clone()
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, SError> + Send + 'static,
) -> Result<T, SError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| SError::internal("errors.system.worker"))?
}

// ── input checks ──

pub fn check_id(id: u32, field: &str) -> Result<i64, SError> {
    if id == 0 {
        Err(SError::invalid("errors.input.out_of_range", field))
    } else {
        Ok(i64::from(id))
    }
}

fn check_text(v: &str, max: usize, field: &str) -> Result<(), SError> {
    if v.chars().count() > max || v.chars().any(char::is_control) {
        Err(SError::invalid("errors.input.too_long", field))
    } else {
        Ok(())
    }
}

fn check_opt_project(p: &Option<String>) -> Result<(), SError> {
    match p {
        Some(id) => crate::projects_cmd::check_id(id),
        None => Ok(()),
    }
}

fn check_time(v: Option<f64>, field: &str) -> Result<(), SError> {
    if v.is_some_and(|t| !t.is_finite() || t < 0.0 || t > 32_503_680_000_000.0) {
        Err(SError::invalid("errors.input.out_of_range", field))
    } else {
        Ok(())
    }
}

pub fn check_search(q: &SearchQuery) -> Result<(), SError> {
    if q.text.trim().is_empty() {
        return Err(SError::invalid("errors.input.required", "text"));
    }
    check_text(&q.text, 200, "text")?;
    if q.limit == 0 || q.limit > 50 || q.offset > 500 {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    check_opt_project(&q.project_id)?;
    if let Some(t) = &q.tag {
        check_text(t, 40, "tag")?;
    }
    if let Some(s) = q.source_id {
        check_id(s, "sourceId")?;
    }
    check_time(q.from, "from")?;
    check_time(q.to, "to")
}

pub fn check_docs(q: &DocQuery) -> Result<(), SError> {
    if q.limit == 0 || q.limit > 200 || q.offset > 100_000 {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    check_opt_project(&q.project_id)?;
    if let Some(t) = &q.tag {
        check_text(t, 40, "tag")?;
    }
    if let Some(s) = q.source_id {
        check_id(s, "sourceId")?;
    }
    Ok(())
}

pub fn check_note(n: &NoteInput) -> Result<(), SError> {
    // cheap size bounds before the engine's full validation
    if n.title.len() > 1_000 || n.body.len() > 1_000_000 || n.tags.len() > 12 {
        return Err(SError::invalid("errors.input.too_long", "note"));
    }
    check_opt_project(&n.project_id)
}

fn check_tags(tags: &[String]) -> Result<(), SError> {
    if tags.len() > 12 || tags.iter().any(|t| t.len() > 200) {
        return Err(SError::invalid("errors.input.out_of_range", "tags"));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IndexDonePayload {
    pub source_id: Option<u32>,
    pub result: String,
}

fn notify(app: &AppHandle) -> s_knowledge::engine::Done {
    let app = app.clone();
    Arc::new(move |source_id, result| {
        let _ = app.emit(
            EV_INDEX_DONE,
            IndexDonePayload {
                source_id,
                result: result.to_string(),
            },
        );
        // Phase 10: a finished indexing run is an activity S observed (result word only, no document data)
        if let Some(st) = app.try_state::<AppState>() {
            let at = s_persistence::now_ms();
            let _ = st.activity.ingest(s_activity::model::Ingest {
                kind: s_activity::model::IngestKind::KnowledgeIndexed,
                at,
                duration_ms: None,
                project_id: None,
                workspace_id: None,
                session_id: None,
                subject: result
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .take(24)
                    .collect(),
                dedup: format!(
                    "kx:{}:{at}",
                    source_id.map_or("all".into(), |s| s.to_string())
                ),
            });
        }
    })
}

fn owner(app: &AppHandle) -> Option<isize> {
    app.get_webview_window(crate::lifecycle::MAIN)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
}

fn en(state: &State<'_, AppState>) -> bool {
    crate::state::lock(&state.prefs)["lang"].as_str() == Some("en")
}

// ── READ_ONLY ──

/// Counts, sources, limits, job status, recent documents and favourite notes. Attaches the derived index file on
/// first use (no scanning).
#[tauri::command]
#[specta::specta]
pub async fn knowledge_get_overview(
    state: State<'_, AppState>,
) -> Result<KnowledgeOverview, SError> {
    let e = engine(&state);
    blocking(move || e.overview().map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn knowledge_get_status(state: State<'_, AppState>) -> IndexStatus {
    engine(&state).status()
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_list_sources(
    state: State<'_, AppState>,
) -> Result<Vec<KnowledgeSource>, SError> {
    let e = engine(&state);
    blocking(move || e.sources().map_err(map)).await
}

/// Local keyword search (SQLite FTS5, Turkish-aware folding). The text is never interpreted as query syntax.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_search(
    state: State<'_, AppState>,
    query: SearchQuery,
) -> Result<SearchPage, SError> {
    check_search(&query)?;
    let e = engine(&state);
    blocking(move || e.search(&query).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_list_documents(
    state: State<'_, AppState>,
    query: DocQuery,
) -> Result<DocPage, SError> {
    check_docs(&query)?;
    let e = engine(&state);
    blocking(move || e.documents(&query).map_err(map)).await
}

/// Metadata, a bounded text preview (plain text) and stated relationships of one document.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_get_document(
    state: State<'_, AppState>,
    id: u32,
) -> Result<DocDetail, SError> {
    let id = check_id(id, "id")?;
    let e = engine(&state);
    blocking(move || e.document(id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_list_notes(
    state: State<'_, AppState>,
    project_id: Option<String>,
    favorite: Option<bool>,
    tag: Option<String>,
) -> Result<Vec<NoteSummary>, SError> {
    check_opt_project(&project_id)?;
    if let Some(t) = &tag {
        check_text(t, 40, "tag")?;
    }
    let e = engine(&state);
    blocking(move || {
        e.notes(project_id.as_deref(), favorite, tag.as_deref())
            .map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_get_note(state: State<'_, AppState>, id: u32) -> Result<NoteDetail, SError> {
    let id = check_id(id, "id")?;
    let e = engine(&state);
    blocking(move || e.note(id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_list_tags(state: State<'_, AppState>) -> Result<Vec<TagCount>, SError> {
    let e = engine(&state);
    blocking(move || e.tags().map_err(map)).await
}

/// Bounded graph of stated relationships (membership, Markdown references, user links, wiki links, tags).
#[tauri::command]
#[specta::specta]
pub async fn knowledge_get_graph(
    state: State<'_, AppState>,
    project_id: Option<String>,
    max_nodes: u32,
) -> Result<KnowledgeGraph, SError> {
    check_opt_project(&project_id)?;
    if !(20..=600).contains(&max_nodes) {
        return Err(SError::invalid("errors.input.out_of_range", "maxNodes"));
    }
    let e = engine(&state);
    blocking(move || {
        e.graph(project_id.as_deref(), max_nodes as usize)
            .map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_get_project(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<ProjectKnowledge, SError> {
    crate::projects_cmd::check_id(&project_id)?;
    let e = engine(&state);
    blocking(move || e.project(&project_id).map_err(map)).await
}

/// Retrieval adapter for the future assistant (Phase 11): bounded local passages, no model, nothing sent.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_retrieve(
    state: State<'_, AppState>,
    question: String,
    project_id: Option<String>,
    k: u32,
) -> Result<Vec<RetrievedPassage>, SError> {
    if question.trim().is_empty() {
        return Err(SError::invalid("errors.input.required", "question"));
    }
    check_text(&question, 200, "question")?;
    check_opt_project(&project_id)?;
    if k == 0 || k > 10 {
        return Err(SError::invalid("errors.input.out_of_range", "k"));
    }
    let e = engine(&state);
    blocking(move || {
        e.retrieve(&question, project_id.as_deref(), k as usize)
            .map_err(map)
    })
    .await
}

/// Preview of content access for a registered project (README/docs by default; `all` = whole project folder,
/// still without dependency/build/hidden folders and code files). Metadata only; returns a single-use token.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_plan_project(
    state: State<'_, AppState>,
    project_id: String,
    all: bool,
) -> Result<SourcePlan, SError> {
    crate::projects_cmd::check_id(&project_id)?;
    let e = engine(&state);
    blocking(move || e.plan_project(&project_id, all).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn knowledge_discard_plan(state: State<'_, AppState>, token: String) -> bool {
    s_security::confirm::valid_token(&token) && engine(&state).discard_plan(&token)
}

#[tauri::command]
#[specta::specta]
pub fn knowledge_cancel(state: State<'_, AppState>) -> bool {
    engine(&state).cancel()
}

// ── LOW_RISK ──

/// Native folder dialog → metadata-only preview + token. Nothing is granted until `knowledge_add_source`.
/// `Ok(None)` = cancelled.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_pick_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<SourcePlan>, SError> {
    let e = engine(&state);
    let owner = owner(&app);
    let title = if en(&state) {
        "Choose a folder for Knowledge"
    } else {
        "Bilgi için klasör seç"
    }
    .to_string();
    blocking(move || {
        let picked = crate::picker::pick_folder(owner, &title)
            .map_err(|_| SError::internal("errors.knowledge.picker"))?;
        match picked {
            None => Ok(None),
            Some(p) => e.plan_folder(&p).map(Some).map_err(map),
        }
    })
    .await
}

/// Native file dialog (documents only) → preview + token. `Ok(None)` = cancelled.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_pick_file(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<SourcePlan>, SError> {
    let e = engine(&state);
    let owner = owner(&app);
    let title = if en(&state) {
        "Choose a document for Knowledge"
    } else {
        "Bilgi için belge seç"
    }
    .to_string();
    blocking(move || {
        let picked = crate::picker::pick_document(owner, &title)
            .map_err(|_| SError::internal("errors.knowledge.picker"))?;
        match picked {
            None => Ok(None),
            Some(p) => e.plan_file(&p).map(Some).map_err(map),
        }
    })
    .await
}

/// Start indexing one source (or all) in the background; `knowledge://index-done` when finished.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_start_index(
    app: AppHandle,
    state: State<'_, AppState>,
    source_id: Option<u32>,
) -> Result<(), SError> {
    let sid = source_id.map(|s| check_id(s, "sourceId")).transpose()?;
    let e = engine(&state);
    let done = notify(&app);
    let res = blocking(move || e.start_index(sid, done).map_err(map)).await;
    state.audit.record(
        "knowledge.index.start",
        &sid.map_or("all".into(), |s| format!("source:{s}")),
        if res.is_ok() { "started" } else { "refused" },
    );
    res
}

/// Revoke a source: indexing stops; its documents, extracted text and index entries are deleted from S.
/// The files themselves are never touched.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_remove_source(state: State<'_, AppState>, id: u32) -> Result<u32, SError> {
    let sid = check_id(id, "id")?;
    let e = engine(&state);
    let n = blocking(move || e.remove_source(sid).map_err(map)).await?;
    // a revoked grant must leave the Atlas now, not after the snapshot cache expires
    state.atlas.invalidate();
    state.audit.record(
        "knowledge.source.remove",
        &format!("source:{id}"),
        &format!("docs:{n}"),
    );
    Ok(n as u32)
}

/// Delete every derived index row and compact the index file. Sources, notes, tags and links stay.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_clear_index(state: State<'_, AppState>) -> Result<u32, SError> {
    let e = engine(&state);
    let n = blocking(move || e.clear_index().map_err(map)).await?;
    state
        .audit
        .record("knowledge.index.clear", "knowledge", &format!("docs:{n}"));
    Ok(n as u32)
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_create_note(
    state: State<'_, AppState>,
    input: NoteInput,
) -> Result<NoteDetail, SError> {
    check_note(&input)?;
    let e = engine(&state);
    let n = blocking(move || e.create_note(&input).map_err(map)).await?;
    state
        .audit
        .record("knowledge.note.create", &format!("note:{}", n.note.id), "");
    Ok(n)
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_update_note(
    state: State<'_, AppState>,
    id: u32,
    input: NoteInput,
) -> Result<NoteDetail, SError> {
    let nid = check_id(id, "id")?;
    check_note(&input)?;
    let e = engine(&state);
    blocking(move || e.update_note(nid, &input).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn knowledge_set_favorite(
    state: State<'_, AppState>,
    id: u32,
    favorite: bool,
) -> Result<(), SError> {
    let nid = check_id(id, "id")?;
    engine(&state).set_favorite(nid, favorite).map_err(map)
}

/// Delete S's own note record (its tags and links go with it). No file is touched. The UI asks first.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_delete_note(state: State<'_, AppState>, id: u32) -> Result<(), SError> {
    let nid = check_id(id, "id")?;
    let e = engine(&state);
    blocking(move || e.delete_note(nid).map_err(map)).await?;
    state.audit.record(
        "knowledge.note.delete",
        &format!("note:{id}"),
        "record only",
    );
    Ok(())
}

/// Tags on an indexed document — stored in S only, never written to the file.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_set_doc_tags(
    state: State<'_, AppState>,
    id: u32,
    tags: Vec<String>,
) -> Result<Vec<String>, SError> {
    let did = check_id(id, "id")?;
    check_tags(&tags)?;
    let e = engine(&state);
    blocking(move || e.set_doc_tags(did, &tags).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn knowledge_link(
    state: State<'_, AppState>,
    note_id: u32,
    target: TargetKind,
    target_id: u32,
) -> Result<u32, SError> {
    let nid = check_id(note_id, "noteId")?;
    let tid = check_id(target_id, "targetId")?;
    let e = engine(&state);
    blocking(move || e.link(nid, target, tid).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub fn knowledge_unlink(state: State<'_, AppState>, link_id: u32) -> Result<(), SError> {
    let lid = check_id(link_id, "linkId")?;
    engine(&state).unlink(lid).map_err(map)
}

/// Open an indexed document with its default application. The path is rebuilt in Rust from the source and the
/// document id, re-validated, and only plain document types are opened (never macro-enabled, legacy binary,
/// script or executable files). Test mode validates without opening anything.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_open_document(state: State<'_, AppState>, id: u32) -> Result<(), SError> {
    let did = check_id(id, "id")?;
    let e = engine(&state);
    let res = blocking(move || {
        let p = e.doc_path(did).map_err(map)?;
        if !s_security::launch::openable_document(p.as_path()) {
            return Err(SError::new(
                ErrorCode::Forbidden,
                "errors.knowledge.cannotOpen",
            ));
        }
        if crate::datadir::test_data_dir().is_some() {
            return Ok(());
        }
        s_security::launch::open_document(&p)
            .map_err(|_| SError::new(ErrorCode::Forbidden, "errors.knowledge.openFailed"))
    })
    .await;
    state.audit.record(
        "knowledge.open",
        &format!("doc:{id}"),
        if res.is_ok() { "ok" } else { "refused" },
    );
    res
}

/// Show an indexed document selected in File Explorer (same validation as open).
#[tauri::command]
#[specta::specta]
pub async fn knowledge_reveal_document(state: State<'_, AppState>, id: u32) -> Result<(), SError> {
    let did = check_id(id, "id")?;
    let e = engine(&state);
    let res = blocking(move || {
        let p = e.doc_path(did).map_err(map)?;
        if crate::datadir::test_data_dir().is_some() {
            return Ok(());
        }
        s_security::launch::reveal(&p, false)
            .map_err(|_| SError::new(ErrorCode::Forbidden, "errors.knowledge.revealFailed"))
    })
    .await;
    state.audit.record(
        "knowledge.reveal",
        &format!("doc:{id}"),
        if res.is_ok() { "ok" } else { "refused" },
    );
    res
}

// ── CONFIRMATION_REQUIRED ──

/// Grant content access from a confirmed preview (single-use token, 5 min). The location is validated again.
#[tauri::command]
#[specta::specta]
pub async fn knowledge_add_source(
    state: State<'_, AppState>,
    token: String,
) -> Result<KnowledgeSource, SError> {
    if !s_security::confirm::valid_token(&token) {
        return Err(map(EngineError::Token(ConfirmError::Malformed)));
    }
    let e = engine(&state);
    let res = blocking(move || e.add_source(&token).map_err(map)).await;
    let (target, detail) = match &res {
        Ok(s) => (format!("source:{}", s.id), s.scope.as_str().to_string()),
        Err(_) => ("plan".into(), "refused".into()),
    };
    state.audit.record("knowledge.source.add", &target, &detail);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq() -> SearchQuery {
        SearchQuery {
            text: "ışık".into(),
            scope: SearchScope::All,
            project_id: None,
            kind: None,
            tag: None,
            source_id: None,
            from: None,
            to: None,
            offset: 0,
            limit: 20,
        }
    }

    #[test]
    fn search_and_list_inputs_are_strict() {
        assert!(check_search(&sq()).is_ok());
        let bad = [
            SearchQuery {
                text: "  ".into(),
                ..sq()
            },
            SearchQuery {
                text: "x".repeat(201),
                ..sq()
            },
            SearchQuery {
                text: "a\u{0}b".into(),
                ..sq()
            },
            SearchQuery { limit: 0, ..sq() },
            SearchQuery { limit: 51, ..sq() },
            SearchQuery {
                offset: 501,
                ..sq()
            },
            SearchQuery {
                project_id: Some("../x".into()),
                ..sq()
            },
            SearchQuery {
                tag: Some("t".repeat(41)),
                ..sq()
            },
            SearchQuery {
                source_id: Some(0),
                ..sq()
            },
            SearchQuery {
                from: Some(f64::NAN),
                ..sq()
            },
            SearchQuery {
                to: Some(-1.0),
                ..sq()
            },
        ];
        for b in &bad {
            assert!(check_search(b).is_err(), "{b:?}");
        }
        let dq = DocQuery {
            source_id: None,
            project_id: None,
            kind: None,
            state: None,
            tag: None,
            sort: DocSort::Recent,
            offset: 0,
            limit: 50,
        };
        assert!(check_docs(&dq).is_ok());
        assert!(
            check_docs(&DocQuery {
                limit: 201,
                ..dq.clone()
            })
            .is_err()
        );
        assert!(
            check_docs(&DocQuery {
                source_id: Some(0),
                ..dq.clone()
            })
            .is_err()
        );
        assert!(check_id(0, "id").is_err() && check_id(1, "id").is_ok());
        assert!(check_tags(&vec!["a".to_string(); 13]).is_err());
        let n = NoteInput {
            title: "t".into(),
            body: "b".into(),
            project_id: None,
            favorite: false,
            tags: vec![],
        };
        assert!(check_note(&n).is_ok());
        assert!(
            check_note(&NoteInput {
                body: "x".repeat(1_000_001),
                ..n.clone()
            })
            .is_err()
        );
        assert!(
            check_note(&NoteInput {
                project_id: Some("C:\\x".into()),
                ..n.clone()
            })
            .is_err()
        );
    }

    #[test]
    fn ipc_types_reject_unknown_fields_and_paths() {
        // the frontend cannot smuggle a path or extra field into a query or note
        let q = serde_json::json!({"text": "a", "scope": "all", "offset": 0, "limit": 5, "path": "C:\\Windows"});
        assert!(serde_json::from_value::<SearchQuery>(q).is_err());
        let n = serde_json::json!({"title": "a", "body": "", "favorite": false, "tags": [], "file": "C:\\x.md"});
        assert!(serde_json::from_value::<NoteInput>(n).is_err());
        let t = serde_json::json!("folder");
        assert!(serde_json::from_value::<TargetKind>(t).is_err());
    }
}
