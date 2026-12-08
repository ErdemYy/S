//! Phase 19 — Unified Experience (ADR-0029). Pure rules that join what the other engines already hold into one
//! shared view: the *one* active project rule, the shared work context, the Activity Center feed (derived from the
//! Timeline — nothing is copied or stored again), the Approval Center (a read-only index: every approval is still
//! decided by its own engine with its own single-use token) and the Privacy Center states.
//!
//! Nothing here reads, stores or sends anything by itself: the shell gathers the inputs from the engines and their
//! existing boundaries, this module only decides. No token, prompt, transcript, document text or memory content
//! ever enters these types.
use serde::Serialize;
use specta::Type;

// ── shared context ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniRef")]
pub struct Ref {
    pub id: String,
    pub name: String,
}

/// Why S considers a project the active one (shown to the user, never hidden).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniProjectBasis")]
pub enum ProjectBasis {
    /// the running / paused Focus session was started for it
    Focus,
    /// the active workspace belongs to it
    Workspace,
    /// the project the user worked with last in S
    Recent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniActiveProject")]
pub struct ActiveProject {
    pub id: String,
    pub name: String,
    pub basis: ProjectBasis,
}

/// The single active project rule used by Home, S Command, the Island and the Assistant (one source of truth):
/// a live Focus session's declared project, else the active workspace's project, else the most recent project.
/// A candidate that is no longer a visible registered project is skipped (`known`).
pub fn active_project(
    focus: Option<&str>,
    workspace: Option<&str>,
    recent: Option<&str>,
    known: &[Ref],
) -> Option<ActiveProject> {
    let pick = |id: Option<&str>, basis| {
        let id = id?;
        known.iter().find(|p| p.id == id).map(|p| ActiveProject {
            id: p.id.clone(),
            name: p.name.clone(),
            basis,
        })
    };
    pick(focus, ProjectBasis::Focus)
        .or_else(|| pick(workspace, ProjectBasis::Workspace))
        .or_else(|| pick(recent, ProjectBasis::Recent))
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniTask")]
pub struct TaskBrief {
    pub id: String,
    /// the user's own task title (never the prompt or the result)
    pub title: String,
    pub state: String,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniPersonal")]
pub struct PersonalCtx {
    /// Personal Intelligence master switch
    pub enabled: bool,
    /// approved, enabled memories (a count only — content never leaves the engine here)
    pub memories: u32,
    pub goals_open: u32,
    pub assistant_memory: bool,
    pub island: bool,
    pub atlas: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniContext")]
pub struct Context {
    pub generated_at: f64,
    pub active_project: Option<ActiveProject>,
    pub workspace: Option<Ref>,
    /// running | paused | break (None = no live Focus session)
    pub focus: Option<String>,
    pub ai_running: u32,
    pub ai_awaiting: u32,
    /// completed tasks the user has not reviewed yet
    pub ai_review: u32,
    /// unfinished tasks, newest first (≤ 5)
    pub ai_tasks: Vec<TaskBrief>,
    pub approvals: u32,
    pub personal: PersonalCtx,
    /// granted Knowledge sources (None = the index cannot be read now)
    pub knowledge_sources: Option<u32>,
    /// the Windows control profile the user applied last (None = none / unknown)
    pub control_profile: Option<String>,
    /// active health alerts (i18n rule keys) from the cached sampler
    pub alerts: Vec<String>,
    /// newest Activity Center items (≤ 5)
    pub recent: Vec<ActivityItem>,
    pub unread: u32,
    /// Phase 17 is not verified: remote access stays locked (no listener)
    pub remote_locked: bool,
}

pub const AI_LIVE: [&str; 6] = [
    "queued",
    "starting",
    "preparingWorkspace",
    "running",
    "waitingForDependency",
    "waitingForUser",
];

/// Count AI task states for the context (running / awaiting approval / waiting for review) and keep a few briefs.
pub fn ai_counts(tasks: &[(TaskBrief, Option<String>, f64)]) -> (u32, u32, u32, Vec<TaskBrief>) {
    let running = tasks
        .iter()
        .filter(|(t, _, _)| AI_LIVE.contains(&t.state.as_str()))
        .count() as u32;
    let awaiting = tasks
        .iter()
        .filter(|(t, _, _)| t.state == "awaitingApproval")
        .count() as u32;
    let review = tasks
        .iter()
        .filter(|(t, r, _)| t.state == "completed" && r.as_deref() == Some("pending"))
        .count() as u32;
    let mut open: Vec<&(TaskBrief, Option<String>, f64)> = tasks
        .iter()
        .filter(|(t, _, _)| {
            AI_LIVE.contains(&t.state.as_str())
                || t.state == "awaitingApproval"
                || t.state == "draft"
        })
        .collect();
    open.sort_by(|a, b| b.2.total_cmp(&a.2));
    (
        running,
        awaiting,
        review,
        open.into_iter()
            .take(5)
            .map(|(t, _, _)| t.clone())
            .collect(),
    )
}

// ── Activity Center ────────────────────────────────────────────────────────

/// One Activity Center line. Derived on request from S's own records (Timeline events, pending approvals,
/// recommendations, cached alerts); nothing is stored again. `subject` is a record label, never content.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniActivity")]
pub struct ActivityItem {
    /// stable key (duplicate suppression, read state)
    pub key: String,
    /// ai | automation | focus | control | knowledge | storage | project | workspace | voice | approval |
    /// personal | system
    pub category: String,
    /// i18n sub-key of the event (Timeline event key, or a `uni.ev.*` key)
    pub event: String,
    pub subject: String,
    pub at: f64,
    pub state: Option<String>,
    /// typed in-app route (hash) of the related screen
    pub href: String,
    pub unread: bool,
    /// identical events merged into this one (duplicate suppression)
    pub count: u32,
    pub project_id: Option<String>,
}

/// Raw input for one feed line (the shell maps each engine's record into this).
#[derive(Debug, Clone, PartialEq)]
pub struct RawActivity {
    pub category: String,
    pub event: String,
    pub subject: String,
    pub at: f64,
    pub state: Option<String>,
    pub href: String,
    pub project_id: Option<String>,
    /// identity of the underlying record (stable across calls)
    pub id: String,
}

/// Same event about the same subject inside this window is shown once (with a count).
pub const DEDUP_MS: f64 = 60_000.0;
pub const FEED_MAX: usize = 200;

pub const CATEGORIES: [&str; 12] = [
    "ai",
    "automation",
    "focus",
    "control",
    "knowledge",
    "storage",
    "project",
    "workspace",
    "voice",
    "approval",
    "personal",
    "system",
];

/// Timeline lane → Activity Center category and the in-app route it opens. Unknown lanes are dropped.
pub fn lane(lane: &str, project_id: Option<&str>) -> Option<(&'static str, String)> {
    let r = match lane {
        "ai" => ("ai", "#/ai/tasks".to_owned()),
        "automation" => ("automation", "#/automations/runs".to_owned()),
        "focus" | "break" => ("focus", "#/focus".to_owned()),
        "knowledge" => ("knowledge", "#/knowledge".to_owned()),
        "storage" => ("storage", "#/storage".to_owned()),
        "system" => ("system", "#/system".to_owned()),
        "workspace" => ("workspace", "#/workspaces".to_owned()),
        "project" => (
            "project",
            match project_id.filter(|p| crate::guard::valid_ref_id(p)) {
                Some(p) => format!("#/projects/{p}"),
                None => "#/projects".to_owned(),
            },
        ),
        // app observation (opt-in) is personal history: it stays on the Timeline, not in the Activity Center
        _ => return None,
    };
    Some(r)
}

/// Build the feed: filter categories, newest first, merge duplicates inside `DEDUP_MS`, mark unread items
/// (newer than the user's read mark) and bound the result.
pub fn feed(
    mut raw: Vec<RawActivity>,
    seen_until: f64,
    category: Option<&str>,
    limit: usize,
) -> Vec<ActivityItem> {
    raw.retain(|r| category.is_none_or(|c| r.category == c));
    raw.sort_by(|a, b| b.at.total_cmp(&a.at));
    let mut out: Vec<ActivityItem> = Vec::new();
    for r in raw {
        if let Some(prev) = out.iter_mut().rev().take(8).find(|p| {
            p.category == r.category
                && p.event == r.event
                && p.subject == r.subject
                && (p.at - r.at).abs() <= DEDUP_MS
        }) {
            prev.count += 1;
            continue;
        }
        out.push(ActivityItem {
            key: format!("{}:{}", r.category, r.id),
            unread: r.at > seen_until,
            category: r.category,
            event: r.event,
            subject: r.subject,
            at: r.at,
            state: r.state,
            href: r.href,
            count: 1,
            project_id: r.project_id,
        });
        if out.len() >= limit.min(FEED_MAX) {
            break;
        }
    }
    out
}

// ── Approval Center ────────────────────────────────────────────────────────

/// One pending approval, as an index entry. It never carries the engine's token: the user approves or rejects on
/// the owning screen (`href`), where the engine re-validates its own single-use plan.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniApproval")]
pub struct Approval {
    /// display key (not a token)
    pub key: String,
    /// assistant | aiTask | automation | control | workspace
    pub source: String,
    /// i18n key of the purpose (what will happen)
    pub purpose: String,
    /// record display name (project / workflow / task title / tool label), never a path
    pub target: Option<String>,
    /// i18n key of the permission scope
    pub scope: String,
    /// low | medium | high | critical (the owning engine's risk)
    pub risk: String,
    pub created_at: Option<f64>,
    pub expires_at: Option<f64>,
    /// i18n key of the expected side effect
    pub effect: String,
    /// typed in-app route where the user decides
    pub href: String,
}

/// A module whose approvals are not queued (decided inline, in the dialog that started them) or are disabled.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniApprovalSource")]
pub struct ApprovalSource {
    pub source: String,
    /// queued | inline | disabled
    pub mode: String,
    pub pending: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniApprovals")]
pub struct Approvals {
    pub items: Vec<Approval>,
    pub sources: Vec<ApprovalSource>,
}

const RISK_ORDER: [&str; 4] = ["critical", "high", "medium", "low"];

/// Order: soonest expiry first, then higher risk, then oldest. The list is bounded.
pub fn order_approvals(mut items: Vec<Approval>) -> Vec<Approval> {
    let risk = |r: &str| RISK_ORDER.iter().position(|x| *x == r).unwrap_or(4);
    items.sort_by(|a, b| {
        let ea = a.expires_at.unwrap_or(f64::MAX);
        let eb = b.expires_at.unwrap_or(f64::MAX);
        ea.total_cmp(&eb)
            .then(risk(&a.risk).cmp(&risk(&b.risk)))
            .then(
                a.created_at
                    .unwrap_or(0.0)
                    .total_cmp(&b.created_at.unwrap_or(0.0)),
            )
    });
    items.truncate(100);
    items
}

/// Normalise an engine risk label to the four shared levels.
pub fn risk_level(raw: &str) -> &'static str {
    match raw.to_ascii_lowercase().as_str() {
        "critical" | "privileged" | "destructive" => "critical",
        "high" | "highrisk" | "high_risk" => "high",
        "medium" | "confirmation" | "confirmationrequired" | "confirmation_required" => "medium",
        _ => "low",
    }
}

// ── Privacy Center ─────────────────────────────────────────────────────────

pub const PRIVACY: [&str; 11] = [
    "memory",
    "knowledge",
    "appObservation",
    "timeline",
    "aiSharing",
    "aiResults",
    "microphone",
    "voiceTranscripts",
    "remote",
    "notifications",
    "audit",
];

/// The live state of one privacy category. The descriptive text (what is collected, source, purpose, how to
/// remove it) is fixed per category in the UI; only real state comes from here.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniPrivacy")]
pub struct PrivacyState {
    pub id: String,
    /// on | off | partial | locked | unavailable
    pub state: String,
    /// stored records of this category (None = not counted / not readable)
    pub count: Option<u32>,
    pub retention_days: Option<u32>,
    /// typed in-app route of the control that changes it
    pub href: String,
}

pub fn privacy_state(on: Option<bool>) -> &'static str {
    match on {
        Some(true) => "on",
        Some(false) => "off",
        None => "unavailable",
    }
}

// ── typed deep links ───────────────────────────────────────────────────────

/// Only S's own hash routes are accepted as link targets: `#/` + safe segments. Never a URL, a path or a command.
pub fn valid_href(h: &str) -> bool {
    h.len() <= 200
        && (h == "#/"
            || (h.starts_with("#/")
                && h[2..].split('/').all(|seg| {
                    !seg.is_empty()
                        && seg.len() <= 64
                        && seg.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b':'
                        })
                })))
}

// ── personal layer (Atlas, Island, search) ─────────────────────────────────

/// One memory as a graph fact: ids and a coarse kind only — never the content.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonalMemory {
    pub id: String,
    /// preference | decision | memory
    pub kind: &'static str,
    pub project_id: Option<String>,
    /// the S record it refers to (kind, id) — `project` | `knowledge` | `aiTask` | `workspace` | `automation`
    pub source: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PersonalGoal {
    pub id: String,
    pub project_id: Option<String>,
    pub done: bool,
    pub milestones: Vec<bool>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PersonalGraph {
    pub memories: Vec<PersonalMemory>,
    pub goals: Vec<PersonalGoal>,
}

/// Is a memory shareable with another S surface (Atlas / Island / S Command)? Only approved, enabled records that
/// are not sensitive and not instruction-like.
pub fn shareable(m: &crate::model::Memory) -> bool {
    m.state == crate::model::MemState::Active
        && m.enabled
        && !m.flags.iter().any(|f| f == "instructionLike")
        && crate::guard::sensitive(&m.content).is_none()
}

impl crate::Intel {
    /// The personal layer for the Atlas: empty unless Personal Intelligence and its Atlas layer are both on.
    pub fn personal_graph(&self) -> PersonalGraph {
        let s = self.settings();
        if !s.enabled || !s.atlas {
            return PersonalGraph::default();
        }
        use crate::model::Category as C;
        let memories = self
            .load_all()
            .into_iter()
            .filter(shareable)
            .take(300)
            .map(|m| PersonalMemory {
                kind: match m.category {
                    C::Preference | C::AssistantPreference => "preference",
                    C::ProjectDecision | C::Convention => "decision",
                    _ => "memory",
                },
                source: m
                    .source_ref
                    .as_ref()
                    .map(|r| (r.kind.clone(), r.id.clone())),
                project_id: m.project_id,
                id: m.id,
            })
            .collect();
        let goals = self
            .goals_raw()
            .into_iter()
            .filter(|g| !g.archived)
            .take(100)
            .map(|g| PersonalGoal {
                milestones: g.milestones.iter().map(|m| m.done).collect(),
                id: g.id,
                project_id: g.project_id,
                done: g.done,
            })
            .collect();
        PersonalGraph { memories, goals }
    }

    /// Context counts (no content): approved usable memories and open goals.
    pub fn personal_ctx(&self) -> PersonalCtx {
        let s = self.settings();
        let (memories, goals_open) = if s.enabled {
            (
                self.load_all().iter().filter(|m| shareable(m)).count() as u32,
                self.goals_raw()
                    .iter()
                    .filter(|g| !g.archived && !g.done)
                    .count() as u32,
            )
        } else {
            (0, 0)
        };
        PersonalCtx {
            enabled: s.enabled,
            memories,
            goals_open,
            assistant_memory: s.enabled && s.assistant_memory,
            island: s.enabled && s.island,
            atlas: s.enabled && s.atlas,
        }
    }

    /// S Command search over the user's own records (Phase 19): approved, shareable memories and goals that match
    /// the query. Bounded, on request only; nothing when Personal Intelligence is off. The memory text is cut to a
    /// short title; sensitive and instruction-like records never appear.
    pub fn search_personal(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        let s = self.settings();
        if !s.enabled {
            return vec![];
        }
        let toks = crate::guard::tokens(query);
        if toks.is_empty() {
            return vec![];
        }
        let limit = limit.clamp(1, 10);
        let mut hits: Vec<(u32, SearchHit)> = self
            .load_all()
            .into_iter()
            .filter(shareable)
            .filter_map(|m| {
                let score = crate::engine::relevance(&m, &toks);
                (score > 0).then(|| {
                    let title: String = m.content.chars().take(60).collect();
                    (
                        score,
                        SearchHit {
                            kind: "memory".into(),
                            id: m.id.clone(),
                            title,
                            category: serde_json::to_value(m.category)
                                .ok()
                                .and_then(|v| v.as_str().map(str::to_owned)),
                            project_id: m.project_id.clone(),
                            href: format!("#/intelligence/memory/{}", m.id),
                        },
                    )
                })
            })
            .collect();
        for g in self.goals_raw().into_iter().filter(|g| !g.archived) {
            let f = crate::guard::fold(&g.title);
            let score = toks.iter().filter(|t| f.contains(t.as_str())).count() as u32;
            if score > 0 {
                hits.push((
                    score,
                    SearchHit {
                        kind: "goal".into(),
                        id: g.id.clone(),
                        title: g.title.chars().take(60).collect(),
                        category: None,
                        project_id: g.project_id.clone(),
                        href: format!("#/intelligence/goals/{}", g.id),
                    },
                ));
            }
        }
        hits.sort_by_key(|h| std::cmp::Reverse(h.0));
        hits.into_iter().take(limit).map(|(_, h)| h).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "UniSearchHit")]
pub struct SearchHit {
    /// memory | goal
    pub kind: String,
    pub id: String,
    /// ≤ 60 characters of the user's own text
    pub title: String,
    pub category: Option<String>,
    pub project_id: Option<String>,
    pub href: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(id: &str, name: &str) -> Ref {
        Ref {
            id: id.into(),
            name: name.into(),
        }
    }

    #[test]
    fn active_project_prefers_focus_then_workspace_then_recent() {
        let known = [r("p1", "One"), r("p2", "Two"), r("p3", "Three")];
        let a = active_project(Some("p1"), Some("p2"), Some("p3"), &known).unwrap();
        assert_eq!((a.id.as_str(), a.basis), ("p1", ProjectBasis::Focus));
        let a = active_project(None, Some("p2"), Some("p3"), &known).unwrap();
        assert_eq!((a.id.as_str(), a.basis), ("p2", ProjectBasis::Workspace));
        let a = active_project(None, None, Some("p3"), &known).unwrap();
        assert_eq!(a.basis, ProjectBasis::Recent);
        // a removed / hidden project is skipped, never invented
        let a = active_project(Some("gone"), None, Some("p3"), &known).unwrap();
        assert_eq!(a.id, "p3");
        assert!(active_project(None, None, None, &known).is_none());
        assert!(active_project(Some("x"), Some("y"), Some("z"), &known).is_none());
    }

    fn raw(cat: &str, ev: &str, subj: &str, at: f64, id: &str) -> RawActivity {
        RawActivity {
            category: cat.into(),
            event: ev.into(),
            subject: subj.into(),
            at,
            state: None,
            href: "#/ai/tasks".into(),
            project_id: None,
            id: id.into(),
        }
    }

    #[test]
    fn feed_dedups_orders_marks_unread_and_filters() {
        let items = vec![
            raw("ai", "taskDone", "A", 1_000.0, "1"),
            raw("ai", "taskDone", "A", 30_000.0, "2"),
            raw("ai", "taskDone", "A", 200_000.0, "3"),
            raw("focus", "start", "", 100_000.0, "4"),
        ];
        let f = feed(items.clone(), 50_000.0, None, 50);
        assert_eq!(f.len(), 3);
        assert_eq!(f[0].at, 200_000.0);
        assert!(f[0].unread && f[1].unread);
        let merged = f.iter().find(|x| x.at == 30_000.0).unwrap();
        assert_eq!(merged.count, 2);
        assert!(!merged.unread);
        let only = feed(items, 0.0, Some("focus"), 50);
        assert_eq!(only.len(), 1);
        assert_eq!(only[0].key, "focus:4");
    }

    #[test]
    fn lanes_map_to_typed_routes_and_app_history_stays_out() {
        assert_eq!(lane("project", Some("p_1")).unwrap().1, "#/projects/p_1");
        assert_eq!(lane("project", Some("../x")).unwrap().1, "#/projects");
        assert!(lane("app", None).is_none());
        assert!(lane("unknown", None).is_none());
        for l in [
            "ai",
            "automation",
            "focus",
            "break",
            "knowledge",
            "storage",
            "system",
            "workspace",
            "project",
        ] {
            let (c, h) = lane(l, None).unwrap();
            assert!(CATEGORIES.contains(&c) && valid_href(&h), "{l}");
        }
    }

    #[test]
    fn approvals_are_ordered_by_expiry_then_risk() {
        let a = |k: &str, risk: &str, exp: Option<f64>| Approval {
            key: k.into(),
            source: "assistant".into(),
            purpose: "p".into(),
            target: None,
            scope: "s".into(),
            risk: risk.into(),
            created_at: Some(1.0),
            expires_at: exp,
            effect: "e".into(),
            href: "#/assistant".into(),
        };
        let o = order_approvals(vec![
            a("late", "critical", Some(900.0)),
            a("none", "high", None),
            a("soon-low", "low", Some(100.0)),
            a("soon-high", "high", Some(100.0)),
        ]);
        let keys: Vec<_> = o.iter().map(|x| x.key.as_str()).collect();
        assert_eq!(keys, ["soon-high", "soon-low", "late", "none"]);
        assert_eq!(risk_level("ConfirmationRequired"), "medium");
        assert_eq!(risk_level("HIGH"), "high");
        assert_eq!(risk_level("destructive"), "critical");
        assert_eq!(risk_level("readOnly"), "low");
    }

    #[test]
    fn deep_links_accept_only_s_routes() {
        for ok in [
            "#/",
            "#/projects/p_1",
            "#/ai/tasks/t_ab12",
            "#/atlas/map/prj:abc",
        ] {
            assert!(valid_href(ok), "{ok}");
        }
        for bad in [
            "https://x.y",
            "file:///C:/x",
            "#/../x",
            "#/a b",
            "#//x",
            "#/x?y=1",
            "javascript:alert(1)",
            "#/cmd /c",
            "C:\\Users",
        ] {
            assert!(!valid_href(bad), "{bad}");
        }
    }

    #[test]
    fn ai_counts_split_states() {
        let t = |id: &str, st: &str| TaskBrief {
            id: id.into(),
            title: id.into(),
            state: st.into(),
            project_id: None,
        };
        let v = vec![
            (t("a", "running"), None, 3.0),
            (t("b", "awaitingApproval"), None, 2.0),
            (t("c", "completed"), Some("pending".into()), 1.0),
            (t("d", "completed"), Some("accepted".into()), 4.0),
            (t("e", "queued"), None, 5.0),
        ];
        let (run, wait, review, open) = ai_counts(&v);
        assert_eq!((run, wait, review), (2, 1, 1));
        assert_eq!(
            open.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
            ["e", "a", "b"]
        );
    }
}
