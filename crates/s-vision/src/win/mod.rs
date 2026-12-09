//! Windows parts: the recogniser, the selector window, text for annotations, confinement of the helper.
pub mod ocr;
pub mod overlay;

use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::{CloseHandle, HANDLE, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::JobObjects::*;
use windows::core::{PCWSTR, w};

/// Closing the job ends the helper if it still runs.
pub struct Job(HANDLE);
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: S's own handle, closed once
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
/// Memory cap, no child processes, ended with S.
pub fn confine(child: &std::process::Child, memory: usize) -> Option<Job> {
    // SAFETY: documented job object sequence on handles S owns
    unsafe {
        let job = Job(CreateJobObjectW(None, PCWSTR::null()).ok()?);
        let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY
            | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
        i.BasicLimitInformation.ActiveProcessLimit = 1;
        i.ProcessMemoryLimit = memory;
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            &i as *const _ as *const _,
            std::mem::size_of_val(&i) as u32,
        )
        .ok()?;
        AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())).ok()?;
        Some(job)
    }
}

/// A top-down 32-bit bitmap selected into a memory DC.
pub struct Canvas {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub w: i32,
    pub h: i32,
    bits: *mut u32,
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Option<Canvas> {
        if w <= 0 || h <= 0 || w as i64 * h as i64 > 200_000_000 {
            return None;
        }
        // SAFETY: the section is owned by the canvas; `bits` stays valid until the bitmap is deleted
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return None;
            }
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let old = SelectObject(dc, bmp.into());
            Some(Canvas {
                dc,
                bmp,
                old,
                w,
                h,
                bits: bits as *mut u32,
            })
        }
    }
    /// Premultiplied ARGB pixels, row by row.
    pub fn px(&mut self) -> &mut [u32] {
        // SAFETY: the section has exactly w * h pixels; GDI is flushed before direct access
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.w as usize * self.h as usize)
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: objects created in `new`
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Font(pub HFONT);
impl Font {
    pub fn new(px: i32, weight: i32) -> Font {
        // SAFETY: plain GDI font creation
        Font(unsafe {
            CreateFontW(
                -px,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                w!("Segoe UI"),
            )
        })
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: created in `new`; not selected anywhere any more
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}
pub fn measure(dc: HDC, f: &Font, t: &[u16]) -> (i32, i32) {
    let mut s = SIZE::default();
    // SAFETY: valid DC and font
    unsafe {
        let old = SelectObject(dc, f.0.into());
        let _ = GetTextExtentPoint32W(dc, t, &mut s);
        SelectObject(dc, old);
    }
    (s.cx, s.cy)
}
pub fn write(dc: HDC, f: &Font, x: i32, y: i32, t: &[u16], rgb: u32) {
    // SAFETY: valid DC and font
    unsafe {
        let old = SelectObject(dc, f.0.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(
            dc,
            windows::Win32::Foundation::COLORREF(
                (rgb & 0xff) << 16 | rgb & 0xff00 | (rgb >> 16) & 0xff,
            ),
        );
        let _ = TextOutW(dc, x, y, t);
        SelectObject(dc, old);
    }
}

/// One line of text as a coverage mask (width, height, one byte per pixel).
pub fn text_mask(text: &str, px: u32) -> Option<(u32, u32, Vec<u8>)> {
    let t: Vec<u16> = text.encode_utf16().collect();
    let f = Font::new(px as i32, 600);
    let probe = Canvas::new(1, 1)?;
    let (w, h) = measure(probe.dc, &f, &t);
    let mut c = Canvas::new(w.min(16_384) + 2, h)?;
    write(c.dc, &f, 1, 0, &t, 0xffffff);
    let (w, h) = (c.w as u32, c.h as u32);
    Some((w, h, c.px().iter().map(|p| (p >> 8) as u8).collect()))
}
