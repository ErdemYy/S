//! Pure geometry (no OS calls; unit-tested on every platform).
//! - All screen rectangles are **physical pixels** in virtual-desktop coordinates (S is per-monitor DPI aware v2,
//!   so Win32 reports and accepts physical pixels). Coordinates may be negative (monitors left of / above primary).
//! - Layouts are stored **normalised** to a monitor's work area (0..1), so a layout saved on one resolution / DPI
//!   maps onto another without overflowing. Logical (DIP) values exist only for display.
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> i64 {
        self.x as i64 + self.w as i64
    }
    pub fn bottom(&self) -> i64 {
        self.y as i64 + self.h as i64
    }
    pub fn area(&self) -> i64 {
        (self.w.max(0) as i64) * (self.h.max(0) as i64)
    }
    pub fn overlap(&self, o: &Rect) -> i64 {
        let x0 = (self.x as i64).max(o.x as i64);
        let y0 = (self.y as i64).max(o.y as i64);
        let x1 = self.right().min(o.right());
        let y1 = self.bottom().min(o.bottom());
        if x1 > x0 && y1 > y0 {
            (x1 - x0) * (y1 - y0)
        } else {
            0
        }
    }
    pub fn center(&self) -> (i64, i64) {
        (
            self.x as i64 + self.w as i64 / 2,
            self.y as i64 + self.h as i64 / 2,
        )
    }
    /// every edge within `tol` pixels
    pub fn near(&self, o: &Rect, tol: i32) -> bool {
        (self.x - o.x).abs() <= tol
            && (self.y - o.y).abs() <= tol
            && (self.w - o.w).abs() <= tol
            && (self.h - o.h).abs() <= tol
    }
}

/// Rectangle relative to a monitor work area, each value in 0..=1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct NRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Smallest normalised width/height S accepts for a slot (5 % of the work area).
pub const MIN_N: f64 = 0.05;
const EPS: f64 = 1e-6;

impl NRect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        NRect { x, y, w, h }
    }
    pub const FULL: NRect = NRect::new(0.0, 0.0, 1.0, 1.0);
    /// finite, inside 0..1 and not degenerate — invalid layouts are refused, never "fixed" silently
    pub fn valid(&self) -> bool {
        [self.x, self.y, self.w, self.h]
            .iter()
            .all(|v| v.is_finite())
            && self.x >= -EPS
            && self.y >= -EPS
            && self.w >= MIN_N - EPS
            && self.h >= MIN_N - EPS
            && self.x + self.w <= 1.0 + EPS
            && self.y + self.h <= 1.0 + EPS
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    /// stable-per-session device key (e.g. `\\.\DISPLAY1`); used to recognise a saved monitor
    pub key: String,
    /// 0-based, ordered left→right, then top→bottom
    pub index: u32,
    pub primary: bool,
    /// full monitor rectangle (physical px)
    pub bounds: Rect,
    /// work area: bounds minus taskbar / app bars (physical px)
    pub work: Rect,
    /// effective DPI (96 = 100 %)
    pub dpi: u32,
}

impl Monitor {
    pub fn scale(&self) -> f64 {
        self.dpi.max(1) as f64 / 96.0
    }
}

/// Normalised → physical rectangle inside `work`. Rounds edges (not sizes) so adjacent slots share an edge exactly.
pub fn to_physical(n: &NRect, work: &Rect) -> Rect {
    let edge =
        |v: f64, origin: i32, len: i32| origin as f64 + (v.clamp(0.0, 1.0) * len as f64).round();
    let x0 = edge(n.x, work.x, work.w);
    let y0 = edge(n.y, work.y, work.h);
    let x1 = edge(n.x + n.w, work.x, work.w);
    let y1 = edge(n.y + n.h, work.y, work.h);
    Rect::new(
        x0 as i32,
        y0 as i32,
        ((x1 - x0) as i32).max(1),
        ((y1 - y0) as i32).max(1),
    )
}

/// Physical → normalised (clamped into the work area).
pub fn to_normalized(r: &Rect, work: &Rect) -> NRect {
    if work.w <= 0 || work.h <= 0 {
        return NRect::FULL;
    }
    let c = clamp_into(*r, work);
    NRect::new(
        (c.x - work.x) as f64 / work.w as f64,
        (c.y - work.y) as f64 / work.h as f64,
        c.w as f64 / work.w as f64,
        c.h as f64 / work.h as f64,
    )
}

/// Shrink `r` to fit `area`, then shift it inside.
pub fn clamp_into(r: Rect, area: &Rect) -> Rect {
    let w = r.w.clamp(1, area.w.max(1));
    let h = r.h.clamp(1, area.h.max(1));
    let x = (r.x as i64).clamp(area.x as i64, area.right() - w as i64) as i32;
    let y = (r.y as i64).clamp(area.y as i64, area.bottom() - h as i64) as i32;
    Rect::new(x, y, w, h)
}

/// Physical pixels → logical (DIP) for display; logical → physical for user-entered sizes.
pub fn to_logical(px: i32, dpi: u32) -> i32 {
    ((px as f64) * 96.0 / dpi.max(1) as f64).round() as i32
}
pub fn to_physical_px(dip: i32, dpi: u32) -> i32 {
    ((dip as f64) * dpi.max(1) as f64 / 96.0).round() as i32
}

/// Monitor with the largest overlap; if none overlaps, the one whose work area centre is nearest.
pub fn monitor_of<'a>(r: &Rect, mons: &'a [Monitor]) -> Option<&'a Monitor> {
    if let Some(m) = mons
        .iter()
        .filter(|m| m.bounds.overlap(r) > 0)
        .max_by_key(|m| m.bounds.overlap(r))
    {
        return Some(m);
    }
    let (cx, cy) = r.center();
    mons.iter().min_by_key(|m| {
        let (mx, my) = m.work.center();
        (mx - cx).pow(2) + (my - cy).pow(2)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MonitorMatch {
    /// the saved monitor is connected
    Exact,
    /// saved monitor missing; the saved one was primary → current primary
    Primary,
    /// saved monitor missing; same position in the left→right order
    ByIndex,
    /// saved monitor missing; nothing better than the primary monitor
    Fallback,
}

/// Which current monitor a saved slot maps to. `None` only when there is no monitor at all.
pub fn resolve_monitor(
    key: &str,
    index: u32,
    was_primary: bool,
    mons: &[Monitor],
) -> Option<(usize, MonitorMatch)> {
    if mons.is_empty() {
        return None;
    }
    if let Some(i) = mons.iter().position(|m| m.key == key) {
        return Some((i, MonitorMatch::Exact));
    }
    let primary = mons.iter().position(|m| m.primary).unwrap_or(0);
    if was_primary {
        return Some((primary, MonitorMatch::Primary));
    }
    if let Some(i) = mons.iter().position(|m| m.index == index) {
        return Some((i, MonitorMatch::ByIndex));
    }
    Some((primary, MonitorMatch::Fallback))
}

/// Order monitors left→right, top→bottom and assign indices.
pub fn order_monitors(mut m: Vec<Monitor>) -> Vec<Monitor> {
    m.sort_by_key(|x| (x.bounds.x, x.bounds.y));
    for (i, x) in m.iter_mut().enumerate() {
        x.index = i as u32;
    }
    m
}

/// Fingerprint of the monitor topology; a confirmed plan is void when it changes.
pub fn topology_signature(mons: &[Monitor]) -> String {
    mons.iter()
        .map(|m| {
            format!(
                "{}|{}|{},{},{},{}|{},{},{},{}|{}",
                m.key,
                m.primary as u8,
                m.bounds.x,
                m.bounds.y,
                m.bounds.w,
                m.bounds.h,
                m.work.x,
                m.work.y,
                m.work.w,
                m.work.h,
                m.dpi
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn mon(key: &str, primary: bool, b: Rect, taskbar: i32, dpi: u32) -> Monitor {
        Monitor {
            key: key.into(),
            index: 0,
            primary,
            bounds: b,
            work: Rect::new(b.x, b.y, b.w, b.h - taskbar),
            dpi,
        }
    }

    /// primary 1920×1080 @100 % with a 48 px taskbar; a 2560×1440 @150 % monitor LEFT of it (negative x)
    pub fn two() -> Vec<Monitor> {
        order_monitors(vec![
            mon("\\\\.\\DISPLAY1", true, Rect::new(0, 0, 1920, 1080), 48, 96),
            mon(
                "\\\\.\\DISPLAY2",
                false,
                Rect::new(-2560, -200, 2560, 1440),
                72,
                144,
            ),
        ])
    }

    #[test]
    fn normalised_layout_respects_work_area_and_taskbar() {
        let m = &two()[1]; // primary after ordering (x = 0)
        assert!(m.primary);
        let left = to_physical(&NRect::new(0.0, 0.0, 0.5, 1.0), &m.work);
        let right = to_physical(&NRect::new(0.5, 0.0, 0.5, 1.0), &m.work);
        assert_eq!(left, Rect::new(0, 0, 960, 1032), "taskbar area excluded");
        assert_eq!(right.x, left.x + left.w, "adjacent slots share an edge");
        assert_eq!(right.right(), 1920);
    }

    #[test]
    fn negative_coordinates_and_dpi() {
        let ms = two();
        let left = &ms[0];
        assert_eq!(left.key, "\\\\.\\DISPLAY2");
        assert_eq!(left.index, 0, "left monitor ordered first");
        let r = to_physical(&NRect::new(0.6, 0.0, 0.4, 1.0), &left.work);
        assert_eq!(r.x, -2560 + 1536);
        assert_eq!(r.y, -200);
        assert!(r.right() <= 0, "stays on the left monitor");
        assert_eq!(to_logical(1536, left.dpi), 1024);
        assert_eq!(to_physical_px(1024, left.dpi), 1536);
        // round trip physical → normalised → physical is stable
        let n = to_normalized(&r, &left.work);
        assert_eq!(to_physical(&n, &left.work), r);
        assert_eq!(monitor_of(&r, &ms).unwrap().key, left.key);
    }

    #[test]
    fn same_layout_on_different_resolutions_never_overflows() {
        let n = NRect::new(0.7, 0.0, 0.3, 1.0);
        for w in [
            Rect::new(0, 0, 1366, 728),
            Rect::new(0, 0, 3840, 2100),
            Rect::new(-1280, 0, 1280, 984),
        ] {
            let r = to_physical(&n, &w);
            assert!(
                r.x >= w.x && r.right() <= w.right() && r.bottom() <= w.bottom(),
                "{w:?} → {r:?}"
            );
        }
    }

    #[test]
    fn invalid_normalised_rects_are_refused() {
        assert!(NRect::FULL.valid());
        for bad in [
            NRect::new(-0.1, 0.0, 0.5, 0.5),
            NRect::new(0.6, 0.0, 0.5, 1.0),
            NRect::new(0.0, 0.0, 0.01, 1.0),
            NRect::new(f64::NAN, 0.0, 0.5, 0.5),
            NRect::new(0.0, 0.0, f64::INFINITY, 0.5),
        ] {
            assert!(!bad.valid(), "{bad:?}");
        }
    }

    #[test]
    fn missing_monitor_falls_back_explicitly() {
        let ms = two();
        assert_eq!(
            resolve_monitor("\\\\.\\DISPLAY2", 0, false, &ms),
            Some((0, MonitorMatch::Exact))
        );
        // disconnected secondary that used to be index 1 → same index if present
        assert_eq!(
            resolve_monitor("\\\\.\\DISPLAY9", 1, false, &ms),
            Some((1, MonitorMatch::ByIndex))
        );
        // disconnected primary → current primary (primary changed)
        assert_eq!(
            resolve_monitor("\\\\.\\DISPLAY9", 0, true, &ms),
            Some((1, MonitorMatch::Primary))
        );
        // index beyond the current monitors → primary, flagged as fallback
        assert_eq!(
            resolve_monitor("\\\\.\\DISPLAY9", 5, false, &ms),
            Some((1, MonitorMatch::Fallback))
        );
        assert_eq!(resolve_monitor("x", 0, false, &[]), None);
    }

    #[test]
    fn clamp_moves_off_screen_windows_inside() {
        let w = Rect::new(0, 0, 1920, 1032);
        assert_eq!(
            clamp_into(Rect::new(1800, 900, 400, 300), &w),
            Rect::new(1520, 732, 400, 300)
        );
        assert_eq!(clamp_into(Rect::new(-50, -50, 4000, 3000), &w), w);
    }

    #[test]
    fn topology_changes_change_the_signature() {
        let a = two();
        let mut b = a.clone();
        b[1].work.h -= 10; // taskbar resized
        assert_ne!(topology_signature(&a), topology_signature(&b));
        let mut c = a.clone();
        c[0].dpi = 96;
        assert_ne!(topology_signature(&a), topology_signature(&c));
    }
}
