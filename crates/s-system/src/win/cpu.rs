//! CPU: inventory (registry + GetLogicalProcessorInformationEx) and live usage (PDH "Processor Information").
use super::pdh::Query;
use crate::model::{CpuFrame, CpuInfo};
use s_core::{Metric, MetricStatus, Quality, Source, Unit};
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GetTickCount64, LOGICAL_PROCESSOR_RELATIONSHIP,
    RelationProcessorCore, RelationProcessorPackage, SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows::Win32::System::Threading::GetActiveProcessorCount;

pub fn logical_count() -> u32 {
    // ALL_PROCESSOR_GROUPS = 0xffff
    let n = unsafe { GetActiveProcessorCount(0xffff) };
    if n == 0 {
        std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1)
    } else {
        n
    }
}

fn relation_count(rel: LOGICAL_PROCESSOR_RELATIONSHIP) -> Option<u32> {
    let mut len = 0u32;
    let _ = unsafe { GetLogicalProcessorInformationEx(rel, None, &mut len) };
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    let p = buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX;
    unsafe { GetLogicalProcessorInformationEx(rel, Some(p), &mut len) }.ok()?;
    let base = buf.as_ptr() as *const u8;
    let (mut off, mut n) = (0usize, 0u32);
    while off + 8 <= len as usize {
        let e = unsafe { &*(base.add(off) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX) };
        if e.Size == 0 {
            break;
        }
        if e.Relationship == rel {
            n += 1;
        }
        off += e.Size as usize;
    }
    Some(n)
}

pub fn inventory() -> CpuInfo {
    let key = windows_registry::LOCAL_MACHINE
        .open(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .ok();
    let model = key
        .as_ref()
        .and_then(|k| k.get_string("ProcessorNameString").ok())
        .map(|s| s.trim().to_owned());
    let vendor = key
        .as_ref()
        .and_then(|k| k.get_string("VendorIdentifier").ok())
        .map(|s| match s.trim() {
            "AuthenticAMD" => "AMD".to_owned(),
            "GenuineIntel" => "Intel".to_owned(),
            o => o.to_owned(),
        });
    let base_mhz = key
        .as_ref()
        .and_then(|k| k.get_u32("~MHz").ok())
        .map(f64::from);
    CpuInfo {
        model,
        vendor,
        physical_cores: relation_count(RelationProcessorCore),
        logical: logical_count(),
        packages: relation_count(RelationProcessorPackage),
        base_mhz,
    }
}

pub struct Cpu {
    q: Option<Query>,
    util_total: usize,
    util_all: usize,
    time_total: usize,
    perf: usize,
    freq: usize,
    logical: u32,
}

/// (processes, threads, handles) and memory numbers come from the same cheap call.
pub fn perf_info() -> Option<PERFORMANCE_INFORMATION> {
    let mut pi = PERFORMANCE_INFORMATION {
        cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32,
        ..Default::default()
    };
    unsafe { GetPerformanceInfo(&mut pi, pi.cb) }.ok()?;
    Some(pi)
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    pub fn new() -> Self {
        let mut q = Query::open();
        let mut idx = [0usize; 5];
        if let Some(q) = q.as_mut() {
            idx[0] = q.add(r"\Processor Information(_Total)\% Processor Utility");
            idx[1] = q.add(r"\Processor Information(*)\% Processor Utility");
            idx[2] = q.add(r"\Processor Information(_Total)\% Processor Time");
            idx[3] = q.add(r"\Processor Information(_Total)\% Processor Performance");
            idx[4] = q.add(r"\Processor Information(_Total)\Processor Frequency");
        }
        Self {
            q,
            util_total: idx[0],
            util_all: idx[1],
            time_total: idx[2],
            perf: idx[3],
            freq: idx[4],
            logical: logical_count(),
        }
    }

    pub fn sample(&mut self, now: f64, interval_ms: u32) -> CpuFrame {
        let up = unsafe { GetTickCount64() } as f64 / 1000.0;
        let uptime_s = Metric::ok(
            up,
            Unit::Seconds,
            Source::Win32,
            Quality::Measured,
            now,
            interval_ms,
        );
        let temp = Metric::missing(
            MetricStatus::Unsupported,
            Unit::Celsius,
            Source::None,
            "sys.reason.cpuTempNoSafeSource",
        );
        let pi = perf_info();
        let cnt = |v: Option<u32>| match v {
            Some(v) => Metric::ok(
                v as f64,
                Unit::Count,
                Source::Win32,
                Quality::Measured,
                now,
                interval_ms,
            ),
            None => Metric::missing(
                MetricStatus::Error,
                Unit::Count,
                Source::Win32,
                "sys.reason.osError",
            ),
        };
        let (processes, threads, handles) = (
            cnt(pi.map(|p| p.ProcessCount)),
            cnt(pi.map(|p| p.ThreadCount)),
            cnt(pi.map(|p| p.HandleCount)),
        );

        let Some(q) = self.q.as_mut() else {
            let m = |u| {
                Metric::missing(
                    MetricStatus::Unavailable,
                    u,
                    Source::Pdh,
                    "sys.reason.pdhUnavailable",
                )
            };
            return CpuFrame {
                total: m(Unit::Percent),
                total_time: m(Unit::Percent),
                per_core: vec![],
                per_core_status: MetricStatus::Unavailable,
                freq_mhz: m(Unit::Mhz),
                uptime_s,
                temp,
                processes,
                threads,
                handles,
            };
        };
        let ok = q.collect();
        let warm = q.collected < 2;
        let pct = |v: Option<f64>, has: bool| -> Metric {
            if !has {
                Metric::missing(
                    MetricStatus::Unsupported,
                    Unit::Percent,
                    Source::Pdh,
                    "sys.reason.counterMissing",
                )
            } else if !ok {
                Metric::missing(
                    MetricStatus::Error,
                    Unit::Percent,
                    Source::Pdh,
                    "sys.reason.osError",
                )
            } else if warm {
                Metric::warming(Unit::Percent, Source::Pdh)
            } else {
                match v {
                    Some(v) => Metric::ok(
                        v.clamp(0.0, 100.0),
                        Unit::Percent,
                        Source::Pdh,
                        Quality::Derived,
                        now,
                        interval_ms,
                    ),
                    None => Metric::missing(
                        MetricStatus::Error,
                        Unit::Percent,
                        Source::Pdh,
                        "sys.reason.osError",
                    ),
                }
            }
        };
        let total = pct(q.value(self.util_total), q.has(self.util_total));
        let total_time = pct(q.value(self.time_total), q.has(self.time_total));
        // per logical processor: instances "g,n" (skip "_Total" and "g,_Total")
        let mut per_core = vec![None; self.logical as usize];
        let per_core_status = if warm || !ok {
            MetricStatus::WarmingUp
        } else if let Some(arr) = q.array(self.util_all) {
            let mut items: Vec<(u32, u32, f64)> = arr
                .into_iter()
                .filter_map(|(n, v)| {
                    let (g, c) = n.split_once(',')?;
                    Some((g.parse().ok()?, c.parse().ok()?, v))
                })
                .collect();
            items.sort_by_key(|(g, c, _)| (*g, *c));
            for (slot, (_, _, v)) in per_core.iter_mut().zip(items) {
                *slot = Some(v.clamp(0.0, 100.0));
            }
            MetricStatus::Available
        } else {
            MetricStatus::Unsupported
        };
        let freq_mhz = match (q.value(self.perf), q.value(self.freq)) {
            (Some(p), Some(f)) if !warm && f > 0.0 => Metric::ok(
                f * p / 100.0,
                Unit::Mhz,
                Source::Pdh,
                Quality::Derived,
                now,
                interval_ms,
            ),
            _ if warm => Metric::warming(Unit::Mhz, Source::Pdh),
            _ => Metric::missing(
                MetricStatus::Unsupported,
                Unit::Mhz,
                Source::Pdh,
                "sys.reason.counterMissing",
            ),
        };
        CpuFrame {
            total,
            total_time,
            per_core,
            per_core_status,
            freq_mhz,
            uptime_s,
            temp,
            processes,
            threads,
            handles,
        }
    }
}
