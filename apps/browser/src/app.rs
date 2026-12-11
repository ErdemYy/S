//! The browser window's state and every decision taken on the UI thread. Rules come from `s-browser`; this file
//! applies them to real WebView2 objects and reports only what the engine confirmed.
use crate::chrome;
use crate::ev::{Ev, Remote, TabId, post};
use crate::link;
use crate::msgs::{Msg, NavAct, Query};
use crate::util::{self, take, wide};
use crate::view::{self, LIVE_HANDLERS, LIVE_VIEWS, Opts, View};
use s_browser::addr::{self, Typed};
use s_browser::download::{self, DlState, Risk};
use s_browser::gateway::{AskTask, Command, FromS, ToS};
use s_browser::memory::{self, Act, Facts};
use s_browser::perm::{Decision, Kind, SessionGrants};
use s_browser::session::{self, Guard, Recovery, Snapshot};
use s_browser::settings::{Settings, Startup, Theme};
use s_browser::store::Store;
use s_browser::tabs::{Life, Tabs};
use s_browser::taskman::{self, Owner, ProcKind, Row};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::result::Result;
use std::sync::atomic::Ordering;
use std::time::Instant;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR};

pub const TIMER_SAVER: usize = 1;
pub const TIMER_SESSION: usize = 2;
pub const TIMER_TASKS: usize = 3;
const NEWTAB: &str = "s-browser://newtab";
const TOOL_TAB: TabId = u32::MAX;

struct Download {
    op: ICoreWebView2DownloadOperation,
    tokens: (i64, i64),
    tab: TabId,
    path: PathBuf,
    file: String,
    origin: String,
    risk: Risk,
    state: DlState,
    received: i64,
    total: Option<i64>,
    can_resume: bool,
    started: i64,
}

struct Pending {
    tab: TabId,
    origin: String,
    kind: Kind,
    args: ICoreWebView2PermissionRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
}

/// Finished downloads of a private window: kept in memory only, gone when the window closes.
#[derive(Default)]
struct DoneList(Vec<(i64, PathBuf, String, String, Risk, i64, i64)>);

impl DoneList {
    fn push(
        &mut self,
        path: PathBuf,
        file: String,
        origin: String,
        risk: Risk,
        started: i64,
        size: i64,
    ) {
        let id = -(self.0.len() as i64) - 1_000_000;
        self.0.push((id, path, file, origin, risk, started, size));
        if self.0.len() > 200 {
            self.0.remove(0);
        }
    }
    fn json(&self) -> Vec<Value> {
        self.0
            .iter()
            .map(|(id, p, f, o, r, s, n)| json!({"id": id, "file": f, "origin": o, "path": p.to_string_lossy(), "state": "completed", "received": n, "total": n, "risk": r, "canResume": false, "started": s, "live": false, "exists": p.exists()}))
            .collect()
    }
    fn path(&self, id: i64) -> Option<PathBuf> {
        self.0.iter().find(|x| x.0 == id).map(|x| x.1.clone())
    }
    fn remove(&mut self, id: Option<i64>) -> usize {
        let before = self.0.len();
        match id {
            Some(i) => self.0.retain(|x| x.0 != i),
            None => self.0.clear(),
        }
        before - self.0.len()
    }
}

enum Job {
    Clear {
        req: u32,
        kinds: i32,
        since: Option<i64>,
    },
    DeleteProfile {
        req: u32,
        name: String,
    },
}

pub struct App {
    hwnd: HWND,
    data: PathBuf,
    profile: String,
    private: bool,
    test: bool,
    /// test mode only (`S_BROWSER_TEST_CLOCK`): Memory Saver time runs this many times faster; 1 otherwise
    clock: i64,
    store: Store,
    settings: Settings,
    names: Option<link::Names>,
    env: Option<ICoreWebView2Environment>,
    chrome_ctl: Option<ICoreWebView2Controller>,
    chrome: Option<ICoreWebView2>,
    ready: bool,
    tabs: Tabs,
    views: HashMap<TabId, View>,
    creating: HashSet<TabId>,
    favicons: HashMap<TabId, String>,
    hidden_since: HashMap<TabId, i64>,
    low_mem: HashSet<TabId>,
    secure: HashMap<TabId, Option<i32>>,
    panes: Vec<TabId>,
    focus_pane: usize,
    rects: Vec<RECT>,
    overlay: bool,
    bare: bool,
    page_fullscreen: bool,
    window_fullscreen: Option<(i32, WINDOWPLACEMENT)>,
    grants: SessionGrants,
    prompts: HashMap<u32, Pending>,
    next_prompt: u32,
    downloads: HashMap<i64, Download>,
    next_private_dl: i64,
    memory_done: DoneList,
    dirty: bool,
    session_dirty: bool,
    recovery: Recovery,
    pending_restore: Option<Snapshot>,
    space: Option<i64>,
    tasks_open: bool,
    cpu_prev: HashMap<u32, (u64, Instant)>,
    jobs: HashMap<u32, Job>,
    next_job: u32,
    link_ok: Option<Value>,
    runtime_version: String,
    new_runtime: bool,
    initial: Option<Command>,
    /// commands that arrived before the saved session was restored and wait for an answer
    asked: Vec<Ask>,
    closing: bool,
}

type Ask = (
    Command,
    std::sync::mpsc::Sender<s_browser::gateway::CmdReply>,
);

fn now() -> i64 {
    s_browser::now_ms()
}

fn is_web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://") || url == "about:blank"
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w.max(0),
        bottom: y + h.max(0),
    }
}

impl App {
    pub fn new(
        hwnd: HWND,
        data: PathBuf,
        profile: String,
        private: bool,
        test: bool,
        names: Option<link::Names>,
        initial: Option<Command>,
    ) -> Result<App, String> {
        std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
        // a private window reads the profile's settings and bookmarks but writes no history, session or downloads
        let store =
            Store::open(&data.join("browser.db"), &profile).map_err(|e| e.key().to_string())?;
        let settings = store.settings();
        let (recovery, guard) = if private {
            (Recovery::Clean, Guard::default())
        } else {
            Guard::start(session::read_json(
                &data.join(format!("guard-{profile}.json")),
                4096,
            ))
        };
        if !private {
            let _ = session::write_atomic(
                &data.join(format!("guard-{profile}.json")),
                &serde_json::to_vec(&guard).unwrap_or_default(),
            );
            let _ = store.dl_mark_interrupted();
            if settings.history {
                let _ = store.prune_history(settings.history_days);
            }
        }
        let snapshot = if private {
            None
        } else {
            session::read_json::<Snapshot>(
                &data.join(format!("session-{profile}.json")),
                8 * 1024 * 1024,
            )
            .and_then(Snapshot::sanitized)
        };
        Ok(App {
            hwnd,
            data,
            profile,
            private,
            test,
            clock: if test { util::test_clock() } else { 1 },
            store,
            settings,
            names,
            env: None,
            chrome_ctl: None,
            chrome: None,
            ready: false,
            tabs: Tabs::new(),
            views: HashMap::new(),
            creating: HashSet::new(),
            favicons: HashMap::new(),
            hidden_since: HashMap::new(),
            low_mem: HashSet::new(),
            secure: HashMap::new(),
            panes: vec![],
            focus_pane: 0,
            rects: vec![],
            overlay: false,
            bare: false,
            page_fullscreen: false,
            window_fullscreen: None,
            grants: SessionGrants::default(),
            prompts: HashMap::new(),
            next_prompt: 1,
            downloads: HashMap::new(),
            next_private_dl: -1,
            memory_done: DoneList::default(),
            dirty: true,
            session_dirty: false,
            recovery,
            pending_restore: snapshot,
            space: None,
            tasks_open: false,
            cpu_prev: HashMap::new(),
            jobs: HashMap::new(),
            next_job: 1,
            link_ok: None,
            runtime_version: String::new(),
            new_runtime: false,
            initial,
            asked: vec![],
            closing: false,
        })
    }

    fn dark(&self) -> bool {
        match self.settings.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::System => crate::system_dark(),
        }
    }

    fn opts(&self) -> Opts {
        Opts {
            profile: if self.private {
                "private".into()
            } else {
                self.profile.clone()
            },
            private: self.private,
            devtools: self.settings.devtools,
            smart_screen: self.settings.smart_screen,
            tracking: self.settings.tracking.engine(),
            dark: self.dark(),
        }
    }

    // ── engine start ──

    pub fn start(&mut self) -> Result<(), String> {
        let udf = self.data.join("EBWebView");
        let opts = CoreWebView2EnvironmentOptions::default();
        let mut args: Vec<String> = vec![];
        if let Some(p) = util::test_port(self.test) {
            args.push(format!("--remote-debugging-port={p}"));
        }
        if !self.settings.gpu {
            args.push("--disable-gpu".into());
        }
        unsafe {
            opts.set_additional_browser_arguments(args.join(" "));
            opts.set_language(if self.settings.lang == s_browser::settings::Lang::Tr {
                "tr".into()
            } else {
                "en-US".into()
            });
            opts.set_are_browser_extensions_enabled(false);
            opts.set_enable_tracking_prevention(true);
            // stable WebView2 Runtime only (no preview channels)
            opts.set_release_channels(COREWEBVIEW2_RELEASE_CHANNELS_STABLE);
        }
        let opts: ICoreWebView2EnvironmentOptions = opts.into();
        let udf_w = wide(&udf.to_string_lossy());
        let h = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|res, env| {
            post(Ev::EnvCreated(if res.is_ok() { env } else { None }));
            Ok(())
        }));
        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(udf_w.as_ptr()),
                &opts,
                &h,
            )
        }
        .map_err(|e| format!("{e:?}"))
    }

    fn on_env(&mut self, env: Option<ICoreWebView2Environment>) {
        let Some(env) = env else {
            crate::fatal("WebView2 Runtime");
            return;
        };
        self.runtime_version = take(|p| unsafe { env.BrowserVersionString(p) });
        let mut t = 0i64;
        unsafe {
            let _ = env.add_NewBrowserVersionAvailable(
                &NewBrowserVersionAvailableEventHandler::create(Box::new(|_, _| {
                    post(Ev::NewRuntime);
                    Ok(())
                })),
                &mut t,
            );
        }
        if chrome::create(&env, self.hwnd).is_err() {
            crate::fatal("chrome");
        }
        self.env = Some(env);
    }

    fn on_chrome(&mut self, ctl: Option<ICoreWebView2Controller>) {
        let (Some(ctl), Some(env)) = (ctl, self.env.clone()) else {
            crate::fatal("chrome");
            return;
        };
        match chrome::setup(&env, &ctl, self.test, self.dark()) {
            Ok(wv) => {
                unsafe {
                    let _ = ctl.SetBounds(self.client());
                    let _ = ctl.SetIsVisible(true);
                }
                self.chrome = Some(wv);
                self.chrome_ctl = Some(ctl);
            }
            Err(_) => crate::fatal("chrome"),
        }
    }

    fn client(&self) -> RECT {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        r
    }

    pub fn resized(&mut self) {
        if let Some(c) = &self.chrome_ctl {
            unsafe {
                let _ = c.SetBounds(self.client());
            }
        }
        self.apply_layout();
    }

    /// Windows switched between light and dark: only matters when the theme follows the system.
    pub fn theme_changed(&mut self) {
        if self.settings.theme == Theme::System {
            self.send(json!({"t": "systemTheme", "dark": crate::system_dark()}));
        }
    }

    pub fn moved(&self) {
        for c in self
            .views
            .values()
            .map(|v| &v.ctl)
            .chain(self.chrome_ctl.iter())
        {
            unsafe {
                let _ = c.NotifyParentWindowPositionChanged();
            }
        }
    }

    /// When the interface finished loading: settings, recovery and the first tab.
    fn on_ready(&mut self) {
        self.ready = true;
        self.send_settings();
        let restore = !self.private
            && (self.settings.startup == Startup::Restore || self.recovery == Recovery::Crashed)
            && self.recovery != Recovery::Loop;
        if let Some(snap) = self.pending_restore.take() {
            if restore && !snap.tabs.is_empty() {
                self.restore(&snap, None);
            } else if self.recovery == Recovery::Loop && !snap.tabs.is_empty() {
                let last = snap
                    .active
                    .and_then(|i| snap.tabs.get(i))
                    .map(|t| addr::redact(&t.url));
                self.send(
                    json!({"t": "recovery", "kind": "loop", "tabs": snap.tabs.len(), "last": last}),
                );
                self.pending_restore = Some(snap);
            }
        }
        if self.recovery == Recovery::Crashed && restore {
            self.send(json!({"t": "notice", "key": "brw.rec.crashed"}));
        }
        if self.tabs.tabs.is_empty() {
            let _ = self.new_tab(NEWTAB, true, None);
        }
        if let Some(c) = self.initial.take() {
            self.command(c);
        }
        for (c, tx) in std::mem::take(&mut self.asked) {
            self.ask(c, tx);
        }
        if self.settings.s_link {
            self.link_hello();
        }
        self.dirty = true;
        unsafe {
            SetTimer(
                Some(self.hwnd),
                TIMER_SAVER,
                if self.clock > 1 { 500 } else { 30_000 },
                None,
            );
        }
    }

    fn restore(&mut self, snap: &Snapshot, skip: Option<usize>) {
        let t = snap.restore(skip);
        if !self.settings.saver.lazy_restore {
            // the user asked for eager restore: every tab still loads only when the engine view is created below
        }
        self.tabs = t;
        self.settings.layout = snap.layout;
        if let Some(a) = self.tabs.active {
            self.show_tab(a);
        }
        if !self.settings.saver.lazy_restore {
            let ids: Vec<TabId> = self.tabs.tabs.iter().map(|t| t.id).collect();
            for id in ids {
                self.ensure_view(id, None);
            }
        }
    }

    // ── messages to the interface ──

    fn send(&self, v: Value) {
        if let Some(c) = &self.chrome {
            chrome::send(c, &v);
        }
    }

    fn reply(&self, id: u32, r: Result<Value, String>) {
        match r {
            Ok(data) => self.send(json!({"t": "reply", "id": id, "ok": true, "data": data})),
            Err(e) => self.send(json!({"t": "reply", "id": id, "ok": false, "err": e})),
        }
    }

    fn send_settings(&self) {
        let profiles = self.store.profiles().unwrap_or_default();
        self.send(json!({
            "t": "settings",
            "value": self.settings,
            "profile": self.profile,
            "private": self.private,
            "profiles": profiles,
            "version": env!("CARGO_PKG_VERSION"),
            "runtime": self.runtime_version,
            "test": self.test,
            "systemDark": crate::system_dark(),
            "downloadDir": self.download_dir().to_string_lossy(),
            "engines": s_browser::addr::Engine::ALL,
        }));
    }

    pub fn flush(&mut self) {
        if self.dirty && self.ready {
            self.dirty = false;
            self.send(self.state());
        }
        if self.session_dirty && !self.private {
            self.session_dirty = false;
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_SESSION, 1500, None);
            }
        }
    }

    fn touch(&mut self) {
        self.dirty = true;
        self.session_dirty = true;
    }

    fn state(&self) -> Value {
        let active = self.tabs.active;
        let tabs: Vec<Value> = self
            .tabs
            .tabs
            .iter()
            .map(|t| {
                let v = self.views.get(&t.id);
                let (back, fwd) = v.map(View::can).unwrap_or((false, false));
                json!({
                    "id": t.id, "url": t.url, "title": t.title, "life": t.life, "pinned": t.pinned,
                    "group": t.group, "space": t.space, "muted": t.muted, "audible": t.audible,
                    "capturing": t.capturing, "downloading": t.downloading, "keepAwake": t.keep_awake,
                    "loading": t.loading, "back": back, "fwd": fwd, "loaded": t.loaded,
                    "cert": self.secure.get(&t.id).copied().flatten(),
                    "internal": addr::internal_page(&t.url),
                    "lowMemory": self.low_mem.contains(&t.id),
                })
            })
            .collect();
        let shown = active
            .and_then(|a| self.tabs.get(a))
            .and_then(|t| addr::show(&t.url));
        json!({
            "t": "state",
            "tabs": tabs,
            "groups": self.tabs.groups,
            "active": active,
            "panes": self.panes,
            "focusPane": self.focus_pane,
            "shown": shown,
            "closed": self.tabs.closed.len(),
            "space": self.space,
            "fullscreen": self.page_fullscreen || self.window_fullscreen.is_some(),
            "link": self.link_ok,
            "newRuntime": self.new_runtime,
            "live": {"views": LIVE_VIEWS.load(Ordering::SeqCst), "handlers": LIVE_HANDLERS.load(Ordering::SeqCst), "downloads": self.downloads.len()},
        })
    }

    // ── tabs ──

    fn new_tab(&mut self, url: &str, activate: bool, after: Option<TabId>) -> Option<TabId> {
        let id = match self.tabs.open(url, "", after) {
            Ok(i) => i,
            Err(_) => {
                self.send(json!({"t": "notice", "key": "brw.err.tabLimit"}));
                return None;
            }
        };
        if let Some(t) = self.tabs.get_mut(id) {
            t.space = self.space;
        }
        if activate {
            self.show_tab(id);
        }
        self.touch();
        Some(id)
    }

    /// Makes `id` the active tab in the focused pane; creates its engine view on first show.
    fn show_tab(&mut self, id: TabId) {
        if self.tabs.get(id).is_none() {
            return;
        }
        let _ = self.tabs.activate(id);
        if self.panes.len() == 2 {
            if !self.panes.contains(&id) {
                let i = self.focus_pane.min(1);
                self.panes[i] = id;
            } else {
                self.focus_pane = self.panes.iter().position(|p| *p == id).unwrap_or(0);
            }
        } else {
            self.panes = vec![id];
        }
        self.hidden_since.remove(&id);
        if let Some(t) = self.tabs.get(id)
            && is_web(&t.url)
        {
            self.ensure_view(id, None);
        }
        self.apply_layout();
        self.touch();
    }

    fn ensure_view(
        &mut self,
        id: TabId,
        popup: Option<(
            ICoreWebView2NewWindowRequestedEventArgs,
            ICoreWebView2Deferral,
        )>,
    ) {
        if self.views.contains_key(&id) || self.creating.contains(&id) {
            return;
        }
        let Some(env) = self.env.clone() else { return };
        self.creating.insert(id);
        if let Some(t) = self.tabs.get_mut(id)
            && t.life == Life::Discarded
            && t.loaded
        {
            t.life = Life::Restoring;
        }
        if view::create(&env, self.hwnd, id, &self.opts(), popup).is_err() {
            self.creating.remove(&id);
        }
    }

    fn on_view(
        &mut self,
        tab: TabId,
        ctl: Option<ICoreWebView2Controller>,
        popup: Option<(
            ICoreWebView2NewWindowRequestedEventArgs,
            ICoreWebView2Deferral,
        )>,
    ) {
        self.creating.remove(&tab);
        let Some(ctl) = ctl else {
            if let Some((_, d)) = popup {
                unsafe {
                    let _ = d.Complete();
                }
            }
            return;
        };
        if tab == TOOL_TAB {
            return;
        }
        // the tab was closed while its view was being created
        let Some(url) = self.tabs.get(tab).map(|t| t.url.clone()) else {
            unsafe {
                let _ = ctl.Close();
            }
            if let Some((_, d)) = popup {
                unsafe {
                    let _ = d.Complete();
                }
            }
            return;
        };
        let v = match view::attach(tab, ctl.clone(), &self.opts()) {
            Ok(v) => v,
            Err(_) => {
                unsafe {
                    let _ = ctl.Close();
                }
                return;
            }
        };
        let muted = self.tabs.get(tab).is_some_and(|t| t.muted);
        v.set_muted(muted);
        match popup {
            Some((args, d)) => unsafe {
                let _ = args.SetNewWindow(&v.wv);
                let _ = d.Complete();
            },
            None => v.navigate(&url),
        }
        self.views.insert(tab, v);
        if let Some(t) = self.tabs.get_mut(tab) {
            t.life = Life::Background;
            t.loaded = true;
            t.loading = true;
        }
        self.apply_layout();
        self.touch();
    }

    /// Puts views into the content rectangles; every other view is hidden.
    fn apply_layout(&mut self) {
        let shown: Vec<TabId> = if self.overlay {
            vec![]
        } else {
            self.panes.clone()
        };
        let rects = if self.page_fullscreen {
            vec![self.client()]
        } else {
            self.rects.clone()
        };
        let mut visible = HashSet::new();
        for (i, id) in shown.iter().enumerate() {
            if let (Some(v), Some(r)) = (self.views.get_mut(id), rects.get(i)) {
                v.set_bounds(*r);
                v.show(true);
                visible.insert(*id);
            }
        }
        let now = now();
        let ids: Vec<TabId> = self.views.keys().copied().collect();
        for id in ids {
            let on = visible.contains(&id);
            if let Some(v) = self.views.get_mut(&id) {
                v.show(on);
            }
            if on {
                if self.low_mem.remove(&id)
                    && let Some(v) = self.views.get(&id)
                {
                    v.low_memory(false);
                }
                if let Some(t) = self.tabs.get_mut(id) {
                    // the engine resumes a suspended view when it becomes visible
                    t.life = Life::Active;
                }
                self.hidden_since.remove(&id);
            } else if let Some(t) = self.tabs.get_mut(id) {
                if matches!(t.life, Life::Active) {
                    t.life = Life::Background;
                }
                self.hidden_since.entry(id).or_insert(now);
            }
        }
    }

    fn close_tab(&mut self, id: TabId) {
        if self.tabs.get(id).is_none() {
            return;
        }
        let next = self.tabs.close(id, !self.private).ok().flatten();
        self.drop_view(id);
        self.favicons.remove(&id);
        self.secure.remove(&id);
        self.panes.retain(|p| *p != id);
        if self.panes.len() == 1 && self.focus_pane > 0 {
            self.focus_pane = 0;
        }
        if self.tabs.tabs.is_empty() {
            let _ = self.new_tab(NEWTAB, true, None);
        } else if let Some(n) =
            next.filter(|_| self.panes.is_empty() || !self.panes.contains(&n_or(next)))
        {
            self.show_tab(n);
        } else if self.panes.is_empty()
            && let Some(a) = self.tabs.tabs.first().map(|t| t.id)
        {
            self.show_tab(a);
        }
        self.apply_layout();
        self.touch();
    }

    fn drop_view(&mut self, id: TabId) {
        self.creating.remove(&id);
        self.low_mem.remove(&id);
        self.hidden_since.remove(&id);
        if let Some(v) = self.views.remove(&id) {
            v.close();
        }
    }

    /// Discard: the engine view is closed; address and title stay.
    fn discard(&mut self, id: TabId) {
        if self.panes.contains(&id) {
            return;
        }
        self.drop_view(id);
        if let Some(t) = self.tabs.get_mut(id) {
            t.life = Life::Discarded;
            t.audible = false;
            t.loading = false;
        }
        self.touch();
    }

    fn sleep(&mut self, id: TabId) {
        if self.panes.contains(&id) {
            return;
        }
        if let Some(v) = self.views.get(&id) {
            if self.low_mem.remove(&id) {
                v.low_memory(false);
            }
            v.try_suspend(id);
        }
    }

    fn navigate_active(&mut self, input: &str, new_tab: bool) {
        let t = addr::resolve(input, self.settings.engine);
        let url = match t {
            Typed::Go(u) | Typed::Search(u) => u,
            Typed::Internal(p) => format!("{}://{p}", addr::INTERNAL_SCHEME),
            Typed::Refused(k) => {
                self.send(json!({"t": "notice", "key": k}));
                return;
            }
        };
        let target = if new_tab { None } else { self.tabs.active };
        match target {
            Some(id) => self.load(id, &url),
            None => {
                if let Some(id) = self.new_tab(&url, true, None) {
                    self.load(id, &url);
                }
            }
        }
    }

    /// Points a tab at `url`: internal pages drop the engine view, web addresses get one.
    fn load(&mut self, id: TabId, url: &str) {
        let internal = addr::internal_page(url).is_some();
        // the tab's address is written before the engine navigates: only an address the policy allows may be written
        if !internal && addr::nav_policy(url) != addr::Nav::Allow {
            self.send(json!({"t": "notice", "key": "brw.err.scheme"}));
            return;
        }
        if let Some(t) = self.tabs.get_mut(id) {
            t.url = url.to_string();
            if internal {
                t.title = String::new();
            }
        }
        if internal {
            self.drop_view(id);
            if let Some(t) = self.tabs.get_mut(id) {
                t.life = Life::Discarded;
            }
        } else if let Some(v) = self.views.get(&id) {
            v.navigate(url);
        } else {
            self.ensure_view(id, None);
        }
        self.apply_layout();
        self.touch();
    }

    fn nav(&mut self, act: NavAct) {
        let Some(id) = self.tabs.active else { return };
        if act == NavAct::Home {
            self.load(id, NEWTAB);
            return;
        }
        let crashed = self.tabs.get(id).is_some_and(|t| t.life == Life::Crashed);
        if crashed && matches!(act, NavAct::Reload | NavAct::HardReload) {
            let url = self.tabs.get(id).map(|t| t.url.clone()).unwrap_or_default();
            self.drop_view(id);
            if let Some(t) = self.tabs.get_mut(id) {
                t.life = Life::Discarded;
            }
            self.load(id, &url);
            return;
        }
        let Some(v) = self.views.get(&id) else {
            if matches!(act, NavAct::Reload | NavAct::HardReload) {
                self.ensure_view(id, None);
            }
            return;
        };
        unsafe {
            let _ = match act {
                NavAct::Back => v.wv.GoBack(),
                NavAct::Forward => v.wv.GoForward(),
                NavAct::Reload => v.wv.Reload(),
                NavAct::HardReload => {
                    // bypasses the cache through the engine's DevTools protocol method (no remote port involved)
                    let m = wide("Page.reload");
                    let p = wide(r#"{"ignoreCache":true}"#);
                    v.wv.CallDevToolsProtocolMethod(PCWSTR(m.as_ptr()), PCWSTR(p.as_ptr()), None)
                }
                NavAct::Stop => v.wv.Stop(),
                NavAct::Home => Ok(()),
            };
        }
    }

    // ── events ──

    pub fn handle(&mut self, e: Ev) {
        match e {
            Ev::EnvCreated(env) => self.on_env(env),
            Ev::ChromeCreated(c) => self.on_chrome(c),
            Ev::ViewCreated { tab, ctl, popup } => self.on_view(tab, ctl, popup),
            Ev::ToolView { job, ctl } => self.on_tool(job, ctl),
            Ev::Cleared { req, ok } => self.reply(
                req,
                if ok {
                    Ok(json!(true))
                } else {
                    Err("brw.err.clear".into())
                },
            ),
            Ev::ChromeMsg(s) => self.on_msg(&s),
            Ev::NavStarting { tab, url } => {
                if let Some(t) = self.tabs.get_mut(tab) {
                    t.loading = true;
                    if addr::origin(&url) != addr::origin(&t.url) {
                        t.capturing = false;
                    }
                }
                self.secure.remove(&tab);
                self.dirty = true;
            }
            Ev::NavCompleted { tab, ok, status } => {
                if let Some(t) = self.tabs.get_mut(tab) {
                    t.loading = false;
                }
                if !ok && status != 0 {
                    self.secure.entry(tab).or_insert(Some(status));
                }
                self.refresh_tab(tab);
                self.record_visit(tab);
            }
            Ev::Source { tab } | Ev::History { tab } => self.refresh_tab(tab),
            Ev::Title { tab } => {
                self.refresh_tab(tab);
                if !self.private
                    && self.settings.history
                    && let Some(t) = self.tabs.get(tab)
                    && t.url.starts_with("http")
                {
                    let _ = self.store.set_visit_title(&addr::redact(&t.url), &t.title);
                }
            }
            Ev::Favicon { tab } => {
                if let Some(v) = self.views.get(&tab) {
                    view::favicon(&v.wv, move |png| post(Ev::FaviconData { tab, png }));
                }
            }
            Ev::FaviconData { tab, png } => {
                let data = png
                    .filter(|p| p.len() <= 64 * 1024)
                    .map(|p| format!("data:image/png;base64,{}", util::b64(&p)));
                match &data {
                    Some(d) => self.favicons.insert(tab, d.clone()),
                    None => self.favicons.remove(&tab),
                };
                self.send(json!({"t": "favicon", "id": tab, "data": data}));
            }
            Ev::Audio { tab } => {
                let a = self.views.get(&tab).is_some_and(View::audible);
                if let Some(t) = self.tabs.get_mut(tab) {
                    t.audible = a;
                }
                self.dirty = true;
            }
            Ev::FullScreen { tab } => {
                let fs = self.views.get(&tab).is_some_and(View::fullscreen);
                self.page_fullscreen = fs;
                self.set_window_fullscreen(fs);
            }
            Ev::ProcessFailed { tab, kind } => self.on_process_failed(tab, kind),
            Ev::CloseRequested { tab } => self.close_tab(tab),
            Ev::NewWindow {
                tab,
                args,
                deferral,
            } => self.on_new_window(tab, args, deferral),
            Ev::Permission {
                tab,
                args,
                deferral,
            } => self.on_permission(tab, args, deferral),
            Ev::ScreenCapture {
                tab,
                args,
                deferral,
            } => {
                let origin = self
                    .tabs
                    .get(tab)
                    .and_then(|t| addr::origin(&t.url))
                    .unwrap_or_default();
                let blocked = self.decision(&origin, Kind::ScreenCapture) == Decision::Block;
                unsafe {
                    let _ = args.SetCancel(blocked);
                    let _ = deferral.Complete();
                }
                if !blocked && let Some(t) = self.tabs.get_mut(tab) {
                    t.capturing = true;
                }
                self.dirty = true;
            }
            Ev::Download {
                tab,
                args,
                deferral,
            } => self.on_download(tab, args, deferral),
            Ev::DlChanged { id } => self.on_dl_changed(id),
            Ev::CertError { tab, url, status } => {
                self.secure.insert(tab, Some(status));
                self.send(json!({"t": "cert", "id": tab, "host": addr::show(&url).map(|s| s.host), "status": status}));
                self.dirty = true;
            }
            Ev::Key { vk } => self.on_key(vk),
            Ev::Suspended { tab, ok } => {
                let really = ok && self.views.get(&tab).is_some_and(View::suspended);
                if really
                    && !self.panes.contains(&tab)
                    && let Some(t) = self.tabs.get_mut(tab)
                {
                    t.life = Life::Sleeping;
                }
                self.dirty = true;
            }
            Ev::Script { req, json } => {
                let text: String = serde_json::from_str(&json).unwrap_or_default();
                self.reply(
                    req,
                    Ok(json!({"text": text, "chars": text.chars().count()})),
                );
            }
            Ev::Capture { req, png } => self.on_capture(req, png),
            Ev::ProcInfos { infos, req } => self.on_procs(infos, req),
            Ev::NewRuntime => {
                self.new_runtime = true;
                self.dirty = true;
            }
            Ev::Remote(r) => match r {
                Remote::Link { req, res } => self.on_link(req, res),
                Remote::Command(c) => self.command(c),
                Remote::Ask(c, tx) => self.ask(c, tx),
            },
        }
    }

    fn refresh_tab(&mut self, tab: TabId) {
        let Some(v) = self.views.get(&tab) else {
            return;
        };
        let (url, title, audible) = (v.url(), v.title(), v.audible());
        if let Some(t) = self.tabs.get_mut(tab) {
            if !url.is_empty() {
                t.url = url;
            }
            t.title = s_browser::clean_text(&title, 300);
            t.audible = audible;
        }
        if self.tabs.active == Some(tab) {
            self.set_title();
        }
        self.touch();
    }

    fn set_title(&self) {
        let t = self
            .tabs
            .active
            .and_then(|a| self.tabs.get(a))
            .map(|t| t.title.clone())
            .unwrap_or_default();
        let suffix = if self.private {
            "S Browser · InPrivate"
        } else {
            "S Browser"
        };
        let s = if t.is_empty() {
            suffix.to_string()
        } else {
            format!("{t} — {suffix}")
        };
        let w = wide(&s);
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(w.as_ptr()));
        }
    }

    fn record_visit(&mut self, tab: TabId) {
        if self.private || !self.settings.history {
            return;
        }
        if let Some(t) = self.tabs.get(tab)
            && t.url.starts_with("http")
        {
            let _ = self
                .store
                .add_visit(&addr::redact(&t.url), &t.title, t.space);
        }
    }

    fn on_process_failed(&mut self, tab: TabId, kind: i32) {
        match kind {
            // the engine's browser process ended: every view is gone
            0 => {
                let ids: Vec<TabId> = self.views.keys().copied().collect();
                for id in ids {
                    self.drop_view(id);
                    if let Some(t) = self.tabs.get_mut(id) {
                        t.life = Life::Crashed;
                    }
                }
                self.send(json!({"t": "notice", "key": "brw.rec.engine"}));
            }
            1 | 2 => {
                if let Some(t) = self.tabs.get_mut(tab) {
                    t.life = Life::Crashed;
                    t.crashes += 1;
                    t.loading = false;
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn decision(&self, origin: &str, k: Kind) -> Decision {
        if let Some(d) = self.grants.get(origin, k) {
            return d;
        }
        if !self.private
            && let Ok(Some(d)) = self.store.perm(origin, k)
        {
            return d;
        }
        k.default_decision()
    }

    fn on_new_window(
        &mut self,
        tab: TabId,
        args: ICoreWebView2NewWindowRequestedEventArgs,
        d: ICoreWebView2Deferral,
    ) {
        let uri = take(|p| unsafe { args.Uri(p) });
        let user = crate::util::get_bool(|b| unsafe { args.IsUserInitiated(b) });
        let opener = self
            .tabs
            .get(tab)
            .and_then(|t| addr::origin(&t.url))
            .unwrap_or_default();
        let allowed = addr::nav_policy(&uri) != addr::Nav::Block
            && (user || self.decision(&opener, Kind::Popups) == Decision::Allow)
            && self.tabs.tabs.len() < s_browser::tabs::MAX_TABS;
        if !allowed {
            unsafe {
                let _ = d.Complete();
            }
            if addr::nav_policy(&uri) != addr::Nav::Block && !user {
                self.send(json!({"t": "popupBlocked", "id": tab, "origin": opener}));
            }
            return;
        }
        // one new tab with the opener relation kept (sign-in windows); the view is created by the central policy
        let Some(id) = self.new_tab(
            if uri.is_empty() { "about:blank" } else { &uri },
            user,
            Some(tab),
        ) else {
            unsafe {
                let _ = d.Complete();
            }
            return;
        };
        self.ensure_view(id, Some((args, d)));
    }

    fn on_permission(
        &mut self,
        tab: TabId,
        args: ICoreWebView2PermissionRequestedEventArgs,
        d: ICoreWebView2Deferral,
    ) {
        let uri = take(|p| unsafe { args.Uri(p) });
        let mut k = COREWEBVIEW2_PERMISSION_KIND(0);
        unsafe {
            let _ = args.PermissionKind(&mut k);
            // S Browser's store is the single source of truth; the engine keeps nothing for the profile
            if let Ok(a3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                let _ = a3.SetSavesInProfile(false);
            }
        }
        let (Some(kind), Some(origin)) = (Kind::from_engine(k.0), addr::origin(&uri)) else {
            unsafe {
                let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                let _ = d.Complete();
            }
            return;
        };
        match self.decision(&origin, kind) {
            Decision::Engine => unsafe {
                let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
                let _ = d.Complete();
            },
            Decision::Allow => {
                self.grant(tab, kind);
                unsafe {
                    let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                    let _ = d.Complete();
                }
            }
            Decision::Block => unsafe {
                let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY);
                let _ = d.Complete();
            },
            Decision::Ask => {
                let id = self.next_prompt;
                self.next_prompt += 1;
                self.send(json!({"t": "prompt", "id": id, "tab": tab, "kind": kind.key(), "origin": origin, "host": addr::show(&origin).map(|s| s.host), "private": self.private}));
                self.prompts.insert(
                    id,
                    Pending {
                        tab,
                        origin,
                        kind,
                        args,
                        deferral: d,
                    },
                );
                if self.prompts.len() > 32 {
                    // a page flooding requests: the oldest are denied
                    let oldest = *self.prompts.keys().min().unwrap_or(&id);
                    self.answer(oldest, false, false);
                }
            }
        }
    }

    fn grant(&mut self, tab: TabId, kind: Kind) {
        if matches!(kind, Kind::Camera | Kind::Microphone)
            && let Some(t) = self.tabs.get_mut(tab)
        {
            t.capturing = true;
        }
    }

    fn answer(&mut self, id: u32, allow: bool, remember: bool) {
        let Some(p) = self.prompts.remove(&id) else {
            return;
        };
        let d = if allow {
            Decision::Allow
        } else {
            Decision::Block
        };
        if remember && !self.private {
            let _ = self.store.set_perm(&p.origin, p.kind, Some(d));
        } else {
            self.grants.set(&p.origin, p.kind, d);
        }
        if allow {
            self.grant(p.tab, p.kind);
        }
        unsafe {
            let _ = p.args.SetState(if allow {
                COREWEBVIEW2_PERMISSION_STATE_ALLOW
            } else {
                COREWEBVIEW2_PERMISSION_STATE_DENY
            });
            let _ = p.deferral.Complete();
        }
        self.dirty = true;
    }

    // ── downloads ──

    fn download_dir(&self) -> PathBuf {
        if self.settings.download_dir.is_empty() {
            if self.test {
                // isolated test mode never writes into the user's Downloads folder
                return self.data.join("downloads");
            }
            util::downloads_dir()
        } else {
            PathBuf::from(&self.settings.download_dir)
        }
    }

    fn on_download(
        &mut self,
        tab: TabId,
        args: ICoreWebView2DownloadStartingEventArgs,
        d: ICoreWebView2Deferral,
    ) {
        let done = |cancel: bool| unsafe {
            if cancel {
                let _ = args.SetCancel(true);
            }
            let _ = d.Complete();
        };
        let Ok(op) = (unsafe { args.DownloadOperation() }) else {
            return done(true);
        };
        let proposed = take(|p| unsafe { args.ResultFilePath(p) });
        let uri = take(|p| unsafe { op.Uri(p) });
        let name = Path::new(&proposed)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "download".into());
        let dir = self.download_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = if self.settings.ask_download_folder {
            match crate::dialogs::save(self.hwnd, &dir, &download::sanitize_name(&name), None) {
                Some(p) => p,
                None => return done(true),
            }
        } else {
            match download::unique_path(&dir, &name, |p| p.exists()) {
                Some(p) if download::inside(&dir, &p) => p,
                _ => return done(true),
            }
        };
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let w = wide(&path.to_string_lossy());
        unsafe {
            if args.SetResultFilePath(PCWSTR(w.as_ptr())).is_err() {
                return done(true);
            }
        }
        let origin = addr::origin(&uri).unwrap_or_default();
        let risk = download::risk(&file);
        let id = if self.private {
            self.next_private_dl -= 1;
            self.next_private_dl
        } else {
            match self
                .store
                .dl_add(&origin, &file, &path.to_string_lossy(), risk_key(risk))
            {
                Ok(i) => i,
                Err(_) => return done(true),
            }
        };
        let (mut t1, mut t2) = (0i64, 0i64);
        unsafe {
            let _ = op.add_BytesReceivedChanged(
                &BytesReceivedChangedEventHandler::create(Box::new(move |_, _| {
                    post(Ev::DlChanged { id });
                    Ok(())
                })),
                &mut t1,
            );
            let _ = op.add_StateChanged(
                &StateChangedEventHandler::create(Box::new(move |_, _| {
                    post(Ev::DlChanged { id });
                    Ok(())
                })),
                &mut t2,
            );
        }
        LIVE_HANDLERS.fetch_add(2, Ordering::SeqCst);
        self.downloads.insert(
            id,
            Download {
                op,
                tokens: (t1, t2),
                tab,
                path,
                file,
                origin,
                risk,
                state: DlState::InProgress,
                received: 0,
                total: None,
                can_resume: false,
                started: now(),
            },
        );
        if let Some(t) = self.tabs.get_mut(tab) {
            t.downloading += 1;
        }
        done(false);
        self.send(json!({"t": "downloadStarted", "id": id}));
        self.push_downloads();
    }

    fn on_dl_changed(&mut self, id: i64) {
        let Some(dl) = self.downloads.get_mut(&id) else {
            return;
        };
        let mut st = COREWEBVIEW2_DOWNLOAD_STATE(0);
        let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON(0);
        let (mut rx, mut total) = (0i64, -1i64);
        unsafe {
            let _ = dl.op.State(&mut st);
            let _ = dl.op.InterruptReason(&mut reason);
            let _ = dl.op.BytesReceived(&mut rx);
            let _ = dl.op.TotalBytesToReceive(&mut total);
        }
        dl.can_resume = crate::util::get_bool(|b| unsafe { dl.op.CanResume(b) });
        dl.received = rx;
        dl.total = (total >= 0).then_some(total);
        let prev = dl.state;
        dl.state = match st.0 {
            0 => DlState::InProgress,
            2 => DlState::Completed,
            _ => match reason.0 {
                26 | 27 => DlState::Cancelled,
                28 => DlState::Paused,
                _ if dl.can_resume => DlState::Interrupted,
                _ => DlState::Failed,
            },
        };
        let (state, received, total, tab) = (dl.state, dl.received, dl.total, dl.tab);
        if !self.private {
            let _ = self
                .store
                .dl_update(id, state_key(state), received, total, None);
        }
        let terminal = matches!(
            state,
            DlState::Completed | DlState::Cancelled | DlState::Failed
        );
        if terminal && let Some(dl) = self.downloads.remove(&id) {
            unsafe {
                let _ = dl.op.remove_BytesReceivedChanged(dl.tokens.0);
                let _ = dl.op.remove_StateChanged(dl.tokens.1);
            }
            LIVE_HANDLERS.fetch_sub(2, Ordering::SeqCst);
            if let Some(t) = self.tabs.get_mut(tab) {
                t.downloading = t.downloading.saturating_sub(1);
            }
            if state == DlState::Completed {
                self.memory_done.push(
                    dl.path.clone(),
                    dl.file.clone(),
                    dl.origin.clone(),
                    dl.risk,
                    dl.started,
                    received,
                );
                if self.settings.island_downloads
                    && let Some(n) = &self.names
                {
                    link::ask_async(n.link.clone(), ToS::DownloadDone {}, None);
                }
            }
        }
        if prev != state || terminal {
            self.dirty = true;
        }
        self.push_downloads();
    }

    fn downloads_json(&self) -> Value {
        let mut list: Vec<Value> = self
            .downloads
            .iter()
            .map(|(id, d)| json!({"id": id, "file": d.file, "origin": d.origin, "path": d.path.to_string_lossy(), "state": d.state, "received": d.received, "total": d.total, "risk": d.risk, "canResume": d.can_resume, "started": d.started, "live": true}))
            .collect();
        if self.private {
            list.extend(self.memory_done.json());
        } else if let Ok(rows) = self.store.downloads() {
            for r in rows
                .into_iter()
                .filter(|r| !self.downloads.contains_key(&r.id))
            {
                list.push(json!({"id": r.id, "file": r.file, "origin": r.origin, "path": r.path, "state": r.state, "received": r.received, "total": r.total, "risk": r.risk, "canResume": false, "started": r.started, "live": false, "exists": Path::new(&r.path).exists()}));
            }
        }
        list.sort_by_key(|v| std::cmp::Reverse(v["started"].as_i64().unwrap_or(0)));
        Value::Array(list)
    }

    fn push_downloads(&self) {
        self.send(json!({"t": "downloads", "items": self.downloads_json()}));
    }

    fn download_act(&mut self, id: i64, act: &str) -> Result<Value, String> {
        if let Some(d) = self.downloads.get(&id) {
            unsafe {
                let r = match act {
                    "cancel" => d.op.Cancel(),
                    "pause" => d.op.Pause(),
                    "resume" if d.can_resume || d.state == DlState::Paused => d.op.Resume(),
                    _ => return Err("brw.err.invalid".into()),
                };
                return r
                    .map(|_| json!(true))
                    .map_err(|_| "brw.dl.engineRefused".into());
            }
        }
        let path = if self.private {
            self.memory_done.path(id)
        } else {
            self.store
                .dl_get(id)
                .ok()
                .filter(|r| r.state == "completed")
                .map(|r| PathBuf::from(r.path))
        }
        .ok_or("brw.err.notFound")?;
        if !path.exists() {
            return Err("brw.dl.missing".into());
        }
        match act {
            "reveal" => crate::dialogs::reveal(&path)
                .then_some(json!(true))
                .ok_or_else(|| "brw.dl.openFailed".into()),
            // programs and scripts: the interface asked the user first and sends "openConfirmed"
            "open"
                if download::risk(&path.to_string_lossy()) == Risk::Normal
                    || download::risk(&path.to_string_lossy()) == Risk::Archive =>
            {
                crate::dialogs::open_file(self.hwnd, &path)
                    .then_some(json!(true))
                    .ok_or_else(|| "brw.dl.openFailed".into())
            }
            "openConfirmed" => crate::dialogs::open_file(self.hwnd, &path)
                .then_some(json!(true))
                .ok_or_else(|| "brw.dl.openFailed".into()),
            "open" => Err("brw.dl.confirm".into()),
            _ => Err("brw.err.invalid".into()),
        }
    }

    // ── keyboard ──

    fn on_key(&mut self, k: u32) {
        use crate::keys::{ALT, CTRL, SHIFT};
        match k {
            x if x == 0x54 | CTRL => {
                let _ = self.new_tab(NEWTAB, true, None);
                self.send(json!({"t": "focus", "what": "address"}));
            }
            x if x == 0x57 | CTRL => {
                if let Some(a) = self.tabs.active {
                    self.close_tab(a);
                }
            }
            x if x == 0x54 | CTRL | SHIFT => self.reopen(),
            x if x == 0x4C | CTRL => self.send(json!({"t": "focus", "what": "address"})),
            x if x == 0x09 | CTRL => {
                if let Some(n) = self.tabs.cycle(true) {
                    self.show_tab(n);
                }
            }
            x if x == 0x09 | CTRL | SHIFT => {
                if let Some(n) = self.tabs.cycle(false) {
                    self.show_tab(n);
                }
            }
            x if x == 0x44 | CTRL => self.send(json!({"t": "focus", "what": "bookmark"})),
            x if x == 0x48 | CTRL => self.open_internal("history"),
            x if x == 0x4A | CTRL => self.open_internal("downloads"),
            x if x == 0x4E | CTRL | SHIFT => self.open_window(true, None),
            x if x == 0x41 | CTRL | SHIFT => self.send(json!({"t": "focus", "what": "tabSearch"})),
            x if x == 0x2E | CTRL | SHIFT => self.open_internal("privacy"),
            x if x == 0x1B | SHIFT => self.open_internal("tasks"),
            0x7A => {
                let on = self.window_fullscreen.is_none();
                self.set_window_fullscreen(on);
            }
            x if x == 0x24 | ALT => self.nav(NavAct::Home),
            x if x == 0x52 | CTRL || x == 0x74 => self.nav(NavAct::Reload),
            x if x == 0x25 | ALT => self.nav(NavAct::Back),
            x if x == 0x27 | ALT => self.nav(NavAct::Forward),
            x if (0x31..=0x39).contains(&(x & 0xFFFF)) && x & CTRL != 0 => {
                let n = (x & 0xFFFF) - 0x31;
                let id = if n == 8 {
                    self.tabs.tabs.last()
                } else {
                    self.tabs.tabs.get(n as usize)
                }
                .map(|t| t.id);
                if let Some(id) = id {
                    self.show_tab(id);
                }
            }
            _ => {}
        }
    }

    fn reopen(&mut self) {
        if let Ok(Some(id)) = self.tabs.reopen() {
            self.show_tab(id);
        }
    }

    fn open_internal(&mut self, page: &str) {
        let url = format!("{}://{page}", addr::INTERNAL_SCHEME);
        if let Some(t) = self.tabs.tabs.iter().find(|t| t.url == url).map(|t| t.id) {
            self.show_tab(t);
        } else {
            let _ = self.new_tab(&url, true, None);
        }
    }

    fn set_window_fullscreen(&mut self, on: bool) {
        unsafe {
            if on && self.window_fullscreen.is_none() {
                let style = GetWindowLongW(self.hwnd, GWL_STYLE);
                let mut wp = WINDOWPLACEMENT {
                    length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                let _ = GetWindowPlacement(self.hwnd, &mut wp);
                let mon = windows::Win32::Graphics::Gdi::MonitorFromWindow(
                    self.hwnd,
                    windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
                );
                let mut mi = windows::Win32::Graphics::Gdi::MONITORINFO {
                    cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>()
                        as u32,
                    ..Default::default()
                };
                let _ = windows::Win32::Graphics::Gdi::GetMonitorInfoW(mon, &mut mi);
                SetWindowLongW(
                    self.hwnd,
                    GWL_STYLE,
                    style & !(WS_OVERLAPPEDWINDOW.0 as i32),
                );
                let r = mi.rcMonitor;
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOP),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_FRAMECHANGED | SWP_NOOWNERZORDER,
                );
                self.window_fullscreen = Some((style, wp));
            } else if !on && let Some((style, wp)) = self.window_fullscreen.take() {
                SetWindowLongW(self.hwnd, GWL_STYLE, style);
                let _ = SetWindowPlacement(self.hwnd, &wp);
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOOWNERZORDER,
                );
                self.page_fullscreen = false;
            }
        }
        self.resized();
        self.dirty = true;
    }

    fn open_window(&mut self, private: bool, profile: Option<&str>) {
        let Ok(me) = std::env::current_exe() else {
            return;
        };
        let mut c = std::process::Command::new(me);
        if private {
            c.arg("--private");
        } else if let Some(p) = profile {
            if !s_browser::store::valid_profile(p)
                || !self
                    .store
                    .profiles()
                    .unwrap_or_default()
                    .iter()
                    .any(|x| x.name == p)
            {
                return;
            }
            c.args(["--profile", p]);
        }
        let _ = c.spawn();
    }

    // ── Memory Saver ──

    pub fn saver_tick(&mut self) {
        let now = now();
        let clock = self.clock;
        let since = |t: TabId| {
            let h = self.hidden_since.get(&t).copied().unwrap_or(now);
            now - (now - h) * clock
        };
        let facts: Vec<Facts> = self
            .tabs
            .tabs
            .iter()
            .filter(|t| self.views.contains_key(&t.id))
            .map(|t| Facts {
                id: t.id,
                life: t.life,
                visible: self.panes.contains(&t.id),
                pinned: t.pinned,
                hidden_since_ms: since(t.id),
                audible: t.audible,
                capturing: t.capturing,
                downloading: t.downloading > 0,
                keep_awake: t.keep_awake,
                host: addr::show(&t.url).map(|s| s.ascii_host).unwrap_or_default(),
                devtools: false,
                web: is_web(&t.url),
            })
            .collect();
        for (id, act) in memory::decide(&self.settings.saver, &facts, now) {
            match act {
                Act::Sleep => self.sleep(id),
                Act::Discard => self.discard(id),
                Act::LowMemory => {
                    if self.low_mem.insert(id)
                        && let Some(v) = self.views.get(&id)
                    {
                        v.low_memory(true);
                        self.dirty = true;
                    }
                }
            }
        }
    }

    fn facts(&self, id: TabId) -> Option<Facts> {
        let t = self.tabs.get(id)?;
        Some(Facts {
            id,
            life: t.life,
            visible: self.panes.contains(&id),
            pinned: t.pinned,
            hidden_since_ms: self.hidden_since.get(&id).copied().unwrap_or_else(now),
            audible: t.audible,
            capturing: t.capturing,
            downloading: t.downloading > 0,
            keep_awake: t.keep_awake,
            host: addr::show(&t.url).map(|s| s.ascii_host).unwrap_or_default(),
            devtools: false,
            web: is_web(&t.url),
        })
    }

    // ── session ──

    pub fn save_session(&mut self) {
        if self.private {
            return;
        }
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        unsafe {
            let _ = GetWindowPlacement(self.hwnd, &mut wp);
        }
        let r = wp.rcNormalPosition;
        let snap = Snapshot::capture(
            &self.tabs,
            self.settings.layout,
            false,
            Some((r.left, r.top, r.right - r.left, r.bottom - r.top)),
            wp.showCmd == SW_SHOWMAXIMIZED.0 as u32,
            self.space,
        );
        if let Ok(b) = serde_json::to_vec(&snap) {
            let _ = session::write_atomic(
                &self.data.join(format!("session-{}.json", self.profile)),
                &b,
            );
        }
    }

    pub fn window_hint(&self) -> Option<((i32, i32, i32, i32), bool)> {
        let s = self.pending_restore.as_ref()?;
        Some((s.window?, s.maximized))
    }

    pub fn shutdown(&mut self) {
        if self.closing {
            return;
        }
        self.closing = true;
        self.save_session();
        for id in self.prompts.keys().copied().collect::<Vec<_>>() {
            self.answer(id, false, false);
        }
        let ids: Vec<TabId> = self.views.keys().copied().collect();
        for id in ids {
            self.drop_view(id);
        }
        if let Some(c) = self.chrome_ctl.take() {
            unsafe {
                let _ = c.Close();
            }
        }
        self.chrome = None;
        self.env = None;
        if !self.private {
            let _ = session::write_atomic(
                &self.data.join(format!("guard-{}.json", self.profile)),
                &serde_json::to_vec(&Guard::clean_exit()).unwrap_or_default(),
            );
        }
    }

    // ── S link ──

    fn link_hello(&self) {
        if let Some(n) = &self.names {
            link::ask_async(
                n.link.clone(),
                ToS::Hello {
                    version: env!("CARGO_PKG_VERSION").into(),
                },
                None,
            );
        }
    }

    fn on_link(&mut self, req: Option<u32>, res: Result<FromS, String>) {
        match req {
            None => {
                self.link_ok = match res {
                    Ok(FromS::Hello {
                        version,
                        assistant,
                        vision,
                        knowledge,
                        developer,
                        research,
                    }) => Some(
                        json!({"version": version, "assistant": assistant, "vision": vision, "knowledge": knowledge, "developer": developer, "research": research}),
                    ),
                    _ => None,
                };
                self.dirty = true;
            }
            Some(id) => self.reply(
                id,
                res.map(|v| serde_json::to_value(v).unwrap_or(Value::Null)),
            ),
        }
    }

    fn link_req(&self, id: u32, req: ToS) {
        match (&self.names, self.settings.s_link) {
            (Some(n), true) => link::ask_async(n.link.clone(), req, Some(id)),
            _ => self.reply(id, Err("brw.s.disabled".into())),
        }
    }

    /// Phase 26: commands whose sender (S, verified by its image) waits for an answer.
    fn ask(&mut self, c: Command, tx: std::sync::mpsc::Sender<s_browser::gateway::CmdReply>) {
        use s_browser::gateway::CmdReply;
        if !self.ready {
            // the window is still starting; its own saved session comes first
            if self.asked.len() < 4 {
                self.asked.push((c, tx));
            }
            return;
        }
        let reply = match c {
            // a private window serves no command pipe; this only makes it impossible by construction
            _ if self.private => return,
            Command::TabList {} => self.tab_list(),
            Command::RestoreTabs { set } => self.restore_tabs(&set),
            c => {
                self.command(c);
                CmdReply::Done {}
            }
        };
        let _ = tx.send(reply);
    }

    /// Addresses and arrangement of this window's web tabs. No titles, no page content.
    fn tab_list(&self) -> s_browser::gateway::CmdReply {
        use s_browser::gateway::{MAX_SET_TABS, MAX_SET_URL, SetGroup, SetTab, TabSet};
        let web: Vec<&s_browser::tabs::Tab> = self
            .tabs
            .tabs
            .iter()
            .filter(|t| {
                t.url.starts_with("http")
                    && t.url.len() <= MAX_SET_URL
                    && addr::nav_policy(&t.url) == addr::Nav::Allow
            })
            .collect();
        let left_out = (self.tabs.tabs.len() - web.len().min(MAX_SET_TABS)) as u32;
        let web = &web[..web.len().min(MAX_SET_TABS)];
        let at = |id: TabId| web.iter().position(|t| t.id == id).map(|i| i as u32);
        let groups: Vec<&s_browser::tabs::Group> = self
            .tabs
            .groups
            .iter()
            .filter(|g| web.iter().any(|t| t.group == Some(g.id)))
            .take(12)
            .collect();
        s_browser::gateway::CmdReply::Tabs {
            set: TabSet {
                space: self.space.and_then(|s| {
                    let all = self.store.spaces().unwrap_or_default();
                    all.into_iter().find(|x| x.id == s).map(|x| x.name)
                }),
                tabs: web
                    .iter()
                    .map(|t| SetTab {
                        url: t.url.clone(),
                        pinned: t.pinned,
                        group: t
                            .group
                            .and_then(|g| groups.iter().position(|x| x.id == g))
                            .map(|i| i as u32),
                    })
                    .collect(),
                groups: groups
                    .iter()
                    .map(|g| SetGroup {
                        name: g.name.clone(),
                        color: g.color.clone(),
                    })
                    .collect(),
                active: self.tabs.active.and_then(at),
                split: match self.panes[..] {
                    [a, b] => at(a).zip(at(b)),
                    _ => None,
                },
            },
            left_out,
        }
    }

    /// Tabs of a saved S session. Lazy whatever the browser's own start setting says: every tab is an address until it
    /// is opened; only the active one (two in a split) loads. An address that is already open is used as it is.
    fn restore_tabs(&mut self, set: &s_browser::gateway::TabSet) -> s_browser::gateway::CmdReply {
        let blank = match &self.tabs.tabs[..] {
            [t] if t.url == NEWTAB => Some(t.id),
            _ => None,
        };
        let space = set.space.as_ref().and_then(|n| {
            let all = self.store.spaces().unwrap_or_default();
            all.into_iter().find(|s| s.name.eq_ignore_ascii_case(n))
        });
        match (&space, &set.space) {
            (Some(s), _) => self.space = Some(s.id),
            (None, Some(_)) => self.send(json!({"t": "notice", "key": "brw.space.unknown"})),
            _ => {}
        }
        let mut gids: Vec<Option<u32>> = vec![None; set.groups.len()];
        let (mut opened, mut reused, mut refused) = (0, 0, 0);
        let mut ids: Vec<Option<TabId>> = vec![];
        for t in &set.tabs {
            if let Some(x) = self.tabs.tabs.iter().find(|x| x.url == t.url) {
                ids.push(Some(x.id));
                reused += 1;
                continue;
            }
            let Ok(id) = self.tabs.open(&t.url, "", None) else {
                ids.push(None);
                refused += 1;
                continue;
            };
            opened += 1;
            if let Some(x) = self.tabs.get_mut(id) {
                x.space = self.space;
            }
            if t.pinned {
                let _ = self.tabs.set_pinned(id, true);
            } else if let Some(i) = t.group.map(|g| g as usize) {
                let sg = &set.groups[i];
                let color = if s_browser::store::valid_color(&sg.color) {
                    sg.color.as_str()
                } else {
                    s_browser::store::COLORS[0]
                };
                let g = *gids[i].get_or_insert_with(|| {
                    self.tabs
                        .groups
                        .iter()
                        .find(|x| !sg.name.is_empty() && x.name == sg.name)
                        .map(|x| x.id)
                        .unwrap_or_else(|| self.tabs.restore_group(&sg.name, color, false))
                });
                let _ = self.tabs.set_group(id, Some(g));
            }
            ids.push(Some(id));
        }
        self.tabs.prune_groups();
        let of = |i: u32| ids.get(i as usize).copied().flatten();
        let show = set
            .active
            .and_then(of)
            .or_else(|| ids.iter().flatten().next().copied());
        if let Some(b) = blank.filter(|_| opened > 0) {
            // the empty start page gives way
            self.panes.retain(|p| *p != b);
            let _ = self.tabs.close(b, false);
            self.drop_view(b);
        }
        self.panes.truncate(1);
        self.focus_pane = 0;
        if let Some(id) = show {
            self.show_tab(id);
        }
        if let Some((a, b)) = set
            .split
            .and_then(|(a, b)| of(a).zip(of(b)))
            .filter(|(a, b)| a != b)
        {
            self.panes = vec![a, b];
            for id in [a, b] {
                self.ensure_view(id, None);
            }
            let _ = self.tabs.activate(a);
            self.apply_layout();
        }
        self.touch();
        crate::focus(self.hwnd);
        s_browser::gateway::CmdReply::Restored {
            opened,
            reused,
            refused,
        }
    }

    pub fn command(&mut self, c: Command) {
        match c {
            // only through `ask` (their sender waits for an answer)
            Command::TabList {} | Command::RestoreTabs { .. } => {}
            Command::Open { url } => {
                // an untouched new tab page is reused; otherwise the address opens in a new tab
                let blank = self
                    .tabs
                    .active
                    .filter(|a| self.tabs.get(*a).is_some_and(|t| t.url == NEWTAB));
                let target = match blank {
                    Some(a) => Some(a),
                    None => self.new_tab(&url, true, None),
                };
                if let Some(a) = target {
                    self.load(a, &url);
                }
                crate::focus(self.hwnd);
            }
            Command::NewTab {} => {
                let _ = self.new_tab(NEWTAB, true, None);
                crate::focus(self.hwnd);
            }
            Command::Focus {} => crate::focus(self.hwnd),
            Command::LastTab {} => {
                if let Some(t) = self.tabs.last_used() {
                    self.show_tab(t);
                }
            }
            Command::Space { name } => {
                let hit = self
                    .store
                    .spaces()
                    .unwrap_or_default()
                    .into_iter()
                    .find(|s| s.name.to_lowercase() == name.trim().to_lowercase());
                match hit {
                    Some(s) => {
                        self.space = Some(s.id);
                        self.dirty = true;
                        crate::focus(self.hwnd);
                    }
                    None => self.send(json!({"t": "notice", "key": "brw.space.unknown"})),
                }
            }
            Command::Summarize {} => self.send(json!({"t": "ai", "task": "summarize"})),
            Command::TranslateSelection { target } => {
                self.send(json!({"t": "ai", "task": "translate", "target": target}))
            }
        }
    }

    // ── interface messages ──

    fn on_msg(&mut self, s: &str) {
        let Ok(m) = serde_json::from_str::<Msg>(s) else {
            return;
        };
        match m {
            Msg::Ready {} => self.on_ready(),
            Msg::Layout {
                panes,
                dpr,
                overlay,
                bare,
            } => {
                let dpr = if dpr.is_finite() {
                    dpr.clamp(0.5, 5.0)
                } else {
                    1.0
                };
                self.rects = panes
                    .iter()
                    .take(2)
                    .map(|r| {
                        rect(
                            (r.x * dpr).round() as i32,
                            (r.y * dpr).round() as i32,
                            (r.w * dpr).round() as i32,
                            (r.h * dpr).round() as i32,
                        )
                    })
                    .collect();
                self.overlay = overlay;
                self.bare = bare;
                self.apply_layout();
            }
            Msg::Go { input, new_tab } => self.navigate_active(&input, new_tab),
            Msg::Nav { act } => self.nav(act),
            Msg::NewTab { url } => {
                let u = url
                    .filter(|u| u.len() <= addr::MAX_URL && addr::nav_policy(u) == addr::Nav::Allow)
                    .unwrap_or_else(|| NEWTAB.into());
                if let Some(id) = self.new_tab(&u, true, None)
                    && u != NEWTAB
                {
                    self.load(id, &u);
                }
            }
            Msg::Close { id } => self.close_tab(id),
            Msg::Activate { id } => self.show_tab(id),
            Msg::Reopen {} => self.reopen(),
            Msg::Duplicate { id } => {
                if let Ok(n) = self.tabs.duplicate(id) {
                    self.show_tab(n);
                }
            }
            Msg::Move { id, to } => {
                let _ = self.tabs.move_to(id, to);
                self.touch();
            }
            Msg::Pin { id, on } => {
                let _ = self.tabs.set_pinned(id, on);
                self.touch();
            }
            Msg::Mute { id, on } => {
                if let Some(t) = self.tabs.get_mut(id) {
                    t.muted = on;
                }
                if let Some(v) = self.views.get(&id) {
                    v.set_muted(on);
                }
                self.dirty = true;
            }
            Msg::Sleep { id } => match self
                .facts(id)
                .map(|f| memory::manual_sleep(&self.settings.saver, &f))
            {
                Some(Ok(())) => self.sleep(id),
                Some(Err(k)) => {
                    self.send(json!({"t": "notice", "key": "brw.saver.keep", "why": k}))
                }
                None => {}
            },
            Msg::Wake { id } => {
                if let Some(v) = self.views.get(&id) {
                    v.resume();
                }
                if let Some(t) = self.tabs.get_mut(id)
                    && t.life == Life::Sleeping
                {
                    t.life = Life::Background;
                }
                self.dirty = true;
            }
            Msg::Discard { id } => {
                if self.facts(id).is_some_and(|f| !f.capturing) {
                    self.discard(id);
                }
            }
            Msg::KeepAwake { id, on } => {
                if let Some(t) = self.tabs.get_mut(id) {
                    t.keep_awake = on;
                }
                self.dirty = true;
            }
            Msg::CloseOthers { id } => {
                for t in self.tabs.others(id) {
                    self.close_tab(t);
                }
            }
            Msg::CloseRight { id } => {
                for t in self.tabs.right_of(id) {
                    self.close_tab(t);
                }
            }
            Msg::GroupNew { ids, name, color } => {
                if s_browser::store::valid_color(&color) {
                    let _ = self.tabs.group_new(&ids, &name, &color);
                    self.touch();
                }
            }
            Msg::GroupEdit { id, name, color } => {
                if s_browser::store::valid_color(&color) {
                    let _ = self.tabs.group_rename(id, &name, Some(&color));
                    self.touch();
                }
            }
            Msg::GroupCollapse { id, on } => {
                let _ = self.tabs.group_collapse(id, on);
                self.touch();
            }
            Msg::Ungroup { id } => {
                self.tabs.ungroup(id);
                self.touch();
            }
            Msg::SetGroup { id, group } => {
                let _ = self.tabs.set_group(id, group);
                self.touch();
            }
            Msg::SetSpace { id, space } => {
                if space.is_none_or(|s| self.store.space(s).is_ok())
                    && let Some(t) = self.tabs.get_mut(id)
                {
                    t.space = space;
                }
                self.touch();
            }
            Msg::Split { a, b } => {
                if a != b && self.tabs.get(a).is_some() && self.tabs.get(b).is_some() {
                    self.panes = vec![a, b];
                    self.focus_pane = 0;
                    for id in [a, b] {
                        if self.tabs.get(id).is_some_and(|t| is_web(&t.url)) {
                            self.ensure_view(id, None);
                        }
                    }
                    let _ = self.tabs.activate(a);
                    self.apply_layout();
                    self.touch();
                }
            }
            Msg::Unsplit {} => {
                let keep = self
                    .panes
                    .get(self.focus_pane)
                    .copied()
                    .or(self.tabs.active);
                self.panes = keep.into_iter().collect();
                self.focus_pane = 0;
                self.apply_layout();
                self.touch();
            }
            Msg::Swap {} => {
                self.panes.reverse();
                self.focus_pane = 1 - self.focus_pane.min(1);
                self.apply_layout();
                self.touch();
            }
            Msg::FocusPane { i } => {
                if let Some(id) = self.panes.get(i).copied() {
                    self.focus_pane = i;
                    let _ = self.tabs.activate(id);
                    if let Some(v) = self.views.get(&id) {
                        unsafe {
                            let _ = v.ctl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                        }
                    }
                    self.dirty = true;
                }
            }
            Msg::Settings { value } => {
                if let Ok(s) = serde_json::from_value::<Settings>(value) {
                    let restart = s.gpu != self.settings.gpu || s.lang != self.settings.lang;
                    if let Ok(saved) = self.store.set_settings(&s) {
                        self.apply_settings(saved);
                        self.send_settings();
                        if restart {
                            self.send(json!({"t": "notice", "key": "brw.set.restart"}));
                        }
                    }
                }
            }
            Msg::PromptReply {
                id,
                allow,
                remember,
            } => self.answer(id, allow, remember),
            Msg::Window { private, profile } => self.open_window(private, profile.as_deref()),
            Msg::Fullscreen {} => {
                let on = self.window_fullscreen.is_none();
                self.set_window_fullscreen(on);
            }
            Msg::DevTools {} => {
                if self.settings.devtools
                    && let Some(v) = self.tabs.active.and_then(|a| self.views.get(&a))
                {
                    unsafe {
                        let _ = v.wv.OpenDevToolsWindow();
                    }
                }
            }
            Msg::Tasks { open } => {
                self.tasks_open = open;
                unsafe {
                    if open {
                        SetTimer(Some(self.hwnd), TIMER_TASKS, 1000, None);
                    } else {
                        let _ = KillTimer(Some(self.hwnd), TIMER_TASKS);
                        self.cpu_prev.clear();
                    }
                }
                if open {
                    self.sample_tasks(None);
                }
            }
            Msg::Space { id } => {
                if id.is_none_or(|s| self.store.space(s).is_ok()) {
                    self.space = id;
                    self.touch();
                }
            }
            Msg::Recovery { restore, skip_last } => {
                if let Some(snap) = self.pending_restore.take()
                    && restore
                {
                    let skip = if skip_last { snap.active } else { None };
                    let blank: Vec<TabId> = self
                        .tabs
                        .tabs
                        .iter()
                        .filter(|t| t.url == NEWTAB)
                        .map(|t| t.id)
                        .collect();
                    self.restore(&snap, skip);
                    let _ = blank;
                }
            }
            Msg::Req { id, q } => match serde_json::from_value::<Query>(q) {
                Ok(q) => self.query(id, q),
                Err(_) => self.reply(id, Err("brw.err.invalid".into())),
            },
        }
    }

    fn apply_settings(&mut self, s: Settings) {
        let devtools = s.devtools != self.settings.devtools;
        self.settings = s;
        for v in self.views.values() {
            unsafe {
                if let Ok(st) = v.wv.Settings() {
                    let _ = st.SetAreDevToolsEnabled(self.settings.devtools);
                    if let Ok(s8) = st.cast::<ICoreWebView2Settings8>() {
                        let _ = s8.SetIsReputationCheckingRequired(self.settings.smart_screen);
                    }
                }
                if let Ok(w13) = v.wv.cast::<ICoreWebView2_13>()
                    && let Ok(p) = w13.Profile()
                    && let Ok(p3) = p.cast::<ICoreWebView2Profile3>()
                {
                    let _ = p3.SetPreferredTrackingPreventionLevel(
                        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL(self.settings.tracking.engine()),
                    );
                }
            }
        }
        let _ = devtools;
        self.touch();
    }

    fn query(&mut self, id: u32, q: Query) {
        let st = &self.store;
        let ok = |v: Value| -> Result<Value, String> { Ok(v) };
        let e = |x: s_browser::store::StoreError| x.key().to_string();
        let r: Result<Value, String> = match q {
            Query::Suggest { text } => {
                let local = st.suggest(&text, 8).unwrap_or_default();
                let typed = addr::resolve(&text, self.settings.engine);
                ok(json!({"items": local, "typed": typed}))
            }
            Query::History {
                q,
                from,
                to,
                offset,
            } => st
                .history(&q, from, to, 100, offset)
                .map(|v| json!(v))
                .map_err(e),
            Query::HistoryDelete { id } => st.delete_visit(id).map(|_| json!(true)).map_err(e),
            Query::HistoryClear { from, to } => {
                st.clear_history(from, to).map(|n| json!(n)).map_err(e)
            }
            Query::Bookmarks { parent } => st.bm_list(parent).map(|v| json!(v)).map_err(e),
            Query::BookmarkSearch { q } => st.bm_search(&q).map(|v| json!(v)).map_err(e),
            Query::BookmarkAll {} => st.bm_all().map(|v| json!(v)).map_err(e),
            Query::BookmarkAdd {
                parent,
                title,
                url,
                space,
            } => st
                .bm_add(parent, &title, &url, space)
                .map(|v| json!(v))
                .map_err(e),
            Query::BookmarkFolder { parent, title } => {
                st.bm_folder(parent, &title).map(|v| json!(v)).map_err(e)
            }
            Query::BookmarkEdit { id, title, url } => st
                .bm_update(id, &title, url.as_deref())
                .map(|_| json!(true))
                .map_err(e),
            Query::BookmarkDelete { id } => st.bm_delete(id).map(|n| json!(n)).map_err(e),
            Query::BookmarkMove { id, parent, pos } => {
                st.bm_move(id, parent, pos).map(|_| json!(true)).map_err(e)
            }
            Query::BookmarkBar { id, on } => st.bm_set_bar(id, on).map(|_| json!(true)).map_err(e),
            Query::BookmarkSpace { id, space } => {
                st.bm_set_space(id, space).map(|_| json!(true)).map_err(e)
            }
            Query::BookmarkToggle { url, title } => match st.bm_find(&url) {
                Ok(Some(b)) => st
                    .bm_delete(b)
                    .map(|_| json!({"bookmarked": false}))
                    .map_err(e),
                Ok(None) => st
                    .bm_add(None, &title, &url, self.space)
                    .map(|i| json!({"bookmarked": true, "id": i}))
                    .map_err(e),
                Err(x) => Err(e(x)),
            },
            Query::BookmarkImport {} => self.import_bookmarks(),
            Query::BookmarkExport {} => self.export_bookmarks(),
            Query::Tiles {} => st.tiles().map(|v| json!(v)).map_err(e),
            Query::TileAdd { title, url } => st.tile_add(&title, &url).map(|v| json!(v)).map_err(e),
            Query::TileEdit { id, title, url } => st
                .tile_update(id, &title, &url)
                .map(|_| json!(true))
                .map_err(e),
            Query::TileDelete { id } => st.tile_delete(id).map(|_| json!(true)).map_err(e),
            Query::TileOrder { ids } => st.tile_order(&ids).map(|_| json!(true)).map_err(e),
            Query::Note {} => st.note().map(|v| json!(v)).map_err(e),
            Query::NoteSet { text } => st.set_note(&text).map(|_| json!(true)).map_err(e),
            Query::Downloads {} => ok(self.downloads_json()),
            Query::DownloadAct { id, act } => self.download_act(id, &act),
            Query::DownloadRemove { id } => {
                if self.private {
                    ok(json!(self.memory_done.remove(id)))
                } else {
                    st.dl_remove(id).map(|n| json!(n)).map_err(e)
                }
            }
            Query::DownloadFolder {} => {
                match crate::dialogs::folder(self.hwnd, &self.download_dir()) {
                    Some(p) => {
                        let mut s = self.settings.clone();
                        s.download_dir = p.to_string_lossy().to_string();
                        match self.store.set_settings(&s) {
                            Ok(saved) => {
                                self.apply_settings(saved);
                                self.send_settings();
                                ok(json!(p.to_string_lossy()))
                            }
                            Err(x) => Err(e(x)),
                        }
                    }
                    None => Err("brw.err.cancelled".into()),
                }
            }
            Query::Perms {} => st.perms().map(|v| json!(v)).map_err(e),
            Query::PermSet {
                origin,
                kind,
                decision,
            } => match Kind::parse(&kind) {
                Some(k) => {
                    let d = match decision.as_deref() {
                        Some("allow") => Some(Decision::Allow),
                        Some("block") => Some(Decision::Block),
                        _ => None,
                    };
                    self.grants.clear_origin(&origin);
                    st.set_perm(&origin, k, d).map(|_| json!(true)).map_err(e)
                }
                None => Err("brw.err.invalid".into()),
            },
            Query::PermClear { origin } => {
                if let Some(o) = &origin {
                    self.grants.clear_origin(o);
                } else {
                    self.grants = SessionGrants::default();
                }
                st.clear_perms(origin.as_deref())
                    .map(|n| json!(n))
                    .map_err(e)
            }
            Query::ClearData { kinds, since_ms } => {
                return self.clear_data(id, &kinds, since_ms);
            }
            Query::Spaces {} => st.spaces().map(|v| json!(v)).map_err(e),
            Query::SpaceAdd { name, color, icon } => st
                .space_add(&name, &color, &icon)
                .map(|v| json!(v))
                .map_err(e),
            Query::SpaceEdit {
                id,
                name,
                color,
                icon,
            } => st
                .space_update(id, &name, &color, &icon)
                .map(|_| json!(true))
                .map_err(e),
            Query::SpaceDelete { id } => {
                let r = st.space_delete(id).map(|_| json!(true)).map_err(e);
                for t in self.tabs.tabs.iter_mut().filter(|t| t.space == Some(id)) {
                    t.space = None;
                }
                if self.space == Some(id) {
                    self.space = None;
                }
                self.touch();
                r
            }
            Query::SpaceProject {
                id,
                project_id,
                project_name,
            } => {
                let p = project_id.as_deref().zip(project_name.as_deref());
                st.space_project(id, p).map(|_| json!(true)).map_err(e)
            }
            Query::SpaceProfile { id, profile } => st
                .space_profile(id, profile.as_deref())
                .map(|_| json!(true))
                .map_err(e),
            Query::SpaceLinks { id } => st.links(id).map(|v| json!(v)).map_err(e),
            Query::LinkAdd { space, title, url } => st
                .link_add(space, &title, &url)
                .map(|v| json!(v))
                .map_err(e),
            Query::LinkDelete { id } => st.link_delete(id).map(|_| json!(true)).map_err(e),
            Query::Profiles {} => st.profiles().map(|v| json!(v)).map_err(e),
            Query::ProfileAdd { label, color } => {
                let r = st.profile_add(&label, &color).map(|v| json!(v)).map_err(e);
                self.send_settings();
                r
            }
            Query::ProfileDelete { name } => return self.delete_profile(id, name),
            Query::Tasks {} => {
                self.sample_tasks(Some(id));
                return;
            }
            Query::SStatus {} => {
                self.link_hello();
                ok(json!({"enabled": self.settings.s_link, "link": self.link_ok}))
            }
            Query::SProjects {} => return self.link_req(id, ToS::Projects {}),
            Query::SDevLinks {} => return self.link_req(id, ToS::DevLinks {}),
            Query::PageText { selection } => return self.page_text(id, selection),
            Query::SaveNote { title, url, text } => {
                let url = if url.is_empty() {
                    url
                } else {
                    addr::redact(&url)
                };
                return self.link_req(id, ToS::SaveNote { title, url, text });
            }
            Query::Research {
                title,
                url,
                text,
                related,
            } => {
                // a private window never hands its pages to S's research history
                if self.private {
                    return self.reply(id, Err("brw.res.private".into()));
                }
                let lang = if self.settings.lang == s_browser::settings::Lang::En {
                    "en"
                } else {
                    "tr"
                }
                .to_owned();
                return self.link_req(
                    id,
                    ToS::Research {
                        title,
                        url: addr::redact(&url),
                        text,
                        related,
                        private: false,
                        lang,
                    },
                );
            }
            Query::AskPlan {
                task,
                question,
                content,
                url,
                target,
            } => {
                let task = match task.as_str() {
                    "summarize" => AskTask::Summarize,
                    "explain" => AskTask::Explain,
                    "translate" => AskTask::Translate,
                    "keyPoints" => AskTask::KeyPoints,
                    "research" => AskTask::Research,
                    _ => AskTask::Ask,
                };
                let lang = if self.settings.lang == s_browser::settings::Lang::Tr {
                    "tr"
                } else {
                    "en"
                };
                return self.link_req(
                    id,
                    ToS::AskPlan {
                        task,
                        question,
                        content,
                        url: url.map(|u| addr::redact(&u)),
                        target,
                        lang: lang.into(),
                    },
                );
            }
            Query::AskRun { token, digest } => {
                return self.link_req(id, ToS::AskRun { token, digest });
            }
            Query::AskDrop { token } => return self.link_req(id, ToS::AskDrop { token }),
            Query::Vision {} => return self.capture(id),
            Query::About {} => ok(
                json!({"version": env!("CARGO_PKG_VERSION"), "runtime": self.runtime_version, "profile": self.profile, "private": self.private, "data": self.data.to_string_lossy()}),
            ),
        };
        self.reply(id, r);
    }

    fn import_bookmarks(&mut self) -> Result<Value, String> {
        let p =
            crate::dialogs::open(self.hwnd, "HTML", "*.html;*.htm").ok_or("brw.err.cancelled")?;
        let meta = std::fs::metadata(&p).map_err(|_| "brw.bm.read")?;
        if meta.len() as usize > s_browser::bookmarks_html::MAX_BYTES {
            return Err("brw.bm.tooLarge".into());
        }
        let bytes = std::fs::read(&p).map_err(|_| "brw.bm.read")?;
        let parsed = s_browser::bookmarks_html::parse(&String::from_utf8_lossy(&bytes));
        let n = self
            .store
            .bm_import("Imported", &parsed.items)
            .map_err(|x| x.key().to_string())?;
        Ok(json!({"added": n, "skipped": parsed.skipped, "truncated": parsed.truncated}))
    }

    fn export_bookmarks(&mut self) -> Result<Value, String> {
        let tree = self.store.bm_tree().map_err(|x| x.key().to_string())?;
        let html = s_browser::bookmarks_html::export(&tree);
        let p = crate::dialogs::save(
            self.hwnd,
            &util::downloads_dir(),
            "bookmarks.html",
            Some(("HTML", "*.html")),
        )
        .ok_or("brw.err.cancelled")?;
        std::fs::write(&p, html).map_err(|_| "brw.bm.write")?;
        Ok(json!(p.to_string_lossy()))
    }

    fn page_text(&mut self, id: u32, selection: bool) {
        let Some(v) = self.tabs.active.and_then(|a| self.views.get(&a)) else {
            return self.reply(id, Err("brw.ai.noPage".into()));
        };
        // read-only and minimal: rendered text only (no form values, hidden elements or storage)
        let js = if selection {
            "(()=>{try{return String(window.getSelection()||'').slice(0,60000)}catch(e){return ''}})()"
        } else {
            "(()=>{try{const b=document.body;return b?String(b.innerText||'').slice(0,60000):''}catch(e){return ''}})()"
        };
        let w = wide(js);
        let h = ExecuteScriptCompletedHandler::create(Box::new(move |res, json| {
            post(Ev::Script {
                req: id,
                json: if res.is_ok() { json } else { "\"\"".into() },
            });
            Ok(())
        }));
        unsafe {
            if v.wv.ExecuteScript(PCWSTR(w.as_ptr()), &h).is_err() {
                self.reply(id, Err("brw.ai.noPage".into()));
            }
        }
    }

    fn capture(&mut self, id: u32) {
        // no picture is taken unless S reported S Vision as on (S checks again before accepting it)
        if !self.settings.s_link || !self.link_ok.as_ref().is_some_and(|l| l["vision"] == true) {
            return self.reply(id, Err("brw.vis.off".into()));
        }
        let Some(v) = self.tabs.active.and_then(|a| self.views.get(&a)) else {
            return self.reply(id, Err("brw.ai.noPage".into()));
        };
        let Some(stream) = crate::util_stream::mem_stream(&[]) else {
            return self.reply(id, Err("brw.vis.capture".into()));
        };
        let s2 = stream.clone();
        let h = CapturePreviewCompletedHandler::create(Box::new(move |res| {
            let png = if res.is_ok() {
                crate::util_stream::read_all(&s2, 16 * 1024 * 1024).unwrap_or_default()
            } else {
                vec![]
            };
            post(Ev::Capture { req: id, png });
            Ok(())
        }));
        unsafe {
            if v.wv
                .CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &h)
                .is_err()
            {
                self.reply(id, Err("brw.vis.capture".into()));
            }
        }
    }

    fn on_capture(&mut self, req: u32, png: Vec<u8>) {
        if png.is_empty() {
            return self.reply(req, Err("brw.vis.capture".into()));
        }
        let origin = self
            .tabs
            .active
            .and_then(|a| self.tabs.get(a))
            .and_then(|t| addr::origin(&t.url))
            .unwrap_or_default();
        self.link_req(
            req,
            ToS::Vision {
                png: util::b64(&png),
                origin,
            },
        );
    }

    fn clear_data(&mut self, id: u32, kinds: &[String], since: Option<i64>) {
        let mut engine = 0i32;
        let mut own = vec![];
        for k in kinds {
            match k.as_str() {
                "cookies" => engine |= 64,
                "cache" => engine |= 256 | 16,
                "storage" => engine |= 32 | 1 | 32768,
                "history" => own.push("history"),
                "downloads" => own.push("downloads"),
                "permissions" => own.push("permissions"),
                _ => return self.reply(id, Err("brw.err.invalid".into())),
            }
        }
        let from = since.unwrap_or(0);
        if !self.private {
            for o in own {
                let _ = match o {
                    "history" => self.store.clear_history(from, i64::MAX).map(|_| ()),
                    "downloads" => self.store.dl_remove(None).map(|_| ()),
                    _ => self.store.clear_perms(None).map(|_| ()),
                };
            }
        }
        self.grants = SessionGrants::default();
        if engine == 0 {
            return self.reply(id, Ok(json!(true)));
        }
        self.run_job(Job::Clear {
            req: id,
            kinds: engine,
            since,
        });
    }

    fn delete_profile(&mut self, id: u32, name: String) {
        if name == self.profile || name == "default" || !s_browser::store::valid_profile(&name) {
            return self.reply(id, Err("brw.prof.active".into()));
        }
        // a window of that profile is open: its command pipe answers
        if let Some(sid) = s_ai::pipe::win::user_sid() {
            let pipe = s_browser::gateway::cmd_pipe(&sid, &self.data.to_string_lossy(), &name);
            if std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&pipe)
                .is_ok()
            {
                return self.reply(id, Err("brw.prof.open".into()));
            }
        }
        self.run_job(Job::DeleteProfile { req: id, name });
    }

    fn run_job(&mut self, job: Job) {
        let Some(env) = self.env.clone() else { return };
        let n = self.next_job;
        self.next_job += 1;
        let profile = match &job {
            Job::DeleteProfile { name, .. } => name.clone(),
            Job::Clear { .. } => self.opts().profile,
        };
        let private = self.private && matches!(job, Job::Clear { .. });
        self.jobs.insert(n, job);
        let Ok(env10) = env.cast::<ICoreWebView2Environment10>() else {
            return;
        };
        unsafe {
            let Ok(opts) = env10.CreateCoreWebView2ControllerOptions() else {
                return;
            };
            let w = wide(&profile);
            let _ = opts.SetProfileName(PCWSTR(w.as_ptr()));
            let _ = opts.SetIsInPrivateModeEnabled(private);
            let h =
                CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |res, ctl| {
                    post(Ev::ToolView {
                        job: n,
                        ctl: if res.is_ok() { ctl } else { None },
                    });
                    Ok(())
                }));
            let _ = env10.CreateCoreWebView2ControllerWithOptions(self.hwnd, &opts, &h);
        }
    }

    fn on_tool(&mut self, job: u32, ctl: Option<ICoreWebView2Controller>) {
        let Some(j) = self.jobs.remove(&job) else {
            return;
        };
        let profile = ctl
            .as_ref()
            .and_then(|c| unsafe { c.CoreWebView2() }.ok())
            .and_then(|w| w.cast::<ICoreWebView2_13>().ok())
            .and_then(|w| unsafe { w.Profile() }.ok());
        match j {
            Job::Clear { req, kinds, since } => {
                let Some(p2) = profile.and_then(|p| p.cast::<ICoreWebView2Profile2>().ok()) else {
                    return self.reply(req, Err("brw.err.clear".into()));
                };
                let c2 = ctl.clone();
                let h = ClearBrowsingDataCompletedHandler::create(Box::new(move |res| {
                    if let Some(c) = &c2 {
                        unsafe {
                            let _ = c.Close();
                        }
                    }
                    post(Ev::Cleared {
                        req,
                        ok: res.is_ok(),
                    });
                    Ok(())
                }));
                unsafe {
                    let k = COREWEBVIEW2_BROWSING_DATA_KINDS(kinds);
                    let r = match since {
                        Some(s) => p2.ClearBrowsingDataInTimeRange(
                            k,
                            s as f64 / 1000.0,
                            (now() as f64 / 1000.0) + 60.0,
                            &h,
                        ),
                        None => p2.ClearBrowsingData(k, &h),
                    };
                    if r.is_err() {
                        self.reply(req, Err("brw.err.clear".into()));
                    }
                }
            }
            Job::DeleteProfile { req, name } => {
                let ok = profile
                    .and_then(|p| p.cast::<ICoreWebView2Profile8>().ok())
                    .is_some_and(|p8| unsafe { p8.Delete() }.is_ok());
                if let Some(c) = ctl {
                    unsafe {
                        let _ = c.Close();
                    }
                }
                let r = if ok {
                    self.store
                        .profile_forget(&name)
                        .map(|_| json!(true))
                        .map_err(|x| x.key().to_string())
                } else {
                    Err("brw.prof.engine".into())
                };
                self.reply(req, r);
                self.send_settings();
            }
        }
    }

    // ── task manager ──

    pub fn sample_tasks(&mut self, req: Option<u32>) {
        let Some(env13) = self
            .env
            .as_ref()
            .and_then(|e| e.cast::<ICoreWebView2Environment13>().ok())
        else {
            if let Some(r) = req {
                self.reply(r, Err("brw.tasks.unavailable".into()));
            }
            return;
        };
        let h = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |res, infos| {
            post(Ev::ProcInfos {
                infos: if res.is_ok() { infos } else { None },
                req,
            });
            Ok(())
        }));
        unsafe {
            let _ = env13.GetProcessExtendedInfos(&h);
        }
    }

    fn on_procs(
        &mut self,
        infos: Option<ICoreWebView2ProcessExtendedInfoCollection>,
        req: Option<u32>,
    ) {
        let mut raw: Vec<(u32, ProcKind, Vec<u32>)> =
            vec![(std::process::id(), ProcKind::Host, vec![])];
        if let Some(c) = infos {
            let mut n = 0u32;
            unsafe {
                let _ = c.Count(&mut n);
                for i in 0..n.min(256) {
                    let Ok(x) = c.GetValueAtIndex(i) else {
                        continue;
                    };
                    let Ok(pi) = x.ProcessInfo() else { continue };
                    let (mut pid, mut kind) = (0i32, COREWEBVIEW2_PROCESS_KIND(0));
                    let _ = pi.ProcessId(&mut pid);
                    let _ = pi.Kind(&mut kind);
                    let mut frames = vec![];
                    if let Ok(fc) = x.AssociatedFrameInfos()
                        && let Ok(it) = fc.GetIterator()
                    {
                        let mut has = windows::core::BOOL(0);
                        let _ = it.HasCurrent(&mut has);
                        let mut guard = 0;
                        while has.as_bool() && guard < 512 {
                            guard += 1;
                            if let Ok(f) = it.GetCurrent()
                                && let Ok(f2) = f.cast::<ICoreWebView2FrameInfo2>()
                            {
                                let mut id = 0u32;
                                let _ = f2.FrameId(&mut id);
                                frames.push(id);
                            }
                            let _ = it.MoveNext(&mut has);
                        }
                    }
                    raw.push((pid as u32, ProcKind::from_engine(kind.0), frames));
                }
            }
        }
        let main: Vec<(TabId, u32)> = self.views.iter().map(|(t, v)| (*t, v.frame)).collect();
        let at = Instant::now();
        let mut rows: Vec<Row> = vec![];
        for (pid, kind, frames) in raw {
            let s = crate::procs::sample(pid);
            let cpu = s.as_ref().and_then(|s| {
                let prev = self.cpu_prev.insert(pid, (s.cpu_100ns, at));
                prev.and_then(|(c, t)| {
                    taskman::cpu_percent(c, s.cpu_100ns, at.duration_since(t).as_millis() as u64)
                })
            });
            let owner = if kind == ProcKind::Host {
                Owner::Browser
            } else {
                taskman::owner(kind, &frames, &main)
            };
            rows.push(Row {
                pid,
                kind,
                owner,
                private_bytes: s.as_ref().map(|s| s.private),
                working_set: s.as_ref().map(|s| s.working_set),
                cpu,
            });
        }
        let total: u64 = rows.iter().filter_map(|r| r.private_bytes).sum();
        let v = json!({"rows": rows, "totalPrivate": total, "tabs": self.tabs.tabs.iter().map(|t| json!({"id": t.id, "title": t.title, "life": t.life})).collect::<Vec<_>>()});
        match req {
            Some(r) => self.reply(r, Ok(v)),
            None => self.send(json!({"t": "tasks", "data": v})),
        }
    }

    pub fn timer(&mut self, id: usize) {
        match id {
            TIMER_SAVER => self.saver_tick(),
            TIMER_SESSION => {
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), TIMER_SESSION);
                }
                self.save_session();
            }
            TIMER_TASKS if self.tasks_open => self.sample_tasks(None),
            _ => {}
        }
    }
}

fn n_or(x: Option<TabId>) -> TabId {
    x.unwrap_or(0)
}

fn risk_key(r: Risk) -> &'static str {
    match r {
        Risk::Normal => "normal",
        Risk::Executable => "executable",
        Risk::Macro => "macro",
        Risk::Archive => "archive",
    }
}
fn state_key(s: DlState) -> &'static str {
    match s {
        DlState::InProgress => "inProgress",
        DlState::Paused => "paused",
        DlState::Completed => "completed",
        DlState::Cancelled => "cancelled",
        DlState::Interrupted => "interrupted",
        DlState::Failed => "failed",
    }
}
