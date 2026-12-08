//! The action / trigger / condition catalog: one place that says what every node type is, how risky it is, whether
//! each run needs a single-use approval, whether it may be retried, its timeout and its side effect. The frontend
//! renders this; it never decides risk itself.
use crate::model::*;

pub const ACTION_TIMEOUT_MS: u32 = 30_000;

impl Spec {
    /// The `type` tag (stable id).
    pub fn type_id(&self) -> &'static str {
        use Spec::*;
        match self {
            Manual => "manual",
            Schedule { .. } => "schedule",
            Interval { .. } => "interval",
            CpuHigh { .. } => "cpuHigh",
            MemoryHigh { .. } => "memoryHigh",
            DiskLow { .. } => "diskLow",
            SystemAlert { .. } => "systemAlert",
            ProjectOpened { .. } => "projectOpened",
            WorkspaceActivated { .. } => "workspaceActivated",
            AiEvent { .. } => "aiEvent",
            FocusEvent { .. } => "focusEvent",
            DesktopEvent { .. } => "desktopEvent",
            AiTaskEvent { .. } => "aiTaskEvent",
            SetVolume { .. } => "setVolume",
            PauseMedia => "pauseMedia",
            SetBrightness { .. } => "setBrightness",
            LockComputer => "lockComputer",
            Condition { .. } => "condition",
            Delay { .. } => "delay",
            Approval => "approval",
            Success => "success",
            Failure => "failure",
            End => "end",
            Notify { .. } => "notify",
            ActivityLog { .. } => "activityLog",
            OpenScreen { .. } => "openScreen",
            OpenProject { .. } => "openProject",
            OpenProjectFolder { .. } => "openProjectFolder",
            OpenIde { .. } => "openIde",
            OpenApp { .. } => "openApp",
            WorkspacePrepare { .. } => "workspacePrepare",
            WorkspaceApply { .. } => "workspaceApply",
            FocusStart { .. } => "focusStart",
            FocusStop => "focusStop",
            OpenKnowledgeDoc { .. } => "openKnowledgeDoc",
            StorageScan { .. } => "storageScan",
            RunProfile { .. } => "runProfile",
            SystemSummary => "systemSummary",
            StorageSummary => "storageSummary",
        }
    }

    pub fn kind(&self) -> NodeKind {
        use Spec::*;
        match self {
            Manual
            | Schedule { .. }
            | Interval { .. }
            | CpuHigh { .. }
            | MemoryHigh { .. }
            | DiskLow { .. }
            | SystemAlert { .. }
            | ProjectOpened { .. }
            | WorkspaceActivated { .. }
            | AiEvent { .. }
            | FocusEvent { .. }
            | DesktopEvent { .. }
            | AiTaskEvent { .. } => NodeKind::Trigger,
            Condition { .. } => NodeKind::Condition,
            Delay { .. } => NodeKind::Delay,
            Approval => NodeKind::Approval,
            Success => NodeKind::Success,
            Failure => NodeKind::Failure,
            End => NodeKind::End,
            _ => NodeKind::Action,
        }
    }

    /// `Confirm` actions change something outside S (start a program, open a document, read a folder tree) and
    /// need an approval on **every** run; `Low` ones only affect S itself.
    pub fn risk(&self) -> Risk {
        use Spec::*;
        match self {
            OpenProjectFolder { .. }
            | OpenIde { .. }
            | OpenApp { .. }
            | WorkspaceApply { .. }
            | OpenKnowledgeDoc { .. }
            | StorageScan { .. }
            | RunProfile { .. }
            // Phase 14: Windows volume / brightness / media / session change something outside S (ADR-0019 rule)
            | SetVolume { .. }
            | PauseMedia
            | SetBrightness { .. }
            | LockComputer => Risk::Confirm,
            Notify { .. }
            | ActivityLog { .. }
            | OpenScreen { .. }
            | OpenProject { .. }
            | FocusStart { .. }
            | FocusStop
            | WorkspacePrepare { .. }
            | Approval => Risk::Low,
            _ => Risk::Read,
        }
    }

    pub fn needs_approval(&self) -> bool {
        self.risk() == Risk::Confirm || matches!(self, Spec::Approval)
    }

    /// Read-only steps that may be retried (bounded) — never anything with a side effect.
    pub fn idempotent(&self) -> bool {
        matches!(
            self,
            Spec::WorkspacePrepare { .. } | Spec::SystemSummary | Spec::StorageSummary
        )
    }

    pub fn effect(&self) -> &'static str {
        use Spec::*;
        match self {
            Notify { .. } => "au.fx.notify",
            ActivityLog { .. } => "au.fx.activity",
            OpenScreen { .. } | OpenProject { .. } => "au.fx.navigate",
            OpenProjectFolder { .. } => "au.fx.explorer",
            OpenIde { .. } | OpenApp { .. } => "au.fx.launch",
            WorkspacePrepare { .. } => "au.fx.plan",
            WorkspaceApply { .. } => "au.fx.workspace",
            FocusStart { .. } | FocusStop => "au.fx.focus",
            OpenKnowledgeDoc { .. } => "au.fx.document",
            StorageScan { .. } => "au.fx.scan",
            RunProfile { .. } => "au.fx.runProfile",
            SystemSummary | StorageSummary => "au.fx.summary",
            SetVolume { .. } | PauseMedia | SetBrightness { .. } => "au.fx.control",
            LockComputer => "au.fx.lock",
            Approval => "au.fx.approval",
            _ => "none",
        }
    }

    pub fn ports(&self) -> &'static [Port] {
        match self.kind() {
            NodeKind::Trigger | NodeKind::Delay => &[Port::Next],
            NodeKind::Condition => &[Port::True, Port::False, Port::Error],
            NodeKind::Action | NodeKind::Approval => &[Port::Next, Port::Error],
            NodeKind::Success | NodeKind::Failure | NodeKind::End => &[],
        }
    }

    pub fn source(&self) -> &'static str {
        use Spec::*;
        match self {
            Manual => "user",
            Schedule { .. } | Interval { .. } => "schedule",
            CpuHigh { .. } | MemoryHigh { .. } | DiskLow { .. } | SystemAlert { .. } => "system",
            ProjectOpened { .. }
            | OpenProject { .. }
            | OpenProjectFolder { .. }
            | OpenIde { .. } => "projects",
            WorkspaceActivated { .. } | WorkspacePrepare { .. } | WorkspaceApply { .. } => {
                "workspaces"
            }
            OpenApp { .. } => "apps",
            AiEvent { .. } => "hook",
            FocusEvent { .. } | FocusStart { .. } | FocusStop => "focus",
            Condition { .. } => "facts",
            OpenKnowledgeDoc { .. } => "knowledge",
            StorageScan { .. } | StorageSummary => "storage",
            RunProfile { .. } => "developer",
            SystemSummary => "system",
            DesktopEvent { .. } => "desktop",
            AiTaskEvent { .. } => "orchestrator",
            SetVolume { .. } | PauseMedia | SetBrightness { .. } | LockComputer => "control",
            _ => "s",
        }
    }

    /// Registered projects / workspaces this node refers to.
    pub fn project_ref(&self) -> Option<&str> {
        match self {
            Spec::ProjectOpened {
                project_id: Some(p),
            }
            | Spec::OpenProject { project_id: p }
            | Spec::OpenProjectFolder { project_id: p }
            | Spec::OpenIde { project_id: p, .. } => Some(p),
            _ => None,
        }
    }
    pub fn workspace_ref(&self) -> Option<&str> {
        match self {
            Spec::WorkspaceActivated {
                workspace_id: Some(w),
                ..
            }
            | Spec::WorkspacePrepare { workspace_id: w }
            | Spec::WorkspaceApply { workspace_id: w } => Some(w),
            _ => None,
        }
    }
}

/// One example of every node type (for the catalog listing).
pub fn examples() -> Vec<Spec> {
    use Spec::*;
    let expr = Expr::Test {
        field: Field::CpuPct,
        cmp: Cmp::Lt { value: 50.0 },
        subject: None,
    };
    vec![
        Manual,
        Schedule {
            at: "09:00".into(),
            days: Days::Weekdays,
            date: None,
        },
        Interval {
            minutes: 60,
            max_per_day: 8,
        },
        CpuHigh {
            pct: 90,
            minutes: 5,
        },
        MemoryHigh {
            pct: 85,
            minutes: 5,
        },
        DiskLow { free_pct: 10 },
        SystemAlert {
            rule: AlertRule::Any,
        },
        ProjectOpened { project_id: None },
        WorkspaceActivated {
            workspace_id: None,
            outcome: WsOutcome::Any,
        },
        AiEvent {
            event: AiEventKind::Completed,
            provider: None,
        },
        FocusEvent {
            event: FocusEventKind::Completed,
        },
        DesktopEvent {
            event: DesktopEventKind::AcDisconnected,
        },
        AiTaskEvent {
            event: AiTaskEventKind::Completed,
            provider: None,
        },
        Condition {
            expr,
            wait_s: 0,
            on_unknown: OnUnknown::Skip,
        },
        Delay { seconds: 60 },
        Approval,
        Success,
        Failure,
        End,
        Notify {
            text: String::new(),
        },
        ActivityLog {
            text: String::new(),
        },
        OpenScreen {
            screen: Screen::Home,
        },
        OpenProject {
            project_id: String::new(),
        },
        OpenProjectFolder {
            project_id: String::new(),
        },
        OpenIde {
            project_id: String::new(),
            tool: Ide::VsCode,
        },
        OpenApp {
            app_key: String::new(),
        },
        WorkspacePrepare {
            workspace_id: String::new(),
        },
        WorkspaceApply {
            workspace_id: String::new(),
        },
        FocusStart {
            preset: FocusPreset::P25,
        },
        FocusStop,
        OpenKnowledgeDoc { doc_id: 0 },
        StorageScan { root_id: 0 },
        RunProfile {
            profile_id: String::new(),
        },
        SystemSummary,
        StorageSummary,
        SetVolume { percent: 30 },
        PauseMedia,
        SetBrightness { percent: 50 },
        LockComputer,
    ]
}

pub fn catalog() -> Vec<SpecInfo> {
    examples()
        .iter()
        .map(|s| SpecInfo {
            id: s.type_id().into(),
            kind: s.kind(),
            risk: s.risk(),
            approval: s.needs_approval(),
            idempotent: s.idempotent(),
            timeout_ms: if s.kind() == NodeKind::Action {
                ACTION_TIMEOUT_MS
            } else {
                0
            },
            effect: s.effect().into(),
            ports: s.ports().to_vec(),
            source: s.source().into(),
        })
        .collect()
}
