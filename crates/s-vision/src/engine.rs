//! One analysis session: the current image, its edits, recognised text, phase, settings and history.
use crate::decode::{DecodeError, MAX_INPUT};
use crate::helper::{Helper, HelperError};
use crate::history::{MAX_TEXT, State, Store, valid_id};
use crate::img::{Encoded, Image};
use crate::model::*;
use crate::ocr::{OcrError, Recognizer, layout};
use crate::{hints, lock, now_ms, refuse};
use s_core::{ErrorCode, SError};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub const MAX_EDITS: usize = 200;
pub const MAX_NOTE: usize = 120;
/// longer side of what a provider receives
pub const SHARE_SIDE: u32 = 2048;
pub const SHARE_BYTES: usize = 4 * 1024 * 1024;
/// longer side of the picture the Studio shows (the original stays in Rust)
pub const VIEW_SIDE: u32 = 2560;

struct Current {
    id: String,
    base: Arc<Image>,
    source: SourceKind,
    label: String,
    at: f64,
    protected: bool,
    blank: bool,
    synthetic: bool,
    edits: Vec<Edit>,
    undone: Vec<Edit>,
    rev: u32,
    ocr: Option<OcrResult>,
}
impl Current {
    fn info(&self) -> ImageInfo {
        ImageInfo {
            id: self.id.clone(),
            source: self.source,
            label: self.label.clone(),
            w: self.base.w,
            h: self.base.h,
            at: self.at,
            protected: self.protected,
            blank: self.blank,
            synthetic: self.synthetic,
            edits: self.edits.clone(),
            can_undo: !self.edits.is_empty(),
            can_redo: !self.undone.is_empty(),
            rev: self.rev,
        }
    }
}

pub struct NewImage {
    pub image: Image,
    pub source: SourceKind,
    pub label: String,
    pub protected: bool,
    pub synthetic: bool,
}

pub struct Payload {
    pub id: String,
    pub rev: u32,
    pub file: Encoded,
    pub sha256: String,
    pub redactions: u32,
}

pub struct Vision {
    store: Store,
    state: Mutex<State>,
    cur: Mutex<Option<Current>>,
    phase: Mutex<Phase>,
    ocr_cancel: Mutex<Option<Arc<AtomicBool>>>,
    /// counts visits of the Studio, so a late release never drops an image that is in use again
    visit: AtomicU32,
    ocr: Arc<dyn Recognizer>,
    helper: Option<Helper>,
}

fn stale() -> SError {
    SError::new(ErrorCode::NotFound, "errors.vision.stale")
}
fn cancelled() -> SError {
    SError::new(ErrorCode::Cancelled, "errors.vision.cancelled")
}
/// One visible line.
fn label(s: &str, max: usize) -> String {
    s.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}

impl Vision {
    pub fn new(data: &Path, ocr: Arc<dyn Recognizer>, helper: Option<Helper>) -> Vision {
        let store = Store::new(data);
        let mut state = store.load();
        if check(&state.settings).is_err() {
            state.settings = Settings::default();
        }
        // applies retention that became due while S was closed
        if !state.records.is_empty() && store.trim(&mut state, now_ms()) {
            let _ = store.save(&state);
        }
        Vision {
            store,
            state: Mutex::new(state),
            cur: Mutex::new(None),
            phase: Mutex::new(Phase::Idle),
            ocr_cancel: Mutex::new(None),
            visit: AtomicU32::new(0),
            ocr,
            helper,
        }
    }

    // ── settings ──
    pub fn settings(&self) -> Settings {
        lock(&self.state).settings.clone()
    }
    pub fn set_settings(&self, mut s: Settings) -> Result<Settings, SError> {
        check(&s)?;
        let mut st = lock(&self.state);
        if s.rev != st.settings.rev {
            return Err(stale());
        }
        s.rev += 1;
        // stored images without history make no sense
        s.history_images &= s.history;
        let mut next = State {
            settings: s.clone(),
            records: st.records.clone(),
        };
        self.store.trim(&mut next, now_ms());
        self.store
            .save(&next)
            .map_err(|_| SError::internal("errors.vision.save"))?;
        *st = next;
        drop(st);
        if !s.enabled {
            self.release();
        }
        Ok(s)
    }
    pub fn require_on(&self) -> Result<(), SError> {
        if lock(&self.state).settings.enabled {
            Ok(())
        } else {
            Err(refuse("errors.vision.off"))
        }
    }

    // ── phase ──
    pub fn phase(&self) -> Phase {
        *lock(&self.phase)
    }
    pub fn set_phase(&self, p: Phase) {
        *lock(&self.phase) = p;
    }
    /// Takes the single working slot for `p` (capture, recognition, approval, analysis).
    pub fn begin(&self, p: Phase) -> Result<(), SError> {
        self.require_on()?;
        let mut cur = lock(&self.phase);
        if cur.active() {
            return Err(refuse("errors.vision.busy"));
        }
        *cur = p;
        Ok(())
    }

    // ── image ──
    pub fn load(&self, n: NewImage) -> ImageInfo {
        self.cancel_ocr();
        let blank = n.image.blank();
        let c = Current {
            id: s_security::confirm::random_hex(16),
            base: Arc::new(n.image),
            source: n.source,
            label: label(&n.label, 120),
            at: now_ms(),
            protected: n.protected,
            blank,
            synthetic: n.synthetic,
            edits: Vec::new(),
            undone: Vec::new(),
            rev: 0,
            ocr: None,
        };
        let i = c.info();
        *lock(&self.cur) = Some(c);
        self.set_phase(Phase::Reviewing);
        i
    }
    pub fn can_open_files(&self) -> bool {
        self.helper.is_some()
    }
    /// Decodes an untrusted file in the helper process.
    pub fn open(&self, bytes: Vec<u8>, name: &str) -> Result<ImageInfo, SError> {
        self.require_on()?;
        if self.phase().active() {
            return Err(refuse("errors.vision.busy"));
        }
        if bytes.len() > MAX_INPUT {
            return Err(refuse("errors.vision.tooLarge"));
        }
        let h = self
            .helper
            .as_ref()
            .ok_or_else(|| refuse("errors.vision.noHelper"))?;
        let image = h.run(bytes).map_err(|e| {
            refuse(match e {
                HelperError::Missing | HelperError::Spawn => "errors.vision.noHelper",
                HelperError::Timeout => "errors.vision.timeout",
                HelperError::Refused(DecodeError::Format) => "errors.vision.format",
                HelperError::Refused(DecodeError::TooLarge) => "errors.vision.tooLarge",
                HelperError::Refused(DecodeError::Corrupt) | HelperError::Failed => {
                    "errors.vision.corrupt"
                }
            })
        })?;
        Ok(self.load(NewImage {
            image,
            source: SourceKind::File,
            label: name.into(),
            protected: false,
            synthetic: false,
        }))
    }
    pub fn info(&self) -> Option<ImageInfo> {
        lock(&self.cur).as_ref().map(Current::info)
    }
    pub fn ocr_result(&self) -> Option<OcrResult> {
        lock(&self.cur).as_ref().and_then(|c| c.ocr.clone())
    }
    /// The unedited image for the editor, scaled down if it is very large.
    pub fn view(&self, id: &str) -> Result<Encoded, SError> {
        let b = lock(&self.cur)
            .as_ref()
            .filter(|c| c.id == id)
            .map(|c| c.base.clone())
            .ok_or_else(stale)?;
        let s = b.shrink(VIEW_SIDE);
        s.as_ref()
            .unwrap_or(&b)
            .encode(24 * 1024 * 1024)
            .ok_or_else(|| SError::internal("errors.vision.encode"))
    }
    /// Frees the image and everything derived from it.
    pub fn release(&self) {
        self.cancel_ocr();
        *lock(&self.cur) = None;
        let mut p = lock(&self.phase);
        if !p.active() {
            *p = Phase::Idle;
        }
    }
    /// The Studio opened or closed. The returned number is given back to [`Vision::release_if_away`].
    pub fn visit(&self) -> u32 {
        self.visit.fetch_add(1, Ordering::SeqCst) + 1
    }
    pub fn release_if_away(&self, visit: u32) -> bool {
        let away = self.visit.load(Ordering::SeqCst) == visit && !self.phase().active();
        if away {
            self.release();
        }
        away
    }

    // ── edits ──
    fn change(
        &self,
        id: &str,
        rev: u32,
        f: impl FnOnce(&mut Current) -> Result<(), SError>,
    ) -> Result<ImageInfo, SError> {
        if matches!(self.phase(), Phase::Ocr | Phase::Analyzing) {
            return Err(refuse("errors.vision.busy"));
        }
        let mut g = lock(&self.cur);
        let c = g
            .as_mut()
            .filter(|c| c.id == id && c.rev == rev)
            .ok_or_else(stale)?;
        f(c)?;
        c.rev += 1;
        Ok(c.info())
    }
    pub fn edit(&self, id: &str, rev: u32, e: Vec<Edit>) -> Result<ImageInfo, SError> {
        self.change(id, rev, |c| {
            if e.is_empty() || c.edits.len() + e.len() > MAX_EDITS {
                return Err(SError::invalid("errors.vision.edits", "edits"));
            }
            for x in &e {
                valid(x, c.base.w, c.base.h)?;
            }
            if let Some(o) = c.ocr.as_mut() {
                for x in &e {
                    hide(o, x);
                }
            }
            c.edits.extend(e);
            c.undone.clear();
            Ok(())
        })
    }
    pub fn undo(&self, id: &str, rev: u32) -> Result<ImageInfo, SError> {
        self.change(id, rev, |c| {
            let e = c.edits.pop().ok_or_else(stale)?;
            forget(c, &e);
            c.undone.push(e);
            Ok(())
        })
    }
    pub fn redo(&self, id: &str, rev: u32) -> Result<ImageInfo, SError> {
        self.change(id, rev, |c| {
            let e = c.undone.pop().ok_or_else(stale)?;
            forget(c, &e);
            c.edits.push(e);
            Ok(())
        })
    }

    fn rendered(&self, id: &str, rev: u32, drawing: bool) -> Result<(Image, Point, u32), SError> {
        let (base, edits) = {
            let g = lock(&self.cur);
            let c = g
                .as_ref()
                .filter(|c| c.id == id && c.rev == rev)
                .ok_or_else(stale)?;
            (c.base.clone(), c.edits.clone())
        };
        let red = edits
            .iter()
            .filter(|e| matches!(e, Edit::Redact { .. }))
            .count() as u32;
        let (i, at) = base.render(&edits, drawing);
        Ok((i, at, red))
    }
    /// Exactly the file that would leave S.
    pub fn payload(&self, id: &str, rev: u32) -> Result<Payload, SError> {
        let (i, _, redactions) = self.rendered(id, rev, true)?;
        let i = i.shrink(SHARE_SIDE).unwrap_or(i);
        let file = i
            .encode(SHARE_BYTES)
            .ok_or_else(|| refuse("errors.vision.tooLarge"))?;
        Ok(Payload {
            id: id.into(),
            rev,
            sha256: crate::sha(&file.bytes),
            file,
            redactions,
        })
    }
    /// Full size PNG with edits for an export the user confirmed.
    pub fn export(&self, id: &str, rev: u32) -> Result<Vec<u8>, SError> {
        self.rendered(id, rev, true)?
            .0
            .png()
            .ok_or_else(|| SError::internal("errors.vision.encode"))
    }

    // ── text recognition ──
    pub fn ocr_caps(&self) -> OcrCaps {
        self.ocr.caps()
    }
    /// Reads what is visible after crop and redaction (drawings are left out). Blocks; `cancel_ocr` ends it.
    pub fn read_text(&self, id: &str, rev: u32, lang: &str) -> Result<OcrResult, SError> {
        if !valid_tag(lang) {
            return Err(SError::invalid("errors.vision.lang", "lang"));
        }
        self.begin(Phase::Ocr)?;
        let cancel = Arc::new(AtomicBool::new(false));
        *lock(&self.ocr_cancel) = Some(cancel.clone());
        let r = self.recognise(id, rev, lang, &cancel);
        *lock(&self.ocr_cancel) = None;
        let mut p = lock(&self.phase);
        if *p == Phase::Ocr {
            *p = match &r {
                Ok(_) => Phase::Completed,
                Err(e) if matches!(e.code, ErrorCode::Cancelled | ErrorCode::NotFound) => {
                    Phase::Cancelled
                }
                Err(_) => Phase::Error,
            };
        }
        r
    }
    fn recognise(
        &self,
        id: &str,
        rev: u32,
        lang: &str,
        cancel: &AtomicBool,
    ) -> Result<OcrResult, SError> {
        let t = std::time::Instant::now();
        let (i, at, _) = self.rendered(id, rev, false)?;
        let (lang, mut lines) = self.ocr.read(&i, lang, cancel).map_err(|e| match e {
            OcrError::Unavailable => refuse("errors.vision.ocrUnavailable"),
            OcrError::Language => refuse("errors.vision.ocrLang"),
            OcrError::Cancelled => cancelled(),
            OcrError::Failed => refuse("errors.vision.ocrFailed"),
        })?;
        drop(i);
        for l in &mut lines {
            l.rect.x += at.x;
            l.rect.y += at.y;
            for w in &mut l.words {
                w.rect.x += at.x;
                w.rect.y += at.y;
            }
        }
        let lines = layout(lines);
        let o = OcrResult {
            lang,
            hints: hints::find(&lines),
            lines,
            ms: t.elapsed().as_millis() as u32,
        };
        if cancel.load(Ordering::SeqCst) {
            return Err(cancelled());
        }
        let mut g = lock(&self.cur);
        let c = g
            .as_mut()
            .filter(|c| c.id == id && c.rev == rev)
            .ok_or_else(stale)?;
        c.ocr = Some(o.clone());
        Ok(o)
    }
    pub fn cancel_ocr(&self) -> bool {
        match lock(&self.ocr_cancel).as_ref() {
            Some(c) => {
                c.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    // ── history ──
    pub fn records(&self) -> Vec<Record> {
        lock(&self.state).records.clone()
    }
    pub fn images_size(&self) -> u64 {
        self.store.images_size(&lock(&self.state))
    }
    /// Stores a finished step if the user turned history on. The stored image is the edited one, never the original.
    pub fn remember(&self, mut r: Record, image: Option<&[u8]>) -> Option<String> {
        let mut st = lock(&self.state);
        if !st.settings.history {
            return None;
        }
        r.id = s_security::confirm::random_hex(16);
        r.at = now_ms();
        r.title = label(&r.title, 120);
        for t in [&mut r.ocr, &mut r.result].into_iter().flatten() {
            *t = t.chars().take(MAX_TEXT).collect();
        }
        r.image = st.settings.history_images
            && image.is_some_and(|b| b.len() <= 32 * 1024 * 1024 && self.store.put_image(&r.id, b));
        let id = r.id.clone();
        st.records.insert(0, r);
        self.store.trim(&mut st, now_ms());
        if self.store.save(&st).is_err() {
            st.records.retain(|x| x.id != id);
            self.store.drop_image(&id);
            return None;
        }
        Some(id)
    }
    pub fn update_record(&self, id: &str, f: impl FnOnce(&mut Record)) -> Result<(), SError> {
        let mut st = lock(&self.state);
        let r = st
            .records
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(stale)?;
        f(r);
        r.title = label(&r.title, 120);
        self.store
            .save(&st)
            .map_err(|_| SError::internal("errors.vision.save"))
    }
    pub fn record_image(&self, id: &str) -> Result<Vec<u8>, SError> {
        let has = valid_id(id)
            && lock(&self.state)
                .records
                .iter()
                .any(|r| r.id == id && r.image);
        has.then(|| self.store.get_image(id))
            .flatten()
            .ok_or_else(stale)
    }
    /// None = everything.
    pub fn forget_records(&self, id: Option<&str>) -> Result<u32, SError> {
        let mut st = lock(&self.state);
        let (gone, keep): (Vec<Record>, Vec<Record>) = st
            .records
            .iter()
            .cloned()
            .partition(|r| id.is_none_or(|i| r.id == i));
        if id.is_some() && gone.is_empty() {
            return Err(stale());
        }
        let next = State {
            settings: st.settings.clone(),
            records: keep,
        };
        self.store
            .save(&next)
            .map_err(|_| SError::internal("errors.vision.save"))?;
        *st = next;
        for r in gone.iter().filter(|r| r.image) {
            self.store.drop_image(&r.id);
        }
        Ok(gone.len() as u32)
    }
}

/// Text under a redaction or outside a crop is forgotten, not only hidden.
fn hide(o: &mut OcrResult, e: &Edit) {
    let keep = |w: &Rect| match e {
        Edit::Redact { rect } => !w.touches(rect),
        Edit::Crop { rect } => w.within(rect),
        _ => true,
    };
    for l in &mut o.lines {
        let n = l.words.len();
        l.words.retain(|w| keep(&w.rect));
        if l.words.len() != n {
            l.text = l
                .words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if let Some(r) = l.words.iter().map(|w| w.rect).reduce(|a, b| a.union(&b)) {
                l.rect = r;
            }
        }
    }
    o.lines.retain(|l| !l.words.is_empty());
    o.hints = hints::find(&o.lines);
}
/// Undoing or redoing a crop or redaction changes what is visible: the text must be read again.
fn forget(c: &mut Current, e: &Edit) {
    if matches!(e, Edit::Crop { .. } | Edit::Redact { .. }) {
        c.ocr = None;
    }
}
fn valid(e: &Edit, w: u32, h: u32) -> Result<(), SError> {
    let p = |p: &Point| p.x < w && p.y < h;
    let ok = match e {
        Edit::Crop { rect } => rect.inside(w, h) && rect.w >= 8 && rect.h >= 8,
        Edit::Redact { rect } | Edit::Box { rect } | Edit::Highlight { rect } => rect.inside(w, h),
        Edit::Arrow { from, to } => p(from) && p(to) && from != to,
        Edit::Text { at, text } => {
            p(at)
                && !text.trim().is_empty()
                && text.chars().count() <= MAX_NOTE
                && !text.chars().any(char::is_control)
        }
    };
    ok.then_some(())
        .ok_or_else(|| SError::invalid("errors.vision.edit", "edit"))
}
fn valid_tag(t: &str) -> bool {
    t.len() <= 35 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
fn check(s: &Settings) -> Result<(), SError> {
    let bad = |f: &str| Err(SError::invalid("errors.vision.settings", f));
    if !valid_tag(&s.ocr_lang) {
        return bad("ocrLang");
    }
    if s.provider
        .as_ref()
        .is_some_and(|p| p.len() > 40 || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    {
        return bad("provider");
    }
    if s.model.chars().count() > 120 || s.model.chars().any(char::is_control) {
        return bad("model");
    }
    if crate::prompt::lang_name(&s.translate_to).is_none() {
        return bad("translateTo");
    }
    if !(1..=365).contains(&s.history_days) {
        return bad("historyDays");
    }
    Ok(())
}
