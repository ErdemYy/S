//! Application registry (Phase 05B): known apps resolved by `s-security::apps` + user-selected executables stored
//! by S. Also maps open windows to apps and hands out temporary window tokens.
use crate::model::*;
use s_persistence::Db;
use s_security::apps::{self, AppError, AppSource, CustomExe, KnownApp, Resolved};
use s_window::{RawWindow, WindowKey};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct ResolvedApp {
    pub app: AppRef,
    pub label: String,
    pub status: AppStatus,
    /// Some only when `status == Available`
    pub res: Option<Resolved>,
    /// stored fingerprint of a user-selected executable
    pub custom: Option<CustomExe>,
}

impl ResolvedApp {
    pub fn console(&self) -> bool {
        matches!(&self.app, AppRef::Known(k) if k.console())
    }
    pub fn ai(&self) -> bool {
        matches!(&self.app, AppRef::Known(k) if k.ai())
    }
}

pub struct Registry {
    pub apps: Vec<ResolvedApp>,
}

impl Registry {
    pub fn load(db: Option<&Db>) -> Self {
        let mut out: Vec<ResolvedApp> = KnownApp::ALL
            .into_iter()
            .map(|k| {
                let r = apps::resolve(k);
                ResolvedApp {
                    app: AppRef::Known(k),
                    label: r
                        .as_ref()
                        .map(|r| r.label.clone())
                        .unwrap_or_else(|| default_label(k).into()),
                    status: if r.is_some() {
                        AppStatus::Available
                    } else {
                        AppStatus::NotInstalled
                    },
                    res: r,
                    custom: None,
                }
            })
            .collect();
        for row in db
            .and_then(|d| d.custom_apps_list().ok())
            .unwrap_or_default()
        {
            let stored = CustomExe {
                path: PathBuf::from(&row.path),
                size: row.size as u64,
                mtime: row.mtime,
                name: row.name.clone(),
            };
            let (status, res) = match apps::recheck(&stored) {
                Ok(c) => (
                    AppStatus::Available,
                    Some(Resolved {
                        exe: c.path,
                        label: row.name.clone(),
                        match_dir: None,
                        source: AppSource::UserSelected,
                    }),
                ),
                Err(
                    AppError::Changed
                    | AppError::Reparse
                    | AppError::Forbidden
                    | AppError::NotExecutable,
                ) => (AppStatus::Changed, None),
                Err(AppError::NotFound) => (AppStatus::NotInstalled, None),
            };
            out.push(ResolvedApp {
                app: AppRef::Custom(row.id),
                label: row.name,
                status,
                res,
                custom: Some(stored),
            });
        }
        Registry { apps: out }
    }

    pub fn get(&self, r: &AppRef) -> Option<&ResolvedApp> {
        self.apps.iter().find(|a| &a.app == r)
    }

    /// The registered app a window's process image belongs to (exact path first, then install folders).
    pub fn owner_of(&self, image: &str) -> Option<&ResolvedApp> {
        let avail = || self.apps.iter().filter(|a| a.res.is_some());
        avail()
            .find(|a| apps::eq_path(std::path::Path::new(image), &a.res.as_ref().unwrap().exe))
            .or_else(|| avail().find(|a| apps::owns(a.res.as_ref().unwrap(), image)))
    }

    pub fn owns(&self, app: &ResolvedApp, w: &RawWindow) -> bool {
        match (&app.res, &w.exe) {
            (Some(_), Some(img)) => self.owner_of(img).is_some_and(|o| o.app == app.app),
            _ => false,
        }
    }

    pub fn infos(&self, windows: Option<&[RawWindow]>) -> Vec<RegisteredApp> {
        self.apps
            .iter()
            .map(|a| RegisteredApp {
                app: a.app.clone(),
                label: a.label.clone(),
                status: a.status,
                source: a.res.as_ref().map(|r| r.source),
                location: a
                    .res
                    .as_ref()
                    .map(|r| r.exe.to_string_lossy().to_string())
                    .or_else(|| {
                        a.custom
                            .as_ref()
                            .map(|c| c.path.to_string_lossy().to_string())
                    })
                    .map(|p| display_path(&p)),
                console: a.console(),
                ai: a.ai(),
                project_tool: matches!(&a.app, AppRef::Known(k) if k.project_tool().is_some()),
                windows: windows.map(|ws| {
                    ws.iter()
                        .filter(|w| w.manage == s_window::Manage::Manageable && self.owns(a, w))
                        .count() as u32
                }),
            })
            .collect()
    }
}

/// `%LOCALAPPDATA%\…`, `%ProgramFiles%\…` or the user profile shortened — for display only.
pub fn display_path(p: &str) -> String {
    for k in [
        "LOCALAPPDATA",
        "APPDATA",
        "ProgramFiles(x86)",
        "ProgramFiles",
    ] {
        if let Ok(base) = std::env::var(k)
            && base.len() > 3
            && p.to_lowercase().starts_with(&base.to_lowercase())
        {
            return format!("%{k}%{}", &p[base.len()..]);
        }
    }
    s_security::redact::redact(p)
}

pub fn default_label(k: KnownApp) -> &'static str {
    match k {
        KnownApp::Explorer => "File Explorer",
        KnownApp::Terminal => "Terminal",
        KnownApp::VsCode => "Visual Studio Code",
        KnownApp::VisualStudio => "Visual Studio",
        KnownApp::JetBrains => "JetBrains IDE",
        KnownApp::ClaudeCli => "Claude Code CLI",
        KnownApp::CodexCli => "Codex CLI",
        KnownApp::UnityHub => "Unity Hub",
        KnownApp::Blender => "Blender",
        KnownApp::Obsidian => "Obsidian",
        KnownApp::Figma => "Figma",
        KnownApp::NotepadPlusPlus => "Notepad++",
        KnownApp::Chrome => "Google Chrome",
        KnownApp::Edge => "Microsoft Edge",
        KnownApp::Firefox => "Firefox",
        KnownApp::Steam => "Steam",
        KnownApp::Discord => "Discord",
        KnownApp::Spotify => "Spotify",
    }
}

/// Temporary window tokens (`h` + 16 hex). A token maps to the full identity (HWND, PID, process start); the
/// frontend never sees or sends a raw handle. Tokens of windows that disappeared are dropped on the next listing.
#[derive(Default)]
pub struct Tokens {
    inner: Mutex<(HashMap<String, WindowKey>, HashMap<WindowKey, String>)>,
}

impl Tokens {
    pub fn issue(&self, k: WindowKey) -> String {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(t) = g.1.get(&k) {
            return t.clone();
        }
        let t = format!("h{}", s_security::confirm::random_hex(8));
        g.0.insert(t.clone(), k);
        g.1.insert(k, t.clone());
        t
    }
    pub fn get(&self, token: &str) -> Option<WindowKey> {
        if !valid_window_token(token) {
            return None;
        }
        self.inner
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .0
            .get(token)
            .copied()
    }
    /// keep only tokens of windows still present
    pub fn retain(&self, alive: &[WindowKey]) {
        let mut g = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        g.0.retain(|_, k| alive.contains(k));
        g.1.retain(|k, _| alive.contains(k));
    }
}

pub fn valid_window_token(t: &str) -> bool {
    t.len() == 17
        && t.starts_with('h')
        && t[1..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_tokens_are_stable_opaque_and_pruned() {
        let t = Tokens::default();
        let k = WindowKey {
            hwnd: 0x1234,
            pid: 42,
            started: 99,
        };
        let a = t.issue(k);
        assert!(valid_window_token(&a));
        assert_eq!(t.issue(k), a, "stable while the window lives");
        assert_eq!(t.get(&a), Some(k));
        assert_eq!(
            t.get("h0000000000001234"),
            None,
            "a raw handle is not a token"
        );
        assert_eq!(t.get("4660"), None);
        t.retain(&[]);
        assert_eq!(t.get(&a), None, "dropped once the window is gone");
        let k2 = WindowKey { started: 100, ..k }; // same HWND + PID, new process instance
        assert_ne!(t.issue(k2), a);
    }

    #[test]
    fn registry_never_reports_missing_apps_as_available() {
        let r = Registry::load(None);
        assert_eq!(r.apps.len(), KnownApp::ALL.len());
        for a in &r.apps {
            assert_eq!(
                a.status == AppStatus::Available,
                a.res.is_some(),
                "{:?}",
                a.app
            );
            if let Some(res) = &a.res {
                assert!(res.exe.is_file(), "available app has a real executable");
            }
        }
    }
}
