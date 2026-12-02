//! Network adapters and throughput from IP Helper interface counters (GetIfTable2). Speeds are computed from
//! byte-counter deltas; a counter that goes backwards (driver reset, adapter re-created) restarts warm-up.
//! No packet capture, no traffic content, no speed tests, nothing is sent.
use crate::calc;
use crate::model::{AdapterKind, AdapterLive, NetworkFrame};
use s_core::{Metric, MetricStatus, Quality, Source, Unit};
use std::collections::HashMap;
use std::ptr::NonNull;
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
};

const HARDWARE: u8 = 0x01;
const FILTER: u8 = 0x02;
const IF_TYPE_ETHERNET: u32 = 6;
const IF_TYPE_LOOPBACK: u32 = 24;
const IF_TYPE_WIFI: u32 = 71;

/// Owns the table `GetIfTable2` allocates and frees it exactly once (also on early return or unwind).
/// Rows are only reachable through `rows()`, whose borrow cannot outlive the table.
/// `NonNull` makes "never null" a property of the type: an `IfTable` cannot exist without a table.
struct IfTable(NonNull<MIB_IF_TABLE2>);

impl IfTable {
    /// `None` when the call fails or returns no table; the OS error code is passed back for classification.
    fn get() -> Result<Self, u32> {
        let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        // SAFETY: GetIfTable2 writes a pointer to a table it allocates (freed with FreeMibTable) on NO_ERROR.
        let r = unsafe { GetIfTable2(&mut t) };
        if r.0 != 0 {
            return Err(r.0);
        }
        NonNull::new(t).map(Self).ok_or(0)
    }

    fn rows(&self) -> &[MIB_IF_ROW2] {
        // SAFETY: self.0 is the table returned by GetIfTable2 (non-null by type) and stays valid until Drop.
        // API contract: `Table` holds `NumEntries` contiguous, OS-aligned MIB_IF_ROW2 entries
        // (MIB_IF_TABLE2 is a header followed by a variable-length array declared as `Table[ANY_SIZE]`).
        unsafe {
            let t = self.0.as_ref();
            std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize)
        }
    }
}

impl Drop for IfTable {
    fn drop(&mut self) {
        // SAFETY: allocated by GetIfTable2, freed once here.
        unsafe { FreeMibTable(self.0.as_ptr() as *const _) };
    }
}

pub struct Net {
    prev: HashMap<u64, (u64, u64, f64)>,
}

impl Default for Net {
    fn default() -> Self {
        Self::new()
    }
}

impl Net {
    pub fn new() -> Self {
        Self {
            prev: HashMap::new(),
        }
    }

    pub fn sample(&mut self, now: f64, interval_ms: u32) -> NetworkFrame {
        let table = match IfTable::get() {
            Ok(t) => t,
            Err(code) => {
                let (st, why) = super::classify(code);
                return NetworkFrame {
                    status: st,
                    reason: Some(why.into()),
                    adapters: vec![],
                };
            }
        };
        let rows = table.rows();
        let mut out = Vec::new();
        let mut seen = HashMap::new();
        for row in rows {
            let flags = row.InterfaceAndOperStatusFlags._bitfield;
            let up = row.OperStatus.0 == 1;
            let hw = flags & HARDWARE != 0;
            if row.Type == IF_TYPE_LOOPBACK || flags & FILTER != 0 || !(hw || up) {
                continue;
            }
            // virtual interfaces that never carried a byte (WAN Miniports, unused switch ports) are noise
            if !hw && row.InOctets == 0 && row.OutOctets == 0 {
                continue;
            }
            let luid = unsafe { row.InterfaceLuid.Value };
            let kind = match (row.Type, hw) {
                (IF_TYPE_WIFI, true) => AdapterKind::Wifi,
                (IF_TYPE_ETHERNET, true) => AdapterKind::Ethernet,
                (_, false) => AdapterKind::Virtual,
                _ => AdapterKind::Other,
            };
            let connected = up && row.MediaConnectState.0 == 1;
            let speed = row.ReceiveLinkSpeed.max(row.TransmitLinkSpeed);
            let link_bps = if connected && speed > 0 && speed != u64::MAX {
                Metric::ok(
                    speed as f64,
                    Unit::BitsPerSec,
                    Source::IpHelper,
                    Quality::Measured,
                    now,
                    interval_ms,
                )
            } else if !connected {
                Metric::missing(
                    MetricStatus::Unavailable,
                    Unit::BitsPerSec,
                    Source::IpHelper,
                    "sys.reason.disconnected",
                )
            } else {
                Metric::missing(
                    MetricStatus::Unsupported,
                    Unit::BitsPerSec,
                    Source::IpHelper,
                    "sys.reason.unsupported",
                )
            };
            let prev = self.prev.get(&luid).copied();
            let rate = |cur: u64, old: Option<(u64, f64)>| match calc::counter_rate(old, cur, now) {
                Some(v) => Metric::ok(
                    v,
                    Unit::BytesPerSec,
                    Source::IpHelper,
                    Quality::Derived,
                    now,
                    interval_ms,
                ),
                None => Metric::warming(Unit::BytesPerSec, Source::IpHelper),
            };
            let rx = rate(row.InOctets, prev.map(|p| (p.0, p.2)));
            let tx = rate(row.OutOctets, prev.map(|p| (p.1, p.2)));
            seen.insert(luid, (row.InOctets, row.OutOctets, now));
            let total = |v: u64| {
                Metric::ok(
                    v as f64,
                    Unit::Bytes,
                    Source::IpHelper,
                    Quality::Measured,
                    now,
                    interval_ms,
                )
            };
            out.push(AdapterLive {
                id: format!("{luid:016x}"),
                name: super::from_wide(&row.Alias),
                description: super::from_wide(&row.Description),
                kind,
                connected,
                link_bps,
                rx,
                tx,
                rx_total: total(row.InOctets),
                tx_total: total(row.OutOctets),
            });
        }
        drop(table);
        // adapters that disappeared lose their baseline (a re-created adapter warms up again)
        self.prev = seen;
        out.sort_by_key(|a| {
            (
                matches!(a.kind, AdapterKind::Virtual),
                !a.connected,
                a.name.to_lowercase(),
            )
        });
        NetworkFrame {
            status: MetricStatus::Available,
            reason: None,
            adapters: out,
        }
    }
}
