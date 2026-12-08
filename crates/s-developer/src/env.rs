//! Project environment: what a registered project says about itself. Manifests are parsed as data (size- and
//! count-limited, links not followed); nothing is executed, resolved or written. `.env` files are only named, their
//! content is never opened.
use crate::line;
use crate::tools::{DevTool, Finder, numbers};
use s_security::scope::{ScopedPath, is_reparse_point};
use serde::Serialize;
use specta::Type;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

const FILE_MAX: u64 = 1024 * 1024;
const LOCK_MAX: u64 = 12 * 1024 * 1024;
const MANIFESTS_MAX: usize = 80;
const DIRS_MAX: usize = 400;
const DEPS_MAX: usize = 1500;
const DEPTH: usize = 3;

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevManifest")]
pub struct Manifest {
    /// relative to the project, `/` separated
    pub path: String,
    /// `package.json`, `Cargo.toml`, …
    pub kind: String,
    /// the file exists but could not be read as its format
    pub unreadable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevRequirement")]
pub struct Requirement {
    pub tool: DevTool,
    /// as written in the project; `None` = any version
    pub want: Option<String>,
    pub source: String,
    pub installed: bool,
}

/// A script a manifest defines. Untrusted text: shown, never run without an approved profile.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevScript")]
pub struct Script {
    pub manifest: String,
    /// folder of the manifest, relative to the project ("" = the project itself)
    pub dir: String,
    pub name: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevVenv")]
pub struct Venv {
    pub dir: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevDepKind")]
pub enum DepKind {
    Runtime,
    Dev,
    Build,
    Optional,
    Peer,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevDependency")]
pub struct Dependency {
    pub name: String,
    pub kind: DepKind,
    /// version or range as written; `None` when the manifest gives none (path, git, workspace)
    pub declared: Option<String>,
    /// from the lock file; `None` = no lock file, or the entry is not clear
    pub locked: Option<String>,
    pub manifest: String,
    /// npm · cargo · python · go · nuget
    pub ecosystem: String,
}

#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevProjectEnv")]
pub struct ProjectEnv {
    pub technologies: Vec<String>,
    pub managers: Vec<String>,
    pub test_frameworks: Vec<String>,
    pub manifests: Vec<Manifest>,
    pub requirements: Vec<Requirement>,
    pub scripts: Vec<Script>,
    pub venvs: Vec<Venv>,
    /// names of environment files that exist; S does not read their values
    pub env_files: Vec<String>,
    /// more manifests or folders exist than S reads
    pub truncated: bool,
    pub dependency_count: u32,
}

#[derive(Default)]
struct Acc {
    tech: BTreeSet<&'static str>,
    managers: BTreeSet<&'static str>,
    tests: BTreeSet<&'static str>,
    req: Vec<(DevTool, Option<String>, String)>,
    env: ProjectEnv,
    deps: Vec<Dependency>,
}

/// A regular file inside the project, up to `max` bytes; links are not followed.
pub(crate) fn read(p: &Path, max: u64) -> Option<String> {
    let m = std::fs::symlink_metadata(p).ok()?;
    if !m.is_file() || is_reparse_point(&m) || m.len() > max {
        return None;
    }
    let s = String::from_utf8_lossy(&std::fs::read(p).ok()?).into_owned();
    Some(match s.strip_prefix('\u{feff}') {
        Some(x) => x.to_owned(),
        None => s,
    })
}

/// Read a project. `finder` only answers "is this tool installed".
pub fn scan(project: &ScopedPath, finder: &Finder) -> (ProjectEnv, Vec<Dependency>) {
    let mut a = Acc::default();
    let root = project.as_path().to_path_buf();
    let mut queue = VecDeque::from([(root, String::new(), 0usize)]);
    let mut seen = 0;
    while let Some((dir, rel, depth)) = queue.pop_front() {
        seen += 1;
        if seen > DIRS_MAX || a.env.manifests.len() >= MANIFESTS_MAX {
            a.env.truncated = true;
            break;
        }
        let l = s_projects::detect::list(&dir);
        let (mut files, mut dirs) = (l.files, l.dirs);
        files.sort();
        dirs.sort();
        for f in &files {
            manifest(&mut a, &dir, &rel, f);
        }
        for d in dirs {
            let sub = dir.join(&d);
            if let Some(cfg) = read(&sub.join("pyvenv.cfg"), 64 * 1024) {
                if a.env.venvs.len() < 10 {
                    a.env.venvs.push(Venv {
                        dir: join(&rel, &d),
                        version: venv_version(&cfg),
                    });
                }
                continue;
            }
            if d == "ProjectSettings"
                && let Some(v) = read(&sub.join("ProjectVersion.txt"), 4096)
            {
                let path = join(&rel, "ProjectSettings/ProjectVersion.txt");
                let want = v
                    .lines()
                    .find_map(|l| l.strip_prefix("m_EditorVersion:"))
                    .map(|v| line(v, 40));
                a.tech.insert("Unity");
                push(&mut a, &path, "Unity", want.is_some());
                a.req.push((DevTool::Unity, want, path));
                continue;
            }
            if depth < DEPTH && !d.starts_with('.') && !s_projects::detect::is_excluded(&d) {
                queue.push_back((sub, join(&rel, &d), depth + 1));
            }
        }
    }
    finish(a, finder)
}

fn venv_version(cfg: &str) -> Option<String> {
    cfg.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        matches!(k.trim(), "version" | "version_info").then(|| line(v, 30))
    })
}

fn finish(mut a: Acc, finder: &Finder) -> (ProjectEnv, Vec<Dependency>) {
    let own = |s: &BTreeSet<&'static str>| s.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    a.env.technologies = own(&a.tech);
    a.env.managers = own(&a.managers);
    a.env.test_frameworks = own(&a.tests);
    // one row per tool and wanted version; "any version" is dropped when a concrete one exists
    let mut rows: BTreeMap<(DevTool, Option<String>), String> = BTreeMap::new();
    for (t, w, s) in a.req {
        rows.entry((t, w)).or_insert(s);
    }
    let precise: BTreeSet<DevTool> = rows.keys().filter(|k| k.1.is_some()).map(|k| k.0).collect();
    a.env.requirements = rows
        .into_iter()
        .filter(|((t, w), _)| w.is_some() || !precise.contains(t))
        .map(|((tool, want), source)| Requirement {
            installed: finder.installed(tool),
            tool,
            want,
            source,
        })
        .collect();
    a.deps
        .sort_by(|x, y| (&x.manifest, &x.name).cmp(&(&y.manifest, &y.name)));
    if a.deps.len() > DEPS_MAX {
        a.deps.truncate(DEPS_MAX);
        a.env.truncated = true;
    }
    a.env.dependency_count = a.deps.len() as u32;
    (a.env, a.deps)
}

fn join(rel: &str, name: &str) -> String {
    if rel.is_empty() {
        name.into()
    } else {
        format!("{rel}/{name}")
    }
}

fn push(a: &mut Acc, path: &str, kind: &str, ok: bool) {
    a.env.manifests.push(Manifest {
        path: path.into(),
        kind: kind.into(),
        unreadable: !ok,
    });
}

fn first_line(s: Option<String>) -> Option<String> {
    s.and_then(|s| s.lines().next().map(|l| line(l, 40)))
        .filter(|s| !s.is_empty())
}

fn manifest(a: &mut Acc, dir: &Path, rel: &str, f: &str) {
    let path = join(rel, f);
    let lower = f.to_ascii_lowercase();
    if lower == ".env" || lower.starts_with(".env.") {
        if a.env.env_files.len() < 20 {
            a.env.env_files.push(path);
        }
        return;
    }
    let text = || read(&dir.join(f), FILE_MAX);
    let json =
        |t: Option<String>| t.and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    let table = |t: Option<String>| t.and_then(|s| s.parse::<toml::Table>().ok());
    match f {
        "package.json" => {
            let v = json(text());
            push(a, &path, f, v.is_some());
            if let Some(v) = v {
                node(a, dir, rel, &path, &v);
            }
        }
        "pnpm-workspace.yaml" => {
            a.managers.insert("pnpm");
            push(a, &path, f, true);
        }
        "Cargo.toml" => {
            let v = table(text());
            push(a, &path, f, v.is_some());
            if let Some(v) = v {
                cargo(a, dir, &path, &v);
            }
        }
        "pyproject.toml" => {
            let v = table(text());
            push(a, &path, f, v.is_some());
            if let Some(v) = v {
                python(a, dir, &path, &v);
            }
        }
        "go.mod" => {
            let t = text();
            push(a, &path, f, t.is_some());
            go(a, &path, &t.unwrap_or_default());
        }
        "CMakeLists.txt" => {
            let t = text();
            push(a, &path, f, t.is_some());
            a.tech.insert("CMake");
            a.req
                .push((DevTool::Cmake, t.as_deref().and_then(cmake_min), path));
        }
        "Dockerfile" => {
            push(a, &path, f, true);
            a.tech.insert("Docker");
            a.req.push((DevTool::Docker, None, path));
        }
        "compose.yaml" | "compose.yml" | "docker-compose.yml" | "docker-compose.yaml" => {
            push(a, &path, "compose", true);
            a.tech.insert("Docker Compose");
            a.req.push((DevTool::Compose, None, path));
        }
        "rust-toolchain.toml" | "rust-toolchain" => {
            let t = text();
            let channel = table(t.clone())
                .and_then(|v| Some(v.get("toolchain")?.get("channel")?.as_str()?.to_owned()));
            let want = channel.map(|c| line(&c, 40)).or_else(|| first_line(t));
            a.req.push((DevTool::Rustc, want, path));
        }
        ".nvmrc" | ".node-version" => a.req.push((DevTool::Node, first_line(text()), path)),
        ".python-version" => a.req.push((DevTool::Python, first_line(text()), path)),
        "global.json" => {
            if let Some(v) =
                json(text()).and_then(|v| v["sdk"]["version"].as_str().map(|s| line(s, 40)))
            {
                a.req.push((DevTool::Dotnet, Some(v), path));
            }
        }
        "sketch.yaml" => arduino(a, &path),
        _ if lower.starts_with("requirements") && lower.ends_with(".txt") => {
            let t = text();
            push(a, &path, "requirements.txt", t.is_some());
            a.tech.insert("Python");
            a.managers.insert("pip");
            a.req.push((DevTool::Python, None, path.clone()));
            let dev = lower.contains("dev") || lower.contains("test");
            let kind = if dev { DepKind::Dev } else { DepKind::Runtime };
            for l in t.unwrap_or_default().lines() {
                pep508(a, l, kind, &path, &BTreeMap::new());
            }
        }
        _ if lower.ends_with(".ino") => arduino(a, &path),
        _ if [".csproj", ".fsproj", ".vbproj"]
            .iter()
            .any(|e| lower.ends_with(e)) =>
        {
            let t = text();
            push(a, &path, ".NET", t.is_some());
            dotnet(a, &path, &t.unwrap_or_default());
        }
        _ => {}
    }
}

fn cmake_min(t: &str) -> Option<String> {
    let l = t.lines().find(|l| {
        l.trim_start()
            .to_ascii_lowercase()
            .starts_with("cmake_minimum_required")
    })?;
    let v: Vec<String> = numbers(l).iter().map(u32::to_string).collect();
    (!v.is_empty()).then(|| format!(">={}", v.join(".")))
}

fn arduino(a: &mut Acc, path: &str) {
    if a.tech.insert("Arduino") {
        push(a, path, "Arduino", true);
        a.req.push((DevTool::ArduinoCli, None, path.into()));
    }
}

struct Dep<'a> {
    name: &'a str,
    kind: DepKind,
    declared: Option<String>,
    locked: Option<String>,
}
fn dep(a: &mut Acc, manifest: &str, ecosystem: &str, d: Dep) {
    if a.deps.len() <= DEPS_MAX && !d.name.is_empty() {
        a.deps.push(Dependency {
            name: line(d.name, 120),
            kind: d.kind,
            declared: d.declared.map(|d| line(&d, 120)),
            locked: d.locked.map(|d| line(&d, 60)),
            manifest: manifest.into(),
            ecosystem: ecosystem.into(),
        });
    }
}

// ── Node ──

fn node(a: &mut Acc, dir: &Path, rel: &str, path: &str, v: &serde_json::Value) {
    a.tech.insert("Node.js");
    let pm = v["packageManager"].as_str().unwrap_or("");
    let has = |f: &str| dir.join(f).is_file();
    if pm.starts_with("pnpm") || has("pnpm-lock.yaml") {
        a.managers.insert("pnpm");
        let want = pm
            .strip_prefix("pnpm@")
            .map(|v| line(v.split('+').next().unwrap_or(v), 40));
        a.req.push((DevTool::Pnpm, want, path.into()));
    } else if pm.starts_with("yarn") || has("yarn.lock") {
        a.managers.insert("yarn");
    } else if pm.starts_with("npm") || has("package-lock.json") {
        a.managers.insert("npm");
        a.req.push((DevTool::Npm, None, path.into()));
    }
    let engine = v["engines"]["node"].as_str().map(|s| line(s, 40));
    a.req.push((DevTool::Node, engine, path.into()));
    for (n, t) in v["scripts"].as_object().into_iter().flatten().take(60) {
        if a.env.scripts.len() < 200 {
            a.env.scripts.push(Script {
                manifest: path.into(),
                dir: rel.into(),
                name: line(n, 80),
                text: line(t.as_str().unwrap_or(""), 300),
            });
        }
    }
    let locked = node_lock(dir);
    for (key, kind) in [
        ("dependencies", DepKind::Runtime),
        ("devDependencies", DepKind::Dev),
        ("optionalDependencies", DepKind::Optional),
        ("peerDependencies", DepKind::Peer),
    ] {
        for (n, want) in v[key].as_object().into_iter().flatten() {
            match n.as_str() {
                "typescript" => a.tech.insert("TypeScript"),
                "react" => a.tech.insert("React"),
                "vue" => a.tech.insert("Vue"),
                "svelte" => a.tech.insert("Svelte"),
                "next" => a.tech.insert("Next.js"),
                "vite" => a.tech.insert("Vite"),
                "@tauri-apps/api" | "@tauri-apps/cli" => a.tech.insert("Tauri"),
                "electron" => a.tech.insert("Electron"),
                "vitest" => a.tests.insert("Vitest"),
                "jest" => a.tests.insert("Jest"),
                "mocha" => a.tests.insert("Mocha"),
                "@playwright/test" | "playwright" => a.tests.insert("Playwright"),
                _ => false,
            };
            let d = Dep {
                name: n,
                kind,
                declared: want.as_str().map(str::to_owned),
                locked: locked.get(n).cloned(),
            };
            dep(a, path, "npm", d);
        }
    }
}

/// Locked versions of *direct* dependencies from package-lock.json or pnpm-lock.yaml beside the manifest.
fn node_lock(dir: &Path) -> BTreeMap<String, String> {
    if let Some(s) = read(&dir.join("package-lock.json"), LOCK_MAX)
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(&s)
    {
        return v["packages"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, p)| {
                let n = k
                    .strip_prefix("node_modules/")
                    .filter(|n| !n.contains("/node_modules/"))?;
                Some((n.to_owned(), p["version"].as_str()?.to_owned()))
            })
            .collect();
    }
    read(&dir.join("pnpm-lock.yaml"), LOCK_MAX)
        .map(|s| pnpm_lock(&s))
        .unwrap_or_default()
}

/// `importers: → .: → dependencies: → name: → version:` (two spaces per level, as pnpm writes it).
pub fn pnpm_lock(s: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let (mut importers, mut here, mut name) = (false, false, None::<String>);
    for l in s.lines() {
        let t = l.trim_start();
        match l.len() - t.len() {
            _ if t.is_empty() => {}
            0 if importers => break,
            0 => importers = t == "importers:",
            2 if importers => here = t == ".:",
            6 if here => {
                let n = t.trim_end_matches(':').trim_matches(['\'', '"']);
                name = Some(n.to_owned());
            }
            8 if here => {
                if let (Some(v), Some(n)) = (t.strip_prefix("version:"), &name) {
                    // "19.1.0(react@19.1.0)" → "19.1.0"; links are not versions
                    let v = v.trim().trim_matches('\'').split('(').next().unwrap_or("");
                    if v.starts_with(|c: char| c.is_ascii_digit()) {
                        out.insert(n.clone(), v.to_owned());
                    }
                }
            }
            _ => {}
        }
    }
    out
}

// ── Rust ──

/// name → version, for packages that appear exactly once (with several versions the direct one is not certain)
fn toml_lock(s: &str) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, Option<String>> = BTreeMap::new();
    let Ok(v) = s.parse::<toml::Table>() else {
        return BTreeMap::new();
    };
    for p in v
        .get("package")
        .and_then(|p| p.as_array())
        .into_iter()
        .flatten()
    {
        let field = |k: &str| p.get(k).and_then(|x| x.as_str()).map(str::to_owned);
        if let (Some(n), Some(ver)) = (field("name"), field("version")) {
            out.entry(n).and_modify(|e| *e = None).or_insert(Some(ver));
        }
    }
    out.into_iter().filter_map(|(k, v)| Some((k, v?))).collect()
}

fn cargo(a: &mut Acc, dir: &Path, path: &str, v: &toml::Table) {
    a.tech.insert("Rust");
    a.managers.insert("cargo");
    a.tests.insert("cargo test");
    let msrv = v
        .get("package")
        .and_then(|p| p.get("rust-version"))
        .and_then(|x| x.as_str())
        .map(|s| format!(">={}", line(s, 20)));
    a.req.push((DevTool::Cargo, None, path.into()));
    a.req.push((DevTool::Rustc, msrv, path.into()));
    // the lock file sits beside the workspace root: this folder or one above it, never above the project
    let depth = path.matches('/').count();
    let locked = dir
        .ancestors()
        .take(depth + 1)
        .find_map(|d| read(&d.join("Cargo.lock"), LOCK_MAX))
        .map(|s| toml_lock(&s))
        .unwrap_or_default();
    let mut add = |t: Option<&toml::Value>, kind| {
        for (n, d) in t.and_then(|t| t.as_table()).into_iter().flatten() {
            if n == "tauri" {
                a.tech.insert("Tauri");
            }
            let ver = d
                .as_str()
                .or_else(|| d.get("version").and_then(|x| x.as_str()));
            let real = d.get("package").and_then(|x| x.as_str()).unwrap_or(n);
            let d = Dep {
                name: n,
                kind,
                declared: ver.map(str::to_owned),
                locked: locked.get(real).cloned(),
            };
            dep(a, path, "cargo", d);
        }
    };
    let kinds = [
        ("dependencies", DepKind::Runtime),
        ("dev-dependencies", DepKind::Dev),
        ("build-dependencies", DepKind::Build),
    ];
    for (k, kind) in kinds {
        add(v.get(k), kind);
    }
    let ws = v.get("workspace").and_then(|w| w.get("dependencies"));
    add(ws, DepKind::Runtime);
    let targets = v.get("target").and_then(|t| t.as_table());
    for (_, t) in targets.into_iter().flatten() {
        for (k, kind) in kinds {
            add(t.get(k), kind);
        }
    }
}

// ── Python ──

fn pep508(a: &mut Acc, l: &str, kind: DepKind, path: &str, locked: &BTreeMap<String, String>) {
    // options (-r, --hash), comments and bare URLs are not packages
    let l = l.split(" #").next().unwrap_or("").trim();
    if l.is_empty() || l.starts_with(['#', '-']) {
        return;
    }
    let l = l.split(';').next().unwrap_or(l);
    let end = l
        .find(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_' | '.'))
        .unwrap_or(l.len());
    let (name, mut rest) = (&l[..end], l[end..].trim());
    if name.is_empty() || rest.starts_with([':', '/', '\\']) {
        return;
    }
    if rest.starts_with('[') {
        rest = rest.split_once(']').map_or("", |x| x.1).trim();
    }
    let rest = rest.trim_end_matches('\\').trim();
    match name.to_ascii_lowercase().as_str() {
        "pytest" => a.tests.insert("pytest"),
        "django" => a.tech.insert("Django"),
        "fastapi" => a.tech.insert("FastAPI"),
        "flask" => a.tech.insert("Flask"),
        _ => false,
    };
    let key = name.to_ascii_lowercase().replace(['_', '.'], "-");
    let d = Dep {
        name,
        kind,
        declared: (!rest.is_empty() && !rest.starts_with('@')).then(|| rest.to_owned()),
        locked: locked.get(&key).cloned(),
    };
    dep(a, path, "python", d);
}

fn python(a: &mut Acc, dir: &Path, path: &str, v: &toml::Table) {
    a.tech.insert("Python");
    let project = v.get("project");
    let want = project
        .and_then(|p| p.get("requires-python"))
        .and_then(|x| x.as_str())
        .map(|s| line(s, 40));
    a.req.push((DevTool::Python, want, path.into()));
    let tool = |n: &str| v.get("tool").and_then(|t| t.get(n));
    let uv = read(&dir.join("uv.lock"), LOCK_MAX);
    if uv.is_some() || tool("uv").is_some() {
        a.managers.insert("uv");
        a.req.push((DevTool::Uv, None, path.into()));
    } else if tool("poetry").is_some() {
        a.managers.insert("poetry");
    } else {
        a.managers.insert("pip");
    }
    if tool("pytest").is_some() {
        a.tests.insert("pytest");
    }
    let locked = uv
        .or_else(|| read(&dir.join("poetry.lock"), LOCK_MAX))
        .map(|s| toml_lock(&s))
        .unwrap_or_default();
    let mut list = |x: Option<&toml::Value>, kind| {
        let items = x.and_then(|x| x.as_array()).into_iter().flatten();
        for s in items.filter_map(|x| x.as_str()) {
            pep508(a, s, kind, path, &locked);
        }
    };
    list(
        project.and_then(|p| p.get("dependencies")),
        DepKind::Runtime,
    );
    let extra = project.and_then(|p| p.get("optional-dependencies"));
    for (t, kind) in [
        (extra, DepKind::Optional),
        (v.get("dependency-groups"), DepKind::Dev),
    ] {
        for (_, g) in t.and_then(|t| t.as_table()).into_iter().flatten() {
            list(Some(g), kind);
        }
    }
    let poetry = tool("poetry").and_then(|p| p.get("dependencies"));
    for (n, d) in poetry.and_then(|t| t.as_table()).into_iter().flatten() {
        if n == "python" {
            continue;
        }
        let ver = d
            .as_str()
            .or_else(|| d.get("version").and_then(|x| x.as_str()));
        let d = Dep {
            name: n,
            kind: DepKind::Runtime,
            declared: ver.map(str::to_owned),
            locked: locked.get(n).cloned(),
        };
        dep(a, path, "python", d);
    }
}

// ── Go, .NET ──

fn go(a: &mut Acc, path: &str, t: &str) {
    a.tech.insert("Go");
    a.managers.insert("go");
    a.tests.insert("go test");
    let mut want = None;
    let mut block = false;
    for l in t.lines().map(str::trim) {
        if let Some(v) = l.strip_prefix("go ") {
            want = Some(format!(">={}", line(v, 20)));
        } else if l == "require (" {
            block = true;
        } else if l == ")" {
            block = false;
        } else if let Some(r) = l.strip_prefix("require ").or(block.then_some(l))
            && !r.contains("// indirect")
        {
            let mut w = r.split_whitespace();
            if let (Some(name), Some(v)) = (w.next(), w.next())
                && !name.starts_with("//")
            {
                let d = Dep {
                    name,
                    kind: DepKind::Runtime,
                    declared: Some(v.into()),
                    locked: None,
                };
                dep(a, path, "go", d);
            }
        }
    }
    a.req.push((DevTool::Go, want, path.into()));
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let i = tag.find(&format!("{name}=\""))? + name.len() + 2;
    tag[i..].split('"').next()
}

fn dotnet(a: &mut Acc, path: &str, t: &str) {
    a.tech.insert(".NET");
    a.managers.insert("NuGet");
    let tf = ["TargetFramework", "TargetFrameworks"]
        .iter()
        .find_map(|k| t.split(&format!("<{k}>")).nth(1)?.split('<').next())
        .map(|s| line(s, 80));
    a.req.push((DevTool::Dotnet, tf, path.into()));
    for tag in t.split("<PackageReference").skip(1).take(400) {
        let head = tag.split('>').next().unwrap_or("");
        let Some(name) = attr(head, "Include") else {
            continue;
        };
        match name.to_ascii_lowercase().as_str() {
            "xunit" | "xunit.v3" => a.tests.insert("xUnit"),
            "nunit" => a.tests.insert("NUnit"),
            "mstest" | "mstest.testframework" => a.tests.insert("MSTest"),
            _ => false,
        };
        let d = Dep {
            name,
            kind: DepKind::Runtime,
            declared: attr(head, "Version").map(str::to_owned),
            locked: None,
        };
        dep(a, path, "nuget", d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn manifests_are_read_as_data() {
        let d = std::env::temp_dir().join(format!("s-test-dev-env-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (f, c) in [
            (
                "package.json",
                r#"{"packageManager":"pnpm@10.1.0+sha","engines":{"node":">=22"},"scripts":{"dev":"vite","evil":"del /s \u001b[2J x"},"dependencies":{"react":"^19.0.0"},"devDependencies":{"vitest":"3","typescript":"~6"}}"#,
            ),
            (
                "pnpm-lock.yaml",
                "lockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    dependencies:\n      react:\n        specifier: ^19.0.0\n        version: 19.1.2(x@1)\n    devDependencies:\n      vitest:\n        specifier: '3'\n        version: link:../x\n  other:\n    dependencies:\n      react:\n        version: 1.0.0\n\npackages:\n",
            ),
            (".env", "SECRET=do-not-read"),
            (
                "svc/Cargo.toml",
                "[package]\nname='x'\nrust-version='1.90'\n[dependencies]\nserde={version='1'}\nloc={path='../l'}\n[dev-dependencies]\ntempfile='3'",
            ),
            (
                "Cargo.lock",
                "[[package]]\nname='serde'\nversion='1.0.9'\n[[package]]\nname='tempfile'\nversion='3.1.0'\n[[package]]\nname='tempfile'\nversion='2.0.0'\n",
            ),
            (
                "api/pyproject.toml",
                "[project]\nrequires-python='>=3.12'\ndependencies=['fastapi[standard]>=0.115','x @ https://h/x.whl']\n[dependency-groups]\ndev=['pytest']",
            ),
            (
                "api/requirements.txt",
                "# c\n-r other.txt\nhttps://h/y.whl\nflask==3.0 ; python_version>'3'\n",
            ),
            (".venv/pyvenv.cfg", "home = C:\\x\nversion = 3.14.0\n"),
            (
                "go/go.mod",
                "module m\ngo 1.24\nrequire (\n\tgolang.org/x/net v0.30.0\n\tgithub.com/a/b v1.0.0 // indirect\n)\n",
            ),
            (
                "net/a.csproj",
                "<Project><TargetFramework>net9.0</TargetFramework><PackageReference Include=\"xunit\" Version=\"2.9\" /></Project>",
            ),
            ("broken/package.json", "{oops"),
            ("compose.yaml", "services: {}"),
            ("node_modules/p/package.json", "{}"),
        ] {
            let p = d.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, c).unwrap();
        }
        let sp = ScopedPath::root(&d).unwrap();
        let (e, deps) = scan(&sp, &Finder::new(&[]));
        for t in [
            "Node.js",
            "React",
            "TypeScript",
            "Rust",
            "Python",
            "FastAPI",
            "Flask",
            "Go",
            ".NET",
            "Docker Compose",
        ] {
            assert!(
                e.technologies.iter().any(|x| x == t),
                "{t} in {:?}",
                e.technologies
            );
        }
        for t in ["Vitest", "pytest", "xUnit"] {
            assert!(e.test_frameworks.iter().any(|x| x == t), "{t}");
        }
        let get = |n: &str| deps.iter().find(|x| x.name == n).unwrap();
        assert_eq!(get("react").locked.as_deref(), Some("19.1.2"));
        assert_eq!(get("vitest").locked, None);
        assert_eq!(get("serde").locked.as_deref(), Some("1.0.9"));
        assert_eq!(get("tempfile").locked, None, "two versions: not certain");
        assert_eq!((&get("loc").declared, &get("loc").locked), (&None, &None));
        assert_eq!(get("fastapi").declared.as_deref(), Some(">=0.115"));
        assert_eq!(get("flask").declared.as_deref(), Some("==3.0"));
        assert!(
            !deps
                .iter()
                .any(|x| x.name == "github.com/a/b" || x.name == "https")
        );
        let want = |t| {
            let r = e.requirements.iter().filter(|r| r.tool == t);
            r.map(|r| r.want.clone().unwrap_or_default())
                .collect::<Vec<_>>()
        };
        assert_eq!(want(DevTool::Node), [">=22"]);
        assert_eq!(want(DevTool::Pnpm), ["10.1.0"]);
        assert_eq!(want(DevTool::Python), [">=3.12"]);
        assert_eq!(e.venvs[0].version.as_deref(), Some("3.14.0"));
        assert_eq!(e.env_files, [".env"]);
        assert!(
            e.manifests
                .iter()
                .any(|m| m.path == "broken/package.json" && m.unreadable)
        );
        assert!(!e.manifests.iter().any(|m| m.path.contains("node_modules")));
        let js = serde_json::to_string(&(&e, &deps)).unwrap();
        assert!(!js.contains("do-not-read") && !js.contains("\\u001b"));
        fs::remove_dir_all(&d).unwrap();
    }
}
