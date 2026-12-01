//! Test data isolation (Phase 03R). Automated tests set `S_TEST_DATA_DIR` so S keeps its SQLite database and
//! WebView2 profile in a throw-away directory instead of the user's `%APPDATA%\app.s.desktop`.
//! The variable is honoured only for a directory that sits **directly** in the system temp directory and whose
//! name starts with `s-test-`; any other value is ignored (S then uses the normal location), so the switch can
//! never point S at arbitrary user folders.
use std::path::{Path, PathBuf};

pub const ENV: &str = "S_TEST_DATA_DIR";
pub const PREFIX: &str = "s-test-";

pub fn test_data_dir() -> Option<PathBuf> {
    let raw = std::env::var_os(ENV)?;
    let ok = validate(Path::new(&raw), &std::env::temp_dir());
    if ok.is_none() {
        eprintln!(
            "[S] {ENV} ignored (must be a {PREFIX}* directory directly inside the temp directory)"
        );
    }
    ok
}

pub fn validate(p: &Path, tmp: &Path) -> Option<PathBuf> {
    if !p.is_absolute() {
        return None;
    }
    let name = p.file_name()?.to_str()?;
    if !name.starts_with(PREFIX) || name.len() <= PREFIX.len() || name.contains("..") {
        return None;
    }
    std::fs::create_dir_all(p).ok()?;
    let parent = std::fs::canonicalize(p.parent()?).ok()?;
    let tmp = std::fs::canonicalize(tmp).ok()?;
    (parent == tmp).then(|| p.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_prefixed_dirs_directly_in_temp_are_accepted() {
        let tmp = std::env::temp_dir();
        let good = tmp.join(format!("{PREFIX}unit-{}", std::process::id()));
        assert_eq!(validate(&good, &tmp), Some(good.clone()));
        let _ = std::fs::remove_dir_all(&good);
        assert!(
            validate(&tmp.join("not-a-test-dir"), &tmp).is_none(),
            "prefix required"
        );
        assert!(
            validate(&tmp.join(PREFIX), &tmp).is_none(),
            "bare prefix rejected"
        );
        assert!(
            validate(Path::new("s-test-relative"), &tmp).is_none(),
            "relative rejected"
        );
        let nested = tmp
            .join(format!("{PREFIX}outer-{}", std::process::id()))
            .join(format!("{PREFIX}inner"));
        assert!(
            validate(&nested, &tmp).is_none(),
            "must sit directly in temp"
        );
        let _ = std::fs::remove_dir_all(nested.parent().unwrap());
        if let Ok(appdata) = std::env::var("APPDATA") {
            assert!(
                validate(&Path::new(&appdata).join("s-test-x"), &tmp).is_none(),
                "never under %APPDATA%"
            );
        }
    }
}
