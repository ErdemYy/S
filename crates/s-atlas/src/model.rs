//! The Atlas graph contract shared by the shell (producer) and the UI (consumer). Every node and edge says which
//! S module it came from, how it is known (evidence) and how sure S is (confidence). Names are display text only:
//! never paths, prompts, document text or conversation content.
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase", rename = "AtlasNodeKind")]
pub enum NodeKind {
    Computer,
    Hardware,
    Volume,
    Adapter,
    Process,
    Service,
    Port,
    Container,
    Wsl,
    Project,
    Workspace,
    Application,
    Monitor,
    AiProvider,
    AiSession,
    /// Phase 15: an AI task S's orchestrator holds (title only; never the prompt or result)
    AiTask,
    Department,
    Document,
    Note,
    Workflow,
    Trigger,
    Action,
    Execution,
    Focus,
    StorageSummary,
    AssistantContext,
    /// an aggregate standing for several nodes of one kind that the bounded view did not draw
    Group,
    /// Phase 19 personal layer (Personal Intelligence, user-controlled). Labels are categories, never content.
    Profile,
    Preference,
    Memory,
    Decision,
    Goal,
    Milestone,
    /// Phase 23: an analysis the user kept in S Vision's history (kind of analysis only; never the picture or text)
    Visual,
    /// Phase 25: a research collection, a research the user kept, and a source it read (title / host only)
    ResearchCollection,
    ResearchSession,
    ResearchSource,
    /// Phase 26: a work session the user saved (name only; never addresses, notes or window places)
    WorkSession,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase", rename = "AtlasLayer")]
pub enum Layer {
    Hardware,
    Projects,
    Runtime,
    Ai,
    Knowledge,
    Automation,
    Focus,
    Workspace,
    /// Phase 19: the user's own profile, approved memories, decisions and goals (can be hidden / turned off)
    Personal,
    /// Phase 25: research collections, research the user kept and the sources it read (can be hidden)
    Research,
}

impl Layer {
    pub const ALL: [Layer; 10] = [
        Layer::Hardware,
        Layer::Projects,
        Layer::Runtime,
        Layer::Ai,
        Layer::Knowledge,
        Layer::Automation,
        Layer::Focus,
        Layer::Workspace,
        Layer::Personal,
        Layer::Research,
    ];
}

impl NodeKind {
    pub fn layer(self) -> Layer {
        use NodeKind::*;
        match self {
            Computer | Hardware | Volume | Adapter => Layer::Hardware,
            Process | Service | Port | Container | Wsl => Layer::Runtime,
            Project | StorageSummary => Layer::Projects,
            Workspace | Application | Monitor | WorkSession => Layer::Workspace,
            AiProvider | AiSession | AiTask | Department | AssistantContext | Visual => Layer::Ai,
            Document | Note => Layer::Knowledge,
            Workflow | Trigger | Action | Execution => Layer::Automation,
            Focus => Layer::Focus,
            Group => Layer::Runtime,
            Profile | Preference | Memory | Decision | Goal | Milestone => Layer::Personal,
            ResearchCollection | ResearchSession | ResearchSource => Layer::Research,
        }
    }
    /// Kinds that can be very numerous: candidates for aggregation in a bounded view.
    pub fn bulky(self) -> bool {
        use NodeKind::*;
        matches!(
            self,
            Process
                | Service
                | Port
                | Document
                | Note
                | Execution
                | AiSession
                | AiTask
                | Focus
                | Container
                | Memory
                | Preference
                | Decision
                | Milestone
                | Visual
                | ResearchSession
                | ResearchSource
        )
    }
    /// Shared nodes many others point to; neighbourhood expansion does not walk *through* them (otherwise every
    /// project would be one hop from every other via "this computer").
    pub fn hub(self) -> bool {
        use NodeKind::*;
        matches!(
            self,
            Computer
                | Volume
                | Department
                | AiProvider
                | Monitor
                | Group
                | AssistantContext
                | Profile
        )
    }
    pub fn as_str(self) -> &'static str {
        use NodeKind::*;
        match self {
            Computer => "computer",
            Hardware => "hardware",
            Volume => "volume",
            Adapter => "adapter",
            Process => "process",
            Service => "service",
            Port => "port",
            Container => "container",
            Wsl => "wsl",
            Project => "project",
            Workspace => "workspace",
            Application => "application",
            Monitor => "monitor",
            AiProvider => "aiProvider",
            AiSession => "aiSession",
            AiTask => "aiTask",
            Department => "department",
            Document => "document",
            Note => "note",
            Workflow => "workflow",
            Trigger => "trigger",
            Action => "action",
            Execution => "execution",
            Focus => "focus",
            StorageSummary => "storageSummary",
            AssistantContext => "assistantContext",
            Group => "group",
            Profile => "profile",
            Preference => "preference",
            Memory => "memory",
            Decision => "decision",
            Goal => "goal",
            Milestone => "milestone",
            ResearchCollection => "researchCollection",
            ResearchSession => "researchSession",
            ResearchSource => "researchSource",
            WorkSession => "workSession",
            Visual => "visual",
        }
    }
}

/// The S module a fact came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasModule")]
pub enum Module {
    System,
    Projects,
    Workspaces,
    Storage,
    Ai,
    Knowledge,
    Automation,
    Activity,
    Assistant,
    /// Phase 19: Personal Intelligence
    Intelligence,
    /// Phase 23: S Vision
    Vision,
    /// Phase 25: S Web Intelligence
    Research,
    /// Phase 26: S Session Studio
    Sessions,
}

/// How current a node is. `Stale` = last observed longer ago than the source's refresh interval allows;
/// `Idle` = known (declared) but not running / not active; `Unavailable` = known but not reachable now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasNodeState")]
pub enum NodeState {
    Unavailable,
    Stale,
    Idle,
    Live,
}

/// How a relation is known: declared by the user / S's records, observed on the computer, or inferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasEvidence")]
pub enum Evidence {
    Inferred,
    Declared,
    Observed,
}

/// Certain = verifiable now; Probable = strong but indirect evidence; Unknown = cannot be verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasConfidence")]
pub enum Confidence {
    Unknown,
    Probable,
    Certain,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase", rename = "AtlasRel")]
pub enum Rel {
    /// computer → hardware / volume / adapter / WSL distribution
    Has,
    /// process → port (owning PID)
    Listens,
    /// service → process (SCM PID)
    RunsAs,
    /// project → process / port / container (projects engine runtime evidence)
    Runs,
    /// container → port (Docker published port)
    Publishes,
    /// project → workspace (workspace record)
    Workspace,
    /// workspace → application (workspace definition)
    Opens,
    /// workspace application → monitor (saved slot)
    Places,
    /// application → process (verified open window)
    Window,
    /// project → document / note (knowledge source membership)
    Documents,
    /// project → storage summary (last measured scan)
    Measured,
    /// project → volume (registered folder location)
    OnVolume,
    /// AI session → project (hook-reported folder matched a registered project)
    WorksOn,
    /// AI provider → AI session
    Session,
    /// AI session → department (user assignment)
    Assigned,
    /// project → Focus session (declared at start)
    Focus,
    /// workflow → trigger / action node; workflow → project / workspace it references
    Triggers,
    Performs,
    Uses,
    /// workflow → execution (run record)
    Executed,
    /// note → document / note (user link or wiki link)
    Links,
    /// document → document (verified Markdown link)
    References,
    /// Phase 15: AI task → task it waits for (approved dependency)
    DependsOn,
    /// Phase 15: AI task → worktree branch S prepared for it / AI provider that runs it
    RunsOn,
    /// Phase 19: profile → preference memory
    Prefers,
    /// Phase 19: project → memory / decision the user approved for it
    Remembers,
    /// Phase 19: project / profile → goal
    Pursues,
    /// Phase 19: goal → milestone
    Step,
    /// Phase 19: memory → the S record it was derived from / refers to (evidence)
    EvidencedBy,
    /// Phase 23: project → kept visual analysis (the user linked it)
    Analysed,
    /// Phase 23: visual analysis → note it was saved to
    SavedAs,
    /// Phase 23: visual analysis → AI task draft made from it
    Drafted,
    /// Phase 25: project → research collection / research the user linked to it
    Researches,
    /// Phase 25: collection → research in it
    Collects,
    /// Phase 25: research → source it read (evidence)
    Cites,
    /// Phase 26: project → saved work session; work session → S record it refers to
    Resumes,
}

impl Rel {
    pub fn as_str(self) -> &'static str {
        use Rel::*;
        match self {
            Has => "has",
            Listens => "listens",
            RunsAs => "runsAs",
            Runs => "runs",
            Publishes => "publishes",
            Workspace => "workspace",
            Opens => "opens",
            Places => "places",
            Window => "window",
            Documents => "documents",
            Measured => "measured",
            OnVolume => "onVolume",
            WorksOn => "worksOn",
            Session => "session",
            Assigned => "assigned",
            Focus => "focus",
            Triggers => "triggers",
            Performs => "performs",
            Uses => "uses",
            Executed => "executed",
            Links => "links",
            References => "references",
            DependsOn => "dependsOn",
            RunsOn => "runsOn",
            Prefers => "prefers",
            Remembers => "remembers",
            Pursues => "pursues",
            Step => "step",
            EvidencedBy => "evidencedBy",
            Analysed => "analysed",
            SavedAs => "savedAs",
            Drafted => "drafted",
            Researches => "researches",
            Collects => "collects",
            Cites => "cites",
            Resumes => "resumes",
        }
    }
}

/// A short labelled value shown in the detail panel. `k` is an i18n key; `v` is plain text (never a path).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasFact")]
pub struct Fact {
    pub k: String,
    pub v: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasNode")]
pub struct Node {
    /// canonical, stable id (`kind-prefix:part`) — the same entity reported by two modules has one id
    pub id: String,
    pub kind: NodeKind,
    pub layer: Layer,
    pub name: String,
    pub module: Module,
    pub state: NodeState,
    /// when S last observed / recorded this, unix ms (`None` = not time-based)
    pub observed_at: Option<f64>,
    pub project_id: Option<String>,
    pub confidence: Confidence,
    /// the S screen that owns this entity (route hash; validated by the UI router)
    pub href: Option<String>,
    pub facts: Vec<Fact>,
    /// Group nodes: how many nodes this one stands for
    pub count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasEdge")]
pub struct Edge {
    pub id: String,
    pub rel: Rel,
    pub from: String,
    pub to: String,
    pub evidence: Evidence,
    pub confidence: Confidence,
    pub module: Module,
    /// i18n key naming the verifiable source of the relation (e.g. `atl.b.ownerPid`)
    pub basis: String,
    pub observed_at: Option<f64>,
    /// an observed runtime relation whose observation is older than the source's freshness window
    pub stale: bool,
}

/// Whether a layer's source could be read for this graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasLayerState")]
pub enum LayerState {
    Live,
    /// readable, nothing recorded yet
    Empty,
    /// the source has not sampled yet (e.g. the System Engine topic is not subscribed)
    NotSampled,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasLayerInfo")]
pub struct LayerInfo {
    pub layer: Layer,
    pub state: LayerState,
    /// nodes of this layer in the full graph
    pub nodes: u32,
    pub observed_at: Option<f64>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasQuery", deny_unknown_fields)]
pub struct Query {
    /// empty = every layer
    #[serde(default)]
    pub layers: Vec<Layer>,
    pub search: Option<String>,
    /// expand the neighbourhood of this node
    pub focus: Option<String>,
    /// 1..=3 hops (default 1)
    pub depth: Option<u8>,
    /// project mission view: only what is linked to this registered project
    pub project_id: Option<String>,
    /// show idle / unavailable nodes too (default true)
    pub include_idle: Option<bool>,
    /// 20..=600 nodes (default 400)
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasView")]
pub struct View {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub layers: Vec<LayerInfo>,
    /// totals of the full graph before filtering / bounding
    pub total_nodes: u32,
    pub total_edges: u32,
    /// nodes matching the query that were collapsed into group nodes or cut by the limit
    pub hidden: u32,
    pub truncated: bool,
    pub built_at: f64,
    /// time spent building the full graph from the engines (ms)
    pub build_ms: f64,
    /// time spent answering this query (ms)
    pub query_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", rename = "AtlasNodeDetail")]
pub struct NodeDetail {
    pub node: Node,
    /// every relation of the node (bounded), with the nodes on the other side
    pub edges: Vec<Edge>,
    pub neighbors: Vec<Node>,
    pub truncated: bool,
}
