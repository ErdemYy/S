//! Minimal RIFF/WAVE reader and writer (PCM 16-bit / float 32-bit). Used for TTS streams from Windows and for the
//! synthetic test microphone; S never writes recorded audio to disk.

#[derive(Debug, Clone, PartialEq)]
pub struct Wav {
    pub rate: u32,
    pub channels: u16,
    pub bits: u16,
    pub float: bool,
    /// interleaved sample bytes of the `data` chunk
    pub data: Vec<u8>,
}

fn u16le(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}
fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

pub fn parse(b: &[u8]) -> Option<Wav> {
    if b.get(0..4)? != b"RIFF" || b.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut i = 12;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let len = u32le(b, i + 4)? as usize;
        let body = i + 8;
        let end = body.checked_add(len)?;
        if id == b"fmt " {
            let tag = u16le(b, body)?;
            let ch = u16le(b, body + 2)?;
            let rate = u32le(b, body + 4)?;
            let bits = u16le(b, body + 14)?;
            // WAVE_FORMAT_EXTENSIBLE: the real tag is the first two bytes of the sub-format GUID
            let tag = if tag == 0xFFFE {
                u16le(b, body + 24)?
            } else {
                tag
            };
            fmt = Some((tag, ch, rate, bits));
        } else if id == b"data" {
            let (tag, channels, rate, bits) = fmt?;
            let float = match (tag, bits) {
                (1, 16) | (1, 24) | (1, 32) => false,
                (3, 32) => true,
                _ => return None,
            };
            if channels == 0 || rate == 0 {
                return None;
            }
            let end = end.min(b.len());
            return Some(Wav {
                rate,
                channels,
                bits,
                float,
                data: b[body..end].to_vec(),
            });
        }
        // chunks are word aligned
        i = end + (len & 1);
    }
    None
}

/// 16-bit mono WAV from f32 samples (test fixtures only).
pub fn write_mono16(rate: u32, x: &[f32]) -> Vec<u8> {
    let data_len = (x.len() * 2) as u32;
    let mut o = Vec::with_capacity(44 + x.len() * 2);
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&(36 + data_len).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&rate.to_le_bytes());
    o.extend_from_slice(&(rate * 2).to_le_bytes());
    o.extend_from_slice(&2u16.to_le_bytes());
    o.extend_from_slice(&16u16.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&data_len.to_le_bytes());
    for v in x {
        o.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    o
}
