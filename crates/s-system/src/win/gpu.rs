//! GPUs: DXGI adapter inventory (any vendor), PDH "GPU Engine" / "GPU Adapter Memory" for usage (the same
//! kernel counters Task Manager reads), and optional NVML for temperature, power and clocks.
use super::nvml::{NvReading, Nvml};
use super::pdh::Query;
use crate::calc;
use crate::model::{EngineUse, GpuFrame, GpuInfo, GpuLive};
use s_core::{Metric, MetricStatus, Quality, Source, Unit};
use std::collections::HashMap;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1,
};

pub struct Adapter {
    pub info: GpuInfo,
    sub_sys: u32,
}

pub fn adapters() -> Vec<Adapter> {
    let mut out = Vec::new();
    let Ok(f) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return out;
    };
    for i in 0..16u32 {
        let Ok(a) = (unsafe { f.EnumAdapters1(i) }) else {
            break;
        };
        let Ok(d) = (unsafe { a.GetDesc1() }) else {
            continue;
        };
        if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || d.VendorId == 0x1414 {
            continue; // Microsoft Basic Render Driver / WARP
        }
        let vendor = match d.VendorId {
            0x10DE => "NVIDIA",
            0x1002 | 0x1022 => "AMD",
            0x8086 => "Intel",
            0x5143 => "Qualcomm",
            _ => "Other",
        };
        out.push(Adapter {
            info: GpuInfo {
                id: calc::luid_key(d.AdapterLuid.HighPart, d.AdapterLuid.LowPart),
                name: super::from_wide(&d.Description),
                vendor: vendor.into(),
                vendor_id: d.VendorId,
                device_id: d.DeviceId,
                dedicated_bytes: d.DedicatedVideoMemory as f64,
                shared_bytes: d.SharedSystemMemory as f64,
                vendor_lib: false,
            },
            sub_sys: d.SubSysId,
        });
    }
    out
}

pub struct Gpu {
    adapters: Vec<Adapter>,
    q: Option<Query>,
    eng: usize,
    ded: usize,
    shr: usize,
    nvml: Option<Nvml>,
    nvml_tried: bool,
    nv_index: HashMap<String, usize>,
}

impl Default for Gpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Gpu {
    pub fn new() -> Self {
        let mut q = Query::open();
        let (mut eng, mut ded, mut shr) = (0, 0, 0);
        if let Some(q) = q.as_mut() {
            eng = q.add(r"\GPU Engine(*)\Utilization Percentage");
            ded = q.add(r"\GPU Adapter Memory(*)\Dedicated Usage");
            shr = q.add(r"\GPU Adapter Memory(*)\Shared Usage");
        }
        Self {
            adapters: adapters(),
            q,
            eng,
            ded,
            shr,
            nvml: None,
            nvml_tried: false,
            nv_index: HashMap::new(),
        }
    }

    /// Inventory with `vendor_lib` filled when NVML is allowed and matches.
    pub fn inventory(&mut self, vendor_lib: bool) -> Vec<GpuInfo> {
        if vendor_lib {
            self.ensure_nvml();
        }
        self.adapters
            .iter()
            .map(|a| GpuInfo {
                vendor_lib: vendor_lib && self.nv_index.contains_key(&a.info.id),
                ..a.info.clone()
            })
            .collect()
    }

    fn ensure_nvml(&mut self) {
        if self.nvml_tried {
            return;
        }
        self.nvml_tried = true;
        if !self.adapters.iter().any(|a| a.info.vendor_id == 0x10DE) {
            return;
        }
        if let Some(n) = Nvml::load() {
            for a in &self.adapters {
                if let Some(i) = n.find(a.info.vendor_id, a.info.device_id, a.sub_sys) {
                    self.nv_index.insert(a.info.id.clone(), i);
                }
            }
            self.nvml = Some(n);
        }
    }

    /// Unload NVML (called when no subscriber needs vendor metrics, and when the user turns the source off).
    pub fn release_vendor(&mut self) {
        self.nvml = None;
        self.nvml_tried = false;
        self.nv_index.clear();
    }

    pub fn sample(&mut self, now: f64, interval_ms: u32, vendor_lib: bool) -> GpuFrame {
        if self.adapters.is_empty() {
            return GpuFrame {
                status: MetricStatus::Unsupported,
                reason: Some("sys.reason.noGpu".into()),
                gpus: vec![],
            };
        }
        if vendor_lib {
            self.ensure_nvml();
        } else if self.nvml.is_some() {
            self.release_vendor();
        }
        let collected = self.q.as_mut().map(|q| q.collect()).unwrap_or(false);
        let warm = self.q.as_ref().map(|q| q.collected < 2).unwrap_or(true);
        let mut engines: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        let mut ded: HashMap<String, f64> = HashMap::new();
        let mut shr: HashMap<String, f64> = HashMap::new();
        let have_eng = self.q.as_ref().is_some_and(|q| q.has(self.eng));
        if let (true, Some(q)) = (collected, self.q.as_ref()) {
            if !warm {
                for (inst, v) in q.array(self.eng).unwrap_or_default() {
                    if let Some((luid, eng, kind)) = calc::parse_gpu_engine(&inst) {
                        engines
                            .entry(luid)
                            .or_default()
                            .push((format!("{eng}|{kind}"), v));
                    }
                }
            }
            for (inst, v) in q.array(self.ded).unwrap_or_default() {
                if let Some(l) = calc::parse_gpu_adapter(&inst) {
                    *ded.entry(l).or_insert(0.0) += v;
                }
            }
            for (inst, v) in q.array(self.shr).unwrap_or_default() {
                if let Some(l) = calc::parse_gpu_adapter(&inst) {
                    *shr.entry(l).or_insert(0.0) += v;
                }
            }
        }
        let gpus = self
            .adapters
            .iter()
            .map(|a| {
                let id = a.info.id.clone();
                let util = if !have_eng {
                    Metric::missing(
                        MetricStatus::Unsupported,
                        Unit::Percent,
                        Source::Pdh,
                        "sys.reason.counterMissing",
                    )
                } else if !collected {
                    Metric::missing(
                        MetricStatus::Error,
                        Unit::Percent,
                        Source::Pdh,
                        "sys.reason.osError",
                    )
                } else if warm {
                    Metric::warming(Unit::Percent, Source::Pdh)
                } else {
                    // no engine instance for an adapter = no process used it in this interval: a real 0
                    let (max, _) =
                        calc::gpu_busiest(engines.get(&id).map(Vec::as_slice).unwrap_or(&[]));
                    Metric::ok(
                        max,
                        Unit::Percent,
                        Source::Pdh,
                        Quality::Derived,
                        now,
                        interval_ms,
                    )
                };
                let kinds = if warm {
                    vec![]
                } else {
                    calc::gpu_busiest(engines.get(&id).map(Vec::as_slice).unwrap_or(&[])).1
                };
                let bytes = |m: &HashMap<String, f64>| match (collected, m.get(&id)) {
                    (true, Some(v)) => Metric::ok(
                        *v,
                        Unit::Bytes,
                        Source::Pdh,
                        Quality::Measured,
                        now,
                        interval_ms,
                    ),
                    (true, None) => Metric::missing(
                        MetricStatus::Unsupported,
                        Unit::Bytes,
                        Source::Pdh,
                        "sys.reason.counterMissing",
                    ),
                    _ => Metric::missing(
                        MetricStatus::Error,
                        Unit::Bytes,
                        Source::Pdh,
                        "sys.reason.osError",
                    ),
                };
                let total = |v: f64| {
                    if v > 0.0 {
                        Metric::ok(
                            v,
                            Unit::Bytes,
                            Source::Dxgi,
                            Quality::Measured,
                            now,
                            interval_ms,
                        )
                    } else {
                        Metric::missing(
                            MetricStatus::Unsupported,
                            Unit::Bytes,
                            Source::Dxgi,
                            "sys.reason.noDedicatedMemory",
                        )
                    }
                };
                let nv: Option<NvReading> = self
                    .nv_index
                    .get(&id)
                    .and_then(|i| self.nvml.as_ref().map(|n| n.read(*i)));
                let vendor_metric = |v: Option<f64>, unit: Unit| -> Metric {
                    match (&nv, v) {
                        (Some(_), Some(x)) => {
                            Metric::ok(x, unit, Source::Nvml, Quality::Measured, now, interval_ms)
                        }
                        (Some(_), None) => Metric::missing(
                            MetricStatus::Unsupported,
                            unit,
                            Source::Nvml,
                            "sys.reason.vendorNoValue",
                        ),
                        (None, _) if !vendor_lib && a.info.vendor_id == 0x10DE => Metric::missing(
                            MetricStatus::Unavailable,
                            unit,
                            Source::Nvml,
                            "sys.reason.disabledByUser",
                        ),
                        (None, _) if vendor_lib && a.info.vendor_id == 0x10DE => Metric::missing(
                            MetricStatus::Unavailable,
                            unit,
                            Source::Nvml,
                            "sys.reason.vendorLibMissing",
                        ),
                        (None, _) => Metric::missing(
                            MetricStatus::Unsupported,
                            unit,
                            Source::None,
                            "sys.reason.noVendorSource",
                        ),
                    }
                };
                let nvr = nv.unwrap_or_default();
                GpuLive {
                    id: id.clone(),
                    name: a.info.name.clone(),
                    util,
                    engines: kinds
                        .into_iter()
                        .map(|(kind, pct)| EngineUse { kind, pct })
                        .collect(),
                    dedicated_used: bytes(&ded),
                    dedicated_total: total(a.info.dedicated_bytes),
                    shared_used: bytes(&shr),
                    shared_total: total(a.info.shared_bytes),
                    temp: vendor_metric(nvr.temp_c, Unit::Celsius),
                    temp_slowdown: vendor_metric(nvr.slowdown_c, Unit::Celsius),
                    power_w: vendor_metric(nvr.power_w, Unit::Watts),
                    clock_core: vendor_metric(nvr.clock_core, Unit::Mhz),
                    clock_mem: vendor_metric(nvr.clock_mem, Unit::Mhz),
                }
            })
            .collect();
        GpuFrame {
            status: MetricStatus::Available,
            reason: None,
            gpus,
        }
    }
}
