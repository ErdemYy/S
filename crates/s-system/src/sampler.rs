//! Central adaptive sampler. One collector per metric family, shared by every subscriber (no duplicate
//! collectors). Demand = the fastest interval any active subscriber needs per topic + a low-rate baseline for
//! history/alerts. Nothing subscribed and no baseline → the sampler thread sleeps (0 collections).
//!
//! Threads: `s-sampler` (fast collectors: PDH, NtQuery, IP Helper …) and `s-sampler-slow` (SCM, Docker pipe,
//! SafeCommand) so a slow source never delays CPU/RAM. IPC handlers only read caches and never block on I/O.
//! Delivery: each subscriber gets only the topics it asked for that changed since its last frame; a failing
//! sink (closed channel, destroyed WebView) removes the subscription.
use crate::health::{self, Health, Inputs, Thresholds};
use crate::history::History;
use crate::model::*;
use crate::{docker, win};
use s_core::MetricStatus;
use s_core::prefs::SystemPrefs;
use s_persistence::Db;
use s_security::audit::Audit;
use s_security::policy::{DataSource, allowed};
use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub type Sink = Arc<dyn Fn(Frame) -> bool + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Visible,
    Minimized,
    /// main window destroyed (tray)
    Hidden,
}

pub fn now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

/// Interval for one topic at one rate under a profile. 0 = topic is not sampled periodically.
pub fn interval_ms(t: Topic, r: Rate, profile: &str) -> u32 {
    let fast = matches!(
        t,
        Topic::Cpu | Topic::Memory | Topic::Gpu | Topic::Disk | Topic::Network
    );
    let base = match (t, r) {
        (_, Rate::Live) if fast => 1000,
        (_, Rate::Normal) if fast => 3000,
        (_, Rate::Slow) if fast => 10_000,
        (Topic::Processes, Rate::Live) => {
            if profile == "detailed" {
                1000
            } else {
                2000
            }
        }
        (Topic::Processes, Rate::Normal) => 5000,
        (Topic::Processes, Rate::Slow) => 10_000,
        (Topic::Ports, Rate::Live) => 5000,
        (Topic::Ports, _) => 30_000,
        (Topic::Services, _) => 30_000,
        (Topic::Docker, Rate::Live) => 15_000,
        (Topic::Docker, _) => 60_000,
        (Topic::Wsl, _) => 60_000,
        (Topic::Inventory, _) => 600_000,
        (Topic::Health, Rate::Live) => 1000,
        (Topic::Health, Rate::Normal) => 3000,
        (Topic::Health, Rate::Slow) => 10_000,
        _ => 10_000,
    };
    if profile == "economy" { base * 2 } else { base }
}

const BASELINE_MS: u32 = 5000;
const BACKGROUND_MS: u32 = 10_000;
const MAX_SUBS: usize = 16;
/// new processes whose file description is resolved per pass (version resources are read lazily, spread out)
const GROUP_BUDGET: usize = 12;

struct Sub {
    id: u32,
    client: Client,
    topics: Vec<Topic>,
    rate: Rate,
    sink: Sink,
    sent: [u32; 12],
}

/// Copies of the cached frames (Phase 12, System Atlas).
#[derive(Debug, Clone, Default)]
pub struct CachedFrames {
    pub inventory: Option<Inventory>,
    pub network: Option<NetworkFrame>,
    pub network_at: Option<f64>,
    pub disk: Option<DiskFrame>,
    pub disk_at: Option<f64>,
    pub processes: Option<ProcessFrame>,
    pub services: Option<ServiceFrame>,
    pub ports: Option<PortFrame>,
    pub docker: Option<DockerFrame>,
    pub wsl: Option<WslFrame>,
}

#[derive(Default)]
struct Cache {
    seq: [u32; 12],
    at: [f64; 12],
    cpu: Option<CpuFrame>,
    memory: Option<MemoryFrame>,
    gpu: Option<GpuFrame>,
    disk: Option<DiskFrame>,
    network: Option<NetworkFrame>,
    processes: Option<ProcessFrame>,
    services: Option<ServiceFrame>,
    ports: Option<PortFrame>,
    docker: Option<DockerFrame>,
    wsl: Option<WslFrame>,
    inventory: Option<Inventory>,
    health: Option<HealthFrame>,
}

struct Shared {
    subs: Vec<Sub>,
    cache: Cache,
    prefs: SystemPrefs,
    visibility: Visibility,
    /// Phase 13: the native S Island is on screen (independent of the main window)
    island: bool,
    next_id: u32,
    shutdown: bool,
    next_due: [f64; 12],
    slow_busy: [bool; 12],
    force: [bool; 12],
    frame_seq: u32,
    collections: u64,
    cost_ms: [f64; 12],
    history: History,
    health: Health,
    disabled_sent: Vec<u32>,
    /// topic already holds a "switched off by the user" frame
    off_cached: [bool; 12],
}

struct Inner {
    m: Mutex<Shared>,
    cv: Condvar,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.m.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Snapshot of cached values for `Engine::cached_vitals`.
#[derive(Debug, Clone, Default)]
pub struct Vitals {
    pub cpu: Option<s_core::Metric>,
    pub mem_used_pct: Option<s_core::Metric>,
    pub mem_available: Option<s_core::Metric>,
    /// used % of each fixed volume
    pub volumes: Vec<s_core::Metric>,
    /// `(alert id, rule)`; None = health alerts are switched off
    pub alerts: Option<Vec<(String, String)>>,
    /// three largest application groups by private working set (only when processes are already cached)
    pub top_memory: Option<Vec<(String, f64)>>,
}

pub struct Engine {
    inner: Arc<Inner>,
    threads: Mutex<Vec<JoinHandle<()>>>,
    audit: Audit,
}

fn put(c: &mut Cache, t: Topic, now: f64) {
    c.seq[t.idx()] = c.seq[t.idx()].wrapping_add(1).max(1);
    c.at[t.idx()] = now;
}

impl Engine {
    pub fn start(prefs: SystemPrefs, db: Option<Arc<Db>>, audit: Audit) -> Self {
        let history = History::new(db, prefs.history, prefs.history_days);
        let inner = Arc::new(Inner {
            m: Mutex::new(Shared {
                subs: vec![],
                cache: Cache::default(),
                prefs,
                visibility: Visibility::Visible,
                island: false,
                next_id: 1,
                shutdown: false,
                next_due: [0.0; 12],
                slow_busy: [false; 12],
                force: [false; 12],
                frame_seq: 0,
                collections: 0,
                cost_ms: [0.0; 12],
                history,
                health: Health::default(),
                disabled_sent: vec![],
                off_cached: [false; 12],
            }),
            cv: Condvar::new(),
        });
        let (tx, rx) = mpsc::channel::<Topic>();
        let fast = {
            let inner = inner.clone();
            let audit = audit.clone();
            std::thread::Builder::new()
                .name("s-sampler".into())
                .spawn(move || fast_loop(inner, tx, audit))
                .ok()
        };
        let slow = {
            let inner = inner.clone();
            let audit = audit.clone();
            std::thread::Builder::new()
                .name("s-sampler-slow".into())
                .spawn(move || slow_loop(inner, rx, audit))
                .ok()
        };
        Self {
            inner,
            threads: Mutex::new(fast.into_iter().chain(slow).collect()),
            audit,
        }
    }

    pub fn subscribe(
        &self,
        client: Client,
        topics: Vec<Topic>,
        rate: Rate,
        sink: Sink,
    ) -> Result<u32, &'static str> {
        let mut topics = topics;
        topics.sort();
        topics.dedup();
        if topics.is_empty() {
            return Err("errors.input.empty");
        }
        let mut s = self.inner.lock();
        if s.subs.len() >= MAX_SUBS {
            // a leaked frontend subscription must never grow without bound: drop the oldest
            s.subs.remove(0);
        }
        let id = s.next_id;
        s.next_id = s.next_id.wrapping_add(1).max(1);
        // a new subscriber may need a topic sooner than its current schedule
        for t in &topics {
            let iv = interval_ms(*t, rate, &s.prefs.profile) as f64;
            let at = s.cache.at[t.idx()];
            let due = &mut s.next_due[t.idx()];
            *due = due.min(at + iv);
        }
        s.subs.push(Sub {
            id,
            client,
            topics,
            rate,
            sink,
            sent: [0; 12],
        });
        drop(s);
        self.inner.cv.notify_all();
        Ok(id)
    }

    pub fn unsubscribe(&self, id: u32) -> bool {
        let mut s = self.inner.lock();
        let n = s.subs.len();
        s.subs.retain(|x| x.id != id);
        n != s.subs.len()
    }

    /// The main WebView is gone (tray): every main-window subscription ends. The Island is a separate window and
    /// keeps its own subscription (Phase 13).
    pub fn unsubscribe_all(&self) {
        self.inner
            .lock()
            .subs
            .retain(|x| matches!(x.client, Client::Island | Client::Remote));
        self.inner.cv.notify_all();
    }

    /// Phase 13 (S Island): only alerts whose condition holds now (`None` = health alerts are switched off).
    /// `cached_vitals().alerts` also lists recently cleared ones; that existing behaviour is unchanged.
    pub fn active_alerts(&self) -> Option<Vec<(String, String)>> {
        let s = self.inner.lock();
        s.prefs.alerts.then(|| {
            s.health
                .alerts()
                .into_iter()
                .filter(|a| a.active)
                .map(|a| (a.id, a.rule))
                .collect()
        })
    }

    /// Phase 13: the Island is visible / hidden. Island subscriptions are sampled only while it is visible.
    pub fn set_island_visible(&self, on: bool) {
        let mut s = self.inner.lock();
        if s.island != on {
            s.island = on;
            if on {
                s.next_due = [0.0; 12];
            }
            drop(s);
            self.inner.cv.notify_all();
        }
    }

    pub fn set_visibility(&self, v: Visibility) {
        let mut s = self.inner.lock();
        if s.visibility != v {
            s.visibility = v;
            if v == Visibility::Visible {
                // resume promptly instead of waiting for the old schedule
                s.next_due = [0.0; 12];
            }
            drop(s);
            self.inner.cv.notify_all();
        }
    }

    pub fn configure(&self, p: SystemPrefs) {
        let mut s = self.inner.lock();
        let old = s.prefs.clone();
        for (src, a, b) in [
            (DataSource::Hardware, old.enabled, p.enabled),
            (DataSource::GpuVendor, old.gpu_vendor, p.gpu_vendor),
            (DataSource::Processes, old.processes, p.processes),
            (DataSource::Services, old.services, p.services),
            (DataSource::Ports, old.ports, p.ports),
            (DataSource::Docker, old.docker, p.docker),
            (DataSource::Wsl, old.wsl, p.wsl),
            (DataSource::History, old.history, p.history),
        ] {
            if a != b {
                self.audit.record(
                    "permission",
                    &format!("{src:?}"),
                    if b {
                        "disabled -> enabled"
                    } else {
                        "enabled -> disabled"
                    },
                );
            }
        }
        if old.history_days != p.history_days {
            self.audit.record(
                "retention",
                "History",
                &format!("{} -> {} days", old.history_days, p.history_days),
            );
        }
        s.history.configure(p.history, p.history_days);
        if !p.history && old.history {
            s.history.flush(false);
        }
        s.prefs = p;
        // re-evaluate everything now: switched-off sources must stop immediately
        s.next_due = [0.0; 12];
        s.force = [true; 12];
        s.disabled_sent.clear();
        s.off_cached = [false; 12];
        for sub in &mut s.subs {
            sub.sent = [0; 12];
        }
        drop(s);
        self.inner.cv.notify_all();
    }

    /// User asked to refresh a slow topic (inventory, services, Docker, WSL).
    pub fn refresh(&self, t: Topic) {
        let mut s = self.inner.lock();
        s.force[t.idx()] = true;
        s.next_due[t.idx()] = 0.0;
        drop(s);
        self.inner.cv.notify_all();
    }

    /// Latest cached processes, ports and containers (never triggers sampling; the caller subscribes first).
    pub fn runtime_snapshot(&self) -> RuntimeSnapshot {
        let s = self.inner.lock();
        RuntimeSnapshot {
            procs: s
                .cache
                .processes
                .as_ref()
                .filter(|f| f.status == MetricStatus::Available)
                .map(|f| f.procs.clone()),
            ports: s
                .cache
                .ports
                .as_ref()
                .filter(|f| f.status == MetricStatus::Available)
                .map(|f| f.ports.clone()),
            containers: s
                .cache
                .docker
                .as_ref()
                .filter(|f| f.state == "running")
                .map(|f| f.containers.clone()),
            at: now_ms(),
        }
    }

    /// Phase 12 (System Atlas): clones of the cached frames with their sample times. Read-only — nothing is
    /// sampled or subscribed; a topic nobody has subscribed yet is `None` (the Atlas shows it as not sampled).
    pub fn cached_frames(&self) -> CachedFrames {
        let s = self.inner.lock();
        let c = &s.cache;
        let at = |t: Topic| Some(c.at[t.idx()]).filter(|x| *x > 0.0);
        CachedFrames {
            inventory: c.inventory.clone(),
            network: c.network.clone(),
            network_at: at(Topic::Network),
            disk: c.disk.clone(),
            disk_at: at(Topic::Disk),
            processes: c.processes.clone(),
            services: c.services.clone(),
            ports: c.ports.clone(),
            docker: c.docker.clone(),
            wsl: c.wsl.clone(),
        }
    }

    /// Phase 09 (automation facts): the **cached** core metrics with their sample times and the active health
    /// alerts. Read-only — no collection is started, nothing is subscribed; values the sampler has not produced
    /// (or produced long ago) are reported as such by the caller, never as 0.
    pub fn cached_vitals(&self) -> Vitals {
        let s = self.inner.lock();
        let c = &s.cache;
        Vitals {
            cpu: c.cpu.as_ref().map(|f| f.total.clone()),
            mem_used_pct: c.memory.as_ref().map(|f| f.used_pct.clone()),
            mem_available: c.memory.as_ref().map(|f| f.available.clone()),
            volumes: c
                .disk
                .as_ref()
                .map(|f| {
                    f.volumes
                        .iter()
                        .filter(|v| v.kind == "fixed")
                        .map(|v| v.used_pct.clone())
                        .collect()
                })
                .unwrap_or_default(),
            alerts: s.prefs.alerts.then(|| {
                s.health
                    .alerts()
                    .into_iter()
                    .map(|a| (a.id, a.rule))
                    .collect()
            }),
            top_memory: c
                .processes
                .as_ref()
                .filter(|f| f.status == MetricStatus::Available)
                .map(|f| {
                    let mut v: Vec<(String, f64)> = f
                        .procs
                        .iter()
                        .map(|p| (p.group.clone(), p.private_ws))
                        .collect();
                    v.sort_by(|a, b| b.1.total_cmp(&a.1));
                    v.truncate(3);
                    v
                }),
        }
    }

    pub fn process_start(&self, pid: u32) -> Option<f64> {
        self.inner
            .lock()
            .cache
            .processes
            .as_ref()?
            .procs
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| p.start)
    }

    pub fn history(&self, metric: &str, range: HistoryRange) -> HistorySeries {
        self.inner.lock().history.query(metric, range, now_ms())
    }
    pub fn history_stats(&self) -> HistoryStats {
        self.inner.lock().history.stats()
    }
    pub fn history_clear(&self) -> usize {
        let n = self.inner.lock().history.clear();
        self.audit
            .record("history_clear", "History", &format!("{n} rows"));
        n
    }

    pub fn status(&self) -> EngineStatus {
        let s = self.inner.lock();
        let iv = demand(&s);
        EngineStatus {
            enabled: s.prefs.enabled,
            visible: format!("{:?}", s.visibility).to_lowercase(),
            subscriptions: s.subs.len() as u32,
            clients: s.subs.iter().map(|x| x.client).collect(),
            intervals: Topic::ALL.iter().map(|t| (*t, iv[t.idx()])).collect(),
            collections: s.collections as f64,
            last_cost_ms: Topic::ALL
                .iter()
                .map(|t| (*t, s.cost_ms[t.idx()]))
                .collect(),
        }
    }

    /// Stop both threads and flush history (bounded wait).
    pub fn shutdown(&self) {
        {
            let mut s = self.inner.lock();
            s.shutdown = true;
            s.history.flush(true);
        }
        self.inner.cv.notify_all();
        let hs: Vec<JoinHandle<()>> =
            std::mem::take(&mut *self.threads.lock().unwrap_or_else(|p| p.into_inner()));
        let deadline = Instant::now() + Duration::from_millis(1500);
        for h in hs {
            while !h.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn source_of(t: Topic) -> DataSource {
    match t {
        Topic::Processes => DataSource::Processes,
        Topic::Services => DataSource::Services,
        Topic::Ports => DataSource::Ports,
        Topic::Docker => DataSource::Docker,
        Topic::Wsl => DataSource::Wsl,
        _ => DataSource::Hardware,
    }
}

/// Per-topic interval in ms right now (0 = idle).
fn demand(s: &Shared) -> [u32; 12] {
    let mut iv = [0u32; 12];
    if !s.prefs.enabled {
        return iv;
    }
    let mut want = |t: Topic, ms: u32| {
        if !allowed(source_of(t), &s.prefs) {
            return;
        }
        let e = &mut iv[t.idx()];
        *e = if *e == 0 { ms } else { (*e).min(ms) };
    };
    // the main window's subscribers count while it is visible; the Island's while the Island is on screen
    let main_visible = s.visibility == Visibility::Visible;
    {
        for sub in s.subs.iter().filter(|x| {
            match x.client {
                Client::Island => s.island || main_visible,
                // Phase 17: a paired phone's live stream exists only while it is open (the remote engine
                // unsubscribes when the last stream closes), whatever the desktop window does
                Client::Remote => true,
                _ => main_visible,
            }
        }) {
            for t in &sub.topics {
                let ms = interval_ms(*t, sub.rate, &s.prefs.profile);
                want(*t, ms);
                if *t == Topic::Health {
                    // health needs the core metrics; process/port insights at a relaxed pace
                    for f in [Topic::Cpu, Topic::Memory, Topic::Disk, Topic::Gpu] {
                        want(f, ms);
                    }
                    want(Topic::Processes, 10_000.max(ms));
                    want(Topic::Ports, 30_000);
                }
            }
        }
    }
    let base = match s.visibility {
        Visibility::Visible | Visibility::Minimized if s.prefs.history || s.prefs.alerts => {
            Some(BASELINE_MS)
        }
        Visibility::Hidden if s.prefs.background && (s.prefs.history || s.prefs.alerts) => {
            Some(BACKGROUND_MS)
        }
        _ => None,
    };
    if let Some(ms) = base {
        for t in [
            Topic::Cpu,
            Topic::Memory,
            Topic::Gpu,
            Topic::Disk,
            Topic::Network,
        ] {
            want(t, ms);
        }
    }
    iv
}

/// A subscriber asked for a source the user switched off: answer once with an explicit "disabled" frame
/// (zero OS access) so the UI never waits forever and never shows stale or demo data instead.
fn mark_switched_off(s: &mut Shared, now: f64) {
    for t in [
        Topic::Processes,
        Topic::Ports,
        Topic::Services,
        Topic::Docker,
        Topic::Wsl,
    ] {
        let i = t.idx();
        if allowed(source_of(t), &s.prefs)
            || s.off_cached[i]
            || !s.subs.iter().any(|x| x.topics.contains(&t))
        {
            continue;
        }
        let why = Some("sys.reason.disabledByUser".to_owned());
        let st = MetricStatus::Unavailable;
        match t {
            Topic::Processes => {
                s.cache.processes = Some(ProcessFrame {
                    status: st,
                    reason: why,
                    at: now,
                    interval_ms: 0,
                    procs: vec![],
                    cpu_sum: None,
                })
            }
            Topic::Ports => {
                s.cache.ports = Some(PortFrame {
                    status: st,
                    reason: why,
                    at: now,
                    ports: vec![],
                })
            }
            Topic::Services => {
                s.cache.services = Some(ServiceFrame {
                    status: st,
                    reason: why,
                    at: now,
                    services: vec![],
                })
            }
            Topic::Docker => {
                s.cache.docker = Some(docker::empty("disabled", why.as_deref(), now, false))
            }
            Topic::Wsl => {
                s.cache.wsl = Some(WslFrame {
                    state: "disabled".into(),
                    reason: why,
                    at: now,
                    distros: vec![],
                    running_status: st,
                })
            }
            _ => {}
        }
        s.off_cached[i] = true;
        put(&mut s.cache, t, now);
    }
}

fn wants_vendor_gpu(s: &Shared) -> bool {
    // NVML only while someone looks at GPU details live (on hybrid laptops it may wake the discrete GPU)
    allowed(DataSource::GpuVendor, &s.prefs)
        && s.visibility == Visibility::Visible
        && s.subs.iter().any(|x| {
            x.rate == Rate::Live
                && x.topics
                    .iter()
                    .any(|t| matches!(t, Topic::Gpu | Topic::Inventory))
        })
}

struct Fast {
    cpu: Option<win::cpu::Cpu>,
    mem: Option<win::memory::Memory>,
    gpu: Option<win::gpu::Gpu>,
    disk: Option<win::disk::Disk>,
    net: Option<win::net::Net>,
    procs: Option<win::procs::Procs>,
    /// (pid, start bits) → (ema cpu %, covered ms, last ms)
    ema: HashMap<(u32, u64), (f64, f64, f64)>,
    logical: u32,
}

fn fast_loop(inner: Arc<Inner>, slow_tx: mpsc::Sender<Topic>, audit: Audit) {
    let logical = win::cpu::logical_count();
    let mut f = Fast {
        cpu: None,
        mem: None,
        gpu: None,
        disk: None,
        net: None,
        procs: None,
        ema: HashMap::new(),
        logical,
    };
    let mut idle_since: [Option<f64>; 12] = [None; 12];
    loop {
        let now = now_ms();
        let (due, vendor, wait_ms, prefs) = {
            let mut s = inner.lock();
            if s.shutdown {
                return;
            }
            let iv = demand(&s);
            let mut due = Vec::new();
            let mut wait = 5000.0f64;
            for t in Topic::ALL {
                let i = t.idx();
                let forced = s.force[i];
                if iv[i] == 0 && !forced {
                    continue;
                }
                if t == Topic::Inventory && s.cache.inventory.is_some() && !forced {
                    continue;
                }
                if t == Topic::Health {
                    continue; // derived after fast collection
                }
                if now >= s.next_due[i] || forced {
                    due.push(t);
                    s.force[i] = false;
                    s.next_due[i] = now + iv[i].max(250) as f64;
                    if iv[i] > 0 {
                        wait = wait.min(iv[i].max(250) as f64);
                    }
                } else {
                    wait = wait.min(s.next_due[i] - now);
                }
            }
            // telemetry off → tell each subscriber once
            if !s.prefs.enabled {
                let ids: Vec<u32> = s
                    .subs
                    .iter()
                    .map(|x| x.id)
                    .filter(|id| !s.disabled_sent.contains(id))
                    .collect();
                s.disabled_sent.extend(ids.iter().copied());
                let sinks: Vec<(u32, Sink)> = s
                    .subs
                    .iter()
                    .filter(|x| ids.contains(&x.id))
                    .map(|x| (x.id, x.sink.clone()))
                    .collect();
                drop(s);
                for (_, sink) in sinks {
                    let _ = sink(Frame {
                        disabled: true,
                        at: now,
                        ..Default::default()
                    });
                }
                let s = inner.lock();
                let _ = inner.cv.wait_timeout(s, Duration::from_millis(5000));
                continue;
            }
            mark_switched_off(&mut s, now);
            (due, wants_vendor_gpu(&s), wait, s.prefs.clone())
        };

        let mut changed_fast = false;
        for t in &due {
            if t.is_slow() && *t != Topic::Inventory {
                let busy = {
                    let mut s = inner.lock();
                    std::mem::replace(&mut s.slow_busy[t.idx()], true)
                };
                if !busy {
                    let _ = slow_tx.send(*t);
                }
                continue;
            }
            let t0 = Instant::now();
            let iv = { demand(&inner.lock())[t.idx()].max(1000) };
            collect_fast(&inner, &mut f, *t, now, iv, vendor, &prefs, &audit);
            let mut s = inner.lock();
            s.cost_ms[t.idx()] = t0.elapsed().as_secs_f64() * 1000.0;
            s.collections += 1;
            changed_fast = true;
        }

        // release idle collectors (PDH queries, NVML) after 60 s without demand
        {
            let s = inner.lock();
            let iv = demand(&s);
            drop(s);
            for t in [
                Topic::Cpu,
                Topic::Memory,
                Topic::Gpu,
                Topic::Disk,
                Topic::Network,
                Topic::Processes,
            ] {
                if iv[t.idx()] == 0 {
                    let since = *idle_since[t.idx()].get_or_insert(now);
                    if now - since > 60_000.0 {
                        match t {
                            Topic::Cpu => f.cpu = None,
                            Topic::Memory => f.mem = None,
                            Topic::Gpu => f.gpu = None,
                            Topic::Disk => f.disk = None,
                            Topic::Network => f.net = None,
                            Topic::Processes => {
                                f.procs = None;
                                f.ema.clear();
                            }
                            _ => {}
                        }
                    }
                } else {
                    idle_since[t.idx()] = None;
                }
            }
            if !vendor && let Some(g) = f.gpu.as_mut() {
                g.release_vendor();
            }
        }

        if changed_fast {
            derive(&inner, &f, now, &prefs);
        }
        deliver(&inner);
        let s = inner.lock();
        if s.shutdown {
            return;
        }
        let _ = inner
            .cv
            .wait_timeout(s, Duration::from_millis(wait_ms.clamp(20.0, 5000.0) as u64));
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_fast(
    inner: &Inner,
    f: &mut Fast,
    t: Topic,
    now: f64,
    iv: u32,
    vendor: bool,
    prefs: &SystemPrefs,
    audit: &Audit,
) {
    match t {
        Topic::Cpu => {
            let fr = f.cpu.get_or_insert_with(win::cpu::Cpu::new).sample(now, iv);
            let mut s = inner.lock();
            if let Some(v) = fr.total.value {
                s.history.record("cpu", v, now);
            }
            s.cache.cpu = Some(fr);
            put(&mut s.cache, t, now);
        }
        Topic::Memory => {
            let fr = f
                .mem
                .get_or_insert_with(win::memory::Memory::new)
                .sample(now, iv);
            let mut s = inner.lock();
            if let Some(v) = fr.used_pct.value {
                s.history.record("mem", v, now);
            }
            s.cache.memory = Some(fr);
            put(&mut s.cache, t, now);
        }
        Topic::Gpu => {
            let fr = f
                .gpu
                .get_or_insert_with(win::gpu::Gpu::new)
                .sample(now, iv, vendor);
            let mut s = inner.lock();
            for (k, g) in fr.gpus.iter().take(4).enumerate() {
                if let Some(v) = g.util.value {
                    s.history.record(&format!("gpu{k}"), v, now);
                }
                if let Some(v) = g.temp.value {
                    s.history.record(&format!("gpu{k}.temp"), v, now);
                }
            }
            s.cache.gpu = Some(fr);
            put(&mut s.cache, t, now);
        }
        Topic::Disk => {
            let fr = f
                .disk
                .get_or_insert_with(win::disk::Disk::new)
                .sample(now, iv);
            let r: Option<f64> = fr.disks.iter().map(|d| d.read.value).sum();
            let w: Option<f64> = fr.disks.iter().map(|d| d.write.value).sum();
            let mut s = inner.lock();
            if let (Some(r), Some(w)) = (r, w) {
                s.history.record("disk.read", r, now);
                s.history.record("disk.write", w, now);
            }
            s.cache.disk = Some(fr);
            put(&mut s.cache, t, now);
        }
        Topic::Network => {
            let fr = f.net.get_or_insert_with(win::net::Net::new).sample(now, iv);
            // totals across physical adapters only (virtual adapters would double-count the same traffic)
            let phys = fr
                .adapters
                .iter()
                .filter(|a| a.kind != AdapterKind::Virtual);
            let (rx, tx): (Option<f64>, Option<f64>) =
                phys.fold((Some(0.0), Some(0.0)), |(a, b), x| {
                    (
                        a.zip(x.rx.value).map(|(a, b)| a + b),
                        b.zip(x.tx.value).map(|(a, b)| a + b),
                    )
                });
            let mut s = inner.lock();
            if let (Some(rx), Some(tx)) = (rx, tx) {
                s.history.record("net.rx", rx, now);
                s.history.record("net.tx", tx, now);
            }
            s.cache.network = Some(fr);
            put(&mut s.cache, t, now);
        }
        Topic::Processes => {
            if !allowed(DataSource::Processes, prefs) {
                let mut s = inner.lock();
                s.cache.processes = Some(ProcessFrame {
                    status: MetricStatus::Unavailable,
                    reason: Some("sys.reason.disabledByUser".into()),
                    at: now,
                    interval_ms: 0,
                    procs: vec![],
                    cpu_sum: None,
                });
                put(&mut s.cache, t, now);
                return;
            }
            let logical = f.logical;
            let fr = match f
                .procs
                .get_or_insert_with(|| win::procs::Procs::new(logical))
                .sample(GROUP_BUDGET)
            {
                Ok(rows) => {
                    let sum: Option<f64> = rows.iter().map(|r| r.cpu).sum();
                    // rolling 60 s average per process identity (for "sustained CPU" insights)
                    let mut next = HashMap::with_capacity(rows.len());
                    for r in &rows {
                        let k = (r.pid, r.start.to_bits());
                        let (avg, cov, last) = f.ema.get(&k).copied().unwrap_or((0.0, 0.0, now));
                        let v = match r.cpu {
                            Some(c) => {
                                let dt = (now - last).clamp(0.0, 60_000.0);
                                let a = (dt / 60_000.0).clamp(0.0, 1.0);
                                (avg + (c - avg) * a.max(0.05), cov + dt, now)
                            }
                            None => (avg, cov, now),
                        };
                        next.insert(k, v);
                    }
                    f.ema = next;
                    ProcessFrame {
                        status: MetricStatus::Available,
                        reason: None,
                        at: now,
                        interval_ms: iv,
                        procs: rows,
                        cpu_sum: sum,
                    }
                }
                Err((st, why)) => {
                    audit.access_failure_once("processes", why);
                    ProcessFrame {
                        status: st,
                        reason: Some(why.into()),
                        at: now,
                        interval_ms: iv,
                        procs: vec![],
                        cpu_sum: None,
                    }
                }
            };
            let mut s = inner.lock();
            s.cache.processes = Some(fr);
            put(&mut s.cache, t, now);
        }
        Topic::Ports => {
            let fr = if !allowed(DataSource::Ports, prefs) {
                PortFrame {
                    status: MetricStatus::Unavailable,
                    reason: Some("sys.reason.disabledByUser".into()),
                    at: now,
                    ports: vec![],
                }
            } else {
                let names: HashMap<u32, String> = inner
                    .lock()
                    .cache
                    .processes
                    .as_ref()
                    .map(|p| p.procs.iter().map(|r| (r.pid, r.name.clone())).collect())
                    .unwrap_or_default();
                let names = if names.is_empty() && allowed(DataSource::Processes, prefs) {
                    // ports alone (without the process view open): resolve names from one process snapshot
                    win::procs::Procs::new(f.logical)
                        .sample(0)
                        .map(|rs| rs.into_iter().map(|r| (r.pid, r.name)).collect())
                        .unwrap_or_default()
                } else {
                    names
                };
                match win::ports::list(&names) {
                    Ok(ports) => PortFrame {
                        status: MetricStatus::Available,
                        reason: None,
                        at: now,
                        ports,
                    },
                    Err((st, why)) => {
                        audit.access_failure_once("ports", why);
                        PortFrame {
                            status: st,
                            reason: Some(why.into()),
                            at: now,
                            ports: vec![],
                        }
                    }
                }
            };
            let mut s = inner.lock();
            s.cache.ports = Some(fr);
            put(&mut s.cache, t, now);
        }
        Topic::Inventory => {
            let raw = win::smbios::read_raw();
            let st = raw.as_deref().map(win::smbios::parse).unwrap_or_default();
            let mut computer = win::smbios::computer(&st);
            computer.os_build = windows_registry::LOCAL_MACHINE
                .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
                .ok()
                .and_then(|k| {
                    Some(format!(
                        "{} {}",
                        k.get_string("DisplayVersion").ok()?,
                        k.get_string("CurrentBuild").ok()?
                    ))
                });
            let memory = if raw.is_some() {
                win::smbios::memory(&st)
            } else {
                MemInventory {
                    status: MetricStatus::Unsupported,
                    reason: Some("sys.reason.smbiosUnavailable".into()),
                    modules: vec![],
                    slots_total: None,
                }
            };
            let gpus = f
                .gpu
                .get_or_insert_with(win::gpu::Gpu::new)
                .inventory(vendor);
            let disks = f
                .disk
                .get_or_insert_with(win::disk::Disk::new)
                .inventory(now);
            let inv = Inventory {
                at: now,
                computer,
                cpu: win::cpu::inventory(),
                memory,
                gpus,
                disks,
            };
            let mut s = inner.lock();
            s.cache.inventory = Some(inv);
            put(&mut s.cache, t, now);
        }
        _ => {}
    }
}

fn derive(inner: &Inner, f: &Fast, now: f64, prefs: &SystemPrefs) {
    let mut s = inner.lock();
    s.history.tick(now);
    let wants_health = s.subs.iter().any(|x| x.topics.contains(&Topic::Health));
    if !(prefs.alerts || wants_health) {
        return;
    }
    let c = &s.cache;
    let stale = |i: usize, iv: f64| c.seq[i] > 0 && now - c.at[i] > iv * 3.0 + 5000.0;
    let mut inputs = Inputs {
        cpu: c.cpu.as_ref().and_then(|x| x.total.value),
        mem_pct: c.memory.as_ref().and_then(|x| x.used_pct.value),
        volumes: c
            .disk
            .as_ref()
            .map(|d| {
                d.volumes
                    .iter()
                    .filter(|v| v.kind == "fixed")
                    .map(|v| (v.root.clone(), v.used_pct.value))
                    .collect()
            })
            .unwrap_or_default(),
        gpus: c
            .gpu
            .as_ref()
            .map(|g| {
                g.gpus
                    .iter()
                    .map(|x| {
                        (
                            x.id.clone(),
                            x.name.clone(),
                            x.temp.value,
                            x.temp_slowdown.value,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        sources: vec![],
    };
    // a core source that stopped answering (error status, or no fresh data while demanded)
    for (name, i, failing) in [
        (
            "cpu",
            Topic::Cpu.idx(),
            c.cpu
                .as_ref()
                .is_some_and(|x| x.total.status == MetricStatus::Error),
        ),
        (
            "memory",
            Topic::Memory.idx(),
            c.memory
                .as_ref()
                .is_some_and(|x| x.total.status == MetricStatus::Error),
        ),
        (
            "network",
            Topic::Network.idx(),
            c.network
                .as_ref()
                .is_some_and(|x| x.status == MetricStatus::Error),
        ),
    ] {
        inputs
            .sources
            .push((name.into(), failing || stale(i, 10_000.0)));
    }
    let th = Thresholds {
        cpu_pct: prefs.cpu_pct,
        ram_pct: prefs.ram_pct,
        disk_pct: prefs.disk_pct,
    };
    let changed = if prefs.alerts {
        s.health.evaluate(&inputs, &th, now)
    } else {
        false
    };
    if !wants_health {
        return;
    }
    let need = 100.0 / f.logical.max(1) as f64 * 0.8; // ≥ 80 % of one logical processor
    let procs = s
        .cache
        .processes
        .as_ref()
        .filter(|p| p.status == MetricStatus::Available);
    let mut sustained: Vec<(String, f64)> = procs
        .map(|p| {
            p.procs
                .iter()
                .filter_map(|r| {
                    let (avg, cov, _) = f.ema.get(&(r.pid, r.start.to_bits()))?;
                    (*cov >= 60_000.0 && *avg >= need)
                        .then(|| (format!("{} ({})", r.group, r.pid), *avg))
                })
                .collect()
        })
        .unwrap_or_default();
    sustained.sort_by(|a, b| b.1.total_cmp(&a.1));
    let running = s
        .cache
        .docker
        .as_ref()
        .filter(|d| d.state == "running")
        .map(|d| d.containers.iter().filter(|c| c.state == "running").count());
    let ins = health::insights(
        procs.map(|p| p.procs.as_slice()),
        &sustained,
        s.cache
            .disk
            .as_ref()
            .map(|d| d.volumes.as_slice())
            .unwrap_or(&[]),
        running,
        s.cache
            .ports
            .as_ref()
            .filter(|p| p.status == MetricStatus::Available)
            .map(|p| p.ports.as_slice()),
        &procs
            .map(|p| {
                p.procs
                    .iter()
                    .filter(|r| r.session != 0)
                    .map(|r| r.pid)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
    );
    let first = s.cache.health.is_none();
    let alerts = if prefs.alerts {
        s.health.alerts()
    } else {
        vec![]
    };
    let insights_changed = s.cache.health.as_ref().is_none_or(|h| {
        h.insights.len() != ins.len()
            || h.insights
                .iter()
                .zip(&ins)
                .any(|(a, b)| a.subject != b.subject || a.kind != b.kind)
    });
    // health is re-sent when alerts/insights change, and at least every 10 s (values inside insights move)
    let periodic = now - s.cache.at[Topic::Health.idx()] >= 10_000.0;
    if first || changed || insights_changed || periodic {
        s.cache.health = Some(HealthFrame {
            at: now,
            enabled: prefs.alerts,
            alerts,
            insights: ins,
        });
        put(&mut s.cache, Topic::Health, now);
    }
}

fn slow_loop(inner: Arc<Inner>, rx: mpsc::Receiver<Topic>, audit: Audit) {
    while let Ok(t) = rx.recv() {
        let (prefs, shutdown) = {
            let s = inner.lock();
            (s.prefs.clone(), s.shutdown)
        };
        if shutdown {
            return;
        }
        let now = now_ms();
        let t0 = Instant::now();
        match t {
            Topic::Services => {
                let fr = if !allowed(DataSource::Services, &prefs) {
                    ServiceFrame {
                        status: MetricStatus::Unavailable,
                        reason: Some("sys.reason.disabledByUser".into()),
                        at: now,
                        services: vec![],
                    }
                } else {
                    match win::services::list() {
                        Ok(services) => ServiceFrame {
                            status: MetricStatus::Available,
                            reason: None,
                            at: now,
                            services,
                        },
                        Err((st, why)) => {
                            audit.access_failure_once("services", why);
                            ServiceFrame {
                                status: st,
                                reason: Some(why.into()),
                                at: now,
                                services: vec![],
                            }
                        }
                    }
                };
                let mut s = inner.lock();
                s.cache.services = Some(fr);
                put(&mut s.cache, t, now);
            }
            Topic::Docker => {
                let fr = docker_frame(&prefs, now, &audit);
                let mut s = inner.lock();
                s.cache.docker = Some(fr);
                put(&mut s.cache, t, now);
            }
            Topic::Wsl => {
                let fr = if !allowed(DataSource::Wsl, &prefs) {
                    WslFrame {
                        state: "disabled".into(),
                        reason: Some("sys.reason.disabledByUser".into()),
                        at: now,
                        distros: vec![],
                        running_status: MetricStatus::Unavailable,
                    }
                } else {
                    // `wsl.exe` only runs while someone has the WSL view open (Live)
                    let live = inner
                        .lock()
                        .subs
                        .iter()
                        .any(|x| x.rate == Rate::Live && x.topics.contains(&Topic::Wsl));
                    win::wsl::sample(now, live)
                };
                let mut s = inner.lock();
                s.cache.wsl = Some(fr);
                put(&mut s.cache, t, now);
            }
            _ => {}
        }
        let mut s = inner.lock();
        s.slow_busy[t.idx()] = false;
        s.cost_ms[t.idx()] = t0.elapsed().as_secs_f64() * 1000.0;
        s.collections += 1;
        drop(s);
        inner.cv.notify_all();
    }
}

fn docker_frame(prefs: &SystemPrefs, now: f64, audit: &Audit) -> DockerFrame {
    use win::docker_pipe::{PipeError, get, installed, pipe_exists};
    let ext = docker::external_context();
    if !allowed(DataSource::Docker, prefs) {
        return docker::empty("disabled", Some("sys.reason.disabledByUser"), now, ext);
    }
    if !pipe_exists() {
        return if installed() {
            docker::empty("notRunning", Some("sys.reason.dockerNotRunning"), now, ext)
        } else {
            docker::empty(
                "notInstalled",
                Some("sys.reason.dockerNotInstalled"),
                now,
                ext,
            )
        };
    }
    let to = Duration::from_secs(4);
    let version = match get(docker::P_VERSION, to) {
        Ok(r) => match docker::json(&r) {
            Some(v) => v,
            None => {
                return docker::empty(
                    "notRunning",
                    Some("sys.reason.dockerEngineStopped"),
                    now,
                    ext,
                );
            }
        },
        Err(PipeError::NoPipe) => {
            return docker::empty("notRunning", Some("sys.reason.dockerNotRunning"), now, ext);
        }
        Err(PipeError::PermissionDenied) => {
            audit.access_failure_once("docker", "sys.reason.permissionDenied");
            return docker::empty(
                "permissionDenied",
                Some("sys.reason.dockerPermission"),
                now,
                ext,
            );
        }
        Err(PipeError::Timeout) => {
            return docker::empty("error", Some("sys.reason.timeout"), now, ext);
        }
        Err(PipeError::Io) => {
            return docker::empty(
                "notRunning",
                Some("sys.reason.dockerEngineStopped"),
                now,
                ext,
            );
        }
    };
    let mut fr = docker::empty("running", None, now, ext);
    fr.version = version["Version"].as_str().map(str::to_owned);
    fr.os = version["Os"]
        .as_str()
        .map(|o| format!("{o}/{}", version["Arch"].as_str().unwrap_or("?")));
    fr.containers = get(docker::P_CONTAINERS, to)
        .ok()
        .and_then(|r| docker::json(&r))
        .map(|v| docker::containers(&v))
        .unwrap_or_default();
    fr.images = get(docker::P_IMAGES, to)
        .ok()
        .and_then(|r| docker::json(&r))
        .map(|v| docker::images(&v))
        .unwrap_or_default();
    fr.volumes = get(docker::P_VOLUMES, to)
        .ok()
        .and_then(|r| docker::json(&r))
        .map(|v| docker::volumes(&v))
        .unwrap_or_default();
    fr
}

fn deliver(inner: &Inner) {
    let mut out: Vec<(u32, Sink, Frame)> = Vec::new();
    {
        let mut s = inner.lock();
        if s.visibility != Visibility::Visible || !s.prefs.enabled {
            return;
        }
        let seq = s.cache.seq;
        let mut frame_seq = s.frame_seq;
        let now = now_ms();
        let Shared { subs, cache, .. } = &mut *s;
        for sub in subs.iter_mut() {
            let mut fr = Frame::default();
            let mut any = false;
            for t in &sub.topics {
                let i = t.idx();
                if seq[i] == 0 || sub.sent[i] == seq[i] {
                    continue;
                }
                sub.sent[i] = seq[i];
                any = true;
                match t {
                    Topic::Cpu => fr.cpu = cache.cpu.clone(),
                    Topic::Memory => fr.memory = cache.memory.clone(),
                    Topic::Gpu => fr.gpu = cache.gpu.clone(),
                    Topic::Disk => fr.disk = cache.disk.clone(),
                    Topic::Network => fr.network = cache.network.clone(),
                    Topic::Processes => fr.processes = cache.processes.clone(),
                    Topic::Services => fr.services = cache.services.clone(),
                    Topic::Ports => fr.ports = cache.ports.clone(),
                    Topic::Docker => fr.docker = cache.docker.clone(),
                    Topic::Wsl => fr.wsl = cache.wsl.clone(),
                    Topic::Inventory => fr.inventory = cache.inventory.clone(),
                    Topic::Health => fr.health = cache.health.clone(),
                }
            }
            if any {
                frame_seq = frame_seq.wrapping_add(1);
                fr.seq = frame_seq;
                fr.at = now;
                out.push((sub.id, sub.sink.clone(), fr));
            }
        }
        s.frame_seq = frame_seq;
    }
    let mut dead = Vec::new();
    for (id, sink, fr) in out {
        if !sink(fr) {
            dead.push(id);
        }
    }
    if !dead.is_empty() {
        inner.lock().subs.retain(|x| !dead.contains(&x.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn prefs() -> SystemPrefs {
        s_core::prefs::system(&s_core::prefs::default_state())
    }

    #[test]
    fn intervals_follow_rate_and_profile() {
        assert_eq!(interval_ms(Topic::Cpu, Rate::Live, "balanced"), 1000);
        assert_eq!(interval_ms(Topic::Cpu, Rate::Normal, "balanced"), 3000);
        assert_eq!(interval_ms(Topic::Cpu, Rate::Live, "economy"), 2000);
        assert_eq!(interval_ms(Topic::Processes, Rate::Live, "detailed"), 1000);
        assert_eq!(interval_ms(Topic::Services, Rate::Live, "balanced"), 30_000);
    }

    #[test]
    fn demand_is_zero_without_subscribers_or_when_hidden() {
        let mut p = prefs();
        p.history = false;
        p.alerts = false;
        let e = Engine::start(p.clone(), None, Audit::new(None));
        assert!(
            e.status().intervals.iter().all(|(_, ms)| *ms == 0),
            "nothing subscribed → idle"
        );
        let id = e
            .subscribe(
                Client::System,
                vec![Topic::Cpu, Topic::Processes],
                Rate::Live,
                Arc::new(|_| true),
            )
            .unwrap();
        let iv: HashMap<Topic, u32> = e.status().intervals.into_iter().collect();
        assert_eq!(
            (iv[&Topic::Cpu], iv[&Topic::Processes], iv[&Topic::Gpu]),
            (1000, 2000, 0)
        );
        e.set_visibility(Visibility::Minimized);
        assert!(
            e.status().intervals.iter().all(|(_, ms)| *ms == 0),
            "minimised, no history → no sampling"
        );
        e.set_visibility(Visibility::Visible);
        assert!(e.unsubscribe(id));
        assert!(!e.unsubscribe(id));
        e.shutdown();
    }

    #[test]
    fn remote_subscription_is_independent_of_the_window() {
        let mut p = prefs();
        p.history = false;
        p.alerts = false;
        let e = Engine::start(p, None, Audit::new(None));
        let id = e
            .subscribe(
                Client::Remote,
                vec![Topic::Cpu, Topic::Memory],
                Rate::Normal,
                Arc::new(|_| true),
            )
            .unwrap();
        e.set_visibility(Visibility::Hidden);
        e.unsubscribe_all();
        let iv: HashMap<Topic, u32> = e.status().intervals.into_iter().collect();
        assert!(iv[&Topic::Cpu] > 0 && iv[&Topic::Memory] > 0);
        assert_eq!(iv[&Topic::Processes], 0);
        assert!(e.unsubscribe(id));
        assert!(
            e.status().intervals.iter().all(|(_, ms)| *ms == 0),
            "stream closed → idle"
        );
        e.shutdown();
    }

    #[test]
    fn island_subscription_follows_island_visibility() {
        let e = Engine::start(prefs(), None, Audit::new(None));
        let id = e
            .subscribe(
                Client::Island,
                vec![Topic::Cpu, Topic::Memory],
                Rate::Slow,
                Arc::new(|_| true),
            )
            .unwrap();
        e.set_visibility(Visibility::Hidden);
        assert!(
            e.status().intervals.iter().all(|(_, ms)| *ms == 0),
            "main hidden, Island not shown → idle"
        );
        e.set_island_visible(true);
        let iv: HashMap<Topic, u32> = e.status().intervals.into_iter().collect();
        assert!(
            iv[&Topic::Cpu] > 0 && iv[&Topic::Memory] > 0,
            "Island visible → its topics sampled"
        );
        assert_eq!(
            iv[&Topic::Processes],
            0,
            "nothing beyond the Island's own topics"
        );
        // the main WebView closing does not end the Island's subscription
        e.unsubscribe_all();
        assert!(e.status().intervals.iter().any(|(_, ms)| *ms > 0));
        e.set_island_visible(false);
        assert!(
            e.status().intervals.iter().all(|(_, ms)| *ms == 0),
            "Island hidden → idle again"
        );
        assert!(e.unsubscribe(id));
        e.shutdown();
    }

    #[test]
    fn baseline_for_history_and_background_policy() {
        let mut p = prefs();
        p.history = true;
        let e = Engine::start(p.clone(), None, Audit::new(None));
        let iv: HashMap<Topic, u32> = e.status().intervals.into_iter().collect();
        assert_eq!(iv[&Topic::Cpu], BASELINE_MS);
        assert_eq!(iv[&Topic::Processes], 0, "baseline never lists processes");
        e.set_visibility(Visibility::Hidden);
        assert!(
            e.status().intervals.iter().all(|(_, ms)| *ms == 0),
            "tray + background off → idle"
        );
        p.background = true;
        e.configure(p);
        let iv: HashMap<Topic, u32> = e.status().intervals.into_iter().collect();
        assert_eq!(iv[&Topic::Cpu], BACKGROUND_MS);
        e.shutdown();
    }

    #[test]
    fn live_frames_arrive_warm_up_then_values_and_dead_sinks_are_dropped() {
        let mut p = prefs();
        p.history = false;
        p.alerts = false;
        let e = Engine::start(p, None, Audit::new(None));
        let frames = Arc::new(Mutex::new(Vec::<Frame>::new()));
        let fc = frames.clone();
        e.subscribe(
            Client::System,
            vec![Topic::Cpu, Topic::Memory],
            Rate::Live,
            Arc::new(move |f| {
                fc.lock().unwrap().push(f);
                true
            }),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(2600));
        let fs = frames.lock().unwrap().clone();
        assert!(fs.len() >= 2, "got {} frames", fs.len());
        let first = fs.iter().find_map(|f| f.cpu.clone()).unwrap();
        assert_eq!(
            first.total.status,
            MetricStatus::WarmingUp,
            "first CPU sample warms up, never 0"
        );
        assert!(
            fs.iter()
                .filter_map(|f| f.cpu.as_ref())
                .any(|c| c.total.status == MetricStatus::Available)
        );
        let mem = fs.iter().find_map(|f| f.memory.clone()).unwrap();
        assert!(mem.total.value.unwrap() > 0.0);
        assert!(
            fs.iter().all(|f| f.processes.is_none()),
            "only subscribed topics are sent"
        );
        // a sink that reports failure is removed
        let calls = Arc::new(AtomicU32::new(0));
        let cc = calls.clone();
        e.subscribe(
            Client::Home,
            vec![Topic::Cpu],
            Rate::Live,
            Arc::new(move |_| {
                cc.fetch_add(1, Ordering::SeqCst);
                false
            }),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(e.status().subscriptions, 1);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        e.shutdown();
    }

    #[test]
    fn disabled_source_is_never_collected() {
        let mut p = prefs();
        p.processes = false;
        p.history = false;
        p.alerts = false;
        let e = Engine::start(p, None, Audit::new(None));
        let got = Arc::new(Mutex::new(None));
        let g = got.clone();
        e.subscribe(
            Client::System,
            vec![Topic::Processes],
            Rate::Live,
            Arc::new(move |f| {
                if let Some(p) = f.processes {
                    *g.lock().unwrap() = Some(p);
                }
                true
            }),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let f = got
            .lock()
            .unwrap()
            .clone()
            .expect("an explicit 'disabled' frame, not silence");
        assert_eq!(
            (f.status, f.reason.as_deref()),
            (MetricStatus::Unavailable, Some("sys.reason.disabledByUser"))
        );
        assert!(f.procs.is_empty());
        let iv: HashMap<Topic, u32> = e.status().intervals.into_iter().collect();
        assert_eq!(iv[&Topic::Processes], 0);
        e.shutdown();
    }

    #[test]
    fn shutdown_is_prompt() {
        let e = Engine::start(prefs(), None, Audit::new(None));
        e.subscribe(
            Client::System,
            vec![Topic::Cpu],
            Rate::Live,
            Arc::new(|_| true),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let t = Instant::now();
        e.shutdown();
        assert!(t.elapsed() < Duration::from_millis(1600));
    }

    /// Real-hardware probe: `cargo test -p s-system probe -- --ignored --nocapture` prints one live frame of
    /// every topic (evidence for the phase report; not part of the default run).
    #[test]
    #[ignore]
    fn probe_all_topics_on_this_machine() {
        let mut p = prefs();
        p.history = false;
        let e = Engine::start(p, None, Audit::new(None));
        let last = Arc::new(Mutex::new(Frame::default()));
        let l = last.clone();
        e.subscribe(Client::System, Topic::ALL.to_vec(), Rate::Live, Arc::new(move |f| {
            let mut x = l.lock().unwrap();
            macro_rules! keep { ($($k:ident),*) => { $( if f.$k.is_some() { x.$k = f.$k.clone(); } )* } }
            keep!(cpu, memory, gpu, disk, network, processes, services, ports, docker, wsl, inventory, health);
            true
        }))
        .unwrap();
        std::thread::sleep(Duration::from_millis(9000));
        let f = last.lock().unwrap().clone();
        let mut j = serde_json::to_value(&f).unwrap();
        if let Some(ps) = j["processes"]["procs"].as_array_mut() {
            let n = ps.len();
            ps.truncate(3);
            j["processes"]["procCount"] = n.into();
        }
        if let Some(ps) = j["services"]["services"].as_array_mut() {
            let n = ps.len();
            ps.truncate(2);
            j["services"]["count"] = n.into();
        }
        if let Some(ps) = j["ports"]["ports"].as_array_mut() {
            let n = ps.len();
            ps.truncate(4);
            j["ports"]["count"] = n.into();
        }
        println!("{}", serde_json::to_string_pretty(&j).unwrap());
        println!("STATUS {}", serde_json::to_string(&e.status()).unwrap());
        e.shutdown();
    }
}
