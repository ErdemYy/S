//! Interval arithmetic. Durations are always the length of a UNION of intervals, so overlapping sources (two AI
//! sessions, a pause inside an observed span, a session crossing midnight) are never counted twice.

pub type Iv = (i64, i64);

/// Merge overlapping or touching intervals; empty / inverted ones are dropped.
pub fn union(mut v: Vec<Iv>) -> Vec<Iv> {
    v.retain(|(a, b)| b > a);
    v.sort_unstable();
    let mut out: Vec<Iv> = Vec::with_capacity(v.len());
    for (a, b) in v {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// Intersect each interval with [from, to).
pub fn clip(v: &[Iv], from: i64, to: i64) -> Vec<Iv> {
    v.iter()
        .filter_map(|&(a, b)| {
            let (a, b) = (a.max(from), b.min(to));
            (b > a).then_some((a, b))
        })
        .collect()
}

/// Length of the union of `v` inside [from, to).
pub fn total_in(v: &[Iv], from: i64, to: i64) -> i64 {
    union(clip(v, from, to)).iter().map(|(a, b)| b - a).sum()
}

/// Minutes of the union per hour slot starting at `from` (slot i = [from + i h, from + (i + 1) h) ∩ [from, to)).
pub fn per_hour(v: &[Iv], from: i64, to: i64) -> Vec<u32> {
    const H: i64 = 3_600_000;
    if to <= from {
        return vec![];
    }
    let u = union(clip(v, from, to));
    let slots = ((to - from) + H - 1) / H;
    (0..slots)
        .map(|i| {
            let a = from + i * H;
            let b = (a + H).min(to);
            let ms: i64 = clip(&u, a, b).iter().map(|(x, y)| y - x).sum();
            (ms / 60_000) as u32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const M: i64 = 60_000;

    #[test]
    fn overlapping_and_touching_merge() {
        assert_eq!(
            union(vec![(10, 20), (15, 30), (30, 35), (40, 50), (5, 5)]),
            vec![(10, 35), (40, 50)]
        );
        assert_eq!(
            union(vec![(9, 3)]),
            vec![],
            "inverted intervals are dropped"
        );
    }

    #[test]
    fn overlap_never_exceeds_elapsed_time() {
        // two concurrent AI sessions 10:00–11:00 and 10:30–11:30: 90 min, not 120
        let v = vec![(0, 60 * M), (30 * M, 90 * M)];
        assert_eq!(total_in(&v, 0, 24 * 60 * M), 90 * M);
        // a sum would be 120 min
        assert!(v.iter().map(|(a, b)| b - a).sum::<i64>() > total_in(&v, 0, 24 * 60 * M));
    }

    #[test]
    fn clipping_splits_at_day_boundaries() {
        // 23:30–00:45 → 30 min on day 1, 45 min on day 2
        let d = 24 * 60 * M;
        let v = vec![(d - 30 * M, d + 45 * M)];
        assert_eq!(total_in(&v, 0, d), 30 * M);
        assert_eq!(total_in(&v, d, 2 * d), 45 * M);
    }

    #[test]
    fn hour_slots_cover_23_and_25_hour_days() {
        let v = vec![(0, 90 * M)];
        assert_eq!(per_hour(&v, 0, 23 * 60 * M).len(), 23);
        assert_eq!(per_hour(&v, 0, 25 * 60 * M).len(), 25);
        assert_eq!(&per_hour(&v, 0, 25 * 60 * M)[..3], &[60, 30, 0]);
        assert!(per_hour(&v, 10, 10).is_empty());
    }
}
