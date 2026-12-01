//! Disks. Capacity (volumes, GetDiskFreeSpaceExW) and activity (PDH "PhysicalDisk") are separate metrics.
//! Physical-disk identity/health use storage IOCTLs on handles opened with **zero access rights** — S never
//! opens a disk for reading or writing, never benchmarks, never scans files. Network drives are not queried
//! (an unreachable share could block); they are listed as "network".
use super::pdh::Query;
use super::{classify, wide};
use crate::calc;
use crate::model::{DiskFrame, DiskInfo, DiskLive, Media, VolumeLive};
use s_core::{Metric, MetricStatus, Quality, Source, Unit};
use std::collections::HashMap;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW,
    GetDriveTypeW, GetLogicalDriveStringsW, GetVolumeInformationW, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::PCWSTR;

const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
const IOCTL_DISK_GET_DRIVE_GEOMETRY_EX: u32 = 0x0007_00A0;
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;
const PROP_DEVICE: u32 = 0;
const PROP_SEEK_PENALTY: u32 = 7;
const PROP_PROTOCOL_SPECIFIC: u32 = 50;
const PROP_TEMPERATURE: u32 = 52;

struct Dev(HANDLE);
impl Drop for Dev {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Open a device path with no read/write access (attribute/IOCTL queries only).
fn open_query_only(path: &str) -> Result<Dev, u32> {
    let w = wide(path);
    unsafe {
        CreateFileW(
            PCWSTR(w.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .map(Dev)
    .map_err(|e| super::win32_code(&e))
}

fn ioctl(d: &Dev, code: u32, input: &[u8], out: &mut [u8]) -> Result<usize, u32> {
    let mut n = 0u32;
    let r = unsafe {
        DeviceIoControl(
            d.0,
            code,
            (!input.is_empty()).then_some(input.as_ptr() as *const _),
            input.len() as u32,
            Some(out.as_mut_ptr() as *mut _),
            out.len() as u32,
            Some(&mut n),
            None,
        )
    };
    match r {
        Ok(()) => Ok(n as usize),
        Err(_) => Err(unsafe { GetLastError() }.0),
    }
}

fn query_prop(d: &Dev, prop: u32, out: &mut [u8]) -> Result<usize, u32> {
    let mut q = [0u8; 12];
    q[0..4].copy_from_slice(&prop.to_le_bytes());
    ioctl(d, IOCTL_STORAGE_QUERY_PROPERTY, &q, out)
}

fn u32at(b: &[u8], o: usize) -> u32 {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
        .unwrap_or(0)
}
fn cstr_at(b: &[u8], o: usize) -> Option<String> {
    if o == 0 || o >= b.len() {
        return None;
    }
    let end = b[o..]
        .iter()
        .position(|c| *c == 0)
        .map(|p| o + p)
        .unwrap_or(b.len());
    let s = String::from_utf8_lossy(&b[o..end]).trim().to_owned();
    (!s.is_empty()).then_some(s)
}

fn bus_name(b: u32) -> &'static str {
    match b {
        1 => "SCSI",
        3 => "ATA",
        7 => "USB",
        8 => "RAID",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        14 | 15 => "Virtual",
        16 => "Storage Spaces",
        17 => "NVMe",
        18 => "SCM",
        19 => "UFS",
        _ => "Other",
    }
}

pub struct PhysHealth {
    pub temp: Metric,
    pub wear: Metric,
    pub spare: Metric,
    pub critical: Option<bool>,
}

fn health(d: &Dev, nvme: bool, now: f64) -> PhysHealth {
    let miss = |code: u32, unit| {
        let (st, why) = classify(code);
        Metric::missing(st, unit, Source::Ioctl, why)
    };
    let mut buf = vec![0u8; 512];
    let temp = match query_prop(d, PROP_TEMPERATURE, &mut buf) {
        Ok(n) if n >= 40 && u16::from_le_bytes([buf[12], buf[13]]) > 0 => {
            let t = i16::from_le_bytes([buf[26], buf[27]]) as f64;
            if (-40.0..150.0).contains(&t) {
                Metric::ok(
                    t,
                    Unit::Celsius,
                    Source::Ioctl,
                    Quality::Measured,
                    now,
                    60_000,
                )
            } else {
                Metric::missing(
                    MetricStatus::Unsupported,
                    Unit::Celsius,
                    Source::Ioctl,
                    "sys.reason.unsupported",
                )
            }
        }
        Ok(_) => Metric::missing(
            MetricStatus::Unsupported,
            Unit::Celsius,
            Source::Ioctl,
            "sys.reason.unsupported",
        ),
        Err(c) => miss(c, Unit::Celsius),
    };
    if !nvme {
        let m = |u| {
            Metric::missing(
                MetricStatus::Unsupported,
                u,
                Source::Ioctl,
                "sys.reason.healthNvmeOnly",
            )
        };
        return PhysHealth {
            temp,
            wear: m(Unit::Percent),
            spare: m(Unit::Percent),
            critical: None,
        };
    }
    // NVMe SMART / Health log (log page 0x02) through StorageDeviceProtocolSpecificProperty
    let mut q = vec![0u8; 8 + 40 + 512];
    q[0..4].copy_from_slice(&PROP_PROTOCOL_SPECIFIC.to_le_bytes());
    let spec = [3u32, 2, 2, 0, 40, 512, 0, 0, 0, 0]; // NVMe, log page, id 2, sub 0, offset 40, len 512
    for (k, v) in spec.iter().enumerate() {
        q[8 + k * 4..12 + k * 4].copy_from_slice(&v.to_le_bytes());
    }
    let mut out = vec![0u8; 8 + 40 + 512];
    match ioctl(d, IOCTL_STORAGE_QUERY_PROPERTY, &q, &mut out) {
        Ok(n) if n >= 8 + 40 + 6 => {
            let off = 8 + u32at(&out, 8 + 16) as usize;
            let log = &out[off.min(out.len())..];
            if log.len() < 6 {
                let m = |u| {
                    Metric::missing(
                        MetricStatus::Unsupported,
                        u,
                        Source::Ioctl,
                        "sys.reason.unsupported",
                    )
                };
                return PhysHealth {
                    temp,
                    wear: m(Unit::Percent),
                    spare: m(Unit::Percent),
                    critical: None,
                };
            }
            PhysHealth {
                temp,
                wear: Metric::ok(
                    log[5] as f64,
                    Unit::Percent,
                    Source::Ioctl,
                    Quality::Measured,
                    now,
                    60_000,
                ),
                spare: Metric::ok(
                    log[3] as f64,
                    Unit::Percent,
                    Source::Ioctl,
                    Quality::Measured,
                    now,
                    60_000,
                ),
                critical: Some(log[0] != 0),
            }
        }
        Ok(_) => {
            let m = |u| {
                Metric::missing(
                    MetricStatus::Unsupported,
                    u,
                    Source::Ioctl,
                    "sys.reason.unsupported",
                )
            };
            PhysHealth {
                temp,
                wear: m(Unit::Percent),
                spare: m(Unit::Percent),
                critical: None,
            }
        }
        Err(c) => PhysHealth {
            temp,
            wear: miss(c, Unit::Percent),
            spare: miss(c, Unit::Percent),
            critical: None,
        },
    }
}

/// Physical disks 0..N (stops after several consecutive gaps).
pub fn physical(now: f64) -> Vec<(DiskInfo, PhysHealth)> {
    let mut out = Vec::new();
    let mut misses = 0;
    for i in 0..32u32 {
        let Ok(d) = open_query_only(&format!(r"\\.\PhysicalDrive{i}")) else {
            misses += 1;
            if misses > 4 {
                break;
            }
            continue;
        };
        misses = 0;
        let mut buf = vec![0u8; 1024];
        let (model, bus) = match query_prop(&d, PROP_DEVICE, &mut buf) {
            Ok(_) => {
                let vendor = cstr_at(&buf, u32at(&buf, 12) as usize);
                let product = cstr_at(&buf, u32at(&buf, 16) as usize);
                let model = match (vendor, product) {
                    (Some(v), Some(p)) if !p.starts_with(&v) => Some(format!("{v} {p}")),
                    (_, Some(p)) => Some(p),
                    (v, None) => v,
                };
                (model, bus_name(u32at(&buf, 28)))
            }
            Err(_) => (None, "Other"),
        };
        let mut sp = [0u8; 12];
        let media = match query_prop(&d, PROP_SEEK_PENALTY, &mut sp) {
            Ok(n) if n >= 9 => {
                if sp[8] != 0 {
                    Media::Hdd
                } else {
                    Media::Ssd
                }
            }
            _ => Media::Unknown,
        };
        let mut g = [0u8; 256];
        let size = ioctl(&d, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[], &mut g)
            .ok()
            .filter(|n| *n >= 32)
            .map(|_| i64::from_le_bytes(g[24..32].try_into().unwrap()) as f64)
            .filter(|s| *s > 0.0);
        let h = health(&d, bus == "NVMe", now);
        out.push((
            DiskInfo {
                index: i,
                model,
                bus: bus.into(),
                media,
                size_bytes: size,
                volumes: vec![],
            },
            h,
        ));
    }
    out
}

fn volume_disk(root: &str) -> Option<u32> {
    let d = open_query_only(&format!(r"\\.\{}", root.trim_end_matches('\\'))).ok()?;
    let mut out = [0u8; 64];
    ioctl(&d, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], &mut out).ok()?;
    (u32at(&out, 0) >= 1).then(|| u32at(&out, 8))
}

pub fn volumes(now: f64, interval_ms: u32) -> Vec<VolumeLive> {
    let mut buf = [0u16; 512];
    let n = unsafe { GetLogicalDriveStringsW(Some(&mut buf)) } as usize;
    let mut out = Vec::new();
    for root in String::from_utf16_lossy(&buf[..n.min(buf.len())])
        .split('\0')
        .filter(|s| !s.is_empty())
    {
        let w = wide(root);
        let kind = match unsafe { GetDriveTypeW(PCWSTR(w.as_ptr())) } {
            2 => "removable",
            3 => "fixed",
            4 => "network",
            5 => "optical",
            6 => "ram",
            _ => "unknown",
        };
        let skip =
            |why: &str| Metric::missing(MetricStatus::Unavailable, Unit::Bytes, Source::Win32, why);
        if kind == "network" || kind == "optical" {
            let why = if kind == "network" {
                "sys.reason.networkDriveNotQueried"
            } else {
                "sys.reason.deviceUnavailable"
            };
            out.push(VolumeLive {
                root: root.to_owned(),
                label: None,
                fs: None,
                kind: kind.into(),
                total: skip(why),
                free: skip(why),
                used_pct: Metric::missing(
                    MetricStatus::Unavailable,
                    Unit::Percent,
                    Source::Win32,
                    why,
                ),
                disk_index: None,
            });
            continue;
        }
        let (mut label, mut fs) = ([0u16; 64], [0u16; 32]);
        let vi = unsafe {
            GetVolumeInformationW(
                PCWSTR(w.as_ptr()),
                Some(&mut label),
                None,
                None,
                None,
                Some(&mut fs),
            )
        }
        .is_ok();
        let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
        let r = unsafe {
            GetDiskFreeSpaceExW(
                PCWSTR(w.as_ptr()),
                Some(&mut avail),
                Some(&mut total),
                Some(&mut free),
            )
        };
        let (t, f, u) = match r {
            Ok(()) if total > 0 => (
                Metric::ok(
                    total as f64,
                    Unit::Bytes,
                    Source::Win32,
                    Quality::Measured,
                    now,
                    interval_ms,
                ),
                Metric::ok(
                    free as f64,
                    Unit::Bytes,
                    Source::Win32,
                    Quality::Measured,
                    now,
                    interval_ms,
                ),
                Metric::ok(
                    (total - free) as f64 / total as f64 * 100.0,
                    Unit::Percent,
                    Source::Derived,
                    Quality::Derived,
                    now,
                    interval_ms,
                ),
            ),
            Ok(()) => (
                skip("sys.reason.deviceUnavailable"),
                skip("sys.reason.deviceUnavailable"),
                Metric::missing(
                    MetricStatus::Unavailable,
                    Unit::Percent,
                    Source::Win32,
                    "sys.reason.deviceUnavailable",
                ),
            ),
            Err(e) => {
                let (st, why) = classify(super::win32_code(&e));
                (
                    Metric::missing(st, Unit::Bytes, Source::Win32, why),
                    Metric::missing(st, Unit::Bytes, Source::Win32, why),
                    Metric::missing(st, Unit::Percent, Source::Win32, why),
                )
            }
        };
        let label = vi
            .then(|| super::from_wide(&label))
            .filter(|s| !s.is_empty());
        let fs = vi.then(|| super::from_wide(&fs)).filter(|s| !s.is_empty());
        out.push(VolumeLive {
            root: root.to_owned(),
            label,
            fs,
            kind: kind.into(),
            total: t,
            free: f,
            used_pct: u,
            disk_index: if kind == "fixed" || kind == "removable" {
                volume_disk(root)
            } else {
                None
            },
        });
    }
    out
}

pub struct Disk {
    q: Option<Query>,
    idx: [usize; 4],
    phys: Vec<(DiskInfo, PhysHealth)>,
    phys_at: f64,
    vols: Vec<VolumeLive>,
    vols_at: f64,
}

impl Default for Disk {
    fn default() -> Self {
        Self::new()
    }
}

impl Disk {
    pub fn new() -> Self {
        let mut q = Query::open();
        let mut idx = [0usize; 4];
        if let Some(q) = q.as_mut() {
            idx[0] = q.add(r"\PhysicalDisk(*)\Disk Read Bytes/sec");
            idx[1] = q.add(r"\PhysicalDisk(*)\Disk Write Bytes/sec");
            idx[2] = q.add(r"\PhysicalDisk(*)\% Idle Time");
            idx[3] = q.add(r"\PhysicalDisk(*)\Avg. Disk sec/Transfer");
        }
        Self {
            q,
            idx,
            phys: vec![],
            phys_at: f64::MIN,
            vols: vec![],
            vols_at: f64::MIN,
        }
    }

    /// Inventory of physical disks with their volume letters (refreshed at most once a minute).
    pub fn inventory(&mut self, now: f64) -> Vec<DiskInfo> {
        self.refresh(now, 1000);
        let mut disks: Vec<DiskInfo> = self.phys.iter().map(|(d, _)| d.clone()).collect();
        for v in &self.vols {
            if let Some(i) = v.disk_index
                && let Some(d) = disks.iter_mut().find(|d| d.index == i)
            {
                d.volumes.push(v.root.trim_end_matches('\\').to_owned());
            }
        }
        disks
    }

    fn refresh(&mut self, now: f64, interval_ms: u32) {
        // capacity changes slowly: volumes every 10 s, IOCTL identity/health every 60 s
        if now - self.vols_at >= 10_000.0 {
            self.vols = volumes(now, interval_ms.max(10_000));
            self.vols_at = now;
        }
        if now - self.phys_at >= 60_000.0 {
            self.phys = physical(now);
            self.phys_at = now;
        }
    }

    pub fn sample(&mut self, now: f64, interval_ms: u32) -> DiskFrame {
        self.refresh(now, interval_ms);
        let collected = self.q.as_mut().map(|q| q.collect()).unwrap_or(false);
        let warm = self.q.as_ref().map(|q| q.collected < 2).unwrap_or(true);
        let mut per: HashMap<u32, [Option<f64>; 4]> = HashMap::new();
        if collected
            && !warm
            && let Some(q) = self.q.as_ref()
        {
            for (k, &counter) in self.idx.iter().enumerate() {
                for (inst, v) in q.array(counter).unwrap_or_default() {
                    // instances: "0 C:", "1", "_Total"
                    if let Some(n) = inst
                        .split_whitespace()
                        .next()
                        .and_then(|s| s.parse::<u32>().ok())
                    {
                        per.entry(n).or_default()[k] = Some(v);
                    }
                }
            }
        }
        let activity_status = if self.q.is_none() {
            MetricStatus::Unavailable
        } else if !collected {
            MetricStatus::Error
        } else if warm {
            MetricStatus::WarmingUp
        } else {
            MetricStatus::Available
        };
        let mk = |v: Option<f64>, unit: Unit| -> Metric {
            match (activity_status, v) {
                (MetricStatus::Available, Some(x)) => {
                    Metric::ok(x, unit, Source::Pdh, Quality::Derived, now, interval_ms)
                }
                (MetricStatus::Available, None) => Metric::missing(
                    MetricStatus::Unsupported,
                    unit,
                    Source::Pdh,
                    "sys.reason.counterMissing",
                ),
                (MetricStatus::WarmingUp, _) => Metric::warming(unit, Source::Pdh),
                (st, _) => Metric::missing(st, unit, Source::Pdh, "sys.reason.pdhUnavailable"),
            }
        };
        let disks = self
            .phys
            .iter()
            .map(|(d, h)| {
                let p = per.get(&d.index).copied().unwrap_or_default();
                DiskLive {
                    index: d.index,
                    read: mk(p[0], Unit::BytesPerSec),
                    write: mk(p[1], Unit::BytesPerSec),
                    active: mk(p[2].map(calc::active_from_idle), Unit::Percent),
                    latency_ms: mk(p[3].map(|s| s * 1000.0), Unit::Milliseconds),
                    temp: h.temp.clone(),
                    wear_pct: h.wear.clone(),
                    spare_pct: h.spare.clone(),
                    critical_warning: h.critical,
                }
            })
            .collect();
        DiskFrame {
            volumes: self.vols.clone(),
            disks,
            activity_status,
        }
    }
}
