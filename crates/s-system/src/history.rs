//! Metric history. Memory: last 15 min of raw samples + last 24 h of 1-minute buckets (always, gone at exit).
//! Disk (only when the user keeps history on): closed 5-minute buckets, written in one small transaction at
//! most every 5 minutes, pruned to the configured retention and a hard row cap. Never raw per-second rows,
//! never personal data — only the numeric series listed in `METRICS`.
use crate::model::{HistoryPoint, HistoryRange, HistorySeries, HistoryStats};
use s_persistence::{Db, HistoryRow};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

pub const DB_RES_S: i64 = 300;
const SEC_CAP: usize = 900;
const MIN_CAP: usize = 1440;
const FLUSH_EVERY_MS: f64 = 300_000.0;
/// bounded number of series (cpu, mem, disk r/w, net rx/tx + up to 4 GPUs × 2)
pub const MAX_SERIES: usize = 16;
/// on-disk bytes per row incl. index overhead (measured order of magnitude for WITHOUT ROWID rows)
pub const BYTES_PER_ROW: f64 = 64.0;

#[derive(Debug, Clone, Copy)]
struct Acc {
    bucket: i64,
    sum: f64,
    min: f64,
    max: f64,
    n: i64,
}
impl Acc {
    fn new(bucket: i64, v: f64) -> Self {
        Self {
            bucket,
            sum: v,
            min: v,
            max: v,
            n: 1,
        }
    }
    fn add(&mut self, v: f64) {
        self.sum += v;
        self.min = self.min.min(v);
        self.max = self.max.max(v);
        self.n += 1;
    }
    fn point(&self, res_s: i64) -> HistoryPoint {
        let _ = res_s;
        HistoryPoint {
            t: self.bucket as f64 * 1000.0,
            avg: self.sum / self.n as f64,
            min: self.min,
            max: self.max,
        }
    }
}

#[derive(Default)]
struct Series {
    sec: VecDeque<(f64, f64)>,
    minute: Option<Acc>,
    minutes: VecDeque<Acc>,
    five: Option<Acc>,
}

pub struct History {
    series: BTreeMap<String, Series>,
    pending: Vec<HistoryRow>,
    db: Option<Arc<Db>>,
    pub enabled: bool,
    pub days: u32,
    last_flush: f64,
    last_prune: f64,
}

impl History {
    pub fn new(db: Option<Arc<Db>>, enabled: bool, days: u32) -> Self {
        Self {
            series: BTreeMap::new(),
            pending: vec![],
            db,
            enabled,
            days,
            last_flush: 0.0,
            last_prune: f64::MIN,
        }
    }

    pub fn configure(&mut self, enabled: bool, days: u32) {
        if self.enabled && !enabled {
            self.pending.clear(); // turning history off stops writes immediately
        }
        self.enabled = enabled;
        self.days = days.clamp(1, 30);
    }

    pub fn record(&mut self, metric: &str, v: f64, now_ms: f64) {
        if !v.is_finite() || (!self.series.contains_key(metric) && self.series.len() >= MAX_SERIES)
        {
            return;
        }
        let s = self.series.entry(metric.to_owned()).or_default();
        s.sec.push_back((now_ms, v));
        while s.sec.len() > SEC_CAP || s.sec.front().is_some_and(|(t, _)| now_ms - t > 900_000.0) {
            s.sec.pop_front();
        }
        let secs = (now_ms / 1000.0) as i64;
        let mb = secs - secs.rem_euclid(60);
        match &mut s.minute {
            Some(a) if a.bucket == mb => a.add(v),
            slot => {
                if let Some(done) = slot.take() {
                    s.minutes.push_back(done);
                    while s.minutes.len() > MIN_CAP {
                        s.minutes.pop_front();
                    }
                }
                *slot = Some(Acc::new(mb, v));
            }
        }
        let fb = secs - secs.rem_euclid(DB_RES_S);
        match &mut s.five {
            Some(a) if a.bucket == fb => a.add(v),
            slot => {
                if let Some(done) = slot.take()
                    && self.enabled
                {
                    self.pending.push(HistoryRow {
                        metric: metric.to_owned(),
                        res_s: DB_RES_S,
                        bucket: done.bucket,
                        avg: done.sum / done.n as f64,
                        min: done.min,
                        max: done.max,
                        n: done.n,
                    });
                }
                *slot = Some(Acc::new(fb, v));
            }
        }
    }

    /// Called on every sampler pass: flush closed buckets every 5 min, prune hourly.
    pub fn tick(&mut self, now_ms: f64) {
        if now_ms - self.last_flush >= FLUSH_EVERY_MS {
            self.flush(false);
            self.last_flush = now_ms;
        }
        if now_ms - self.last_prune >= 3_600_000.0 {
            self.prune(now_ms);
            self.last_prune = now_ms;
        }
    }

    /// Write pending buckets (and, at shutdown, the open 5-minute buckets — merged on the next write).
    pub fn flush(&mut self, include_open: bool) {
        if !self.enabled {
            self.pending.clear();
            return;
        }
        if include_open {
            for (m, s) in &self.series {
                if let Some(a) = s.five {
                    self.pending.push(HistoryRow {
                        metric: m.clone(),
                        res_s: DB_RES_S,
                        bucket: a.bucket,
                        avg: a.sum / a.n as f64,
                        min: a.min,
                        max: a.max,
                        n: a.n,
                    });
                }
            }
            for s in self.series.values_mut() {
                s.five = None;
            }
        }
        if let Some(db) = &self.db
            && !self.pending.is_empty()
            && db.history_put(&self.pending).is_ok()
        {
            self.pending.clear();
        }
        self.pending.truncate(10_000);
    }

    pub fn max_rows(&self) -> u32 {
        self.days * (86_400 / DB_RES_S as u32) * MAX_SERIES as u32
    }

    pub fn prune(&mut self, now_ms: f64) {
        if let Some(db) = &self.db {
            let before = (now_ms / 1000.0) as i64 - self.days as i64 * 86_400;
            let _ = db.history_prune(before, self.max_rows());
        }
    }

    pub fn clear(&mut self) -> usize {
        self.pending.clear();
        for s in self.series.values_mut() {
            *s = Series::default();
        }
        self.db
            .as_ref()
            .and_then(|d| d.history_clear().ok())
            .unwrap_or(0)
    }

    pub fn stats(&self) -> HistoryStats {
        let (rows, oldest) = self
            .db
            .as_ref()
            .and_then(|d| d.history_stats().ok())
            .unwrap_or((0, None));
        HistoryStats {
            enabled: self.enabled,
            days: self.days,
            rows: rows as f64,
            oldest: oldest.map(|b| b as f64 * 1000.0),
            est_max_bytes: self.days as f64 * (86_400.0 / DB_RES_S as f64) * 8.0 * BYTES_PER_ROW,
        }
    }

    pub fn query(&self, metric: &str, range: HistoryRange, now_ms: f64) -> HistorySeries {
        let s = self.series.get(metric);
        match range {
            HistoryRange::Min15 => {
                // 5-second buckets from raw samples
                let mut pts: Vec<HistoryPoint> = Vec::new();
                let mut cur: Option<Acc> = None;
                for (t, v) in s
                    .map(|s| s.sec.iter().copied().collect::<Vec<_>>())
                    .unwrap_or_default()
                {
                    let b = (t / 1000.0) as i64;
                    let b = b - b.rem_euclid(5);
                    match &mut cur {
                        Some(a) if a.bucket == b => a.add(v),
                        slot => {
                            if let Some(a) = slot.take() {
                                pts.push(a.point(5));
                            }
                            *slot = Some(Acc::new(b, v));
                        }
                    }
                }
                if let Some(a) = cur {
                    pts.push(a.point(5));
                }
                HistorySeries {
                    metric: metric.into(),
                    res_s: 5,
                    origin: "memory".into(),
                    points: pts,
                }
            }
            HistoryRange::Hour24 => {
                let mut pts: Vec<HistoryPoint> = s
                    .map(|s| s.minutes.iter().map(|a| a.point(60)).collect())
                    .unwrap_or_default();
                if let Some(a) = s.and_then(|s| s.minute) {
                    pts.push(a.point(60));
                }
                pts.retain(|p| now_ms - p.t <= 86_400_000.0);
                HistorySeries {
                    metric: metric.into(),
                    res_s: 60,
                    origin: "memory".into(),
                    points: pts,
                }
            }
            HistoryRange::Day7 | HistoryRange::Day30 => {
                let days = if range == HistoryRange::Day7 { 7 } else { 30 };
                let from = (now_ms / 1000.0) as i64 - days * 86_400;
                let mut pts: Vec<HistoryPoint> = self
                    .db
                    .as_ref()
                    .filter(|_| self.enabled)
                    .and_then(|d| d.history_get(metric, DB_RES_S, from, 10_000).ok())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|r| HistoryPoint {
                        t: r.bucket as f64 * 1000.0,
                        avg: r.avg,
                        min: r.min,
                        max: r.max,
                    })
                    .collect();
                for r in self.pending.iter().filter(|r| r.metric == metric) {
                    pts.push(HistoryPoint {
                        t: r.bucket as f64 * 1000.0,
                        avg: r.avg,
                        min: r.min,
                        max: r.max,
                    });
                }
                if self.enabled
                    && let Some(a) = s.and_then(|s| s.five)
                {
                    pts.push(a.point(DB_RES_S));
                }
                pts.sort_by(|a, b| a.t.total_cmp(&b.t));
                pts.dedup_by(|a, b| a.t == b.t);
                HistorySeries {
                    metric: metric.into(),
                    res_s: DB_RES_S as u32,
                    origin: "database".into(),
                    points: pts,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_flush_only_closed_five_minute_rows() {
        let db = Arc::new(Db::open_in_memory("t").unwrap());
        let mut h = History::new(Some(db.clone()), true, 7);
        let t0 = 1_700_000_100_000.0; // inside a 5-min bucket
        for i in 0..600 {
            h.record("cpu", (i % 10) as f64, t0 + i as f64 * 1000.0); // 10 minutes of 1 s samples
        }
        h.flush(false);
        let rows = db.history_get("cpu", DB_RES_S, 0, 100).unwrap();
        assert!(
            (1..=2).contains(&rows.len()),
            "only closed buckets, not 600 raw rows"
        );
        assert!(rows.iter().all(|r| r.n > 1));
        // 15-min view is downsampled to 5 s points
        let q = h.query("cpu", HistoryRange::Min15, t0 + 600_000.0);
        assert!(q.points.len() >= 120 && q.points.len() <= 181);
        // 24 h view has minute points
        assert!(
            h.query("cpu", HistoryRange::Hour24, t0 + 600_000.0)
                .points
                .len()
                >= 10
        );
    }

    #[test]
    fn disabled_history_never_writes_and_clear_wipes() {
        let db = Arc::new(Db::open_in_memory("t").unwrap());
        let mut h = History::new(Some(db.clone()), false, 7);
        for i in 0..900 {
            h.record("mem", 50.0, 1_700_000_000_000.0 + i as f64 * 1000.0);
        }
        h.flush(true);
        assert_eq!(db.history_stats().unwrap().0, 0);
        h.configure(true, 1);
        for i in 0..900 {
            h.record("mem", 50.0, 1_700_001_000_000.0 + i as f64 * 1000.0);
        }
        h.flush(true);
        assert!(db.history_stats().unwrap().0 > 0);
        assert!(h.clear() > 0);
        assert_eq!(db.history_stats().unwrap().0, 0);
        assert!(
            h.query("mem", HistoryRange::Min15, 1_700_002_000_000.0)
                .points
                .is_empty()
        );
    }

    #[test]
    fn series_count_is_bounded() {
        let mut h = History::new(None, false, 7);
        for i in 0..40 {
            h.record(&format!("m{i}"), 1.0, 1000.0);
        }
        assert_eq!(h.series.len(), MAX_SERIES);
    }
}
