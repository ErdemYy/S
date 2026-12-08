//! Safe file actions inside the user's authorised roots only (registered project folders — the shell supplies them;
//! Knowledge sources were granted for reading, so they are not roots for file changes). The frontend, the Assistant and workflows never send a path: S lists a folder
//! or searches by name and hands out opaque item ids (`it` + 16 hex), kept in memory for this session only.
//! Every action re-resolves the item through `ScopedPath` (junctions / symlinks leaving the roots are refused,
//! reparse points are never entered), re-checks its identity (kind, size, times) and never overwrites: a name clash
//! is refused, never resolved by replacing. Nothing is deleted. Executables and scripts are never "opened".
use crate::error::CtlError;
use s_security::scope::{ScopedPath, canonical, is_reparse_point, is_within};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

pub const MAX_ITEMS: usize = 5000;
pub const MAX_LIST: usize = 500;
pub const MAX_FOUND: usize = 100;
const MAX_VISIT: usize = 20_000;
const MAX_DEPTH: usize = 8;

/// File types that would run code when "opened": S only reveals them in Explorer.
const NEVER_OPEN: [&str; 26] = [
    "exe",
    "com",
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "msi",
    "msp",
    "scr",
    "pif",
    "lnk",
    "url",
    "reg",
    "hta",
    "cpl",
    "jar",
    "appref-ms",
    "application",
    "gadget",
    "inf",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlRoot")]
pub struct RootRef {
    /// `p:<projectId>` or `k:<sourceId>` — the shell's own record ids
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "CtlItem")]
pub struct Item {
    pub id: String,
    pub name: String,
    pub dir: bool,
    pub size: Option<f64>,
    pub modified: Option<f64>,
    /// the authorised root it belongs to (label only)
    pub root: String,
    /// path below the root, `/`-separated, for display (never accepted back)
    pub rel: String,
    /// opening would run code: reveal only
    pub open_blocked: bool,
}

#[derive(Clone)]
struct Entry {
    path: PathBuf,
    root: PathBuf,
    root_label: String,
    fp: String,
}

#[derive(Default)]
pub struct Items {
    map: Mutex<HashMap<String, Entry>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn ms(t: std::io::Result<std::time::SystemTime>) -> Option<f64> {
    t.ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as f64)
}

/// Identity of a file or folder right now.
fn fingerprint(p: &Path) -> Result<String, CtlError> {
    let m = std::fs::symlink_metadata(p).map_err(|_| CtlError::Stale)?;
    if is_reparse_point(&m) {
        return Err(CtlError::Unsupported("ctl.r.reparse".into()));
    }
    // a folder's modification time changes whenever its contents change: a folder is identified by its creation
    // time; a file by size, creation and modification time
    Ok(if m.is_dir() {
        format!("d|{:?}", ms(m.created()))
    } else {
        format!("f|{}|{:?}|{:?}", m.len(), ms(m.created()), ms(m.modified()))
    })
}

fn ext_blocked(p: &Path) -> bool {
    p.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| NEVER_OPEN.contains(&e.as_str()))
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

impl Items {
    fn issue(&self, path: PathBuf, root: &Path, root_label: &str) -> Result<Item, CtlError> {
        let fp = fingerprint(&path)?;
        let m = std::fs::metadata(&path).map_err(|_| CtlError::Stale)?;
        let mut g = lock(&self.map);
        if g.len() >= MAX_ITEMS {
            g.clear(); // ids are session-only; a long session simply re-lists
        }
        let id = g
            .iter()
            .find(|(_, e)| e.path == path)
            .map(|(k, _)| k.clone())
            .unwrap_or_else(|| format!("it{}", s_security::confirm::random_hex(8)));
        let item = Item {
            id: id.clone(),
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            dir: m.is_dir(),
            size: (!m.is_dir()).then_some(m.len() as f64),
            modified: ms(m.modified()),
            root: root_label.to_string(),
            rel: rel(root, &path),
            open_blocked: !m.is_dir() && ext_blocked(&path),
        };
        g.insert(
            id,
            Entry {
                path,
                root: root.to_path_buf(),
                root_label: root_label.into(),
                fp,
            },
        );
        Ok(item)
    }

    /// Resolve an id again: still inside its root, not a reparse point, same identity as when it was listed.
    fn resolve(&self, id: &str) -> Result<Entry, CtlError> {
        if !(id.len() == 18
            && id.starts_with("it")
            && id[2..].bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(CtlError::Invalid("item".into()));
        }
        let e = lock(&self.map).get(id).cloned().ok_or(CtlError::NotFound)?;
        let sp =
            ScopedPath::new(&e.path, std::slice::from_ref(&e.root)).map_err(|_| CtlError::Stale)?;
        if sp.as_path() != e.path {
            return Err(CtlError::Stale);
        }
        if fingerprint(&e.path)? != e.fp {
            return Err(CtlError::Stale);
        }
        Ok(e)
    }

    pub fn fingerprint(&self, id: &str) -> Result<String, CtlError> {
        let e = self.resolve(id)?;
        Ok(format!("{}|{}", e.path.display(), e.fp))
    }

    pub fn label(&self, id: &str) -> Option<String> {
        let e = lock(&self.map).get(id).cloned()?;
        let r = rel(&e.root, &e.path);
        Some(if r.is_empty() {
            e.root_label
        } else {
            format!("{} / {}", e.root_label, r)
        })
    }

    pub fn path(&self, id: &str) -> Result<PathBuf, CtlError> {
        self.resolve(id).map(|e| e.path)
    }

    /// The root folder itself as an item.
    pub fn root(&self, label: &str, path: &Path) -> Result<Item, CtlError> {
        let c = canonical(path).map_err(|_| CtlError::NotFound)?;
        self.issue(c.clone(), &c, label)
    }

    /// Direct children of a folder item (bounded; reparse points skipped).
    pub fn list(&self, folder: &str) -> Result<Vec<Item>, CtlError> {
        let e = self.resolve(folder)?;
        if !e.path.is_dir() {
            return Err(CtlError::Invalid("item".into()));
        }
        let mut out = Vec::new();
        let rd =
            std::fs::read_dir(&e.path).map_err(|_| CtlError::Failed("ctl.r.readFailed".into()))?;
        for d in rd.flatten().take(MAX_LIST * 2) {
            let Ok(m) = d.metadata() else { continue };
            if is_reparse_point(&m) {
                continue;
            }
            if let Ok(i) = self.issue(d.path(), &e.root, &e.root_label) {
                out.push(i);
            }
            if out.len() >= MAX_LIST {
                break;
            }
        }
        out.sort_by(|a, b| {
            b.dir
                .cmp(&a.dir)
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    /// Name search below the given roots (case-insensitive substring; optional extension), bounded in depth, visits
    /// and results; reparse points are never entered. Contents are never read.
    pub fn search(
        &self,
        roots: &[(String, PathBuf)],
        query: &str,
        ext: Option<&str>,
    ) -> Result<Vec<Item>, CtlError> {
        let q = query.trim().to_lowercase();
        if q.chars().count() > 80 || q.chars().any(|c| c.is_control()) {
            return Err(CtlError::Invalid("query".into()));
        }
        let ext = ext.map(|e| e.trim_start_matches('.').to_ascii_lowercase());
        if ext.as_ref().is_some_and(|e| {
            e.is_empty() || e.len() > 10 || !e.bytes().all(|b| b.is_ascii_alphanumeric())
        }) {
            return Err(CtlError::Invalid("ext".into()));
        }
        if q.is_empty() && ext.is_none() {
            return Err(CtlError::Invalid("query".into()));
        }
        let mut out = Vec::new();
        let mut visited = 0usize;
        for (label, root) in roots {
            let Ok(root) = canonical(root) else { continue };
            let mut stack = vec![(root.clone(), 0usize)];
            while let Some((dir, depth)) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for d in rd.flatten() {
                    visited += 1;
                    if visited > MAX_VISIT || out.len() >= MAX_FOUND {
                        return Ok(out);
                    }
                    let Ok(m) = d.metadata() else { continue };
                    if is_reparse_point(&m) {
                        continue;
                    }
                    let p = d.path();
                    let name = d.file_name().to_string_lossy().to_lowercase();
                    if m.is_dir()
                        && depth < MAX_DEPTH
                        && !name.starts_with('.')
                        && name != "node_modules"
                        && name != "target"
                    {
                        stack.push((p.clone(), depth + 1));
                    }
                    let ext_ok = ext.as_ref().is_none_or(|e| {
                        !m.is_dir()
                            && p.extension()
                                .is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(e))
                    });
                    if ext_ok
                        && (q.is_empty() || name.contains(&q))
                        && let Ok(i) = self.issue(p, &root, label)
                    {
                        out.push(i);
                    }
                }
            }
        }
        Ok(out)
    }

    pub fn open_blocked(&self, id: &str) -> Result<bool, CtlError> {
        let e = self.resolve(id)?;
        Ok(e.path.is_file() && ext_blocked(&e.path))
    }

    /// Copy or move `item` into the folder `dest` under its own name; refused when that name exists. Returns the
    /// final name. A move across volumes is a copy that only removes the source after the copy verified.
    pub fn copy(&self, item: &str, dest: &str, mov: bool) -> Result<String, CtlError> {
        let src = self.resolve(item)?;
        let dst = self.resolve(dest)?;
        if !dst.path.is_dir() {
            return Err(CtlError::Invalid("dest".into()));
        }
        if src.path.is_dir() && is_within(&dst.path, &src.path) {
            return Err(CtlError::Invalid("dest".into())); // into itself
        }
        let name = src
            .path
            .file_name()
            .ok_or(CtlError::Invalid("item".into()))?
            .to_owned();
        let target = dst.path.join(&name);
        if std::fs::symlink_metadata(&target).is_ok() {
            return Err(CtlError::Failed("ctl.r.exists".into()));
        }
        if mov {
            match std::fs::rename(&src.path, &target) {
                Ok(()) => {}
                Err(_) if src.path.is_file() => {
                    copy_file_no_overwrite(&src.path, &target)?;
                    let same = std::fs::metadata(&target).map(|m| m.len()).ok()
                        == std::fs::metadata(&src.path).map(|m| m.len()).ok();
                    if !same {
                        let _ = std::fs::remove_file(&target); // our own partial copy only
                        return Err(CtlError::Failed("ctl.r.copyFailed".into()));
                    }
                    // the verified copy exists: removing the original completes the move the user approved
                    std::fs::remove_file(&src.path)
                        .map_err(|_| CtlError::Failed("ctl.r.partialMove".into()))?;
                }
                Err(_) => return Err(CtlError::Failed("ctl.r.moveFailed".into())),
            }
            lock(&self.map).remove(item);
        } else if src.path.is_dir() {
            copy_dir(&src.path, &target)?;
        } else {
            copy_file_no_overwrite(&src.path, &target)?;
        }
        Ok(name.to_string_lossy().into_owned())
    }

    pub fn rename(&self, item: &str, name: &str) -> Result<(), CtlError> {
        let e = self.resolve(item)?;
        if e.path == e.root {
            return Err(CtlError::Invalid("item".into())); // a root is a record, not a file to rename here
        }
        let parent = e.path.parent().ok_or(CtlError::Invalid("item".into()))?;
        let target = parent.join(name);
        if std::fs::symlink_metadata(&target).is_ok() {
            return Err(CtlError::Failed("ctl.r.exists".into()));
        }
        std::fs::rename(&e.path, &target)
            .map_err(|_| CtlError::Failed("ctl.r.renameFailed".into()))?;
        lock(&self.map).remove(item);
        Ok(())
    }

    pub fn new_folder(&self, parent: &str, name: &str) -> Result<(), CtlError> {
        let e = self.resolve(parent)?;
        if !e.path.is_dir() {
            return Err(CtlError::Invalid("item".into()));
        }
        let target = e.path.join(name);
        std::fs::create_dir(&target).map_err(|x| {
            if x.kind() == std::io::ErrorKind::AlreadyExists {
                CtlError::Failed("ctl.r.exists".into())
            } else {
                CtlError::Failed("ctl.r.createFailed".into())
            }
        })
    }
}

/// `create_new` makes the "never overwrite" rule atomic (no check-then-write race).
fn copy_file_no_overwrite(from: &Path, to: &Path) -> Result<(), CtlError> {
    let mut src =
        std::fs::File::open(from).map_err(|_| CtlError::Failed("ctl.r.copyFailed".into()))?;
    let mut dst = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)
        .map_err(|x| {
            if x.kind() == std::io::ErrorKind::AlreadyExists {
                CtlError::Failed("ctl.r.exists".into())
            } else {
                CtlError::Failed("ctl.r.copyFailed".into())
            }
        })?;
    if std::io::copy(&mut src, &mut dst).is_err() {
        drop(dst);
        let _ = std::fs::remove_file(to); // only the file this call created
        return Err(CtlError::Failed("ctl.r.copyFailed".into()));
    }
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), CtlError> {
    std::fs::create_dir(to).map_err(|_| CtlError::Failed("ctl.r.exists".into()))?;
    let mut n = 0usize;
    let mut stack = vec![(from.to_path_buf(), to.to_path_buf())];
    while let Some((s, d)) = stack.pop() {
        for e in std::fs::read_dir(&s)
            .map_err(|_| CtlError::Failed("ctl.r.copyFailed".into()))?
            .flatten()
        {
            n += 1;
            if n > MAX_VISIT {
                return Err(CtlError::Failed("ctl.r.tooMany".into()));
            }
            let Ok(m) = e.metadata() else { continue };
            if is_reparse_point(&m) {
                continue; // never follow a junction while copying
            }
            let t = d.join(e.file_name());
            if m.is_dir() {
                std::fs::create_dir(&t)
                    .map_err(|_| CtlError::Failed("ctl.r.partialCopy".into()))?;
                stack.push((e.path(), t));
            } else {
                copy_file_no_overwrite(&e.path(), &t)
                    .map_err(|_| CtlError::Failed("ctl.r.partialCopy".into()))?;
            }
        }
    }
    Ok(())
}
