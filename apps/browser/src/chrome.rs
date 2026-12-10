//! The trusted browser interface (address bar, tabs, panels, internal pages). It is a separate WebView2 view in its
//! own in-private profile, loaded only from files compiled into SBrowser.exe and served under a reserved host name
//! (`https://sbrowser.invalid`, RFC 6761). It can never navigate elsewhere, never opens windows and is the only view
//! whose web messages the host reads. Web tabs are separate views and cannot script it.
use crate::ev::{Ev, post};
use crate::util::{take, wide};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::HWND;
use windows::core::{Interface, PCWSTR};

pub const ORIGIN: &str = "https://sbrowser.invalid";
pub const PROFILE: &str = "sbrowser-ui";

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

fn asset(path: &str) -> Option<(&'static [u8], &'static str)> {
    Some(match path {
        "/" | "/index.html" => (
            include_bytes!("../ui/index.html").as_slice(),
            "text/html; charset=utf-8",
        ),
        "/chrome.css" => (
            include_bytes!("../ui/chrome.css").as_slice(),
            "text/css; charset=utf-8",
        ),
        "/chrome.js" => (
            include_bytes!("../ui/chrome.js").as_slice(),
            "text/javascript; charset=utf-8",
        ),
        "/i18n.js" => (
            include_bytes!("../ui/i18n.js").as_slice(),
            "text/javascript; charset=utf-8",
        ),
        "/tokens.css" => (
            include_bytes!("../../../design/tokens/tokens.css").as_slice(),
            "text/css; charset=utf-8",
        ),
        "/logo.svg" => (
            include_bytes!("../../../design/brand/final/s-logo-signal.svg").as_slice(),
            "image/svg+xml",
        ),
        _ => return None,
    })
}

pub fn create(env: &ICoreWebView2Environment, parent: HWND) -> windows::core::Result<()> {
    let env10: ICoreWebView2Environment10 = env.cast()?;
    let opts = unsafe { env10.CreateCoreWebView2ControllerOptions()? };
    let name = wide(PROFILE);
    unsafe {
        opts.SetProfileName(PCWSTR(name.as_ptr()))?;
        opts.SetIsInPrivateModeEnabled(true)?;
    }
    let h = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |res, ctl| {
        post(Ev::ChromeCreated(if res.is_ok() { ctl } else { None }));
        Ok(())
    }));
    unsafe { env10.CreateCoreWebView2ControllerWithOptions(parent, &opts, &h) }
}

/// Settings, asset server and guards of the interface view; then loads it.
pub fn setup(
    env: &ICoreWebView2Environment,
    ctl: &ICoreWebView2Controller,
    test: bool,
    dark: bool,
) -> windows::core::Result<ICoreWebView2> {
    let wv = unsafe { ctl.CoreWebView2()? };
    unsafe {
        let s = wv.Settings()?;
        s.SetAreDevToolsEnabled(test)?;
        s.SetAreDefaultContextMenusEnabled(false)?;
        s.SetIsStatusBarEnabled(false)?;
        s.SetIsZoomControlEnabled(false)?;
        s.SetAreHostObjectsAllowed(false)?;
        s.SetIsWebMessageEnabled(true)?;
        s.SetAreDefaultScriptDialogsEnabled(false)?;
        if let Ok(s3) = s.cast::<ICoreWebView2Settings3>() {
            s3.SetAreBrowserAcceleratorKeysEnabled(false)?;
        }
        if let Ok(s4) = s.cast::<ICoreWebView2Settings4>() {
            s4.SetIsPasswordAutosaveEnabled(false)?;
            s4.SetIsGeneralAutofillEnabled(false)?;
        }
        let bg = if dark { (8, 8, 9) } else { (245, 245, 247) };
        if let Ok(c2) = ctl.cast::<ICoreWebView2Controller2>() {
            c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: bg.0,
                G: bg.1,
                B: bg.2,
            })?;
        }

        let filter = wide(&format!("{ORIGIN}/*"));
        wv.AddWebResourceRequestedFilter(
            PCWSTR(filter.as_ptr()),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
        let env2 = env.clone();
        let mut t = 0i64;
        wv.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let req = a.Request()?;
                let uri = take(|p| req.Uri(p));
                let path = uri
                    .strip_prefix(ORIGIN)
                    .map(|p| p.split(['?', '#']).next().unwrap_or("/"))
                    .unwrap_or("");
                let (status, reason, body, ctype) = match asset(path) {
                    Some((b, c)) => (200, "OK", b, c),
                    None => (404, "Not Found", b"".as_slice(), "text/plain"),
                };
                let headers = wide(&format!(
                    "Content-Type: {ctype}\r\nContent-Security-Policy: {CSP}\r\nX-Content-Type-Options: nosniff\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer"
                ));
                let stream = crate::util_stream::mem_stream(body);
                let reason = wide(reason);
                let resp = env2.CreateWebResourceResponse(stream.as_ref(), status, PCWSTR(reason.as_ptr()), PCWSTR(headers.as_ptr()))?;
                a.SetResponse(&resp)?;
                Ok(())
            })),
            &mut t,
        )?;
        // the interface never leaves its own origin
        wv.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let url = take(|p| a.Uri(p));
                    if !url.starts_with(&format!("{ORIGIN}/")) {
                        a.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut t,
        )?;
        wv.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    a.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut t,
        )?;
        wv.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let src = take(|p| a.Source(p));
                    if src.starts_with(&format!("{ORIGIN}/")) {
                        let json = take(|p| a.WebMessageAsJson(p));
                        if json.len() <= 2 * 1024 * 1024 {
                            post(Ev::ChromeMsg(json));
                        }
                    }
                }
                Ok(())
            })),
            &mut t,
        )?;
        ctl.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a
                    && let Some(vk) = crate::keys::browser_key_in(&a, true)
                {
                    a.SetHandled(true)?;
                    post(Ev::Key { vk });
                }
                Ok(())
            })),
            &mut t,
        )?;
        let start = wide(&format!("{ORIGIN}/index.html"));
        wv.Navigate(PCWSTR(start.as_ptr()))?;
    }
    Ok(wv)
}

/// Sends a JSON value to the interface.
pub fn send(wv: &ICoreWebView2, v: &serde_json::Value) {
    let s = wide(&v.to_string());
    unsafe {
        let _ = wv.PostWebMessageAsJson(PCWSTR(s.as_ptr()));
    }
}
