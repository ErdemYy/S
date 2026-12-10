//! Small helpers: wide strings, COM string out-parameters, paths of the browser data folder.
use std::path::{Path, PathBuf};
use windows::core::PWSTR;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Reads a COM string out-parameter (`*mut PWSTR`) and frees it.
pub fn take(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_err() || p.is_null() {
        return String::new();
    }
    webview2_com::take_pwstr(p)
}

pub fn get_bool(f: impl FnOnce(*mut windows::core::BOOL) -> windows::core::Result<()>) -> bool {
    let mut b = windows::core::BOOL(0);
    f(&mut b).is_ok() && b.as_bool()
}

pub const TEST_ENV: &str = "S_BROWSER_TEST_DATA_DIR";
pub const TEST_PORT_ENV: &str = "S_BROWSER_TEST_DEBUG_PORT";
const PREFIX: &str = "s-test-";

/// Test isolation (same rule as S, `datadir.rs`): honoured only for an existing-or-creatable `s-test-*` directory that
/// sits directly in the temp directory. Anything else is ignored and the browser uses its normal folder.
pub fn test_dir() -> Option<PathBuf> {
    let raw = std::env::var_os(TEST_ENV)?;
    let p = PathBuf::from(raw);
    let name = p.file_name()?.to_str()?;
    if !p.is_absolute()
        || !name.starts_with(PREFIX)
        || name.len() <= PREFIX.len()
        || name.contains("..")
    {
        return None;
    }
    std::fs::create_dir_all(&p).ok()?;
    let parent = std::fs::canonicalize(p.parent()?).ok()?;
    let tmp = std::fs::canonicalize(std::env::temp_dir()).ok()?;
    (parent == tmp).then_some(p)
}

/// `%LOCALAPPDATA%\S\Browser` (or the test folder). Separate from S's own data and from S's WebView2 profile.
pub fn data_dir(test: Option<&Path>) -> PathBuf {
    if let Some(t) = test {
        return t.join("browser");
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("S").join("Browser")
}

/// Test mode only: Memory Saver clock factor (`S_BROWSER_TEST_CLOCK`, 1–3600), so QA can watch automatic sleep and
/// discard without waiting minutes. Never read outside test mode.
pub fn test_clock() -> i64 {
    std::env::var("S_BROWSER_TEST_CLOCK")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .map_or(1, |v| v.clamp(1, 3600))
}

/// The DevTools port exists only in test mode, only on 127.0.0.1, only when the test asks for it.
pub fn test_port(test: bool) -> Option<u16> {
    if !test {
        return None;
    }
    std::env::var(TEST_PORT_ENV)
        .ok()?
        .parse::<u16>()
        .ok()
        .filter(|p| *p >= 1024)
}

/// The user's Downloads folder.
pub fn downloads_dir() -> PathBuf {
    use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) {
            let s = p.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
            if !s.is_empty() {
                return PathBuf::from(s);
            }
        }
    }
    std::env::var_os("USERPROFILE")
        .map(|h| PathBuf::from(h).join("Downloads"))
        .unwrap_or_else(std::env::temp_dir)
}

pub fn b64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(super::b64(b""), "");
        assert_eq!(super::b64(b"f"), "Zg==");
        assert_eq!(super::b64(b"fo"), "Zm8=");
        assert_eq!(super::b64(b"foobar"), "Zm9vYmFy");
    }
}
