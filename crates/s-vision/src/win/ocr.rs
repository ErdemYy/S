//! `Windows.Media.Ocr`. Microsoft lists it among the APIs that expect package identity, so nothing is assumed: the engine
//! is asked at run time and reported as unavailable if Windows refuses it. Created per request, dropped afterwards.
use crate::img::Image;
use crate::model::{Line, OcrCaps, OcrLang, Rect, Word};
use crate::ocr::{OcrError, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::core::HSTRING;
use windows_future::AsyncStatus;

const TIMEOUT: Duration = Duration::from_secs(60);

/// Runs on a thread of the multithreaded apartment. windows-rs caches activation factories for the whole process, so the
/// apartment must outlive the calls: ending it between two requests leaves the cache pointing at unloaded code. The usage
/// count is taken once, at the first request, and kept; it holds no recogniser and no thread.
fn mta<R: Send>(f: impl FnOnce() -> R + Send) -> Option<R> {
    static KEEP: std::sync::Once = std::sync::Once::new();
    KEEP.call_once(|| {
        // SAFETY: documented call without arguments; the cookie is intentionally never given back
        let _ = unsafe { CoIncrementMTAUsage() };
    });
    std::thread::scope(|s| s.spawn(f).join().ok())
}

pub fn caps() -> OcrCaps {
    let none = OcrCaps {
        available: false,
        langs: Vec::new(),
        max_side: 0,
    };
    mta(|| -> windows::core::Result<OcrCaps> {
        let langs: Vec<OcrLang> = OcrEngine::AvailableRecognizerLanguages()?
            .into_iter()
            .filter_map(|l| {
                Some(OcrLang {
                    tag: l.LanguageTag().ok()?.to_string(),
                    name: l.NativeName().ok()?.to_string(),
                })
            })
            .collect();
        Ok(OcrCaps {
            available: !langs.is_empty(),
            max_side: OcrEngine::MaxImageDimension()?,
            langs,
        })
    })
    .and_then(Result::ok)
    .unwrap_or(none)
}

pub fn read(i: &Image, lang: &str, cancel: &AtomicBool) -> Read {
    mta(|| run(i, lang, cancel)).unwrap_or(Err(OcrError::Failed))
}

fn run(i: &Image, lang: &str, cancel: &AtomicBool) -> Read {
    let engine = if lang.is_empty() {
        OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| OcrError::Unavailable)?
    } else {
        let l = Language::CreateLanguage(&HSTRING::from(lang)).map_err(|_| OcrError::Language)?;
        OcrEngine::TryCreateFromLanguage(&l).map_err(|_| OcrError::Language)?
    };
    let tag = engine
        .RecognizerLanguage()
        .and_then(|l| l.LanguageTag())
        .map(|t| t.to_string())
        .unwrap_or_default();
    let max = OcrEngine::MaxImageDimension()
        .unwrap_or(2600)
        .clamp(1000, 10_000);
    // screen text is small: an image of up to about 1440p is read at twice its size
    let scaled = if i.w.max(i.h) * 2 <= max.min(5200) {
        i.double()
    } else {
        i.shrink(max)
    };
    let p = scaled.as_ref().unwrap_or(i);
    let k = i.w as f64 / p.w as f64;
    let bmp = bitmap(p).map_err(|_| OcrError::Failed)?;
    drop(scaled);
    let op = engine.RecognizeAsync(&bmp).map_err(|_| OcrError::Failed)?;
    let start = Instant::now();
    loop {
        match op.Status().map_err(|_| OcrError::Failed)? {
            AsyncStatus::Completed => break,
            AsyncStatus::Started => {}
            _ => return Err(OcrError::Failed),
        }
        if cancel.load(Ordering::SeqCst) || start.elapsed() > TIMEOUT {
            let _ = op.Cancel();
            return Err(if cancel.load(Ordering::SeqCst) {
                OcrError::Cancelled
            } else {
                OcrError::Failed
            });
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    lines(&op.GetResults().map_err(|_| OcrError::Failed)?, k, i)
        .map(|l| (tag, l))
        .map_err(|_| OcrError::Failed)
}

fn bitmap(p: &Image) -> windows::core::Result<SoftwareBitmap> {
    let mut bgra = p.px.clone();
    for c in bgra.as_chunks_mut::<4>().0 {
        c.swap(0, 2);
    }
    let w = DataWriter::new()?;
    w.WriteBytes(&bgra)?;
    drop(bgra);
    let b = w.DetachBuffer()?;
    SoftwareBitmap::CreateCopyFromBuffer(&b, BitmapPixelFormat::Bgra8, p.w as i32, p.h as i32)
}

fn lines(
    r: &windows::Media::Ocr::OcrResult,
    k: f64,
    i: &Image,
) -> windows::core::Result<Vec<Line>> {
    let mut out = Vec::new();
    for l in r.Lines()? {
        let mut words = Vec::new();
        for w in l.Words()? {
            let b = w.BoundingRect()?;
            // back to image pixels, rounded outwards and kept inside the image
            let at = |v: f32, m: u32| ((v as f64 * k).floor().max(0.0) as u32).min(m - 1);
            let end = |v: f32, m: u32| ((v as f64 * k).ceil().max(0.0) as u32).min(m);
            let (x, y) = (at(b.X, i.w), at(b.Y, i.h));
            words.push(Word {
                text: w.Text()?.to_string(),
                rect: Rect {
                    x,
                    y,
                    w: end(b.X + b.Width, i.w).saturating_sub(x).max(1),
                    h: end(b.Y + b.Height, i.h).saturating_sub(y).max(1),
                },
            });
        }
        if let Some(rect) = words.iter().map(|w| w.rect).reduce(|a, b| a.union(&b)) {
            out.push(Line {
                text: l.Text()?.to_string(),
                rect,
                block: 0,
                words,
            });
        }
    }
    Ok(out)
}
