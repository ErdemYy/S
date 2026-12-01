//! Window geometry capture/restore with multi-monitor safety: a saved position is used only when the
//! window's title strip would be visible on a monitor that exists now; otherwise the window opens centred
//! with its default size (e.g. the external monitor it was on has been unplugged).
use s_persistence::WindowGeom;
use tauri::{PhysicalPosition, PhysicalSize, WebviewWindow};

/// Normal (not maximised / minimised) bounds in physical pixels.
pub fn capture(w: &WebviewWindow) -> Option<WindowGeom> {
    if w.is_minimized().ok()? || w.is_maximized().ok()? {
        return None;
    }
    let pos = w.outer_position().ok()?;
    let size = w.inner_size().ok()?;
    if size.width == 0 || size.height == 0 {
        return None;
    }
    let monitor = w
        .current_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    Some(WindowGeom {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
        maximized: false,
        monitor,
        scale: w.scale_factor().unwrap_or(1.0),
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Is the top strip (where the title bar lives) of `win` visibly on one of `work_areas`?
pub fn title_visible(win: Rect, work_areas: &[Rect], strip_px: u32) -> bool {
    work_areas.iter().any(|m| {
        let x0 = win.x.max(m.x);
        let x1 = (win.x + win.w as i32).min(m.x + m.w as i32);
        let y0 = win.y.max(m.y);
        let y1 = (win.y + strip_px as i32).min(m.y + m.h as i32);
        x1 - x0 >= 120 && y1 - y0 >= (strip_px as i32 / 2).max(8)
    })
}

/// Apply `saved` if it is safe; returns true when the saved geometry was used.
pub fn restore(w: &WebviewWindow, saved: Option<&WindowGeom>) -> bool {
    let Some(g) = saved else { return false };
    let Ok(monitors) = w.available_monitors() else {
        return false;
    };
    let areas: Vec<Rect> = monitors
        .iter()
        .map(|m| {
            let a = m.work_area();
            Rect {
                x: a.position.x,
                y: a.position.y,
                w: a.size.width,
                h: a.size.height,
            }
        })
        .collect();
    let strip = (32.0 * g.scale.max(1.0)) as u32;
    let rect = Rect {
        x: g.x,
        y: g.y,
        w: g.width,
        h: g.height,
    };
    if !title_visible(rect, &areas, strip) {
        return false;
    }
    // never larger than the work area it lands on
    let host = areas
        .iter()
        .find(|m| title_visible(rect, std::slice::from_ref(m), strip))
        .copied();
    let (mut wd, mut ht) = (g.width, g.height);
    if let Some(m) = host {
        wd = wd.min(m.w);
        ht = ht.min(m.h);
    }
    let _ = w.set_size(PhysicalSize::new(wd, ht));
    let _ = w.set_position(PhysicalPosition::new(g.x, g.y));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    const PRIMARY: Rect = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1032,
    };
    const LEFT: Rect = Rect {
        x: -2560,
        y: -200,
        w: 2560,
        h: 1400,
    };

    #[test]
    fn on_screen_window_is_restored() {
        assert!(title_visible(
            Rect {
                x: 100,
                y: 50,
                w: 1440,
                h: 900
            },
            &[PRIMARY],
            32
        ));
    }
    #[test]
    fn window_on_unplugged_monitor_is_not_restored() {
        let on_left = Rect {
            x: -2000,
            y: 100,
            w: 1440,
            h: 900,
        };
        assert!(title_visible(on_left, &[PRIMARY, LEFT], 48));
        assert!(!title_visible(on_left, &[PRIMARY], 48), "left monitor gone");
    }
    #[test]
    fn title_bar_above_the_screen_is_rejected() {
        assert!(!title_visible(
            Rect {
                x: 100,
                y: -500,
                w: 1440,
                h: 900
            },
            &[PRIMARY],
            32
        ));
    }
    #[test]
    fn sliver_at_the_edge_is_rejected() {
        assert!(!title_visible(
            Rect {
                x: 1900,
                y: 10,
                w: 1440,
                h: 900
            },
            &[PRIMARY],
            32
        ));
    }
}
