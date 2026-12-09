//! Types shared with the shell and the Studio.
use serde::{Deserialize, Serialize};
use specta::Type;

/// Pixels of the base image (before any crop).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "VisRect")]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
impl Rect {
    pub fn right(&self) -> u64 {
        self.x as u64 + self.w as u64
    }
    pub fn bottom(&self) -> u64 {
        self.y as u64 + self.h as u64
    }
    pub fn inside(&self, w: u32, h: u32) -> bool {
        self.w > 0 && self.h > 0 && self.right() <= w as u64 && self.bottom() <= h as u64
    }
    pub fn within(&self, o: &Rect) -> bool {
        self.x >= o.x && self.y >= o.y && self.right() <= o.right() && self.bottom() <= o.bottom()
    }
    pub fn touches(&self, o: &Rect) -> bool {
        (self.x as u64) < o.right()
            && (o.x as u64) < self.right()
            && (self.y as u64) < o.bottom()
            && (o.y as u64) < self.bottom()
    }
    pub fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect {
            x,
            y,
            w: (self.right().max(o.right()) - x as u64) as u32,
            h: (self.bottom().max(o.bottom()) - y as u64) as u32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "VisPoint")]
pub struct Point {
    pub x: u32,
    pub y: u32,
}

/// One edit. `Redact` is a privacy operation (opaque, always painted last); the others are drawing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind", deny_unknown_fields)]
#[serde(rename = "VisEdit")]
pub enum Edit {
    Crop { rect: Rect },
    Redact { rect: Rect },
    Box { rect: Rect },
    Highlight { rect: Rect },
    Arrow { from: Point, to: Point },
    Text { at: Point, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisSource")]
pub enum SourceKind {
    Display,
    Window,
    Region,
    File,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisPhase")]
pub enum Phase {
    Idle,
    /// the selector is open or a frame is being taken
    Capturing,
    Reviewing,
    Ocr,
    /// a request is prepared and waits for the user
    Approval,
    Analyzing,
    Completed,
    Cancelled,
    Error,
}
impl Phase {
    pub fn active(self) -> bool {
        matches!(
            self,
            Phase::Capturing | Phase::Ocr | Phase::Approval | Phase::Analyzing
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisImage")]
pub struct ImageInfo {
    pub id: String,
    pub source: SourceKind,
    /// program name, display name or file name (never a window title or a path)
    pub label: String,
    pub w: u32,
    pub h: u32,
    pub at: f64,
    /// a window in the captured area refuses capture: Windows left it out or black
    pub protected: bool,
    /// every pixel has the same colour (typical for protected video)
    pub blank: bool,
    pub synthetic: bool,
    pub edits: Vec<Edit>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// grows with every edit; approvals and results are bound to it
    pub rev: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisWord")]
pub struct Word {
    pub text: String,
    pub rect: Rect,
}
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisLine")]
pub struct Line {
    pub text: String,
    pub rect: Rect,
    /// lines with the same number belong to one text block; blocks are numbered in reading order
    pub block: u32,
    pub words: Vec<Word>,
}
/// The Windows engine reports no confidence value, so there is no such field.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisOcr")]
pub struct OcrResult {
    /// recogniser that really ran (BCP-47 tag)
    pub lang: String,
    pub lines: Vec<Line>,
    pub ms: u32,
    /// places that look like sensitive data (a hint, never a guarantee)
    pub hints: Vec<Hint>,
}
impl OcrResult {
    pub fn text(&self) -> String {
        let mut out = String::new();
        let mut block = None;
        for l in &self.lines {
            if !out.is_empty() {
                out.push('\n');
                if block != Some(l.block) {
                    out.push('\n');
                }
            }
            block = Some(l.block);
            out.push_str(&l.text);
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisHintKind")]
pub enum HintKind {
    Email,
    Phone,
    Card,
    Iban,
    NationalId,
    Secret,
    Address,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisHint")]
pub struct Hint {
    pub kind: HintKind,
    pub rect: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisOcrLang")]
pub struct OcrLang {
    pub tag: String,
    pub name: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisOcrCaps")]
pub struct OcrCaps {
    /// the Windows engine answered in this process
    pub available: bool,
    pub langs: Vec<OcrLang>,
    pub max_side: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisAnalysis")]
pub enum Analysis {
    Explain,
    Summary,
    Error,
    Code,
    Ui,
    Document,
    Chart,
    Translate,
    Question,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
#[serde(rename = "VisSettings")]
pub struct Settings {
    pub rev: u32,
    /// off until the user turns S Vision on
    pub enabled: bool,
    /// recogniser tag; empty = the user's Windows languages decide
    pub ocr_lang: String,
    /// Assistant provider used for images (None = not chosen)
    pub provider: Option<String>,
    pub model: String,
    pub translate_to: String,
    /// hide S's main window while the selector is open and while a frame is taken
    pub hide_s: bool,
    pub history: bool,
    /// separate opt-in: the rendered image is stored too
    pub history_images: bool,
    pub history_days: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            rev: 0,
            enabled: false,
            ocr_lang: String::new(),
            provider: None,
            model: String::new(),
            translate_to: "tr".into(),
            hide_s: true,
            history: false,
            history_images: false,
            history_days: 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VisRecord")]
pub struct Record {
    pub id: String,
    pub at: f64,
    pub title: String,
    /// None = text recognition only
    pub analysis: Option<Analysis>,
    pub source: SourceKind,
    pub ocr: Option<String>,
    pub result: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    /// where the analysis ran: false = on this computer
    pub external: bool,
    pub project_id: Option<String>,
    pub note_id: Option<String>,
    pub task_id: Option<String>,
    pub image: bool,
}
