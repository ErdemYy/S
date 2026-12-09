//! The selector window (see `region.rs`). One layered window over the virtual desktop in physical pixels (per-monitor DPI
//! aware), so negative coordinates and mixed scaling need no conversion. Its pixels: dimmed outside the selection, almost
//! transparent inside (mouse messages still arrive), an orange frame, the size, and a hint on every monitor.
use super::{Canvas, Font, measure, write};
use crate::region::{Area, MIN_SIDE, RegionError};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, w};

const DIM: u32 = 0x7800_0000;
const CLEAR: u32 = 0x0100_0000;
const FRAME: u32 = 0xffff_6a3d;
const PANEL: u32 = 0xff12_1214;
const TEXT: u32 = 0x00f4_f2ee;
const LIMIT_MS: u32 = 60_000;
/// the Esc fallback when Windows did not let the window come forward
const ESC: i32 = 1;

static OPEN: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);

struct Mon {
    r: Area,
    dpi: u32,
}
struct View {
    all: Area,
    mons: Vec<Mon>,
    c: Canvas,
    hint: Vec<u16>,
    /// selection in virtual-screen pixels
    sel: Option<Area>,
    from: Option<(i32, i32)>,
    /// keyboard cursor
    at: (i32, i32),
    anchor: Option<(i32, i32)>,
    done: Option<Area>,
    /// what the last paint covered besides the dimming
    painted: Area,
    active: bool,
}

pub fn cancel() -> bool {
    let h = WINDOW.load(Ordering::SeqCst);
    // SAFETY: a message to S's own window; if it is gone, Windows refuses
    h != 0
        && unsafe { PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok()
}

pub fn select(hint: &str) -> Result<Option<Area>, RegionError> {
    // SAFETY: read-only query
    if unsafe { SHQueryUserNotificationState() } == Ok(QUNS_RUNNING_D3D_FULL_SCREEN) {
        return Err(RegionError::Fullscreen);
    }
    if OPEN.swap(true, Ordering::SeqCst) {
        return Err(RegionError::Busy);
    }
    let hint: Vec<u16> = hint
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect::<String>()
        .encode_utf16()
        .collect();
    let r = std::thread::Builder::new()
        .name("s-vision-select".into())
        .spawn(move || run(hint))
        .map_err(|_| RegionError::Failed)
        .and_then(|t| t.join().map_err(|_| RegionError::Failed)?);
    WINDOW.store(0, Ordering::SeqCst);
    OPEN.store(false, Ordering::SeqCst);
    r
}

unsafe extern "system" fn each(m: HMONITOR, _: HDC, r: *mut RECT, p: LPARAM) -> BOOL {
    // SAFETY: `p` is the vector of the caller, `r` is valid during the callback
    unsafe {
        let v = &mut *(p.0 as *mut Vec<Mon>);
        let r = *r;
        let (mut dpi, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut y);
        v.push(Mon {
            r: Area {
                x: r.left,
                y: r.top,
                w: r.right - r.left,
                h: r.bottom - r.top,
            },
            dpi,
        });
    }
    true.into()
}

fn run(hint: Vec<u16>) -> Result<Option<Area>, RegionError> {
    // SAFETY: window and message loop of this thread only; `View` outlives the window
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut mons: Vec<Mon> = Vec::new();
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(each),
            LPARAM(&mut mons as *mut Vec<Mon> as isize),
        );
        let all = mons
            .iter()
            .map(|m| m.r)
            .reduce(Area::union)
            .ok_or(RegionError::Failed)?;
        let c = Canvas::new(all.w, all.h).ok_or(RegionError::Failed)?;
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut v = Box::new(View {
            all,
            mons,
            c,
            hint,
            sel: None,
            from: None,
            at: (p.x, p.y),
            anchor: None,
            done: None,
            painted: Area {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            active: false,
        });
        let inst = GetModuleHandleW(None).map_err(|_| RegionError::Failed)?;
        let class = w!("SVisionSelect");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            PCWSTR::null(),
            WS_POPUP,
            all.x,
            all.y,
            all.w,
            all.h,
            None,
            None,
            Some(inst.into()),
            None,
        )
        .map_err(|_| RegionError::Failed)?;
        let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
        v.first(h);
        SetWindowLongPtrW(h, GWLP_USERDATA, &mut *v as *mut View as isize);
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let _ = SetFocus(Some(h));
        let front = GetForegroundWindow() == h;
        v.active = front;
        if !front {
            let _ = RegisterHotKey(Some(h), ESC, HOT_KEY_MODIFIERS(0), VK_ESCAPE.0 as u32);
        }
        SetTimer(Some(h), 1, LIMIT_MS, None);
        WINDOW.store(h.0 as isize, Ordering::SeqCst);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        // the window is destroyed; wait until the desktop is composed without it
        let _ = DwmFlush();
        let _ = DwmFlush();
        Ok(v.done)
    }
}

impl View {
    fn fill(&mut self, a: Area, px: u32) {
        let a = a.clamp(self.all);
        let (x, y) = ((a.x - self.all.x) as usize, (a.y - self.all.y) as usize);
        let w = self.c.w as usize;
        let buf = self.c.px();
        for row in y..y + a.h as usize {
            buf[row * w + x..row * w + x + a.w as usize].fill(px);
        }
    }
    fn mon_at(&self, p: (i32, i32)) -> Option<&Mon> {
        self.mons.iter().find(|m| m.r.has(p.0, p.1))
    }
    /// A small opaque panel with text; returns its area.
    fn panel(&mut self, x: i32, y: i32, dpi: u32, t: &[u16], centre: bool) -> Area {
        let s = |v: i32| v * dpi as i32 / 96;
        let f = Font::new(s(14), 500);
        let (tw, th) = measure(self.c.dc, &f, t);
        let a = Area {
            x: if centre { x - tw / 2 - s(12) } else { x },
            y,
            w: tw + s(24),
            h: th + s(12),
        };
        self.fill(a, PANEL);
        let at = (a.x - self.all.x + s(12), a.y - self.all.y + s(6));
        write(self.c.dc, &f, at.0, at.1, t, TEXT);
        // GDI text clears the alpha channel of what it touches
        let c = a.clamp(self.all);
        let (x0, y0) = ((c.x - self.all.x) as usize, (c.y - self.all.y) as usize);
        let w = self.c.w as usize;
        let buf = self.c.px();
        for row in y0..y0 + c.h as usize {
            for p in &mut buf[row * w + x0..row * w + x0 + c.w as usize] {
                *p |= 0xff00_0000;
            }
        }
        c
    }
    fn hints(&mut self, within: Option<Area>) {
        let hint = std::mem::take(&mut self.hint);
        let at: Vec<(i32, i32, u32)> = self
            .mons
            .iter()
            .filter(|m| {
                within.is_none_or(|w| {
                    let top = Area {
                        h: 80 * m.dpi as i32 / 96,
                        ..m.r
                    };
                    let c = top.clamp(w);
                    c.w > 0 && c.h > 0
                })
            })
            .map(|m| (m.r.x + m.r.w / 2, m.r.y + 24 * m.dpi as i32 / 96, m.dpi))
            .collect();
        for (x, y, dpi) in at {
            self.panel(x, y, dpi, &hint, true);
        }
        self.hint = hint;
    }
    unsafe fn first(&mut self, h: HWND) {
        self.fill(self.all, DIM);
        self.hints(None);
        // SAFETY: called with the window of this view
        unsafe { self.push(h, None) };
    }
    /// Repaints only what changed.
    unsafe fn draw(&mut self, h: HWND) {
        let old = self.painted;
        self.fill(old, DIM);
        let mut now = Area {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        };
        if let Some(s) = self.sel {
            let mid = (s.x + s.w / 2, s.y + s.h / 2);
            let dpi = self
                .mon_at((s.x, s.y))
                .or(self.mon_at(mid))
                .map_or(96, |m| m.dpi);
            let t = (2 * dpi as i32 / 96).max(2);
            let outer = Area {
                x: s.x - t,
                y: s.y - t,
                w: s.w + 2 * t,
                h: s.h + 2 * t,
            };
            self.fill(outer, FRAME);
            self.fill(s, CLEAR);
            now = outer.clamp(self.all);
            let label: Vec<u16> = format!("{} × {} px", s.w, s.h).encode_utf16().collect();
            let gap = 8 * dpi as i32 / 96;
            let tall = 40 * dpi as i32 / 96;
            let top = self.mon_at((s.x, s.y)).map_or(self.all.y, |m| m.r.y);
            let y = if s.y - top > tall + gap {
                s.y - tall
            } else {
                s.y + gap
            };
            let p = self.panel(s.x + gap, y, dpi, &label, false);
            now = now.union(p);
        }
        self.painted = now;
        let dirty = old.union(now);
        if dirty.w > 0 && dirty.h > 0 {
            if self.sel.is_none() {
                self.hints(Some(dirty));
            }
            // SAFETY: called with the window of this view
            unsafe { self.push(h, Some(dirty)) };
        }
    }
    unsafe fn push(&mut self, h: HWND, dirty: Option<Area>) {
        let size = SIZE {
            cx: self.all.w,
            cy: self.all.h,
        };
        let src = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let d = dirty.map(|a| RECT {
            left: a.x - self.all.x,
            top: a.y - self.all.y,
            right: a.x - self.all.x + a.w,
            bottom: a.y - self.all.y + a.h,
        });
        let i = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcSrc: self.c.dc,
            pptSrc: &src,
            psize: &size,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: d.as_ref().map_or(std::ptr::null(), |r| r),
            ..Default::default()
        };
        // SAFETY: every pointer refers to a local that lives until the call returns
        unsafe {
            let _ = GdiFlush();
            let _ = UpdateLayeredWindowIndirect(h, &i);
        }
    }
    /// Virtual-screen position of a mouse message (its coordinates are signed and relative to the window).
    fn pos(&self, l: LPARAM) -> (i32, i32) {
        let x = (l.0 & 0xffff) as u16 as i16 as i32 + self.all.x;
        let y = ((l.0 >> 16) & 0xffff) as u16 as i16 as i32 + self.all.y;
        (
            x.clamp(self.all.x, self.all.x + self.all.w),
            y.clamp(self.all.y, self.all.y + self.all.h),
        )
    }
    fn set(&mut self, a: (i32, i32), b: (i32, i32)) {
        let s = Area::from_points(a, b).clamp(self.all);
        self.sel = (s.w > 0 && s.h > 0).then_some(s);
    }
    fn big(&self) -> Option<Area> {
        self.sel.filter(|s| s.w >= MIN_SIDE && s.h >= MIN_SIDE)
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: the pointer is set right after creation and the view outlives the window; messages run on one thread
    unsafe {
        let p = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut View;
        if p.is_null() {
            return DefWindowProcW(h, m, wp, lp);
        }
        let v = &mut *p;
        match m {
            WM_LBUTTONDOWN => {
                SetCapture(h);
                let at = v.pos(lp);
                v.from = Some(at);
                v.anchor = None;
                v.sel = None;
                v.draw(h);
            }
            WM_MOUSEMOVE => {
                let at = v.pos(lp);
                if let Some(f) = v.from {
                    v.set(f, at);
                    v.draw(h);
                } else if v.anchor.is_none() {
                    v.at = at;
                }
            }
            WM_LBUTTONUP => {
                if let Some(f) = v.from.take() {
                    let _ = ReleaseCapture();
                    let at = v.pos(lp);
                    v.set(f, at);
                    v.at = at;
                    match v.big() {
                        Some(a) => finish(h, v, Some(a)),
                        None => {
                            v.sel = None;
                            v.draw(h);
                        }
                    }
                }
            }
            WM_KEYDOWN => key(h, v, VIRTUAL_KEY(wp.0 as u16)),
            WM_HOTKEY | WM_RBUTTONUP | WM_CLOSE | WM_TIMER | WM_DISPLAYCHANGE | WM_ENDSESSION => {
                finish(h, v, None)
            }
            WM_ACTIVATE => {
                let on = (wp.0 & 0xffff) as u32 != WA_INACTIVE;
                if on {
                    v.active = true;
                } else if v.active {
                    finish(h, v, None);
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, wp, lp),
        }
        LRESULT(0)
    }
}

/// Arrows move a cursor (Ctrl = 1 pixel), Space fixes a corner, Enter takes the selection or the monitor under the cursor.
unsafe fn key(h: HWND, v: &mut View, k: VIRTUAL_KEY) {
    // SAFETY: key state and cursor of this thread's window
    unsafe {
        let step = if GetKeyState(VK_CONTROL.0 as i32) < 0 {
            1
        } else {
            16
        };
        let (dx, dy) = match k {
            VK_ESCAPE => return finish(h, v, None),
            VK_RETURN => {
                let a = v.big().or_else(|| v.mon_at(v.at).map(|m| m.r));
                return finish(h, v, a);
            }
            VK_SPACE => {
                v.anchor = match v.anchor {
                    Some(_) => None,
                    None => Some(v.at),
                };
                v.sel = None;
                return v.draw(h);
            }
            VK_LEFT => (-step, 0),
            VK_RIGHT => (step, 0),
            VK_UP => (0, -step),
            VK_DOWN => (0, step),
            _ => return,
        };
        if v.from.is_some() {
            return;
        }
        v.at = (
            (v.at.0 + dx).clamp(v.all.x, v.all.x + v.all.w - 1),
            (v.at.1 + dy).clamp(v.all.y, v.all.y + v.all.h - 1),
        );
        if v.anchor.is_none() {
            // the pointer is this window's cursor too, so the keyboard position is visible
            let _ = SetCursorPos(v.at.0, v.at.1);
        }
        if let Some(a) = v.anchor {
            v.set(a, v.at);
            v.draw(h);
        }
    }
}

unsafe fn finish(h: HWND, v: &mut View, a: Option<Area>) {
    v.done = a;
    v.active = false;
    // SAFETY: S's own window; no message reads the view after it is destroyed
    unsafe {
        SetWindowLongPtrW(h, GWLP_USERDATA, 0);
        let _ = UnregisterHotKey(Some(h), ESC);
        let _ = DestroyWindow(h);
        PostQuitMessage(0);
    }
}
