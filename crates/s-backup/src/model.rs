//! Types shared with the desktop shell (and, through it, the Backup Center). Times are UTC ms, sizes are bytes.
use s_persistence::backup::{Group, Strategy};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
pub enum BackupCategory {
    Settings,
    Appearance,
    Dock,
    Island,
    Control,
    Projects,
    Workspaces,
    Automations,
    Focus,
    Timeline,
    AssistantPrefs,
    Chats,
    AiTasks,
    Profile,
    Memory,
    Goals,
    KnowledgeSources,
    Notes,
    Research,
    Sessions,
}

const PAIRS: [(BackupCategory, Group); 20] = {
    use BackupCategory as C;
    use Group as G;
    [
        (C::Settings, G::Settings),
        (C::Appearance, G::Appearance),
        (C::Dock, G::Dock),
        (C::Island, G::Island),
        (C::Control, G::Control),
        (C::Projects, G::Projects),
        (C::Workspaces, G::Workspaces),
        (C::Automations, G::Automations),
        (C::Focus, G::Focus),
        (C::Timeline, G::Timeline),
        (C::AssistantPrefs, G::AssistantPrefs),
        (C::Chats, G::Chats),
        (C::AiTasks, G::AiTasks),
        (C::Profile, G::Profile),
        (C::Memory, G::Memory),
        (C::Goals, G::Goals),
        (C::KnowledgeSources, G::KnowledgeSources),
        (C::Notes, G::Notes),
        (C::Research, G::Research),
        (C::Sessions, G::Sessions),
    ]
};

impl BackupCategory {
    pub fn all() -> Vec<BackupCategory> {
        PAIRS.iter().map(|p| p.0).collect()
    }
    pub fn group(self) -> Group {
        PAIRS
            .iter()
            .find(|p| p.0 == self)
            .map(|p| p.1)
            .unwrap_or(Group::Settings)
    }
    pub fn of(g: Group) -> BackupCategory {
        PAIRS
            .iter()
            .find(|p| p.1 == g)
            .map(|p| p.0)
            .unwrap_or(BackupCategory::Settings)
    }
    /// Pure look-and-feel / behaviour settings. Everything else says something about the user and is never written
    /// without encryption unless the user explicitly asks for it.
    pub fn sensitive(self) -> bool {
        !matches!(
            self,
            BackupCategory::Settings
                | BackupCategory::Appearance
                | BackupCategory::Dock
                | BackupCategory::Island
        )
    }
    /// Part of the "configuration only" preset.
    pub fn config(self) -> bool {
        !self.sensitive()
            || matches!(
                self,
                BackupCategory::Workspaces
                    | BackupCategory::Automations
                    | BackupCategory::AssistantPrefs
                    | BackupCategory::Control
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupStrategy {
    Replace,
    AddMissing,
    Merge,
}
impl From<Strategy> for BackupStrategy {
    fn from(s: Strategy) -> Self {
        match s {
            Strategy::Replace => Self::Replace,
            Strategy::AddMissing => Self::AddMissing,
            Strategy::Merge => Self::Merge,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupKind {
    Manual,
    Scheduled,
    PreRestore,
    /// the copy S makes of its database file before a schema upgrade (kept next to the database, not an archive)
    PreMigration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupProtection {
    /// this Windows account on this computer (DPAPI)
    Account,
    /// opens on any computer with the password
    Password,
    /// readable by anyone who has the file
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupIntegrity {
    /// opened, authenticated (or checksummed) and unpacked completely
    Verified,
    /// the checksum is right; the content was not opened (password not given)
    ChecksumOnly,
    Damaged,
    /// never checked on this computer
    Unchecked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupCompat {
    Same,
    /// older schema: S upgrades a staging copy first
    Older,
    /// made by a newer S: cannot be restored here
    Newer,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecord {
    pub id: String,
    pub kind: BackupKind,
    pub created_at: f64,
    pub size: f64,
    pub path: String,
    pub protection: BackupProtection,
    /// empty = not known yet (an encrypted file added from elsewhere)
    pub categories: Vec<BackupCategory>,
    pub partial: bool,
    pub app_version: Option<String>,
    pub schema_version: Option<u32>,
    pub integrity: BackupIntegrity,
    pub checked_at: Option<f64>,
    /// written by this S; a file the user added is never deleted by S
    pub own: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupItem {
    #[serde(flatten)]
    pub record: BackupRecord,
    pub missing: bool,
    pub compat: BackupCompat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupOpKind {
    Create,
    Verify,
    PrepareRestore,
    Restore,
    Remove,
    Retention,
    Schedule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupOpState {
    Planned,
    Running,
    Verifying,
    Completed,
    Cancelled,
    Failed,
    Interrupted,
    RecoveryRequired,
    /// a scheduled time passed while S was closed or the computer slept
    Missed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupPhase {
    Preparing,
    Snapshot,
    Writing,
    Checking,
    Reading,
    Importing,
    Safety,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupProgress {
    pub kind: BackupOpKind,
    pub state: BackupOpState,
    pub phase: BackupPhase,
    pub done: f64,
    /// 0 = not known
    pub total: f64,
    pub estimate: f64,
    pub started_at: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupHistoryRow {
    pub at: f64,
    pub kind: BackupOpKind,
    pub state: BackupOpState,
    pub backup_kind: Option<BackupKind>,
    pub backup_id: Option<String>,
    /// i18n key of the reason (never a path or content)
    pub reason: Option<String>,
    pub count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum BackupEvery {
    Daily,
    Weekly,
    Days,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupSchedule {
    pub enabled: bool,
    pub every: BackupEvery,
    /// ISO weekday 1 (Monday) … 7, for `weekly`
    pub weekday: u8,
    /// 2 … 30, for `days`
    pub days: u8,
    pub hour: u8,
    pub minute: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupSettings {
    /// off by default. Scheduled backups are always protected by the Windows account: S keeps no password.
    pub schedule: BackupSchedule,
    pub categories: Vec<BackupCategory>,
    /// scheduled backups kept (older verified ones made by S are removed)
    pub keep: u8,
    /// short Island notice when a backup finished or failed
    pub notify: bool,
    /// write "backup created" (time only) to the Timeline
    pub timeline: bool,
}
impl Default for BackupSettings {
    fn default() -> Self {
        Self {
            schedule: BackupSchedule {
                enabled: false,
                every: BackupEvery::Weekly,
                weekday: 7,
                days: 3,
                hour: 12,
                minute: 0,
            },
            categories: BackupCategory::all(),
            keep: 7,
            notify: true,
            timeline: false,
        }
    }
}
impl BackupSettings {
    pub fn valid(&self) -> Result<(), &'static str> {
        let s = &self.schedule;
        if !(1..=7).contains(&s.weekday)
            || !(2..=30).contains(&s.days)
            || s.hour > 23
            || s.minute > 59
        {
            return Err("schedule");
        }
        if !(1..=60).contains(&self.keep) {
            return Err("keep");
        }
        if !valid_categories(&self.categories) {
            return Err("categories");
        }
        Ok(())
    }
}

pub fn valid_categories(c: &[BackupCategory]) -> bool {
    let mut v = c.to_vec();
    v.sort();
    v.dedup();
    !v.is_empty() && v.len() == c.len()
}

#[derive(Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupRequest {
    pub categories: Vec<BackupCategory>,
    /// conversation ids; null = all
    pub chats: Option<Vec<String>>,
    /// note ids; null = all
    pub notes: Option<Vec<u32>>,
    pub protection: BackupProtection,
    pub password: Option<String>,
    /// the user's explicit choice to write personal data without encryption
    pub plain_ack: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupEstimate {
    pub category: BackupCategory,
    pub records: u32,
    pub bytes: f64,
    pub sensitive: bool,
    pub config: bool,
    pub strategy: BackupStrategy,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupDiff {
    pub category: BackupCategory,
    pub strategy: BackupStrategy,
    pub current: u32,
    pub backup: u32,
    pub add: u32,
    pub change: u32,
    pub remove: u32,
}

/// A verified backup waiting for the user's decision. Nothing in S's data has changed yet.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupRestorePlan {
    pub token: String,
    pub backup_id: String,
    pub created_at: f64,
    pub app_version: String,
    pub schema_version: u32,
    pub compat: BackupCompat,
    pub partial: bool,
    pub diffs: Vec<BackupDiff>,
    /// false: S's current database cannot be read; it will be set aside (never deleted) and a new one created
    pub live_ok: bool,
    pub expires_at: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupPending {
    /// `planned` = applied at the next start of S; `recoveryRequired` = interrupted, the user decides
    pub state: BackupOpState,
    pub categories: Vec<BackupCategory>,
    pub expires_at: f64,
    pub safety_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    pub settings: BackupSettings,
    pub target: Option<String>,
    pub next_due: Option<f64>,
    pub missed: u32,
    pub last_missed: Option<f64>,
    pub op: Option<BackupProgress>,
    pub plan: Option<BackupRestorePlan>,
    pub pending: Option<BackupPending>,
    /// last finished create / restore / schedule entry
    pub last: Option<BackupHistoryRow>,
    pub last_backup_at: Option<f64>,
    pub backups: u32,
    /// the stored backup list was unreadable and was set aside
    pub state_reset: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupEvent {
    Created(BackupKind),
    Failed,
    Missed,
    Restored,
    RecoveryRequired,
}
