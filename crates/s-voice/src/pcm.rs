//! PCM helpers. Audio stays in memory: these functions take and return buffers and nothing else.
//! Recognisers expect 16 kHz mono f32 in [-1, 1].

/// Longest piece handed to Whisper at once (its window is 30 s; anything longer would be cut off silently).
pub const WINDOW_S: usize = 28;

/// Split speech into recogniser windows, each cut at the quietest 100 ms of the window's last 5 seconds.
pub fn windows(x: &[f32]) -> Vec<&[f32]> {
    let rate = STT_RATE as usize;
    let (max, step) = (WINDOW_S * rate, rate / 10);
    let mut out = Vec::new();
    let mut rest = x;
    while rest.len() > max {
        let cut = (max - 5 * rate..max - step)
            .step_by(step)
            .min_by(|a, b| level_db(&rest[*a..a + step]).total_cmp(&level_db(&rest[*b..b + step])))
            .map_or(max, |a| a + step / 2);
        let (head, tail) = rest.split_at(cut);
        out.push(head);
        rest = tail;
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

pub const STT_RATE: u32 = 16_000;

/// Interleaved device frames (16-bit int, 24-bit int in 32-bit, 32-bit float) → mono f32 appended to `out`.
pub fn to_mono(data: &[u8], channels: u16, bits: u16, float: bool, out: &mut Vec<f32>) {
    let ch = channels.max(1) as usize;
    match (bits, float) {
        (32, true) => {
            for frame in data.chunks_exact(4 * ch) {
                let mut s = 0.0f32;
                for c in frame.as_chunks::<4>().0 {
                    s += f32::from_le_bytes(*c);
                }
                out.push((s / ch as f32).clamp(-1.0, 1.0));
            }
        }
        (16, false) => {
            for frame in data.chunks_exact(2 * ch) {
                let mut s = 0.0f32;
                for c in frame.as_chunks::<2>().0 {
                    s += i16::from_le_bytes(*c) as f32 / 32768.0;
                }
                out.push(s / ch as f32);
            }
        }
        (32, false) => {
            for frame in data.chunks_exact(4 * ch) {
                let mut s = 0.0f32;
                for c in frame.as_chunks::<4>().0 {
                    s += i32::from_le_bytes(*c) as f32 / 2_147_483_648.0;
                }
                out.push(s / ch as f32);
            }
        }
        (24, false) => {
            for frame in data.chunks_exact(3 * ch) {
                let mut s = 0.0f32;
                for c in frame.as_chunks::<3>().0 {
                    let v = i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8;
                    s += v as f32 / 8_388_608.0;
                }
                out.push(s / ch as f32);
            }
        }
        _ => {}
    }
}

/// Streaming linear resampler to 16 kHz (speech band; good enough for recognisers, keeps state across blocks).
pub struct Resampler {
    from: u32,
    pos: f64,
    last: f32,
}

impl Resampler {
    pub fn new(from: u32) -> Resampler {
        Resampler {
            from: from.max(1),
            pos: 0.0,
            last: 0.0,
        }
    }
    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if self.from == STT_RATE {
            out.extend_from_slice(input);
            return;
        }
        let step = self.from as f64 / STT_RATE as f64;
        // positions are relative to `input`, with index -1 = the previous block's last sample
        if input.is_empty() {
            return;
        }
        // interpolate only where both neighbours are known; the rest waits for the next block
        while self.pos < input.len() as f64 - 1.0 {
            let i = self.pos.floor() as isize;
            let frac = (self.pos - i as f64) as f32;
            let a = if i < 0 { self.last } else { input[i as usize] };
            let b = input[(i + 1) as usize];
            out.push(a + (b - a) * frac);
            self.pos += step;
        }
        self.pos -= input.len() as f64;
        if let Some(&l) = input.last() {
            self.last = l;
        }
    }
}

/// RMS level in dBFS (−100 for silence).
pub fn level_db(x: &[f32]) -> f32 {
    if x.is_empty() {
        return -100.0;
    }
    let e = x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32;
    if e <= 1e-10 {
        -100.0
    } else {
        (10.0 * e.log10()).max(-100.0)
    }
}

/// Peak-per-bucket envelope for the live waveform (real microphone data only; `n` points in 0 … 1).
pub fn envelope(x: &[f32], n: usize) -> Vec<f32> {
    if n == 0 || x.is_empty() {
        return vec![0.0; n];
    }
    let size = x.len().div_ceil(n).max(1);
    let mut v: Vec<f32> = x
        .chunks(size)
        .map(|c| c.iter().fold(0.0f32, |m, s| m.max(s.abs())).min(1.0))
        .collect();
    v.resize(n, 0.0);
    v
}

/// Simple energy speech gate used only as a guard (no-speech timeout, level meter). Real end-of-speech detection
/// is Silero VAD in the worker.
pub fn is_speech(db: f32, floor_db: f32) -> bool {
    db > floor_db + 12.0 && db > -50.0
}

/// Overwrite a buffer before dropping it (audio never lingers in freed memory longer than needed).
pub fn wipe(buf: &mut Vec<f32>) {
    for v in buf.iter_mut() {
        *v = 0.0;
    }
    std::hint::black_box(&buf);
    buf.clear();
    buf.shrink_to_fit();
}
