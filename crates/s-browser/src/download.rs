//! Download rules: a safe file name, a path that stays inside the chosen folder and never overwrites, and the risk
//! class shown before a file can be opened. Nothing is ever opened or run automatically. Windows' own protections
//! (Mark of the Web set by the engine, SmartScreen) stay as they are; S Browser adds no malware scan and claims none.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    Normal,
    /// runs code when opened (programs, installers, scripts, shortcuts, disk images)
    Executable,
    /// an Office document that can carry macros
    Macro,
    /// an archive: its contents are not inspected
    Archive,
}

const EXEC: [&str; 40] = [
    "exe",
    "msi",
    "msix",
    "msixbundle",
    "appx",
    "appxbundle",
    "appinstaller",
    "com",
    "scr",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "psd1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "hta",
    "lnk",
    "url",
    "reg",
    "cpl",
    "dll",
    "jar",
    "msp",
    "mst",
    "pif",
    "scf",
    "iso",
    "img",
    "vhd",
    "vhdx",
    "inf",
    "chm",
    "application",
    "gadget",
    "settingcontent-ms",
];
const MACRO: [&str; 8] = [
    "docm", "dotm", "xlsm", "xltm", "xlam", "pptm", "potm", "ppam",
];
const ARCHIVE: [&str; 8] = ["zip", "7z", "rar", "tar", "gz", "tgz", "cab", "xz"];

pub fn risk(name: &str) -> Risk {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if EXEC.contains(&ext.as_str()) {
        Risk::Executable
    } else if MACRO.contains(&ext.as_str()) {
        Risk::Macro
    } else if ARCHIVE.contains(&ext.as_str()) {
        Risk::Archive
    } else {
        Risk::Normal
    }
}

const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// A file name a web server suggested → a plain Windows file name (no folders, no device names, no trailing dots).
pub fn sanitize_name(raw: &str) -> String {
    // only the last path component counts
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let mut s: String = last
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect();
    // bidi overrides can disguise an extension (`photo\u{202e}gpj.exe`)
    s.retain(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}'));
    let s = s.trim().trim_end_matches(['.', ' ']).to_string();
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let mut s = if s.is_empty() || s == "." || s == ".." || RESERVED.contains(&stem.trim()) {
        format!("download{}", if s.is_empty() { "" } else { "_" }) + &s.replace('.', "_")
    } else {
        s
    };
    if s.chars().count() > 180 {
        let ext = s
            .rsplit_once('.')
            .map(|(_, e)| e.chars().take(16).collect::<String>())
            .unwrap_or_default();
        let stem: String = s.chars().take(160).collect();
        s = if ext.is_empty() {
            stem
        } else {
            format!("{stem}.{ext}")
        };
    }
    if s.trim().is_empty() {
        "download".into()
    } else {
        s
    }
}

/// `dir\name`, or `dir\name (1).ext` … when it exists; `None` after 999 attempts.
pub fn unique_path(dir: &Path, name: &str, exists: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let name = sanitize_name(name);
    let first = dir.join(&name);
    if !exists(&first) {
        return Some(first);
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.clone(), String::new()),
    };
    (1..1000)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !exists(p))
}

/// True when `p` is a direct child of `dir` (the engine's proposed path must not escape the download folder).
pub fn inside(dir: &Path, p: &Path) -> bool {
    let norm = |x: &Path| x.to_string_lossy().replace('/', "\\").to_lowercase();
    p.parent().is_some_and(|parent| {
        norm(parent).trim_end_matches('\\') == norm(dir).trim_end_matches('\\')
    }) && !p
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DlState {
    InProgress,
    Paused,
    Completed,
    Cancelled,
    Interrupted,
    Failed,
}
