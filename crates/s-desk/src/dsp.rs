//! Visualizer analysis (pure, platform-independent). Short blocks of the system output (loopback) are analysed in
//! memory and dropped: Hann window → radix-2 FFT → log-spaced frequency bands in dB → attack/release smoothing →
//! falling peaks. Nothing is recorded, stored or sent anywhere; there is no DSP *equaliser* (no audio is changed).

/// In-place iterative radix-2 FFT. `re.len()` must be a power of two.
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
        }
        len <<= 1;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// 0–255 per band, low → high frequency
    pub bands: Vec<u8>,
    /// falling peak per band, 0–255
    pub peaks: Vec<u8>,
    /// mono waveform, 48 points, −127…127
    pub wave: Vec<i8>,
    /// smoothed overall level 0–255
    pub level: u8,
    /// no signal (all bands at rest): the UI stops animating
    pub silent: bool,
}

pub struct Analyzer {
    n: usize,
    rate: u32,
    window: Vec<f32>,
    ring: Vec<f32>,
    pos: usize,
    filled: usize,
    edges: Vec<(usize, usize)>,
    smooth: Vec<f32>,
    peaks: Vec<f32>,
    level: f32,
    re: Vec<f32>,
    im: Vec<f32>,
}

pub const FFT_N: usize = 1024;
pub const BANDS: usize = 32;
const DB_FLOOR: f32 = -70.0;
const DB_CEIL: f32 = -10.0;
const LO_HZ: f32 = 45.0;
const HI_HZ: f32 = 14_000.0;

impl Analyzer {
    pub fn new(rate: u32) -> Self {
        let n = FFT_N;
        let window = (0..n)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (n - 1) as f32).cos())
            .collect();
        let rate = rate.clamp(8000, 384_000);
        let bin_hz = rate as f32 / n as f32;
        let max_bin = n / 2 - 1;
        let mut edges = Vec::with_capacity(BANDS);
        let mut prev_hi = 1usize;
        for b in 0..BANDS {
            let f0 = LO_HZ * (HI_HZ / LO_HZ).powf(b as f32 / BANDS as f32);
            let f1 = LO_HZ * (HI_HZ / LO_HZ).powf((b + 1) as f32 / BANDS as f32);
            let lo = ((f0 / bin_hz).floor() as usize)
                .clamp(1, max_bin)
                .max(prev_hi.min(max_bin));
            let hi = ((f1 / bin_hz).ceil() as usize).clamp(lo + 1, max_bin + 1);
            edges.push((lo, hi));
            prev_hi = hi;
        }
        Analyzer {
            n,
            rate,
            window,
            ring: vec![0.0; n],
            pos: 0,
            filled: 0,
            edges,
            smooth: vec![0.0; BANDS],
            peaks: vec![0.0; BANDS],
            level: 0.0,
            re: vec![0.0; n],
            im: vec![0.0; n],
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Centre frequency (Hz) of a band, for tests and labels.
    pub fn band_hz(&self, b: usize) -> (f32, f32) {
        let bin_hz = self.rate as f32 / self.n as f32;
        let (lo, hi) = self.edges[b];
        (lo as f32 * bin_hz, hi as f32 * bin_hz)
    }

    /// Feed mono samples (−1…1). Only the newest `FFT_N` samples are kept.
    pub fn push(&mut self, mono: &[f32]) {
        for &s in mono {
            self.ring[self.pos] = if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            self.pos = (self.pos + 1) % self.n;
        }
        self.filled = (self.filled + mono.len()).min(self.n);
    }

    /// Forget all audio (used when capture stops or the device changes).
    pub fn reset(&mut self) {
        self.ring.iter_mut().for_each(|x| *x = 0.0);
        self.filled = 0;
        self.smooth.iter_mut().for_each(|x| *x = 0.0);
        self.peaks.iter_mut().for_each(|x| *x = 0.0);
        self.level = 0.0;
    }

    /// Analyse the newest block. `dt` = seconds since the previous frame (drives release and peak fall).
    pub fn frame(&mut self, dt: f32) -> Frame {
        let n = self.n;
        let dt = dt.clamp(0.001, 0.5);
        for i in 0..n {
            let s = self.ring[(self.pos + i) % n];
            self.re[i] = s * self.window[i];
            self.im[i] = 0.0;
        }
        fft(&mut self.re, &mut self.im);
        // Hann coherent gain 0.5 → a full-scale sine reads ≈ 0 dB
        let norm = 2.0 / (n as f32 * 0.5);
        let attack = 1.0 - (-dt / 0.025).exp();
        let release = 1.0 - (-dt / 0.180).exp();
        let mut sum = 0.0f32;
        for (b, &(lo, hi)) in self.edges.iter().enumerate() {
            let mut m = 0.0f32;
            for k in lo..hi {
                m = m.max((self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt() * norm);
            }
            let db = 20.0 * (m + 1e-9).log10();
            let v = ((db - DB_FLOOR) / (DB_CEIL - DB_FLOOR)).clamp(0.0, 1.0);
            let s = &mut self.smooth[b];
            *s += (v - *s) * if v > *s { attack } else { release };
            if *s < 0.004 {
                *s = 0.0;
            }
            let p = &mut self.peaks[b];
            *p = (*p - 0.9 * dt).max(*s);
            sum += *s;
        }
        let mut rms = 0.0f32;
        for i in 0..n {
            let s = self.ring[(self.pos + i) % n];
            rms += s * s;
        }
        let rms = (rms / n as f32).sqrt();
        let lv = ((20.0 * (rms + 1e-9).log10() - DB_FLOOR) / (DB_CEIL - DB_FLOOR)).clamp(0.0, 1.0);
        self.level += (lv - self.level) * if lv > self.level { attack } else { release };
        if self.level < 0.004 {
            self.level = 0.0;
        }
        let step = n / 48;
        let wave = (0..48)
            .map(|i| (self.ring[(self.pos + i * step) % n] * 127.0).round() as i8)
            .collect();
        let q = |x: f32| (x * 255.0).round().clamp(0.0, 255.0) as u8;
        Frame {
            bands: self.smooth.iter().map(|x| q(*x)).collect(),
            peaks: self.peaks.iter().map(|x| q(*x)).collect(),
            wave,
            level: q(self.level),
            silent: sum == 0.0 && self.peaks.iter().all(|p| *p <= 0.0),
        }
    }
}

/// Interleaved PCM → mono f32. `bits` 32 = IEEE float, 16 / 24 / 32 integer otherwise (`float == false`).
pub fn to_mono(data: &[u8], channels: u16, bits: u16, float: bool, out: &mut Vec<f32>) {
    out.clear();
    let ch = channels.max(1) as usize;
    let bps = (bits / 8) as usize;
    if bps == 0 || data.len() < ch * bps {
        return;
    }
    let frames = data.len() / (ch * bps);
    for f in 0..frames {
        let mut acc = 0.0f32;
        for c in 0..ch {
            let o = (f * ch + c) * bps;
            let b = &data[o..o + bps];
            acc += match (bps, float) {
                (4, true) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                (2, false) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
                (3, false) => {
                    (((b[2] as i32) << 24 | (b[1] as i32) << 16 | (b[0] as i32) << 8) >> 8) as f32
                        / 8_388_608.0
                }
                (4, false) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
                _ => 0.0,
            };
        }
        out.push(acc / ch as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, rate: u32, n: usize, amp: f32) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin())
            .collect()
    }

    fn settle(a: &mut Analyzer, sig: &[f32]) -> Frame {
        let mut f = a.frame(0.033);
        for chunk in sig.chunks(1600) {
            a.push(chunk);
            f = a.frame(0.033);
        }
        f
    }

    fn argmax(v: &[u8]) -> usize {
        v.iter().enumerate().max_by_key(|(_, x)| **x).unwrap().0
    }

    #[test]
    fn fft_matches_a_known_bin() {
        let n = 64;
        let mut re: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * 5.0 * i as f32 / n as f32).cos())
            .collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        let mag: Vec<f32> = (0..n)
            .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
            .collect();
        assert!((mag[5] - n as f32 / 2.0).abs() < 1e-3);
        assert!((mag[59] - n as f32 / 2.0).abs() < 1e-3);
        assert!(
            mag.iter()
                .enumerate()
                .all(|(k, m)| k == 5 || k == 59 || *m < 1e-3)
        );
    }

    #[test]
    fn sine_lands_in_its_band() {
        for (hz, rate) in [
            (1000.0, 48_000),
            (100.0, 48_000),
            (5000.0, 44_100),
            (220.0, 44_100),
        ] {
            let mut a = Analyzer::new(rate);
            let f = settle(&mut a, &sine(hz, rate, rate as usize, 0.5));
            let b = argmax(&f.bands);
            let (lo, hi) = a.band_hz(b);
            assert!(
                lo - 50.0 <= hz && hz <= hi + 50.0,
                "{hz} Hz → band {b} [{lo}, {hi}]"
            );
            assert!(f.bands[b] > 180, "{hz} Hz strong: {}", f.bands[b]);
            assert!(!f.silent);
            // far bands stay low (no random motion)
            let far = if b > 16 { 0 } else { BANDS - 1 };
            assert!(
                f.bands[far] < 60,
                "{hz} Hz: far band {far} = {}",
                f.bands[far]
            );
        }
    }

    #[test]
    fn louder_reads_higher_and_silence_rests() {
        let mut a = Analyzer::new(48_000);
        let loud = settle(&mut a, &sine(440.0, 48_000, 24_000, 0.8));
        let mut b = Analyzer::new(48_000);
        let quiet = settle(&mut b, &sine(440.0, 48_000, 24_000, 0.02));
        assert!(loud.bands[argmax(&loud.bands)] > quiet.bands[argmax(&quiet.bands)]);
        assert!(loud.level > quiet.level);
        // music stops: values fall monotonically to rest, then `silent`
        let mut prev = loud.bands.iter().map(|x| *x as u32).sum::<u32>();
        let zeros = vec![0.0; 1600];
        let mut rest = false;
        for _ in 0..120 {
            a.push(&zeros);
            let f = a.frame(0.033);
            let s = f.bands.iter().map(|x| *x as u32).sum::<u32>();
            assert!(s <= prev, "no rebound after the music stops");
            prev = s;
            if f.silent {
                rest = true;
                assert!(f.bands.iter().all(|x| *x == 0) && f.level == 0);
                break;
            }
        }
        assert!(rest, "reaches the resting state");
        // a fresh analyzer with no input is silent from the start
        assert!(Analyzer::new(48_000).frame(0.033).silent);
    }

    #[test]
    fn peaks_fall_slower_than_bars() {
        let mut a = Analyzer::new(48_000);
        settle(&mut a, &sine(1000.0, 48_000, 24_000, 0.7));
        a.push(&vec![0.0; 1024]);
        let f = a.frame(0.1);
        let b = argmax(&f.peaks);
        assert!(f.peaks[b] >= f.bands[b]);
    }

    #[test]
    fn pcm_formats_to_mono() {
        let mut out = Vec::new();
        // stereo f32: (1, -1) → 0 ; (0.5, 0.5) → 0.5
        let mut d = Vec::new();
        for v in [1.0f32, -1.0, 0.5, 0.5] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        to_mono(&d, 2, 32, true, &mut out);
        assert_eq!(out, vec![0.0, 0.5]);
        // mono i16
        let d: Vec<u8> = [16384i16, -32768]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        to_mono(&d, 1, 16, false, &mut out);
        assert_eq!(out, vec![0.5, -1.0]);
        // 24-bit
        let d = [0x00, 0x00, 0x40];
        to_mono(&d, 1, 24, false, &mut out);
        assert!((out[0] - 0.5).abs() < 1e-6);
        // truncated input never panics
        to_mono(&[1, 2, 3], 2, 32, true, &mut out);
        assert!(out.is_empty());
        let mut a = Analyzer::new(48_000);
        a.push(&[f32::NAN, f32::INFINITY, 4.0]);
        let f = a.frame(0.03);
        assert_eq!(f.bands.len(), BANDS);
    }
}
