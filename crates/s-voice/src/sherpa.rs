//! sherpa-onnx C API, loaded at run time from the runtime folder S installed with the user's approval (ADR-0026).
//! Nothing here is linked into S at build time: no build-time download, no CRT mismatch. Used only by the
//! `s-voice-worker` helper process.
//!
//! The `#[repr(C)]` layouts are those of sherpa-onnx v2.0.3 as published in its official Rust bindings
//! (`sherpa-onnx-sys` 2.0.3, Apache-2.0, © Xiaomi Corporation and the k2-fsa contributors). They must match the
//! runtime version pinned in `catalog.rs`; the worker refuses any other runtime folder.
#![allow(non_snake_case)]

use std::ffi::{CStr, CString, c_char, c_float, c_void};
use std::path::{Path, PathBuf};

// ---- layouts (sherpa-onnx v2.0.3) -------------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FeatureConfig {
    pub sample_rate: i32,
    pub feature_dim: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HomophoneReplacerConfig {
    pub dict_dir: *const c_char,
    pub lexicon: *const c_char,
    pub rule_fsts: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct P1 {
    pub a: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct P2 {
    pub a: *const c_char,
    pub b: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct P3 {
    pub a: *const c_char,
    pub b: *const c_char,
    pub c: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WhisperConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub language: *const c_char,
    pub task: *const c_char,
    pub tail_paddings: i32,
    pub enable_token_timestamps: i32,
    pub enable_segment_timestamps: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CanaryConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub src_lang: *const c_char,
    pub tgt_lang: *const c_char,
    pub use_pnc: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MoonshineConfig {
    pub preprocessor: *const c_char,
    pub encoder: *const c_char,
    pub uncached_decoder: *const c_char,
    pub cached_decoder: *const c_char,
    pub merged_decoder: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LmConfig {
    pub model: *const c_char,
    pub scale: c_float,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SenseVoiceConfig {
    pub model: *const c_char,
    pub language: *const c_char,
    pub use_itn: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct FunAsrNanoConfig {
    pub encoder_adaptor: *const c_char,
    pub llm: *const c_char,
    pub embedding: *const c_char,
    pub tokenizer: *const c_char,
    pub system_prompt: *const c_char,
    pub user_prompt: *const c_char,
    pub max_new_tokens: i32,
    pub temperature: c_float,
    pub top_p: c_float,
    pub seed: i32,
    pub language: *const c_char,
    pub itn: i32,
    pub hotwords: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Qwen3AsrConfig {
    pub conv_frontend: *const c_char,
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub tokenizer: *const c_char,
    pub max_total_len: i32,
    pub max_new_tokens: i32,
    pub temperature: c_float,
    pub top_p: c_float,
    pub seed: i32,
    pub hotwords: *const c_char,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CohereConfig {
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub language: *const c_char,
    pub use_punct: i32,
    pub use_itn: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OfflineModelConfig {
    pub transducer: P3,
    pub paraformer: P1,
    pub nemo_ctc: P1,
    pub whisper: WhisperConfig,
    pub tdnn: P1,
    pub tokens: *const c_char,
    pub num_threads: i32,
    pub debug: i32,
    pub provider: *const c_char,
    pub model_type: *const c_char,
    pub modeling_unit: *const c_char,
    pub bpe_vocab: *const c_char,
    pub telespeech_ctc: *const c_char,
    pub sense_voice: SenseVoiceConfig,
    pub moonshine: MoonshineConfig,
    pub fire_red_asr: P2,
    pub dolphin: P1,
    pub zipformer_ctc: P1,
    pub canary: CanaryConfig,
    pub wenet_ctc: P1,
    pub omnilingual: P1,
    pub medasr: P1,
    pub funasr_nano: FunAsrNanoConfig,
    pub fire_red_asr_ctc: P1,
    pub qwen3_asr: Qwen3AsrConfig,
    pub cohere_transcribe: CohereConfig,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CtcFstConfig {
    pub graph: *const c_char,
    pub max_active: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OfflineRecognizerConfig {
    pub feat_config: FeatureConfig,
    pub model_config: OfflineModelConfig,
    pub lm_config: LmConfig,
    pub decoding_method: *const c_char,
    pub max_active_paths: i32,
    pub hotwords_file: *const c_char,
    pub hotwords_score: c_float,
    pub rule_fsts: *const c_char,
    pub rule_fars: *const c_char,
    pub blank_penalty: c_float,
    pub hr: HomophoneReplacerConfig,
    pub ctc_fst_decoder_config: CtcFstConfig,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SileroVadConfig {
    pub model: *const c_char,
    pub threshold: c_float,
    pub min_silence_duration: c_float,
    pub min_speech_duration: c_float,
    pub window_size: i32,
    pub max_speech_duration: c_float,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct VadModelConfig {
    pub silero_vad: SileroVadConfig,
    pub sample_rate: i32,
    pub num_threads: i32,
    pub provider: *const c_char,
    pub debug: i32,
    pub ten_vad: SileroVadConfig,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct OnlineModelConfig {
    pub transducer: P3,
    pub paraformer: P2,
    pub zipformer2_ctc: P1,
    pub tokens: *const c_char,
    pub num_threads: i32,
    pub provider: *const c_char,
    pub debug: i32,
    pub model_type: *const c_char,
    pub modeling_unit: *const c_char,
    pub bpe_vocab: *const c_char,
    pub tokens_buf: *const u8,
    pub tokens_buf_size: i32,
    pub nemo_ctc: P1,
    pub t_one_ctc: P1,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeywordSpotterConfig {
    pub feat_config: FeatureConfig,
    pub model_config: OnlineModelConfig,
    pub max_active_paths: i32,
    pub num_trailing_blanks: i32,
    pub keywords_score: c_float,
    pub keywords_threshold: c_float,
    pub keywords_file: *const c_char,
    pub keywords_buf: *const c_char,
    pub keywords_buf_size: i32,
}
#[repr(C)]
pub struct SpeechSegment {
    pub start: i64,
    pub samples: *mut f32,
    pub n: i32,
}

/// All-zero value of a C config struct (every field is a pointer, integer or float, for which zero = "unset").
fn zeroed<T: Copy>() -> T {
    // SAFETY: only used for the `#[repr(C)]` plain-data structs above, all of whose fields accept all-zero bytes
    unsafe { std::mem::zeroed() }
}

// ---- run-time loading ---------------------------------------------------------------------------------------------

type H = *const c_void;

#[derive(Clone, Copy)]
struct Api {
    create_rec: unsafe extern "C" fn(*const OfflineRecognizerConfig) -> H,
    destroy_rec: unsafe extern "C" fn(H),
    create_stream: unsafe extern "C" fn(H) -> H,
    destroy_stream: unsafe extern "C" fn(H),
    accept: unsafe extern "C" fn(H, i32, *const f32, i32),
    decode: unsafe extern "C" fn(H, H),
    result_json: unsafe extern "C" fn(H) -> *const c_char,
    free_result_json: unsafe extern "C" fn(*const c_char),
    create_vad: unsafe extern "C" fn(*const VadModelConfig, c_float) -> H,
    destroy_vad: unsafe extern "C" fn(H),
    vad_accept: unsafe extern "C" fn(H, *const f32, i32),
    vad_empty: unsafe extern "C" fn(H) -> i32,
    vad_detected: unsafe extern "C" fn(H) -> i32,
    vad_pop: unsafe extern "C" fn(H),
    vad_front: unsafe extern "C" fn(H) -> *const SpeechSegment,
    vad_free_segment: unsafe extern "C" fn(*const SpeechSegment),
    vad_reset: unsafe extern "C" fn(H),
    vad_flush: unsafe extern "C" fn(H),
    create_kws: unsafe extern "C" fn(*const KeywordSpotterConfig) -> H,
    destroy_kws: unsafe extern "C" fn(H),
    kws_stream: unsafe extern "C" fn(H) -> H,
    online_destroy: unsafe extern "C" fn(H),
    online_accept: unsafe extern "C" fn(H, i32, *const f32, i32),
    kws_ready: unsafe extern "C" fn(H, H) -> i32,
    kws_decode: unsafe extern "C" fn(H, H),
    kws_reset: unsafe extern "C" fn(H, H),
    kws_json: unsafe extern "C" fn(H, H) -> *const c_char,
    kws_free_json: unsafe extern "C" fn(*const c_char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// the folder is not S's pinned runtime
    Runtime,
    /// a required symbol is missing (wrong version)
    Symbol(&'static str),
    /// a model file is missing or the engine refused it
    Model,
}

pub struct Engine {
    api: Api,
    _lib: Library,
}

struct Library(H);

#[cfg(windows)]
impl Library {
    fn open(dir: &Path) -> Option<Library> {
        use windows::Win32::System::LibraryLoader::{
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        use windows_core::HSTRING;
        let dll = dir.join("sherpa-onnx-c-api.dll");
        if !dll.is_file() {
            return None;
        }
        // dependencies (onnxruntime.dll) resolve from the same folder or System32 only — never PATH or the CWD
        // SAFETY: loading a library by absolute path with a restricted search order
        let h = unsafe {
            LoadLibraryExW(
                &HSTRING::from(dll.as_os_str()),
                None,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        }
        .ok()?;
        Some(Library(h.0 as H))
    }
    fn sym(&self, name: &'static str) -> Result<*const c_void, LoadError> {
        use windows::Win32::Foundation::HMODULE;
        use windows::Win32::System::LibraryLoader::GetProcAddress;
        let c = CString::new(name).map_err(|_| LoadError::Symbol(name))?;
        // SAFETY: the module handle is alive for `self`'s lifetime
        let p = unsafe {
            GetProcAddress(
                HMODULE(self.0 as *mut c_void),
                windows_core::PCSTR(c.as_ptr() as *const u8),
            )
        };
        p.map(|f| f as *const c_void).ok_or(LoadError::Symbol(name))
    }
}

#[cfg(windows)]
impl Drop for Library {
    fn drop(&mut self) {
        use windows::Win32::Foundation::{FreeLibrary, HMODULE};
        // SAFETY: the handle came from LoadLibraryExW and is freed once
        unsafe {
            let _ = FreeLibrary(HMODULE(self.0 as *mut c_void));
        }
    }
}

#[cfg(not(windows))]
impl Library {
    fn open(_: &Path) -> Option<Library> {
        None
    }
    fn sym(&self, name: &'static str) -> Result<*const c_void, LoadError> {
        Err(LoadError::Symbol(name))
    }
}

/// SAFETY: `T` must be the `unsafe extern "C" fn` type of the symbol in the pinned C API (see the module header).
unsafe fn fn_from<T: Copy>(p: *const c_void) -> T {
    assert_eq!(
        std::mem::size_of::<T>(),
        std::mem::size_of::<*const c_void>()
    );
    // SAFETY: same size, and the caller guarantees the function type
    unsafe { std::mem::transmute_copy::<*const c_void, T>(&p) }
}

macro_rules! load {
    ($lib:expr, $name:literal) => {{
        let p = $lib.sym($name)?;
        // SAFETY: the field's type is the symbol's signature in the pinned C API
        unsafe { fn_from(p) }
    }};
}

impl Engine {
    pub fn load(runtime: &Path) -> Result<Engine, LoadError> {
        let lib = Library::open(runtime).ok_or(LoadError::Runtime)?;
        let api = Api {
            create_rec: load!(lib, "SherpaOnnxCreateOfflineRecognizer"),
            destroy_rec: load!(lib, "SherpaOnnxDestroyOfflineRecognizer"),
            create_stream: load!(lib, "SherpaOnnxCreateOfflineStream"),
            destroy_stream: load!(lib, "SherpaOnnxDestroyOfflineStream"),
            accept: load!(lib, "SherpaOnnxAcceptWaveformOffline"),
            decode: load!(lib, "SherpaOnnxDecodeOfflineStream"),
            result_json: load!(lib, "SherpaOnnxGetOfflineStreamResultAsJson"),
            free_result_json: load!(lib, "SherpaOnnxDestroyOfflineStreamResultJson"),
            create_vad: load!(lib, "SherpaOnnxCreateVoiceActivityDetector"),
            destroy_vad: load!(lib, "SherpaOnnxDestroyVoiceActivityDetector"),
            vad_accept: load!(lib, "SherpaOnnxVoiceActivityDetectorAcceptWaveform"),
            vad_empty: load!(lib, "SherpaOnnxVoiceActivityDetectorEmpty"),
            vad_detected: load!(lib, "SherpaOnnxVoiceActivityDetectorDetected"),
            vad_pop: load!(lib, "SherpaOnnxVoiceActivityDetectorPop"),
            vad_front: load!(lib, "SherpaOnnxVoiceActivityDetectorFront"),
            vad_free_segment: load!(lib, "SherpaOnnxDestroySpeechSegment"),
            vad_reset: load!(lib, "SherpaOnnxVoiceActivityDetectorReset"),
            vad_flush: load!(lib, "SherpaOnnxVoiceActivityDetectorFlush"),
            create_kws: load!(lib, "SherpaOnnxCreateKeywordSpotter"),
            destroy_kws: load!(lib, "SherpaOnnxDestroyKeywordSpotter"),
            kws_stream: load!(lib, "SherpaOnnxCreateKeywordStream"),
            online_destroy: load!(lib, "SherpaOnnxDestroyOnlineStream"),
            online_accept: load!(lib, "SherpaOnnxOnlineStreamAcceptWaveform"),
            kws_ready: load!(lib, "SherpaOnnxIsKeywordStreamReady"),
            kws_decode: load!(lib, "SherpaOnnxDecodeKeywordStream"),
            kws_reset: load!(lib, "SherpaOnnxResetKeywordStream"),
            kws_json: load!(lib, "SherpaOnnxGetKeywordResultAsJson"),
            kws_free_json: load!(lib, "SherpaOnnxFreeKeywordResultJson"),
        };
        Ok(Engine { api, _lib: lib })
    }
}

fn cs(p: &Path) -> Result<CString, LoadError> {
    if !p.is_file() {
        return Err(LoadError::Model);
    }
    CString::new(p.to_string_lossy().as_bytes()).map_err(|_| LoadError::Model)
}

fn text_of(p: *const c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string owned by the engine until freed by the caller
    Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
}

// ---- recogniser ---------------------------------------------------------------------------------------------------

/// Whisper (multilingual) recogniser.
pub struct Whisper<'e> {
    e: &'e Engine,
    h: H,
}

pub struct WhisperFiles {
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub tokens: PathBuf,
}

impl<'e> Whisper<'e> {
    /// `lang`: "tr" / "en" / "" (detect).
    pub fn new(
        e: &'e Engine,
        f: &WhisperFiles,
        lang: &str,
        threads: i32,
    ) -> Result<Self, LoadError> {
        let enc = cs(&f.encoder)?;
        let dec = cs(&f.decoder)?;
        let tok = cs(&f.tokens)?;
        let lang = CString::new(lang).map_err(|_| LoadError::Model)?;
        let task = c"transcribe";
        let cpu = c"cpu";
        let greedy = c"greedy_search";
        let mut c: OfflineRecognizerConfig = zeroed();
        c.feat_config = FeatureConfig {
            sample_rate: 16000,
            feature_dim: 80,
        };
        c.model_config.whisper.encoder = enc.as_ptr();
        c.model_config.whisper.decoder = dec.as_ptr();
        c.model_config.whisper.language = lang.as_ptr();
        c.model_config.whisper.task = task.as_ptr();
        c.model_config.whisper.tail_paddings = -1;
        c.model_config.tokens = tok.as_ptr();
        c.model_config.num_threads = threads.clamp(1, 8);
        c.model_config.provider = cpu.as_ptr();
        c.decoding_method = greedy.as_ptr();
        c.max_active_paths = 4;
        // SAFETY: valid config; strings live until the call returns (the engine copies them)
        let h = unsafe { (e.api.create_rec)(&c) };
        if h.is_null() {
            return Err(LoadError::Model);
        }
        Ok(Whisper { e, h })
    }

    /// Recognise one utterance (16 kHz mono). Returns the engine's JSON result (`text`, `lang`, …).
    pub fn recognise(&self, x: &[f32]) -> Option<String> {
        // SAFETY: stream created and destroyed here; samples outlive the call
        unsafe {
            let s = (self.e.api.create_stream)(self.h);
            if s.is_null() {
                return None;
            }
            (self.e.api.accept)(s, 16000, x.as_ptr(), x.len().min(i32::MAX as usize) as i32);
            (self.e.api.decode)(self.h, s);
            let j = (self.e.api.result_json)(s);
            let out = text_of(j);
            if !j.is_null() {
                (self.e.api.free_result_json)(j);
            }
            (self.e.api.destroy_stream)(s);
            out
        }
    }
}

impl Drop for Whisper<'_> {
    fn drop(&mut self) {
        // SAFETY: created in `new`, destroyed once
        unsafe { (self.e.api.destroy_rec)(self.h) }
    }
}

// ---- voice activity -----------------------------------------------------------------------------------------------

pub struct Vad<'e> {
    e: &'e Engine,
    h: H,
}

impl<'e> Vad<'e> {
    pub fn new(e: &'e Engine, model: &Path, silence_s: f32, max_s: f32) -> Result<Self, LoadError> {
        let m = cs(model)?;
        let cpu = c"cpu";
        let mut c: VadModelConfig = zeroed();
        c.silero_vad = SileroVadConfig {
            model: m.as_ptr(),
            threshold: 0.5,
            min_silence_duration: silence_s,
            min_speech_duration: 0.25,
            window_size: 512,
            max_speech_duration: max_s,
        };
        c.sample_rate = 16000;
        c.num_threads = 1;
        c.provider = cpu.as_ptr();
        // SAFETY: valid config; the buffer keeps up to `max_s` + slack seconds
        let h = unsafe { (e.api.create_vad)(&c, max_s + 5.0) };
        if h.is_null() {
            return Err(LoadError::Model);
        }
        Ok(Vad { e, h })
    }
    pub fn accept(&self, x: &[f32]) {
        // SAFETY: samples outlive the call
        unsafe { (self.e.api.vad_accept)(self.h, x.as_ptr(), x.len() as i32) }
    }
    pub fn speaking(&self) -> bool {
        // SAFETY: live handle
        unsafe { (self.e.api.vad_detected)(self.h) != 0 }
    }
    pub fn flush(&self) {
        // SAFETY: live handle
        unsafe { (self.e.api.vad_flush)(self.h) }
    }
    pub fn reset(&self) {
        // SAFETY: live handle
        unsafe { (self.e.api.vad_reset)(self.h) }
    }
    /// Next finished speech segment, if any.
    pub fn pop(&self) -> Option<Vec<f32>> {
        // SAFETY: the segment is copied and freed before popping it
        unsafe {
            if (self.e.api.vad_empty)(self.h) != 0 {
                return None;
            }
            let s = (self.e.api.vad_front)(self.h);
            let v = if s.is_null() || (*s).samples.is_null() || (*s).n <= 0 {
                Vec::new()
            } else {
                std::slice::from_raw_parts((*s).samples, (*s).n as usize).to_vec()
            };
            if !s.is_null() {
                (self.e.api.vad_free_segment)(s);
            }
            (self.e.api.vad_pop)(self.h);
            Some(v)
        }
    }
}

impl Drop for Vad<'_> {
    fn drop(&mut self) {
        // SAFETY: created in `new`, destroyed once
        unsafe { (self.e.api.destroy_vad)(self.h) }
    }
}

// ---- keyword spotting ---------------------------------------------------------------------------------------------

pub struct KwsFiles {
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub joiner: PathBuf,
    pub tokens: PathBuf,
}

pub struct Kws<'e> {
    e: &'e Engine,
    h: H,
    s: H,
}

impl<'e> Kws<'e> {
    /// `keywords`: sherpa-onnx keyword lines (tokenised phrase + optional `:boost #threshold @name`).
    pub fn new(
        e: &'e Engine,
        f: &KwsFiles,
        keywords: &str,
        threshold: f32,
    ) -> Result<Self, LoadError> {
        let enc = cs(&f.encoder)?;
        let dec = cs(&f.decoder)?;
        let joi = cs(&f.joiner)?;
        let tok = cs(&f.tokens)?;
        let kw = CString::new(keywords).map_err(|_| LoadError::Model)?;
        let cpu = c"cpu";
        let mut c: KeywordSpotterConfig = zeroed();
        c.feat_config = FeatureConfig {
            sample_rate: 16000,
            feature_dim: 80,
        };
        c.model_config.transducer = P3 {
            a: enc.as_ptr(),
            b: dec.as_ptr(),
            c: joi.as_ptr(),
        };
        c.model_config.tokens = tok.as_ptr();
        c.model_config.num_threads = 1;
        c.model_config.provider = cpu.as_ptr();
        c.max_active_paths = 4;
        c.num_trailing_blanks = 1;
        c.keywords_score = 1.0;
        c.keywords_threshold = threshold;
        c.keywords_buf = kw.as_ptr();
        c.keywords_buf_size = kw.as_bytes().len() as i32;
        // SAFETY: valid config; strings live until the call returns
        unsafe {
            let h = (e.api.create_kws)(&c);
            if h.is_null() {
                return Err(LoadError::Model);
            }
            let s = (e.api.kws_stream)(h);
            if s.is_null() {
                (e.api.destroy_kws)(h);
                return Err(LoadError::Model);
            }
            Ok(Kws { e, h, s })
        }
    }
    /// Feed audio; `Some(keyword)` when a keyword was spotted.
    pub fn accept(&self, x: &[f32]) -> Option<String> {
        // SAFETY: live handles; JSON freed after copying
        unsafe {
            (self.e.api.online_accept)(self.s, 16000, x.as_ptr(), x.len() as i32);
            let mut hit = None;
            while (self.e.api.kws_ready)(self.h, self.s) != 0 {
                (self.e.api.kws_decode)(self.h, self.s);
                let j = (self.e.api.kws_json)(self.h, self.s);
                if let Some(t) = text_of(j) {
                    let kw = serde_json::from_str::<serde_json::Value>(&t)
                        .ok()
                        .and_then(|v| v.get("keyword")?.as_str().map(str::to_owned))
                        .filter(|k| !k.is_empty());
                    if kw.is_some() {
                        hit = kw;
                        (self.e.api.kws_reset)(self.h, self.s);
                    }
                }
                if !j.is_null() {
                    (self.e.api.kws_free_json)(j);
                }
            }
            hit
        }
    }
}

impl Drop for Kws<'_> {
    fn drop(&mut self) {
        // SAFETY: created in `new`, destroyed once (stream before spotter)
        unsafe {
            (self.e.api.online_destroy)(self.s);
            (self.e.api.destroy_kws)(self.h);
        }
    }
}
