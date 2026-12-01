//! Deterministic, explainable health rules (no LLM, no vendor-invented limits).
//! Every alert needs the condition to hold for a duration, clears with hysteresis, and cannot re-fire within
//! a cooldown — one spike never produces an alert. GPU temperature alerts exist only when the driver reports
//! both the temperature and its own slowdown threshold.
use crate::model::{Alert, Insight, PortRow, ProcRow, VolumeLive};
use std::collections::BTreeMap;

pub const COOLDOWN_MS: f64 = 600_000.0;

#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub trigger: f64,
    pub clear: f64,
    pub hold_ms: f64,
    pub clear_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Fired,
    Cleared,
}

#[derive(Debug, Clone, Default)]
pub struct Tracker {
    pub active: bool,
    over_since: Option<f64>,
    under_since: Option<f64>,
    pub since: f64,
    pub last_clear: Option<f64>,
    pub value: Option<f64>,
}

impl Tracker {
    /// Missing data (None) never fires and never clears an alert.
    pub fn step(&mut self, v: Option<f64>, now: f64, r: &Rule, cooldown_ms: f64) -> Option<Edge> {
        let Some(v) = v else {
            self.over_since = None;
            self.under_since = None;
            return None;
        };
        self.value = Some(v);
        if !self.active {
            if v >= r.trigger {
                let s = *self.over_since.get_or_insert(now);
                let cooled = self.last_clear.is_none_or(|c| now - c >= cooldown_ms);
                if now - s >= r.hold_ms && cooled {
                    self.active = true;
                    self.since = now;
                    self.over_since = None;
                    return Some(Edge::Fired);
                }
            } else {
                self.over_since = None;
            }
        } else if v < r.clear {
            let s = *self.under_since.get_or_insert(now);
            if now - s >= r.clear_ms {
                self.active = false;
                self.last_clear = Some(now);
                self.under_since = None;
                return Some(Edge::Cleared);
            }
        } else {
            self.under_since = None;
        }
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct Inputs {
    pub cpu: Option<f64>,
    pub mem_pct: Option<f64>,
    /// (root, used %) of fixed volumes
    pub volumes: Vec<(String, Option<f64>)>,
    /// (gpu id, name, temp, slowdown threshold)
    pub gpus: Vec<(String, String, Option<f64>, Option<f64>)>,
    /// (topic, failing now)
    pub sources: Vec<(String, bool)>,
}

#[derive(Debug, Clone)]
pub struct Thresholds {
    pub cpu_pct: f64,
    pub ram_pct: f64,
    pub disk_pct: f64,
}

struct Slot {
    rule: &'static str,
    subject: Option<String>,
    severity: &'static str,
    threshold: Option<f64>,
    t: Tracker,
}

#[derive(Default)]
pub struct Health {
    slots: BTreeMap<String, Slot>,
    cleared: Vec<Alert>,
}

impl Health {
    #[allow(clippy::too_many_arguments)]
    fn eval(
        &mut self,
        id: String,
        rule: &'static str,
        subject: Option<String>,
        severity: &'static str,
        v: Option<f64>,
        r: Rule,
        now: f64,
    ) -> bool {
        let slot = self.slots.entry(id.clone()).or_insert_with(|| Slot {
            rule,
            subject: subject.clone(),
            severity,
            threshold: Some(r.trigger),
            t: Tracker::default(),
        });
        slot.threshold = Some(r.trigger);
        match slot.t.step(v, now, &r, COOLDOWN_MS) {
            Some(Edge::Fired) => true,
            Some(Edge::Cleared) => {
                self.cleared.insert(0, alert(&id, slot, now));
                self.cleared.truncate(20);
                true
            }
            None => false,
        }
    }

    /// Returns true when the active/cleared set changed.
    pub fn evaluate(&mut self, i: &Inputs, th: &Thresholds, now: f64) -> bool {
        let mut changed = false;
        changed |= self.eval(
            "cpu.high".into(),
            "cpu.high",
            None,
            "warning",
            i.cpu,
            Rule {
                trigger: th.cpu_pct,
                clear: th.cpu_pct - 15.0,
                hold_ms: 60_000.0,
                clear_ms: 30_000.0,
            },
            now,
        );
        changed |= self.eval(
            "mem.high".into(),
            "mem.high",
            None,
            "warning",
            i.mem_pct,
            Rule {
                trigger: th.ram_pct,
                clear: th.ram_pct - 5.0,
                hold_ms: 30_000.0,
                clear_ms: 30_000.0,
            },
            now,
        );
        for (root, used) in &i.volumes {
            changed |= self.eval(
                format!("disk.low:{root}"),
                "disk.low",
                Some(root.clone()),
                "warning",
                *used,
                Rule {
                    trigger: th.disk_pct,
                    clear: th.disk_pct - 2.0,
                    hold_ms: 10_000.0,
                    clear_ms: 60_000.0,
                },
                now,
            );
        }
        for (id, name, temp, slow) in &i.gpus {
            if let (Some(t), Some(s)) = (temp, slow) {
                changed |= self.eval(
                    format!("gpu.temp:{id}"),
                    "gpu.temp",
                    Some(name.clone()),
                    "warning",
                    Some(*t),
                    Rule {
                        trigger: s - 5.0,
                        clear: s - 10.0,
                        hold_ms: 30_000.0,
                        clear_ms: 60_000.0,
                    },
                    now,
                );
            }
        }
        for (topic, failing) in &i.sources {
            changed |= self.eval(
                format!("source.down:{topic}"),
                "source.down",
                Some(topic.clone()),
                "info",
                Some(if *failing { 1.0 } else { 0.0 }),
                Rule {
                    trigger: 1.0,
                    clear: 0.5,
                    hold_ms: 30_000.0,
                    clear_ms: 10_000.0,
                },
                now,
            );
        }
        changed
    }

    pub fn alerts(&self) -> Vec<Alert> {
        let mut out: Vec<Alert> = self
            .slots
            .iter()
            .filter(|(_, s)| s.t.active)
            .map(|(id, s)| alert(id, s, 0.0))
            .collect();
        out.extend(self.cleared.iter().cloned());
        out
    }
}

fn alert(id: &str, s: &Slot, cleared: f64) -> Alert {
    Alert {
        id: id.to_owned(),
        rule: s.rule.into(),
        subject: s.subject.clone(),
        severity: s.severity.into(),
        active: cleared == 0.0,
        since: s.t.since,
        cleared: (cleared > 0.0).then_some(cleared),
        value: s.t.value,
        threshold: s.threshold,
    }
}

/// Rule-based resource analysis. Facts only: high usage does not mean an app is unnecessary.
pub fn insights(
    procs: Option<&[ProcRow]>,
    sustained: &[(String, f64)],
    volumes: &[VolumeLive],
    running_containers: Option<usize>,
    ports: Option<&[PortRow]>,
    user_pids: &[u32],
) -> Vec<Insight> {
    let mut out = Vec::new();
    if let Some(ps) = procs {
        let mut by_group: BTreeMap<&str, f64> = BTreeMap::new();
        for p in ps {
            *by_group.entry(p.group.as_str()).or_insert(0.0) += p.private_ws;
        }
        let mut v: Vec<(&str, f64)> = by_group.into_iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (g, b) in v.into_iter().take(3) {
            out.push(Insight {
                kind: "topMemory".into(),
                subject: g.to_owned(),
                value: Some(b),
                detail: None,
            });
        }
    }
    for (name, avg) in sustained.iter().take(3) {
        out.push(Insight {
            kind: "sustainedCpu".into(),
            subject: name.clone(),
            value: Some(*avg),
            detail: None,
        });
    }
    for vol in volumes.iter().filter(|v| v.kind == "fixed") {
        if let Some(u) = vol.used_pct.value
            && u >= 85.0
        {
            out.push(Insight {
                kind: "lowDisk".into(),
                subject: vol.root.clone(),
                value: Some(u),
                detail: vol.free.value.map(|f| f.to_string()),
            });
        }
    }
    if let Some(n) = running_containers
        && n > 0
    {
        out.push(Insight {
            kind: "dockerRunning".into(),
            subject: "docker".into(),
            value: Some(n as f64),
            detail: None,
        });
    }
    if let Some(ps) = ports {
        let mut dev: Vec<String> = ps
            .iter()
            // listening TCP ≥ 1024 owned by a process in the user's session (not Windows services)
            .filter(|p| {
                p.proto == "tcp"
                    && p.port >= 1024
                    && p.bind != "specific"
                    && p.process.is_some()
                    && user_pids.contains(&p.pid)
            })
            .map(|p| format!("{} · {}", p.port, p.process.clone().unwrap_or_default()))
            .collect();
        dev.dedup();
        if !dev.is_empty() {
            out.push(Insight {
                kind: "devPorts".into(),
                subject: "ports".into(),
                value: Some(dev.len() as f64),
                detail: Some(dev.into_iter().take(8).collect::<Vec<_>>().join(", ")),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rule = Rule {
        trigger: 90.0,
        clear: 75.0,
        hold_ms: 60_000.0,
        clear_ms: 30_000.0,
    };

    #[test]
    fn single_spike_never_fires() {
        let mut t = Tracker::default();
        assert_eq!(t.step(Some(99.0), 0.0, &R, COOLDOWN_MS), None);
        assert_eq!(t.step(Some(10.0), 1000.0, &R, COOLDOWN_MS), None);
        assert_eq!(t.step(Some(99.0), 2000.0, &R, COOLDOWN_MS), None);
        assert!(!t.active);
    }

    #[test]
    fn sustained_fires_hysteresis_clears_and_cooldown_blocks() {
        let mut t = Tracker::default();
        let mut fired = None;
        for s in 0..=61 {
            if let Some(e) = t.step(Some(95.0), s as f64 * 1000.0, &R, COOLDOWN_MS) {
                fired = Some((s, e));
            }
        }
        assert_eq!(fired, Some((60, Edge::Fired)));
        // 80 is below trigger but above clear → stays active (hysteresis)
        for s in 62..200 {
            assert_eq!(t.step(Some(80.0), s as f64 * 1000.0, &R, COOLDOWN_MS), None);
        }
        assert!(t.active);
        let mut cleared = None;
        for s in 200..240 {
            if let Some(e) = t.step(Some(50.0), s as f64 * 1000.0, &R, COOLDOWN_MS) {
                cleared = Some(e);
            }
        }
        assert_eq!(cleared, Some(Edge::Cleared));
        // condition returns within the cooldown → no repeat alert
        for s in 240..400 {
            assert_eq!(t.step(Some(99.0), s as f64 * 1000.0, &R, COOLDOWN_MS), None);
        }
        assert!(!t.active);
    }

    #[test]
    fn missing_values_do_not_fire_or_clear() {
        let mut h = Health::default();
        let th = Thresholds {
            cpu_pct: 90.0,
            ram_pct: 90.0,
            disk_pct: 90.0,
        };
        let i = Inputs {
            gpus: vec![("g".into(), "GPU".into(), Some(99.0), None)],
            ..Default::default()
        };
        for s in 0..200 {
            h.evaluate(&i, &th, s as f64 * 1000.0);
        }
        assert!(
            h.alerts().is_empty(),
            "no threshold from the driver → no GPU temperature alert"
        );
        let i = Inputs {
            volumes: vec![("C:\\".into(), Some(95.0))],
            ..Default::default()
        };
        for s in 0..20 {
            h.evaluate(&i, &th, s as f64 * 1000.0);
        }
        let a = h.alerts();
        assert_eq!(a.len(), 1);
        assert_eq!(
            (a[0].rule.as_str(), a[0].subject.as_deref()),
            ("disk.low", Some("C:\\"))
        );
    }
}
