//! Metadata-only filesystem access. A directory is listed through one handle opened with `FILE_LIST_DIRECTORY`
//! (`GetFileInformationByHandleEx(FileIdBothDirectoryInfo)`): every entry arrives with its logical size, its
//! allocation size on disk, attributes, last-write time and NTFS file id — no file is opened, no content is read and
//! cloud placeholders are never hydrated. Reparse points are reported, never followed (the handle itself is opened
//! with `FILE_FLAG_OPEN_REPARSE_POINT`).
use std::path::Path;

pub const ATTR_DIRECTORY: u32 = 0x10;
pub const ATTR_REPARSE: u32 = 0x400;
pub const ATTR_SPARSE: u32 = 0x200;
pub const ATTR_COMPRESSED: u32 = 0x800;
pub const ATTR_OFFLINE: u32 = 0x1000;
pub const ATTR_RECALL_ON_OPEN: u32 = 0x4_0000;
pub const ATTR_RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

/// One directory entry (metadata only).
#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub attrs: u32,
    pub logical: u64,
    /// bytes allocated on disk as reported by the filesystem; `None` when the platform cannot say
    pub alloc: Option<u64>,
    /// last write, Unix ms
    pub mtime: i64,
    /// NTFS file reference (0 = unknown)
    pub file_id: u64,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.attrs & ATTR_DIRECTORY != 0
    }
    pub fn is_reparse(&self) -> bool {
        self.attrs & ATTR_REPARSE != 0
    }
    /// OneDrive / cloud-files placeholder (content may live only in the cloud)
    pub fn is_cloud(&self) -> bool {
        self.attrs & (ATTR_OFFLINE | ATTR_RECALL_ON_OPEN | ATTR_RECALL_ON_DATA_ACCESS) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListError {
    /// access denied (S never elevates)
    Denied,
    /// the directory disappeared or changed type after it was seen
    Gone,
    Other,
}

/// Identity of a file system object: volume serial + file index, link count, attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    pub volume: u32,
    pub index: u64,
    pub links: u32,
    pub attrs: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveKind {
    Fixed,
    Removable,
    Network,
    Optical,
    Ram,
    Unknown,
}

const EPOCH_DIFF_MS: i64 = 11_644_473_600_000;
fn filetime_ms(ft: i64) -> i64 {
    if ft <= 0 {
        0
    } else {
        ft / 10_000 - EPOCH_DIFF_MS
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_BOTH_DIR_INFO, FILE_LIST_DIRECTORY,
        FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        FileIdBothDirectoryInfo, FileIdBothDirectoryRestartInfo, GetDriveTypeW,
        GetFileInformationByHandle, GetFileInformationByHandleEx, GetVolumeInformationW,
        OPEN_EXISTING,
    };
    use windows::core::PCWSTR;

    struct H(HANDLE);
    impl Drop for H {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// `\\?\`-prefixed wide path (long paths work; no relative or device forms reach here).
    fn wide(p: &Path) -> Vec<u16> {
        let s = p.to_string_lossy();
        let full = if s.starts_with(r"\\?\") {
            s.into_owned()
        } else {
            format!(r"\\?\{s}")
        };
        full.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn classify(e: &windows::core::Error) -> ListError {
        match (e.code().0 as u32) & 0xFFFF {
            5 => ListError::Denied,
            2 | 3 | 267 => ListError::Gone, // not found, path not found, not a directory
            _ => ListError::Other,
        }
    }

    fn open(p: &Path, access: u32) -> Result<H, ListError> {
        let w = wide(p);
        unsafe {
            CreateFileW(
                PCWSTR(w.as_ptr()),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                None,
            )
        }
        .map(H)
        .map_err(|e| classify(&e))
    }

    pub fn list_dir(p: &Path, out: &mut Vec<Entry>) -> Result<(), ListError> {
        out.clear();
        let h = open(p, FILE_LIST_DIRECTORY.0)?;
        // 64 KiB, 8-byte aligned
        let mut buf = vec![0u64; 8192];
        let mut first = true;
        loop {
            let class = if first {
                FileIdBothDirectoryRestartInfo
            } else {
                FileIdBothDirectoryInfo
            };
            first = false;
            let r = unsafe {
                GetFileInformationByHandleEx(
                    h.0,
                    class,
                    buf.as_mut_ptr().cast(),
                    (buf.len() * 8) as u32,
                )
            };
            if let Err(e) = r {
                // ERROR_NO_MORE_FILES ends the listing
                if (e.code().0 as u32) & 0xFFFF == 18 {
                    return Ok(());
                }
                return Err(classify(&e));
            }
            let base = buf.as_ptr() as *const u8;
            let mut off = 0usize;
            loop {
                // SAFETY: the kernel filled `buf` with a chain of FILE_ID_BOTH_DIR_INFO records; offsets stay
                // inside the buffer (NextEntryOffset is relative to the current record and 0 ends the chain).
                let rec = unsafe { &*(base.add(off) as *const FILE_ID_BOTH_DIR_INFO) };
                let n = (rec.FileNameLength / 2) as usize;
                let name_ptr = unsafe {
                    base.add(off + std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName))
                } as *const u16;
                if off + std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName) + n * 2
                    > buf.len() * 8
                {
                    return Err(ListError::Other);
                }
                let name =
                    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(name_ptr, n) });
                if name != "." && name != ".." {
                    out.push(Entry {
                        name,
                        attrs: rec.FileAttributes,
                        logical: rec.EndOfFile.max(0) as u64,
                        alloc: Some(rec.AllocationSize.max(0) as u64),
                        mtime: filetime_ms(rec.LastWriteTime),
                        file_id: rec.FileId as u64,
                    });
                }
                if rec.NextEntryOffset == 0 {
                    break;
                }
                off += rec.NextEntryOffset as usize;
                if off >= buf.len() * 8 {
                    return Err(ListError::Other);
                }
            }
        }
    }

    pub fn identity(p: &Path) -> Result<Identity, ListError> {
        let h = open(p, FILE_READ_ATTRIBUTES.0)?;
        let mut i = BY_HANDLE_FILE_INFORMATION::default();
        unsafe { GetFileInformationByHandle(h.0, &mut i) }.map_err(|e| classify(&e))?;
        Ok(Identity {
            volume: i.dwVolumeSerialNumber,
            index: ((i.nFileIndexHigh as u64) << 32) | i.nFileIndexLow as u64,
            links: i.nNumberOfLinks,
            attrs: i.dwFileAttributes,
        })
    }

    /// `X:\` → drive kind (network, optical and RAM drives are never scanned).
    pub fn drive_kind(root: &str) -> DriveKind {
        let w: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        match unsafe { GetDriveTypeW(PCWSTR(w.as_ptr())) } {
            2 => DriveKind::Removable,
            3 => DriveKind::Fixed,
            4 => DriveKind::Network,
            5 => DriveKind::Optical,
            6 => DriveKind::Ram,
            _ => DriveKind::Unknown,
        }
    }

    /// File system name of a drive root (`NTFS`, `ReFS`, `exFAT`, …).
    pub fn fs_name(root: &str) -> Option<String> {
        let w: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        let mut fs = [0u16; 32];
        unsafe { GetVolumeInformationW(PCWSTR(w.as_ptr()), None, None, None, None, Some(&mut fs)) }
            .ok()?;
        let n = fs.iter().position(|&c| c == 0).unwrap_or(fs.len());
        Some(String::from_utf16_lossy(&fs[..n]))
    }
}

#[cfg(not(windows))]
mod win {
    use super::*;
    pub fn list_dir(p: &Path, out: &mut Vec<Entry>) -> Result<(), ListError> {
        out.clear();
        let rd = std::fs::read_dir(p).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => ListError::Denied,
            std::io::ErrorKind::NotFound => ListError::Gone,
            _ => ListError::Other,
        })?;
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            let mut attrs = 0;
            if m.is_dir() {
                attrs |= ATTR_DIRECTORY;
            }
            if m.file_type().is_symlink() {
                attrs |= ATTR_REPARSE;
            }
            out.push(Entry {
                name: e.file_name().to_string_lossy().into_owned(),
                attrs,
                logical: if m.is_dir() { 0 } else { m.len() },
                alloc: None,
                mtime: m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0),
                file_id: 0,
            });
        }
        Ok(())
    }
    pub fn identity(p: &Path) -> Result<Identity, ListError> {
        let m = std::fs::symlink_metadata(p).map_err(|_| ListError::Gone)?;
        Ok(Identity {
            volume: 0,
            index: 0,
            links: 1,
            attrs: if m.is_dir() { ATTR_DIRECTORY } else { 0 },
        })
    }
    pub fn drive_kind(_root: &str) -> DriveKind {
        DriveKind::Unknown
    }
    pub fn fs_name(_root: &str) -> Option<String> {
        None
    }
}

pub use win::{drive_kind, fs_name, identity, list_dir};

/// `C:\…` → `C:\`
pub fn drive_root(p: &Path) -> Option<String> {
    let s = p.to_string_lossy();
    let b = s.as_bytes();
    (b.len() >= 2 && b[1] == b':' && b[0].is_ascii_alphabetic())
        .then(|| format!("{}:\\", (b[0] as char).to_ascii_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filetime_conversion() {
        assert_eq!(filetime_ms(0), 0);
        // 2020-01-01T00:00:00Z
        assert_eq!(filetime_ms(132_223_104_000_000_000), 1_577_836_800_000);
    }

    #[test]
    fn drive_root_of_paths() {
        assert_eq!(
            drive_root(Path::new(r"c:\Proje\S")).as_deref(),
            Some(r"C:\")
        );
        assert_eq!(drive_root(Path::new(r"\\server\share")), None);
    }

    #[cfg(windows)]
    #[test]
    fn lists_metadata_without_opening_files() {
        let d = std::env::temp_dir().join(format!("s-fsx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("a.bin"), vec![7u8; 10_000]).unwrap();
        let mut out = Vec::new();
        list_dir(&d, &mut out).unwrap();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "a.bin");
        assert_eq!(out[0].logical, 10_000);
        assert!(
            out[0].alloc.unwrap() >= 10_000,
            "allocation is cluster-rounded"
        );
        assert!(out[0].file_id != 0 && out[0].mtime > 0);
        assert!(out[1].is_dir() && !out[1].is_reparse());
        assert_eq!(list_dir(&d.join("missing"), &mut out), Err(ListError::Gone));
        let id = identity(&d.join("a.bin")).unwrap();
        assert_eq!(id.links, 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
