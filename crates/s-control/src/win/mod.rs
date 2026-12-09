//! Real Windows adapters (documented APIs only — see docs/WINDOWS_CONTROL_CAPABILITIES.md).
mod capture;
mod devices;
mod display;
mod network;
mod power;
mod wnd;

use crate::action::{Action, CaptureTarget, WinOp};
use crate::error::CtlError;
use crate::model::*;
use crate::os::Os;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn from_wide(w: &[u16]) -> String {
    let n = w.iter().position(|c| *c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..n])
}

/// COM for the current call (MTA). If the thread already has an apartment, it is used as is.
pub(crate) struct Com(bool);
impl Com {
    pub fn mta() -> Com {
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

/// Runs a closure on a fresh MTA thread: WinRT async `join()` and COM calls never block an STA (e.g. a WebView
/// thread) and never inherit a foreign apartment.
fn on_mta<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    std::thread::Builder::new()
        .name("s-control-mta".into())
        .spawn(move || {
            let _c = Com::mta();
            f()
        })
        .ok()?
        .join()
        .ok()
}

/// Same, on an STA thread (shell dialogs and folder selection need one).
fn on_sta<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
    std::thread::Builder::new()
        .name("s-control-sta".into())
        .spawn(move || {
            let ok = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
            let r = f();
            if ok {
                unsafe { CoUninitialize() };
            }
            r
        })
        .ok()?
        .join()
        .ok()
}

/// Windows' save dialog (it asks before replacing an existing file itself), then write the PNG there.
fn save_dialog(png: &[u8]) -> Result<bool, CtlError> {
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileSaveDialog, IFileSaveDialog, SIGDN_FILESYSPATH};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let fail = || CtlError::Failed("ctl.r.saveFailed".into());
    unsafe {
        let d: IFileSaveDialog =
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).map_err(|_| fail())?;
        let name = wide("PNG");
        let spec = wide("*.png");
        let types = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(name.as_ptr()),
            pszSpec: PCWSTR(spec.as_ptr()),
        }];
        let _ = d.SetFileTypes(&types);
        let ext = wide("png");
        let _ = d.SetDefaultExtension(PCWSTR(ext.as_ptr()));
        let file = wide(&format!("S-capture-{}.png", now_ms() as u64 / 1000));
        let _ = d.SetFileName(PCWSTR(file.as_ptr()));
        let owner = GetForegroundWindow();
        if d.Show(Some(owner)).is_err() {
            return Ok(false); // cancelled
        }
        let item = d.GetResult().map_err(|_| fail())?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).map_err(|_| fail())?;
        let path = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        if path.is_empty() {
            return Err(fail());
        }
        std::fs::write(&path, png).map_err(|_| fail())?;
        Ok(true)
    }
}

#[derive(Default)]
pub struct WinOs;

impl Os for WinOs {
    fn displays(&self) -> Displays {
        on_mta(display::displays).unwrap_or(Displays {
            avail: Avail::Unavailable,
            list: Vec::new(),
            pending: None,
        })
    }
    fn set_brightness(&self, display: &str, percent: u8) -> Result<Option<u8>, CtlError> {
        let d = display.to_string();
        on_mta(move || display::set_brightness(&d, percent))
            .unwrap_or(Err(CtlError::Failed("ctl.r.failed".into())))
    }
    fn apply_display(&self, a: &Action) -> Result<Box<dyn FnOnce() + Send>, CtlError> {
        display::apply(a)
    }
    fn network(&self) -> Network {
        on_mta(network::network).unwrap_or(Network {
            connectivity: Connectivity::Unknown,
            adapters: Vec::new(),
            wifi: Wifi {
                avail: Avail::Unavailable,
                reason: None,
                connected: None,
                signal: None,
                networks: Vec::new(),
            },
            radios: Vec::new(),
        })
    }
    fn set_radio(&self, kind: RadioKind, on: bool) -> Result<Option<bool>, CtlError> {
        on_mta(move || network::set_radio(kind, on))
            .unwrap_or(Err(CtlError::Failed("ctl.r.failed".into())))
    }
    fn wifi_connect(&self, ssid: &str) -> Result<(), CtlError> {
        network::wifi_connect(ssid)
    }
    fn wifi_disconnect(&self) -> Result<(), CtlError> {
        network::wifi_disconnect()
    }
    fn devices(&self) -> Devices {
        on_mta(devices::devices).unwrap_or(Devices {
            avail: Avail::Unavailable,
            list: Vec::new(),
        })
    }
    fn power(&self) -> Power {
        power::power()
    }
    fn set_power_plan(&self, guid: &str) -> Result<(), CtlError> {
        power::set_plan(guid)
    }
    fn lock(&self) -> Result<(), CtlError> {
        power::lock()
    }
    fn suspend(&self, hibernate: bool) -> Result<(), CtlError> {
        power::suspend(hibernate)
    }
    fn shutdown(&self, restart: bool, grace_s: u32) -> Result<(), CtlError> {
        power::shutdown(restart, grace_s)
    }
    fn abort_shutdown(&self) -> Result<(), CtlError> {
        power::abort()
    }
    fn windows(&self) -> Vec<WindowRow> {
        wnd::list()
    }
    fn window_fingerprint(&self, key: &s_window::WindowKey) -> Result<String, CtlError> {
        wnd::fingerprint(key)
    }
    fn window_op(&self, key: &s_window::WindowKey, op: WinOp) -> Result<(), CtlError> {
        wnd::op(key, op)
    }
    fn close_window(&self, key: &s_window::WindowKey) -> Result<(), CtlError> {
        wnd::close(key)
    }
    fn clipboard_read(&self) -> Result<Option<String>, CtlError> {
        capture::clipboard_read()
    }
    fn clipboard_write(&self, text: &str) -> Result<(), CtlError> {
        capture::clipboard_write(text)
    }
    fn capture(&self, target: &CaptureTarget) -> Result<Vec<u8>, CtlError> {
        let t = target.clone();
        on_mta(move || capture::capture(&t))
            .unwrap_or(Err(CtlError::Failed("ctl.r.captureFailed".into())))
    }
    fn capture_frame(&self, t: &crate::os::FrameTarget) -> Result<crate::os::Frame, CtlError> {
        let t = t.clone();
        on_mta(move || capture::frame(&t))
            .unwrap_or(Err(CtlError::Failed("ctl.r.captureFailed".into())))
    }
    fn capture_to_clipboard(&self, target: &CaptureTarget) -> Result<(), CtlError> {
        let t = target.clone();
        on_mta(move || capture::capture_to_clipboard(&t))
            .unwrap_or(Err(CtlError::Failed("ctl.r.captureFailed".into())))
    }
    fn open_path(&self, path: &std::path::Path, reveal: bool) -> Result<(), CtlError> {
        let w = wide(&path.to_string_lossy());
        if reveal {
            // select the item in its folder (Explorer's own API; no command line)
            return on_sta(move || unsafe {
                let pidl = ILCreateFromPathW(PCWSTR(w.as_ptr()));
                if pidl.is_null() {
                    return Err(CtlError::NotFound);
                }
                let r = SHOpenFolderAndSelectItems(pidl, None, 0);
                ILFree(Some(pidl));
                r.map_err(|_| CtlError::Failed("ctl.r.openFailed".into()))
            })
            .unwrap_or(Err(CtlError::Failed("ctl.r.openFailed".into())));
        }
        let verb = wide("open");
        let h = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(w.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
        if h.0 as isize > 32 {
            Ok(())
        } else {
            Err(CtlError::Failed("ctl.r.openFailed".into()))
        }
    }
    fn save_png(&self, png: &[u8]) -> Result<bool, CtlError> {
        let data = png.to_vec();
        on_sta(move || save_dialog(&data))
            .unwrap_or(Err(CtlError::Failed("ctl.r.saveFailed".into())))
    }
    fn open_settings(&self, page: SettingsPage) -> Result<(), CtlError> {
        // only the fixed allowlisted literal is passed; nothing from the caller reaches the shell
        let uri = wide(page.uri());
        let verb = wide("open");
        let h = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(uri.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
        if h.0 as isize > 32 {
            Ok(())
        } else {
            Err(CtlError::Failed("ctl.r.settingsFailed".into()))
        }
    }
}
