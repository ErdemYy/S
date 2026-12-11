//! Event queue. WebView2 calls its handlers on the UI thread, sometimes while the host itself is inside a WebView2
//! call; handlers therefore never touch the app state directly — they queue an event and post one window message.
//! Threads (S link, command pipe) use the thread-safe inbox with plain data only.
use s_browser::gateway::{Command, FromS};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_PUMP: u32 = WM_APP + 1;
static HWND_RAW: AtomicIsize = AtomicIsize::new(0);

pub fn set_hwnd(h: HWND) {
    HWND_RAW.store(h.0 as isize, Ordering::SeqCst);
}
fn kick() {
    let h = HWND_RAW.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as _)), WM_PUMP, WPARAM(0), LPARAM(0));
        }
    }
}

pub type TabId = u32;

pub enum Ev {
    EnvCreated(Option<ICoreWebView2Environment>),
    /// a temporary hidden view for profile-wide work (clear data, delete profile)
    ToolView {
        job: u32,
        ctl: Option<ICoreWebView2Controller>,
    },
    Cleared {
        req: u32,
        ok: bool,
    },
    ViewCreated {
        tab: TabId,
        ctl: Option<ICoreWebView2Controller>,
        popup: Option<(
            ICoreWebView2NewWindowRequestedEventArgs,
            ICoreWebView2Deferral,
        )>,
    },
    NavStarting {
        tab: TabId,
        url: String,
    },
    NavCompleted {
        tab: TabId,
        ok: bool,
        status: i32,
    },
    Source {
        tab: TabId,
    },
    Title {
        tab: TabId,
    },
    History {
        tab: TabId,
    },
    Favicon {
        tab: TabId,
    },
    FaviconData {
        tab: TabId,
        png: Option<Vec<u8>>,
    },
    Audio {
        tab: TabId,
    },
    FullScreen {
        tab: TabId,
    },
    ProcessFailed {
        tab: TabId,
        kind: i32,
    },
    CloseRequested {
        tab: TabId,
    },
    NewWindow {
        tab: TabId,
        args: ICoreWebView2NewWindowRequestedEventArgs,
        deferral: ICoreWebView2Deferral,
    },
    Permission {
        tab: TabId,
        args: ICoreWebView2PermissionRequestedEventArgs,
        deferral: ICoreWebView2Deferral,
    },
    ScreenCapture {
        tab: TabId,
        args: ICoreWebView2ScreenCaptureStartingEventArgs,
        deferral: ICoreWebView2Deferral,
    },
    Download {
        tab: TabId,
        args: ICoreWebView2DownloadStartingEventArgs,
        deferral: ICoreWebView2Deferral,
    },
    DlChanged {
        id: i64,
    },
    CertError {
        tab: TabId,
        url: String,
        status: i32,
    },
    Key {
        vk: u32,
    },
    Suspended {
        tab: TabId,
        ok: bool,
    },
    Script {
        req: u32,
        json: String,
    },
    Capture {
        req: u32,
        png: Vec<u8>,
    },
    ProcInfos {
        infos: Option<ICoreWebView2ProcessExtendedInfoCollection>,
        req: Option<u32>,
    },
    ChromeMsg(String),
    ChromeCreated(Option<ICoreWebView2Controller>),
    NewRuntime,
    Remote(Remote),
}

/// Data from other threads.
pub enum Remote {
    Link {
        req: Option<u32>,
        res: Result<FromS, String>,
    },
    Command(Command),
    /// a command whose sender waits for the answer (Phase 26)
    Ask(
        Command,
        std::sync::mpsc::Sender<s_browser::gateway::CmdReply>,
    ),
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
}
static INBOX: Mutex<VecDeque<Remote>> = Mutex::new(VecDeque::new());

/// UI thread only.
pub fn post(e: Ev) {
    QUEUE.with(|q| q.borrow_mut().push_back(e));
    kick();
}
/// Any thread.
pub fn post_remote(r: Remote) {
    if let Ok(mut q) = INBOX.lock()
        && q.len() < 256
    {
        q.push_back(r);
    }
    kick();
}
pub fn next() -> Option<Ev> {
    if let Some(e) = QUEUE.with(|q| q.borrow_mut().pop_front()) {
        return Some(e);
    }
    INBOX.lock().ok()?.pop_front().map(Ev::Remote)
}
pub fn requeue_front(e: Ev) {
    QUEUE.with(|q| q.borrow_mut().push_front(e));
    kick();
}
