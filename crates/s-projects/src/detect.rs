//! Technology detection from manifests and file signatures (never by executing anything). Manifests are read as
//! bounded text/JSON data only; README text is reduced to one plain paragraph. A project may have several
//! technologies and components (monorepo packages, `frontend/` + `backend/`, `src-tauri/`).
use crate::model::{Component, Evidence, ScanInfo, Tech};
use std::collections::BTreeSet;
use std::path::Path;

/// Largest manifest S reads (bytes); bigger files count as present but are not parsed.
pub const MAX_MANIFEST: u64 = 256 * 1024;
const MAX_ENTRIES: usize = 4000;

/// Directories never descended into for detection or discovery (generated, vendored or very large).
pub const EXCLUDED_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    ".venv",
    "venv",
    "env",
    "library",
    "temp",
    "logs",
    "build",
    "dist",
    ".next",
    "__pycache__",
    "binaries",
    "intermediate",
    "saved",
    "deriveddatacache",
    ".gradle",
    ".idea",
    ".vs",
    "obj",
    "bin",
    ".turbo",
    ".cache",
    "coverage",
    "out",
    ".svelte-kit",
    ".nuxt",
    "packages-cache",
    ".pnpm-store",
    ".mypy_cache",
    ".pytest_cache",
    ".tox",
    "site-packages",
];

/// Folder names that typically hold parts of one product (used for the multi-component rule).
const COMPONENT_DIRS: &[&str] = &[
    "frontend",
    "backend",
    "client",
    "server",
    "api",
    "web",
    "app",
    "mobile",
    "desktop",
    "src-tauri",
    "ui",
    "worker",
    "services",
    "apps",
    "packages",
];

pub fn is_excluded(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    EXCLUDED_DIRS.contains(&l.as_str())
}

/// Shallow listing of one directory (names only; reparse points reported separately, never followed).
#[derive(Debug, Default, Clone)]
pub struct Listing {
    pub files: Vec<String>,
    pub dirs: Vec<String>,
    pub reparse: u32,
    pub denied: bool,
}

pub fn list(dir: &Path) -> Listing {
    let mut l = Listing::default();
    let Ok(rd) = std::fs::read_dir(dir) else {
        l.denied = true;
        return l;
    };
    for e in rd.flatten().take(MAX_ENTRIES) {
        let Ok(meta) = std::fs::symlink_metadata(e.path()) else {
            continue;
        };
        let name = e.file_name().to_string_lossy().into_owned();
        if s_security::scope::is_reparse_point(&meta) {
            l.reparse += 1;
        } else if meta.is_dir() {
            l.dirs.push(name);
        } else if meta.is_file() {
            l.files.push(name);
        }
    }
    l
}

impl Listing {
    fn has(&self, f: &str) -> bool {
        self.files.iter().any(|x| x.eq_ignore_ascii_case(f))
    }
    fn has_dir(&self, d: &str) -> bool {
        self.dirs.iter().any(|x| x.eq_ignore_ascii_case(d))
    }
    fn ext(&self, e: &str) -> Option<&String> {
        self.files
            .iter()
            .find(|x| x.to_ascii_lowercase().ends_with(e))
    }
}

/// A folder that is a project on its own: Git repository or a strong manifest.
pub fn is_project(dir: &Path, l: &Listing) -> bool {
    l.has_dir(".git")
        || l.has(".git")
        || [
            "package.json",
            "cargo.toml",
            "pyproject.toml",
            "setup.py",
            "requirements.txt",
            "go.mod",
            "pom.xml",
            "build.gradle",
            "build.gradle.kts",
            "cmakelists.txt",
            "pubspec.yaml",
            "docker-compose.yml",
            "docker-compose.yaml",
            "compose.yml",
            "compose.yaml",
            "manage.py",
        ]
        .iter()
        .any(|m| l.has(m))
        || l.ext(".sln").is_some()
        || l.ext(".csproj").is_some()
        || l.ext(".uproject").is_some()
        || (l.has_dir("assets")
            && dir
                .join("ProjectSettings")
                .join("ProjectVersion.txt")
                .is_file())
}

/// Several sibling projects that are really one product (`frontend/` + `backend/` without their own Git
/// repositories, under a parent that has no manifest): treated as one multi-component project.
pub fn is_component_group(dir: &Path, l: &Listing) -> bool {
    let parts: Vec<&String> = l
        .dirs
        .iter()
        .filter(|d| COMPONENT_DIRS.contains(&d.to_ascii_lowercase().as_str()))
        .filter(|d| {
            let p = dir.join(d);
            let sub = list(&p);
            is_project(&p, &sub) && !sub.has_dir(".git") && !sub.has(".git")
        })
        .collect();
    parts.len() >= 2
}

fn read_bounded(p: &Path) -> Option<String> {
    let m = std::fs::metadata(p).ok()?;
    if !m.is_file() || m.len() > MAX_MANIFEST {
        return None;
    }
    std::fs::read_to_string(p).ok()
}

struct Acc {
    techs: BTreeSet<Tech>,
    evidence: Vec<Evidence>,
    langs: BTreeSet<String>,
    pms: BTreeSet<String>,
    builds: BTreeSet<String>,
    manifests: BTreeSet<String>,
    description: Option<String>,
    unity_version: Option<String>,
    solution: Option<String>,
}

impl Acc {
    fn add(&mut self, t: Tech, file: &str) {
        if self.techs.insert(t) || !self.evidence.iter().any(|e| e.tech == t) {
            self.evidence.push(Evidence {
                tech: t,
                file: file.replace('\\', "/"),
            });
        }
    }
}

/// Detect one folder's technologies. `rel` is its path relative to the project root ("" for the root).
fn detect_dir(dir: &Path, rel: &str, l: &Listing, a: &mut Acc) -> BTreeSet<Tech> {
    let before = a.techs.clone();
    let f = |n: &str| {
        if rel.is_empty() {
            n.to_string()
        } else {
            format!("{rel}/{n}")
        }
    };

    if l.has("package.json") {
        a.add(Tech::Node, &f("package.json"));
        a.manifests.insert(f("package.json"));
        a.langs.insert(if l.has("tsconfig.json") {
            "TypeScript".into()
        } else {
            "JavaScript".into()
        });
        if let Some(v) = read_bounded(&dir.join("package.json"))
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        {
            let dep = |k: &str| {
                ["dependencies", "devDependencies", "peerDependencies"]
                    .iter()
                    .any(|d| v[d].get(k).is_some())
            };
            if dep("next") {
                a.add(Tech::NextJs, &f("package.json"));
            }
            if dep("react") {
                a.add(Tech::React, &f("package.json"));
            }
            if dep("vue") || dep("nuxt") {
                a.add(Tech::Vue, &f("package.json"));
            }
            if dep("@tauri-apps/api") || dep("@tauri-apps/cli") {
                a.add(Tech::Tauri, &f("package.json"));
            }
            if rel.is_empty()
                && a.description.is_none()
                && let Some(d) = v["description"].as_str()
            {
                a.description = clean_text(d);
            }
            if let Some(pm) = v["packageManager"]
                .as_str()
                .and_then(|s| s.split('@').next())
                .filter(|s| matches!(*s, "npm" | "pnpm" | "yarn" | "bun"))
            {
                a.pms.insert(pm.into());
            }
        }
        for (lock, pm) in [
            ("pnpm-lock.yaml", "pnpm"),
            ("yarn.lock", "yarn"),
            ("package-lock.json", "npm"),
            ("bun.lockb", "bun"),
            ("bun.lock", "bun"),
        ] {
            if l.has(lock) {
                a.pms.insert(pm.into());
            }
        }
    }
    if ["next.config.js", "next.config.mjs", "next.config.ts"]
        .iter()
        .any(|n| l.has(n))
    {
        a.add(
            Tech::NextJs,
            &f(l.files
                .iter()
                .find(|x| x.to_ascii_lowercase().starts_with("next.config"))
                .map(String::as_str)
                .unwrap_or("next.config")),
        );
    }
    let py: Vec<&str> = [
        "pyproject.toml",
        "requirements.txt",
        "setup.py",
        "Pipfile",
        "manage.py",
    ]
    .into_iter()
    .filter(|n| l.has(n))
    .collect();
    if !py.is_empty() {
        a.add(Tech::Python, &f(py[0]));
        a.langs.insert("Python".into());
        for m in &py {
            a.manifests.insert(f(m));
        }
        if l.has("manage.py") {
            a.add(Tech::Django, &f("manage.py"));
        }
        for m in ["pyproject.toml", "requirements.txt", "Pipfile"] {
            if let Some(s) = l.has(m).then(|| read_bounded(&dir.join(m))).flatten() {
                let low = s.to_ascii_lowercase();
                for (dep, t) in [
                    ("fastapi", Tech::FastApi),
                    ("django", Tech::Django),
                    ("flask", Tech::Flask),
                ] {
                    if has_token(&low, dep) {
                        a.add(t, &f(m));
                    }
                }
            }
        }
        if l.has("poetry.lock") {
            a.pms.insert("poetry".into());
        } else if l.has("uv.lock") {
            a.pms.insert("uv".into());
        } else if l.has("requirements.txt") {
            a.pms.insert("pip".into());
        }
    }
    if l.has("Cargo.toml") {
        a.add(Tech::Rust, &f("Cargo.toml"));
        a.langs.insert("Rust".into());
        a.manifests.insert(f("Cargo.toml"));
        a.pms.insert("cargo".into());
        a.builds.insert("Cargo".into());
        if let Some(s) = read_bounded(&dir.join("Cargo.toml"))
            && s.lines().any(|x| {
                let t = x.trim_start();
                t.starts_with("tauri ") || t.starts_with("tauri=") || t.starts_with("tauri.")
            })
        {
            a.add(Tech::Tauri, &f("Cargo.toml"));
        }
    }
    if l.has("tauri.conf.json") {
        a.add(Tech::Tauri, &f("tauri.conf.json"));
    }
    if l.has_dir("assets")
        && let Some(s) = read_bounded(&dir.join("ProjectSettings").join("ProjectVersion.txt"))
    {
        a.add(Tech::Unity, &f("ProjectSettings/ProjectVersion.txt"));
        a.langs.insert("C#".into());
        a.manifests.insert(f("ProjectSettings/ProjectVersion.txt"));
        if rel.is_empty() {
            a.unity_version = s
                .lines()
                .find_map(|x| x.strip_prefix("m_EditorVersion:"))
                .map(|v| v.trim().to_string())
                .filter(|v| s_security::launch::valid_unity_version(v));
        }
    }
    if let Some(u) = l.ext(".uproject") {
        a.add(Tech::Unreal, &f(u));
        a.langs.insert("C++".into());
        a.manifests.insert(f(u));
    }
    for e in [".sln", ".csproj", ".fsproj"] {
        if let Some(n) = l.ext(e) {
            a.add(Tech::DotNet, &f(n));
            a.langs.insert(if e == ".fsproj" {
                "F#".into()
            } else {
                "C#".into()
            });
            a.manifests.insert(f(n));
            a.builds.insert("MSBuild".into());
            if e == ".sln" && rel.is_empty() && a.solution.is_none() {
                a.solution = Some(n.clone());
            }
        }
    }
    for (m, build) in [
        ("pom.xml", "Maven"),
        ("build.gradle", "Gradle"),
        ("build.gradle.kts", "Gradle"),
    ] {
        if l.has(m) {
            a.add(Tech::Java, &f(m));
            a.langs.insert(if m.ends_with(".kts") {
                "Kotlin".into()
            } else {
                "Java".into()
            });
            a.manifests.insert(f(m));
            a.builds.insert(build.into());
        }
    }
    if l.has("go.mod") {
        a.add(Tech::Go, &f("go.mod"));
        a.langs.insert("Go".into());
        a.manifests.insert(f("go.mod"));
    }
    if l.has("CMakeLists.txt") || l.ext(".vcxproj").is_some() {
        let n = if l.has("CMakeLists.txt") {
            "CMakeLists.txt".to_string()
        } else {
            l.ext(".vcxproj").cloned().unwrap_or_default()
        };
        a.add(Tech::Cpp, &f(&n));
        a.langs.insert("C/C++".into());
        a.manifests.insert(f(&n));
        a.builds.insert(if n == "CMakeLists.txt" {
            "CMake".into()
        } else {
            "MSBuild".into()
        });
    }
    for c in [
        "docker-compose.yml",
        "docker-compose.yaml",
        "compose.yml",
        "compose.yaml",
    ] {
        if l.has(c) {
            a.add(Tech::DockerCompose, &f(c));
            a.manifests.insert(f(c));
        }
    }
    if l.has("pubspec.yaml")
        && let Some(s) = read_bounded(&dir.join("pubspec.yaml"))
        && s.lines().any(|x| x.trim_start().starts_with("flutter:"))
    {
        a.add(Tech::Flutter, &f("pubspec.yaml"));
        a.langs.insert("Dart".into());
        a.manifests.insert(f("pubspec.yaml"));
    }
    a.techs.difference(&before).copied().collect()
}

/// `dep` as a whole package name: `notdjango` and `flask-login` do not count as `django` / `flask`.
/// Letters, digits, `-` and `_` are name characters (PyPI names).
fn has_token(text: &str, dep: &str) -> bool {
    let w = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    text.match_indices(dep).any(|(i, _)| {
        let before = text[..i].chars().last();
        let after = text[i + dep.len()..].chars().next();
        !before.is_some_and(w) && !after.is_some_and(w)
    })
}

/// First plain paragraph of a README (headings, badges, HTML, code fences and links removed), ≤ 240 chars.
pub fn readme_summary(dir: &Path, l: &Listing) -> Option<String> {
    let name = l.files.iter().find(|f| {
        let x = f.to_ascii_lowercase();
        x == "readme.md" || x == "readme.txt" || x == "readme"
    })?;
    let s = read_bounded(&dir.join(name))?;
    let mut in_code = false;
    for block in s.split("\n\n") {
        let mut lines = Vec::new();
        for line in block.lines() {
            let t = line.trim();
            if t.starts_with("```") {
                in_code = !in_code;
                continue;
            }
            if in_code
                || t.is_empty()
                || t.starts_with('#')
                || t.starts_with('<')
                || t.starts_with("[![")
                || t.starts_with("![")
                || t.starts_with('|')
                || t.starts_with('>')
                || t.starts_with("---")
            {
                continue;
            }
            lines.push(t);
        }
        if !lines.is_empty() {
            return clean_text(&lines.join(" "));
        }
    }
    None
}

/// Plain text: markdown links reduced to their label, emphasis markers and control characters removed.
fn clean_text(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '[' => {
                let label: String = chars.by_ref().take_while(|&x| x != ']').collect();
                out.push_str(&label);
                if chars.peek() == Some(&'(') {
                    for x in chars.by_ref() {
                        if x == ')' {
                            break;
                        }
                    }
                }
            }
            '*' | '_' | '`' => {}
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    let t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then(|| {
        if t.chars().count() > 240 {
            format!("{}…", t.chars().take(239).collect::<String>())
        } else {
            t
        }
    })
}

/// Full detection for a project root: the root plus component folders (depth ≤ 2: `x/`, `apps/x/`, `packages/x/`).
pub fn detect(root: &Path) -> ScanInfo {
    let l = list(root);
    let mut a = Acc {
        techs: BTreeSet::new(),
        evidence: Vec::new(),
        langs: BTreeSet::new(),
        pms: BTreeSet::new(),
        builds: BTreeSet::new(),
        manifests: BTreeSet::new(),
        description: None,
        unity_version: None,
        solution: None,
    };
    let has_git = l.has_dir(".git") || l.has(".git");
    if has_git {
        a.add(Tech::Git, ".git");
    }
    let root_techs = detect_dir(root, "", &l, &mut a);
    let mut components = Vec::new();
    if !root_techs.is_empty() {
        components.push(Component {
            path: String::new(),
            techs: root_techs.into_iter().collect(),
        });
    }
    let mut candidates: Vec<(String, std::path::PathBuf)> = Vec::new();
    for d in l
        .dirs
        .iter()
        .filter(|d| !is_excluded(d) && !d.starts_with('.'))
    {
        let p = root.join(d);
        let low = d.to_ascii_lowercase();
        if matches!(low.as_str(), "apps" | "packages" | "services") {
            for s in list(&p)
                .dirs
                .iter()
                .filter(|s| !is_excluded(s) && !s.starts_with('.'))
                .take(40)
            {
                candidates.push((format!("{d}/{s}"), p.join(s)));
            }
        } else {
            candidates.push((d.clone(), p));
        }
    }
    for (rel, p) in candidates.into_iter().take(80) {
        let sl = list(&p);
        if !is_project(&p, &sl) {
            continue;
        }
        let t = detect_dir(&p, &rel, &sl, &mut a);
        let own: Vec<Tech> = t.into_iter().collect();
        components.push(Component {
            path: rel,
            techs: if own.is_empty() {
                component_techs(&p, &sl)
            } else {
                own
            },
        });
    }
    if a.description.is_none() {
        a.description = readme_summary(root, &l);
    }
    ScanInfo {
        techs: a.techs.into_iter().collect(),
        evidence: a.evidence,
        components: components
            .into_iter()
            .filter(|c| !c.techs.is_empty())
            .collect(),
        languages: a.langs.into_iter().collect(),
        package_managers: a.pms.into_iter().collect(),
        build_systems: a.builds.into_iter().collect(),
        manifests: a.manifests.into_iter().take(40).collect(),
        description: a.description,
        unity_version: a.unity_version,
        solution: a.solution,
        has_git,
        top_dirs: l
            .dirs
            .iter()
            .filter(|d| !d.starts_with('.'))
            .take(24)
            .cloned()
            .collect(),
        top_files: l.files.len() as u32,
        git_summary: None,
    }
}

/// Technologies of a component whose techs were already credited to the project by an earlier folder.
fn component_techs(p: &Path, l: &Listing) -> Vec<Tech> {
    let mut a = Acc {
        techs: BTreeSet::new(),
        evidence: Vec::new(),
        langs: BTreeSet::new(),
        pms: BTreeSet::new(),
        builds: BTreeSet::new(),
        manifests: BTreeSet::new(),
        description: Some(String::new()),
        unity_version: None,
        solution: Some(String::new()),
    };
    detect_dir(p, "x", l, &mut a);
    a.techs.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    pub(crate) fn fixture(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("s-proj-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        for (f, c) in files {
            let p = d.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, c).unwrap();
        }
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn monorepo_next_frontend_python_backend_is_one_project() {
        let d = fixture(
            "mono",
            &[
                (
                    "frontend/package.json",
                    r#"{"dependencies":{"next":"15","react":"19"}}"#,
                ),
                ("frontend/pnpm-lock.yaml", ""),
                (
                    "backend/pyproject.toml",
                    "[project]\ndependencies = [\"fastapi>=0.110\", \"uvicorn\"]",
                ),
                (
                    "README.md",
                    "# Shop\n\n[![ci](x)](y)\n\nA **small** shop with a [Next.js](https://nextjs.org) storefront.\n",
                ),
            ],
        );
        let l = list(&d);
        assert!(!is_project(&d, &l), "no root manifest");
        assert!(
            is_component_group(&d, &l),
            "frontend + backend form one product"
        );
        let s = detect(&d);
        for t in [
            Tech::Node,
            Tech::NextJs,
            Tech::React,
            Tech::Python,
            Tech::FastApi,
        ] {
            assert!(s.techs.contains(&t), "{t:?} missing: {:?}", s.techs);
        }
        assert!(!s.techs.contains(&Tech::Django) && !s.techs.contains(&Tech::Flask));
        assert_eq!(s.components.len(), 2);
        assert_eq!(
            s.description.as_deref(),
            Some("A small shop with a Next.js storefront.")
        );
        assert!(s.package_managers.contains(&"pnpm".to_string()));
        assert!(
            s.evidence
                .iter()
                .any(|e| e.tech == Tech::FastApi && e.file == "backend/pyproject.toml")
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn tauri_rust_unity_dotnet_and_more() {
        let d = fixture(
            "tauri",
            &[
                (
                    "package.json",
                    r#"{"devDependencies":{"@tauri-apps/cli":"2","vite":"8"},"dependencies":{"react":"19"}}"#,
                ),
                ("tsconfig.json", "{}"),
                (
                    "src-tauri/Cargo.toml",
                    "[package]\nname=\"x\"\n[dependencies]\ntauri = { version = \"2\" }\n",
                ),
                ("src-tauri/tauri.conf.json", "{}"),
                (".git/HEAD", "ref: refs/heads/main\n"),
            ],
        );
        let s = detect(&d);
        for t in [Tech::Node, Tech::React, Tech::Tauri, Tech::Rust, Tech::Git] {
            assert!(s.techs.contains(&t), "{t:?}: {:?}", s.techs);
        }
        assert!(s.languages.contains(&"TypeScript".to_string()) && s.has_git);
        let _ = fs::remove_dir_all(&d);
        let u = fixture(
            "unity",
            &[
                ("Assets/a.cs", ""),
                (
                    "ProjectSettings/ProjectVersion.txt",
                    "m_EditorVersion: 2022.3.21f1\nm_EditorVersionWithRevision: x\n",
                ),
                ("Game.sln", ""),
            ],
        );
        let s = detect(&u);
        assert!(s.techs.contains(&Tech::Unity) && s.techs.contains(&Tech::DotNet));
        assert_eq!(s.unity_version.as_deref(), Some("2022.3.21f1"));
        assert_eq!(s.solution.as_deref(), Some("Game.sln"));
        let _ = fs::remove_dir_all(&u);
        let g = fixture(
            "misc",
            &[
                ("go.mod", "module x"),
                ("compose.yaml", "services: {}"),
                ("CMakeLists.txt", ""),
                (
                    "pubspec.yaml",
                    "dependencies:\n  flutter:\n    sdk: flutter\n",
                ),
                ("Game.uproject", "{}"),
                ("build.gradle.kts", ""),
                ("manage.py", ""),
            ],
        );
        let s = detect(&g);
        for t in [
            Tech::Go,
            Tech::DockerCompose,
            Tech::Cpp,
            Tech::Flutter,
            Tech::Unreal,
            Tech::Java,
            Tech::Python,
            Tech::Django,
        ] {
            assert!(s.techs.contains(&t), "{t:?}");
        }
        let _ = fs::remove_dir_all(&g);
    }

    #[test]
    fn invalid_or_hostile_manifests_are_data_only() {
        let big = "x".repeat(MAX_MANIFEST as usize + 10);
        let d = fixture(
            "bad",
            &[
                ("package.json", "{ this is not json"),
                ("requirements.txt", "notdjango==1\nflask-login\n"),
                ("pyproject.toml", &big),
                (
                    "README.md",
                    "<script>alert(1)</script>\n\n# T\n\nUse `rm -rf /` <b>carefully</b>\n",
                ),
            ],
        );
        let s = detect(&d);
        assert!(s.techs.contains(&Tech::Node), "present even if unparsable");
        assert!(!s.techs.contains(&Tech::React));
        assert!(!s.techs.contains(&Tech::Django), "token match only");
        assert!(
            !s.techs.contains(&Tech::Flask),
            "flask-login is a different package"
        );
        assert_eq!(
            s.description.as_deref(),
            Some("Use rm -rf / <b>carefully</b>"),
            "kept as plain text — the UI renders text, never HTML"
        );
        let _ = fs::remove_dir_all(&d);
        let e = fixture("empty", &[("notes.txt", "")]);
        assert!(!is_project(&e, &list(&e)));
        assert!(
            detect(&e).techs.is_empty(),
            "unknown type stays empty (shown as Unknown)"
        );
        let _ = fs::remove_dir_all(&e);
    }
}
