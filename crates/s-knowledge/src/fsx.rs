//! File access for Knowledge: directory listing with metadata only (never hydrates cloud placeholders, reports
//! reparse points instead of following them) and **verified** content reads:
//!
//! - the file is opened with `FILE_FLAG_OPEN_REPARSE_POINT` (a file swapped for a link is opened as the link and
//!   refused), then its attributes are checked on the handle: reparse points, directories and cloud placeholders
//!   (`OFFLINE`, `RECALL_ON_OPEN`, `RECALL_ON_DATA_ACCESS`) are refused **before any byte is read**, so S never
//!   triggers a download;
//! - the handle's final path (`GetFinalPathNameByHandleW`) must still lie inside the granted root — a junction
//!   placed in a parent folder after discovery cannot redirect the read outside the root (TOCTOU);
//! - at most `max` bytes are read.
use std::path::{Path, PathBuf};

pub const ATTR_DIRECTORY: u32 = 0x10;
pub const ATTR_HIDDEN: u32 = 0x2;
pub const ATTR_SYSTEM: u32 = 0x4;
pub const ATTR_REPARSE: u32 = 0x400;
pub const ATTR_OFFLINE: u32 = 0x1000;
pub const ATTR_RECALL_ON_OPEN: u32 = 0x4_0000;
pub const ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
pub const CLOUD: u32 = ATTR_OFFLINE | ATTR_RECALL_ON_OPEN | ATTR_RECALL_ON_DATA_ACCESS;

#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub attrs: u32,
    pub size: u64,
    /// last write, Unix ms
    pub mtime: i64,
}

impl DirEntry {
    pub fn is_dir(&self) -> bool {
        self.attrs & ATTR_DIRECTORY != 0
    }
    pub fn is_reparse(&self) -> bool {
        self.attrs & ATTR_REPARSE != 0
    }
    pub fn is_cloud(&self) -> bool {
        self.attrs & CLOUD != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    Denied,
    Gone,
    OutOfScope,
    CloudOnly,
    TooLarge,
    Link,
    Other,
}

/// Metadata-only listing (FindFirstFile data through `read_dir`: no file is opened).
pub fn list_dir(p: &Path) -> Result<Vec<DirEntry>, ReadError> {
    let rd = std::fs::read_dir(p).map_err(|e| match e.kind() {
        std::io::ErrorKind::PermissionDenied => ReadError::Denied,
        std::io::ErrorKind::NotFound => ReadError::Gone,
        _ => ReadError::Other,
    })?;
    let mut out = Vec::new();
    for e in rd.flatten() {
        // DirEntry::metadata on Windows comes from the directory listing itself (symlink_metadata semantics)
        let Ok(m) = e.metadata() else { continue };
        #[cfg(windows)]
        let attrs = {
            use std::os::windows::fs::MetadataExt;
            m.file_attributes()
        };
        #[cfg(not(windows))]
        let attrs = {
            let mut a = 0;
            if m.is_dir() {
                a |= ATTR_DIRECTORY;
            }
            if m.file_type().is_symlink() {
                a |= ATTR_REPARSE;
            }
            a
        };
        out.push(DirEntry {
            name: e.file_name().to_string_lossy().into_owned(),
            attrs,
            size: if m.is_dir() { 0 } else { m.len() },
            mtime: m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0),
        });
    }
    Ok(out)
}

/// Read `path` (which must resolve inside canonical `root`) with every check described above.
pub fn read_verified(path: &Path, root: &Path, max: u64) -> Result<Vec<u8>, ReadError> {
    win::read_verified(path, root, max)
}

/// SHA-256 (hex) of `data` (Windows CNG; no extra crate).
pub fn sha256_hex(data: &[u8]) -> Option<String> {
    win::sha256(data).map(|h| h.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::io::Read;
    use std::os::windows::io::FromRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_FLAG_SEQUENTIAL_SCAN, FILE_GENERIC_READ, FILE_NAME_NORMALIZED, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, GETFINALPATHNAMEBYHANDLE_FLAGS,
        GetFileInformationByHandle, GetFinalPathNameByHandleW, OPEN_EXISTING, VOLUME_NAME_DOS,
    };
    use windows::core::PCWSTR;

    fn wide(p: &Path) -> Vec<u16> {
        let s = p.to_string_lossy();
        let full = if s.starts_with(r"\\?\") {
            s.into_owned()
        } else {
            format!(r"\\?\{s}")
        };
        full.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn classify(e: &windows::core::Error) -> ReadError {
        match (e.code().0 as u32) & 0xFFFF {
            5 | 32 | 33 => ReadError::Denied,
            2 | 3 => ReadError::Gone,
            _ => ReadError::Other,
        }
    }

    pub fn read_verified(path: &Path, root: &Path, max: u64) -> Result<Vec<u8>, ReadError> {
        let w = wide(path);
        let h = unsafe {
            CreateFileW(
                PCWSTR(w.as_ptr()),
                FILE_GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_SEQUENTIAL_SCAN,
                None,
            )
        }
        .map_err(|e| classify(&e))?;
        // SAFETY: `h` is a valid, owned file handle; `File` closes it on drop (also on every early return).
        let file = unsafe { std::fs::File::from_raw_handle(h.0) };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(HANDLE(h.0), &mut info) }.map_err(|e| classify(&e))?;
        let a = info.dwFileAttributes;
        if a & ATTR_REPARSE != 0 {
            return Err(ReadError::Link);
        }
        if a & ATTR_DIRECTORY != 0 {
            return Err(ReadError::Gone);
        }
        if a & CLOUD != 0 {
            return Err(ReadError::CloudOnly);
        }
        let size = ((info.nFileSizeHigh as u64) << 32) | info.nFileSizeLow as u64;
        if size > max {
            return Err(ReadError::TooLarge);
        }
        let mut buf = [0u16; 1024];
        let n = unsafe {
            GetFinalPathNameByHandleW(
                HANDLE(h.0),
                &mut buf,
                GETFINALPATHNAMEBYHANDLE_FLAGS(FILE_NAME_NORMALIZED.0 | VOLUME_NAME_DOS.0),
            )
        } as usize;
        if n == 0 || n >= buf.len() {
            return Err(ReadError::Other);
        }
        let fin = String::from_utf16_lossy(&buf[..n]);
        let fin = PathBuf::from(fin.strip_prefix(r"\\?\").unwrap_or(&fin));
        if !s_security::scope::is_within(&fin, root) {
            return Err(ReadError::OutOfScope);
        }
        let mut out = Vec::with_capacity(size.min(16 * 1024 * 1024) as usize);
        file.take(max + 1)
            .read_to_end(&mut out)
            .map_err(|_| ReadError::Other)?;
        if out.len() as u64 > max {
            return Err(ReadError::TooLarge);
        }
        Ok(out)
    }

    pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
        let mut out = [0u8; 32];
        let st = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) };
        st.is_ok().then_some(out)
    }
}

#[cfg(not(windows))]
mod win {
    use super::*;
    use std::io::Read;
    pub fn read_verified(path: &Path, root: &Path, max: u64) -> Result<Vec<u8>, ReadError> {
        let m = std::fs::symlink_metadata(path).map_err(|_| ReadError::Gone)?;
        if m.file_type().is_symlink() {
            return Err(ReadError::Link);
        }
        let c = std::fs::canonicalize(path).map_err(|_| ReadError::Gone)?;
        if !s_security::scope::is_within(&c, root) {
            return Err(ReadError::OutOfScope);
        }
        if m.len() > max {
            return Err(ReadError::TooLarge);
        }
        let mut out = Vec::new();
        std::fs::File::open(&c)
            .map_err(|_| ReadError::Denied)?
            .take(max + 1)
            .read_to_end(&mut out)
            .map_err(|_| ReadError::Other)?;
        Ok(out)
    }
    pub fn sha256(_data: &[u8]) -> Option<[u8; 32]> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("s-kfsx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        s_security::scope::canonical(&d).unwrap()
    }

    #[test]
    fn verified_reads_stay_inside_the_root() {
        let root = tmp("root");
        let outside = tmp("outside");
        std::fs::write(root.join("a.md"), "# merhaba").unwrap();
        std::fs::write(outside.join("secret.md"), "dışarıda").unwrap();
        assert_eq!(
            read_verified(&root.join("a.md"), &root, 100).unwrap(),
            "# merhaba".as_bytes()
        );
        assert_eq!(
            read_verified(&root.join("a.md"), &root, 3),
            Err(ReadError::TooLarge)
        );
        assert_eq!(
            read_verified(&outside.join("secret.md"), &root, 100),
            Err(ReadError::OutOfScope)
        );
        assert_eq!(
            read_verified(&root.join("none.md"), &root, 100),
            Err(ReadError::Gone)
        );
        assert_eq!(
            read_verified(&root, &root, 100),
            Err(ReadError::Denied),
            "a directory is not a document"
        );
        #[cfg(windows)]
        {
            // a junction inside the root that points outside: listing reports it, reads through it are refused
            let j = root.join("j");
            let ok =
                std::process::Command::new(std::env::var_os("ComSpec").unwrap_or("cmd.exe".into()))
                    .args(["/d", "/c", "mklink", "/J"])
                    .arg(&j)
                    .arg(&outside)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success());
            if ok {
                let e = list_dir(&root).unwrap();
                assert!(e.iter().find(|x| x.name == "j").unwrap().is_reparse());
                assert_eq!(
                    read_verified(&j.join("secret.md"), &root, 100),
                    Err(ReadError::OutOfScope)
                );
            }
        }
        assert_eq!(
            sha256_hex(b"abc").as_deref().map(|h| &h[..8]),
            if cfg!(windows) {
                Some("ba7816bf")
            } else {
                None
            }
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
