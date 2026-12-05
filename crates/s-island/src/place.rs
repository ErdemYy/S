//! Where the Island (and the Dock) go. Inputs are the real monitor inventory (`s_window::monitors()`, physical px,
//! per-monitor DPI, work areas that exclude the taskbar, negative coordinates allowed). The result is always fully
//! inside the chosen monitor's work area; a disconnected chosen monitor falls back to the primary one (reported).
use crate::settings::{DockEdge, MonitorChoice};
use s_window::geom::{Monitor, Rect};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub monitor_key: String,
    /// physical px, virtual-desktop coordinates
    pub rect: Rect,
    pub dpi: u32,
    /// the requested monitor was not available; the primary (or first) monitor was used
    pub fallback: bool,
}

/// Inputs that depend on the moment of placement.
#[derive(Debug, Clone, Copy, Default)]
pub struct Context {
    pub cursor: Option<(i32, i32)>,
    pub foreground: Option<Rect>,
}

fn contains(r: &Rect, x: i32, y: i32) -> bool {
    (x as i64) >= r.x as i64
        && (x as i64) < r.right()
        && (y as i64) >= r.y as i64
        && (y as i64) < r.bottom()
}

/// The monitor for a choice. `None` only when there is no monitor at all.
pub fn pick<'a>(
    mons: &'a [Monitor],
    choice: MonitorChoice,
    key: &str,
    ctx: Context,
) -> Option<(&'a Monitor, bool)> {
    let primary = mons.iter().find(|m| m.primary).or_else(|| mons.first())?;
    let found = match choice {
        MonitorChoice::Primary => Some(primary),
        MonitorChoice::Chosen => mons.iter().find(|m| m.key == key),
        MonitorChoice::Cursor => ctx
            .cursor
            .and_then(|(x, y)| mons.iter().find(|m| contains(&m.bounds, x, y))),
        MonitorChoice::Active => ctx
            .foreground
            .and_then(|r| s_window::geom::monitor_of(&r, mons)),
    };
    match found {
        Some(m) => Some((m, false)),
        // Cursor / Active without input are not a fallback in the user's sense: they mean "nothing known yet"
        None => Some((primary, matches!(choice, MonitorChoice::Chosen))),
    }
}

fn phys(dip: u32, dpi: u32) -> i32 {
    s_window::geom::to_physical_px(dip.min(4000) as i32, dpi)
}

/// Clamp a rectangle so that it lies fully inside `area` (shrinking it if it is larger).
pub fn clamp(mut r: Rect, area: &Rect) -> Rect {
    r.w = r.w.clamp(1, area.w.max(1));
    r.h = r.h.clamp(1, area.h.max(1));
    let max_x = (area.right() - r.w as i64) as i32;
    let max_y = (area.bottom() - r.h as i64) as i32;
    r.x = r.x.clamp(area.x, max_x.max(area.x));
    r.y = r.y.clamp(area.y, max_y.max(area.y));
    r
}

/// Island rectangle: horizontally centred at the top of the work area, `offset_y` logical px below its top edge.
/// `size` is the window's logical size for the current state.
pub fn island(
    mons: &[Monitor],
    choice: MonitorChoice,
    key: &str,
    ctx: Context,
    size: (u32, u32),
    offset_y: u32,
) -> Option<Placement> {
    let (m, fallback) = pick(mons, choice, key, ctx)?;
    let w = phys(size.0, m.dpi);
    let h = phys(size.1, m.dpi);
    let x = m.work.x + (m.work.w - w) / 2;
    let y = m.work.y + phys(offset_y.min(48), m.dpi);
    Some(Placement {
        monitor_key: m.key.clone(),
        rect: clamp(Rect::new(x, y, w, h), &m.work),
        dpi: m.dpi,
        fallback,
    })
}

/// Dock rectangle along an edge of the work area (above the taskbar, never over it), 8 logical px margin.
pub fn dock(
    mons: &[Monitor],
    choice: MonitorChoice,
    key: &str,
    ctx: Context,
    edge: DockEdge,
    items: u32,
) -> Option<Placement> {
    let (m, fallback) = pick(mons, choice, key, ctx)?;
    let item = 44u32;
    let len = 16 + items.clamp(1, 24) * item;
    let thick = 56u32;
    let margin = phys(8, m.dpi);
    let (w, h) = match edge {
        DockEdge::Bottom => (phys(len, m.dpi), phys(thick, m.dpi)),
        DockEdge::Left | DockEdge::Right => (phys(thick, m.dpi), phys(len, m.dpi)),
    };
    let r = match edge {
        DockEdge::Bottom => Rect::new(
            m.work.x + (m.work.w - w) / 2,
            (m.work.bottom() as i32) - h - margin,
            w,
            h,
        ),
        DockEdge::Left => Rect::new(m.work.x + margin, m.work.y + (m.work.h - h) / 2, w, h),
        DockEdge::Right => Rect::new(
            (m.work.right() as i32) - w - margin,
            m.work.y + (m.work.h - h) / 2,
            w,
            h,
        ),
    };
    Some(Placement {
        monitor_key: m.key.clone(),
        rect: clamp(r, &m.work),
        dpi: m.dpi,
        fallback,
    })
}
