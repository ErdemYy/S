//! Engine views for web tabs. Each loaded tab has one WebView2 controller; nothing is created for a tab that is not
//! shown (lazy). A web view gets no host object, no web messaging, no script injected at document creation and no
//! virtual host mapping: it is an ordinary browser tab and cannot reach SBrowser's or S's native code.
use crate::ev::{Ev, TabId, post};
use crate::util::{get_bool, take, wide};
use std::sync::atomic::{AtomicI64, Ordering};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::{HWND, RECT};
use windows::core::Interface;

/// Event handlers currently registered on web views (lifecycle QA: must return to the baseline after tabs close).
pub static LIVE_HANDLERS: AtomicI64 = AtomicI64::new(0);
/// Web views currently alive.
pub static LIVE_VIEWS: AtomicI64 = AtomicI64::new(0);

#[derive(Clone, Copy)]
enum H {
    NavStarting,
    FrameNav,
    NavCompleted,
    Source,
    Title,
    History,
    Favicon,
    Audio,
    FullScreen,
    ProcessFailed,
    CloseRequested,
    NewWindow,
    Permission,
    ScreenCapture,
    Download,
    Cert,
    External,
    Accel,
}

pub struct View {
    pub ctl: ICoreWebView2Controller,
    pub wv: ICoreWebView2,
    tokens: Vec<(H, i64)>,
    pub frame: u32,
    pub visible: bool,
}

pub struct Opts {
    pub profile: String,
    pub private: bool,
    pub devtools: bool,
    pub smart_screen: bool,
    pub tracking: i32,
    pub dark: bool,
}

/// Starts creating a web view for `tab` (asynchronous; completion arrives as `Ev::ViewCreated`).
pub fn create(
    env: &ICoreWebView2Environment,
    parent: HWND,
    tab: TabId,
    o: &Opts,
    popup: Option<(
        ICoreWebView2NewWindowRequestedEventArgs,
        ICoreWebView2Deferral,
    )>,
) -> windows::core::Result<()> {
    let env10: ICoreWebView2Environment10 = env.cast()?;
    let opts = unsafe { env10.CreateCoreWebView2ControllerOptions()? };
    let name = wide(&o.profile);
    unsafe {
        opts.SetProfileName(windows::core::PCWSTR(name.as_ptr()))?;
        opts.SetIsInPrivateModeEnabled(o.private)?;
    }
    let mut popup = popup;
    let handler =
        CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |res, ctl| {
            let ctl = if res.is_ok() { ctl } else { None };
            post(Ev::ViewCreated {
                tab,
                ctl,
                popup: popup.take(),
            });
            Ok(())
        }));
    unsafe { env10.CreateCoreWebView2ControllerWithOptions(parent, &opts, &handler) }
}

/// Configures a fresh controller and registers the tab's event handlers.
pub fn attach(tab: TabId, ctl: ICoreWebView2Controller, o: &Opts) -> windows::core::Result<View> {
    let wv = unsafe { ctl.CoreWebView2()? };
    unsafe {
        let s = wv.Settings()?;
        s.SetIsScriptEnabled(true)?;
        // the decisive boundary: no message channel and no host objects for web content
        s.SetIsWebMessageEnabled(false)?;
        s.SetAreHostObjectsAllowed(false)?;
        s.SetAreDefaultScriptDialogsEnabled(true)?;
        s.SetIsStatusBarEnabled(true)?;
        s.SetAreDevToolsEnabled(o.devtools)?;
        s.SetAreDefaultContextMenusEnabled(true)?;
        s.SetIsZoomControlEnabled(true)?;
        s.SetIsBuiltInErrorPageEnabled(true)?;
        if let Ok(s4) = s.cast::<ICoreWebView2Settings4>() {
            // S Browser has no password manager; the engine's autofill stays off (BROWSER_SECURITY_MODEL §9)
            s4.SetIsPasswordAutosaveEnabled(false)?;
            s4.SetIsGeneralAutofillEnabled(false)?;
        }
        if let Ok(s8) = s.cast::<ICoreWebView2Settings8>() {
            s8.SetIsReputationCheckingRequired(o.smart_screen)?;
        }
        if let Ok(w13) = wv.cast::<ICoreWebView2_13>()
            && let Ok(p) = w13.Profile()
        {
            p.SetPreferredColorScheme(if o.dark {
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
            } else {
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO
            })?;
            if let Ok(p3) = p.cast::<ICoreWebView2Profile3>() {
                let _ = p3.SetPreferredTrackingPreventionLevel(
                    COREWEBVIEW2_TRACKING_PREVENTION_LEVEL(o.tracking),
                );
            }
        }
        if let Ok(c2) = ctl.cast::<ICoreWebView2Controller2>() {
            c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: 255,
                G: 255,
                B: 255,
            })?;
        }
    }
    let mut v = View {
        ctl,
        wv,
        tokens: vec![],
        frame: 0,
        visible: false,
    };
    if let Err(e) = register(tab, &mut v) {
        // handlers added before the failure are removed again (close() balances both counters)
        LIVE_VIEWS.fetch_add(1, Ordering::SeqCst);
        v.close();
        return Err(e);
    }
    if let Ok(w20) = v.wv.cast::<ICoreWebView2_20>() {
        let mut f = 0u32;
        if unsafe { w20.FrameId(&mut f) }.is_ok() {
            v.frame = f;
        }
    }
    LIVE_VIEWS.fetch_add(1, Ordering::SeqCst);
    Ok(v)
}

fn register(tab: TabId, v: &mut View) -> windows::core::Result<()> {
    let wv = v.wv.clone();
    let mut add = |h: H, t: i64| {
        LIVE_HANDLERS.fetch_add(1, Ordering::SeqCst);
        v.tokens.push((h, t));
    };
    unsafe {
        let mut t = 0i64;
        wv.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let url = take(|p| a.Uri(p));
                    // synchronous policy: privileged and local schemes never load in a web tab
                    if s_browser::addr::nav_policy(&url) == s_browser::addr::Nav::Block {
                        let _ = a.SetCancel(true);
                    }
                    post(Ev::NavStarting { tab, url });
                }
                Ok(())
            })),
            &mut t,
        )?;
        add(H::NavStarting, t);
        // the same policy for frames inside the page (file:, privileged schemes, the browser interface origin)
        wv.add_FrameNavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let url = take(|p| a.Uri(p));
                    if s_browser::addr::nav_policy(&url) != s_browser::addr::Nav::Allow {
                        let _ = a.SetCancel(true);
                    }
                }
                Ok(())
            })),
            &mut t,
        )?;
        add(H::FrameNav, t);
        wv.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, a| {
                let (mut ok, mut status) = (false, 0);
                if let Some(a) = a {
                    ok = get_bool(|b| a.IsSuccess(b));
                    let mut st = COREWEBVIEW2_WEB_ERROR_STATUS(0);
                    let _ = a.WebErrorStatus(&mut st);
                    status = st.0;
                }
                post(Ev::NavCompleted { tab, ok, status });
                Ok(())
            })),
            &mut t,
        )?;
        add(H::NavCompleted, t);
        wv.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |_, _| {
                post(Ev::Source { tab });
                Ok(())
            })),
            &mut t,
        )?;
        add(H::Source, t);
        wv.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |_, _| {
                post(Ev::Title { tab });
                Ok(())
            })),
            &mut t,
        )?;
        add(H::Title, t);
        wv.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                post(Ev::History { tab });
                Ok(())
            })),
            &mut t,
        )?;
        add(H::History, t);
        wv.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |_, _| {
                post(Ev::FullScreen { tab });
                Ok(())
            })),
            &mut t,
        )?;
        add(H::FullScreen, t);
        wv.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, a| {
                let mut k = COREWEBVIEW2_PROCESS_FAILED_KIND(0);
                if let Some(a) = a {
                    let _ = a.ProcessFailedKind(&mut k);
                }
                post(Ev::ProcessFailed { tab, kind: k.0 });
                Ok(())
            })),
            &mut t,
        )?;
        add(H::ProcessFailed, t);
        wv.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                post(Ev::CloseRequested { tab });
                Ok(())
            })),
            &mut t,
        )?;
        add(H::CloseRequested, t);
        wv.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    // every pop-up goes through the central policy; nothing opens a view by itself
                    let _ = a.SetHandled(true);
                    if let Ok(d) = a.GetDeferral() {
                        post(Ev::NewWindow {
                            tab,
                            args: a,
                            deferral: d,
                        });
                    }
                }
                Ok(())
            })),
            &mut t,
        )?;
        add(H::NewWindow, t);
        wv.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a
                    && let Ok(d) = a.GetDeferral()
                {
                    post(Ev::Permission {
                        tab,
                        args: a,
                        deferral: d,
                    });
                }
                Ok(())
            })),
            &mut t,
        )?;
        add(H::Permission, t);
        if let Ok(w4) = wv.cast::<ICoreWebView2_4>() {
            w4.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        // S Browser shows its own download list; the engine's bubble stays hidden
                        let _ = a.SetHandled(true);
                        if let Ok(d) = a.GetDeferral() {
                            post(Ev::Download {
                                tab,
                                args: a,
                                deferral: d,
                            });
                        }
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            add(H::Download, t);
        }
        if let Ok(w8) = wv.cast::<ICoreWebView2_8>() {
            w8.add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |_, _| {
                    post(Ev::Audio { tab });
                    Ok(())
                })),
                &mut t,
            )?;
            add(H::Audio, t);
        }
        if let Ok(w14) = wv.cast::<ICoreWebView2_14>() {
            // certificate errors keep the engine's blocking error page; S Browser never bypasses them
            w14.add_ServerCertificateErrorDetected(
                &ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        let url = take(|p| a.RequestUri(p));
                        let mut st = COREWEBVIEW2_WEB_ERROR_STATUS(0);
                        let _ = a.ErrorStatus(&mut st);
                        let _ = a.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_DEFAULT);
                        post(Ev::CertError {
                            tab,
                            url,
                            status: st.0,
                        });
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            add(H::Cert, t);
        }
        if let Ok(w15) = wv.cast::<ICoreWebView2_15>() {
            w15.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |_, _| {
                    post(Ev::Favicon { tab });
                    Ok(())
                })),
                &mut t,
            )?;
            add(H::Favicon, t);
        }
        if let Ok(w18) = wv.cast::<ICoreWebView2_18>() {
            // other programs (mailto:, an app's scheme): refused list cancelled here; the rest gets the engine's own
            // confirmation dialog
            w18.add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        let uri = take(|p| a.Uri(p));
                        let scheme = uri.split(':').next().unwrap_or_default();
                        if s_browser::addr::external_refused(scheme)
                            || s_browser::addr::nav_policy(&uri) != s_browser::addr::Nav::External
                        {
                            let _ = a.SetCancel(true);
                        }
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            add(H::External, t);
        }
        if let Ok(w27) = wv.cast::<ICoreWebView2_27>() {
            w27.add_ScreenCaptureStarting(
                &ScreenCaptureStartingEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a
                        && let Ok(d) = a.GetDeferral()
                    {
                        post(Ev::ScreenCapture {
                            tab,
                            args: a,
                            deferral: d,
                        });
                    }
                    Ok(())
                })),
                &mut t,
            )?;
            add(H::ScreenCapture, t);
        }
        v.ctl.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a
                    && let Some(vk) = crate::keys::browser_key(&a)
                {
                    let _ = a.SetHandled(true);
                    post(Ev::Key { vk });
                }
                Ok(())
            })),
            &mut t,
        )?;
        add(H::Accel, t);
    }
    Ok(())
}

impl View {
    pub fn set_bounds(&self, r: RECT) {
        unsafe {
            let _ = self.ctl.SetBounds(r);
        }
    }
    pub fn show(&mut self, on: bool) {
        if self.visible != on {
            self.visible = on;
            unsafe {
                let _ = self.ctl.SetIsVisible(on);
            }
        }
    }
    pub fn navigate(&self, url: &str) {
        let w = wide(url);
        unsafe {
            let _ = self.wv.Navigate(windows::core::PCWSTR(w.as_ptr()));
        }
    }
    pub fn url(&self) -> String {
        take(|p| unsafe { self.wv.Source(p) })
    }
    pub fn title(&self) -> String {
        take(|p| unsafe { self.wv.DocumentTitle(p) })
    }
    pub fn can(&self) -> (bool, bool) {
        unsafe {
            (
                get_bool(|b| self.wv.CanGoBack(b)),
                get_bool(|b| self.wv.CanGoForward(b)),
            )
        }
    }
    pub fn audible(&self) -> bool {
        self.wv
            .cast::<ICoreWebView2_8>()
            .is_ok_and(|w| get_bool(|b| unsafe { w.IsDocumentPlayingAudio(b) }))
    }
    pub fn fullscreen(&self) -> bool {
        get_bool(|b| unsafe { self.wv.ContainsFullScreenElement(b) })
    }
    pub fn set_muted(&self, on: bool) {
        if let Ok(w) = self.wv.cast::<ICoreWebView2_8>() {
            unsafe {
                let _ = w.SetIsMuted(on);
            }
        }
    }
    pub fn suspended(&self) -> bool {
        self.wv
            .cast::<ICoreWebView2_3>()
            .is_ok_and(|w| get_bool(|b| unsafe { w.IsSuspended(b) }))
    }
    /// `TrySuspend` (view must be hidden). The engine's answer arrives as `Ev::Suspended`.
    pub fn try_suspend(&self, tab: TabId) -> bool {
        let Ok(w) = self.wv.cast::<ICoreWebView2_3>() else {
            return false;
        };
        let h = TrySuspendCompletedHandler::create(Box::new(move |res, ok| {
            post(Ev::Suspended {
                tab,
                ok: res.is_ok() && ok,
            });
            Ok(())
        }));
        unsafe { w.TrySuspend(&h) }.is_ok()
    }
    pub fn resume(&self) {
        if let Ok(w) = self.wv.cast::<ICoreWebView2_3>() {
            unsafe {
                let _ = w.Resume();
            }
        }
    }
    /// Engine memory target (never combined with suspension, per the WebView2 documentation).
    pub fn low_memory(&self, low: bool) {
        if let Ok(w) = self.wv.cast::<ICoreWebView2_19>() {
            unsafe {
                let _ = w.SetMemoryUsageTargetLevel(if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                });
            }
        }
    }
    /// Removes every handler and closes the controller; the engine releases the view's resources.
    pub fn close(mut self) {
        unsafe {
            let wv = &self.wv;
            for (h, t) in self.tokens.drain(..) {
                let r = match h {
                    H::NavStarting => wv.remove_NavigationStarting(t),
                    H::FrameNav => wv.remove_FrameNavigationStarting(t),
                    H::NavCompleted => wv.remove_NavigationCompleted(t),
                    H::Source => wv.remove_SourceChanged(t),
                    H::Title => wv.remove_DocumentTitleChanged(t),
                    H::History => wv.remove_HistoryChanged(t),
                    H::FullScreen => wv.remove_ContainsFullScreenElementChanged(t),
                    H::ProcessFailed => wv.remove_ProcessFailed(t),
                    H::CloseRequested => wv.remove_WindowCloseRequested(t),
                    H::NewWindow => wv.remove_NewWindowRequested(t),
                    H::Permission => wv.remove_PermissionRequested(t),
                    H::Download => wv
                        .cast::<ICoreWebView2_4>()
                        .and_then(|w| w.remove_DownloadStarting(t)),
                    H::Audio => wv
                        .cast::<ICoreWebView2_8>()
                        .and_then(|w| w.remove_IsDocumentPlayingAudioChanged(t)),
                    H::Cert => wv
                        .cast::<ICoreWebView2_14>()
                        .and_then(|w| w.remove_ServerCertificateErrorDetected(t)),
                    H::Favicon => wv
                        .cast::<ICoreWebView2_15>()
                        .and_then(|w| w.remove_FaviconChanged(t)),
                    H::External => wv
                        .cast::<ICoreWebView2_18>()
                        .and_then(|w| w.remove_LaunchingExternalUriScheme(t)),
                    H::ScreenCapture => wv
                        .cast::<ICoreWebView2_27>()
                        .and_then(|w| w.remove_ScreenCaptureStarting(t)),
                    H::Accel => self.ctl.remove_AcceleratorKeyPressed(t),
                };
                let _ = r;
                LIVE_HANDLERS.fetch_sub(1, Ordering::SeqCst);
            }
            let _ = self.ctl.Close();
        }
        LIVE_VIEWS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Favicon of the current page as PNG bytes (asynchronous).
pub fn favicon(wv: &ICoreWebView2, done: impl FnOnce(Option<Vec<u8>>) + 'static) {
    let Ok(w15) = wv.cast::<ICoreWebView2_15>() else {
        return done(None);
    };
    let mut done = Some(done);
    let h = GetFaviconCompletedHandler::create(Box::new(move |res, stream| {
        let bytes = if res.is_ok() {
            stream.and_then(|s| crate::util_stream::read_all(&s, 256 * 1024))
        } else {
            None
        };
        if let Some(d) = done.take() {
            d(bytes);
        }
        Ok(())
    }));
    unsafe {
        let _ = w15.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &h);
    }
}
