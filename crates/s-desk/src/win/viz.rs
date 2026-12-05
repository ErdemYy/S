//! Opt-in visualizer capture: WASAPI *loopback* of the default render endpoint (what the speakers play — never a
//! microphone). Blocks are analysed in memory by `dsp::Analyzer` and dropped; nothing is written anywhere. While the
//! output is silent Windows delivers no packets: the bars fall to rest, one silent frame is sent and the thread
//! sends nothing more until sound returns. The thread exists only while the shell keeps the visualizer on (Island
//! visible, not suppressed, media playing, user consent).
use crate::dsp::{Analyzer, to_mono};
use crate::model::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVEFORMATEX,
    WAVEFORMATEXTENSIBLE, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows_core::GUID;

const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;
const SUBTYPE_FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
const FRAME: Duration = Duration::from_millis(33);

pub struct Viz {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Viz {
    pub fn start(sink: Sink) -> Viz {
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let thread = std::thread::Builder::new()
            .name("s-desk-viz".into())
            .spawn(move || {
                if run(&s, &sink).is_err() && !s.load(Ordering::SeqCst) {
                    sink(DeskEvent::VizStopped);
                }
            })
            .ok();
        Viz { stop, thread }
    }
    pub fn running(&self) -> bool {
        self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Fmt {
    channels: u16,
    bits: u16,
    float: bool,
    rate: u32,
    block: usize,
}

unsafe fn format(p: *const WAVEFORMATEX) -> Fmt {
    unsafe {
        let w = &*p;
        let float = match w.wFormatTag {
            WAVE_FORMAT_IEEE_FLOAT => true,
            WAVE_FORMAT_EXTENSIBLE => {
                let x = &*(p as *const WAVEFORMATEXTENSIBLE);
                let sub = std::ptr::addr_of!(x.SubFormat).read_unaligned();
                sub == SUBTYPE_FLOAT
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

fn run(stop: &AtomicBool, sink: &Sink) -> windows_core::Result<()> {
    let _com = super::Com::mta();
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
        let pf = client.GetMixFormat()?;
        let fmt = format(pf);
        // 200 ms shared-mode loopback buffer; polled every 10 ms
        let r = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            2_000_000,
            0,
            pf,
            None,
        );
        CoTaskMemFree(Some(pf as *const _));
        r?;
        let cap: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut an = Analyzer::new(fmt.rate);
        let mut mono = Vec::with_capacity(4096);
        let mut last = Instant::now();
        let mut was_silent = false;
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
                let bytes = frames as usize * fmt.block;
                if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                    mono.clear();
                    mono.resize(frames as usize, 0.0);
                } else {
                    let slice = std::slice::from_raw_parts(data, bytes);
                    to_mono(slice, fmt.channels, fmt.bits, fmt.float, &mut mono);
                }
                cap.ReleaseBuffer(frames)?;
                an.push(&mono);
            }
            let dt = last.elapsed();
            if dt >= FRAME {
                last = Instant::now();
                let f = an.frame(dt.as_secs_f32());
                if !(f.silent && was_silent) {
                    sink(DeskEvent::Viz(VizFrame {
                        silent: f.silent,
                        bands: f.bands,
                        peaks: f.peaks,
                        wave: f.wave,
                        level: f.level,
                    }));
                }
                was_silent = f.silent;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = client.Stop();
        an.reset();
    }
    Ok(())
}
