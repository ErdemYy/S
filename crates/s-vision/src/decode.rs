//! Decoding of untrusted image files. Runs only in `s-vision-decode.exe` (and in unit tests). The format comes from the
//! content, never from the file name; SVG, HTML and animations are not supported. Only pixels come out: EXIF, XMP, ICC,
//! comments and text chunks end here.
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use std::io::Cursor;

pub const MAX_INPUT: usize = 40 * 1024 * 1024;
pub const MAX_SIDE: u32 = 16_384;
pub const MAX_PIXELS: u64 = 40_000_000;
const MAX_ALLOC: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DecodeError {
    Format = 1,
    TooLarge = 2,
    Corrupt = 3,
}
impl DecodeError {
    pub fn from_code(c: u8) -> Self {
        match c {
            1 => DecodeError::Format,
            2 => DecodeError::TooLarge,
            _ => DecodeError::Corrupt,
        }
    }
}

pub fn sniff(b: &[u8]) -> Option<ImageFormat> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageFormat::Png)
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(ImageFormat::Jpeg)
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(ImageFormat::WebP)
    } else if b.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else {
        None
    }
}

/// (width, height, RGBA). Dimensions are checked from the header, before any pixel memory is reserved.
pub fn decode(b: &[u8]) -> Result<(u32, u32, Vec<u8>), DecodeError> {
    if b.len() > MAX_INPUT {
        return Err(DecodeError::TooLarge);
    }
    let f = sniff(b).ok_or(DecodeError::Format)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    let mut r = ImageReader::with_format(Cursor::new(b), f);
    r.limits(limits);
    let mut d = r.into_decoder().map_err(kind)?;
    let (w, h) = d.dimensions();
    if w == 0 || h == 0 {
        return Err(DecodeError::Corrupt);
    }
    if w > MAX_SIDE || h > MAX_SIDE || w as u64 * h as u64 > MAX_PIXELS {
        return Err(DecodeError::TooLarge);
    }
    let turn = d.orientation().ok();
    let mut i = DynamicImage::from_decoder(d).map_err(kind)?;
    if let Some(o) = turn {
        i.apply_orientation(o);
    }
    let i = i.into_rgba8();
    Ok((i.width(), i.height(), i.into_raw()))
}

fn kind(e: image::ImageError) -> DecodeError {
    match e {
        image::ImageError::Limits(_) => DecodeError::TooLarge,
        image::ImageError::Unsupported(_) => DecodeError::Format,
        _ => DecodeError::Corrupt,
    }
}
