//! Playback of synthesised speech through WASAPI shared mode on the default output, with Windows' own sample-rate
//! conversion. Stoppable at any moment; nothing is written anywhere.
use super::Com;
use crate::wav::Wav;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient, IAudioRenderClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Played {
    Finished,
    Stopped,
    Failed,
}

/// Play `w` to the end or until `stop` is set. `on_first` is called when the first buffer is handed to Windows
/// (the "first audio" moment).
pub fn play(w: &Wav, stop: &Arc<AtomicBool>, on_first: &mut dyn FnMut(Instant)) -> Played {
    let _com = Com::mta();
    match run(w, stop, on_first) {
        Ok(true) => Played::Finished,
        Ok(false) => Played::Stopped,
        Err(_) => Played::Failed,
    }
}

fn run(
    w: &Wav,
    stop: &AtomicBool,
    on_first: &mut dyn FnMut(Instant),
) -> windows_core::Result<bool> {
    let block = (w.channels as usize) * (w.bits as usize / 8);
    if block == 0 || w.float && w.bits != 32 {
        return Ok(false);
    }
    let fmt = WAVEFORMATEX {
        wFormatTag: if w.float { 3 } else { 1 },
        nChannels: w.channels,
        nSamplesPerSec: w.rate,
        nAvgBytesPerSec: w.rate * block as u32,
        nBlockAlign: block as u16,
        wBitsPerSample: w.bits,
        cbSize: 0,
    };
    // SAFETY: documented WASAPI render sequence on this thread; each GetBuffer is matched by ReleaseBuffer
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            2_000_000,
            0,
            &fmt,
            None,
        )?;
        let cap = client.GetBufferSize()?;
        let render: IAudioRenderClient = client.GetService()?;
        let frames_total = w.data.len() / block;
        let mut pos = 0usize;
        let mut started = false;
        let res = (|| -> windows_core::Result<bool> {
            while pos < frames_total {
                if stop.load(Ordering::SeqCst) {
                    return Ok(false);
                }
                let free = cap - client.GetCurrentPadding()?;
                let n = (free as usize).min(frames_total - pos);
                if n > 0 {
                    let p = render.GetBuffer(n as u32)?;
                    std::ptr::copy_nonoverlapping(w.data.as_ptr().add(pos * block), p, n * block);
                    render.ReleaseBuffer(n as u32, 0)?;
                    pos += n;
                    if !started {
                        client.Start()?;
                        started = true;
                        on_first(Instant::now());
                    }
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            // let the queued audio drain
            while client.GetCurrentPadding()? > 0 {
                if stop.load(Ordering::SeqCst) {
                    return Ok(false);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(true)
        })();
        let _ = client.Stop();
        res
    }
}
