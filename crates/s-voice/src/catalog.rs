//! Pinned catalogue of what S may download for voice — only after the user approves that item. Every URL is
//! immutable (a release tag or a Hugging Face commit) and every file has integrity data; a file that does not match
//! is deleted and never used. Nothing here is bundled with S.
//!
//! Sources (2026-12-06): GitHub release metadata of k2-fsa/sherpa-onnx (asset digests, `kws-models/checksum.txt`),
//! Hugging Face LFS metadata of the csukuangfj/sherpa-onnx-whisper-* mirrors (per-file SHA-256 at a fixed commit).
use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceModelKind")]
pub enum Kind {
    /// sherpa-onnx + onnxruntime shared libraries (the worker loads them at run time)
    Runtime,
    Stt,
    Vad,
    Kws,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "alg", content = "hex")]
#[serde(rename = "VoiceDigest")]
pub enum Digest {
    Sha256(&'static str),
    /// git blob id (SHA-1 over `blob <len>\0` + content) — used only for small, non-LFS text files
    GitBlob(&'static str),
}

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceFile")]
pub struct File {
    /// name inside the item's folder
    pub name: &'static str,
    pub url: &'static str,
    /// bytes (well below 2^53, so a JS number is exact)
    #[specta(type = f64)]
    pub size: u64,
    pub digest: Digest,
    /// `.tar.bz2` archive to unpack into the item's folder (its digest is the archive's)
    pub archive: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceItem")]
pub struct Item {
    pub id: &'static str,
    pub kind: Kind,
    /// i18n key
    pub title: &'static str,
    /// languages it recognises ("multi" = Whisper's multilingual model, incl. Turkish and English)
    pub languages: &'static [&'static str],
    pub files: &'static [File],
    /// licence of the code / weights, as published by the source (with doubts stated in `license_note`)
    pub license: &'static str,
    pub license_note: Option<&'static str>,
    pub source: &'static str,
    /// rough resident memory while loaded (MB) — an estimate, measured values are reported separately
    pub approx_ram_mb: u32,
    /// needs the runtime item
    pub needs_runtime: bool,
    /// shown as the recommended choice
    pub recommended: bool,
}

impl Item {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

const WHISPER_TOKENS: &str = "a4edf0b719c10d28cd83f8c294449f99ff5d5dc0";
const TOKENS_SIZE: u64 = 816_730;

macro_rules! hf {
    ($m:literal, $rev:literal, $f:literal) => {
        concat!(
            "https://huggingface.co/csukuangfj/sherpa-onnx-whisper-",
            $m,
            "/resolve/",
            $rev,
            "/",
            $f
        )
    };
}

pub static CATALOG: &[Item] = &[
    Item {
        id: "runtime-sherpa-2.0.3",
        kind: Kind::Runtime,
        title: "voi.m.runtime",
        languages: &[],
        files: &[File {
            name: "sherpa-onnx-v2.0.3-win-x64-shared-MD-Release-no-tts-lib.tar.bz2",
            url: concat!(
                "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.3/",
                "sherpa-onnx-v2.0.3-win-x64-shared-MD-Release-no-tts-lib.tar.bz2"
            ),
            size: 7_618_597,
            digest: Digest::Sha256(
                "ebf6e870716c0a733b73048acff8efdd7d45febad8c7f06723e028194f09f045",
            ),
            archive: true,
        }],
        license: "Apache-2.0 (sherpa-onnx), MIT (onnxruntime)",
        license_note: None,
        source: "github.com/k2-fsa/sherpa-onnx",
        approx_ram_mb: 30,
        needs_runtime: false,
        recommended: true,
    },
    Item {
        id: "vad-silero",
        kind: Kind::Vad,
        title: "voi.m.vad",
        languages: &[],
        files: &[File {
            name: "silero_vad.onnx",
            url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx",
            size: 643_854,
            digest: Digest::Sha256(
                "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6",
            ),
            archive: false,
        }],
        license: "MIT (Silero VAD)",
        license_note: None,
        source: "github.com/snakers4/silero-vad · github.com/k2-fsa/sherpa-onnx",
        approx_ram_mb: 10,
        needs_runtime: true,
        recommended: true,
    },
    Item {
        id: "whisper-tiny",
        kind: Kind::Stt,
        title: "voi.m.whisperTiny",
        languages: &["multi"],
        files: &[
            File {
                name: "tiny-encoder.int8.onnx",
                url: hf!(
                    "tiny",
                    "65176e2deb88badc814a94058666cadccc29b61c",
                    "tiny-encoder.int8.onnx"
                ),
                size: 12_937_772,
                digest: Digest::Sha256(
                    "d24fb083ae3b1041fc24e97971d60e280c9342201fbb67b0ab428a8b4a51a434",
                ),
                archive: false,
            },
            File {
                name: "tiny-decoder.int8.onnx",
                url: hf!(
                    "tiny",
                    "65176e2deb88badc814a94058666cadccc29b61c",
                    "tiny-decoder.int8.onnx"
                ),
                size: 89_855_401,
                digest: Digest::Sha256(
                    "d2fece8dd42771f1df975c6c0445770d0c292bf7547c2cae04a6c0cc57540925",
                ),
                archive: false,
            },
            File {
                name: "tiny-tokens.txt",
                url: hf!(
                    "tiny",
                    "65176e2deb88badc814a94058666cadccc29b61c",
                    "tiny-tokens.txt"
                ),
                size: TOKENS_SIZE,
                digest: Digest::GitBlob(WHISPER_TOKENS),
                archive: false,
            },
        ],
        license: "MIT (OpenAI Whisper weights)",
        license_note: Some("voi.lic.mirror"),
        source: "huggingface.co/csukuangfj/sherpa-onnx-whisper-tiny",
        approx_ram_mb: 250,
        needs_runtime: true,
        recommended: false,
    },
    Item {
        id: "whisper-base",
        kind: Kind::Stt,
        title: "voi.m.whisperBase",
        languages: &["multi"],
        files: &[
            File {
                name: "base-encoder.int8.onnx",
                url: hf!(
                    "base",
                    "bb53ee204431c90d314c1cc08d28d23e5b7927cc",
                    "base-encoder.int8.onnx"
                ),
                size: 29_120_534,
                digest: Digest::Sha256(
                    "0b8fb1304b6109976038efff5ace81720e00386f3ff6b54ee8c75291ca0a1e11",
                ),
                archive: false,
            },
            File {
                name: "base-decoder.int8.onnx",
                url: hf!(
                    "base",
                    "bb53ee204431c90d314c1cc08d28d23e5b7927cc",
                    "base-decoder.int8.onnx"
                ),
                size: 130_672_026,
                digest: Digest::Sha256(
                    "9759d217388a01b3a4c7c15533201067b48ae819c4daafc8624e64b9409dc02d",
                ),
                archive: false,
            },
            File {
                name: "base-tokens.txt",
                url: hf!(
                    "base",
                    "bb53ee204431c90d314c1cc08d28d23e5b7927cc",
                    "base-tokens.txt"
                ),
                size: TOKENS_SIZE,
                digest: Digest::GitBlob(WHISPER_TOKENS),
                archive: false,
            },
        ],
        license: "MIT (OpenAI Whisper weights)",
        license_note: Some("voi.lic.mirror"),
        source: "huggingface.co/csukuangfj/sherpa-onnx-whisper-base",
        approx_ram_mb: 400,
        needs_runtime: true,
        recommended: false,
    },
    Item {
        id: "whisper-small",
        kind: Kind::Stt,
        title: "voi.m.whisperSmall",
        languages: &["multi"],
        files: &[
            File {
                name: "small-encoder.int8.onnx",
                url: hf!(
                    "small",
                    "8f3c18b358db4d1f2fc1eae49d75cd20989e4309",
                    "small-encoder.int8.onnx"
                ),
                size: 112_442_483,
                digest: Digest::Sha256(
                    "4cbe7b22fa9026b843b60a68640c747de05bafb1a11b57edc0e66c232d9f33a9",
                ),
                archive: false,
            },
            File {
                name: "small-decoder.int8.onnx",
                url: hf!(
                    "small",
                    "8f3c18b358db4d1f2fc1eae49d75cd20989e4309",
                    "small-decoder.int8.onnx"
                ),
                size: 262_226_114,
                digest: Digest::Sha256(
                    "acad50b5c782696e91b55914cc5ab4f756f1532f76e22aa6fc615f39fb69a8ee",
                ),
                archive: false,
            },
            File {
                name: "small-tokens.txt",
                url: hf!(
                    "small",
                    "8f3c18b358db4d1f2fc1eae49d75cd20989e4309",
                    "small-tokens.txt"
                ),
                size: TOKENS_SIZE,
                digest: Digest::GitBlob(WHISPER_TOKENS),
                archive: false,
            },
        ],
        license: "MIT (OpenAI Whisper weights)",
        license_note: Some("voi.lic.mirror"),
        source: "huggingface.co/csukuangfj/sherpa-onnx-whisper-small",
        approx_ram_mb: 800,
        needs_runtime: true,
        recommended: true,
    },
    Item {
        id: "whisper-turbo",
        kind: Kind::Stt,
        title: "voi.m.whisperTurbo",
        languages: &["multi"],
        files: &[
            File {
                name: "turbo-encoder.int8.onnx",
                url: hf!(
                    "turbo",
                    "2ca6ff69fc878651b770880507669577ac41c2ff",
                    "turbo-encoder.int8.onnx"
                ),
                size: 674_716_297,
                digest: Digest::Sha256(
                    "b02dcdf54f348741e93fe732b67d933c8dcb6735655f710640143081db38878b",
                ),
                archive: false,
            },
            File {
                name: "turbo-decoder.int8.onnx",
                url: hf!(
                    "turbo",
                    "2ca6ff69fc878651b770880507669577ac41c2ff",
                    "turbo-decoder.int8.onnx"
                ),
                size: 361_080_764,
                digest: Digest::Sha256(
                    "20accd02388482eb3a46bd615631adfdc85e1eb2c7db9ea3f02a40ffe6b81547",
                ),
                archive: false,
            },
            File {
                name: "turbo-tokens.txt",
                url: hf!(
                    "turbo",
                    "2ca6ff69fc878651b770880507669577ac41c2ff",
                    "turbo-tokens.txt"
                ),
                size: TOKENS_SIZE,
                digest: Digest::GitBlob(WHISPER_TOKENS),
                archive: false,
            },
        ],
        license: "MIT (OpenAI Whisper weights)",
        license_note: Some("voi.lic.mirror"),
        source: "huggingface.co/csukuangfj/sherpa-onnx-whisper-turbo",
        approx_ram_mb: 1600,
        needs_runtime: true,
        recommended: false,
    },
    Item {
        id: "kws-gigaspeech-3.3m",
        kind: Kind::Kws,
        title: "voi.m.kws",
        languages: &["en"],
        files: &[File {
            name: "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01.tar.bz2",
            url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/kws-models/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01.tar.bz2",
            size: 17_626_723,
            digest: Digest::Sha256(
                "f170013b4716e41b62b9bfd809687c207cef798ef9bc6534d524e17af9b6561a",
            ),
            archive: true,
        }],
        license: "Apache-2.0 (sherpa-onnx / icefall models)",
        license_note: Some("voi.lic.kwsEnglish"),
        source: "github.com/k2-fsa/sherpa-onnx (kws-models)",
        approx_ram_mb: 40,
        needs_runtime: true,
        recommended: false,
    },
];

pub fn find(id: &str) -> Option<&'static Item> {
    CATALOG.iter().find(|i| i.id == id)
}

/// Every URL S may fetch for voice comes from this catalogue; nothing else is ever downloaded.
pub fn allowed_url(url: &str) -> bool {
    CATALOG.iter().flat_map(|i| i.files).any(|f| f.url == url)
}
