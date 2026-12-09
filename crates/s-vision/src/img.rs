//! Pixels in memory: rendering of edits, scaling, encoding. A redaction is painted into a new image as solid black; the
//! covered pixels are not in the result in any form.
use crate::decode::{MAX_PIXELS, MAX_SIDE};
use crate::model::{Edit, Point, Rect};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder};

/// Signal Orange (design/tokens), the colour of annotations.
const MARK: [u8; 3] = [0xff, 0x6a, 0x3d];

/// Opaque RGBA, top-down.
#[derive(Clone, PartialEq, Eq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

#[derive(Clone)]
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub w: u32,
    pub h: u32,
}

impl Image {
    /// Takes RGBA pixels. Transparent pixels are blended onto white, so no colour hidden behind transparency remains.
    pub fn new(w: u32, h: u32, mut px: Vec<u8>) -> Option<Image> {
        if w == 0
            || h == 0
            || w > MAX_SIDE
            || h > MAX_SIDE
            || w as u64 * h as u64 > MAX_PIXELS
            || px.len() as u64 != w as u64 * h as u64 * 4
        {
            return None;
        }
        for p in px.as_chunks_mut::<4>().0 {
            let a = p[3] as u32;
            if a != 255 {
                for c in &mut p[..3] {
                    *c = ((*c as u32 * a + 255 * (255 - a)) / 255) as u8;
                }
                p[3] = 255;
            }
        }
        Some(Image { w, h, px })
    }
    /// Takes the opaque BGRA of a captured frame.
    pub fn from_bgra(w: u32, h: u32, mut px: Vec<u8>) -> Option<Image> {
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            p[3] = 255;
        }
        Image::new(w, h, px)
    }
    pub fn blank(&self) -> bool {
        let f = &self.px[..4];
        self.px.as_chunks::<4>().0.iter().all(|p| p == f)
    }

    fn crop(&self, r: Rect) -> Image {
        let mut px = Vec::with_capacity(r.w as usize * r.h as usize * 4);
        for y in r.y..r.y + r.h {
            let a = (y as usize * self.w as usize + r.x as usize) * 4;
            px.extend_from_slice(&self.px[a..a + r.w as usize * 4]);
        }
        Image { w: r.w, h: r.h, px }
    }
    fn blend(&mut self, x: i64, y: i64, c: [u8; 3], a: u32) {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            return;
        }
        let i = (y as usize * self.w as usize + x as usize) * 4;
        for k in 0..3 {
            let o = self.px[i + k] as u32;
            self.px[i + k] = ((o * (255 - a) + c[k] as u32 * a) / 255) as u8;
        }
    }
    fn fill(&mut self, x: i64, y: i64, w: i64, h: i64, c: [u8; 3], a: u32) {
        for yy in y.max(0)..(y + h).min(self.h as i64) {
            for xx in x.max(0)..(x + w).min(self.w as i64) {
                self.blend(xx, yy, c, a);
            }
        }
    }
    /// A thick line (arrow shafts and heads).
    fn stroke(&mut self, a: (f64, f64), b: (f64, f64), t: f64) {
        let r = t / 2.0;
        let (x0, x1) = (a.0.min(b.0) - r - 1.0, a.0.max(b.0) + r + 1.0);
        let (y0, y1) = (a.1.min(b.1) - r - 1.0, a.1.max(b.1) + r + 1.0);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).max(1e-9);
        for y in (y0.max(0.0) as i64)..=(y1.min(self.h as f64) as i64) {
            for x in (x0.max(0.0) as i64)..=(x1.min(self.w as f64) as i64) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let u = (((px - a.0) * dx + (py - a.1) * dy) / len).clamp(0.0, 1.0);
                let d = ((px - a.0 - u * dx).powi(2) + (py - a.1 - u * dy).powi(2)).sqrt();
                let cover = (r + 0.5 - d).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.blend(x, y, MARK, (cover * 255.0) as u32);
                }
            }
        }
    }

    /// The picture the edits describe, and where its top-left corner lies in the base image. Order: crop, drawing in the
    /// order it was made, redactions last, so no drawing can uncover or lighten one.
    pub fn render(&self, edits: &[Edit], drawing: bool) -> (Image, Point) {
        let crop = edits.iter().rev().find_map(|e| match e {
            Edit::Crop { rect } => Some(*rect),
            _ => None,
        });
        let r = crop.unwrap_or(Rect {
            x: 0,
            y: 0,
            w: self.w,
            h: self.h,
        });
        let mut o = if crop.is_some() {
            self.crop(r)
        } else {
            self.clone()
        };
        let (ox, oy) = (r.x as i64, r.y as i64);
        let t = stroke_width(self.w, self.h) as i64;
        if drawing {
            for e in edits {
                match e {
                    Edit::Box { rect } => {
                        let (x, y) = (rect.x as i64 - ox, rect.y as i64 - oy);
                        let (w, h) = (rect.w as i64, rect.h as i64);
                        let side = (h - 2 * t).max(0);
                        o.fill(x, y, w, t, MARK, 255);
                        o.fill(x, y + h - t, w, t, MARK, 255);
                        o.fill(x, y + t, t, side, MARK, 255);
                        o.fill(x + w - t, y + t, t, side, MARK, 255);
                    }
                    Edit::Highlight { rect } => o.fill(
                        rect.x as i64 - ox,
                        rect.y as i64 - oy,
                        rect.w as i64,
                        rect.h as i64,
                        [0xff, 0xd6, 0x3d],
                        90,
                    ),
                    Edit::Arrow { from, to } => {
                        let a = ((from.x as i64 - ox) as f64, (from.y as i64 - oy) as f64);
                        let b = ((to.x as i64 - ox) as f64, (to.y as i64 - oy) as f64);
                        let t = t as f64;
                        o.stroke(a, b, t);
                        let ang = (b.1 - a.1).atan2(b.0 - a.0);
                        for s in [-0.5, 0.5] {
                            let k = ang + std::f64::consts::PI + s;
                            o.stroke(b, (b.0 + k.cos() * t * 5.0, b.1 + k.sin() * t * 5.0), t);
                        }
                    }
                    Edit::Text { at, text } => {
                        #[cfg(windows)]
                        if let Some((w, h, mask)) =
                            crate::win::text_mask(text, text_size(self.w, self.h))
                        {
                            for y in 0..h {
                                for x in 0..w {
                                    let a = mask[(y * w + x) as usize] as u32;
                                    if a > 0 {
                                        o.blend(
                                            at.x as i64 - ox + x as i64,
                                            at.y as i64 - oy + y as i64,
                                            MARK,
                                            a,
                                        );
                                    }
                                }
                            }
                        }
                        #[cfg(not(windows))]
                        let _ = (at, text);
                    }
                    Edit::Crop { .. } | Edit::Redact { .. } => {}
                }
            }
        }
        for e in edits {
            if let Edit::Redact { rect } = e {
                o.fill(
                    rect.x as i64 - ox,
                    rect.y as i64 - oy,
                    rect.w as i64,
                    rect.h as i64,
                    [0, 0, 0],
                    255,
                );
            }
        }
        (o, Point { x: r.x, y: r.y })
    }

    /// Smaller copy whose longer side is at most `side` (box filter: thin text stays readable). None = already small.
    pub fn shrink(&self, side: u32) -> Option<Image> {
        let long = self.w.max(self.h);
        if long <= side {
            return None;
        }
        let k = side as f64 / long as f64;
        let w = ((self.w as f64 * k).round() as u32).max(1);
        let h = ((self.h as f64 * k).round() as u32).max(1);
        let src = image::RgbaImage::from_raw(self.w, self.h, self.px.clone())?;
        let o = image::imageops::resize(&src, w, h, image::imageops::FilterType::Triangle);
        Some(Image {
            w,
            h,
            px: o.into_raw(),
        })
    }
    /// Twice the size (small screen text is read better).
    pub fn double(&self) -> Option<Image> {
        let src = image::RgbaImage::from_raw(self.w, self.h, self.px.clone())?;
        let (w, h) = (self.w * 2, self.h * 2);
        let o = image::imageops::resize(&src, w, h, image::imageops::FilterType::Triangle);
        Some(Image {
            w,
            h,
            px: o.into_raw(),
        })
    }

    fn rgb(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.px.len() / 4 * 3);
        for p in self.px.as_chunks::<4>().0 {
            v.extend_from_slice(&p[..3]);
        }
        v
    }
    /// A new file from pixels alone: nothing of an original file's metadata exists here.
    pub fn png(&self) -> Option<Vec<u8>> {
        let mut b = Vec::new();
        PngEncoder::new_with_quality(&mut b, CompressionType::Fast, FilterType::Adaptive)
            .write_image(&self.rgb(), self.w, self.h, ExtendedColorType::Rgb8)
            .ok()?;
        Some(b)
    }
    pub fn jpeg(&self, q: u8) -> Option<Vec<u8>> {
        let mut b = Vec::new();
        JpegEncoder::new_with_quality(&mut b, q)
            .write_image(&self.rgb(), self.w, self.h, ExtendedColorType::Rgb8)
            .ok()?;
        Some(b)
    }
    /// PNG, or JPEG when the PNG would exceed `max` bytes.
    pub fn encode(&self, max: usize) -> Option<Encoded> {
        let (w, h) = (self.w, self.h);
        let e = |bytes, mime| Encoded { bytes, mime, w, h };
        let p = self.png()?;
        if p.len() <= max {
            return Some(e(p, "image/png"));
        }
        drop(p);
        [88u8, 75, 55]
            .iter()
            .filter_map(|q| self.jpeg(*q))
            .find(|j| j.len() <= max)
            .map(|j| e(j, "image/jpeg"))
    }
}

pub fn stroke_width(w: u32, h: u32) -> u32 {
    (w.max(h) / 480).clamp(2, 12)
}
pub fn text_size(w: u32, h: u32) -> u32 {
    (w.max(h) / 70).clamp(16, 96)
}
