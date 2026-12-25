//! Phase 27 IPC shell for S Note Studio (ADR-0039, docs/NOTE_STUDIO_SECURITY_MODEL.md). Rules live in `s-notes`; the
//! note record stays the Knowledge note. This file adds the Windows dialogs, the writing assistant (the Assistant's
//! single-request API with an approval bound to the exact text) and the links to S Vision, Session Studio, Island,
//! Timeline and the Activity Center.
//!
//! No command takes a path: files and folders come from a Windows dialog only. Nothing runs, polls or indexes until a
//! Note Studio view asks.
use crate::desktop_cmd::only;
use crate::lifecycle::MAIN;
use crate::state::{AppState, lock};
use s_assistant::AsstError;
use s_assistant::model::ProviderId as AsstProvider;
use s_assistant::net::{Cancel, Loopback, Transport};
use s_assistant::visual::{VisualPlan, VisualRequest};
use s_core::{ErrorCode, SError};
use s_island::notify::NoticeKind;
use s_notes::Notes;
use s_notes::ai;
use s_notes::diff::Diff;
use s_notes::files::*;
use s_notes::md::Ev;
use s_notes::model::*;
use serde::Serialize;
use specta::Type;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

pub const EV_CHANGED: &str = "notes://changed";
pub const EV_PROGRESS: &str = "notes://progress";
const MAX_EVENTS: usize = 30;
/// QA test mode only: a synthetic 127.0.0.1 model server stands in for an external provider.
const TEST_AI_PORT: &str = "S_TEST_NOTES_AI_PORT";

struct AiPending {
    token: String,
    note: i64,
    revision: u32,
    digest: String,
    external: bool,
    provider: AsstProvider,
    model: String,
}

pub struct Nts {
    pub engine: Arc<Notes>,
    ai: Mutex<Vec<AiPending>>,
    ai_cancel: Mutex<Option<Cancel>>,
    /// kind and time only (Activity Center); never a title or a word of a note
    events: Mutex<VecDeque<(f64, &'static str)>>,
    /// last Timeline entry per note (at most one per ten minutes)
    timeline: Mutex<Vec<(i64, i64)>>,
    busy: AtomicBool,
    test: bool,
}
impl Nts {
    pub fn events(&self) -> Vec<(f64, &'static str)> {
        lock(&self.events).iter().copied().collect()
    }
    pub fn stop(&self) {
        self.engine.stop();
        if let Some(c) = lock(&self.ai_cancel).take() {
            c.cancel();
        }
    }
    pub fn active(&self) -> bool {
        self.busy.load(Ordering::SeqCst) || lock(&self.ai_cancel).is_some()
    }
    fn event(&self, kind: &'static str) {
        let mut e = lock(&self.events);
        if e.len() >= MAX_EVENTS {
            e.pop_front();
        }
        e.push_back((s_persistence::now_ms() as f64, kind));
    }
}

pub fn build(
    db: Option<Arc<s_persistence::Db>>,
    knowledge: Arc<s_knowledge::Engine>,
    test: bool,
) -> Nts {
    Nts {
        engine: Arc::new(Notes::new(db, knowledge)),
        ai: Mutex::new(vec![]),
        ai_cancel: Mutex::new(None),
        events: Mutex::new(VecDeque::new()),
        timeline: Mutex::new(vec![]),
        busy: AtomicBool::new(false),
        test,
    }
}
#[cfg(test)]
pub fn inert(knowledge: Arc<s_knowledge::Engine>) -> Nts {
    build(None, knowledge, true)
}

fn map(e: NoteError) -> SError {
    let code = match e {
        NoteError::Invalid(_) | NoteError::Limit(_) => ErrorCode::InvalidInput,
        NoteError::NotFound => ErrorCode::NotFound,
        NoteError::Confirm => ErrorCode::ConfirmationInvalid,
        NoteError::Storage(_) => ErrorCode::Internal,
        _ => ErrorCode::Unavailable,
    };
    SError::new(code, e.key())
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
/// A write: other surfaces (Home, Atlas) read again.
fn changed(app: &AppHandle, st: &AppState) {
    st.atlas.invalidate();
    let _ = app.emit_to(MAIN, EV_CHANGED, ());
}
fn nid(id: u32) -> Result<i64, SError> {
    if id == 0 {
        return Err(SError::invalid("errors.input.invalid", "id"));
    }
    Ok(id.into())
}
fn sid(id: &str, prefix: &str) -> Result<(), SError> {
    if valid_id(id, prefix) {
        Ok(())
    } else {
        Err(SError::invalid("errors.input.invalid", "id"))
    }
}
fn short(s: &str, max: usize, field: &str) -> Result<(), SError> {
    if s.chars().count() > max {
        return Err(SError::invalid("errors.input.too_long", field));
    }
    Ok(())
}
fn lang(st: &AppState) -> &'static str {
    if lock(&st.prefs)["lang"].as_str() == Some("en") {
        "en"
    } else {
        "tr"
    }
}
fn owner(app: &AppHandle) -> Option<isize> {
    app.get_webview_window(MAIN)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
}
fn island(st: &AppState, ok: bool) {
    if st.notes.engine.settings().island {
        let k = if ok {
            NoticeKind::NoteDone
        } else {
            NoticeKind::NoteFailed
        };
        st.desktop
            .control_notice(k, crate::desktop_cmd::notice_key(k), "", None);
    }
}

// ── READ_ONLY ──

#[tauri::command]
#[specta::specta]
pub async fn notes_get_status(window: tauri::Window) -> Result<Status, SError> {
    work(&window, |_, st| st.notes.engine.status().map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_list(window: tauri::Window, query: Query) -> Result<Page, SError> {
    short(&query.text, 200, "text")?;
    if query.limit > MAX_PAGE || query.offset > 100_000 {
        return Err(SError::invalid("errors.input.out_of_range", "limit"));
    }
    for (v, p) in [(&query.space_id, "ns"), (&query.folder_id, "nf")] {
        if let Some(v) = v {
            sid(v, p)?;
        }
    }
    short(query.tag.as_deref().unwrap_or(""), 40, "tag")?;
    short(query.project_id.as_deref().unwrap_or(""), 64, "projectId")?;
    work(&window, move |_, st| st.notes.engine.list(&query).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_get(window: tauri::Window, id: u32) -> Result<Detail, SError> {
    let id = nid(id)?;
    work(&window, move |_, st| st.notes.engine.get(id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_titles(window: tauri::Window, text: String) -> Result<Vec<Ref>, SError> {
    short(&text, 200, "text")?;
    work(&window, move |_, st| st.notes.engine.titles(&text).map_err(map)).await
}

/// Safe reading events of a text (the editor's unsaved text too). `.1` = cut at the event limit.
#[tauri::command]
#[specta::specta]
pub async fn notes_render(window: tauri::Window, body: String) -> Result<(Vec<Ev>, bool), SError> {
    short(&body, MAX_BODY, "body")?;
    work(&window, move |_, _| Ok(s_notes::md::events(&body))).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_get_revisions(window: tauri::Window, id: u32) -> Result<Vec<Revision>, SError> {
    let id = nid(id)?;
    work(&window, move |_, st| st.notes.engine.revisions(id).map_err(map)).await
}

/// `revision` 0 = the note as it is now.
#[tauri::command]
#[specta::specta]
pub async fn notes_get_text(
    window: tauri::Window,
    id: u32,
    revision: u32,
) -> Result<RevisionText, SError> {
    let id = nid(id)?;
    work(&window, move |_, st| {
        st.notes.engine.text(id, revision.into()).map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_compare(window: tauri::Window, id: u32, a: u32, b: u32) -> Result<Diff, SError> {
    let id = nid(id)?;
    work(&window, move |_, st| {
        st.notes.engine.compare(id, a.into(), b.into()).map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_list_templates(window: tauri::Window) -> Result<Vec<Template>, SError> {
    work(&window, |_, st| st.notes.engine.templates(lang(st)).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_fill_template(
    window: tauri::Window,
    body: String,
    vars: Vars,
) -> Result<String, SError> {
    short(&body, MAX_TEMPLATE, "body")?;
    work(&window, move |_, st| st.notes.engine.fill(&body, &vars).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_daily_month(window: tauri::Window, month: String) -> Result<Vec<Day>, SError> {
    short(&month, 7, "month")?;
    work(&window, move |_, st| st.notes.engine.daily_month(&month).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_get_graph(window: tauri::Window, scope: GraphScope) -> Result<Graph, SError> {
    if let GraphScope::Space { id } = &scope {
        sid(id, "ns")?;
    }
    work(&window, move |_, st| st.notes.engine.graph(&scope).map_err(map)).await
}

/// A copied picture as a `data:` address (pictures only; SVG and other types are never shown).
#[tauri::command]
#[specta::specta]
pub async fn notes_get_picture(window: tauri::Window, id: String) -> Result<String, SError> {
    sid(&id, "na")?;
    work(&window, move |_, st| {
        let (mime, data) = st.notes.engine.picture(&id).map_err(map)?;
        Ok(format!("data:{mime};base64,{}", b64(&data)))
    })
    .await
}

fn b64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(d.len().div_ceil(3) * 4);
    for c in d.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                o.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                o.push('=');
            }
        }
    }
    o
}

// ── LOW_RISK: S's own records ──

#[tauri::command]
#[specta::specta]
pub async fn notes_create(window: tauri::Window, input: New) -> Result<u32, SError> {
    short(&input.title, MAX_TITLE, "title")?;
    short(&input.body, MAX_BODY, "body")?;
    work(&window, move |app, st| {
        let id = st.notes.engine.create(&input).map_err(map)?;
        changed(app, st);
        Ok(id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_save(window: tauri::Window, input: Save) -> Result<Saved, SError> {
    short(&input.title, MAX_TITLE, "title")?;
    short(&input.body, MAX_BODY, "body")?;
    nid(input.id)?;
    work(&window, move |app, st| {
        match st.notes.engine.save(&input) {
            Ok(s) => {
                if !s.conflict {
                    timeline(st, input.id.into());
                    changed(app, st);
                }
                Ok(s)
            }
            Err(e) => {
                if matches!(e, NoteError::Storage(_)) {
                    st.notes.event("saveFailed");
                    island(st, false);
                }
                Err(map(e))
            }
        }
    })
    .await
}

/// Opt-in: one Timeline entry per note and ten minutes, time only.
fn timeline(st: &AppState, id: i64) {
    if !st.notes.engine.settings().timeline {
        return;
    }
    let now = s_persistence::now_ms();
    {
        let mut t = lock(&st.notes.timeline);
        if t.iter().any(|(n, at)| *n == id && now - at < 600_000) {
            return;
        }
        t.retain(|(_, at)| now - at < 600_000);
        t.push((id, now));
    }
    let _ = st.activity.ingest(s_activity::model::Ingest {
        kind: s_activity::model::IngestKind::Note,
        at: now,
        duration_ms: None,
        project_id: None,
        workspace_id: None,
        session_id: None,
        subject: "S Note Studio".into(),
        dedup: format!("note:{id}:{}", now / 600_000),
    });
}

#[tauri::command]
#[specta::specta]
pub async fn notes_change(window: tauri::Window, id: u32, change: Change) -> Result<(), SError> {
    let id = nid(id)?;
    work(&window, move |app, st| {
        st.notes.engine.change(id, &change).map_err(map)?;
        changed(app, st);
        Ok(())
    })
    .await
}

/// Which of several notes with the same title a `[[link]]` means.
#[tauri::command]
#[specta::specta]
pub async fn notes_bind_link(
    window: tauri::Window,
    id: u32,
    key: String,
    target: u32,
) -> Result<(), SError> {
    let (id, target) = (nid(id)?, nid(target)?);
    short(&key, 400, "key")?;
    work(&window, move |app, st| {
        st.notes.engine.bind(id, &key, target).map_err(map)?;
        changed(app, st);
        Ok(())
    })
    .await
}

/// The note of a local day (`YYYY-MM-DD`, computed by the window in the user's time zone).
#[tauri::command]
#[specta::specta]
pub async fn notes_open_daily(window: tauri::Window, day: String, vars: Vars) -> Result<u32, SError> {
    short(&day, 10, "day")?;
    work(&window, move |app, st| {
        let id = st.notes.engine.daily(&day, lang(st), &vars).map_err(map)?;
        changed(app, st);
        Ok(id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_save_template(window: tauri::Window, input: TemplateInput) -> Result<String, SError> {
    short(&input.body, MAX_TEMPLATE, "body")?;
    if let Some(i) = &input.id {
        sid(i, "nt")?;
    }
    work(&window, move |_, st| st.notes.engine.save_template(&input).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_remove_template(window: tauri::Window, id: String) -> Result<(), SError> {
    sid(&id, "nt")?;
    work(&window, move |_, st| st.notes.engine.remove_template(&id).map_err(map)).await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_save_space(window: tauri::Window, input: SpaceInput) -> Result<String, SError> {
    if let Some(i) = &input.id {
        sid(i, "ns")?;
    }
    work(&window, move |app, st| {
        let id = st.notes.engine.save_space(&input).map_err(map)?;
        changed(app, st);
        Ok(id)
    })
    .await
}

/// The space and its folders go; its notes stay, without a place. Returns how many notes that is.
#[tauri::command]
#[specta::specta]
pub async fn notes_remove_space(window: tauri::Window, id: String) -> Result<u32, SError> {
    sid(&id, "ns")?;
    work(&window, move |app, st| {
        let n = st.notes.engine.remove_space(&id).map_err(map)?;
        changed(app, st);
        Ok(n)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_save_folder(window: tauri::Window, input: FolderInput) -> Result<String, SError> {
    sid(&input.space_id, "ns")?;
    for (v, p) in [(&input.id, "nf"), (&input.parent_id, "nf")] {
        if let Some(v) = v {
            sid(v, p)?;
        }
    }
    work(&window, move |app, st| {
        let id = st.notes.engine.save_folder(&input).map_err(map)?;
        changed(app, st);
        Ok(id)
    })
    .await
}

/// One folder goes; its notes and subfolders move one level up.
#[tauri::command]
#[specta::specta]
pub async fn notes_remove_folder(window: tauri::Window, id: String) -> Result<u32, SError> {
    sid(&id, "nf")?;
    work(&window, move |app, st| {
        let n = st.notes.engine.remove_folder(&id).map_err(map)?;
        changed(app, st);
        Ok(n)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_trash(window: tauri::Window, id: u32) -> Result<(), SError> {
    let id = nid(id)?;
    work(&window, move |app, st| {
        st.notes.engine.trash(id).map_err(map)?;
        changed(app, st);
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_restore(window: tauri::Window, id: u32) -> Result<(), SError> {
    let id = nid(id)?;
    work(&window, move |app, st| {
        st.notes.engine.restore(id).map_err(map)?;
        st.notes.event("recovered");
        changed(app, st);
        Ok(())
    })
    .await
}

/// Name a revision; `revision` 0 keeps the note as it is now under that name.
#[tauri::command]
#[specta::specta]
pub async fn notes_label_revision(
    window: tauri::Window,
    id: u32,
    revision: u32,
    label: String,
) -> Result<(), SError> {
    let id = nid(id)?;
    short(&label, 80, "label")?;
    work(&window, move |_, st| {
        st.notes.engine.label(id, revision.into(), &label).map_err(map)
    })
    .await
}

/// An older text becomes the newest; what it replaces stays in the history. `base` = the revision on screen.
#[tauri::command]
#[specta::specta]
pub async fn notes_revert(
    window: tauri::Window,
    id: u32,
    revision: u32,
    base: u32,
) -> Result<Saved, SError> {
    let id = nid(id)?;
    work(&window, move |app, st| {
        let s = st.notes.engine.revert(id, revision.into(), base).map_err(map)?;
        if !s.conflict {
            st.notes.event("recovered");
            changed(app, st);
        }
        Ok(s)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_set_settings(window: tauri::Window, settings: Settings) -> Result<Settings, SError> {
    work(&window, move |_, st| st.notes.engine.set_settings(settings).map_err(map)).await
}

/// A file the user picks: copied into S (≤ 10 MB) or only remembered where it is. `Ok(None)` = cancelled.
#[tauri::command]
#[specta::specta]
pub async fn notes_attach_file(
    window: tauri::Window,
    id: u32,
    copy: bool,
) -> Result<Option<Attachment>, SError> {
    let id = nid(id)?;
    work(&window, move |app, st| {
        let title = if lang(st) == "en" { "Attach a file" } else { "Dosya ekle" };
        let Some(p) = crate::picker::pick_any(owner(app), title)
            .map_err(|_| SError::internal("errors.knowledge.picker"))?
        else {
            return Ok(None);
        };
        let a = st.notes.engine.attach_file(id, &p, copy).map_err(map)?;
        changed(app, st);
        Ok(Some(a))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_detach(window: tauri::Window, id: String) -> Result<(), SError> {
    sid(&id, "na")?;
    work(&window, move |app, st| {
        st.notes.engine.detach(&id).map_err(map)?;
        changed(app, st);
        Ok(())
    })
    .await
}

/// The picture open in S Vision, exactly as it is shown there (masks included), becomes an attachment. The
/// original capture is never part of it.
#[tauri::command]
#[specta::specta]
pub async fn notes_attach_vision(
    window: tauri::Window,
    id: u32,
    image: String,
    rev: u32,
) -> Result<Attachment, SError> {
    let id = nid(id)?;
    short(&image, 64, "image")?;
    work(&window, move |app, st| {
        if !st.modules.usable("vision") {
            return Err(SError::unavailable("nt.err.visionOff"));
        }
        let png = st.vision.engine.export(&image, rev)?;
        let a = st
            .notes
            .engine
            .attach_bytes(id, "s-vision.png", &png)
            .map_err(map)?;
        changed(app, st);
        Ok(a)
    })
    .await
}

/// A note from a work session's own notes; it remembers which session revision the text came from.
#[tauri::command]
#[specta::specta]
pub async fn notes_from_session(window: tauri::Window, session: String) -> Result<u32, SError> {
    if !s_session::engine::valid_id(&session, "se") {
        return Err(SError::invalid("errors.input.invalid", "session"));
    }
    work(&window, move |app, st| {
        if !st.modules.usable("sessions") {
            return Err(SError::unavailable("nt.err.sessionOff"));
        }
        let full = st
            .session
            .engine
            .get(&session)
            .map_err(|_| SError::new(ErrorCode::NotFound, "nt.err.notFound"))?;
        let d = full
            .doc
            .ok_or_else(|| SError::new(ErrorCode::NotFound, "nt.err.notFound"))?;
        let en = lang(st) == "en";
        let n = &d.notes;
        let mut body = String::new();
        for (tr, en_t, v) in [
            ("Hedef", "Goal", &n.goal),
            ("Sonraki adımlar", "Next steps", &n.next_steps),
            ("Engeller", "Blockers", &n.blockers),
            ("Son durum", "Last state", &n.last_state),
            ("Notlar", "Notes", &n.free),
        ] {
            if !v.trim().is_empty() {
                body.push_str(&format!("## {}\n\n{}\n\n", if en { en_t } else { tr }, v.trim()));
            }
        }
        let id = st
            .notes
            .engine
            .create(&New {
                title: d.name.chars().take(MAX_TITLE).collect(),
                body,
                space_id: None,
                folder_id: None,
                project_id: d
                    .project_id
                    .clone()
                    .filter(|p| st.projects.get(p).is_ok()),
                tags: vec![],
                sources: vec![Source::Session {
                    id: session.clone(),
                    name: d.name.chars().take(120).collect(),
                    revision: full.summary.revision as u32,
                }],
            })
            .map_err(map)?;
        changed(app, st);
        Ok(id)
    })
    .await
}

// ── import / export: files the user picked ──

/// Windows folder dialog → what would be imported (names, sizes, counts only). `Ok(None)` = cancelled.
#[tauri::command]
#[specta::specta]
pub async fn notes_pick_import(
    window: tauri::Window,
    folder: bool,
) -> Result<Option<ImportPreview>, SError> {
    work(&window, move |app, st| {
        let en = lang(st) == "en";
        let picked = if folder {
            let t = if en { "Import a folder of notes" } else { "Not klasörü içe aktar" };
            crate::picker::pick_folder(owner(app), t)
        } else {
            let t = if en { "Import a note" } else { "Not içe aktar" };
            crate::picker::pick_notes(owner(app), t)
        }
        .map_err(|_| SError::internal("errors.knowledge.picker"))?;
        match picked {
            None => Ok(None),
            Some(p) => st.notes.engine.plan_import(&p).map(Some).map_err(map),
        }
    })
    .await
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtProgress")]
pub struct Progress {
    pub done: u32,
    pub total: u32,
}

#[tauri::command]
#[specta::specta]
pub async fn notes_run_import(window: tauri::Window, input: ImportInput) -> Result<ImportDone, SError> {
    if let Some(s) = &input.space_id {
        sid(s, "ns")?;
    }
    work(&window, move |app, st| {
        st.notes.busy.store(true, Ordering::SeqCst);
        let mut last = std::time::Instant::now();
        let r = st.notes.engine.run_import(&input, &mut |done, total| {
            if last.elapsed().as_millis() > 200 || done == total {
                last = std::time::Instant::now();
                let _ = app.emit_to(MAIN, EV_PROGRESS, Progress { done, total });
            }
        });
        st.notes.busy.store(false, Ordering::SeqCst);
        st.notes.event(if r.is_ok() { "imported" } else { "importFailed" });
        island(st, r.is_ok());
        changed(app, st);
        r.map_err(map)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn notes_cancel(window: tauri::Window, state: tauri::State<'_, AppState>) -> Result<bool, SError> {
    only(&window, &[MAIN])?;
    Ok(state.notes.engine.stop())
}

#[tauri::command]
#[specta::specta]
pub async fn notes_plan_export(window: tauri::Window, input: ExportInput) -> Result<ExportPreview, SError> {
    match &input.what {
        What::Notes { ids } if ids.is_empty() || ids.len() > 5000 => {
            return Err(SError::invalid("errors.input.out_of_range", "ids"));
        }
        What::Space { id } => sid(id, "ns")?,
        _ => {}
    }
    work(&window, move |_, st| st.notes.engine.plan_export(&input).map_err(map)).await
}

/// Asks where, then writes into a new folder there. `Ok(None)` = the folder dialog was cancelled.
#[tauri::command]
#[specta::specta]
pub async fn notes_run_export(window: tauri::Window, token: String) -> Result<Option<ExportDone>, SError> {
    if !s_security::confirm::valid_token(&token) {
        return Err(SError::new(ErrorCode::ConfirmationInvalid, "nt.err.confirm"));
    }
    work(&window, move |app, st| {
        let en = lang(st) == "en";
        let t = if en { "Export notes to" } else { "Notları dışa aktar" };
        let Some(p) = crate::picker::pick_folder(owner(app), t)
            .map_err(|_| SError::internal("errors.knowledge.picker"))?
        else {
            return Ok(None);
        };
        let now = chrono_like(s_persistence::now_ms());
        let name = format!("{} {now}", if en { "S Notes" } else { "S Notlar" });
        let r = st.notes.engine.run_export(&token, &p, &name, lang(st));
        st.notes.event(if r.is_ok() { "exported" } else { "exportFailed" });
        island(st, r.is_ok());
        r.map(Some).map_err(map)
    })
    .await
}

/// `YYYY-MM-DD HHMM` (UTC; part of a folder name only).
fn chrono_like(ms: i64) -> String {
    let s = ms / 1000;
    let (days, rem) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // civil from days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}{:02}", rem / 3600, rem % 3600 / 60)
}

// ── CONFIRMATION_REQUIRED ──

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtPurgePlan")]
pub struct PurgePlan {
    pub token: String,
    pub titles: Vec<String>,
}

/// What a permanent deletion would remove. `id` None = the whole trash.
#[tauri::command]
#[specta::specta]
pub async fn notes_plan_purge(window: tauri::Window, id: Option<u32>) -> Result<PurgePlan, SError> {
    let id = id.map(nid).transpose()?;
    work(&window, move |_, st| {
        let (token, titles) = st.notes.engine.plan_purge(id).map_err(map)?;
        Ok(PurgePlan { token, titles })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_execute_purge(window: tauri::Window, token: String) -> Result<u32, SError> {
    work(&window, move |app, st| {
        let n = st.notes.engine.purge(&token).map_err(map)?;
        st.audit.record("notes.purge", &n.to_string(), "");
        changed(app, st);
        Ok(n)
    })
    .await
}

// ── writing assistant: the Assistant's single-request API, text only ──

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtAiPlan")]
pub struct AiPlan {
    pub request: VisualPlan,
    /// exactly what the model would receive
    pub system: String,
    pub prompt: String,
}

fn chat_model(st: &AppState) -> Result<(AsstProvider, String), SError> {
    let set = st.assistant.settings();
    if set.provider == AsstProvider::Local {
        return Err(SError::unavailable("nt.err.noModel"));
    }
    let model = set
        .providers
        .iter()
        .find(|p| p.id == set.provider)
        .and_then(|p| p.model.clone())
        .filter(|m| !m.is_empty())
        .ok_or_else(|| SError::unavailable("nt.err.noModel"))?;
    Ok((set.provider, model))
}
fn asst(e: AsstError) -> SError {
    match e {
        AsstError::Confirm | AsstError::Changed | AsstError::Expired => {
            SError::new(ErrorCode::ConfirmationInvalid, "nt.err.confirm")
        }
        AsstError::NoModel | AsstError::NoKey => SError::unavailable("nt.err.noModel"),
        _ => SError::unavailable(e.key()),
    }
}
fn digest(text: &str) -> String {
    s_knowledge::fsx::sha256_hex(text.as_bytes()).unwrap_or_default()
}

/// Prepare a request with the selected text only: provider, model, host, cost class and the exact texts. Nothing is
/// sent. The approval is bound to this text and the note's revision.
#[tauri::command]
#[specta::specta]
pub async fn notes_ai_plan(
    window: tauri::Window,
    id: u32,
    base: u32,
    text: String,
    task: ai::Task,
) -> Result<AiPlan, SError> {
    let id = nid(id)?;
    if text.trim().is_empty() || text.chars().count() > ai::MAX_TEXT {
        return Err(SError::invalid("errors.input.out_of_range", "text"));
    }
    work(&window, move |_, st| {
        if !st.modules.usable("assistant") {
            return Err(SError::unavailable("nt.err.assistantOff"));
        }
        let note = st.notes.engine.get(id).map_err(map)?;
        if note.note.revision != base || note.note.trashed_at.is_some() {
            return Err(SError::new(ErrorCode::ConfirmationInvalid, "nt.err.changed"));
        }
        let (provider, model) = chat_model(st)?;
        let (system, prompt) = ai::prompt(task, &text, &s_security::confirm::random_hex(6));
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
        let mut p = lock(&st.notes.ai);
        // one prepared request at a time
        for old in p.drain(..) {
            st.assistant.visual_drop(&old.token);
        }
        p.push(AiPending {
            token: request.token.clone(),
            note: id,
            revision: base,
            digest: digest(&text),
            external: request.external,
            provider,
            model,
        });
        Ok(AiPlan {
            request,
            system,
            prompt,
        })
    })
    .await
}

/// Send the approved request once. Refused if the selected text or the note changed since it was shown. The answer
/// is a suggestion: nothing in the note changes here.
#[tauri::command]
#[specta::specta]
pub async fn notes_ai_run(window: tauri::Window, token: String, text: String) -> Result<String, SError> {
    short(&text, ai::MAX_TEXT, "text")?;
    work(&window, move |_, st| {
        let invalid = || SError::new(ErrorCode::ConfirmationInvalid, "nt.err.confirm");
        let p = {
            let mut l = lock(&st.notes.ai);
            let i = l.iter().position(|x| x.token == token).ok_or_else(invalid)?;
            l.remove(i)
        };
        let fresh = st
            .notes
            .engine
            .get(p.note)
            .is_ok_and(|d| d.note.revision == p.revision && d.note.trashed_at.is_none());
        if !fresh || digest(&text) != p.digest {
            st.assistant.visual_drop(&p.token);
            return Err(SError::new(ErrorCode::ConfirmationInvalid, "nt.err.changed"));
        }
        let via = if st.notes.test && p.external {
            match std::env::var(TEST_AI_PORT)
                .ok()
                .and_then(|x| x.parse::<u16>().ok())
                .filter(|x| *x >= 1024)
            {
                Some(port) => Some(Loopback { port }),
                None => {
                    st.assistant.visual_drop(&p.token);
                    return Err(SError::unavailable("nt.err.testOnly"));
                }
            }
        } else {
            None
        };
        if p.external {
            // provider and model only: never the text or the answer
            st.audit.record("notes.share", p.provider.as_str(), &p.model);
        }
        let cancel = Cancel::new();
        *lock(&st.notes.ai_cancel) = Some(cancel.clone());
        let r = st.assistant.visual_run(
            via.as_ref().map(|l| l as &dyn Transport),
            &p.token,
            None,
            &cancel,
            &mut |_| {},
        );
        *lock(&st.notes.ai_cancel) = None;
        let a = r.map_err(asst)?;
        Ok(a.text.chars().take(ai::MAX_ANSWER).collect())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn notes_ai_drop(window: tauri::Window, token: String) -> Result<(), SError> {
    work(&window, move |_, st| {
        let mut l = lock(&st.notes.ai);
        if let Some(i) = l.iter().position(|x| x.token == token) {
            let p = l.remove(i);
            st.assistant.visual_drop(&p.token);
        }
        if let Some(c) = lock(&st.notes.ai_cancel).take() {
            c.cancel();
        }
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_are_closed_types() {
        // a path, a command or an extra field cannot be smuggled into an input
        assert!(serde_json::from_str::<New>(r#"{"title":"a","body":"b","spaceId":null,"folderId":null,"projectId":null,"tags":[],"sources":[],"path":"C:\\x"}"#).is_err());
        assert!(serde_json::from_str::<Change>(r#"{"kind":"Run","cmd":"x"}"#).is_err());
        assert!(serde_json::from_str::<Source>(r#"{"kind":"web","title":"t","url":"https://a","doi":null,"accessedAt":null,"script":1}"#).is_err());
        assert!(serde_json::from_str::<ImportInput>(r#"{"token":"x","spaceId":null,"duplicates":"skip","path":"C:\\"}"#).is_err());
        assert!(serde_json::from_str::<GraphScope>(r#"{"kind":"file","path":"x"}"#).is_err());
        assert!(nid(0).is_err() && sid("../x", "ns").is_err() && sid("ns0123456789abcdef", "ns").is_ok());
        assert_eq!(b64(b"Ma"), "TWE=");
        assert_eq!(b64(b"Man"), "TWFu");
        assert_eq!(chrono_like(0), "1970-01-01 0000");
        assert_eq!(chrono_like(1_797_000_000_000), "2026-12-12 1440");
    }
}

/// Where other surfaces open a note: Note Studio when it is on, the Knowledge note view otherwise.
pub fn note_href(st: &AppState, id: impl std::fmt::Display) -> String {
    if st.modules.usable("notes") {
        format!("#/notes/note/{id}")
    } else {
        format!("#/knowledge/notes/{id}")
    }
}
