//! Untrusted-document text extraction for S Knowledge (Phase 08). Used **only** by the `s-knowledge-parse` helper
//! process that S starts per document with a memory limit, a time limit, no child processes and no file path: the
//! document bytes arrive on stdin and plain text leaves on stdout. A crash, hang or allocation spike therefore
//! ends the helper, never S.
//!
//! - Office Open XML (DOCX/PPTX/XLSX) is read with a small bounded ZIP reader (stored/deflate only, entry count,
//!   per-entry size, total size and compression-ratio limits) and a streaming XML reader that never processes a
//!   DTD, external entity or relationship target. Macros are never read (macro-enabled formats are not passed here)
//!   and no linked or embedded object is opened.
//! - PDF text comes from `pdf-extract` (lopdf). PDF JavaScript, actions, attachments and embedded files are never
//!   executed or extracted — only text-showing operators are interpreted. Encrypted PDFs that need a password are
//!   reported, not cracked.
//! - Output text is capped at `MAX_TEXT_CHARS`.
use serde::Serialize;
use std::io::Read;

pub const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_TEXT_CHARS: usize = 1_000_000;
pub const MAX_ZIP_ENTRIES: usize = 5_000;
pub const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 192 * 1024 * 1024;
/// uncompressed : compressed above this (for entries > 1 MiB) is treated as a decompression bomb
pub const MAX_RATIO: u64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Docx,
    Pptx,
    Xlsx,
}

impl Kind {
    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "pdf" => Kind::Pdf,
            "docx" => Kind::Docx,
            "pptx" => Kind::Pptx,
            "xlsx" => Kind::Xlsx,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Output {
    /// `ok` · `noText` · `passwordProtected` · `corrupt` · `unsupported` · `tooLarge`
    pub state: &'static str,
    pub text: String,
    pub title: Option<String>,
    pub pages: Option<u32>,
    pub slides: Option<u32>,
    pub sheets: Option<u32>,
    pub truncated: bool,
}

impl Output {
    fn state(s: &'static str) -> Output {
        Output {
            state: s,
            ..Default::default()
        }
    }
}

/// Bounded text accumulator.
struct Text {
    s: String,
    n: usize,
    full: bool,
}
impl Text {
    fn new() -> Text {
        Text {
            s: String::new(),
            n: 0,
            full: false,
        }
    }
    fn push_str(&mut self, x: &str) {
        for c in x.chars() {
            self.push(c);
        }
    }
    fn push(&mut self, c: char) {
        if self.n >= MAX_TEXT_CHARS {
            self.full = true;
            return;
        }
        let c = if c.is_control() && c != '\n' && c != '\t' {
            ' '
        } else {
            c
        };
        self.s.push(c);
        self.n += 1;
    }
    fn newline(&mut self) {
        if !self.s.is_empty() && !self.s.ends_with('\n') {
            self.push('\n');
        }
    }
}

pub fn parse(kind: Kind, bytes: &[u8]) -> Output {
    if bytes.len() > MAX_INPUT_BYTES {
        return Output::state("tooLarge");
    }
    match kind {
        Kind::Pdf => pdf(bytes),
        Kind::Docx | Kind::Pptx | Kind::Xlsx => {
            if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
                // an OLE compound file: encrypted OOXML packages are stored this way (EncryptionInfo stream)
                let marker: Vec<u8> = "EncryptionInfo"
                    .encode_utf16()
                    .flat_map(|u| u.to_le_bytes())
                    .collect();
                return if bytes.windows(marker.len()).any(|w| w == marker.as_slice()) {
                    Output::state("passwordProtected")
                } else {
                    Output::state("unsupported")
                };
            }
            match Zip::open(bytes) {
                Ok(z) => match kind {
                    Kind::Docx => docx(&z),
                    Kind::Pptx => pptx(&z),
                    _ => xlsx(&z),
                },
                Err(e) => Output::state(e),
            }
        }
    }
}

// ── bounded ZIP reader ──

struct Entry {
    name: String,
    method: u16,
    encrypted: bool,
    comp: u64,
    size: u64,
    offset: u64,
}

struct Zip<'a> {
    data: &'a [u8],
    entries: Vec<Entry>,
    budget: std::cell::Cell<u64>,
}

fn u16le(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32le(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl<'a> Zip<'a> {
    fn open(data: &'a [u8]) -> Result<Zip<'a>, &'static str> {
        const EOCD: u32 = 0x0605_4b50;
        let min = data.len().saturating_sub(22 + 65_535);
        let eocd = (min..=data.len().saturating_sub(22))
            .rev()
            .find(|&i| u32le(data, i) == Some(EOCD))
            .ok_or("corrupt")?;
        let count = u16le(data, eocd + 10).ok_or("corrupt")? as usize;
        let cd_size = u32le(data, eocd + 12).ok_or("corrupt")? as usize;
        let cd_off = u32le(data, eocd + 16).ok_or("corrupt")? as usize;
        if count == 0xFFFF || cd_off == 0xFFFF_FFFF {
            return Err("unsupported"); // ZIP64: not used by ordinary Office documents
        }
        if count > MAX_ZIP_ENTRIES {
            return Err("tooLarge");
        }
        if cd_off.checked_add(cd_size).is_none_or(|e| e > data.len()) {
            return Err("corrupt");
        }
        let mut entries = Vec::with_capacity(count);
        let mut p = cd_off;
        for _ in 0..count {
            if u32le(data, p) != Some(0x0201_4b50) {
                return Err("corrupt");
            }
            let flags = u16le(data, p + 8).ok_or("corrupt")?;
            let method = u16le(data, p + 10).ok_or("corrupt")?;
            let comp = u32le(data, p + 20).ok_or("corrupt")? as u64;
            let size = u32le(data, p + 24).ok_or("corrupt")? as u64;
            let nlen = u16le(data, p + 28).ok_or("corrupt")? as usize;
            let elen = u16le(data, p + 30).ok_or("corrupt")? as usize;
            let clen = u16le(data, p + 32).ok_or("corrupt")? as usize;
            let offset = u32le(data, p + 42).ok_or("corrupt")? as u64;
            let name = data.get(p + 46..p + 46 + nlen).ok_or("corrupt")?;
            entries.push(Entry {
                name: String::from_utf8_lossy(name).replace('\\', "/"),
                method,
                encrypted: flags & 1 != 0,
                comp,
                size,
                offset,
            });
            p += 46 + nlen + elen + clen;
        }
        Ok(Zip {
            data,
            entries,
            budget: std::cell::Cell::new(MAX_TOTAL_BYTES),
        })
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.name.as_str())
    }

    /// Uncompressed bytes of `name` within every limit; `Ok(None)` if the entry does not exist.
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, &'static str> {
        let Some(e) = self.entries.iter().find(|e| e.name == name) else {
            return Ok(None);
        };
        if e.encrypted {
            return Err("passwordProtected");
        }
        if e.size > MAX_ENTRY_BYTES || e.size > self.budget.get() {
            return Err("tooLarge");
        }
        if e.size > 1024 * 1024 && e.size > e.comp.saturating_mul(MAX_RATIO) {
            return Err("tooLarge");
        }
        let h = e.offset as usize;
        if u32le(self.data, h) != Some(0x0403_4b50) {
            return Err("corrupt");
        }
        let nlen = u16le(self.data, h + 26).ok_or("corrupt")? as usize;
        let elen = u16le(self.data, h + 28).ok_or("corrupt")? as usize;
        let start = h + 30 + nlen + elen;
        let raw = self
            .data
            .get(start..start.checked_add(e.comp as usize).ok_or("corrupt")?)
            .ok_or("corrupt")?;
        let out = match e.method {
            0 => raw.to_vec(),
            8 => {
                let mut v = Vec::with_capacity(e.size.min(16 * 1024 * 1024) as usize);
                flate2::read::DeflateDecoder::new(raw)
                    .take(e.size + 1)
                    .read_to_end(&mut v)
                    .map_err(|_| "corrupt")?;
                v
            }
            _ => return Err("unsupported"),
        };
        if out.len() as u64 != e.size {
            return Err("corrupt"); // declared size must match: no unbounded or lying entries
        }
        self.budget.set(self.budget.get() - e.size);
        Ok(Some(out))
    }
}

// ── Office Open XML ──

/// Stream `xml`, calling `on` for start/empty tags (local name, attribute lookup) and appending text of elements
/// whose local name is in `text_tags`. No DTD or entity expansion beyond the five XML entities and char refs.
fn walk_xml(
    xml: &[u8],
    text_tags: &[&str],
    out: &mut Text,
    mut on: impl FnMut(&str, bool, &quick_xml::events::BytesStart<'_>, &mut Text),
) -> Result<(), &'static str> {
    use quick_xml::events::Event;
    let s = std::str::from_utf8(xml).map_err(|_| "corrupt")?;
    let mut r = quick_xml::Reader::from_str(s);
    let mut depth_text = 0usize;
    loop {
        match r.read_event().map_err(|_| "corrupt")? {
            Event::Start(e) => {
                let n = e.local_name();
                let n = n.as_ref();
                if text_tags.contains(&n) {
                    depth_text += 1;
                }
                on(n, false, &e, out);
            }
            Event::Empty(e) => {
                let n = e.local_name();
                on(n.as_ref(), true, &e, out);
            }
            Event::End(e) => {
                let n = e.local_name();
                if text_tags.contains(&n.as_ref()) {
                    depth_text = depth_text.saturating_sub(1);
                }
                if n.as_ref() == "p" {
                    out.newline();
                }
            }
            Event::Text(t) if depth_text > 0 => out.push_str(&t),
            Event::CData(t) if depth_text > 0 => out.push_str(&t),
            Event::GeneralRef(r) if depth_text > 0 => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    out.push(c);
                } else {
                    match &*r {
                        "amp" => out.push('&'),
                        "lt" => out.push('<'),
                        "gt" => out.push('>'),
                        "quot" => out.push('"'),
                        "apos" => out.push('\''),
                        _ => {} // unknown entities are dropped, never resolved
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        if out.full {
            break;
        }
    }
    Ok(())
}

fn core_title(z: &Zip<'_>) -> Option<String> {
    let xml = z.read("docProps/core.xml").ok()??;
    let mut t = Text::new();
    walk_xml(&xml, &["title"], &mut t, |_, _, _, _| {}).ok()?;
    let s = t.s.trim().to_string();
    (!s.is_empty()).then(|| s.chars().take(300).collect())
}

fn finish(mut o: Output, t: Text) -> Output {
    o.truncated = t.full;
    o.state = if t.s.trim().is_empty() {
        "noText"
    } else {
        "ok"
    };
    o.text = t.s;
    o
}

fn docx(z: &Zip<'_>) -> Output {
    let xml = match z.read("word/document.xml") {
        Ok(Some(x)) => x,
        Ok(None) => return Output::state("corrupt"),
        Err(e) => return Output::state(e),
    };
    let mut t = Text::new();
    if let Err(e) = walk_xml(&xml, &["t"], &mut t, |n, empty, _, out| {
        if empty && (n == "tab") {
            out.push('\t');
        } else if empty && (n == "br" || n == "cr") {
            out.push('\n');
        }
    }) {
        return Output::state(e);
    }
    let o = Output {
        title: core_title(z),
        ..Default::default()
    };
    finish(o, t)
}

fn slide_no(name: &str) -> Option<u32> {
    name.strip_prefix("ppt/slides/slide")?
        .strip_suffix(".xml")?
        .parse()
        .ok()
}

fn pptx(z: &Zip<'_>) -> Output {
    let mut slides: Vec<(u32, String)> = z
        .names()
        .filter_map(|n| slide_no(n).map(|i| (i, n.to_string())))
        .collect();
    if slides.is_empty() {
        return Output::state("corrupt");
    }
    slides.sort();
    let mut t = Text::new();
    for (_, name) in &slides {
        let xml = match z.read(name) {
            Ok(Some(x)) => x,
            Ok(None) => continue,
            Err(e) => return Output::state(e),
        };
        if let Err(e) = walk_xml(&xml, &["t"], &mut t, |n, empty, _, out| {
            if empty && n == "br" {
                out.push('\n');
            }
        }) {
            return Output::state(e);
        }
        t.newline();
        t.push('\n');
        if t.full {
            break;
        }
    }
    let o = Output {
        title: core_title(z),
        slides: Some(slides.len() as u32),
        ..Default::default()
    };
    finish(o, t)
}

fn xlsx(z: &Zip<'_>) -> Output {
    let wb = match z.read("xl/workbook.xml") {
        Ok(Some(x)) => x,
        Ok(None) => return Output::state("corrupt"),
        Err(e) => return Output::state(e),
    };
    let mut t = Text::new();
    let mut sheets: Vec<String> = Vec::new();
    if let Err(e) = walk_xml(&wb, &[], &mut t, |n, _, e, _| {
        if n == "sheet"
            && let Ok(Some(a)) = e.try_get_attribute("name")
            && let Ok(v) = a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
        {
            sheets.push(v.chars().take(100).collect());
        }
    }) {
        return Output::state(e);
    }
    for s in &sheets {
        t.push_str(s);
        t.push('\n');
    }
    // text cells only (shared strings); numbers and formulas are not indexed
    match z.read("xl/sharedStrings.xml") {
        Ok(Some(ss)) => {
            if let Err(e) = walk_xml(&ss, &["t"], &mut t, |n, _, _, out| {
                if n == "si" {
                    out.newline();
                }
            }) {
                return Output::state(e);
            }
        }
        Ok(None) => {}
        Err(e) => return Output::state(e),
    }
    let o = Output {
        title: core_title(z),
        sheets: Some(sheets.len() as u32),
        ..Default::default()
    };
    finish(o, t)
}

// ── PDF ──

fn pdf(bytes: &[u8]) -> Output {
    if !bytes.starts_with(b"%PDF-") {
        return Output::state("corrupt");
    }
    let mut doc = match pdf_extract::Document::load_mem(bytes) {
        Ok(d) => d,
        Err(e) => {
            let m = e.to_string().to_ascii_lowercase();
            return Output::state(
                if m.contains("encrypt") || m.contains("password") || m.contains("decrypt") {
                    "passwordProtected"
                } else {
                    "corrupt"
                },
            );
        }
    };
    if doc.is_encrypted() && doc.decrypt("").is_err() {
        // an owner-password-only PDF opens with the empty user password; anything else needs the user's password
        return Output::state("passwordProtected");
    }
    let pages = doc.get_pages().len() as u32;
    let mut s = String::new();
    let res = {
        let mut out = pdf_extract::PlainTextOutput::new(&mut s);
        pdf_extract::output_doc(&doc, &mut out)
    };
    if res.is_err() && s.trim().is_empty() {
        return Output::state("corrupt");
    }
    let mut t = Text::new();
    t.push_str(&s);
    let title = doc
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|i| i.as_reference().ok())
        .and_then(|r| doc.get_dictionary(r).ok())
        .and_then(|d| d.get(b"Title").ok())
        .and_then(|t| t.as_str().ok())
        .map(|b| {
            let s = match b.strip_prefix(&[0xFE, 0xFF]) {
                Some(u) => String::from_utf16_lossy(
                    &u.as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| u16::from_be_bytes(*c))
                        .collect::<Vec<_>>(),
                ),
                None => String::from_utf8_lossy(b).into_owned(),
            };
            s.chars().take(300).collect::<String>()
        })
        .filter(|t| !t.trim().is_empty() && t.chars().all(|c| !c.is_control()));
    let o = Output {
        title,
        pages: Some(pages),
        ..Default::default()
    };
    finish(o, t)
}

#[cfg(test)]
mod tests;
