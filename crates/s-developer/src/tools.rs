//! Development tool inventory. A tool is looked for in its fixed install locations and in the folders of PATH that
//! pass [`trusted_dir`]; there is no disk scan. `--version` runs only when the user refreshes the list, from a folder
//! without project files. A tool that was not found is never shown as installed.
use crate::exec::{capture, neutral_dir};
use crate::{line, now_ms};
use s_security::scope::{is_reparse_point, is_within};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
pub enum DevTool {
    Git,
    Gh,
    Node,
    Npm,
    Pnpm,
    Python,
    Pip,
    Uv,
    Rustc,
    Cargo,
    Docker,
    Compose,
    Wsl,
    PowerShell,
    Pwsh,
    VsCode,
    VisualStudio,
    Java,
    Dotnet,
    Go,
    Cmake,
    Claude,
    Codex,
    Antigravity,
    Graphify,
    Ollama,
    ArduinoCli,
    Unity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevToolState")]
pub enum ToolState {
    Installed,
    Missing,
    /// something with this name exists, but only as a script S does not run
    Unusable,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevToolRow")]
pub struct ToolRow {
    pub id: DevTool,
    pub name: String,
    pub state: ToolState,
    /// `None`: not checked yet, or the tool did not report one
    pub version: Option<String>,
    /// location with the user folder shortened
    pub path: Option<String>,
    /// what S can do with it: `run` (run profiles) · `terminal` · `read` · `launch` · `info`
    pub capability: String,
    /// official download page; S never installs
    pub site: String,
    /// when the version was read; `None` = only the location was checked
    pub checked_at: Option<f64>,
}

type Row = (
    DevTool,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);
/// tool, name, capability, official page, version arguments (empty: read from files)
const ALL: &[Row] = {
    use DevTool::*;
    &[
        (
            Git,
            "Git",
            "read",
            "https://git-scm.com/downloads",
            &["--version"],
        ),
        (
            Gh,
            "GitHub CLI",
            "read",
            "https://cli.github.com/",
            &["--version"],
        ),
        (
            Node,
            "Node.js",
            "run",
            "https://nodejs.org/",
            &["--version"],
        ),
        (Npm, "npm", "run", "https://nodejs.org/", &[]),
        (Pnpm, "pnpm", "run", "https://pnpm.io/installation", &[]),
        (
            Python,
            "Python",
            "run",
            "https://www.python.org/downloads/",
            &["--version"],
        ),
        (Pip, "pip", "info", "https://pip.pypa.io/", &[]),
        (
            Uv,
            "uv",
            "run",
            "https://docs.astral.sh/uv/",
            &["--version"],
        ),
        (
            Rustc,
            "Rust",
            "info",
            "https://www.rust-lang.org/tools/install",
            &["--version"],
        ),
        (
            Cargo,
            "Cargo",
            "run",
            "https://www.rust-lang.org/tools/install",
            &["--version"],
        ),
        (
            Docker,
            "Docker",
            "read",
            "https://docs.docker.com/desktop/",
            &["--version"],
        ),
        (
            Compose,
            "Docker Compose",
            "run",
            "https://docs.docker.com/compose/",
            &["version", "--short"],
        ),
        (
            Wsl,
            "WSL",
            "terminal",
            "https://learn.microsoft.com/windows/wsl/install",
            &[],
        ),
        (
            PowerShell,
            "Windows PowerShell",
            "terminal",
            "https://learn.microsoft.com/powershell/",
            &[],
        ),
        (
            Pwsh,
            "PowerShell 7",
            "terminal",
            "https://learn.microsoft.com/powershell/",
            &["-NoLogo", "-NoProfile", "-Version"],
        ),
        (
            VsCode,
            "Visual Studio Code",
            "launch",
            "https://code.visualstudio.com/",
            &[],
        ),
        (
            VisualStudio,
            "Visual Studio",
            "launch",
            "https://visualstudio.microsoft.com/",
            &[],
        ),
        (
            Java,
            "Java (JDK)",
            "run",
            "https://adoptium.net/",
            &["-version"],
        ),
        (
            Dotnet,
            ".NET SDK",
            "run",
            "https://dotnet.microsoft.com/download",
            &["--version"],
        ),
        (Go, "Go", "run", "https://go.dev/dl/", &["version"]),
        (
            Cmake,
            "CMake",
            "run",
            "https://cmake.org/download/",
            &["--version"],
        ),
        (
            Claude,
            "Claude Code",
            "terminal",
            "https://docs.claude.com/claude-code",
            &["--version"],
        ),
        (
            Codex,
            "Codex CLI",
            "terminal",
            "https://developers.openai.com/codex/cli",
            &["--version"],
        ),
        (
            Antigravity,
            "Antigravity",
            "info",
            "https://antigravity.google/",
            &[],
        ),
        (
            Graphify,
            "Graphify",
            "run",
            "https://pypi.org/project/graphifyy/",
            &["--version"],
        ),
        (
            Ollama,
            "Ollama",
            "info",
            "https://ollama.com/download",
            &["--version"],
        ),
        (
            ArduinoCli,
            "Arduino CLI",
            "run",
            "https://arduino.github.io/arduino-cli/",
            &["version"],
        ),
        (Unity, "Unity", "launch", "https://unity.com/download", &[]),
    ]
};

fn dir(var: &str) -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os(var)?);
    p.is_absolute().then_some(p)
}
fn under(var: &str, rel: &str) -> Option<PathBuf> {
    Some(dir(var)?.join(rel))
}
/// A real program file. Store "app execution aliases" are reparse points and are not tools.
fn real(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() > 0 && !is_reparse_point(&m))
        && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

/// A PATH entry S may take programs from: a local absolute folder outside every registered project and outside the
/// temporary folder, so that a repository or a download cannot plant a tool.
pub fn trusted_dir(d: &Path, projects: &[PathBuf]) -> bool {
    let s = d.to_string_lossy();
    if !d.is_absolute() || s.starts_with(r"\\") || s.len() < 4 {
        return false;
    }
    let Ok(c) = s_security::scope::canonical(d) else {
        return false;
    };
    let temp = s_security::scope::canonical(&std::env::temp_dir()).ok();
    !projects.iter().chain(temp.iter()).any(|p| is_within(&c, p))
}

pub struct Finder {
    path: Vec<PathBuf>,
}
impl Finder {
    /// `projects`: canonical registered project roots
    pub fn new(projects: &[PathBuf]) -> Self {
        let path = std::env::var_os("PATH")
            .map(|p| {
                std::env::split_paths(&p)
                    .filter(|d| trusted_dir(d, projects))
                    .take(200)
                    .collect()
            })
            .unwrap_or_default();
        Self { path }
    }
    fn on_path(&self, exe: &str) -> Option<PathBuf> {
        self.path.iter().map(|d| d.join(exe)).find(|p| real(p))
    }
    fn first(&self, fixed: &[Option<PathBuf>], exe: &str) -> Option<PathBuf> {
        fixed
            .iter()
            .flatten()
            .find(|p| real(p))
            .cloned()
            .or_else(|| self.on_path(exe))
    }

    /// The program of a tool. npm and pip have none of their own (see [`script_cli`]).
    pub fn find(&self, t: DevTool) -> Option<PathBuf> {
        use s_security::launch::{ProjectCtx, ToolId, discover};
        let launcher = |id| discover(id, &ProjectCtx::default()).exe;
        match t {
            DevTool::Git => s_security::git::resolve_git(),
            DevTool::Gh => self.first(&[under("ProgramFiles", r"GitHub CLI\gh.exe")], "gh.exe"),
            DevTool::Node => self.first(&[under("ProgramFiles", r"nodejs\node.exe")], "node.exe"),
            DevTool::Npm | DevTool::Pip => None,
            DevTool::Pnpm => self.first(
                &[
                    under("APPDATA", r"npm\node_modules\pnpm\pnpm.exe"),
                    under("LOCALAPPDATA", r"pnpm\pnpm.exe"),
                ],
                "pnpm.exe",
            ),
            DevTool::Python => self.on_path("python.exe").or_else(registered_python),
            DevTool::Uv => self.first(&[under("USERPROFILE", r".local\bin\uv.exe")], "uv.exe"),
            DevTool::Rustc => self.first(
                &[under("USERPROFILE", r".cargo\bin\rustc.exe")],
                "rustc.exe",
            ),
            DevTool::Cargo => self.first(
                &[under("USERPROFILE", r".cargo\bin\cargo.exe")],
                "cargo.exe",
            ),
            DevTool::Docker => self.first(
                &[
                    under("ProgramFiles", r"Docker\Docker\resources\bin\docker.exe"),
                    under(
                        "LOCALAPPDATA",
                        r"Programs\DockerDesktop\resources\bin\docker.exe",
                    ),
                ],
                "docker.exe",
            ),
            DevTool::Compose => {
                let d = self.find(DevTool::Docker)?;
                let res = d.parent()?.parent()?;
                [
                    res.join(r"cli-plugins\docker-compose.exe"),
                    d.with_file_name("docker-compose.exe"),
                ]
                .into_iter()
                .find(|p| real(p))
            }
            DevTool::Wsl => under("SystemRoot", r"System32\wsl.exe").filter(|p| real(p)),
            DevTool::PowerShell => under(
                "SystemRoot",
                r"System32\WindowsPowerShell\v1.0\powershell.exe",
            )
            .filter(|p| real(p)),
            DevTool::Pwsh => under("ProgramFiles", r"PowerShell\7\pwsh.exe").filter(|p| real(p)),
            DevTool::VsCode => launcher(ToolId::VsCode),
            DevTool::VisualStudio => launcher(ToolId::VisualStudio),
            DevTool::Java => self.first(
                &[dir("JAVA_HOME")
                    .filter(|d| trusted_dir(d, &[]))
                    .map(|d| d.join(r"bin\java.exe"))],
                "java.exe",
            ),
            DevTool::Dotnet => {
                self.first(&[under("ProgramFiles", r"dotnet\dotnet.exe")], "dotnet.exe")
            }
            DevTool::Go => self.first(&[under("ProgramFiles", r"Go\bin\go.exe")], "go.exe"),
            DevTool::Cmake => self.first(
                &[under("ProgramFiles", r"CMake\bin\cmake.exe")],
                "cmake.exe",
            ),
            DevTool::Claude => launcher(ToolId::ClaudeCli),
            DevTool::Codex => launcher(ToolId::CodexCli),
            DevTool::Antigravity => {
                under("LOCALAPPDATA", r"Programs\Antigravity\Antigravity.exe").filter(|p| real(p))
            }
            DevTool::Graphify => self.first(
                &[under("USERPROFILE", r".local\bin\graphify.exe")],
                "graphify.exe",
            ),
            DevTool::Ollama => self.first(
                &[under("LOCALAPPDATA", r"Programs\Ollama\ollama.exe")],
                "ollama.exe",
            ),
            DevTool::ArduinoCli => self.first(
                &[under("ProgramFiles", r"Arduino CLI\arduino-cli.exe")],
                "arduino-cli.exe",
            ),
            DevTool::Unity => under("ProgramFiles", r"Unity Hub\Unity Hub.exe").filter(|p| real(p)),
        }
    }

    /// npm is a JavaScript program: (node.exe, npm-cli.js). Its `.cmd` wrapper is never used.
    pub fn script_cli(&self) -> Option<(PathBuf, PathBuf)> {
        let node = self.find(DevTool::Node)?;
        [
            under("APPDATA", r"npm\node_modules\npm\bin\npm-cli.js"),
            node.parent()
                .map(|d| d.join(r"node_modules\npm\bin\npm-cli.js")),
        ]
        .into_iter()
        .flatten()
        .find(|p| p.is_file())
        .map(|js| (node, js))
    }

    /// Codex installed with npm: (node.exe, its own entry file). Only for a terminal the user opens; the `.cmd`
    /// wrapper is never used.
    pub fn codex_script(&self) -> Option<(PathBuf, PathBuf)> {
        let js = under("APPDATA", r"npm\node_modules\@openai\codex\bin\codex.js")
            .filter(|p| p.is_file())?;
        Some((self.find(DevTool::Node)?, js))
    }

    pub fn installed(&self, t: DevTool) -> bool {
        match t {
            DevTool::Npm => self.script_cli().is_some(),
            DevTool::Pip => self.pip().is_some(),
            _ => self.find(t).is_some(),
        }
    }
    /// pip's package folder of the Python that was found
    fn pip(&self) -> Option<(PathBuf, String)> {
        let lib = self
            .find(DevTool::Python)?
            .parent()?
            .join(r"Lib\site-packages");
        let v = std::fs::read_dir(&lib).ok()?.flatten().find_map(|e| {
            let n = e.file_name().into_string().ok()?;
            Some(
                n.strip_prefix("pip-")?
                    .strip_suffix(".dist-info")?
                    .to_owned(),
            )
        })?;
        Some((lib.join("pip"), v))
    }
}

/// Python installations register themselves under `Software\Python\PythonCore` (PEP 514).
fn registered_python() -> Option<PathBuf> {
    let mut found: Vec<(Vec<u32>, PathBuf)> = vec![];
    for root in [
        windows_registry::CURRENT_USER,
        windows_registry::LOCAL_MACHINE,
    ] {
        let Ok(k) = root.open(r"Software\Python\PythonCore") else {
            continue;
        };
        for v in k.keys().into_iter().flatten().take(30) {
            if let Ok(i) = k.open(format!("{v}\\InstallPath"))
                && let Ok(d) = i.get_string("")
            {
                let p = PathBuf::from(d).join("python.exe");
                if p.is_absolute() && real(&p) {
                    found.push((numbers(&v), p));
                }
            }
        }
    }
    found.sort();
    found.pop().map(|(_, p)| p)
}

/// The numeric parts of the first version in a text ("v22.1.0" → [22, 1, 0]).
pub fn numbers(s: &str) -> Vec<u32> {
    let Some(i) = s.find(|c: char| c.is_ascii_digit()) else {
        return vec![];
    };
    s[i..]
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()
        .unwrap_or("")
        .split('.')
        .map_while(|p| p.parse().ok())
        .collect()
}

/// "git version 2.56.1.windows.1" → "2.56.1"; the first token that starts like a version.
pub fn version_in(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || matches!(c, '"' | ',' | '(' | ')'))
        .map(|w| w.trim_start_matches(['v', 'V']).trim_start_matches("go"))
        .find(|w| w.starts_with(|c: char| c.is_ascii_digit()) && numbers(w).len() >= 2)
        .map(|w| {
            w.split_once(".windows")
                .map_or(w, |x| x.0)
                .chars()
                .take(40)
                .collect()
        })
}

fn package_version(json: &Path) -> Option<String> {
    let s = std::fs::read_to_string(json)
        .ok()
        .filter(|s| s.len() < 200_000)?;
    let v: serde_json::Value = serde_json::from_str(&s).ok()?;
    Some(line(v["version"].as_str()?, 40))
}

fn version(f: &Finder, t: DevTool, args: &[&str], exe: Option<&Path>) -> Option<String> {
    match t {
        DevTool::Npm => {
            package_version(&f.script_cli()?.1.parent()?.parent()?.join("package.json"))
        }
        DevTool::Pnpm => package_version(&exe?.with_file_name("package.json"))
            .or_else(|| run(exe?, &["--version"])),
        DevTool::Pip => f.pip().map(|p| p.1),
        DevTool::VsCode | DevTool::Antigravity => {
            package_version(&exe?.parent()?.join(r"resources\app\package.json"))
                .or_else(|| file_version(exe?))
        }
        DevTool::VisualStudio | DevTool::PowerShell | DevTool::Unity | DevTool::Wsl => {
            file_version(exe?)
        }
        _ => run(exe?, args),
    }
}
fn file_version(p: &Path) -> Option<String> {
    s_system::win::procs::version_strings(&p.to_string_lossy())
        .2
        .and_then(|v| version_in(&v))
}
fn run(exe: &Path, args: &[&str]) -> Option<String> {
    let o = capture(
        exe,
        args,
        &neutral_dir(),
        &[
            // never download a toolchain or look for updates because of a version question
            ("RUSTUP_AUTO_INSTALL", "0"),
            ("GH_NO_UPDATE_NOTIFIER", "1"),
            ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
            ("DOTNET_NOLOGO", "1"),
            ("DISABLE_AUTOUPDATER", "1"),
        ],
        Duration::from_secs(8),
        16 * 1024,
    )?;
    (o.code == Some(0)).then(|| version_in(&o.text)).flatten()
}

/// The inventory. Without `versions` only files are checked (fast, starts nothing).
pub fn inventory(projects: &[PathBuf], versions: bool) -> Vec<ToolRow> {
    let f = Finder::new(projects);
    let row = |&(id, name, cap, site, args): &Row| {
        let exe = match id {
            DevTool::Npm => f.script_cli().map(|x| x.1),
            DevTool::Pip => f.pip().map(|x| x.0),
            _ => f.find(id),
        };
        let shim =
            |n: &str| under("APPDATA", &format!(r"npm\{n}.cmd")).is_some_and(|p| p.is_file());
        let state = match (&exe, id) {
            (Some(_), _) => ToolState::Installed,
            (None, DevTool::Claude) if shim("claude") => ToolState::Unusable,
            (None, DevTool::Codex) if shim("codex") => ToolState::Unusable,
            _ => ToolState::Missing,
        };
        ToolRow {
            id,
            name: name.into(),
            state,
            version: (versions && exe.is_some())
                .then(|| version(&f, id, args, exe.as_deref()))
                .flatten(),
            path: exe.map(|p| s_security::redact::redact(&p.to_string_lossy())),
            capability: cap.into(),
            site: site.into(),
            checked_at: versions.then(now_ms),
        }
    };
    // a few at a time: each is one short process start
    let mut out = Vec::with_capacity(ALL.len());
    for part in ALL.chunks(4) {
        std::thread::scope(|s| {
            let h: Vec<_> = part
                .iter()
                .map(|r| s.spawn(move || row(r)))
                .collect::<Vec<_>>();
            out.extend(h.into_iter().filter_map(|h| h.join().ok()));
        });
    }
    out
}

pub fn site(t: DevTool) -> &'static str {
    ALL.iter().find(|r| r.0 == t).map_or("", |r| r.3)
}
pub fn name(t: DevTool) -> &'static str {
    ALL.iter().find(|r| r.0 == t).map_or("", |r| r.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_from_real_output_shapes() {
        for (t, v) in [
            ("git version 2.56.1.windows.1", "2.56.1"),
            ("v22.14.0\n", "22.14.0"),
            ("openjdk version \"17.0.9\" 2023-10-17", "17.0.9"),
            ("go version go1.25.1 windows/amd64", "1.25.1"),
            ("Docker version 28.3.2, build 578ccf6", "28.3.2"),
            ("cargo 1.97.0 (abc 2026-01-01)", "1.97.0"),
            ("2.1.5 (Claude Code)", "2.1.5"),
        ] {
            assert_eq!(version_in(t).as_deref(), Some(v), "{t}");
        }
        assert_eq!(version_in("not found"), None);
        assert_eq!(numbers(">=20.1"), vec![20, 1]);
    }

    #[test]
    fn project_and_temp_folders_never_provide_tools() {
        let d = std::env::temp_dir().join(format!("s-test-dev-path-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(!trusted_dir(&d, &[]), "temp");
        assert!(
            !trusted_dir(Path::new("node_modules\\.bin"), &[]),
            "relative"
        );
        assert!(
            !trusted_dir(Path::new(r"\\server\share\bin"), &[]),
            "network"
        );
        let win = PathBuf::from(std::env::var("SystemRoot").unwrap());
        assert!(trusted_dir(&win, &[]));
        assert!(!trusted_dir(
            &win.join("System32"),
            &[s_security::scope::canonical(&win).unwrap()]
        ));
        std::fs::remove_dir(&d).unwrap();
    }

    #[test]
    fn inventory_lists_every_tool_once() {
        let v = inventory(&[], false);
        assert_eq!(v.len(), 28);
        assert!(
            v.iter()
                .all(|t| (t.state == ToolState::Installed) == t.path.is_some())
        );
        assert!(
            v.iter()
                .all(|t| t.version.is_none() && t.checked_at.is_none())
        );
        let ps = v.iter().find(|t| t.id == DevTool::PowerShell).unwrap();
        assert_eq!(ps.state, ToolState::Installed);
    }
}
