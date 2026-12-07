//! Windows OneCore text-to-speech (`Windows.Media.SpeechSynthesis`). No download, no cloud: only voices installed
//! in Windows. Each voice is listed with the language Windows reports for it, so an English voice is never offered
//! as Turkish.
use serde::Serialize;
use specta::Type;
use windows::Media::SpeechSynthesis::{SpeechSynthesizer, VoiceGender, VoiceInformation};
use windows::Storage::Streams::{DataReader, IInputStream};
use windows_core::{HSTRING, Interface};

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Voice {
    pub id: String,
    pub name: String,
    /// BCP-47 tag as Windows reports it (e.g. `tr-TR`)
    pub language: String,
    /// "female" | "male"
    pub gender: String,
}

fn info(v: &VoiceInformation) -> Option<Voice> {
    Some(Voice {
        id: v.Id().ok()?.to_string(),
        name: v.DisplayName().ok()?.to_string().chars().take(80).collect(),
        language: v.Language().ok()?.to_string(),
        gender: if v.Gender().ok()? == VoiceGender::Female {
            "female".into()
        } else {
            "male".into()
        },
    })
}

/// Installed OneCore voices (empty if the API is unavailable).
pub fn voices() -> Vec<Voice> {
    let Ok(all) = SpeechSynthesizer::AllVoices() else {
        return Vec::new();
    };
    let n = all.Size().unwrap_or(0).min(64);
    (0..n)
        .filter_map(|i| all.GetAt(i).ok())
        .filter_map(|v| info(&v))
        .collect()
}

/// Does the voice speak `lang` (`tr` / `en`)?
pub fn speaks(v: &Voice, lang: &str) -> bool {
    v.language
        .split('-')
        .next()
        .is_some_and(|p| p.eq_ignore_ascii_case(lang))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TtsError {
    /// the requested voice is not installed
    NoVoice,
    /// text too long / empty
    Text,
    /// Windows' synthesizer failed
    Failed,
}

/// Longest text synthesised in one call (the caller streams sentence by sentence).
pub const MAX_TEXT: usize = 1500;

/// Synthesise `text` with `voice_id` → WAV bytes (in memory). `rate` −10 … 10, `volume` 0 … 100.
pub fn synthesize(text: &str, voice_id: &str, rate: i32, volume: u32) -> Result<Vec<u8>, TtsError> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > MAX_TEXT {
        return Err(TtsError::Text);
    }
    let all = SpeechSynthesizer::AllVoices().map_err(|_| TtsError::Failed)?;
    let n = all.Size().unwrap_or(0).min(64);
    let voice = (0..n)
        .filter_map(|i| all.GetAt(i).ok())
        .find(|v| v.Id().is_ok_and(|id| id == voice_id))
        .ok_or(TtsError::NoVoice)?;
    let synth = SpeechSynthesizer::new().map_err(|_| TtsError::Failed)?;
    synth.SetVoice(&voice).map_err(|_| TtsError::Failed)?;
    if let Ok(o) = synth.Options() {
        // 0.5 … 2.0 around the voice's normal rate
        let r = 2f64.powf(rate.clamp(-10, 10) as f64 / 10.0);
        let _ = o.SetSpeakingRate(r);
        let _ = o.SetAudioVolume(volume.min(100) as f64 / 100.0);
    }
    // plain text only (never SSML from a model's reply)
    let stream = synth
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))
        .and_then(|op| op.join())
        .map_err(|_| TtsError::Failed)?;
    let size = stream.Size().map_err(|_| TtsError::Failed)?;
    if size == 0 || size > 64 * 1024 * 1024 {
        return Err(TtsError::Failed);
    }
    let input: IInputStream = stream.cast().map_err(|_| TtsError::Failed)?;
    let reader = DataReader::CreateDataReader(&input).map_err(|_| TtsError::Failed)?;
    let got = reader
        .LoadAsync(size as u32)
        .and_then(|op| op.cast::<windows_future::IAsyncOperation<u32>>())
        .and_then(|op| op.join())
        .map_err(|_| TtsError::Failed)?;
    let mut buf = vec![0u8; got as usize];
    reader.ReadBytes(&mut buf).map_err(|_| TtsError::Failed)?;
    let _ = reader.DetachStream();
    Ok(buf)
}

/// Split a reply into sentences for streaming (the first sentence plays while the next is synthesised).
pub fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in text.chars() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?' | '…' | '\n') && cur.trim().chars().count() >= 2 {
            out.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    // keep pieces bounded
    out.into_iter()
        .flat_map(|s| {
            let v: Vec<char> = s.chars().collect();
            v.chunks(MAX_TEXT / 3)
                .map(|c| c.iter().collect::<String>())
                .collect::<Vec<_>>()
        })
        .collect()
}
