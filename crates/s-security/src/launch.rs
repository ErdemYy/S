//! Project launcher (SECURITY_MODEL §3 LOW_RISK "uygulama/klasör/URL açma", §4 SafeCommand rules).
//! The only programs S can start for a project are the variants of [`ToolId`]. For each, the executable is
//! resolved here from fixed install locations (never from PATH, never from the frontend), the working directory
//! is a [`ScopedPath`] project root, and the argument list is built from typed values only. No shell, no `.cmd` /
//! `.bat` targets (npm shims are reported as unsupported), no prompt or flag is ever passed to AI CLIs.
use crate::scope::ScopedPath;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, specta::Type,
)]
#[serde(rename_all = "camelCase")]
pub enum ToolId {
    Folder,
    Terminal,
    VsCode,
    VisualStudio,
    Unity,
    JetBrains,
    ClaudeCli,
    CodexCli,
}

impl ToolId {
    pub const ALL: [ToolId; 8] = [
        ToolId::Folder,
        ToolId::Terminal,
        ToolId::VsCode,
        ToolId::VisualStudio,
        ToolId::Unity,
        ToolId::JetBrains,
        ToolId::ClaudeCli,
        ToolId::CodexCli,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            ToolId::Folder => "folder",
            ToolId::Terminal => "terminal",
            ToolId::VsCode => "vscode",
            ToolId::VisualStudio => "visualStudio",
            ToolId::Unity => "unity",
            ToolId::JetBrains => "jetbrains",
            ToolId::ClaudeCli => "claudeCli",
            ToolId::CodexCli => "codexCli",
        }
    }
    /// console tools get their own visible console window; GUI tools start detached
    pub fn console(self) -> bool {
        matches!(
            self,
            ToolId::Terminal | ToolId::ClaudeCli | ToolId::CodexCli
        )
    }
}

/// Discovery result for one tool. `exe` is never sent to the frontend as an input; it is shown for transparency.
#[derive(Debug, Clone)]
pub struct Tool {
    pub id: ToolId,
    pub exe: Option<PathBuf>,
    /// product shown in the UI (e.g. "Visual Studio 2022", "PyCharm")
    pub label: String,
    /// i18n key when unavailable (`launch.reason.notInstalled`, `launch.reason.npmShim`, …)
    pub reason: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchError {
    NotInstalled,
    /// e.g. Unity project without a matching installed editor version
    NoMatchingVersion,
    BadInput,
    Spawn,
}

/// Project facts the launcher may use (all derived by S from the scanned project, never free text).
#[derive(Debug, Clone, Default)]
pub struct ProjectCtx {
    /// `m_EditorVersion` from ProjectSettings/ProjectVersion.txt (validated by [`valid_unity_version`])
    pub unity_version: Option<String>,
    /// a `.sln` file directly in the project root
    pub solution: Option<ScopedPath>,
}

pub fn discover_all(ctx: &ProjectCtx) -> Vec<Tool> {
    ToolId::ALL.iter().map(|&t| discover(t, ctx)).collect()
}

pub fn discover(id: ToolId, ctx: &ProjectCtx) -> Tool {
    let found = |exe: Option<PathBuf>, label: &str| Tool {
        id,
        reason: exe.is_none().then_some("launch.reason.notInstalled"),
        exe,
        label: label.to_string(),
    };
    match id {
        ToolId::Folder => found(
            windows_dir()
                .map(|w| w.join("explorer.exe"))
                .filter(|p| is_exe(p)),
            "File Explorer",
        ),
        ToolId::Terminal => {
            let pwsh = env_dir("ProgramFiles")
                .map(|p| p.join(r"PowerShell\7\pwsh.exe"))
                .filter(|p| is_exe(p));
            match pwsh {
                Some(p) => found(Some(p), "PowerShell 7"),
                None => found(
                    crate::command::system_dir()
                        .map(|s| s.join(r"WindowsPowerShell\v1.0\powershell.exe"))
                        .filter(|p| is_exe(p)),
                    "Windows PowerShell",
                ),
            }
        }
        ToolId::VsCode => found(
            first_exe(&[
                env_dir("LOCALAPPDATA").map(|p| p.join(r"Programs\Microsoft VS Code\Code.exe")),
                env_dir("ProgramFiles").map(|p| p.join(r"Microsoft VS Code\Code.exe")),
            ]),
            "Visual Studio Code",
        ),
        ToolId::VisualStudio => match visual_studio() {
            Some((p, label)) => found(Some(p), &label),
            None => found(None, "Visual Studio"),
        },
        ToolId::Unity => match ctx
            .unity_version
            .as_deref()
            .filter(|v| valid_unity_version(v))
        {
            None => Tool {
                id,
                exe: None,
                label: "Unity".into(),
                reason: Some("launch.reason.notUnity"),
            },
            Some(v) => match unity_editor(v) {
                Some(p) => found(Some(p), &format!("Unity {v}")),
                None => Tool {
                    id,
                    exe: None,
                    label: format!("Unity {v}"),
                    reason: Some("launch.reason.noEditorVersion"),
                },
            },
        },
        ToolId::JetBrains => match jetbrains() {
            Some((p, label)) => found(Some(p), &label),
            None => found(None, "JetBrains IDE"),
        },
        ToolId::ClaudeCli => {
            let exe =
                first_exe(&[env_dir("USERPROFILE").map(|p| p.join(r".local\bin\claude.exe"))]);
            if exe.is_none() && npm_shim("claude") {
                return Tool {
                    id,
                    exe: None,
                    label: "Claude Code CLI".into(),
                    reason: Some("launch.reason.npmShim"),
                };
            }
            found(exe, "Claude Code CLI")
        }
        ToolId::CodexCli => {
            let exe = first_exe(&[
                env_dir("APPDATA").map(|p| p.join(r"npm\node_modules\@openai\codex\vendor\x86_64-pc-windows-msvc\codex\codex.exe")),
                env_dir("USERPROFILE").map(|p| p.join(r".local\bin\codex.exe")),
            ]);
            if exe.is_none() && npm_shim("codex") {
                return Tool {
                    id,
                    exe: None,
                    label: "Codex CLI".into(),
                    reason: Some("launch.reason.npmShim"),
                };
            }
            found(exe, "Codex CLI")
        }
    }
}

/// A fully determined launch: built only by [`plan`], executed by [`LaunchPlan::spawn`].
#[derive(Debug)]
pub struct LaunchPlan {
    pub tool: ToolId,
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    pub cwd: PathBuf,
}

/// Build the launch for `tool` in `project`. The executable is re-resolved here; the caller cannot supply one.
pub fn plan(
    tool: ToolId,
    project: &ScopedPath,
    ctx: &ProjectCtx,
) -> Result<LaunchPlan, LaunchError> {
    let root = project.as_path();
    if !safe_arg_path(root) {
        return Err(LaunchError::BadInput);
    }
    let t = discover(tool, ctx);
    let exe = t
        .exe
        .ok_or(if t.reason == Some("launch.reason.noEditorVersion") {
            LaunchError::NoMatchingVersion
        } else {
            LaunchError::NotInstalled
        })?;
    let r: OsString = root.as_os_str().to_owned();
    let args: Vec<OsString> = match tool {
        ToolId::Folder | ToolId::VsCode | ToolId::JetBrains => vec![r],
        ToolId::VisualStudio => vec![
            ctx.solution
                .as_ref()
                .map(|s| s.as_path().as_os_str().to_owned())
                .unwrap_or(r),
        ],
        ToolId::Unity => vec!["-projectPath".into(), r],
        // interactive shells / CLIs: no command, no prompt, no flags — the working directory is the project
        ToolId::Terminal => vec!["-NoLogo".into()],
        ToolId::ClaudeCli | ToolId::CodexCli => vec![],
    };
    if let Some(s) = &ctx.solution
        && (!safe_arg_path(s.as_path()) || !crate::scope::is_within(s.as_path(), root))
    {
        return Err(LaunchError::BadInput);
    }
    Ok(LaunchPlan {
        tool,
        exe,
        args,
        cwd: root.to_path_buf(),
    })
}

impl LaunchPlan {
    /// Start the program and return immediately (S does not wait for, manage or end it).
    pub fn spawn(&self) -> Result<u32, LaunchError> {
        spawn_program(&self.exe, &self.args, &self.cwd, self.tool.console())
    }
}

/// Start a resolved program detached from S (S does not wait for, manage or end it). Shared by project tools and
/// workspace applications: test/IPC-related environment variables are never inherited; console programs get
/// their own visible console, GUI programs start detached.
pub(crate) fn spawn_program(
    exe: &Path,
    args: &[OsString],
    cwd: &Path,
    console: bool,
) -> Result<u32, LaunchError> {
    let mut cmd = Command::new(exe);
    cmd.args(args).current_dir(cwd);
    for k in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "S_TEST_DATA_DIR",
        "S_TEST_PICK_FOLDER",
        "S_TEST_PICK_FILE",
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
    ] {
        cmd.env_remove(k);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(if console {
            CREATE_NEW_CONSOLE
        } else {
            DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP
        });
    }
    let child = cmd.spawn().map_err(|_| LaunchError::Spawn)?;
    Ok(child.id())
}

/// Open a repository web page in the default browser. Only `https://<known host>/<owner>/<repo>` with plain
/// name characters is accepted (the same rule S uses to build the link); anything else is refused.
/// Show a validated location in File Explorer (Phase 06): a folder is opened, a file is selected in its folder.
/// Only a `ScopedPath` is accepted (canonical, inside a granted root); the argument is quoted explicitly and
/// `safe_arg_path` refuses quotes/control characters, so the path cannot add Explorer switches.
pub fn reveal(p: &ScopedPath, is_dir: bool) -> Result<(), LaunchError> {
    let path = p.as_path();
    if !safe_arg_path(path) {
        return Err(LaunchError::BadInput);
    }
    let exe = windows_dir()
        .map(|w| w.join("explorer.exe"))
        .filter(|e| is_exe(e))
        .ok_or(LaunchError::NotInstalled)?;
    let arg = if is_dir {
        format!("\"{}\"", path.display())
    } else {
        format!("/select,\"{}\"", path.display())
    };
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(arg);
    }
    #[cfg(not(windows))]
    cmd.arg(arg);
    for k in ["S_TEST_DATA_DIR", "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] {
        cmd.env_remove(k);
    }
    cmd.spawn().map(|_| ()).map_err(|_| LaunchError::Spawn)
}

pub fn open_web(url: &str) -> Result<(), LaunchError> {
    if !valid_web_url(url) {
        return Err(LaunchError::BadInput);
    }
    shell_open(url)
}

/// `http://localhost:<port>/` in the default browser (Phase 22): the port is the only input.
pub fn open_local(port: u16) -> Result<(), LaunchError> {
    if port == 0 {
        return Err(LaunchError::BadInput);
    }
    shell_open(&format!("http://localhost:{port}/"))
}

/// A page whose address is a constant of S (official download pages of development tools, Phase 22).
pub fn open_constant(url: &'static str) -> Result<(), LaunchError> {
    if !url.starts_with("https://") {
        return Err(LaunchError::BadInput);
    }
    shell_open(url)
}

/// A pull request, issue or workflow run page on github.com (Phase 22): owner, name and a number.
pub fn open_github_item(url: &str) -> Result<(), LaunchError> {
    if !valid_github_item(url) {
        return Err(LaunchError::BadInput);
    }
    shell_open(url)
}

pub fn valid_github_item(url: &str) -> bool {
    let Some((head, n)) = url.rsplit_once('/') else {
        return false;
    };
    let repo = ["/pull", "/issues", "/actions/runs"]
        .iter()
        .find_map(|k| head.strip_suffix(k));
    (1..=20).contains(&n.len())
        && n.bytes().all(|b| b.is_ascii_digit())
        && repo.is_some_and(|r| r.starts_with("https://github.com/") && valid_web_url(r))
}

/// Callers validated `url` completely; it is always an http(s) address.
fn shell_open(url: &str) -> Result<(), LaunchError> {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{PCWSTR, w};
        let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
        let r = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(wide.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW returns a value > 32 on success
        if r.0 as isize > 32 {
            Ok(())
        } else {
            Err(LaunchError::Spawn)
        }
    }
    #[cfg(not(windows))]
    Err(LaunchError::NotInstalled)
}

/// Document types S may hand to their default application (Phase 08, ADR-0018). Macro-enabled Office files, legacy
/// binary formats, scripts, executables and shortcuts are never opened from S.
pub const OPENABLE_DOCS: &[&str] = &["md", "markdown", "txt", "pdf", "docx", "pptx", "xlsx"];

pub fn openable_document(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| OPENABLE_DOCS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Open a validated document with its default application (ShellExecute "open" on the file itself: no arguments,
/// no command line). The path must be a `ScopedPath` the caller rebuilt and re-validated, a regular file of an
/// allowlisted document type.
pub fn open_document(p: &ScopedPath) -> Result<(), LaunchError> {
    let path = p.as_path();
    if !safe_arg_path(path) || !openable_document(path) || !path.is_file() {
        return Err(LaunchError::BadInput);
    }
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{PCWSTR, w};
        let wide: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let r = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(wide.as_ptr()),
                None,
                None,
                SW_SHOWNORMAL,
            )
        };
        if r.0 as isize > 32 {
            Ok(())
        } else {
            Err(LaunchError::Spawn)
        }
    }
    #[cfg(not(windows))]
    Err(LaunchError::NotInstalled)
}

pub fn valid_web_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let name = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && s != "."
            && s != ".."
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    parts.len() == 3
        && matches!(parts[0], "github.com" | "gitlab.com" | "bitbucket.org")
        && name(parts[1])
        && name(parts[2])
}

/// Unity editor version as written by the editor (`2022.3.21f1`, `6000.0.23f1`): digits, dots and one release
/// letter. Anything else is not used to build a path.
pub fn valid_unity_version(v: &str) -> bool {
    let b = v.as_bytes();
    !v.is_empty()
        && v.len() <= 24
        && b[0].is_ascii_digit()
        && !v.contains("..")
        && v.chars().all(|c| {
            c.is_ascii_digit() || c == '.' || matches!(c, 'a' | 'b' | 'f' | 'p' | 'c' | 'x')
        })
}

/// Paths passed as an argument: absolute drive path, no control characters or quotes, never flag-like.
fn safe_arg_path(p: &Path) -> bool {
    let s = p.to_string_lossy();
    s.len() >= 3
        && s.as_bytes()[1] == b':'
        && !s.starts_with('-')
        && !s.chars().any(|c| c.is_control() || c == '"')
}

pub(crate) fn is_exe(p: &Path) -> bool {
    p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}
pub(crate) fn first_exe(c: &[Option<PathBuf>]) -> Option<PathBuf> {
    c.iter().flatten().find(|p| is_exe(p)).cloned()
}
pub(crate) fn env_dir(k: &str) -> Option<PathBuf> {
    let v = PathBuf::from(std::env::var_os(k)?);
    v.is_absolute().then_some(v)
}
fn npm_shim(name: &str) -> bool {
    env_dir("APPDATA").is_some_and(|p| p.join("npm").join(format!("{name}.cmd")).is_file())
}

fn unity_editor(version: &str) -> Option<PathBuf> {
    let mut bases = vec![env_dir("ProgramFiles").map(|p| p.join(r"Unity\Hub\Editor"))];
    // Unity Hub's custom install location (a JSON string written by the Hub)
    if let Some(f) = env_dir("APPDATA").map(|p| p.join(r"UnityHub\secondaryInstallPath.json"))
        && let Ok(s) = std::fs::read_to_string(f)
        && let Ok(serde_json::Value::String(dir)) =
            serde_json::from_str::<serde_json::Value>(s.trim())
        && Path::new(&dir).is_absolute()
    {
        bases.push(Some(PathBuf::from(dir)));
    }
    first_exe(
        &bases
            .into_iter()
            .map(|b| b.map(|b| b.join(version).join(r"Editor\Unity.exe")))
            .collect::<Vec<_>>(),
    )
}

/// Newest Visual Studio (2017+ layout: `<ProgramFiles>\Microsoft Visual Studio\<version>\<edition>\Common7\IDE\devenv.exe`).
fn visual_studio() -> Option<(PathBuf, String)> {
    let base = env_dir("ProgramFiles")?.join("Microsoft Visual Studio");
    let mut years: Vec<String> = std::fs::read_dir(&base)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.chars().all(|c| c.is_ascii_digit()))
        .collect();
    years.sort_by_key(|y| std::cmp::Reverse(y.parse::<u32>().unwrap_or(0)));
    for y in years {
        for ed in ["Enterprise", "Professional", "Community", "Preview"] {
            let p = base.join(&y).join(ed).join(r"Common7\IDE\devenv.exe");
            if is_exe(&p) {
                let name = match y.as_str() {
                    "18" => "2026".to_string(),
                    other => other.to_string(),
                };
                return Some((p, format!("Visual Studio {name}")));
            }
        }
    }
    None
}

/// First installed JetBrains IDE (machine-wide or Toolbox-style per-user install).
fn jetbrains() -> Option<(PathBuf, String)> {
    const IDES: [(&str, &str); 7] = [
        ("idea64.exe", "IntelliJ IDEA"),
        ("pycharm64.exe", "PyCharm"),
        ("webstorm64.exe", "WebStorm"),
        ("rider64.exe", "Rider"),
        ("clion64.exe", "CLion"),
        ("goland64.exe", "GoLand"),
        ("rustrover64.exe", "RustRover"),
    ];
    for base in [
        env_dir("ProgramFiles").map(|p| p.join("JetBrains")),
        env_dir("LOCALAPPDATA").map(|p| p.join("Programs")),
    ]
    .into_iter()
    .flatten()
    {
        let Ok(rd) = std::fs::read_dir(&base) else {
            continue;
        };
        for e in rd.flatten() {
            for (exe, label) in IDES {
                let p = e.path().join("bin").join(exe);
                if is_exe(&p) {
                    return Some((p, label.to_string()));
                }
            }
        }
    }
    None
}

#[cfg(windows)]
pub(crate) fn windows_dir() -> Option<PathBuf> {
    use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
    let mut buf = [0u16; 260];
    let n = unsafe { GetWindowsDirectoryW(Some(&mut buf)) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])))
}
#[cfg(not(windows))]
pub(crate) fn windows_dir() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_plain_documents_are_openable() {
        for ok in ["a.md", "b.PDF", "c.docx", "d.pptx", "e.xlsx", "f.txt"] {
            assert!(super::openable_document(std::path::Path::new(ok)), "{ok}");
        }
        for bad in [
            "a.docm", "b.xlsm", "c.doc", "d.exe", "e.lnk", "f.bat", "g.ps1", "h.html", "i.url",
            "j", "k.md.exe",
        ] {
            assert!(
                !super::openable_document(std::path::Path::new(bad)),
                "{bad}"
            );
        }
    }

    use super::*;

    fn project() -> (PathBuf, ScopedPath) {
        let d = std::env::temp_dir().join(format!("s-launch-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let sp = ScopedPath::new(&d, std::slice::from_ref(&d)).unwrap();
        (d, sp)
    }

    #[test]
    fn github_items() {
        for ok in [
            "https://github.com/o/r/pull/12",
            "https://github.com/o/r/issues/1",
            "https://github.com/o/r/actions/runs/123456",
        ] {
            assert!(valid_github_item(ok), "{ok}");
        }
        for bad in [
            "https://github.com/o/r",
            "https://gitlab.com/o/r/issues/1",
            "https://github.com/o/r/pull/1?x",
            "https://github.com/o/r/../x/pull/1",
            "https://github.com/o/r/settings/1",
            "http://github.com/o/r/pull/1",
        ] {
            assert!(!valid_github_item(bad), "{bad}");
        }
    }

    #[test]
    fn unity_versions() {
        for ok in ["2022.3.21f1", "6000.0.23f1", "2021.3.0b4"] {
            assert!(valid_unity_version(ok), "{ok}");
        }
        for bad in [
            "",
            "..\\..\\Windows",
            "2022.3.21f1\\..\\x",
            "2022 3",
            "x2022.1",
            "2022.3.21f1;calc",
            &"9".repeat(30),
        ] {
            assert!(!valid_unity_version(bad), "{bad}");
        }
    }

    #[test]
    fn arguments_are_typed_and_never_flags() {
        let (d, sp) = project();
        // folder: explorer.exe always exists on Windows; the only argument is the canonical project root
        let p = plan(ToolId::Folder, &sp, &ProjectCtx::default()).unwrap();
        assert!(p.exe.ends_with("explorer.exe"));
        assert_eq!(p.args, vec![sp.as_path().as_os_str().to_owned()]);
        assert_eq!(p.cwd, sp.as_path());
        // terminal: interactive shell, no command
        let t = plan(ToolId::Terminal, &sp, &ProjectCtx::default()).unwrap();
        assert_eq!(t.args, vec![OsString::from("-NoLogo")]);
        assert!(!t.args.iter().any(|a| {
            let a = a.to_string_lossy().to_lowercase();
            a.contains("command") || a == "-c" || a.contains("encoded")
        }));
        // Unity with a hostile version string is never resolved to a path
        let u = plan(
            ToolId::Unity,
            &sp,
            &ProjectCtx {
                unity_version: Some(r"..\..\Windows\System32\cmd".into()),
                solution: None,
            },
        );
        assert!(matches!(u, Err(LaunchError::NotInstalled)));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn web_urls_are_strictly_validated() {
        assert!(valid_web_url("https://github.com/ErdemYy/S"));
        assert!(valid_web_url("https://gitlab.com/group/proj.x"));
        for bad in [
            "http://github.com/o/r",
            "https://evil.com/o/r",
            "https://github.com.evil.com/o/r",
            "https://github.com/o/r/issues",
            "https://github.com/o",
            "javascript:alert(1)",
            "https://github.com/o/r?x=1",
            "https://github.com/../r",
            "https://user@github.com/o/r",
            "file:///C:/x",
            "https://github.com/o/r\"x",
        ] {
            assert!(!valid_web_url(bad), "{bad}");
            assert_eq!(open_web(bad), Err(LaunchError::BadInput));
        }
    }

    #[test]
    fn flag_like_or_quoted_paths_are_refused() {
        assert!(!safe_arg_path(Path::new("-projectPath")));
        assert!(!safe_arg_path(Path::new("C:\\a\"b")));
        assert!(!safe_arg_path(Path::new("C:\\a\u{7}b")));
        assert!(safe_arg_path(Path::new(r"C:\Proje\Ödev Çalışması")));
    }
}
