//! The Timeline: one chronological list assembled from S's own records. Events the hub stored, Focus sessions and
//! breaks, and — read in place, never copied — AI sessions, workspace activations, storage scans and automation
//! runs, plus the optional app intervals. Every row is re-validated on the way out (ids, subjects, times).
use crate::interval::{self, Iv};
use crate::model::*;
use s_persistence::Db;
use std::collections::HashMap;

pub const MAX_RANGE_MS: i64 = 62 * 86_400_000;
pub const MAX_LIMIT: u32 = 5_000;
const ROWS: u32 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryError {
    Invalid(&'static str),
    Storage,
}

impl From<s_persistence::PersistError> for QueryError {
    fn from(_: s_persistence::PersistError) -> Self {
        QueryError::Storage
    }
}

/// Case-insensitive, Turkish-aware folding for search (İ/ı/ş/ğ/ç/ö/ü → ASCII).
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'ı' | 'i' | 'î' | 'ì' | 'í' => 'i',
            'ş' => 's',
            'ğ' => 'g',
            'ç' => 'c',
            'ö' | 'ô' => 'o',
            'ü' | 'û' => 'u',
            'â' | 'à' | 'á' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            '\u{0307}' => '\0',
            c => c,
        })
        .filter(|c| *c != '\0')
        .collect()
}

pub(crate) fn ts(v: f64, field: &'static str) -> Result<i64, QueryError> {
    if !v.is_finite() || v < MIN_TS as f64 || v > 4_102_444_800_000.0 {
        return Err(QueryError::Invalid(field));
    }
    Ok(v as i64)
}

fn opt_ref(v: &Option<String>, field: &'static str) -> Result<(), QueryError> {
    match v {
        Some(s) if !valid_ref(s, 24) => Err(QueryError::Invalid(field)),
        _ => Ok(()),
    }
}

/// `#/projects/<id>` only for ids of the registry's form (p + 16 hex).
fn project_route(id: &Option<String>) -> Option<String> {
    id.as_deref()
        .filter(|p| {
            p.len() == 17 && p.starts_with('p') && p[1..].bytes().all(|b| b.is_ascii_hexdigit())
        })
        .map(|p| format!("#/projects/{p}"))
}

fn subject(s: &str) -> String {
    safe_subject(s).unwrap_or_default()
}

fn ids(v: Option<String>, max: usize) -> Option<String> {
    v.filter(|s| valid_ref(s, max))
}

#[allow(clippy::too_many_arguments)]
fn ev(
    id: String,
    kind: TlKind,
    event: &str,
    source: ActSource,
    start: i64,
    end: Option<i64>,
    dur: Option<i64>,
    project: Option<String>,
    workspace: Option<String>,
    session: Option<String>,
    evidence: &str,
    confidence: ActConfidence,
    subj: &str,
    state: Option<String>,
    route: Option<String>,
) -> TimelineEvent {
    TimelineEvent {
        id,
        kind,
        event: event.into(),
        source,
        start: start as f64,
        end: end.map(|e| e.max(start) as f64),
        duration_ms: dur.map(|d| d.max(0) as f64),
        project_id: ids(project, 24),
        workspace_id: ids(workspace, 24),
        session_id: ids(session, 40),
        evidence: evidence.into(),
        confidence,
        subject: subject(subj),
        state: state.map(|s| {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(24)
                .collect()
        }),
        route,
    }
}

/// Merge consecutive intervals of the same app separated by less than `join` ms.
pub(crate) fn merge_apps(rows: Vec<(String, i64, i64)>, join: i64) -> Vec<(String, i64, i64)> {
    let mut out: Vec<(String, i64, i64)> = vec![];
    for (a, s, e) in rows {
        match out.last_mut() {
            Some(l) if l.0 == a && s - l.2 <= join => l.2 = l.2.max(e),
            _ => out.push((a, s, e)),
        }
    }
    out
}

pub fn timeline(
    db: &Db,
    q: &TimelineQuery,
    app_tracking: bool,
) -> Result<TimelineResult, QueryError> {
    let from = ts(q.from, "from")?;
    let to = ts(q.to, "to")?;
    if to <= from || to - from > MAX_RANGE_MS {
        return Err(QueryError::Invalid("range"));
    }
    if q.limit == 0 || q.limit > MAX_LIMIT {
        return Err(QueryError::Invalid("limit"));
    }
    opt_ref(&q.project_id, "projectId")?;
    opt_ref(&q.workspace_id, "workspaceId")?;
    let needle = match &q.text {
        Some(t) if t.chars().count() > 80 || t.chars().any(|c| c.is_control()) => {
            return Err(QueryError::Invalid("text"));
        }
        Some(t) if !t.trim().is_empty() => Some(fold(t.trim())),
        _ => None,
    };
    let want = |k: TlKind| q.kinds.is_empty() || q.kinds.contains(&k);
    let mut out: Vec<TimelineEvent> = vec![];

    // hub events
    if want(TlKind::Project) || want(TlKind::Knowledge) || want(TlKind::System) || want(TlKind::Ai)
    {
        for r in db.act_events_range(from, to, ROWS)? {
            let Some(k) = IngestKind::parse(&r.kind) else {
                continue;
            };
            if !want(k.lane()) {
                continue;
            }
            let (event, route) = match k {
                IngestKind::ProjectOpened => ("projectOpened", project_route(&r.project_id)),
                IngestKind::KnowledgeIndexed => ("knowledgeIndexed", Some("#/knowledge".into())),
                IngestKind::SystemWarning => ("systemWarning", Some("#/system".into())),
                IngestKind::ControlAction => ("controlAction", Some("#/control/history".into())),
                IngestKind::AiTask => ("aiTask", Some("#/ai".into())),
                IngestKind::VoiceSession => ("voiceSession", Some("#/assistant".into())),
                IngestKind::Backup => ("backupCreated", Some("#/backup".into())),
                IngestKind::Session => ("sessionRestored", Some("#/sessions".into())),
                IngestKind::Note => ("noteSaved", Some("#/notes".into())),
            };
            out.push(ev(
                format!("ev:{}", r.id),
                k.lane(),
                event,
                k.source(),
                r.at,
                r.duration_ms.map(|d| r.at + d),
                r.duration_ms,
                r.project_id,
                r.workspace_id,
                r.session_id,
                k.evidence(),
                ActConfidence::parse(&r.confidence).unwrap_or(ActConfidence::Observed),
                &r.subject,
                None,
                route,
            ));
        }
    }

    // focus sessions and breaks
    let sessions = db.focus_range(from, to, ROWS)?;
    let sess_project: HashMap<String, (Option<String>, Option<String>)> = sessions
        .iter()
        .map(|s| (s.id.clone(), (s.project_id.clone(), s.workspace_id.clone())))
        .collect();
    if want(TlKind::Focus) {
        for s in &sessions {
            let end = s.ended_at.unwrap_or(s.last_seen);
            out.push(ev(
                format!("fs:{}", s.id),
                TlKind::Focus,
                "focusSession",
                ActSource::Focus,
                s.started_at,
                Some(end),
                Some(s.active_ms),
                s.project_id.clone(),
                s.workspace_id.clone(),
                Some(s.id.clone()),
                "s-focus",
                ActConfidence::Verified,
                Mode::parse(&s.mode).map(Mode::as_str).unwrap_or(""),
                Some(s.state.clone()),
                Some("#/focus".into()),
            ));
        }
    }
    if want(TlKind::Break) {
        for (sid, iv) in db.focus_intervals_range(from, to, ROWS)? {
            if iv.kind != "break" {
                continue;
            }
            let (p, w) = sess_project.get(&sid).cloned().unwrap_or((None, None));
            let end = iv.end_at.unwrap_or(iv.start_at);
            out.push(ev(
                format!("fb:{sid}:{}", iv.seq),
                TlKind::Break,
                "focusBreak",
                ActSource::Focus,
                iv.start_at,
                Some(end),
                Some(end - iv.start_at),
                p,
                w,
                Some(sid),
                "s-focus",
                ActConfidence::Verified,
                "",
                None,
                Some("#/focus".into()),
            ));
        }
    }

    // other engines' own history (read in place)
    if want(TlKind::Ai) {
        for s in db.src_ai(from, to, ROWS)? {
            let testing = s.extra.as_deref() == Some("testing");
            out.push(ev(
                format!("ai:{}", s.id),
                TlKind::Ai,
                "aiSession",
                ActSource::Ai,
                s.start,
                s.end,
                s.end.map(|e| e - s.start),
                s.project_id,
                None,
                Some(s.id),
                "hook",
                ActConfidence::Reported,
                &s.subject,
                Some(if testing { "testing".into() } else { s.state }),
                Some("#/ai".into()),
            ));
        }
    }
    if want(TlKind::Workspace) {
        for s in db.src_workspaces(from, to, ROWS)? {
            let restore = s.extra.as_deref() == Some("restore");
            out.push(ev(
                format!("ws:{}", s.id),
                TlKind::Workspace,
                if restore {
                    "workspaceRestore"
                } else {
                    "workspaceActivate"
                },
                ActSource::Workspaces,
                s.start,
                s.end,
                s.end.map(|e| e - s.start),
                s.project_id,
                s.workspace_id,
                None,
                "s-workspaces",
                ActConfidence::Verified,
                &s.subject,
                Some(s.state),
                Some("#/workspaces".into()),
            ));
        }
    }
    if want(TlKind::Storage) {
        for s in db.src_storage(from, to, ROWS)? {
            out.push(ev(
                format!("st:{}", s.id),
                TlKind::Storage,
                "storageScan",
                ActSource::Storage,
                s.start,
                s.end,
                s.end.map(|e| e - s.start),
                s.project_id,
                None,
                None,
                "s-storage",
                ActConfidence::Verified,
                &s.subject,
                Some(s.state),
                Some("#/storage".into()),
            ));
        }
    }
    if want(TlKind::Automation) {
        for s in db.src_automation(from, to, ROWS)? {
            out.push(ev(
                format!("au:{}", s.id),
                TlKind::Automation,
                "automationRun",
                ActSource::Automation,
                s.start,
                s.end,
                s.end.map(|e| e - s.start),
                None,
                None,
                Some(s.id.clone()),
                "s-automation",
                ActConfidence::Verified,
                &s.subject,
                Some(s.state),
                Some("#/automations/runs".into()),
            ));
        }
    }
    if want(TlKind::App) {
        for (i, (app, s, e)) in merge_apps(db.app_range(from, to)?, 10_000)
            .into_iter()
            .enumerate()
        {
            out.push(ev(
                format!("ap:{s}:{i}"),
                TlKind::App,
                "appActive",
                ActSource::Apps,
                s,
                Some(e),
                Some(e - s),
                None,
                None,
                None,
                "s-observer",
                ActConfidence::Observed,
                &app,
                None,
                None,
            ));
        }
    }

    out.retain(|e| {
        q.project_id
            .as_ref()
            .is_none_or(|p| e.project_id.as_ref() == Some(p))
            && q.workspace_id
                .as_ref()
                .is_none_or(|w| e.workspace_id.as_ref() == Some(w))
            && needle
                .as_ref()
                .is_none_or(|n| fold(&e.subject).contains(n.as_str()))
    });
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then_with(|| a.id.cmp(&b.id)));
    let truncated = out.len() > q.limit as usize;
    out.truncate(q.limit as usize);

    let up: Vec<Iv> = db.uptime_range(from, to)?;
    let coverage = interval::union(interval::clip(&up, from, to))
        .into_iter()
        .map(|(a, b)| Span {
            start: a as f64,
            end: b as f64,
        })
        .collect();
    Ok(TimelineResult {
        events: out,
        truncated,
        coverage,
        app_tracking,
    })
}
