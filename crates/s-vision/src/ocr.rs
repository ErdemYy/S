//! Text recognition on this computer. The engine is Windows' own (`Windows.Media.Ocr`): nothing is installed, downloaded
//! or sent. Recognised text is data from an image — it is never run, followed or searched automatically.
use crate::img::Image;
use crate::model::{Line, OcrCaps, Rect};
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrError {
    /// Windows gives this program no recogniser
    Unavailable,
    /// the requested language is not installed
    Language,
    Cancelled,
    Failed,
}

/// (tag of the recogniser that ran, lines in image pixels)
pub type Read = Result<(String, Vec<Line>), OcrError>;

pub trait Recognizer: Send + Sync {
    fn caps(&self) -> OcrCaps;
    fn read(&self, i: &Image, lang: &str, cancel: &AtomicBool) -> Read;
}

#[derive(Default)]
pub struct WindowsOcr;

impl Recognizer for WindowsOcr {
    #[cfg(windows)]
    fn caps(&self) -> OcrCaps {
        crate::win::ocr::caps()
    }
    #[cfg(windows)]
    fn read(&self, i: &Image, lang: &str, cancel: &AtomicBool) -> Read {
        crate::win::ocr::read(i, lang, cancel)
    }
    #[cfg(not(windows))]
    fn caps(&self) -> OcrCaps {
        OcrCaps {
            available: false,
            langs: Vec::new(),
            max_side: 0,
        }
    }
    #[cfg(not(windows))]
    fn read(&self, _: &Image, _: &str, _: &AtomicBool) -> Read {
        Err(OcrError::Unavailable)
    }
}

/// Groups lines into blocks (close below each other and overlapping sideways) and puts the blocks in reading order:
/// top to bottom, side by side columns left to right. Uses only the engine's coordinates.
pub fn layout(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_by_key(|l| (l.rect.y, l.rect.x));
    let mut blocks: Vec<(Rect, Vec<Line>)> = Vec::new();
    for l in lines {
        let r = l.rect;
        let fit = blocks.iter_mut().find(|(_, v)| {
            let last = &v[v.len() - 1].rect;
            let gap = r.y as i64 - last.bottom() as i64;
            let side = r.right().min(last.right()) as i64 - r.x.max(last.x) as i64;
            let tall = r.h.max(last.h) as i64;
            gap <= tall && gap > -tall && side > 0
        });
        match fit {
            Some((all, v)) => {
                *all = all.union(&r);
                v.push(l);
            }
            None => blocks.push((r, vec![l])),
        }
    }
    blocks.sort_by_key(|b| (b.0.y, b.0.x));
    let mut order: Vec<(Rect, Vec<Line>)> = Vec::new();
    for (r, v) in blocks {
        // a block beside an earlier one (sharing most of their height) and left of it comes first
        let at = order
            .iter()
            .position(|(o, _)| {
                let share = r.bottom().min(o.bottom()) as i64 - r.y.max(o.y) as i64;
                share * 2 > r.h.min(o.h) as i64 && r.right() <= o.x as u64
            })
            .unwrap_or(order.len());
        order.insert(at, (r, v));
    }
    let mut out = Vec::new();
    for (i, (_, v)) in order.into_iter().enumerate() {
        out.extend(v.into_iter().map(|mut l| {
            l.block = i as u32;
            l
        }));
    }
    out
}
