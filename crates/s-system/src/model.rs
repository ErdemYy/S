//! IPC data contracts of the System engine (exported to TypeScript by tauri-specta).
//! Rule (ADR-0007): a value S could not read is a `Metric` with a non-available status, never 0.
use s_core::{Metric, MetricStatus};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
pub enum Topic {
    Cpu,
    Memory,
    Gpu,
    Disk,
    Network,
    Processes,
    Services,
    Ports,
    Docker,
    Wsl,
    Inventory,
    Health,
}

impl Topic {
    pub const ALL: [Topic; 12] = [
        Topic::Cpu,
        Topic::Memory,
        Topic::Gpu,
        Topic::Disk,
        Topic::Network,
        Topic::Processes,
        Topic::Services,
        Topic::Ports,
        Topic::Docker,
        Topic::Wsl,
        Topic::Inventory,
        Topic::Health,
    ];
    pub fn idx(self) -> usize {
        self as usize
    }
    /// runs on the slow worker (may take hundreds of ms or start a SafeCommand)
    pub fn is_slow(self) -> bool {
        matches!(
            self,
            Topic::Services | Topic::Docker | Topic::Wsl | Topic::Inventory
        )
    }
}

/// How fresh a subscriber needs its data (the engine maps it to intervals; see `sampler::interval_ms`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Rate {
    /// System screen in view (~1 s fast metrics)
    Live,
    /// Home glance (~3 s)
    Normal,
    /// background widgets (~10 s)
    Slow,
}

/// Which surface subscribes (for diagnostics and per-client limits; validated by serde).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Client {
    System,
    Home,
    Command,
    Atlas,
    Island,
    Settings,
    /// Phase 04: Projects / Project Details runtime correlation (processes, ports, Docker)
    Projects,
    /// Phase 07: AI Center process attribution (processes only, while the AI Center is visible)
    Ai,
    /// Phase 17: a paired phone's live stream (only while a stream asks for system data)
    Remote,
}

/// Read-only copy of the sampler's latest process / port / Docker caches for project runtime correlation
/// (Phase 04). `None` = that source has not been sampled (no subscriber, disabled, or not yet collected).
#[derive(Debug, Clone, Default)]
pub struct RuntimeSnapshot {
    pub procs: Option<Vec<ProcRow>>,
    pub ports: Option<Vec<PortRow>>,
    pub containers: Option<Vec<Container>>,
    pub at: f64,
}

// ── inventory (static) ──
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ComputerInfo {
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub board_vendor: Option<String>,
    pub board: Option<String>,
    pub bios: Option<String>,
    pub os_build: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CpuInfo {
    pub model: Option<String>,
    pub vendor: Option<String>,
    pub physical_cores: Option<u32>,
    pub logical: u32,
    pub packages: Option<u32>,
    /// nominal (base) clock from the registry
    pub base_mhz: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemModule {
    pub slot: Option<String>,
    pub capacity_bytes: f64,
    pub kind: Option<String>,
    pub speed_mts: Option<u32>,
    pub configured_mts: Option<u32>,
    pub manufacturer: Option<String>,
    pub part: Option<String>,
    pub form: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemInventory {
    pub status: MetricStatus,
    pub reason: Option<String>,
    pub modules: Vec<MemModule>,
    pub slots_total: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    /// adapter LUID ("0x<high>_0x<low>"), stable while Windows runs
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_bytes: f64,
    pub shared_bytes: f64,
    /// NVIDIA management library matched this adapter
    pub vendor_lib: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Media {
    Ssd,
    Hdd,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub index: u32,
    pub model: Option<String>,
    pub bus: String,
    pub media: Media,
    pub size_bytes: Option<f64>,
    pub volumes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub at: f64,
    pub computer: ComputerInfo,
    pub cpu: CpuInfo,
    pub memory: MemInventory,
    pub gpus: Vec<GpuInfo>,
    pub disks: Vec<DiskInfo>,
}

// ── live frames ──
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CpuFrame {
    /// "% Processor Utility" (frequency-aware, same counter as Task Manager), capped at 100
    pub total: Metric,
    /// "% Processor Time" (time-based) — the base that process CPU % is normalised against
    pub total_time: Metric,
    pub per_core: Vec<Option<f64>>,
    pub per_core_status: MetricStatus,
    pub freq_mhz: Metric,
    pub uptime_s: Metric,
    pub temp: Metric,
    pub processes: Metric,
    pub threads: Metric,
    pub handles: Metric,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryFrame {
    pub total: Metric,
    pub available: Metric,
    /// total − available (Task Manager "In use" incl. compressed)
    pub used: Metric,
    pub used_pct: Metric,
    pub commit_used: Metric,
    pub commit_limit: Metric,
    /// standby + modified (Task Manager "Cached")
    pub cached: Metric,
    pub standby: Metric,
    pub modified: Metric,
    pub free: Metric,
    pub kernel_paged: Metric,
    pub kernel_nonpaged: Metric,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EngineUse {
    pub kind: String,
    pub pct: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GpuLive {
    pub id: String,
    pub name: String,
    /// busiest engine type (Task Manager convention) — engine percentages are never summed
    pub util: Metric,
    pub engines: Vec<EngineUse>,
    pub dedicated_used: Metric,
    pub dedicated_total: Metric,
    pub shared_used: Metric,
    pub shared_total: Metric,
    pub temp: Metric,
    /// driver-reported slowdown temperature (used for alerts; never invented)
    pub temp_slowdown: Metric,
    pub power_w: Metric,
    pub clock_core: Metric,
    pub clock_mem: Metric,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GpuFrame {
    pub status: MetricStatus,
    pub reason: Option<String>,
    pub gpus: Vec<GpuLive>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VolumeLive {
    pub root: String,
    pub label: Option<String>,
    pub fs: Option<String>,
    /// fixed | removable | network | optical | ram | unknown
    pub kind: String,
    pub total: Metric,
    pub free: Metric,
    pub used_pct: Metric,
    pub disk_index: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskLive {
    pub index: u32,
    pub read: Metric,
    pub write: Metric,
    /// 100 − "% Idle Time" (Task Manager "Active time")
    pub active: Metric,
    pub latency_ms: Metric,
    pub temp: Metric,
    /// NVMe "percentage used" endurance estimate
    pub wear_pct: Metric,
    pub spare_pct: Metric,
    pub critical_warning: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DiskFrame {
    pub volumes: Vec<VolumeLive>,
    pub disks: Vec<DiskLive>,
    pub activity_status: MetricStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AdapterKind {
    Ethernet,
    Wifi,
    Virtual,
    Other,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AdapterLive {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: AdapterKind,
    pub connected: bool,
    pub link_bps: Metric,
    pub rx: Metric,
    pub tx: Metric,
    pub rx_total: Metric,
    pub tx_total: Metric,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NetworkFrame {
    pub status: MetricStatus,
    pub reason: Option<String>,
    pub adapters: Vec<AdapterLive>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProcRow {
    pub pid: u32,
    pub ppid: u32,
    /// process creation time, unix ms — with `pid` this is the process identity (PIDs are reused)
    pub start: f64,
    pub name: String,
    /// application group: file description when readable, otherwise the image name
    pub group: String,
    /// share of all logical processors; `None` while warming up
    pub cpu: Option<f64>,
    pub working_set: f64,
    /// private working set (Task Manager "Memory" column)
    pub private_ws: f64,
    /// commit charge (private bytes)
    pub private_bytes: f64,
    pub threads: u32,
    pub handles: u32,
    pub session: u32,
    pub suspended: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProcessFrame {
    pub status: MetricStatus,
    pub reason: Option<String>,
    pub at: f64,
    pub interval_ms: u32,
    pub procs: Vec<ProcRow>,
    /// sum of process CPU (time-based), for comparison with `CpuFrame::total_time`
    pub cpu_sum: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProcessDetail {
    pub pid: u32,
    pub start: f64,
    /// redacted (`%USERPROFILE%\…`)
    pub path: Option<String>,
    pub description: Option<String>,
    pub company: Option<String>,
    pub version: Option<String>,
    pub owner: Option<String>,
    pub access: MetricStatus,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SvcRow {
    pub name: String,
    pub display: String,
    /// running | stopped | startPending | stopPending | paused | other
    pub state: String,
    /// auto | autoDelayed | manual | disabled | boot | system | unknown
    pub start: String,
    pub pid: Option<u32>,
    /// own | shared | user | other
    pub kind: String,
    /// windows (binary under the Windows directory) | application | unknown
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ServiceFrame {
    pub status: MetricStatus,
    pub reason: Option<String>,
    pub at: f64,
    pub services: Vec<SvcRow>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PortRow {
    /// tcp | udp
    pub proto: String,
    pub ipv6: bool,
    pub addr: String,
    pub port: u16,
    /// loopback | all | specific
    pub bind: String,
    /// listen (TCP) | bound (UDP)
    pub state: String,
    pub pid: u32,
    pub process: Option<String>,
    /// established TCP connections on this local port (remote addresses are not collected)
    pub connections: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PortFrame {
    pub status: MetricStatus,
    pub reason: Option<String>,
    pub at: f64,
    pub ports: Vec<PortRow>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PortMap {
    pub private: u16,
    pub public: Option<u16>,
    pub proto: String,
    pub ip: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Container {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: Vec<PortMap>,
    /// Docker Compose labels (Phase 04 project correlation): `com.docker.compose.project` and
    /// `com.docker.compose.project.working_dir`. Only these two labels are read; other labels are ignored.
    pub compose_project: Option<String>,
    pub compose_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockerImage {
    pub tags: Vec<String>,
    pub size: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockerVolume {
    pub name: String,
    pub driver: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DockerFrame {
    /// notInstalled | notRunning | running | permissionDenied | disabled | error
    pub state: String,
    pub reason: Option<String>,
    pub at: f64,
    pub version: Option<String>,
    pub os: Option<String>,
    /// DOCKER_HOST / DOCKER_CONTEXT is set: S still only talks to the local engine pipe
    pub external_context: bool,
    pub containers: Vec<Container>,
    pub images: Vec<DockerImage>,
    pub volumes: Vec<DockerVolume>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Distro {
    pub name: String,
    pub version: Option<u32>,
    pub default: bool,
    pub running: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WslFrame {
    /// notInstalled | available | disabled | error
    pub state: String,
    pub reason: Option<String>,
    pub at: f64,
    pub distros: Vec<Distro>,
    pub running_status: MetricStatus,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    /// rule id + subject, stable while the condition lasts
    pub id: String,
    pub rule: String,
    pub subject: Option<String>,
    /// info | warning
    pub severity: String,
    pub active: bool,
    pub since: f64,
    pub cleared: Option<f64>,
    pub value: Option<f64>,
    pub threshold: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Insight {
    /// topMemory | sustainedCpu | lowDisk | dockerRunning | devPorts
    pub kind: String,
    pub subject: String,
    pub value: Option<f64>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HealthFrame {
    pub at: f64,
    pub enabled: bool,
    pub alerts: Vec<Alert>,
    pub insights: Vec<Insight>,
}

/// One push to one subscriber: only the topics it asked for that changed since its last frame.
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub seq: u32,
    pub at: f64,
    /// telemetry switched off by the user (everything else is then absent)
    pub disabled: bool,
    pub cpu: Option<CpuFrame>,
    pub memory: Option<MemoryFrame>,
    pub gpu: Option<GpuFrame>,
    pub disk: Option<DiskFrame>,
    pub network: Option<NetworkFrame>,
    pub processes: Option<ProcessFrame>,
    pub services: Option<ServiceFrame>,
    pub ports: Option<PortFrame>,
    pub docker: Option<DockerFrame>,
    pub wsl: Option<WslFrame>,
    pub inventory: Option<Inventory>,
    pub health: Option<HealthFrame>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPoint {
    /// bucket start, unix ms
    pub t: f64,
    pub avg: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistorySeries {
    pub metric: String,
    pub res_s: u32,
    /// memory | database
    pub origin: String,
    pub points: Vec<HistoryPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum HistoryRange {
    /// last 15 minutes, ~5 s points (memory)
    Min15,
    /// last 24 hours, 1 min points (memory)
    Hour24,
    /// 5 min buckets from the database
    Day7,
    Day30,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HistoryStats {
    pub enabled: bool,
    pub days: u32,
    pub rows: f64,
    pub oldest: Option<f64>,
    /// rough upper bound for the configured retention
    pub est_max_bytes: f64,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub enabled: bool,
    pub visible: String,
    pub subscriptions: u32,
    pub clients: Vec<Client>,
    /// topic → current interval in ms (0 = idle)
    pub intervals: Vec<(Topic, u32)>,
    pub collections: f64,
    pub last_cost_ms: Vec<(Topic, f64)>,
}
