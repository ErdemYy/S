//! Pure measurement math (unit-tested without Windows).

/// Rate from two monotonically increasing counter readings.
/// Returns `None` for the first sample, a counter reset/wrap (new < old), or a non-positive interval —
/// the caller then reports WARMING_UP instead of inventing a value.
pub fn counter_rate(prev: Option<(u64, f64)>, cur: u64, now_ms: f64) -> Option<f64> {
    let (old, t0) = prev?;
    let dt = (now_ms - t0) / 1000.0;
    if dt <= 0.0 {
        return None;
    }
    let d = cur.checked_sub(old)?;
    Some(d as f64 / dt)
}

/// CPU share of one process over an interval, normalised to all logical processors (0–100).
/// `cpu_100ns` = kernel+user time in 100 ns units; `wall_100ns` = elapsed wall time in 100 ns units.
pub fn process_cpu_pct(
    prev_cpu_100ns: u64,
    cur_cpu_100ns: u64,
    wall_100ns: u64,
    logical: u32,
) -> Option<f64> {
    if wall_100ns == 0 || logical == 0 {
        return None;
    }
    let d = cur_cpu_100ns.checked_sub(prev_cpu_100ns)?;
    Some((d as f64 / (wall_100ns as f64 * logical as f64) * 100.0).clamp(0.0, 100.0))
}

/// Busiest-engine utilisation for one GPU: sum each engine's per-process shares (capped at 100), then take the
/// maximum across engines. Percentages of different engines are never added together.
pub fn gpu_busiest(engines: &[(String, f64)]) -> (f64, Vec<(String, f64)>) {
    use std::collections::BTreeMap;
    // key = engine instance ("eng_N"), value = (type, sum)
    let mut per_engine: BTreeMap<&str, (String, f64)> = BTreeMap::new();
    for (key, v) in engines {
        let (eng, kind) = key.split_once('|').unwrap_or((key.as_str(), key.as_str()));
        let e = per_engine
            .entry(eng)
            .or_insert_with(|| (kind.to_owned(), 0.0));
        e.1 += v.max(0.0);
    }
    let mut by_kind: BTreeMap<String, f64> = BTreeMap::new();
    for (_, (kind, sum)) in per_engine {
        let v = sum.min(100.0);
        let e = by_kind.entry(kind).or_insert(0.0);
        if v > *e {
            *e = v;
        }
    }
    let max = by_kind.values().copied().fold(0.0, f64::max);
    (max, by_kind.into_iter().collect())
}

/// Parse a "GPU Engine" PDH instance: `pid_123_luid_0x00000000_0x0000D1C2_phys_0_eng_3_engtype_3D`
/// → (luid "0x00000000_0x0000D1C2", engine key "phys_0_eng_3", engine type "3D").
pub fn parse_gpu_engine(inst: &str) -> Option<(String, String, String)> {
    let l = inst.find("luid_")?;
    let rest = &inst[l + 5..];
    let p = rest.find("_phys_")?;
    let luid = rest[..p].to_owned();
    let after = &rest[p + 1..];
    let t = after.find("_engtype_")?;
    let eng = after[..t].to_owned();
    let kind = after[t + 9..].to_owned();
    Some((
        luid.to_lowercase(),
        eng,
        if kind.is_empty() {
            "Other".into()
        } else {
            kind
        },
    ))
}

/// `luid_0x00000000_0x0000D1C2_phys_0` → "0x00000000_0x0000d1c2"
pub fn parse_gpu_adapter(inst: &str) -> Option<String> {
    let l = inst.find("luid_")?;
    let rest = &inst[l + 5..];
    let p = rest.find("_phys_").unwrap_or(rest.len());
    Some(rest[..p].to_lowercase())
}

pub fn luid_key(high: i32, low: u32) -> String {
    format!("0x{:08x}_0x{:08x}", high as u32, low)
}

/// "% Idle Time" → active time, clamped (PDH can overshoot on multi-queue devices).
pub fn active_from_idle(idle: f64) -> f64 {
    (100.0 - idle).clamp(0.0, 100.0)
}

/// FILETIME-style 100 ns since 1601 → unix ms.
pub fn filetime_to_unix_ms(ft: i64) -> f64 {
    if ft <= 0 {
        return 0.0;
    }
    (ft as f64 - 116_444_736_000_000_000.0) / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_rate_first_sample_reset_and_normal() {
        assert_eq!(
            counter_rate(None, 1000, 1000.0),
            None,
            "first sample warms up"
        );
        assert_eq!(counter_rate(Some((1000, 0.0)), 3000, 2000.0), Some(1000.0));
        assert_eq!(
            counter_rate(Some((5000, 0.0)), 10, 1000.0),
            None,
            "reset/wrap is not a negative rate"
        );
        assert_eq!(
            counter_rate(Some((10, 1000.0)), 20, 1000.0),
            None,
            "zero interval"
        );
        assert_eq!(
            counter_rate(Some((10, 0.0)), 10, 1000.0),
            Some(0.0),
            "a real zero stays zero"
        );
    }

    #[test]
    fn process_cpu_is_normalised_to_all_logical_cpus() {
        // 1 s wall, one core fully busy on a 16-thread CPU → 6.25 %
        assert_eq!(process_cpu_pct(0, 10_000_000, 10_000_000, 16), Some(6.25));
        assert_eq!(process_cpu_pct(0, 160_000_000, 10_000_000, 16), Some(100.0));
        assert_eq!(
            process_cpu_pct(5, 1, 10, 16),
            None,
            "time went backwards → no value"
        );
        assert_eq!(process_cpu_pct(0, 1, 0, 16), None);
    }

    #[test]
    fn gpu_engines_are_never_summed_across_types() {
        let e = vec![
            ("phys_0_eng_0|3D".to_string(), 40.0),
            ("phys_0_eng_0|3D".to_string(), 30.0), // second process on the same engine → 70
            ("phys_0_eng_1|Copy".to_string(), 90.0),
            ("phys_0_eng_2|VideoDecode".to_string(), 80.0),
        ];
        let (max, kinds) = gpu_busiest(&e);
        assert_eq!(max, 90.0, "max of engines, not 240");
        assert!(kinds.iter().any(|(k, v)| k == "3D" && *v == 70.0));
        // per-engine overshoot is capped
        let (m, _) = gpu_busiest(&[("e|3D".into(), 80.0), ("e|3D".into(), 70.0)]);
        assert_eq!(m, 100.0);
        assert_eq!(gpu_busiest(&[]).0, 0.0);
    }

    #[test]
    fn parses_pdh_gpu_instances() {
        let (l, e, k) = parse_gpu_engine(
            "pid_1234_luid_0x00000000_0x0000D1C2_phys_0_eng_3_engtype_VideoDecode",
        )
        .unwrap();
        assert_eq!(
            (l.as_str(), e.as_str(), k.as_str()),
            ("0x00000000_0x0000d1c2", "phys_0_eng_3", "VideoDecode")
        );
        assert_eq!(
            parse_gpu_adapter("luid_0x00000000_0x0000D1C2_phys_0").unwrap(),
            "0x00000000_0x0000d1c2"
        );
        assert_eq!(luid_key(0, 0xD1C2), "0x00000000_0x0000d1c2");
        assert!(parse_gpu_engine("garbage").is_none());
    }

    #[test]
    fn time_helpers() {
        assert_eq!(active_from_idle(103.0), 0.0);
        assert_eq!(active_from_idle(25.0), 75.0);
        assert_eq!(filetime_to_unix_ms(116_444_736_000_000_000), 0.0);
        assert_eq!(filetime_to_unix_ms(0), 0.0);
    }
}
