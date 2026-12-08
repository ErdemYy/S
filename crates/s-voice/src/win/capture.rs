//! WASAPI shared-mode microphone capture (never loopback — the music visualizer's output capture is a different
//! thing in `s-desk`). The stream exists only between `start` and `stop`; samples go to the sink in memory and
//! are dropped. Windows' privacy refusal, device removal and missing devices are reported as such.
use super::Com;
use crate::pcm;
use crate::source::{Blocker, Capture, End, Event, Sink};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AudioCategory_Communications,
    AudioClientProperties, IAudioCaptureClient, IAudioClient, IAudioClient2, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eCapture, eCommunications, eConsole,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows_core::{GUID, HSTRING, Interface};

const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
const SUBTYPE_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);

const E_ACCESSDENIED: i32 = 0x8007_0005u32 as i32;
const E_NOTFOUND: i32 = 0x8007_0490u32 as i32;
const AUDCLNT_E_DEVICE_INVALIDATED: i32 = 0x8889_0004u32 as i32;
const AUDCLNT_E_DEVICE_IN_USE: i32 = 0x8889_000Au32 as i32;

fn end_of(e: &windows_core::Error) -> End {
    match e.code().0 {
        E_ACCESSDENIED => End::PermissionDenied,
        AUDCLNT_E_DEVICE_INVALIDATED => End::DeviceLost,
        E_NOTFOUND => End::NoDevice,
        AUDCLNT_E_DEVICE_IN_USE => End::Failed,
        _ => End::Failed,
    }
}

/// Open the microphone (`device` = endpoint id, `None` = Windows' default) and stream until stopped.
///
/// `duck`: open it as a communications stream. Windows itself then lowers other apps according to the user's own
/// choice (Sound › Communications) and puts them back when the stream closes — also if S crashes. S never touches
/// another app's volume.
pub fn start(device: Option<String>, duck: bool, sink: Sink) -> Capture {
    let stop = Arc::new(AtomicBool::new(false));
    let s = stop.clone();
    let thread = std::thread::Builder::new()
        .name("s-voice-mic".into())
        .spawn(move || {
            let end = match run(device.as_deref(), duck, &s, &sink) {
                Ok(()) => End::Stopped,
                Err(e) if s.load(Ordering::SeqCst) => {
                    let _ = e;
                    End::Stopped
                }
                Err(e) => end_of(&e),
            };
            sink(Event::Ended(end));
        })
        .ok();
    Capture { stop, thread }
}

struct Fmt {
    channels: u16,
    bits: u16,
    float: bool,
    rate: u32,
    block: usize,
}

/// SAFETY: `p` must point to a valid WAVEFORMATEX (from GetMixFormat).
unsafe fn format(p: *const WAVEFORMATEX) -> Fmt {
    unsafe {
        let w = std::ptr::read_unaligned(p);
        let float = match w.wFormatTag {
            WAVE_FORMAT_IEEE_FLOAT => true,
            WAVE_FORMAT_EXTENSIBLE => {
                let x = p as *const WAVEFORMATEXTENSIBLE;
                std::ptr::addr_of!((*x).SubFormat).read_unaligned() == SUBTYPE_FLOAT
            }
            _ => false,
        };
        Fmt {
            channels: w.nChannels,
            bits: w.wBitsPerSample,
            float,
            rate: w.nSamplesPerSec,
            block: w.nBlockAlign as usize,
        }
    }
}

fn run(
    device: Option<&str>,
    duck: bool,
    stop: &AtomicBool,
    sink: &Sink,
) -> windows_core::Result<()> {
    let _com = Com::mta();
    // SAFETY: documented WASAPI sequence on this thread; buffers are released before the next read
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let dev = match device {
            Some(id) => en.GetDevice(&HSTRING::from(id))?,
            None => {
                en.GetDefaultAudioEndpoint(eCapture, if duck { eCommunications } else { eConsole })?
            }
        };
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
        if duck && let Ok(c2) = client.cast::<IAudioClient2>() {
            let p = AudioClientProperties {
                cbSize: std::mem::size_of::<AudioClientProperties>() as u32,
                eCategory: AudioCategory_Communications,
                ..Default::default()
            };
            // a driver that refuses the category still records; only the ducking is missing then
            let _ = c2.SetClientProperties(&p);
        }
        let pf = client.GetMixFormat()?;
        let fmt = format(pf);
        // 100 ms shared buffer, polled every 10 ms
        let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, pf, None);
        CoTaskMemFree(Some(pf as *const _));
        r?;
        let cap: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        sink(Event::Started {
            rate: fmt.rate,
            synthetic: false,
        });
        let mut rs = pcm::Resampler::new(fmt.rate);
        let mut blocker = Blocker::new();
        let mut mono = Vec::with_capacity(4096);
        let mut x16 = Vec::with_capacity(4096);
        let res = (|| -> windows_core::Result<()> {
            while !stop.load(Ordering::SeqCst) {
                loop {
                    let n = cap.GetNextPacketSize()?;
                    if n == 0 {
                        break;
                    }
                    let mut data: *mut u8 = std::ptr::null_mut();
                    let mut frames = 0u32;
                    let mut flags = 0u32;
                    cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                    mono.clear();
                    if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                        mono.resize(frames as usize, 0.0);
                    } else {
                        let bytes = frames as usize * fmt.block;
                        let slice = std::slice::from_raw_parts(data, bytes);
                        pcm::to_mono(slice, fmt.channels, fmt.bits, fmt.float, &mut mono);
                    }
                    cap.ReleaseBuffer(frames)?;
                    x16.clear();
                    rs.push(&mono, &mut x16);
                    blocker.push(&x16, sink);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(())
        })();
        let _ = client.Stop();
        blocker.clear();
        pcm::wipe(&mut mono);
        pcm::wipe(&mut x16);
        res
    }
}
