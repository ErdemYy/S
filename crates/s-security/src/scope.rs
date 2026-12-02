//! Filesystem scope (SECURITY_MODEL §5). A `ScopedPath` can only be produced here: the input is canonicalised
//! (symlinks, junctions and `..` resolved by the OS, the `\\?\` prefix removed) and must lie inside one of the
//! granted roots, compared component by component (case-insensitive, as on NTFS). A junction or symlink that
//! points outside every root therefore yields an error, never a path.
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeError {
    /// the path does not exist or cannot be resolved
    NotFound,
    /// the resolved path is outside every granted root
    OutOfScope,
    /// not an absolute local path (UNC/network shares and device paths are refused)
    Unsupported,
}

/// A canonical, existing path inside a granted root. Construct with [`ScopedPath::new`] only.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScopedPath(PathBuf);

impl ScopedPath {
    /// Resolve `p` and accept it only if it lies inside (or equals) one of `roots`.
    /// `roots` are canonicalised the same way, so a root given through a junction is compared by its target.
    pub fn new(p: &Path, roots: &[PathBuf]) -> Result<Self, ScopeError> {
        let c = canonical(p)?;
        for r in roots {
            if let Ok(rc) = canonical(r)
                && is_within(&c, &rc)
            {
                return Ok(Self(c));
            }
        }
        Err(ScopeError::OutOfScope)
    }

    /// A granted root itself (the user picked it in the native folder dialog).
    pub fn root(p: &Path) -> Result<Self, ScopeError> {
        let c = canonical(p)?;
        if is_drive_root(&c) {
            // a whole drive is never a discovery root (no "scan C:\")
            return Err(ScopeError::Unsupported);
        }
        Ok(Self(c))
    }

    pub fn as_path(&self) -> &Path {
        &self.0
    }
    pub fn into_path(self) -> PathBuf {
        self.0
    }
}

/// Canonical form: OS-resolved, `\\?\` prefix stripped, local drive paths only (`C:\…`).
pub fn canonical(p: &Path) -> Result<PathBuf, ScopeError> {
    if !p.is_absolute() {
        return Err(ScopeError::Unsupported);
    }
    let c = std::fs::canonicalize(p).map_err(|_| ScopeError::NotFound)?;
    let s = c.to_string_lossy();
    let plain = s.strip_prefix(r"\\?\").unwrap_or(&s);
    // `\\?\UNC\server\share` and other device forms are not local drive paths
    if plain.starts_with(r"UNC\")
        || plain.starts_with(r"\\")
        || plain.len() < 3
        || plain.as_bytes()[1] != b':'
    {
        return Err(ScopeError::Unsupported);
    }
    Ok(PathBuf::from(plain))
}

/// `child` equals `root` or is below it (component-wise, case-insensitive). No string prefix tricks:
/// `C:\Proje2` is not inside `C:\Proje`.
pub fn is_within(child: &Path, root: &Path) -> bool {
    let norm = |p: &Path| -> Vec<String> {
        p.components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    let (c, r) = (norm(child), norm(root));
    if c.iter().any(|x| x == "..") || r.is_empty() {
        return false;
    }
    c.len() >= r.len() && c[..r.len()] == r[..]
}

fn is_drive_root(p: &Path) -> bool {
    p.components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .count()
        == 0
}

/// True for symlinks, junctions, mount points and other reparse points (never followed by the scanner).
pub fn is_reparse_point(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || meta.file_type().is_symlink()
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("s-scope-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("inner")).unwrap();
        d
    }

    #[test]
    fn inside_and_outside() {
        let root = tmp("io");
        let roots = [root.clone()];
        assert!(ScopedPath::new(&root.join("inner"), &roots).is_ok());
        assert!(ScopedPath::new(&root, &roots).is_ok());
        assert_eq!(
            ScopedPath::new(&root.join("inner").join("..").join(".."), &roots),
            Err(ScopeError::OutOfScope)
        );
        assert_eq!(
            ScopedPath::new(&std::env::temp_dir(), &roots),
            Err(ScopeError::OutOfScope)
        );
        assert_eq!(
            ScopedPath::new(&root.join("missing"), &roots),
            Err(ScopeError::NotFound)
        );
        assert_eq!(
            ScopedPath::new(Path::new("relative"), &roots),
            Err(ScopeError::Unsupported)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prefix_is_not_containment() {
        assert!(is_within(Path::new(r"C:\Proje\S"), Path::new(r"C:\Proje")));
        assert!(is_within(Path::new(r"c:\proje\s"), Path::new(r"C:\Proje")));
        assert!(!is_within(Path::new(r"C:\Proje2"), Path::new(r"C:\Proje")));
        assert!(!is_within(
            Path::new(r"C:\Proje\..\Windows"),
            Path::new(r"C:\Proje")
        ));
    }

    #[test]
    fn drive_roots_are_not_discovery_roots() {
        assert_eq!(
            ScopedPath::root(Path::new(r"C:\")),
            Err(ScopeError::Unsupported)
        );
        assert!(ScopedPath::root(Path::new(r"\\server\share")).is_err());
    }

    /// A junction inside the root that points outside it must not produce a scoped path.
    #[test]
    fn junction_escaping_the_root_is_refused() {
        let root = tmp("junction");
        let outside = tmp("junction-target");
        let link = root.join("escape");
        if !make_junction(&link, &outside) {
            eprintln!("junction could not be created on this machine — test skipped");
            return;
        }
        let roots = [root.clone()];
        assert_eq!(ScopedPath::new(&link, &roots), Err(ScopeError::OutOfScope));
        assert!(is_reparse_point(&std::fs::symlink_metadata(&link).unwrap()));
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    /// Test helper only: junctions need no privilege (unlike symlinks); created with the built-in cmdlet.
    pub(crate) fn make_junction(link: &Path, target: &Path) -> bool {
        std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-File"])
            .arg(write_junction_script())
            .arg(link)
            .arg(target)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
            && link.exists()
    }

    fn write_junction_script() -> PathBuf {
        let p = std::env::temp_dir().join(format!("s-mkjunction-{}.ps1", std::process::id()));
        std::fs::write(
            &p,
            "param($l,$t) New-Item -ItemType Junction -Path $l -Target $t | Out-Null",
        )
        .unwrap();
        p
    }
}
