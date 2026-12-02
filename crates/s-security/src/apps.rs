//! Application registry boundary (Phase 05B; SECURITY_MODEL §4, §17).
//! S can start exactly two kinds of applications for a workspace, always **without arguments**:
//! - a [`KnownApp`]: resolved here from fixed install locations, the Windows "App Paths" registration or the
//!   Phase 04 tool discovery — never from PATH, never from the frontend;
//! - a user-selected executable ([`vet_custom`]): picked in the native file dialog, then checked (local `.exe`,
//!   no reparse point, not a Windows system binary / shell / script host) and pinned by size + modification time.
//!   A changed file must be confirmed again before S starts it.
//!
//! Console tools (terminal, AI CLIs) can be started but their windows are hosted by the terminal application,
//! so they are reported as "launch only" (no layout).
use crate::launch::{
    self, LaunchError, ProjectCtx, ToolId, env_dir, first_exe, is_exe, spawn_program,
};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum KnownApp {
    Explorer,
    Terminal,
    VsCode,
    VisualStudio,
    JetBrains,
    ClaudeCli,
    CodexCli,
    UnityHub,
    Blender,
    Obsidian,
    Figma,
    NotepadPlusPlus,
    Chrome,
    Edge,
    Firefox,
    Steam,
    Discord,
    Spotify,
}

impl KnownApp {
    pub const ALL: [KnownApp; 18] = [
        KnownApp::Explorer,
        KnownApp::Terminal,
        KnownApp::VsCode,
        KnownApp::VisualStudio,
        KnownApp::JetBrains,
        KnownApp::ClaudeCli,
        KnownApp::CodexCli,
        KnownApp::UnityHub,
        KnownApp::Blender,
        KnownApp::Obsidian,
        KnownApp::Figma,
        KnownApp::NotepadPlusPlus,
        KnownApp::Chrome,
        KnownApp::Edge,
        KnownApp::Firefox,
        KnownApp::Steam,
        KnownApp::Discord,
        KnownApp::Spotify,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            KnownApp::Explorer => "explorer",
            KnownApp::Terminal => "terminal",
            KnownApp::VsCode => "vsCode",
            KnownApp::VisualStudio => "visualStudio",
            KnownApp::JetBrains => "jetBrains",
            KnownApp::ClaudeCli => "claudeCli",
            KnownApp::CodexCli => "codexCli",
            KnownApp::UnityHub => "unityHub",
            KnownApp::Blender => "blender",
            KnownApp::Obsidian => "obsidian",
            KnownApp::Figma => "figma",
            KnownApp::NotepadPlusPlus => "notepadPlusPlus",
            KnownApp::Chrome => "chrome",
            KnownApp::Edge => "edge",
            KnownApp::Firefox => "firefox",
            KnownApp::Steam => "steam",
            KnownApp::Discord => "discord",
            KnownApp::Spotify => "spotify",
        }
    }
    pub fn parse(s: &str) -> Option<KnownApp> {
        KnownApp::ALL.into_iter().find(|a| a.as_str() == s)
    }
    /// the matching Phase 04 project tool (opens the bound project instead of an empty window)
    pub fn project_tool(self) -> Option<ToolId> {
        Some(match self {
            KnownApp::Explorer => ToolId::Folder,
            KnownApp::Terminal => ToolId::Terminal,
            KnownApp::VsCode => ToolId::VsCode,
            KnownApp::VisualStudio => ToolId::VisualStudio,
            KnownApp::JetBrains => ToolId::JetBrains,
            KnownApp::ClaudeCli => ToolId::ClaudeCli,
            KnownApp::CodexCli => ToolId::CodexCli,
            _ => return None,
        })
    }
    /// console programs: windows belong to the terminal host → launch only, no layout
    pub fn console(self) -> bool {
        matches!(
            self,
            KnownApp::Terminal | KnownApp::ClaudeCli | KnownApp::CodexCli
        )
    }
    /// AI CLIs always need an explicit, per-activation confirmation (Phase 04 rule)
    pub fn ai(self) -> bool {
        matches!(self, KnownApp::ClaudeCli | KnownApp::CodexCli)
    }
}

/// A resolved application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub exe: PathBuf,
    pub label: String,
    /// windows of this app may belong to helper executables inside this folder (Electron/Squirrel, Steam)
    pub match_dir: Option<PathBuf>,
    /// where the path came from (shown for transparency)
    pub source: AppSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AppSource {
    /// fixed per-product install location
    InstallDir,
    /// `HKCU/HKLM\Software\Microsoft\Windows\CurrentVersion\App Paths`
    AppPaths,
    /// Phase 04 tool discovery
    ToolDiscovery,
    /// picked by the user in the file dialog
    UserSelected,
}

/// Resolve a known app on this computer. `None` = not installed (never shown as available).
pub fn resolve(app: KnownApp) -> Option<Resolved> {
    if let Some(tool) = app.project_tool() {
        let t = launch::discover(tool, &ProjectCtx::default());
        return t.exe.map(|exe| Resolved {
            exe,
            label: t.label,
            match_dir: None,
            source: AppSource::ToolDiscovery,
        });
    }
    let local = env_dir("LOCALAPPDATA");
    let pf = env_dir("ProgramFiles");
    let pf86 = env_dir("ProgramFiles(x86)");
    let roaming = env_dir("APPDATA");
    let fixed = |cands: Vec<Option<PathBuf>>, label: &str, dir: Option<PathBuf>| {
        first_exe(&cands).map(|exe| Resolved {
            exe,
            label: label.into(),
            match_dir: dir.filter(|d| d.is_dir()),
            source: AppSource::InstallDir,
        })
    };
    let via_app_paths = |name: &str, label: &str| {
        app_paths(name).map(|exe| Resolved {
            exe,
            label: label.into(),
            match_dir: None,
            source: AppSource::AppPaths,
        })
    };
    match app {
        KnownApp::UnityHub => fixed(
            vec![pf.as_ref().map(|p| p.join(r"Unity Hub\Unity Hub.exe"))],
            "Unity Hub",
            pf.as_ref().map(|p| p.join("Unity Hub")),
        ),
        KnownApp::Blender => newest_in(
            pf.as_ref().map(|p| p.join("Blender Foundation")),
            "blender.exe",
        )
        .map(|exe| Resolved {
            exe,
            label: "Blender".into(),
            match_dir: None,
            source: AppSource::InstallDir,
        })
        .or_else(|| via_app_paths("blender.exe", "Blender")),
        KnownApp::Obsidian => fixed(
            vec![
                local
                    .as_ref()
                    .map(|p| p.join(r"Programs\Obsidian\Obsidian.exe")),
                local.as_ref().map(|p| p.join(r"Obsidian\Obsidian.exe")),
            ],
            "Obsidian",
            None,
        ),
        // Squirrel installs: Figma.exe / Discord's app-x.y.z\Discord.exe; windows belong to executables in the folder
        KnownApp::Figma => fixed(
            vec![local.as_ref().map(|p| p.join(r"Figma\Figma.exe"))],
            "Figma",
            local.as_ref().map(|p| p.join("Figma")),
        ),
        KnownApp::Discord => newest_in(local.as_ref().map(|p| p.join("Discord")), "Discord.exe")
            .map(|exe| Resolved {
                exe,
                label: "Discord".into(),
                match_dir: local.as_ref().map(|p| p.join("Discord")),
                source: AppSource::InstallDir,
            }),
        KnownApp::NotepadPlusPlus => fixed(
            vec![pf.as_ref().map(|p| p.join(r"Notepad++\notepad++.exe"))],
            "Notepad++",
            None,
        )
        .or_else(|| via_app_paths("notepad++.exe", "Notepad++")),
        KnownApp::Chrome => fixed(
            vec![
                pf.as_ref()
                    .map(|p| p.join(r"Google\Chrome\Application\chrome.exe")),
                local
                    .as_ref()
                    .map(|p| p.join(r"Google\Chrome\Application\chrome.exe")),
            ],
            "Google Chrome",
            None,
        )
        .or_else(|| via_app_paths("chrome.exe", "Google Chrome")),
        KnownApp::Edge => fixed(
            vec![
                pf86.as_ref()
                    .map(|p| p.join(r"Microsoft\Edge\Application\msedge.exe")),
                pf.as_ref()
                    .map(|p| p.join(r"Microsoft\Edge\Application\msedge.exe")),
            ],
            "Microsoft Edge",
            None,
        )
        .or_else(|| via_app_paths("msedge.exe", "Microsoft Edge")),
        KnownApp::Firefox => fixed(
            vec![pf.as_ref().map(|p| p.join(r"Mozilla Firefox\firefox.exe"))],
            "Firefox",
            None,
        )
        .or_else(|| via_app_paths("firefox.exe", "Firefox")),
        KnownApp::Steam => fixed(
            vec![pf86.as_ref().map(|p| p.join(r"Steam\steam.exe"))],
            "Steam",
            pf86.as_ref().map(|p| p.join("Steam")),
        ),
        // the Microsoft Store build lives in WindowsApps (not startable by path) → reported as not installed
        KnownApp::Spotify => fixed(
            vec![roaming.as_ref().map(|p| p.join(r"Spotify\Spotify.exe"))],
            "Spotify",
            None,
        ),
        _ => None,
    }
}

/// `<base>\<versioned dir>\<exe>` with the highest directory name (Blender 4.2 / Discord app-1.0.9).
fn newest_in(base: Option<PathBuf>, exe: &str) -> Option<PathBuf> {
    let base = base?;
    let mut c: Vec<PathBuf> = std::fs::read_dir(&base)
        .ok()?
        .flatten()
        .map(|e| e.path().join(exe))
        .filter(|p| is_exe(p))
        .collect();
    c.sort_by_key(|p| {
        version_key(
            p.parent()
                .and_then(|d| d.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
        )
    });
    c.pop()
}
fn version_key(name: String) -> Vec<u32> {
    name.split(|ch: char| !ch.is_ascii_digit())
        .filter(|x| !x.is_empty())
        .filter_map(|x| x.parse().ok())
        .collect()
}

/// Windows "App Paths" registration (per-user first, then machine). Only an existing absolute `.exe` is accepted.
#[cfg(windows)]
fn app_paths(name: &str) -> Option<PathBuf> {
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{name}");
    for root in [
        windows_registry::CURRENT_USER,
        windows_registry::LOCAL_MACHINE,
    ] {
        if let Ok(k) = root.open(&key)
            && let Ok(v) = k.get_string("")
        {
            let p = PathBuf::from(v.trim().trim_matches('"'));
            if p.is_absolute() && is_exe(&p) && !is_reparse(&p) {
                return Some(p);
            }
        }
    }
    None
}
#[cfg(not(windows))]
fn app_paths(_name: &str) -> Option<PathBuf> {
    None
}

fn is_reparse(p: &Path) -> bool {
    std::fs::symlink_metadata(p)
        .map(|m| crate::scope::is_reparse_point(&m))
        .unwrap_or(true)
}

// ── user-selected executables ──
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AppError {
    NotFound,
    /// not a local, absolute `.exe` (network paths, scripts, shortcuts…)
    NotExecutable,
    /// shells, script hosts, Windows system binaries and S itself are never registered
    Forbidden,
    /// symbolic link / junction
    Reparse,
    /// the file changed since the user confirmed it
    Changed,
}

/// A vetted executable: canonical path + the fingerprint the user confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomExe {
    pub path: PathBuf,
    pub size: u64,
    /// modification time, ms since the Unix epoch
    pub mtime: i64,
    pub name: String,
}

/// Executable names that are never registered (shells, script hosts, system administration tools).
const DENY: &[&str] = &[
    "cmd.exe",
    "powershell.exe",
    "pwsh.exe",
    "powershell_ise.exe",
    "wscript.exe",
    "cscript.exe",
    "mshta.exe",
    "rundll32.exe",
    "regsvr32.exe",
    "reg.exe",
    "regedit.exe",
    "msiexec.exe",
    "certutil.exe",
    "bitsadmin.exe",
    "schtasks.exe",
    "sc.exe",
    "net.exe",
    "net1.exe",
    "taskkill.exe",
    "wmic.exe",
    "diskpart.exe",
    "bcdedit.exe",
    "cipher.exe",
    "vssadmin.exe",
    "wbadmin.exe",
    "installutil.exe",
    "msbuild.exe",
    "bash.exe",
    "sh.exe",
    "wsl.exe",
    "conhost.exe",
    "forfiles.exe",
    "runas.exe",
    "shutdown.exe",
    "takeown.exe",
    "icacls.exe",
    "mmc.exe",
    "control.exe",
    "msdt.exe",
    "python.exe",
    "pythonw.exe",
    "node.exe",
    "s.exe",
];

/// Validate a path the user picked in the native dialog. Everything under `%WINDIR%`, shells / script hosts and S
/// itself are refused.
pub fn vet_custom(picked: &Path) -> Result<CustomExe, AppError> {
    let s = picked.to_string_lossy();
    if !picked.is_absolute() || s.starts_with(r"\\") || s.len() < 4 || s.as_bytes()[1] != b':' {
        return Err(AppError::NotExecutable);
    }
    let meta = std::fs::symlink_metadata(picked).map_err(|_| AppError::NotFound)?;
    if crate::scope::is_reparse_point(&meta) {
        return Err(AppError::Reparse);
    }
    if !meta.is_file()
        || !picked
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        return Err(AppError::NotExecutable);
    }
    let canon = crate::scope::canonical(picked).map_err(|_| AppError::NotFound)?;
    let file = canon
        .file_name()
        .map(|f| f.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if DENY.contains(&file.as_str()) {
        return Err(AppError::Forbidden);
    }
    if let Some(win) = launch::windows_dir().and_then(|w| crate::scope::canonical(&w).ok())
        && crate::scope::is_within(&canon, &win)
    {
        return Err(AppError::Forbidden);
    }
    if let Ok(me) = std::env::current_exe().and_then(std::fs::canonicalize)
        && crate::scope::canonical(&me).is_ok_and(|m| m == canon)
    {
        return Err(AppError::Forbidden);
    }
    let name = canon
        .file_stem()
        .map(|f| f.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(CustomExe {
        size: meta.len(),
        mtime: mtime_ms(&meta),
        path: canon,
        name,
    })
}

fn mtime_ms(m: &std::fs::Metadata) -> i64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Re-check a stored custom app right before starting it: same vetting, same fingerprint.
pub fn recheck(stored: &CustomExe) -> Result<CustomExe, AppError> {
    let now = vet_custom(&stored.path)?;
    if now.path != stored.path || now.size != stored.size || now.mtime != stored.mtime {
        return Err(AppError::Changed);
    }
    Ok(now)
}

/// Start an application with **no arguments** in its own folder.
pub fn spawn_app(exe: &Path, console: bool) -> Result<u32, LaunchError> {
    let cwd = exe.parent().ok_or(LaunchError::BadInput)?;
    let no_args: [OsString; 0] = [];
    spawn_program(exe, &no_args, cwd, console)
}

/// Does a window's process image belong to this app? (exact path, or inside its install folder)
pub fn owns(r: &Resolved, image: &str) -> bool {
    let img = Path::new(image);
    eq_path(img, &r.exe)
        || r.match_dir
            .as_deref()
            .is_some_and(|d| crate::scope::is_within(img, d))
}
pub fn eq_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("s-apps-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn known_ids_round_trip_and_reject_free_text() {
        for a in KnownApp::ALL {
            assert_eq!(KnownApp::parse(a.as_str()), Some(a));
        }
        for bad in [
            "cmd",
            "C:\\Windows\\System32\\cmd.exe",
            "",
            "vscode --inspect",
        ] {
            assert_eq!(KnownApp::parse(bad), None);
        }
        assert!(
            KnownApp::Terminal.console() && KnownApp::ClaudeCli.ai() && !KnownApp::Figma.console()
        );
    }

    #[test]
    fn custom_executables_are_vetted() {
        let d = tmp("vet");
        let ok = d.join("Tool.exe");
        std::fs::write(&ok, b"MZ").unwrap();
        let v = vet_custom(&ok).unwrap();
        assert_eq!(v.name, "Tool");
        assert_eq!(v.size, 2);
        // scripts, shortcuts and relative / network paths
        for (f, e) in [
            ("run.bat", AppError::NotExecutable),
            ("x.lnk", AppError::NotExecutable),
            ("ps.ps1", AppError::NotExecutable),
        ] {
            std::fs::write(d.join(f), b"x").unwrap();
            assert_eq!(vet_custom(&d.join(f)), Err(e), "{f}");
        }
        assert_eq!(
            vet_custom(Path::new("Tool.exe")),
            Err(AppError::NotExecutable)
        );
        assert_eq!(
            vet_custom(Path::new(r"\\server\share\x.exe")),
            Err(AppError::NotExecutable)
        );
        assert_eq!(vet_custom(&d.join("missing.exe")), Err(AppError::NotFound));
        // a renamed shell is refused by name; real system binaries by location
        std::fs::write(d.join("cmd.exe"), b"MZ").unwrap();
        assert_eq!(vet_custom(&d.join("cmd.exe")), Err(AppError::Forbidden));
        if let Some(sys) = crate::command::system_dir() {
            assert_eq!(
                vet_custom(&sys.join("notepad.exe")),
                Err(AppError::Forbidden)
            );
        }
        // a change after confirmation is detected
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&ok, b"MZ-changed").unwrap();
        assert_eq!(recheck(&v), Err(AppError::Changed));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ownership_by_path_or_install_folder() {
        let r = Resolved {
            exe: PathBuf::from(r"C:\Apps\Figma\Figma.exe"),
            label: "Figma".into(),
            match_dir: Some(PathBuf::from(r"C:\Apps\Figma")),
            source: AppSource::InstallDir,
        };
        assert!(owns(&r, r"c:\apps\figma\figma.exe"));
        assert!(owns(&r, r"C:\Apps\Figma\app-125.1.2\Figma.exe"));
        assert!(!owns(&r, r"C:\Apps\FigmaEvil\Figma.exe"));
        assert!(!owns(&r, r"C:\Other\Figma.exe"));
    }

    #[test]
    fn versioned_folders_pick_the_newest() {
        assert!(version_key("app-1.0.10".into()) > version_key("app-1.0.9".into()));
        assert!(version_key("Blender 4.2".into()) > version_key("Blender 3.6".into()));
    }
}
