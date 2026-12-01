//! Physical memory, commit and cache. Used = total − available (Task Manager "In use"); it is never computed by
//! adding process working sets. Cached = standby + modified page lists (PDH "Memory" object).
use super::cpu::perf_info;
use super::pdh::Query;
use crate::model::MemoryFrame;
use s_core::{Metric, MetricStatus, Quality, Source, Unit};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

pub struct Memory {
    q: Option<Query>,
    idx: [usize; 5],
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

impl Memory {
    pub fn new() -> Self {
        let mut q = Query::open();
        let mut idx = [0usize; 5];
        if let Some(q) = q.as_mut() {
            idx[0] = q.add(r"\Memory\Standby Cache Core Bytes");
            idx[1] = q.add(r"\Memory\Standby Cache Normal Priority Bytes");
            idx[2] = q.add(r"\Memory\Standby Cache Reserve Bytes");
            idx[3] = q.add(r"\Memory\Modified Page List Bytes");
            idx[4] = q.add(r"\Memory\Free & Zero Page List Bytes");
        }
        Self { q, idx }
    }

    pub fn sample(&mut self, now: f64, interval_ms: u32) -> MemoryFrame {
        let b = |v: f64, src| Metric::ok(v, Unit::Bytes, src, Quality::Measured, now, interval_ms);
        let err =
            |src| Metric::missing(MetricStatus::Error, Unit::Bytes, src, "sys.reason.osError");
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let gm = unsafe { GlobalMemoryStatusEx(&mut ms) }.is_ok();
        let pi = perf_info();
        let (total, available, used, used_pct) = if gm {
            let t = ms.ullTotalPhys as f64;
            let a = ms.ullAvailPhys as f64;
            (
                b(t, Source::Win32),
                b(a, Source::Win32),
                Metric::ok(
                    t - a,
                    Unit::Bytes,
                    Source::Derived,
                    Quality::Derived,
                    now,
                    interval_ms,
                ),
                Metric::ok(
                    if t > 0.0 { (t - a) / t * 100.0 } else { 0.0 },
                    Unit::Percent,
                    Source::Derived,
                    Quality::Derived,
                    now,
                    interval_ms,
                ),
            )
        } else {
            (
                err(Source::Win32),
                err(Source::Win32),
                err(Source::Derived),
                Metric::missing(
                    MetricStatus::Error,
                    Unit::Percent,
                    Source::Derived,
                    "sys.reason.osError",
                ),
            )
        };
        let page = pi.map(|p| p.PageSize as f64).unwrap_or(4096.0);
        let pages =
            |f: fn(&windows::Win32::System::ProcessStatus::PERFORMANCE_INFORMATION) -> usize| {
                match &pi {
                    Some(p) => b(f(p) as f64 * page, Source::Win32),
                    None => err(Source::Win32),
                }
            };
        let commit_used = pages(|p| p.CommitTotal);
        let commit_limit = pages(|p| p.CommitLimit);
        let kernel_paged = pages(|p| p.KernelPaged);
        let kernel_nonpaged = pages(|p| p.KernelNonpaged);

        let (mut standby, mut modified, mut free) =
            (err(Source::Pdh), err(Source::Pdh), err(Source::Pdh));
        if let Some(q) = self.q.as_mut()
            && q.collect()
        {
            let get = |k: usize| q.value(k);
            let sb: Option<f64> = [self.idx[0], self.idx[1], self.idx[2]]
                .iter()
                .map(|i| get(*i))
                .sum();
            standby = sb.map(|x| b(x, Source::Pdh)).unwrap_or_else(|| {
                Metric::missing(
                    MetricStatus::Unsupported,
                    Unit::Bytes,
                    Source::Pdh,
                    "sys.reason.counterMissing",
                )
            });
            modified = get(self.idx[3])
                .map(|x| b(x, Source::Pdh))
                .unwrap_or_else(|| {
                    Metric::missing(
                        MetricStatus::Unsupported,
                        Unit::Bytes,
                        Source::Pdh,
                        "sys.reason.counterMissing",
                    )
                });
            free = get(self.idx[4])
                .map(|x| b(x, Source::Pdh))
                .unwrap_or_else(|| {
                    Metric::missing(
                        MetricStatus::Unsupported,
                        Unit::Bytes,
                        Source::Pdh,
                        "sys.reason.counterMissing",
                    )
                });
        }
        let cached = match (standby.value, modified.value) {
            (Some(s), Some(m)) => Metric::ok(
                s + m,
                Unit::Bytes,
                Source::Derived,
                Quality::Derived,
                now,
                interval_ms,
            ),
            _ => Metric::missing(
                MetricStatus::Unsupported,
                Unit::Bytes,
                Source::Derived,
                "sys.reason.counterMissing",
            ),
        };
        MemoryFrame {
            total,
            available,
            used,
            used_pct,
            commit_used,
            commit_limit,
            cached,
            standby,
            modified,
            free,
            kernel_paged,
            kernel_nonpaged,
        }
    }
}
