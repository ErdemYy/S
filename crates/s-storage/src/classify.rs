//! Developer-aware classification. A folder is recognised as an artifact only with evidence beyond its name: a
//! sibling manifest (`package.json`, `Cargo.toml`, `*.uproject`, Unity `Assets` + `ProjectSettings`) or a marker
//! inside it (`CACHEDIR.TAG`, `pyvenv.cfg`, `.rustc_info.json`). "Rebuildable" and "safe to remove" are kept apart:
//! the risk level is a separate column, and deliverables or user data (Unity `Build`, Unreal `Saved`/`Binaries`,
//! `dist`) are High even when a tool could regenerate part of them. Project sources and VCS metadata are Protected.
use crate::fsx::Entry;
use crate::model::{ArtifactKind, Category, Ecosystem, RebuildCost, Risk};

pub mod m {
    pub const PKG_JSON: u32 = 1;
    pub const CARGO_TOML: u32 = 1 << 1;
    pub const PY: u32 = 1 << 2;
    pub const UPROJECT: u32 = 1 << 3;
    pub const UNITY_ASSETS: u32 = 1 << 4;
    pub const UNITY_SETTINGS: u32 = 1 << 5;
    pub const GIT: u32 = 1 << 6;
    pub const CACHEDIR_TAG: u32 = 1 << 7;
    pub const PYVENV_CFG: u32 = 1 << 8;
    pub const RUSTC_INFO: u32 = 1 << 9;
    pub const RUST_PROFILE: u32 = 1 << 10;
    pub const PYC: u32 = 1 << 11;
    pub const HAS_FILES: u32 = 1 << 12;
    pub const STORE_VERSION: u32 = 1 << 13;
    pub const UNITY: u32 = UNITY_ASSETS | UNITY_SETTINGS;
}

/// Marker bits of a folder from its own listing.
pub fn markers(entries: &[Entry]) -> u32 {
    let mut b = 0;
    for e in entries {
        let n = e.name.to_ascii_lowercase();
        if e.is_dir() {
            match n.as_str() {
                "assets" => b |= m::UNITY_ASSETS,
                "projectsettings" => b |= m::UNITY_SETTINGS,
                ".git" => b |= m::GIT,
                "debug" | "release" => b |= m::RUST_PROFILE,
                _ if n.len() <= 4
                    && n.starts_with('v')
                    && n[1..].bytes().all(|c| c.is_ascii_digit())
                    && n.len() > 1 =>
                {
                    b |= m::STORE_VERSION
                }
                _ => {}
            }
        } else {
            b |= m::HAS_FILES;
            match n.as_str() {
                "package.json" => b |= m::PKG_JSON,
                "cargo.toml" => b |= m::CARGO_TOML,
                "pyproject.toml" | "requirements.txt" | "setup.py" | "setup.cfg" | "pipfile" => {
                    b |= m::PY
                }
                ".git" => b |= m::GIT, // worktree / submodule pointer file
                "cachedir.tag" => b |= m::CACHEDIR_TAG,
                "pyvenv.cfg" => b |= m::PYVENV_CFG,
                ".rustc_info.json" => b |= m::RUSTC_INFO,
                _ if n.ends_with(".uproject") => b |= m::UPROJECT,
                _ if n.ends_with(".pyc") => b |= m::PYC,
                _ => {}
            }
        }
    }
    b
}

pub fn is_project(b: u32) -> bool {
    b & (m::PKG_JSON | m::CARGO_TOML | m::PY | m::UPROJECT | m::GIT) != 0
        || b & m::UNITY == m::UNITY
}

fn eco_of(b: u32) -> Ecosystem {
    if b & m::UNITY == m::UNITY {
        Ecosystem::Unity
    } else if b & m::UPROJECT != 0 {
        Ecosystem::Unreal
    } else if b & m::CARGO_TOML != 0 {
        Ecosystem::Rust
    } else if b & m::PKG_JSON != 0 {
        Ecosystem::Node
    } else if b & m::PY != 0 {
        Ecosystem::Python
    } else {
        Ecosystem::None
    }
}

/// Classification context handed from a folder to its sub-folders.
#[derive(Debug, Clone, Copy)]
pub struct Ctx {
    pub cat: Category,
    pub eco: Ecosystem,
    /// the nearest enclosing artifact (children inherit its category)
    pub artifact: Option<ArtifactKind>,
    pub protected: bool,
    pub in_project: bool,
    /// marker bits of the parent folder
    pub parent_markers: u32,
    /// depth below the scan root (root = 0)
    pub depth: u32,
    pub volume_root: bool,
    /// the parent is `<drive>\Users\<name>`
    pub profile: bool,
    /// the parent is `<drive>\Users`
    pub users: bool,
}

impl Ctx {
    pub fn root(volume: bool) -> Self {
        Ctx {
            cat: Category::Unknown,
            eco: Ecosystem::None,
            artifact: None,
            protected: false,
            in_project: false,
            parent_markers: 0,
            depth: 0,
            volume_root: volume,
            profile: false,
            users: false,
        }
    }
}

/// Result for one folder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Class {
    pub cat: Category,
    pub eco: Ecosystem,
    /// set only on the folder that *is* the artifact (not on its descendants)
    pub artifact: Option<ArtifactKind>,
    pub protected: bool,
    pub reason: Option<&'static str>,
}

/// Artifact table: category, ecosystem, base risk, rebuild cost, rebuild hint key.
pub fn info(k: ArtifactKind) -> (Category, Ecosystem, Risk, RebuildCost, &'static str) {
    use ArtifactKind::*;
    use Category as C;
    use Ecosystem as E;
    use RebuildCost as B;
    use Risk as R;
    match k {
        NodeModules => (
            C::Dependency,
            E::Node,
            R::Caution,
            B::Minutes,
            "st.rb.npmInstall",
        ),
        NextBuild => (
            C::GeneratedBuild,
            E::Node,
            R::Low,
            B::Minutes,
            "st.rb.nextBuild",
        ),
        FrameworkBuild => (
            C::GeneratedBuild,
            E::Node,
            R::Low,
            B::Minutes,
            "st.rb.frameworkBuild",
        ),
        BundlerCache => (C::Cache, E::Node, R::Low, B::Seconds, "st.rb.auto"),
        NodeDist => (
            C::GeneratedBuild,
            E::Node,
            R::High,
            B::Minutes,
            "st.rb.npmBuild",
        ),
        PnpmStore => (C::Cache, E::Node, R::Caution, B::Minutes, "st.rb.pnpmStore"),
        RustTarget => (
            C::GeneratedBuild,
            E::Rust,
            R::Caution,
            B::Minutes,
            "st.rb.cargoBuild",
        ),
        RustProfile => (
            C::GeneratedBuild,
            E::Rust,
            R::Caution,
            B::Minutes,
            "st.rb.cargoBuild",
        ),
        RustIncremental => (
            C::Cache,
            E::Rust,
            R::Low,
            B::Minutes,
            "st.rb.cargoIncremental",
        ),
        PythonVenv => (
            C::Dependency,
            E::Python,
            R::Caution,
            B::Minutes,
            "st.rb.venv",
        ),
        PythonBytecode => (C::Cache, E::Python, R::Low, B::Seconds, "st.rb.auto"),
        PythonToolCache => (C::Cache, E::Python, R::Low, B::Seconds, "st.rb.auto"),
        UnityLibrary => (
            C::Cache,
            E::Unity,
            R::Caution,
            B::Long,
            "st.rb.unityReimport",
        ),
        UnityShaderCache => (C::Cache, E::Unity, R::Low, B::Minutes, "st.rb.unityShaders"),
        UnityTemp => (
            C::Temporary,
            E::Unity,
            R::Low,
            B::Seconds,
            "st.rb.unityTemp",
        ),
        UnityLogs => (
            C::Temporary,
            E::Unity,
            R::Low,
            B::NotRebuildable,
            "st.rb.logs",
        ),
        UnityObj => (
            C::GeneratedBuild,
            E::Unity,
            R::Low,
            B::Minutes,
            "st.rb.unityCompile",
        ),
        UnityBuild => (
            C::GeneratedBuild,
            E::Unity,
            R::High,
            B::Long,
            "st.rb.unityBuild",
        ),
        UnrealIntermediate => (
            C::GeneratedBuild,
            E::Unreal,
            R::Caution,
            B::Long,
            "st.rb.unrealBuild",
        ),
        UnrealDdc => (C::Cache, E::Unreal, R::Caution, B::Long, "st.rb.unrealDdc"),
        UnrealBinaries => (
            C::GeneratedBuild,
            E::Unreal,
            R::High,
            B::Long,
            "st.rb.unrealBinaries",
        ),
        UnrealSaved => (
            C::UserData,
            E::Unreal,
            R::High,
            B::NotRebuildable,
            "st.rb.unrealSaved",
        ),
    }
}

fn artifact(k: ArtifactKind, reason: &'static str) -> Class {
    let (cat, eco, ..) = info(k);
    Class {
        cat,
        eco,
        artifact: Some(k),
        protected: false,
        reason: Some(reason),
    }
}

const SYSTEM_DIRS: [&str; 9] = [
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "$recycle.bin",
    "system volume information",
    "recovery",
    "$windows.~bt",
    "$windows.~ws",
];
const USER_DIRS: [&str; 7] = [
    "desktop",
    "documents",
    "pictures",
    "videos",
    "music",
    "downloads",
    "onedrive",
];

/// Classify folder `name` (its own markers `own`) inside a parent described by `p`.
pub fn classify(name: &str, own: u32, p: &Ctx) -> Class {
    use ArtifactKind::*;
    let n = name.to_ascii_lowercase();
    let inherit = Class {
        cat: p.cat,
        eco: p.eco,
        artifact: None,
        protected: p.protected,
        reason: None,
    };
    // inside an artifact: only well-known sub-artifacts are named, the rest inherits
    if let Some(a) = p.artifact {
        return match (a, n.as_str()) {
            (RustTarget, "debug" | "release") => artifact(RustProfile, "st.r.rustProfile"),
            (RustTarget, _) if own & m::RUSTC_INFO == 0 && (own & m::RUST_PROFILE != 0) => inherit,
            (RustProfile, "incremental") => artifact(RustIncremental, "st.r.rustIncremental"),
            (UnityLibrary, "shadercache") => artifact(UnityShaderCache, "st.r.unityShaderCache"),
            _ => inherit,
        };
    }
    if p.protected {
        return inherit;
    }
    if n == ".git" {
        return Class {
            cat: Category::Source,
            eco: Ecosystem::Git,
            artifact: None,
            protected: true,
            reason: Some("st.r.git"),
        };
    }
    if p.volume_root && p.depth == 0 && SYSTEM_DIRS.contains(&n.as_str()) {
        return Class {
            cat: Category::System,
            eco: Ecosystem::None,
            artifact: None,
            protected: true,
            reason: Some("st.r.system"),
        };
    }
    let pm = p.parent_markers;
    if pm & m::PKG_JSON != 0 {
        match n.as_str() {
            "node_modules" => return artifact(NodeModules, "st.r.nodeModules"),
            ".next" => return artifact(NextBuild, "st.r.nextBuild"),
            ".nuxt" | ".svelte-kit" | ".angular" | ".output" => {
                return artifact(FrameworkBuild, "st.r.frameworkBuild");
            }
            ".turbo" | ".parcel-cache" | ".vite" => {
                return artifact(BundlerCache, "st.r.bundlerCache");
            }
            "dist" | "build" | "out" => return artifact(NodeDist, "st.r.nodeDist"),
            _ => {}
        }
    }
    if pm & m::CARGO_TOML != 0
        && n == "target"
        && own & (m::CACHEDIR_TAG | m::RUSTC_INFO | m::RUST_PROFILE) != 0
    {
        return artifact(RustTarget, "st.r.rustTarget");
    }
    if pm & m::UNITY == m::UNITY {
        match n.as_str() {
            "library" => return artifact(UnityLibrary, "st.r.unityLibrary"),
            "temp" => return artifact(UnityTemp, "st.r.unityTemp"),
            "logs" => return artifact(UnityLogs, "st.r.unityLogs"),
            "obj" => return artifact(UnityObj, "st.r.unityObj"),
            "build" | "builds" => return artifact(UnityBuild, "st.r.unityBuild"),
            "assets" | "packages" | "projectsettings" | "usersettings" => {
                return Class {
                    cat: Category::Source,
                    eco: Ecosystem::Unity,
                    artifact: None,
                    protected: true,
                    reason: Some("st.r.unitySource"),
                };
            }
            _ => {}
        }
    }
    if pm & m::UPROJECT != 0 {
        match n.as_str() {
            "intermediate" => return artifact(UnrealIntermediate, "st.r.unrealIntermediate"),
            "deriveddatacache" => return artifact(UnrealDdc, "st.r.unrealDdc"),
            "binaries" => return artifact(UnrealBinaries, "st.r.unrealBinaries"),
            "saved" => return artifact(UnrealSaved, "st.r.unrealSaved"),
            "content" | "config" | "source" | "plugins" => {
                return Class {
                    cat: Category::Source,
                    eco: Ecosystem::Unreal,
                    artifact: None,
                    protected: true,
                    reason: Some("st.r.unrealSource"),
                };
            }
            _ => {}
        }
    }
    if own & m::PYVENV_CFG != 0 {
        return artifact(PythonVenv, "st.r.pythonVenv");
    }
    if n == "__pycache__" && (own & m::PYC != 0 || own & m::HAS_FILES == 0) {
        return artifact(PythonBytecode, "st.r.pythonBytecode");
    }
    if matches!(n.as_str(), ".pytest_cache" | ".mypy_cache" | ".ruff_cache")
        && own & m::CACHEDIR_TAG != 0
    {
        return artifact(PythonToolCache, "st.r.pythonToolCache");
    }
    if n == ".pnpm-store" && own & m::STORE_VERSION != 0 {
        return artifact(PnpmStore, "st.r.pnpmStore");
    }
    if p.profile && USER_DIRS.contains(&n.as_str()) {
        return Class {
            cat: Category::UserData,
            eco: Ecosystem::None,
            artifact: None,
            protected: false,
            reason: Some("st.r.userFolder"),
        };
    }
    if is_project(own) {
        return Class {
            cat: Category::Source,
            eco: eco_of(own),
            artifact: None,
            protected: false,
            reason: Some("st.r.project"),
        };
    }
    if p.in_project {
        return Class {
            reason: None,
            ..inherit
        };
    }
    Class {
        cat: if p.cat == Category::UserData {
            Category::UserData
        } else {
            Category::Unknown
        },
        eco: Ecosystem::None,
        artifact: None,
        protected: false,
        reason: None,
    }
}

/// Context for the children of a folder classified as `c` with markers `own`.
pub fn child_ctx(p: &Ctx, name: &str, c: &Class, own: u32) -> Ctx {
    let n = name.to_ascii_lowercase();
    Ctx {
        cat: c.cat,
        eco: c.eco,
        artifact: c.artifact.or(p.artifact),
        protected: c.protected,
        in_project: p.in_project || is_project(own) || c.cat == Category::Source,
        parent_markers: own,
        depth: p.depth + 1,
        volume_root: p.volume_root,
        users: p.volume_root && p.depth == 0 && n == "users",
        profile: p.users,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, dir: bool) -> Entry {
        Entry {
            name: name.into(),
            attrs: if dir { crate::fsx::ATTR_DIRECTORY } else { 0 },
            logical: 0,
            alloc: None,
            mtime: 0,
            file_id: 0,
        }
    }
    fn ctx(parent: &[Entry]) -> Ctx {
        Ctx {
            parent_markers: markers(parent),
            in_project: is_project(markers(parent)),
            depth: 1,
            ..Ctx::root(false)
        }
    }

    #[test]
    fn node_rust_python_need_evidence() {
        let node = ctx(&[e("package.json", false)]);
        assert_eq!(
            classify("node_modules", 0, &node).artifact,
            Some(ArtifactKind::NodeModules)
        );
        assert_eq!(
            classify("dist", 0, &node).artifact,
            Some(ArtifactKind::NodeDist)
        );
        let plain = ctx(&[e("readme.txt", false)]);
        assert_eq!(
            classify("node_modules", 0, &plain).artifact,
            None,
            "no manifest → no artifact"
        );
        assert_eq!(classify("dist", 0, &plain).artifact, None);

        let rust = ctx(&[e("Cargo.toml", false)]);
        let tgt = markers(&[e("CACHEDIR.TAG", false), e("debug", true)]);
        assert_eq!(
            classify("target", tgt, &rust).artifact,
            Some(ArtifactKind::RustTarget)
        );
        assert_eq!(
            classify("target", 0, &rust).artifact,
            None,
            "an empty `target` is not Cargo's"
        );
        assert_eq!(
            classify("target", tgt, &plain).artifact,
            None,
            "no Cargo.toml → not Rust"
        );

        assert_eq!(
            classify("whatever", markers(&[e("pyvenv.cfg", false)]), &plain).artifact,
            Some(ArtifactKind::PythonVenv)
        );
        assert_eq!(
            classify(".venv", 0, &plain).artifact,
            None,
            "a venv needs pyvenv.cfg"
        );
        assert_eq!(
            classify(
                "__pycache__",
                markers(&[e("a.cpython-312.pyc", false)]),
                &plain
            )
            .artifact,
            Some(ArtifactKind::PythonBytecode)
        );
        assert_eq!(
            classify("__pycache__", markers(&[e("notes.docx", false)]), &plain).artifact,
            None,
            "foreign files → not bytecode"
        );
        assert_eq!(classify(".pytest_cache", 0, &plain).artifact, None);
    }

    #[test]
    fn unity_and_unreal_protect_sources() {
        let unity = ctx(&[e("Assets", true), e("ProjectSettings", true)]);
        assert_eq!(
            classify("Library", 0, &unity).artifact,
            Some(ArtifactKind::UnityLibrary)
        );
        assert_eq!(
            classify("Temp", 0, &unity).artifact,
            Some(ArtifactKind::UnityTemp)
        );
        let a = classify("Assets", 0, &unity);
        assert!(a.protected && a.cat == Category::Source && a.artifact.is_none());
        assert!(classify("Packages", 0, &unity).protected);
        assert!(classify("ProjectSettings", 0, &unity).protected);
        let only_assets = ctx(&[e("Assets", true)]);
        assert_eq!(
            classify("Library", 0, &only_assets).artifact,
            None,
            "Unity needs Assets + ProjectSettings"
        );

        let ue = ctx(&[e("Game.uproject", false)]);
        assert_eq!(
            classify("Intermediate", 0, &ue).artifact,
            Some(ArtifactKind::UnrealIntermediate)
        );
        assert_eq!(
            classify("DerivedDataCache", 0, &ue).artifact,
            Some(ArtifactKind::UnrealDdc)
        );
        let saved = classify("Saved", 0, &ue);
        assert_eq!(
            saved.cat,
            Category::UserData,
            "Saved may hold autosaves and configs"
        );
        assert_eq!(info(ArtifactKind::UnrealSaved).2, Risk::High);
        assert!(classify("Content", 0, &ue).protected && classify("Source", 0, &ue).protected);
    }

    #[test]
    fn git_and_system_folders_are_protected_and_inheritance() {
        let p = ctx(&[e("package.json", false)]);
        let g = classify(".git", 0, &p);
        assert!(g.protected && g.eco == Ecosystem::Git);
        let inside = child_ctx(&p, ".git", &g, 0);
        assert!(
            classify("node_modules", 0, &inside).protected,
            "nothing inside .git is a candidate"
        );
        assert_eq!(classify("node_modules", 0, &inside).artifact, None);
        let vol = Ctx::root(true);
        assert_eq!(classify("Windows", 0, &vol).cat, Category::System);
        assert!(classify("Program Files", 0, &vol).protected);
        // inside node_modules nothing is re-classified (no nested candidates)
        let nm = classify("node_modules", 0, &p);
        let in_nm = child_ctx(&p, "node_modules", &nm, 0);
        let deep = classify(
            "node_modules",
            0,
            &Ctx {
                parent_markers: markers(&[e("package.json", false)]),
                ..in_nm
            },
        );
        assert_eq!(deep.artifact, None);
        assert_eq!(deep.cat, Category::Dependency);
        // Rust target → profile → incremental are named sub-artifacts
        let rust = ctx(&[e("Cargo.toml", false)]);
        let t = classify("target", markers(&[e("CACHEDIR.TAG", false)]), &rust);
        let in_t = child_ctx(&rust, "target", &t, 0);
        let d = classify("debug", 0, &in_t);
        assert_eq!(d.artifact, Some(ArtifactKind::RustProfile));
        let in_d = child_ctx(&in_t, "debug", &d, 0);
        assert_eq!(
            classify("incremental", 0, &in_d).artifact,
            Some(ArtifactKind::RustIncremental)
        );
    }

    #[test]
    fn user_profile_folders() {
        let vol = Ctx::root(true);
        let users = classify("Users", 0, &vol);
        let c1 = child_ctx(&vol, "Users", &users, 0);
        let me = classify("someone", 0, &c1);
        let c2 = child_ctx(&c1, "someone", &me, 0);
        assert_eq!(classify("Documents", 0, &c2).cat, Category::UserData);
        assert_eq!(
            classify("Documents", 0, &Ctx::root(false)).cat,
            Category::Unknown
        );
    }
}
