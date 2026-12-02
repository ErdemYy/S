//! Navigation guard for the main webview (defense in depth, Phase 03S).
//!
//! The capability in `capabilities/main.json` only grants IPC to the app's own (local) origin, so a page
//! from elsewhere would never get native access. This guard additionally keeps the main window on the
//! bundled frontend: top-level navigation to any other origin is refused and `window.open` never creates
//! a window. S has no feature that loads external pages; links to the web are not opened from the webview.
use tauri::Url;

/// Vite dev server origin (`devUrl` in tauri.conf.json). Only accepted in debug builds.
const DEV_HOST: &str = "127.0.0.1";
const DEV_PORT: u16 = 1420;

/// True if `url` is the app's own frontend: `tauri://localhost/…` or `http(s)://tauri.localhost/…`
/// (Windows/WebView2 form). With `dev`, the local Vite dev server is accepted as well.
pub fn is_app_url(url: &Url, dev: bool) -> bool {
    let host = url.host_str().unwrap_or("");
    match url.scheme() {
        "tauri" => host == "localhost" && url.port().is_none(),
        "http" | "https" if host == "tauri.localhost" => url.port().is_none(),
        "http" if dev => host == DEV_HOST && url.port() == Some(DEV_PORT),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::Url;

    fn ok(u: &str, dev: bool) -> bool {
        is_app_url(&Url::parse(u).unwrap(), dev)
    }

    #[test]
    fn app_origins_are_allowed() {
        assert!(ok("http://tauri.localhost/", false));
        assert!(ok(
            "https://tauri.localhost/index.html#/system/processes",
            false
        ));
        assert!(ok("tauri://localhost/index.html", false));
        assert!(ok("http://127.0.0.1:1420/#/home", true));
    }

    #[test]
    fn foreign_origins_are_refused() {
        for u in [
            "https://example.com/",
            "http://tauri.localhost.example.com/",
            "http://example.com/?tauri.localhost",
            "http://tauri.localhost:8080/",
            "https://localhost/",
            "file:///C:/Windows/win.ini",
            "javascript:alert(1)",
            "data:text/html,<p>x</p>",
            "about:blank",
            "ms-settings:privacy",
            "tauri://evil/",
            "http://127.0.0.1:1421/",
        ] {
            assert!(!ok(u, false), "{u} must be refused (release)");
            assert!(!ok(u, true), "{u} must be refused (debug)");
        }
    }

    #[test]
    fn dev_server_only_in_debug() {
        assert!(!ok("http://127.0.0.1:1420/", false));
    }
}
