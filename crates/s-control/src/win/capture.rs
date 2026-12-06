//! Clipboard (text, on explicit request only) and user-triggered quick capture of one display (GDI BitBlt) or one
//! window (PrintWindow). Pixels stay in memory: PNG through WIC for the save dialog, CF_DIB + "PNG" for the
//! clipboard. Content a window protects with `SetWindowDisplayAffinity` stays black — S does not work around it.
//! Nothing is captured in the background and nothing is written anywhere S was not told to.
use super::{Com, wide};
use crate::action::CaptureTarget;
use crate::error::CtlError;
use crate::model::parse_win_key;
use std::ffi::c_void;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
    CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HBITMAP, HDC,
    ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA,
    IWICImagingFactory, WICBitmapEncoderNoCache,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, GetHGlobalFromStream};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
use windows::core::PCWSTR;

const CF_UNICODETEXT: u32 = 13;
const CF_DIB: u32 = 8;
const MAX_READ: usize = 64 * 1024;
const PW_RENDERFULLCONTENT: u32 = 2;

struct Clip;
impl Clip {
    fn open() -> Result<Clip, CtlError> {
        for _ in 0..8 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Ok(Clip);
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        Err(CtlError::Failed("ctl.r.clipboardBusy".into()))
    }
}
impl Drop for Clip {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn global(bytes: &[u8]) -> Result<HGLOBAL, CtlError> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len())
            .map_err(|_| CtlError::Failed("ctl.r.failed".into()))?;
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() {
            let _ = GlobalFree(Some(h));
            return Err(CtlError::Failed("ctl.r.failed".into()));
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(h);
        Ok(h)
    }
}

fn set(format: u32, bytes: &[u8]) -> Result<(), CtlError> {
    let h = global(bytes)?;
    // on success the clipboard owns the memory
    if unsafe { SetClipboardData(format, Some(HANDLE(h.0))) }.is_err() {
        let _ = unsafe { GlobalFree(Some(h)) };
        return Err(CtlError::Failed("ctl.r.clipboardFailed".into()));
    }
    Ok(())
}

pub fn clipboard_read() -> Result<Option<String>, CtlError> {
    let _c = Clip::open()?;
    unsafe {
        if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
            return Ok(None);
        }
        let h = GetClipboardData(CF_UNICODETEXT)
            .map_err(|_| CtlError::Failed("ctl.r.clipboardFailed".into()))?;
        let g = HGLOBAL(h.0);
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return Ok(None);
        }
        let max = (GlobalSize(g) / 2).min(MAX_READ);
        let s = std::slice::from_raw_parts(p, max);
        let n = s.iter().position(|c| *c == 0).unwrap_or(max);
        let text = String::from_utf16_lossy(&s[..n]);
        let _ = GlobalUnlock(g);
        Ok(Some(text))
    }
}

pub fn clipboard_write(text: &str) -> Result<(), CtlError> {
    let mut w: Vec<u16> = text.encode_utf16().collect();
    w.push(0);
    let bytes: Vec<u8> = w.iter().flat_map(|c| c.to_le_bytes()).collect();
    let _c = Clip::open()?;
    unsafe { EmptyClipboard() }.map_err(|_| CtlError::Failed("ctl.r.clipboardFailed".into()))?;
    set(CF_UNICODETEXT, &bytes)
}

/// Top-down BGRA pixels.
struct Shot {
    w: i32,
    h: i32,
    bgra: Vec<u8>,
}

fn read_bitmap(dc: HDC, bmp: HBITMAP, w: i32, h: i32) -> Option<Vec<u8>> {
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let n = unsafe {
        GetDIBits(
            dc,
            bmp,
            0,
            h as u32,
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut bi,
            DIB_RGB_COLORS,
        )
    };
    if n == 0 {
        return None;
    }
    // GDI leaves alpha undefined: make the image opaque
    for px in buf.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    Some(buf)
}

fn grab(target: &CaptureTarget) -> Result<Shot, CtlError> {
    let fail = || CtlError::Failed("ctl.r.captureFailed".into());
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let (x, y, w, h, hwnd) = match target {
            CaptureTarget::Display { display } => {
                let d = super::display::displays();
                let _ = d
                    .list
                    .iter()
                    .find(|m| &m.key == display)
                    .ok_or(CtlError::NotFound)?;
                let m = s_window::monitors()
                    .into_iter()
                    .find(|m| &m.key == display)
                    .ok_or(CtlError::NotFound)?;
                (m.bounds.x, m.bounds.y, m.bounds.w, m.bounds.h, None)
            }
            CaptureTarget::Window { window } => {
                let k = parse_win_key(window).ok_or(CtlError::Invalid("window".into()))?;
                super::wnd::fingerprint(&k)?;
                let hw = HWND(k.hwnd as *mut _);
                let mut r = Default::default();
                GetWindowRect(hw, &mut r).map_err(|_| fail())?;
                let r: windows::Win32::Foundation::RECT = r;
                (0, 0, r.right - r.left, r.bottom - r.top, Some(hw))
            }
        };
        if w <= 0 || h <= 0 || w > 16384 || h > 16384 {
            ReleaseDC(None, screen);
            let _ = DeleteDC(mem);
            return Err(fail());
        }
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let ok = match hwnd {
            None => BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_ok(),
            Some(hw) => PrintWindow(hw, mem, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool(),
        };
        SelectObject(mem, old);
        let px = if ok {
            read_bitmap(mem, bmp, w, h)
        } else {
            None
        };
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        px.map(|bgra| Shot { w, h, bgra }).ok_or_else(fail)
    }
}

fn png(s: &Shot) -> Result<Vec<u8>, CtlError> {
    let fail = || CtlError::Failed("ctl.r.captureFailed".into());
    let _com = Com::mta();
    unsafe {
        let f: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|_| fail())?;
        let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true).map_err(|_| fail())?;
        let enc = f
            .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())
            .map_err(|_| fail())?;
        enc.Initialize(&stream, WICBitmapEncoderNoCache)
            .map_err(|_| fail())?;
        let mut frame = None;
        enc.CreateNewFrame(&mut frame, std::ptr::null_mut())
            .map_err(|_| fail())?;
        let frame = frame.ok_or_else(fail)?;
        frame.Initialize(None).map_err(|_| fail())?;
        frame.SetSize(s.w as u32, s.h as u32).map_err(|_| fail())?;
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut fmt).map_err(|_| fail())?;
        frame
            .WritePixels(s.h as u32, (s.w * 4) as u32, &s.bgra)
            .map_err(|_| fail())?;
        frame.Commit().map_err(|_| fail())?;
        enc.Commit().map_err(|_| fail())?;
        let hg = GetHGlobalFromStream(&stream).map_err(|_| fail())?;
        let p = GlobalLock(hg) as *const u8;
        if p.is_null() {
            return Err(fail());
        }
        // the stream may be larger than the data written: use the stream position
        let mut pos = 0u64;
        stream
            .Seek(
                0,
                windows::Win32::System::Com::STREAM_SEEK_CUR,
                Some(&mut pos),
            )
            .map_err(|_| fail())?;
        let n = (pos as usize).min(GlobalSize(hg));
        let out = std::slice::from_raw_parts(p, n).to_vec();
        let _ = GlobalUnlock(hg);
        Ok(out)
    }
}

pub fn capture(target: &CaptureTarget) -> Result<Vec<u8>, CtlError> {
    png(&grab(target)?)
}

pub fn capture_to_clipboard(target: &CaptureTarget) -> Result<(), CtlError> {
    let s = grab(target)?;
    let encoded = png(&s).ok();
    // CF_DIB: header + bottom-up rows
    let mut dib = Vec::with_capacity(40 + s.bgra.len());
    let hdr = BITMAPINFOHEADER {
        biSize: 40,
        biWidth: s.w,
        biHeight: s.h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: (s.w * s.h * 4) as u32,
        ..Default::default()
    };
    dib.extend_from_slice(unsafe { std::slice::from_raw_parts(&hdr as *const _ as *const u8, 40) });
    let row = (s.w * 4) as usize;
    for r in (0..s.h as usize).rev() {
        dib.extend_from_slice(&s.bgra[r * row..(r + 1) * row]);
    }
    let _c = Clip::open()?;
    unsafe { EmptyClipboard() }.map_err(|_| CtlError::Failed("ctl.r.clipboardFailed".into()))?;
    set(CF_DIB, &dib)?;
    if let Some(p) = encoded {
        let fmt = unsafe { RegisterClipboardFormatW(PCWSTR(wide("PNG").as_ptr())) };
        if fmt != 0 {
            let _ = set(fmt, &p);
        }
    }
    Ok(())
}
