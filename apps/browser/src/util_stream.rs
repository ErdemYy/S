//! IStream helpers (favicons, page captures, embedded interface files).
use windows::Win32::System::Com::{IStream, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::SHCreateMemStream;

/// Reads a stream from the start, at most `max` bytes (more → `None`).
pub fn read_all(s: &IStream, max: usize) -> Option<Vec<u8>> {
    unsafe {
        s.Seek(0, STREAM_SEEK_SET, None).ok()?;
        let mut out = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut n = 0u32;
            let hr = s.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut n));
            if hr.is_err() {
                return None;
            }
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.len() > max {
                return None;
            }
        }
        Some(out)
    }
}

pub fn mem_stream(bytes: &[u8]) -> Option<IStream> {
    unsafe { SHCreateMemStream(Some(bytes)) }
}
