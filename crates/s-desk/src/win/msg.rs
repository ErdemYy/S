//! One hidden (never shown) top-level message window on its own thread:
//! - global shortcuts via `RegisterHotKey` (only the registered combinations reach S — no keyboard hook);
//! - power broadcasts (`WM_POWERBROADCAST`), display / work-area / DPI changes;
//! - out-of-context WinEvents for the foreground window (`EVENT_SYSTEM_FOREGROUND`, and location changes of the
//!   foreground *process* only) → fullscreen facts after a short coalescing timer. No DLL is injected anywhere.
use crate::model::*;
use s_island::fullscreen::{Foreground, UserState};
use s_island::keys;
use s_island::settings::{ShortcutAction, ShortcutSettings};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::RegisterPowerSettingNotification;
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, HOT_KEY_MODIFIERS, MAPVK_VK_TO_VSC, MapVirtualKeyExW, RegisterHotKey,
    ToUnicodeEx, UnregisterHotKey,
};
use windows::Win32::UI::Shell::SHQueryUserNotificationState;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::{GUID, PCWSTR, w};

const WM_APP_CMD: u32 = WM_APP + 1;
const FG_TIMER: usize = 7;
const FG_DELAY_MS: u32 = 150;
const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
const EVENT_OBJECT_LOCATIONCHANGE: u32 = 0x800B;
const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
const PBT_APMPOWERSTATUSCHANGE: usize = 0x000A;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;
const SPI_SETWORKAREA: usize = 0x002F;
const ERROR_HOTKEY_ALREADY_REGISTERED: u32 = 1409;
/// GUID_ACDC_POWER_SOURCE / GUID_BATTERY_PERCENTAGE_REMAINING (WinNT.h)
const GUID_ACDC: GUID = GUID::from_u128(0x5d3e9a59_e9d5_4b00_a6bd_ff34ff516548);
const GUID_BATTERY_PCT: GUID = GUID::from_u128(0xa7ad8041_b45a_4cae_87a3_eecbb468a9e1);

pub enum Cmd {
    Hotkeys(Box<ShortcutSettings>, Sender<Vec<HotkeyState>>),
    Watch(bool),
    Stop,
}

struct St {
    sink: Sink,
    hwnd: HWND,
    registered: Vec<i32>,
    watch: bool,
    fg_hook: Option<HWINEVENTHOOK>,
    loc_hook: Option<HWINEVENTHOOK>,
    loc_pid: u32,
    last: Option<ForegroundFacts>,
    queue: Arc<Mutex<VecDeque<Cmd>>>,
}

thread_local! {
    static ST: RefCell<Option<St>> = const { RefCell::new(None) };
}

pub struct Msg {
    hwnd: isize,
    queue: Arc<Mutex<VecDeque<Cmd>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Msg {
    pub fn start(sink: Sink) -> Option<Msg> {
        let queue: Arc<Mutex<VecDeque<Cmd>>> = Arc::default();
        let q = queue.clone();
        let (tx, rx) = channel::<isize>();
        let thread = std::thread::Builder::new()
            .name("s-desk-msg".into())
            .spawn(move || run(sink, q, tx))
            .ok()?;
        let hwnd = rx.recv().ok().filter(|h| *h != 0)?;
        Some(Msg {
            hwnd,
            queue,
            thread: Some(thread),
        })
    }

    pub fn send(&self, c: Cmd) {
        super::lock(&self.queue).push_back(c);
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd as *mut _)),
                WM_APP_CMD,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }

    pub fn stop(mut self) {
        self.send(Cmd::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(sink: Sink, queue: Arc<Mutex<VecDeque<Cmd>>>, ready: Sender<isize>) {
    unsafe {
        let Ok(inst) = GetModuleHandleW(None) else {
            let _ = ready.send(0);
            return;
        };
        let class = w!("S.DeskMessages");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc);
        // hidden top-level window (not message-only: broadcasts such as WM_DISPLAYCHANGE reach top-level windows)
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(inst.into()),
            None,
        ) else {
            let _ = ready.send(0);
            return;
        };
        let h = HANDLE(hwnd.0);
        let p1 = RegisterPowerSettingNotification(h, &GUID_ACDC, DEVICE_NOTIFY_WINDOW_HANDLE).ok();
        let p2 =
            RegisterPowerSettingNotification(h, &GUID_BATTERY_PCT, DEVICE_NOTIFY_WINDOW_HANDLE)
                .ok();
        ST.with(|s| {
            *s.borrow_mut() = Some(St {
                sink,
                hwnd,
                registered: Vec::new(),
                watch: false,
                fg_hook: None,
                loc_hook: None,
                loc_pid: 0,
                last: None,
                queue,
            })
        });
        let _ = ready.send(hwnd.0 as isize);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        ST.with(|s| {
            if let Some(st) = s.borrow_mut().as_mut() {
                for id in st.registered.drain(..) {
                    let _ = UnregisterHotKey(Some(st.hwnd), id);
                }
                unhook(st);
            }
            *s.borrow_mut() = None;
        });
        for p in [p1, p2].into_iter().flatten() {
            let _ = windows::Win32::System::Power::UnregisterPowerSettingNotification(p);
        }
        let _ = DestroyWindow(hwnd);
        let _ = UnregisterClassW(class, Some(inst.into()));
    }
}

fn emit(e: DeskEvent) {
    let sink = ST.with(|s| s.borrow().as_ref().map(|st| st.sink.clone()));
    if let Some(sink) = sink {
        sink(e);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            if let Some(a) = ShortcutAction::from_id(wp.0 as i32) {
                emit(DeskEvent::Hotkey(a));
            }
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            if wp.0 == PBT_APMPOWERSTATUSCHANGE || wp.0 == PBT_POWERSETTINGCHANGE {
                emit(DeskEvent::Power);
            }
            LRESULT(1)
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => {
            emit(DeskEvent::Display);
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            if wp.0 == SPI_SETWORKAREA {
                emit(DeskEvent::Display);
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == FG_TIMER => {
            unsafe {
                let _ = KillTimer(Some(hwnd), FG_TIMER);
            }
            evaluate(false);
            LRESULT(0)
        }
        WM_APP_CMD => {
            commands();
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

fn commands() {
    loop {
        let c = ST.with(|s| {
            s.borrow()
                .as_ref()
                .and_then(|st| super::lock(&st.queue).pop_front())
        });
        let Some(c) = c else { break };
        match c {
            Cmd::Stop => unsafe {
                PostQuitMessage(0);
                return;
            },
            Cmd::Hotkeys(settings, reply) => {
                let _ = reply.send(register(&settings));
            }
            Cmd::Watch(on) => watch(on),
        }
    }
}

/// Does Ctrl+Alt+`vk` (AltGr) type a character on the current keyboard layout? (`ToUnicodeEx` with flag 0x4 does
/// not change the keyboard state.)
fn types_with_altgr(vk: u32) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        let tid = GetWindowThreadProcessId(fg, None);
        let hkl = GetKeyboardLayout(tid);
        let mut ks = [0u8; 256];
        for k in [0x11usize, 0x12, 0xA2, 0xA5] {
            // VK_CONTROL, VK_MENU, VK_LCONTROL, VK_RMENU
            ks[k] = 0x80;
        }
        let sc = MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, Some(hkl));
        let mut buf = [0u16; 8];
        ToUnicodeEx(vk, sc, &ks, &mut buf, 0x4, Some(hkl)) != 0
    }
}

fn register(s: &ShortcutSettings) -> Vec<HotkeyState> {
    let hwnd = ST.with(|st| st.borrow().as_ref().map(|x| x.hwnd));
    let Some(hwnd) = hwnd else {
        return Vec::new();
    };
    ST.with(|st| {
        if let Some(st) = st.borrow_mut().as_mut() {
            for id in st.registered.drain(..) {
                unsafe {
                    let _ = UnregisterHotKey(Some(st.hwnd), id);
                }
            }
        }
    });
    let mut out = Vec::new();
    let mut ok_ids = Vec::new();
    for a in ShortcutAction::ALL {
        let spec = s.spec(a).to_owned();
        let status = if !s.enabled || spec.is_empty() {
            HotkeyStatus::Disabled
        } else {
            match keys::parse(&spec) {
                Err(_) => HotkeyStatus::Invalid,
                Ok(k) if k.is_altgr() && types_with_altgr(k.vk()) => HotkeyStatus::AltGr,
                Ok(k) => match unsafe {
                    RegisterHotKey(Some(hwnd), a.id(), HOT_KEY_MODIFIERS(k.mods()), k.vk())
                } {
                    Ok(()) => {
                        ok_ids.push(a.id());
                        HotkeyStatus::Registered
                    }
                    Err(e) if (e.code().0 as u32 & 0xFFFF) == ERROR_HOTKEY_ALREADY_REGISTERED => {
                        HotkeyStatus::Conflict
                    }
                    Err(_) => HotkeyStatus::Conflict,
                },
            }
        };
        out.push(HotkeyState {
            action: a,
            spec,
            status,
        });
    }
    ST.with(|st| {
        if let Some(st) = st.borrow_mut().as_mut() {
            st.registered = ok_ids;
        }
    });
    out
}

unsafe extern "system" fn win_event(
    _h: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    unsafe {
        if event == EVENT_SYSTEM_FOREGROUND {
            rehook_location();
        } else if event == EVENT_OBJECT_LOCATIONCHANGE
            && (id_object != 0 || hwnd != GetForegroundWindow())
        {
            // only the foreground window itself (OBJID_WINDOW); carets, cursors and children are ignored
            return;
        }
        let me = ST.with(|s| s.borrow().as_ref().map(|st| st.hwnd));
        if let Some(me) = me {
            let _ = SetTimer(Some(me), FG_TIMER, FG_DELAY_MS, None);
        }
    }
}

fn rehook_location() {
    unsafe {
        let fg = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        ST.with(|s| {
            let mut b = s.borrow_mut();
            let Some(st) = b.as_mut() else { return };
            if !st.watch || pid == st.loc_pid {
                return;
            }
            if let Some(h) = st.loc_hook.take() {
                let _ = UnhookWinEvent(h);
            }
            st.loc_pid = pid;
            if pid != 0 && pid != GetCurrentProcessId() {
                let h = SetWinEventHook(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    None,
                    Some(win_event),
                    pid,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
                if !h.is_invalid() {
                    st.loc_hook = Some(h);
                }
            }
        });
    }
}

fn unhook(st: &mut St) {
    unsafe {
        if let Some(h) = st.fg_hook.take() {
            let _ = UnhookWinEvent(h);
        }
        if let Some(h) = st.loc_hook.take() {
            let _ = UnhookWinEvent(h);
        }
    }
    st.loc_pid = 0;
}

fn watch(on: bool) {
    let changed = ST.with(|s| {
        let mut b = s.borrow_mut();
        let Some(st) = b.as_mut() else { return false };
        if st.watch == on {
            return false;
        }
        st.watch = on;
        if on {
            let h = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(win_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            st.fg_hook = (!h.is_invalid()).then_some(h);
        } else {
            unhook(st);
            st.last = None;
        }
        true
    });
    if changed && on {
        rehook_location();
        evaluate(true);
    }
}

const SHELL_CLASSES: [&str; 10] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "MultitaskingViewFrame",
    "ForegroundStaging",
    "LockScreenBackstopFrame",
];

fn exe_name(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows_core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(h);
        r.ok()?;
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        // only the file name leaves this function (never the path)
        full.rsplit(['\\', '/'])
            .next()
            .map(|s| s.to_ascii_lowercase())
    }
}

pub fn facts() -> ForegroundFacts {
    unsafe {
        let state = match SHQueryUserNotificationState() {
            Ok(q) => match q.0 {
                2 => UserState::Busy,
                3 => UserState::D3dFullscreen,
                4 => UserState::Presentation,
                1 | 5..=7 => UserState::Normal,
                _ => UserState::Unknown,
            },
            Err(_) => UserState::Unknown,
        };
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return ForegroundFacts {
                window: None,
                state,
            };
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return ForegroundFacts {
                window: None,
                state,
            };
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(fg, &mut cls);
        let class = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        let own = pid == GetCurrentProcessId();
        ForegroundFacts {
            window: Some(Foreground {
                rect: s_window::geom::Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top),
                shell: SHELL_CLASSES.contains(&class.as_str()),
                own,
                exe: if own { None } else { exe_name(pid) },
            }),
            state,
        }
    }
}

fn evaluate(force: bool) {
    let f = facts();
    let send = ST.with(|s| {
        let mut b = s.borrow_mut();
        let st = b.as_mut()?;
        if !st.watch || (!force && st.last.as_ref() == Some(&f)) {
            return None;
        }
        st.last = Some(f.clone());
        Some(())
    });
    if send.is_some() {
        emit(DeskEvent::Foreground(f));
    }
}
