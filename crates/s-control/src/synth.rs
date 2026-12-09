//! Test-mode adapter. Reads come from the real Windows adapter (so capability detection is real), every change is
//! simulated and recorded instead: automated tests never change the user's brightness, display mode, radios,
//! network, power plan, clipboard or power state, never open Settings windows and never capture the user's screen.
//! Window actions are real only for S's own harmless test window (`testwin.exe`).
use crate::action::{Action, CaptureTarget, WinOp};
use crate::error::CtlError;
use crate::model::*;
use crate::os::{Frame, FrameTarget, Os};
use std::collections::HashMap;
use std::sync::Mutex;

pub const TEST_WINDOW_EXE: &str = "testwin.exe";

#[derive(Default)]
struct State {
    brightness: HashMap<String, u8>,
    radios: HashMap<String, bool>,
    plan: Option<String>,
    shutdown: bool,
    clipboard: Option<String>,
    log: Vec<String>,
}

pub struct Synth {
    real: Box<dyn Os>,
    st: Mutex<State>,
}

impl Synth {
    pub fn new(real: Box<dyn Os>) -> Self {
        Synth {
            real,
            st: Mutex::new(State::default()),
        }
    }
    fn st(&self) -> std::sync::MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Record a change simulated outside this adapter (the shell's audio / launch / media effects in test mode).
    pub fn record(&self, s: String) {
        self.rec(s);
    }
    fn rec(&self, s: String) {
        let mut g = self.st();
        if g.log.len() >= 200 {
            g.log.remove(0);
        }
        g.log.push(s);
    }
    /// What the engine asked the OS to do (kinds and non-personal parameters only).
    pub fn log(&self) -> Vec<String> {
        self.st().log.clone()
    }
    /// The whole area belongs to S's test window, with nothing in front of it at the probed points.
    #[cfg(windows)]
    fn test_area(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        use windows::Win32::Foundation::{HWND, POINT};
        use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint};
        let mine: Vec<HWND> = self
            .real
            .windows()
            .iter()
            .filter(|r| r.app.eq_ignore_ascii_case(TEST_WINDOW_EXE))
            .filter_map(|r| parse_win_key(&r.key))
            .map(|k| HWND(k.hwnd as *mut _))
            .collect();
        w > 0
            && h > 0
            && (0..=16).all(|i| {
                (0..=16).all(|j| {
                    let p = POINT {
                        x: x + (w - 1) * i / 16,
                        y: y + (h - 1) * j / 16,
                    };
                    let top = unsafe { GetAncestor(WindowFromPoint(p), GA_ROOT) };
                    mine.contains(&top)
                })
            })
    }
    #[cfg(not(windows))]
    fn test_area(&self, _: i32, _: i32, _: i32, _: i32) -> bool {
        false
    }
    fn test_window(&self, key: &s_window::WindowKey) -> bool {
        let k = win_key_text(key);
        self.real
            .windows()
            .iter()
            .any(|w| w.key == k && w.app.eq_ignore_ascii_case(TEST_WINDOW_EXE))
    }
}

/// 1×1 transparent PNG (fixture: the real screen is never captured in tests).
const FIXTURE_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

impl Os for Synth {
    fn displays(&self) -> Displays {
        let mut d = self.real.displays();
        let g = self.st();
        for x in d.list.iter_mut() {
            if let Some(v) = g.brightness.get(&x.key) {
                x.brightness.percent = Some(*v);
            }
        }
        d
    }
    fn set_brightness(&self, display: &str, percent: u8) -> Result<Option<u8>, CtlError> {
        let d = self.real.displays();
        let x = d
            .list
            .iter()
            .find(|x| x.key == display)
            .ok_or(CtlError::NotFound)?;
        if x.brightness.avail != Avail::Available {
            return Err(CtlError::Unsupported(
                x.brightness
                    .reason
                    .clone()
                    .unwrap_or_else(|| "ctl.r.noBrightness".into()),
            ));
        }
        self.st().brightness.insert(display.into(), percent);
        self.rec(format!("brightness {display} {percent}"));
        Ok(Some(percent))
    }
    fn apply_display(&self, a: &Action) -> Result<Box<dyn FnOnce() + Send>, CtlError> {
        self.rec(format!("display {}", a.kind()));
        Ok(Box::new(|| {}))
    }
    fn network(&self) -> Network {
        let mut n = self.real.network();
        let g = self.st();
        for r in n.radios.iter_mut() {
            if let Some(v) = g.radios.get(&format!("{:?}", r.kind)) {
                r.on = Some(*v);
            }
            // in tests every present radio is "controllable" so the approval path can be exercised
            if r.avail == Avail::Available {
                r.controllable = true;
            }
        }
        n
    }
    fn set_radio(&self, kind: RadioKind, on: bool) -> Result<Option<bool>, CtlError> {
        self.st().radios.insert(format!("{kind:?}"), on);
        self.rec(format!("radio {kind:?} {on}"));
        Ok(Some(on))
    }
    fn wifi_connect(&self, _ssid: &str) -> Result<(), CtlError> {
        self.rec("wifiConnect".into());
        Ok(())
    }
    fn wifi_disconnect(&self) -> Result<(), CtlError> {
        self.rec("wifiDisconnect".into());
        Ok(())
    }
    fn devices(&self) -> Devices {
        self.real.devices()
    }
    fn power(&self) -> Power {
        let mut p = self.real.power();
        if let Some(id) = self.st().plan.clone() {
            for x in p.plans.iter_mut() {
                x.active = x.id.eq_ignore_ascii_case(&id);
            }
        }
        p
    }
    fn set_power_plan(&self, guid: &str) -> Result<(), CtlError> {
        self.st().plan = Some(guid.into());
        self.rec("powerPlan".into());
        Ok(())
    }
    fn lock(&self) -> Result<(), CtlError> {
        self.rec("lock".into());
        Ok(())
    }
    fn suspend(&self, hibernate: bool) -> Result<(), CtlError> {
        self.rec(if hibernate {
            "hibernate".into()
        } else {
            "sleep".into()
        });
        Ok(())
    }
    fn shutdown(&self, restart: bool, grace_s: u32) -> Result<(), CtlError> {
        self.st().shutdown = true;
        self.rec(format!(
            "{} {grace_s}",
            if restart { "restart" } else { "shutdown" }
        ));
        Ok(())
    }
    fn abort_shutdown(&self) -> Result<(), CtlError> {
        let had = std::mem::take(&mut self.st().shutdown);
        self.rec("abortShutdown".into());
        if had { Ok(()) } else { Err(CtlError::NotFound) }
    }
    fn windows(&self) -> Vec<WindowRow> {
        self.real.windows()
    }
    fn window_fingerprint(&self, key: &s_window::WindowKey) -> Result<String, CtlError> {
        self.real.window_fingerprint(key)
    }
    fn window_op(&self, key: &s_window::WindowKey, op: WinOp) -> Result<(), CtlError> {
        if self.test_window(key) {
            self.rec(format!("window {op:?} (real, test window)"));
            self.real.window_op(key, op)
        } else {
            self.real.window_fingerprint(key)?;
            self.rec(format!("window {op:?} (simulated)"));
            Ok(())
        }
    }
    fn close_window(&self, key: &s_window::WindowKey) -> Result<(), CtlError> {
        if self.test_window(key) {
            self.rec("close (real, test window)".into());
            self.real.close_window(key)
        } else {
            self.real.window_fingerprint(key)?;
            self.rec("close (simulated)".into());
            Ok(())
        }
    }
    fn clipboard_read(&self) -> Result<Option<String>, CtlError> {
        self.rec("clipboardRead".into());
        Ok(self.st().clipboard.clone())
    }
    fn clipboard_write(&self, text: &str) -> Result<(), CtlError> {
        self.st().clipboard = Some(text.into());
        self.rec(format!("clipboardWrite {} chars", text.chars().count()));
        Ok(())
    }
    fn capture_to_clipboard(&self, target: &CaptureTarget) -> Result<(), CtlError> {
        let png = self.capture(target)?;
        self.rec(format!("clipboardImage {} bytes", png.len()));
        Ok(())
    }
    /// Real pixels only from S's own test window; everything else is a drawn pattern of the requested size.
    fn capture_frame(&self, t: &FrameTarget) -> Result<Frame, CtlError> {
        let (real, w, h) = match t {
            FrameTarget::Window(k) => {
                let key = parse_win_key(k).ok_or(CtlError::Invalid("window".into()))?;
                self.real.window_fingerprint(&key)?;
                (self.test_window(&key), 640, 400)
            }
            FrameTarget::Display(d) => {
                let m = s_window::monitors()
                    .into_iter()
                    .find(|m| &m.key == d)
                    .ok_or(CtlError::NotFound)?;
                (false, m.bounds.w, m.bounds.h)
            }
            FrameTarget::Region { x, y, w, h } => (self.test_area(*x, *y, *w, *h), *w, *h),
        };
        if real {
            self.rec("frame (real, test window)".into());
            return self.real.capture_frame(t);
        }
        if w <= 0 || h <= 0 || w > 16384 || h > 16384 {
            return Err(CtlError::Invalid("region".into()));
        }
        self.rec("frame (fixture)".into());
        let (w, h) = (w as u32, h as u32);
        let mut bgra = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let v = if (x / 32 + y / 32) % 2 == 0 { 200 } else { 60 };
                bgra.extend_from_slice(&[v, (x * 255 / w) as u8, (y * 255 / h) as u8, 255]);
            }
        }
        Ok(Frame {
            w,
            h,
            bgra,
            protected: false,
            synthetic: true,
        })
    }
    fn capture(&self, target: &CaptureTarget) -> Result<Vec<u8>, CtlError> {
        match target {
            CaptureTarget::Window { window }
                if parse_win_key(window).is_some_and(|k| self.test_window(&k)) =>
            {
                self.rec("capture window (real, test window)".into());
                self.real.capture(target)
            }
            _ => {
                self.rec("capture (fixture)".into());
                Ok(FIXTURE_PNG.to_vec())
            }
        }
    }
    fn open_path(&self, _path: &std::path::Path, reveal: bool) -> Result<(), CtlError> {
        self.rec(if reveal {
            "reveal (simulated)".into()
        } else {
            "open (simulated)".into()
        });
        Ok(())
    }
    fn save_png(&self, png: &[u8]) -> Result<bool, CtlError> {
        self.rec(format!(
            "savePng {} bytes (simulated, no dialog)",
            png.len()
        ));
        Ok(true)
    }
    fn open_settings(&self, page: SettingsPage) -> Result<(), CtlError> {
        self.rec(format!("openSettings {}", page.uri()));
        Ok(())
    }
}
