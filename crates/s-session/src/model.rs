//! Stored document and IPC types. Every document is validated on the way in and again when it is read back; a record
//! that fails is shown as damaged and can only be deleted.
use serde::{Deserialize, Serialize};
use specta::Type;

pub const DOC_VERSION: u32 = 1;
pub const NAME_MAX: usize = 80;
pub const TEXT_MAX: usize = 500;
pub const NOTE_MAX: usize = 4_000;
pub const TAGS_MAX: usize = 8;
pub const TAG_MAX: usize = 30;
pub const APPS_MAX: usize = 12;
pub const TABS_MAX: usize = 40;
pub const GROUPS_MAX: usize = 12;
pub const URL_MAX: usize = 2_048;
pub const TERMINALS_MAX: usize = 8;
pub const SERVICES_MAX: usize = 12;
pub const REFS_MAX: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesKind")]
pub enum Kind {
    Project,
    Research,
    General,
    Focus,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesIcon")]
pub enum Icon {
    Code,
    Bot,
    Book,
    Globe,
    Palette,
    Target,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesColor")]
pub enum Color {
    Neutral,
    Green,
    Amber,
    Blue,
    Red,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesCategory")]
pub enum Category {
    Apps,
    Browser,
    Terminals,
    Services,
    Ai,
    Knowledge,
    Research,
    Focus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesMonitor")]
pub struct Monitor {
    pub key: String,
    pub index: u32,
    pub primary: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesRect")]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
/// A window place, normalised to the monitor's work area (the same shape Workspaces stores).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesSlot")]
pub struct Slot {
    pub monitor: Monitor,
    pub rect: Rect,
    pub maximized: bool,
}

/// An application of S's registry: `k:<known id>` or the id of an executable the user registered. Never a path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesApp")]
pub struct App {
    pub key: String,
    /// shown when the app is no longer registered
    pub label: String,
    pub with_project: bool,
    /// start it when no window is open
    pub launch: bool,
    pub slot: Option<Slot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesTab")]
pub struct Tab {
    pub url: String,
    pub pinned: bool,
    pub group: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesTabGroup")]
pub struct TabGroup {
    pub name: String,
    pub color: String,
}
/// Chosen tabs of S Browser's normal window (never a private one). No titles, cookies, history or form data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesBrowser")]
pub struct Browser {
    pub space: Option<String>,
    pub tabs: Vec<Tab>,
    pub groups: Vec<TabGroup>,
    pub active: Option<u32>,
    /// two tabs shown side by side
    pub split: Option<(u32, u32)>,
}

/// How to open a terminal again: the kind of shell and where. Never a command, transcript or history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesTerminal")]
pub struct Terminal {
    pub name: String,
    /// shell kind of S Terminal (closed set, checked by the shell)
    pub shell: String,
    pub project_id: Option<String>,
    pub distro: Option<String>,
    pub venv: Option<String>,
}

/// A record of another module with the name it had when it was added (shown when it is gone).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesRef")]
pub struct Ref {
    pub id: String,
    pub label: String,
}
/// An AI task of S's orchestrator. The continuation itself is always the user's own, separately approved action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesAiRef")]
pub struct AiRef {
    pub id: String,
    pub label: String,
    pub provider: String,
    pub last_state: String,
    /// the user would like to continue it (a preference; never an approval)
    pub wants_continue: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesKnowKind")]
pub enum KnowKind {
    Note,
    Document,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesKnowRef")]
pub struct KnowRef {
    pub kind: KnowKind,
    pub id: u32,
    pub label: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesResKind")]
pub enum ResKind {
    Session,
    Collection,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesResRef")]
pub struct ResRef {
    pub kind: ResKind,
    pub id: String,
    pub label: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesFocus")]
pub struct Focus {
    pub minutes: u32,
}
/// Working notes of a session. Phase 27 (S Note Studio) can adopt this shape; plain text only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesNotes")]
pub struct Notes {
    pub goal: String,
    pub next_steps: String,
    pub blockers: String,
    pub last_state: String,
    pub free: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesDoc")]
pub struct Doc {
    pub v: u32,
    pub name: String,
    pub description: String,
    pub kind: Kind,
    pub icon: Icon,
    pub color: Color,
    pub tags: Vec<String>,
    pub project_id: Option<String>,
    /// a Workspace of Phase 05 whose apps and layout are used (read live, not copied)
    pub workspace_id: Option<String>,
    pub apps: Vec<App>,
    pub browser: Option<Browser>,
    pub terminals: Vec<Terminal>,
    pub services: Vec<Ref>,
    pub ai: Vec<AiRef>,
    pub knowledge: Vec<KnowRef>,
    pub research: Vec<ResRef>,
    pub focus: Option<Focus>,
    pub notes: Notes,
    /// categories S may refresh from its OWN state when it quits (opt-in; terminals and services only)
    pub auto_update: Vec<Category>,
}

impl Doc {
    pub fn new(name: &str, kind: Kind) -> Doc {
        Doc {
            v: DOC_VERSION,
            name: name.into(),
            description: String::new(),
            kind,
            icon: Icon::Grid,
            color: Color::Neutral,
            tags: vec![],
            project_id: None,
            workspace_id: None,
            apps: vec![],
            browser: None,
            terminals: vec![],
            services: vec![],
            ai: vec![],
            knowledge: vec![],
            research: vec![],
            focus: None,
            notes: Notes::default(),
            auto_update: vec![],
        }
    }
    pub fn resources(&self) -> u32 {
        (self.apps.len()
            + self.browser.as_ref().map_or(0, |b| b.tabs.len())
            + self.terminals.len()
            + self.services.len()
            + self.ai.len()
            + self.knowledge.len()
            + self.research.len()
            + usize::from(self.workspace_id.is_some())
            + usize::from(self.focus.is_some())) as u32
    }
}

fn line(s: &str, max: usize) -> bool {
    s.chars().count() <= max && !s.chars().any(char::is_control)
}
fn text(s: &str, max: usize) -> bool {
    s.chars().count() <= max
        && !s
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t' && c != '\r')
}
fn id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
}
fn unique<T: PartialEq>(v: &[T]) -> bool {
    v.iter().enumerate().all(|(i, a)| !v[..i].contains(a))
}

/// A web address S may keep and open again: http/https, no user name or password, bounded.
pub fn valid_url(u: &str) -> bool {
    u.len() <= URL_MAX
        && (u.starts_with("https://") || u.starts_with("http://"))
        && s_browser::addr::nav_policy(u) == s_browser::addr::Nav::Allow
        && s_browser::addr::origin(u).is_some()
        && !authority(u).contains('@')
        && !u.chars().any(|c| c.is_control() || c.is_whitespace())
}
fn authority(u: &str) -> &str {
    let rest = u.split_once("://").map_or("", |x| x.1);
    rest.split(['/', '?', '#', '\\']).next().unwrap_or("")
}
/// Query and fragment often carry searches, tokens and document keys: removed unless the user keeps them.
pub fn strip_query(u: &str) -> String {
    u.split(['?', '#']).next().unwrap_or("").to_owned()
}

fn check_browser(b: &Browser) -> bool {
    let n = b.tabs.len() as u32;
    b.space.as_deref().is_none_or(|s| line(s, 60))
        && b.tabs.len() <= TABS_MAX
        && b.groups.len() <= GROUPS_MAX
        && b.groups
            .iter()
            .all(|g| line(&g.name, 60) && line(&g.color, 20))
        && b.tabs
            .iter()
            .all(|t| valid_url(&t.url) && t.group.is_none_or(|g| (g as usize) < b.groups.len()))
        && b.active.is_none_or(|a| a < n)
        && b.split.is_none_or(|(x, y)| x < n && y < n && x != y)
}

fn check_app(a: &App, project: bool) -> bool {
    id(&a.key)
        && line(&a.label, NAME_MAX)
        && (project || !a.with_project)
        && a.slot.as_ref().is_none_or(|s| {
            let r = &s.rect;
            line(&s.monitor.key, 200)
                && s.monitor.index <= 32
                && [r.x, r.y, r.w, r.h]
                    .iter()
                    .all(|v| v.is_finite() && (-2.0..=2.0).contains(v))
                && r.w > 0.0
                && r.h > 0.0
        })
}

/// `Err(field)` names the first part that is not acceptable.
pub fn check(d: &Doc) -> Result<(), &'static str> {
    let need = |ok: bool, f: &'static str| if ok { Ok(()) } else { Err(f) };
    need(d.v == DOC_VERSION, "v")?;
    need(!d.name.trim().is_empty() && line(&d.name, NAME_MAX), "name")?;
    need(text(&d.description, TEXT_MAX), "description")?;
    need(
        d.tags.len() <= TAGS_MAX
            && unique(&d.tags)
            && d.tags
                .iter()
                .all(|t| !t.trim().is_empty() && line(t, TAG_MAX)),
        "tags",
    )?;
    need(d.project_id.as_deref().is_none_or(id), "project")?;
    need(d.workspace_id.as_deref().is_none_or(id), "workspace")?;
    let keys: Vec<&str> = d.apps.iter().map(|a| a.key.as_str()).collect();
    need(
        d.apps.len() <= APPS_MAX
            && unique(&keys)
            && d.apps.iter().all(|a| check_app(a, d.project_id.is_some())),
        "apps",
    )?;
    need(d.browser.as_ref().is_none_or(check_browser), "browser")?;
    need(
        d.terminals.len() <= TERMINALS_MAX
            && d.terminals.iter().all(|t| {
                line(&t.name, NAME_MAX)
                    && id(&t.shell)
                    && t.project_id.as_deref().is_none_or(id)
                    && t.distro.as_deref().is_none_or(|x| line(x, 80))
                    && t.venv.as_deref().is_none_or(|x| line(x, 300))
            }),
        "terminals",
    )?;
    let ids: Vec<&str> = d.services.iter().map(|r| r.id.as_str()).collect();
    need(
        d.services.len() <= SERVICES_MAX
            && unique(&ids)
            && d.services.iter().all(|r| id(&r.id) && line(&r.label, 120)),
        "services",
    )?;
    let ids: Vec<&str> = d.ai.iter().map(|r| r.id.as_str()).collect();
    need(
        d.ai.len() <= REFS_MAX
            && unique(&ids)
            && d.ai.iter().all(|a| {
                id(&a.id) && line(&a.label, 120) && line(&a.provider, 20) && line(&a.last_state, 30)
            }),
        "ai",
    )?;
    need(
        d.knowledge.len() <= REFS_MAX && d.knowledge.iter().all(|k| line(&k.label, 200)),
        "knowledge",
    )?;
    need(
        d.research.len() <= REFS_MAX && d.research.iter().all(|r| id(&r.id) && line(&r.label, 200)),
        "research",
    )?;
    need(
        d.focus.is_none_or(|f| (5..=240).contains(&f.minutes)),
        "focus",
    )?;
    let n = &d.notes;
    need(
        [&n.goal, &n.next_steps, &n.blockers, &n.last_state, &n.free]
            .iter()
            .all(|s| text(s, NOTE_MAX)),
        "notes",
    )?;
    need(
        d.auto_update
            .iter()
            .all(|c| matches!(c, Category::Terminals | Category::Services)),
        "autoUpdate",
    )
}

// ── lists ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesRunState")]
pub enum RunState {
    Running,
    /// everything else is done; some steps wait for their own approval
    AwaitingApproval,
    Completed,
    Partial,
    Failed,
    Cancelled,
    /// S ended while it ran
    Interrupted,
}
impl RunState {
    pub fn open(self) -> bool {
        matches!(self, RunState::Running | RunState::AwaitingApproval)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            RunState::Running => "running",
            RunState::AwaitingApproval => "awaitingApproval",
            RunState::Completed => "completed",
            RunState::Partial => "partial",
            RunState::Failed => "failed",
            RunState::Cancelled => "cancelled",
            RunState::Interrupted => "interrupted",
        }
    }
    pub fn parse(s: &str) -> Option<RunState> {
        serde_json::from_value(serde_json::Value::String(s.into())).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesSummary")]
pub struct Summary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: Kind,
    pub icon: Icon,
    pub color: Color,
    pub tags: Vec<String>,
    pub project_id: Option<String>,
    pub favorite: bool,
    pub archived: bool,
    pub template: bool,
    pub revision: u32,
    pub resources: u32,
    pub next_steps: String,
    pub created_at: f64,
    pub updated_at: f64,
    /// the last restore that completed
    pub last_restored: Option<f64>,
    pub last_result: Option<RunState>,
    /// the stored record cannot be read
    pub damaged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesFull")]
pub struct Full {
    pub summary: Summary,
    pub doc: Option<Doc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesChange")]
pub enum Change {
    Added,
    Removed,
    Changed,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesDiff")]
pub struct Diff {
    /// `apps`, `layout`, `browser`, `terminals`, … (i18n suffix)
    pub what: String,
    pub change: Change,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesRevision")]
pub struct Revision {
    pub number: u32,
    pub created_at: f64,
    pub note: String,
    pub resources: u32,
    /// against the revision before it
    pub changes: Vec<Diff>,
}

/// One side of a comparison.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesPoint")]
pub struct Point {
    pub id: String,
    /// `None` = the session as it is now
    pub revision: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesComparison")]
pub struct Comparison {
    pub left: String,
    pub right: String,
    pub diffs: Vec<Diff>,
    /// resources of the right side that cannot be opened now
    pub missing: Vec<Diff>,
}

// ── restore ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesAction")]
pub enum Action {
    /// an open window of the app is used
    Reuse,
    /// started by S
    Launch,
    /// several windows are open: the user picks one
    Choose,
    Open,
    Start,
    /// shown as a link; nothing is started
    Present,
    None,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesReady")]
pub enum Ready {
    Ready,
    /// runs only after its own, separate approval during the restore
    NeedsApproval,
    /// already as wanted (a running service, an open terminal): nothing to do
    Already,
    Unavailable,
    Conflict,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesDetail")]
pub struct Detail {
    /// i18n key suffix
    pub k: String,
    pub v: String,
}
impl Detail {
    pub fn new(k: &str, v: impl Into<String>) -> Detail {
        Detail {
            k: k.into(),
            v: v.into(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesCandidate")]
pub struct Candidate {
    pub token: String,
    pub label: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesPlanStep")]
pub struct PlanStep {
    /// `app:…`, `browser`, `term:0`, `svc:…`, `ai:…`, `know:…`, `res:…`, `focus`
    pub key: String,
    pub category: Category,
    pub label: String,
    pub action: Action,
    pub ready: Ready,
    /// i18n key
    pub reason: Option<String>,
    pub details: Vec<Detail>,
    pub candidates: Vec<Candidate>,
    /// AI command-line tool: starts only if ticked
    pub ai: bool,
    pub href: Option<String>,
    pub selected: bool,
    /// index in the window engine's own plan
    #[serde(skip)]
    pub idx: u32,
}
impl PlanStep {
    pub fn new(key: String, category: Category, label: &str, action: Action) -> PlanStep {
        PlanStep {
            key,
            category,
            label: label.into(),
            action,
            ready: Ready::Ready,
            reason: None,
            details: vec![],
            candidates: vec![],
            ai: false,
            href: None,
            selected: true,
            idx: 0,
        }
    }
    pub fn unavailable(mut self, reason: &str) -> PlanStep {
        self.ready = Ready::Unavailable;
        self.action = Action::None;
        self.reason = Some(reason.into());
        self
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesPlan")]
pub struct Plan {
    pub token: String,
    /// SHA-256 of what is shown; sent back with the approval
    pub digest: String,
    pub session_id: String,
    pub revision: u32,
    /// the revision being restored (`None` = the session as it is now)
    pub of_revision: Option<u32>,
    pub name: String,
    pub steps: Vec<PlanStep>,
    /// i18n keys
    pub warnings: Vec<String>,
    pub notes: Notes,
    pub memory_load: Option<u32>,
    pub expires_in_ms: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesChoice")]
pub struct Choice {
    pub key: String,
    pub window: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesApproval")]
pub struct Approval {
    pub token: String,
    pub digest: String,
    pub choices: Vec<Choice>,
    /// keys of AI command-line apps the user ticked
    pub ai: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesStepState")]
pub enum StepState {
    Pending,
    AwaitingApproval,
    Running,
    Completed,
    Skipped,
    Unavailable,
    Failed,
    Cancelled,
    /// it was running when S ended: S cannot know how far it got
    Unknown,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesRunStep")]
pub struct RunStep {
    pub key: String,
    pub category: Category,
    pub label: String,
    pub state: StepState,
    pub reason: Option<String>,
    pub href: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesRun")]
pub struct Run {
    pub id: String,
    pub session_id: String,
    pub name: String,
    pub of_revision: Option<u32>,
    pub state: RunState,
    pub steps: Vec<RunStep>,
    pub started_at: f64,
    pub finished_at: Option<f64>,
}

/// What a step asks before it runs (shown by the restore view).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesStepPlan")]
pub struct StepPlan {
    pub token: String,
    pub key: String,
    pub label: String,
    pub details: Vec<Detail>,
    pub warnings: Vec<String>,
}

// ── settings and status ──

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesSettings")]
pub struct Settings {
    /// revisions kept per session
    pub keep_revisions: u32,
    /// "Continue working" on Home
    pub home: bool,
    /// Island: a restore finished or failed (no names)
    pub island: bool,
    /// Timeline: a restore ended (time only)
    pub timeline: bool,
    /// a quiet line on Home when the session in use was prepared but not saved since
    pub remind: bool,
    pub atlas: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            keep_revisions: 20,
            home: true,
            island: false,
            timeline: false,
            remind: false,
            atlas: true,
        }
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        (1..=50).contains(&self.keep_revisions)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "SesStatus")]
pub struct Status {
    pub available: bool,
    pub sessions: u32,
    pub last: Option<Summary>,
    pub active: Option<Run>,
    pub interrupted: Vec<Run>,
    /// the session prepared or saved in this run of S
    pub current: Option<String>,
    /// opt-in reminder: prepared, but not saved since
    pub remind: bool,
    pub settings: Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "SesFlags")]
pub struct Flags {
    pub favorite: Option<bool>,
    pub archived: Option<bool>,
}
