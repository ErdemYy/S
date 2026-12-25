//! Files: attachments, import and export. Only what the user picked in a Windows dialog is read or written.
//! - Import lists a folder with metadata only (no link or cloud placeholder is followed), shows what it found and
//!   reads the files after the user confirmed, each through a handle that must still lie inside the picked folder.
//!   Originals are never changed.
//! - Export writes into one new folder; it never overwrites a file.
//! - A copied attachment is a blob inside S's database: no path is ever built from its name.
use crate::engine::{Notes, clean_body, new_id};
use crate::md;
use crate::model::*;
use s_knowledge::fold;
use s_knowledge::fsx;
use s_persistence::notes::{AttachmentRow, FolderRow, NoteFilter, NoteSort};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

pub const IMPORT_FILES: usize = 3000;
pub const IMPORT_FILE: u64 = 1024 * 1024;
pub const IMPORT_TOTAL: u64 = 128 * 1024 * 1024;
const IMPORT_ENTRIES: usize = 40_000;
const IMPORT_DEPTH: usize = 12;
const EXPORT_NOTES: usize = 5000;

// ── attachments ──

/// The type of a file from its first bytes (pictures) or its extension; never trusted for anything but showing.
pub fn mime_of(name: &str, head: &[u8]) -> &'static str {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        return "image/png";
    }
    if head.starts_with(b"\xff\xd8\xff") {
        return "image/jpeg";
    }
    if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        return "image/gif";
    }
    if head.len() >= 12 && head.starts_with(b"RIFF") && &head[8..12] == b"WEBP" {
        return "image/webp";
    }
    match ext(name).as_str() {
        "pdf" if head.starts_with(b"%PDF") || head.is_empty() => "application/pdf",
        "txt" | "log" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}
fn ext(name: &str) -> String {
    name.rsplit_once('.')
        .map(|x| x.1.to_lowercase())
        .unwrap_or_default()
}
/// File types that run when they are opened: not kept as an attachment.
const PROGRAMS: [&str; 31] = [
    "exe", "com", "scr", "pif", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf",
    "wsh", "hta", "msi", "msp", "mst", "cpl", "dll", "sys", "lnk", "url", "reg", "jar", "appx",
    "msix", "appref-ms", "gadget", "inf", "scf",
];
pub fn is_program(name: &str) -> bool {
    PROGRAMS.contains(&ext(name.trim_end_matches(['.', ' '])).as_str())
}
fn picture(mime: &str) -> bool {
    matches!(
        mime,
        "image/png" | "image/jpeg" | "image/gif" | "image/webp"
    )
}
fn clean_name(n: &str) -> String {
    let s: String = n
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | ':' | '\u{202e}' | '\u{202d}'))
        .take(120)
        .collect();
    let s = s.trim().trim_end_matches('.').to_owned();
    if s.is_empty() { "dosya".into() } else { s }
}

impl Notes {
    pub(crate) fn attachment(&self, a: AttachmentRow) -> Attachment {
        let copy = a.kind == "copy";
        let (available, changed) = match (&a.path, copy) {
            (_, true) => (true, false),
            (Some(p), _) => match local(Path::new(p))
                .then(|| std::fs::symlink_metadata(p).ok())
                .flatten()
            {
                Some(m) if m.is_file() => (true, m.len() as i64 != a.size),
                _ => (false, false),
            },
            _ => (false, false),
        };
        Attachment {
            previewable: copy && picture(&a.mime),
            id: a.id,
            name: a.name,
            mime: a.mime,
            size: a.size as f64,
            copy,
            path: a.path,
            available,
            changed,
            created_at: a.created_at as f64,
        }
    }

    /// Keep bytes as an attachment (a picked file's copy, a masked S Vision picture).
    pub fn attach_bytes(&self, note: i64, name: &str, data: &[u8]) -> Res<Attachment> {
        let name = clean_name(name);
        self.can_attach(note, &name)?;
        if data.len() as u64 > MAX_FILE {
            return Err(NoteError::Limit("nt.err.fileSize"));
        }
        if self.db()?.n_attachment_bytes()? as u64 + data.len() as u64 > MAX_FILES_TOTAL {
            return Err(NoteError::Limit("nt.err.fileTotal"));
        }
        let row = AttachmentRow {
            id: new_id("na"),
            note_id: note,
            mime: mime_of(&name, data).into(),
            name,
            size: data.len() as i64,
            sha256: fsx::sha256_hex(data).unwrap_or_default(),
            kind: "copy".into(),
            path: None,
            created_at: s_persistence::now_ms(),
        };
        self.db()?.n_attachment_add(&row, Some(data))?;
        Ok(self.attachment(row))
    }
    fn can_attach(&self, note: i64, name: &str) -> Res<()> {
        let db = self.db()?;
        match db.n_get(note)? {
            Some((r, _)) if r.trashed_at.is_none() => {}
            _ => return Err(NoteError::NotFound),
        }
        if is_program(name) {
            return Err(NoteError::File("nt.err.fileType"));
        }
        if db.n_attachments(note)?.len() >= MAX_ATTACHMENTS {
            return Err(NoteError::Limit("nt.err.tooMany"));
        }
        Ok(())
    }
    /// A file the user picked: copied into S, or only remembered (`copy` = false; nothing is read then).
    pub fn attach_file(&self, note: i64, picked: &Path, copy: bool) -> Res<Attachment> {
        let name = file_name(picked);
        self.can_attach(note, &clean_name(&name))?;
        let p = s_security::scope::canonical(picked).map_err(|_| NoteError::File("nt.err.file"))?;
        let m = std::fs::symlink_metadata(&p).map_err(|_| NoteError::File("nt.err.file"))?;
        if !m.is_file() || s_security::scope::is_reparse_point(&m) {
            return Err(NoteError::File("nt.err.file"));
        }
        if copy {
            let root = p.parent().ok_or(NoteError::File("nt.err.file"))?;
            if m.len() > MAX_FILE {
                return Err(NoteError::Limit("nt.err.fileSize"));
            }
            let data = read(&p, root, MAX_FILE)?;
            return self.attach_bytes(note, &name, &data);
        }
        let row = AttachmentRow {
            id: new_id("na"),
            note_id: note,
            mime: mime_of(&name, &[]).into(),
            name: clean_name(&name),
            size: m.len() as i64,
            sha256: String::new(),
            kind: "reference".into(),
            path: Some(p.to_string_lossy().into_owned()),
            created_at: s_persistence::now_ms(),
        };
        self.db()?.n_attachment_add(&row, None)?;
        Ok(self.attachment(row))
    }
    /// `(mime, bytes)` of a copied picture; other types are not shown.
    pub fn picture(&self, id: &str) -> Res<(String, Vec<u8>)> {
        if !valid_id(id, "na") {
            return Err(NoteError::NotFound);
        }
        let db = self.db()?;
        let a = db.n_attachment(id)?.ok_or(NoteError::NotFound)?;
        if !picture(&a.mime) {
            return Err(NoteError::File("nt.err.preview"));
        }
        Ok((a.mime, db.n_attachment_data(id)?.ok_or(NoteError::NotFound)?))
    }
    pub fn detach(&self, id: &str) -> Res<()> {
        if self.db()?.n_attachment_remove(id)? {
            Ok(())
        } else {
            Err(NoteError::NotFound)
        }
    }
}

/// `C:\…`: a network path is never touched just to show whether a file is there.
fn local(p: &Path) -> bool {
    let s = p.to_string_lossy();
    s.len() > 3 && s.as_bytes()[1] == b':' && s.as_bytes()[0].is_ascii_alphabetic()
}
fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
fn read(p: &Path, root: &Path, max: u64) -> Res<Vec<u8>> {
    fsx::read_verified(p, root, max).map_err(|e| match e {
        fsx::ReadError::TooLarge => NoteError::Limit("nt.err.fileSize"),
        _ => NoteError::File("nt.err.file"),
    })
}

// ── import ──

struct Found {
    /// parts below the picked folder, the last one is the file
    rel: Vec<String>,
    size: u64,
    mtime: i64,
}
pub struct ImportPlan {
    root: PathBuf,
    notes: Vec<Found>,
    pictures: Vec<Found>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtImportPlan")]
pub struct ImportPreview {
    pub token: String,
    /// the picked folder or file
    pub source: String,
    pub notes: u32,
    pub pictures: u32,
    pub folders: u32,
    pub bytes: f64,
    /// files left out: too large, hidden, a link, only in the cloud, or beyond a limit
    pub skipped: u32,
    /// a note with the same title is already here
    pub duplicates: u32,
    pub sample: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtDuplicates")]
pub enum Duplicates {
    /// leave out files whose title and text are already here
    Skip,
    /// import everything
    Keep,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtImportInput")]
pub struct ImportInput {
    pub token: String,
    /// None = a new space with the folder's name
    pub space_id: Option<String>,
    pub duplicates: Duplicates,
}
#[derive(Debug, Clone, Default, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtImportDone")]
pub struct ImportDone {
    pub notes: u32,
    pub pictures: u32,
    pub skipped: u32,
    pub failed: u32,
    pub cancelled: bool,
}

/// `Notlar 0a1b…32hex` → `Notlar` (Notion adds an id to every name).
fn strip_id(stem: &str) -> &str {
    match stem.rsplit_once(' ') {
        Some((a, id))
            if id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) && !a.is_empty() =>
        {
            a
        }
        _ => stem,
    }
}
fn title_of(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |x| x.0);
    let t: String = strip_id(stem)
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TITLE)
        .collect();
    let t = t.trim().to_owned();
    if t.is_empty() { "Not".into() } else { t }
}
fn decode(b: &[u8]) -> Option<String> {
    if let Some(r) = b.strip_prefix(&[0xff, 0xfe]) {
        let u: Vec<u16> = r
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&u).ok();
    }
    String::from_utf8(b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b).to_vec()).ok()
}
/// `tags:` of a YAML front matter (`[a, b]`, `a, b` or a `- a` list). The front matter itself stays in the note.
fn front_tags(body: &str) -> Vec<String> {
    let mut lines = body.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return vec![];
    }
    let (mut out, mut on) = (Vec::new(), false);
    for l in lines.take(60) {
        if l.trim_end() == "---" {
            break;
        }
        if let Some(v) = l.strip_prefix("tags:") {
            on = v.trim().is_empty();
            out.extend(
                v.trim()
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .split(',')
                    .map(str::to_owned),
            );
        } else if let Some(v) = l.trim_start().strip_prefix("- ").filter(|_| on) {
            out.push(v.to_owned());
        } else if !l.starts_with(' ') {
            on = false;
        }
    }
    let mut seen = HashSet::new();
    out.into_iter()
        .map(|t| {
            t.trim()
                .trim_matches(['"', '\'', '#'])
                .replace('/', "-")
                .trim()
                .to_owned()
        })
        .filter(|t| {
            !t.is_empty()
                && s_knowledge::engine::clean_tags(std::slice::from_ref(t)).is_ok()
                && seen.insert(fold::fold(t))
        })
        .take(10)
        .collect()
}
fn pct(s: &str) -> String {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| b.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(x) => {
                v.push(x);
                i += 3;
            }
            None => {
                v.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(v).unwrap_or_else(|_| s.to_owned())
}
/// `target` seen from the file `from` (both inside the picked folder), as a lower-case `a/b.md`.
fn rel_key(from: &[String], target: &str) -> Option<String> {
    let t = pct(target.split(['#', '?']).next()?);
    if t.is_empty() || t.contains(':') || t.starts_with(['/', '\\']) {
        return None;
    }
    let mut p: Vec<String> = from[..from.len() - 1].to_vec();
    for s in t.split(['/', '\\']) {
        match s {
            "" | "." => {}
            ".." => {
                p.pop()?;
            }
            s => p.push(s.to_owned()),
        }
    }
    Some(p.join("/").to_lowercase())
}

impl Notes {
    /// Look at a picked folder (or one file): names, sizes and dates only.
    pub fn plan_import(&self, picked: &Path) -> Res<ImportPreview> {
        let bad = |_| NoteError::File("nt.err.folder");
        let p = s_security::scope::canonical(picked).map_err(bad)?;
        let one = p.is_file();
        let root = if one {
            p.parent().map(Path::to_path_buf).unwrap_or_default()
        } else {
            p.clone()
        };
        let root = s_security::scope::ScopedPath::root(&root)
            .map_err(bad)?
            .into_path();
        if !one && self.kn.forbidden(&root) {
            return Err(NoteError::File("nt.err.folder"));
        }
        let mut plan = ImportPlan {
            root: root.clone(),
            notes: vec![],
            pictures: vec![],
        };
        let (mut bytes, mut skipped, mut seen) = (0u64, 0u32, 0usize);
        let mut dirs: HashSet<Vec<String>> = HashSet::new();
        let only = one.then(|| file_name(&p));
        let mut todo: Vec<Vec<String>> = vec![vec![]];
        while let Some(dir) = todo.pop() {
            let mut path = root.clone();
            path.extend(&dir);
            let mut entries = fsx::list_dir(&path).unwrap_or_default();
            entries.sort_by(|a, b| a.name.cmp(&b.name));
            for e in entries {
                if only.as_ref().is_some_and(|n| *n != e.name) {
                    continue;
                }
                seen += 1;
                if seen > IMPORT_ENTRIES {
                    skipped += 1;
                    continue;
                }
                let hidden = e.name.starts_with('.')
                    || e.attrs & (fsx::ATTR_HIDDEN | fsx::ATTR_SYSTEM) != 0;
                if e.is_reparse() || hidden {
                    skipped += !e.is_dir() as u32;
                    continue;
                }
                let mut rel = dir.clone();
                rel.push(e.name.clone());
                if e.is_dir() {
                    if rel.len() <= IMPORT_DEPTH {
                        todo.push(rel);
                    }
                    continue;
                }
                let x = ext(&e.name);
                let note = matches!(x.as_str(), "md" | "markdown" | "txt");
                let pic = matches!(x.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp");
                if !note && !pic {
                    continue;
                }
                let max = if note { IMPORT_FILE } else { MAX_FILE };
                if e.is_cloud()
                    || e.size > max
                    || bytes + e.size > IMPORT_TOTAL
                    || plan.notes.len() + plan.pictures.len() >= IMPORT_FILES
                {
                    skipped += 1;
                    continue;
                }
                bytes += e.size;
                let f = Found {
                    rel,
                    size: e.size,
                    mtime: e.mtime,
                };
                if note {
                    dirs.insert(dir.clone());
                    plan.notes.push(f);
                } else {
                    plan.pictures.push(f);
                }
            }
        }
        if plan.notes.is_empty() {
            return Err(NoteError::File("nt.err.nothing"));
        }
        let here: HashSet<String> = self
            .db()?
            .n_titles()?
            .into_iter()
            .map(|t| fold::fold(&t.1))
            .collect();
        let name = |f: &Found| title_of(f.rel.last().map_or("", String::as_str));
        Ok(ImportPreview {
            source: file_name(if one { &p } else { &root }),
            notes: plan.notes.len() as u32,
            pictures: plan.pictures.len() as u32,
            folders: dirs.iter().filter(|d| !d.is_empty()).count() as u32,
            bytes: bytes as f64,
            skipped,
            duplicates: plan
                .notes
                .iter()
                .filter(|f| here.contains(&fold::fold(&name(f))))
                .count() as u32,
            sample: plan
                .notes
                .iter()
                .take(12)
                .map(|f| f.rel.join(" / "))
                .collect(),
            token: self.imports.issue(plan),
        })
    }

    /// Read the files of a confirmed plan. Everything that can be read becomes a note; nothing of the original
    /// folder changes.
    pub fn run_import(
        &self,
        i: &ImportInput,
        progress: &mut dyn FnMut(u32, u32),
    ) -> Res<ImportDone> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(NoteError::Busy);
        }
        self.cancel.store(false, Ordering::SeqCst);
        let r = self.import(i, progress);
        self.running.store(false, Ordering::SeqCst);
        r
    }
    pub fn stop(&self) -> bool {
        self.cancel.store(true, Ordering::SeqCst);
        self.running.load(Ordering::SeqCst)
    }

    fn import(&self, i: &ImportInput, progress: &mut dyn FnMut(u32, u32)) -> Res<ImportDone> {
        let plan = self.imports.take(&i.token).map_err(|_| NoteError::Confirm)?;
        let db = self.db()?;
        let mut done = ImportDone::default();
        let space = match &i.space_id {
            Some(s) if db.n_spaces()?.iter().any(|x| x.id == *s) => s.clone(),
            Some(_) => return Err(NoteError::Invalid("nt.err.place")),
            None => {
                let n: String = file_name(&plan.root)
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(MAX_NAME)
                    .collect();
                self.save_space(&SpaceInput {
                    id: None,
                    name: n,
                    color: "neutral".into(),
                    icon: "book".into(),
                })?
            }
        };
        // every imported file's title by its place, so that relative links can become note links
        let titles: HashMap<String, String> = plan
            .notes
            .iter()
            .map(|f| {
                (
                    f.rel.join("/").to_lowercase(),
                    title_of(f.rel.last().map_or("", String::as_str)),
                )
            })
            .collect();
        let pictures: HashMap<String, &Found> = plan
            .pictures
            .iter()
            .map(|f| (f.rel.join("/").to_lowercase(), f))
            .collect();
        // Obsidian names a picture without its folder
        let by_name: HashMap<String, &Found> = plan
            .pictures
            .iter()
            .filter_map(|f| f.rel.last().map(|n| (n.to_lowercase(), f)))
            .collect();
        let mut known: HashMap<String, Vec<i64>> = HashMap::new();
        for (id, t) in db.n_titles()? {
            known.entry(fold::fold(&t)).or_default().push(id);
        }
        let mut folders: HashMap<Vec<String>, Option<String>> = HashMap::new();
        let total = plan.notes.len() as u32;
        for (n, f) in plan.notes.iter().enumerate() {
            if self.cancel.load(Ordering::SeqCst) {
                done.cancelled = true;
                break;
            }
            progress(n as u32, total);
            let Some(body) = self.file(&plan, f, IMPORT_FILE).and_then(|b| decode(&b)) else {
                done.failed += 1;
                continue;
            };
            let body = clean_body(&body);
            if body.chars().count() > MAX_BODY {
                done.failed += 1;
                continue;
            }
            let title = title_of(f.rel.last().map_or("", String::as_str));
            let mut wanted: Vec<(String, &Found)> = Vec::new();
            // the new text is compared with what is here, so the links are rewritten first
            let text = md::rewrite(&body, |image, target, text| {
                if image {
                    let key = rel_key(&f.rel, target)?;
                    let name = pct(target).to_lowercase();
                    let p = *pictures.get(&key).or_else(|| by_name.get(&name))?;
                    let k = p.rel.join("/").to_lowercase();
                    if !wanted.iter().any(|w| w.0 == k) {
                        wanted.push((k.clone(), p));
                    }
                    // replaced by the attachment's id below
                    return Some(format!("![{}](s-import:{})", md::link_text(text), hex(&k)));
                }
                if target.starts_with("[[") {
                    return None;
                }
                let t = titles.get(&rel_key(&f.rel, target)?)?;
                let (t, shown) = (md::link_text(t), md::link_text(text));
                Some(if t == shown {
                    format!("[[{t}]]")
                } else {
                    format!("[[{t}|{shown}]]")
                })
            });
            if i.duplicates == Duplicates::Skip
                && known.get(&fold::fold(&title)).is_some_and(|ids| {
                    ids.iter().any(|id| {
                        db.n_get(*id)
                            .is_ok_and(|x| x.is_some_and(|(_, b)| same_text(&b, &text)))
                    })
                })
            {
                done.skipped += 1;
                continue;
            }
            let folder = self.folder_for(&space, &f.rel[..f.rel.len() - 1], &mut folders)?;
            let new = New {
                title,
                body: text.clone(),
                space_id: Some(space.clone()),
                folder_id: folder,
                project_id: None,
                tags: front_tags(&text),
                sources: vec![],
            };
            let Ok(id) = self.create(&new) else {
                done.failed += 1;
                continue;
            };
            done.notes += 1;
            if wanted.is_empty() {
                continue;
            }
            let mut out = text;
            for (k, p) in wanted {
                let name = p.rel.last().cloned().unwrap_or_default();
                let a = self
                    .file(&plan, p, MAX_FILE)
                    .and_then(|d| self.attach_bytes(id.into(), &name, &d).ok());
                let to = match a {
                    Some(a) => {
                        done.pictures += 1;
                        format!("s-file:{}", a.id)
                    }
                    // the picture could not be kept: its own name stays readable
                    None => p.rel.join("/").replace(' ', "%20"),
                };
                out = out.replace(&format!("s-import:{}", hex(&k)), &to);
            }
            self.save(&Save {
                id,
                base: 1,
                title: new.title,
                body: out,
                keep: false,
            })?;
        }
        progress(total, total);
        Ok(done)
    }

    /// A file of the plan, if it is still the one that was listed.
    fn file(&self, plan: &ImportPlan, f: &Found, max: u64) -> Option<Vec<u8>> {
        let mut p = plan.root.clone();
        p.extend(&f.rel);
        let m = std::fs::symlink_metadata(&p).ok()?;
        if m.len() != f.size || f.mtime < 0 {
            return None;
        }
        fsx::read_verified(&p, &plan.root, max).ok()
    }

    fn folder_for(
        &self,
        space: &str,
        dir: &[String],
        made: &mut HashMap<Vec<String>, Option<String>>,
    ) -> Res<Option<String>> {
        let dir = &dir[..dir.len().min(MAX_DEPTH)];
        if dir.is_empty() {
            return Ok(None);
        }
        if let Some(x) = made.get(dir) {
            return Ok(x.clone());
        }
        let parent = self.folder_for(space, &dir[..dir.len() - 1], made)?;
        let name: String = strip_id(&dir[dir.len() - 1])
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME)
            .collect();
        let have = self
            .db()?
            .n_folders()?
            .into_iter()
            .find(|f| f.space_id == space && f.parent_id == parent && f.name == name);
        let id = match have {
            Some(f) => Some(f.id),
            // beyond the folder limit a note goes to the nearest folder that exists
            None => self
                .save_folder(&FolderInput {
                    id: None,
                    space_id: space.into(),
                    parent_id: parent.clone(),
                    name,
                })
                .ok()
                .or(parent),
        };
        made.insert(dir.to_vec(), id.clone());
        Ok(id)
    }
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}
/// The same text, whatever ids its pictures were given.
fn same_text(a: &str, b: &str) -> bool {
    let strip = |s: &str| {
        let mut out = String::new();
        let mut rest = s;
        while let Some(i) = ["(s-file:", "(s-import:"]
            .iter()
            .filter_map(|p| rest.find(p))
            .min()
        {
            out.push_str(&rest[..i]);
            rest = rest[i..].find(')').map_or("", |e| &rest[i + e..]);
        }
        out + rest
    };
    strip(a) == strip(b)
}

// ── export ──

pub struct ExportPlan {
    ids: Vec<i64>,
    format: Format,
    files: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtFormat")]
pub enum Format {
    Markdown,
    Text,
    Html,
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields, tag = "kind")]
#[serde(rename = "NtExportWhat")]
pub enum What {
    Notes { ids: Vec<u32> },
    Space { id: String },
    All {},
}
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "NtExportInput")]
pub struct ExportInput {
    pub what: What,
    pub format: Format,
    pub attachments: bool,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtExportPlan")]
pub struct ExportPreview {
    pub token: String,
    pub notes: u32,
    pub attachments: u32,
    pub bytes: f64,
}
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "NtExportDone")]
pub struct ExportDone {
    pub folder: String,
    pub notes: u32,
    pub attachments: u32,
}

/// A name Windows accepts for a file: no separators, reserved characters or reserved names.
pub fn safe_name(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_control()
                || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\u{202e}' | '\u{202d}')
            {
                '-'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    let t = t.trim().trim_matches('.').trim().to_owned();
    let stem = t.split('.').next().unwrap_or("").trim().to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    if t.is_empty() {
        "not".into()
    } else if reserved {
        format!("_{t}")
    } else {
        t
    }
}
/// A relative address from one exported file to another (`/` separators, percent-encoded).
fn rel_url(from: &[String], to: &[String]) -> String {
    let dir = &from[..from.len() - 1];
    let same = dir
        .iter()
        .zip(&to[..to.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts: Vec<String> = vec!["..".into(); dir.len() - same];
    parts.extend(to[same..].iter().map(|p| {
        p.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect()
    }));
    parts.join("/")
}

impl Notes {
    pub fn plan_export(&self, i: &ExportInput) -> Res<ExportPreview> {
        let db = self.db()?;
        let mut ids: Vec<i64> = match &i.what {
            What::Notes { ids } => ids.iter().map(|x| i64::from(*x)).collect(),
            What::Space { .. } | What::All {} => {
                let space = match &i.what {
                    What::Space { id } => Some(id.as_str()),
                    _ => None,
                };
                let f = NoteFilter {
                    space_id: space,
                    ..NoteFilter::default()
                };
                let mut v = Vec::new();
                loop {
                    let (rows, total) = db.n_list(&f, NoteSort::Created, v.len() as i64, 1000)?;
                    let n = rows.len();
                    v.extend(rows.into_iter().map(|r| r.id));
                    if n == 0 || v.len() as i64 >= total || v.len() > EXPORT_NOTES {
                        break;
                    }
                }
                v
            }
        };
        ids.sort_unstable();
        ids.dedup();
        if ids.len() > EXPORT_NOTES {
            return Err(NoteError::Limit("nt.err.tooMany"));
        }
        let (mut bytes, mut files) = (0i64, 0u32);
        for id in &ids {
            let (r, _) = db
                .n_get(*id)?
                .filter(|x| x.0.trashed_at.is_none())
                .ok_or(NoteError::NotFound)?;
            bytes += r.chars;
            if i.attachments {
                for a in db.n_attachments(*id)?.iter().filter(|a| a.kind == "copy") {
                    bytes += a.size;
                    files += 1;
                }
            }
        }
        if ids.is_empty() {
            return Err(NoteError::NotFound);
        }
        Ok(ExportPreview {
            notes: ids.len() as u32,
            attachments: files,
            bytes: bytes as f64,
            token: self.exports.issue(ExportPlan {
                ids,
                format: i.format,
                files: i.attachments,
            }),
        })
    }

    /// Write the confirmed notes into a new folder `name` inside the folder the user picked.
    pub fn run_export(&self, token: &str, picked: &Path, name: &str, lang: &str) -> Res<ExportDone> {
        let plan = self.exports.take(token).map_err(|_| NoteError::Confirm)?;
        let bad = || NoteError::File("nt.err.folder");
        let root = s_security::scope::canonical(picked).map_err(|_| bad())?;
        if !root.is_dir() {
            return Err(bad());
        }
        let base = safe_name(name);
        let dir = (1..100)
            .map(|n| {
                root.join(if n == 1 {
                    base.clone()
                } else {
                    format!("{base} ({n})")
                })
            })
            // `create_dir` fails if it exists: nothing that is there is written into
            .find(|d| std::fs::create_dir(d).is_ok())
            .ok_or_else(|| NoteError::File("nt.err.write"))?;
        let db = self.db()?;
        let spaces = db.n_spaces()?;
        let folders = db.n_folders()?;
        let x = match plan.format {
            Format::Markdown => "md",
            Format::Text => "txt",
            Format::Html => "html",
        };
        // 1. where every note goes
        let mut used: HashSet<String> = HashSet::new();
        let mut places: HashMap<i64, Vec<String>> = HashMap::new();
        for id in &plan.ids {
            let Some((r, _)) = db.n_get(*id)? else {
                continue;
            };
            let mut p: Vec<String> = Vec::new();
            if let Some(s) = r
                .space_id
                .as_ref()
                .and_then(|s| spaces.iter().find(|x| x.id == *s))
            {
                p.push(safe_name(&s.name));
                p.extend(chain(&folders, r.folder_id.as_deref()));
            }
            let stem = safe_name(&r.title);
            let mut n = 1;
            loop {
                let f = if n == 1 {
                    format!("{stem}.{x}")
                } else {
                    format!("{stem} ({n}).{x}")
                };
                let mut q = p.clone();
                q.push(f);
                if used.insert(q.join("/").to_lowercase()) {
                    places.insert(*id, q);
                    break;
                }
                n += 1;
            }
        }
        // 2. write them
        let mut done = ExportDone {
            folder: file_name(&dir),
            notes: 0,
            attachments: 0,
        };
        for id in &plan.ids {
            let (Some(at), Some((r, body))) = (places.get(id), db.n_get(*id)?) else {
                continue;
            };
            let mut pics: HashMap<String, Vec<String>> = HashMap::new();
            if plan.files {
                for a in db
                    .n_attachments(*id)?
                    .into_iter()
                    .filter(|a| a.kind == "copy")
                {
                    if let Some(d) = db.n_attachment_data(&a.id)? {
                        let p = vec![
                            "attachments".into(),
                            format!("{}-{}", &a.id[..10], safe_name(&a.name)),
                        ];
                        write(&dir, &p, &d)?;
                        done.attachments += 1;
                        pics.insert(a.id, p);
                    }
                }
            }
            let links: HashMap<String, i64> = db
                .n_links_of(*id)?
                .into_iter()
                .filter_map(|l| l.target.map(|t| (l.key, t)))
                .collect();
            let wiki = |title: &str| -> Option<String> {
                let t = title.split('|').next().unwrap_or(title).trim();
                links
                    .get(&fold::fold(t))
                    .and_then(|t| places.get(t))
                    .map(|p| rel_url(at, p))
            };
            let image = |i: &str| pics.get(i).map(|p| rel_url(at, p));
            let text = match plan.format {
                Format::Text => md::plain(&body),
                Format::Html => md::html(
                    &r.title,
                    &body,
                    lang,
                    &md::Targets {
                        wiki: &wiki,
                        image: &image,
                    },
                ),
                Format::Markdown => md::rewrite(&body, |pic, target, text| {
                    if pic {
                        let u = image(md::file_id(target)?)?;
                        return Some(format!("![{}]({u})", md::link_text(text)));
                    }
                    let u = wiki(target.strip_prefix("[[")?)?;
                    Some(format!("[{}]({u})", md::link_text(text)))
                }),
            };
            write(&dir, at, text.as_bytes())?;
            done.notes += 1;
        }
        Ok(done)
    }
}

/// Folder names from the space down to `id`.
fn chain(all: &[FolderRow], id: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = id;
    while let Some(f) = cur.and_then(|c| all.iter().find(|x| x.id == c)) {
        out.push(safe_name(&f.name));
        cur = f.parent_id.as_deref();
        if out.len() > MAX_DEPTH {
            break;
        }
    }
    out.reverse();
    out
}
/// A new file below `dir`; every part went through `safe_name`.
fn write(dir: &Path, rel: &[String], data: &[u8]) -> Res<()> {
    let bad = |_| NoteError::File("nt.err.write");
    let mut p = dir.to_path_buf();
    p.extend(rel);
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(bad)?;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&p)
        .and_then(|mut f| f.write_all(data))
        .map_err(bad)
}
