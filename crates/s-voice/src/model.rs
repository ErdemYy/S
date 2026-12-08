//! Voice states and validated settings. Everything is off by default: no listening, no wake word, no spoken
//! replies, no external recognition, no ducking (opt-in), no Timeline entries.
use serde::{Deserialize, Serialize};
use specta::Type;

/// The voice state machine (one microphone session at a time).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum VoiceState {
    /// voice is turned off; no device, model or thread is held
    Disabled,
    /// voice is on; nothing is open until the user starts a session
    Ready,
    /// the wake word listener runs on a small in-memory buffer
    WaitingForWakeWord,
    /// the microphone records the user's utterance
    Listening,
    /// the utterance is being recognised
    ProcessingSpeech,
    /// the user checks / corrects the transcript before it is sent
    TranscriptReview,
    /// the Assistant is working on the request
    Thinking,
    /// an approval card is open — it can only be decided on screen
    AwaitingApproval,
    /// a spoken reply is playing
    Speaking,
    Completed,
    Cancelled,
    Error,
}

impl VoiceState {
    /// the microphone stream is open in this state
    pub fn mic_open(self) -> bool {
        matches!(self, VoiceState::Listening | VoiceState::WaitingForWakeWord)
    }
    /// a session is in progress (another one cannot start)
    pub fn busy(self) -> bool {
        !matches!(
            self,
            VoiceState::Disabled
                | VoiceState::Ready
                | VoiceState::WaitingForWakeWord
                | VoiceState::Completed
                | VoiceState::Cancelled
                | VoiceState::Error
        )
    }
    pub fn terminal(self) -> bool {
        matches!(
            self,
            VoiceState::Completed | VoiceState::Cancelled | VoiceState::Error
        )
    }
}

/// How a session was started (shown honestly in the UI; the wake word is not authentication).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceOrigin")]
pub enum Origin {
    Button,
    Shortcut,
    WakeWord,
    Conversation,
    Test,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoicePttMode")]
pub enum PttMode {
    /// hold the shortcut while speaking
    #[default]
    Hold,
    /// press once to start, again to stop
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceLang")]
pub enum Lang {
    #[default]
    Auto,
    Tr,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceWakePhrase")]
pub enum WakePhrase {
    #[default]
    HeyS,
    HeyEs,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
#[serde(rename = "VoiceTtsSettings")]
pub struct TtsSettings {
    /// speak the Assistant's replies (off: replies stay on screen only)
    pub enabled: bool,
    /// OneCore voice ids chosen per language (`None` = first installed voice of that language, if any)
    pub voice_tr: Option<String>,
    pub voice_en: Option<String>,
    /// -10 … 10 (0 = the voice's normal rate)
    pub rate: i32,
    /// 0 … 100
    pub volume: u32,
}

impl Default for TtsSettings {
    fn default() -> Self {
        TtsSettings {
            enabled: false,
            voice_tr: None,
            voice_en: None,
            rate: 0,
            volume: 80,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
#[serde(rename = "VoiceWakeSettings")]
pub struct WakeSettings {
    /// experimental; off by default; local only
    pub enabled: bool,
    pub phrase: WakePhrase,
    /// 1 (fewest false starts) … 5 (most sensitive)
    pub sensitivity: u32,
}

impl Default for WakeSettings {
    fn default() -> Self {
        WakeSettings {
            enabled: false,
            phrase: WakePhrase::HeyS,
            sensitivity: 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
#[serde(rename = "VoiceConversationSettings")]
pub struct ConversationSettings {
    /// conversation mode: listens again after a spoken reply until silence or the turn limit
    pub enabled: bool,
    pub max_turns: u32,
    /// silence after a reply that ends the conversation
    pub idle_ms: u32,
}

impl Default for ConversationSettings {
    fn default() -> Self {
        ConversationSettings {
            enabled: false,
            max_turns: 6,
            idle_ms: 6000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceSettings {
    /// master switch (off: nothing voice-related is loaded)
    pub enabled: bool,
    /// capture endpoint id (`None` = Windows' default communications / console microphone)
    pub mic_device: Option<String>,
    pub ptt: PttMode,
    pub language: Lang,
    /// longest utterance (seconds)
    pub max_seconds: u32,
    /// silence that ends an utterance (ms)
    pub silence_ms: u32,
    /// no speech at all after start → cancel (ms)
    pub no_speech_ms: u32,
    /// installed STT model id (catalogue id)
    pub stt_model: Option<String>,
    /// always show the transcript for checking before it is sent
    pub review_always: bool,
    pub tts: TtsSettings,
    pub wake: WakeSettings,
    pub conversation: ConversationSettings,
    /// open the microphone as a communications stream: Windows lowers other apps as the user chose in its own
    /// Sound › Communications setting and restores them itself
    pub ducking: bool,
    /// show provisional text while the user still speaks (repeated recognition, more CPU)
    pub live_text: bool,
    /// recognise with the external provider instead of a local model: each utterance is sent to it. Only
    /// `Service::allow_cloud` (after the user's separate approval) turns this on.
    pub cloud_stt: bool,
    /// record voice sessions (time + outcome only, never audio or text) on the Timeline
    pub timeline: bool,
    /// worker unloads models after this idle time (s)
    pub idle_unload_s: u32,
    /// inference threads (1 … 8)
    pub threads: u32,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        VoiceSettings {
            enabled: false,
            mic_device: None,
            ptt: PttMode::Hold,
            language: Lang::Auto,
            max_seconds: 30,
            silence_ms: 1200,
            no_speech_ms: 6000,
            stt_model: None,
            review_always: false,
            tts: TtsSettings::default(),
            wake: WakeSettings::default(),
            conversation: ConversationSettings::default(),
            ducking: false,
            live_text: true,
            cloud_stt: false,
            timeline: false,
            idle_unload_s: 120,
            threads: 4,
        }
    }
}

/// i18n key of the first invalid field.
pub fn validate(s: &VoiceSettings) -> Result<(), String> {
    let id_ok = |v: &Option<String>| {
        v.as_ref()
            .is_none_or(|x| !x.is_empty() && x.len() <= 512 && !x.chars().any(|c| c.is_control()))
    };
    if !id_ok(&s.mic_device) {
        return Err("voi.e.device".into());
    }
    if !(5..=120).contains(&s.max_seconds) {
        return Err("voi.e.maxSeconds".into());
    }
    if !(400..=5000).contains(&s.silence_ms) {
        return Err("voi.e.silence".into());
    }
    if !(2000..=30000).contains(&s.no_speech_ms) {
        return Err("voi.e.noSpeech".into());
    }
    if let Some(m) = &s.stt_model
        && crate::catalog::find(m).is_none_or(|i| i.kind != crate::catalog::Kind::Stt)
    {
        return Err("voi.e.model".into());
    }
    if !id_ok(&s.tts.voice_tr) || !id_ok(&s.tts.voice_en) {
        return Err("voi.e.voice".into());
    }
    if !(-10..=10).contains(&s.tts.rate) {
        return Err("voi.e.rate".into());
    }
    if s.tts.volume > 100 {
        return Err("voi.e.volume".into());
    }
    if !(1..=5).contains(&s.wake.sensitivity) {
        return Err("voi.e.sensitivity".into());
    }
    if !(1..=20).contains(&s.conversation.max_turns) {
        return Err("voi.e.turns".into());
    }
    if !(2000..=30000).contains(&s.conversation.idle_ms) {
        return Err("voi.e.idle".into());
    }
    if !(15..=3600).contains(&s.idle_unload_s) {
        return Err("voi.e.unload".into());
    }
    if !(1..=8).contains(&s.threads) {
        return Err("voi.e.threads".into());
    }
    Ok(())
}
