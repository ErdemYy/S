//! Installing catalogue items into S's own data folder — only after the user approved that item (the shell's
//! plan → token → execute flow). Each file streams into a staging folder while its digest is computed; a file whose
//! size or digest does not match the pinned catalogue is deleted and the install fails. Archives are unpacked
//! in-process with an allowlist: regular files only, flat names, expected extensions, size caps — never paths,
//! links or executables other than the runtime's DLLs. Only a fully verified item is moved into place.
use crate::catalog::{Digest, File, Item, Kind, find};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind", content = "status")]
#[serde(rename = "VoiceFetchError")]
pub enum FetchError {
    Url,
    Connect,
    Http(u16),
    TooLarge,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceInstallError")]
pub enum InstallError {
    NotInCatalog,
    /// the item needs the runtime, which is not installed
    NeedsRuntime,
    Fetch(FetchError),
    /// size or digest mismatch: the file was deleted
    Integrity,
    /// the archive held something outside the allowlist or lacked a required file
    Archive,
    Io,
    Cancelled,
    /// hashing is unavailable on this system
    Unsupported,
}

/// Download transport (HTTPS in S; a local stand-in in tests).
pub trait Fetch: Send + Sync {
    fn get(
        &self,
        url: &str,
        max: u64,
        cancel: &Arc<AtomicBool>,
        on: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<(), FetchError>;
    /// The rest of `url` from byte `from` on, for a transfer that broke off. `None` = this transport cannot.
    fn resume(
        &self,
        _url: &str,
        _from: u64,
        _max: u64,
        _cancel: &Arc<AtomicBool>,
        _on: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Option<Result<(), FetchError>> {
        None
    }
}

/// Attempts in a row without a single new byte before an interrupted download is given up.
const RESUME_TRIES: u32 = 5;

/// The real transport (WinHTTP).
pub struct Https;

impl Fetch for Https {
    #[cfg(windows)]
    fn get(
        &self,
        url: &str,
        max: u64,
        cancel: &Arc<AtomicBool>,
        on: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<(), FetchError> {
        crate::win::http::get(url, 0, max, cancel, on)
    }
    #[cfg(windows)]
    fn resume(
        &self,
        url: &str,
        from: u64,
        max: u64,
        cancel: &Arc<AtomicBool>,
        on: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Option<Result<(), FetchError>> {
        Some(crate::win::http::get(url, from, max, cancel, on))
    }
    #[cfg(not(windows))]
    fn get(
        &self,
        _: &str,
        _: u64,
        _: &Arc<AtomicBool>,
        _: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<(), FetchError> {
        Err(FetchError::Connect)
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "VoiceProgress")]
pub struct Progress {
    pub item: String,
    /// 1-based file being fetched
    pub file: u32,
    pub files: u32,
    pub done: f64,
    pub total: f64,
    /// "download" | "verify" | "unpack"
    pub stage: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Marker {
    id: String,
    files: Vec<(String, u64)>,
}

const MARKER: &str = ".s-voice.json";
/// Unpack caps (the pinned archives are far below them).
const MAX_ENTRY: u64 = 400 * 1024 * 1024;
const MAX_UNPACKED: u64 = 600 * 1024 * 1024;
const MAX_ENTRIES: usize = 4000;

pub struct Store {
    pub root: PathBuf,
}

fn kind_dir(k: Kind) -> &'static str {
    match k {
        Kind::Runtime => "runtime",
        Kind::Stt => "stt",
        Kind::Vad => "vad",
        Kind::Kws => "kws",
    }
}

/// A flat, harmless file name (no path, no leading dot, bounded).
pub fn safe_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 128
        && !n.starts_with('.')
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

impl Store {
    pub fn new(root: PathBuf) -> Store {
        Store { root }
    }

    pub fn dir(&self, it: &Item) -> PathBuf {
        self.root.join(kind_dir(it.kind)).join(it.id)
    }

    fn marker(&self, it: &Item) -> Option<Marker> {
        let m: Marker =
            serde_json::from_slice(&std::fs::read(self.dir(it).join(MARKER)).ok()?).ok()?;
        (m.id == it.id).then_some(m)
    }

    /// Installed and intact (every recorded file present with its recorded size)? Returns the bytes on disk.
    pub fn installed(&self, it: &Item) -> Option<u64> {
        let m = self.marker(it)?;
        let d = self.dir(it);
        let mut sum = 0;
        for (n, size) in &m.files {
            if !safe_name(n) {
                return None;
            }
            let md = std::fs::symlink_metadata(d.join(n)).ok()?;
            if !md.is_file() || md.len() != *size {
                return None;
            }
            sum += size;
        }
        Some(sum)
    }

    /// Path of an installed file (only names S recorded itself).
    pub fn file(&self, it: &Item, name: &str) -> Option<PathBuf> {
        let m = self.marker(it)?;
        m.files
            .iter()
            .any(|(n, _)| n == name)
            .then(|| self.dir(it).join(name))
    }

    pub fn names(&self, it: &Item) -> Vec<String> {
        self.marker(it)
            .map(|m| m.files.into_iter().map(|f| f.0).collect())
            .unwrap_or_default()
    }

    /// Bytes an item occupies (installed or partial) — for the removal plan.
    pub fn bytes(&self, it: &Item) -> u64 {
        dir_bytes(&self.dir(it))
    }

    /// Download, verify and (for archives) unpack one item.
    pub fn install(
        &self,
        it: &Item,
        fetch: &dyn Fetch,
        cancel: &Arc<AtomicBool>,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<u64, InstallError> {
        if find(it.id).is_none() {
            return Err(InstallError::NotInCatalog);
        }
        if it.needs_runtime && !self.runtime_ready() {
            return Err(InstallError::NeedsRuntime);
        }
        let stage = self.root.join(".staging").join(it.id);
        let _ = std::fs::remove_dir_all(&stage);
        std::fs::create_dir_all(&stage).map_err(|_| InstallError::Io)?;
        let r = self.fill(it, &stage, fetch, cancel, progress);
        let r = r.and_then(|files| {
            let m = Marker {
                id: it.id.into(),
                files,
            };
            std::fs::write(
                stage.join(MARKER),
                serde_json::to_vec(&m).map_err(|_| InstallError::Io)?,
            )
            .map_err(|_| InstallError::Io)?;
            let dest = self.dir(it);
            let _ = std::fs::remove_dir_all(&dest);
            std::fs::create_dir_all(dest.parent().ok_or(InstallError::Io)?)
                .map_err(|_| InstallError::Io)?;
            std::fs::rename(&stage, &dest).map_err(|_| InstallError::Io)?;
            self.installed(it).ok_or(InstallError::Io)
        });
        // nothing unverified is left behind
        let _ = std::fs::remove_dir_all(&stage);
        r
    }

    fn fill(
        &self,
        it: &Item,
        stage: &Path,
        fetch: &dyn Fetch,
        cancel: &Arc<AtomicBool>,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Vec<(String, u64)>, InstallError> {
        let total = it.size() as f64;
        let mut before = 0u64;
        let mut out = Vec::new();
        for (i, f) in it.files.iter().enumerate() {
            if cancel.load(Ordering::SeqCst) {
                return Err(InstallError::Cancelled);
            }
            if !safe_name(f.name) || !crate::catalog::allowed_url(f.url) {
                return Err(InstallError::NotInCatalog);
            }
            let path = stage.join(f.name);
            let base = before;
            let mut tick = |done: u64, stage_name: &'static str| {
                progress(Progress {
                    item: it.id.into(),
                    file: i as u32 + 1,
                    files: it.files.len() as u32,
                    done: (base + done) as f64,
                    total,
                    stage: stage_name,
                })
            };
            download(f, &path, fetch, cancel, &mut tick)?;
            before += f.size;
            if f.archive {
                tick(f.size, "unpack");
                let got = unpack(&path, stage, it.kind);
                let _ = std::fs::remove_file(&path);
                out.extend(got?);
            } else {
                out.push((f.name.to_string(), f.size));
            }
        }
        check_required(it.kind, &out)?;
        Ok(out)
    }

    /// Delete an item's folder (S's own downloaded data; the shell asks for approval first).
    pub fn remove(&self, it: &Item) -> Result<u64, InstallError> {
        let d = self.dir(it);
        let n = dir_bytes(&d);
        if d.exists() {
            std::fs::remove_dir_all(&d).map_err(|_| InstallError::Io)?;
        }
        Ok(n)
    }

    pub fn runtime_ready(&self) -> bool {
        crate::catalog::CATALOG
            .iter()
            .any(|i| i.kind == Kind::Runtime && self.installed(i).is_some())
    }

    /// Folder of the installed runtime.
    pub fn runtime_dir(&self) -> Option<PathBuf> {
        crate::catalog::CATALOG
            .iter()
            .find(|i| i.kind == Kind::Runtime && self.installed(i).is_some())
            .map(|i| self.dir(i))
    }
}

fn dir_bytes(d: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(d) else {
        return 0;
    };
    rd.flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

enum H {
    #[cfg(windows)]
    W(crate::win::hash::Hasher),
}

fn hasher(d: &Digest) -> Option<H> {
    #[cfg(windows)]
    {
        match d {
            Digest::Sha256(_) => crate::win::hash::Hasher::sha256().map(H::W),
            Digest::GitBlob(_) => crate::win::hash::Hasher::sha1().map(H::W),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = d;
        None
    }
}

fn download(
    f: &File,
    path: &Path,
    fetch: &dyn Fetch,
    cancel: &Arc<AtomicBool>,
    tick: &mut dyn FnMut(u64, &'static str),
) -> Result<(), InstallError> {
    let mut h = hasher(&f.digest).ok_or(InstallError::Unsupported)?;
    let feed = |h: &mut H, b: &[u8]| -> bool {
        match h {
            #[cfg(windows)]
            H::W(x) => x.update(b),
        }
    };
    if let Digest::GitBlob(_) = f.digest {
        let head = format!("blob {}\0", f.size);
        if !feed(&mut h, head.as_bytes()) {
            return Err(InstallError::Unsupported);
        }
    }
    let mut out =
        std::io::BufWriter::new(std::fs::File::create(path).map_err(|_| InstallError::Io)?);
    let mut n = 0u64;
    let got = std::cell::Cell::new(0u64);
    let mut io_failed = false;
    let mut last = 0u64;
    let mut on = |b: &[u8]| {
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        if out.write_all(b).is_err() || !feed(&mut h, b) {
            io_failed = true;
            return false;
        }
        n += b.len() as u64;
        if n - last >= 512 * 1024 || n == f.size {
            last = n;
            tick(n, "download");
        }
        got.set(n);
        true
    };
    let mut r = fetch.get(f.url, f.size, cancel, &mut on);
    // a broken connection continues where it stopped; the digest below still covers the whole file
    let mut tries = 0;
    while (matches!(r, Err(FetchError::Connect)) || (r.is_ok() && got.get() < f.size))
        && got.get() > 0
        && tries < RESUME_TRIES
    {
        let at = got.get();
        for _ in 0..tries * 20 {
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        if cancel.load(Ordering::SeqCst) {
            break;
        }
        match fetch.resume(f.url, at, f.size - at, cancel, &mut on) {
            Some(x) => r = x,
            None => break,
        }
        tries = if got.get() > at { 1 } else { tries + 1 };
    }
    let flushed = out.flush().is_ok();
    drop(out);
    let fail = |e: InstallError| {
        let _ = std::fs::remove_file(path);
        Err(e)
    };
    if cancel.load(Ordering::SeqCst) {
        return fail(InstallError::Cancelled);
    }
    if io_failed || !flushed {
        return fail(InstallError::Io);
    }
    match r {
        Ok(()) => {}
        Err(FetchError::Cancelled) => return fail(InstallError::Cancelled),
        Err(FetchError::TooLarge) => return fail(InstallError::Integrity),
        Err(e) => return fail(InstallError::Fetch(e)),
    }
    tick(n, "verify");
    let hex = match h {
        #[cfg(windows)]
        H::W(x) => x.hex(),
    };
    let want = match f.digest {
        Digest::Sha256(x) | Digest::GitBlob(x) => x,
    };
    if n != f.size || hex.as_deref() != Some(want) {
        return fail(InstallError::Integrity);
    }
    Ok(())
}

/// Which archive members an item may contain (by flat file name).
fn wanted(kind: Kind, path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    match kind {
        // the runtime's shared libraries live in `lib/`
        Kind::Runtime => {
            lower.ends_with(".dll")
                && path
                    .parent()
                    .and_then(|p| p.file_name())
                    .is_some_and(|p| p == "lib")
        }
        Kind::Kws => lower.ends_with(".onnx") || lower == "tokens.txt",
        Kind::Stt | Kind::Vad => false,
    }
}

/// Unpack an archive's allowed members flat into `dest`.
pub fn unpack(archive: &Path, dest: &Path, kind: Kind) -> Result<Vec<(String, u64)>, InstallError> {
    let f = std::fs::File::open(archive).map_err(|_| InstallError::Io)?;
    let mut a = tar::Archive::new(bzip2::read::BzDecoder::new(std::io::BufReader::new(f)));
    let mut out: Vec<(String, u64)> = Vec::new();
    let mut total = 0u64;
    let entries = a.entries().map_err(|_| InstallError::Archive)?;
    for (i, e) in entries.enumerate() {
        if i >= MAX_ENTRIES {
            return Err(InstallError::Archive);
        }
        let mut e = e.map_err(|_| InstallError::Archive)?;
        let path = e.path().map_err(|_| InstallError::Archive)?.into_owned();
        // anything that is not a regular file (links, devices, directories) is never written
        if !e.header().entry_type().is_file() || !wanted(kind, &path) {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(InstallError::Archive)?
            .to_string();
        if !safe_name(&name) || out.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            return Err(InstallError::Archive);
        }
        let size = e.size();
        total += size;
        if size > MAX_ENTRY || total > MAX_UNPACKED {
            return Err(InstallError::Archive);
        }
        let mut w = std::fs::File::create(dest.join(&name)).map_err(|_| InstallError::Io)?;
        let copied =
            std::io::copy(&mut (&mut e).take(size), &mut w).map_err(|_| InstallError::Io)?;
        if copied != size {
            return Err(InstallError::Archive);
        }
        out.push((name, size));
    }
    Ok(out)
}

fn check_required(kind: Kind, files: &[(String, u64)]) -> Result<(), InstallError> {
    let has = |n: &str| files.iter().any(|(f, _)| f.eq_ignore_ascii_case(n));
    let ok = match kind {
        Kind::Runtime => has("sherpa-onnx-c-api.dll") && has("onnxruntime.dll"),
        Kind::Kws => kws_pick(files.iter().map(|f| f.0.as_str())).is_some(),
        Kind::Stt => files.len() == 3,
        Kind::Vad => files.len() == 1,
    };
    ok.then_some(()).ok_or(InstallError::Archive)
}

/// Encoder / decoder / joiner / tokens of a keyword-spotting model (int8 preferred, the 16-frame chunk model).
pub fn kws_pick<'a>(names: impl Iterator<Item = &'a str> + Clone) -> Option<[&'a str; 4]> {
    let pick = |part: &str| {
        let mut c: Vec<&str> = names
            .clone()
            .filter(|n| n.starts_with(part) && n.ends_with(".onnx"))
            .collect();
        c.sort_by_key(|n| (!n.contains(".int8."), !n.contains("chunk-16-left-64"), *n));
        c.first().copied()
    };
    let tokens = names.clone().find(|n| *n == "tokens.txt")?;
    Some([pick("encoder")?, pick("decoder")?, pick("joiner")?, tokens])
}

/// Paths of the installed Whisper files (encoder, decoder, tokens).
pub fn stt_paths(s: &Store, it: &Item) -> Option<[PathBuf; 3]> {
    if it.kind != Kind::Stt {
        return None;
    }
    s.installed(it)?;
    let p = |suffix: &str| {
        it.files
            .iter()
            .find(|f| f.name.ends_with(suffix))
            .and_then(|f| s.file(it, f.name))
    };
    Some([
        p("-encoder.int8.onnx")?,
        p("-decoder.int8.onnx")?,
        p("-tokens.txt")?,
    ])
}

#[cfg(all(test, windows))]
mod resume_tests {
    use super::*;
    use crate::win::hash::Hasher;

    /// Breaks off after every `step` bytes; after `dead` bytes it delivers nothing more.
    struct Flaky {
        data: Vec<u8>,
        step: usize,
        dead: usize,
    }
    impl Flaky {
        fn send(&self, from: usize, on: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), FetchError> {
            let end = (from + self.step).min(self.data.len()).min(self.dead);
            if end > from {
                on(&self.data[from..end]);
            }
            if end == self.data.len() {
                Ok(())
            } else {
                Err(FetchError::Connect)
            }
        }
    }
    impl Fetch for Flaky {
        fn get(
            &self,
            _: &str,
            _: u64,
            _: &Arc<AtomicBool>,
            on: &mut dyn FnMut(&[u8]) -> bool,
        ) -> Result<(), FetchError> {
            self.send(0, on)
        }
        fn resume(
            &self,
            _: &str,
            from: u64,
            _: u64,
            _: &Arc<AtomicBool>,
            on: &mut dyn FnMut(&[u8]) -> bool,
        ) -> Option<Result<(), FetchError>> {
            Some(self.send(from as usize, on))
        }
    }

    fn run(data: Vec<u8>, expect: &[u8], dead: usize, cancel: bool) -> Result<(), InstallError> {
        let mut h = Hasher::sha256().unwrap();
        assert!(h.update(expect));
        let f = File {
            name: "x.bin",
            url: "https://example.invalid/x",
            size: expect.len() as u64,
            digest: Digest::Sha256(Box::leak(h.hex().unwrap().into_boxed_str())),
            archive: false,
        };
        let path = std::env::temp_dir().join(format!(
            "s-test-resume-{}-{dead}-{cancel}-{}",
            std::process::id(),
            data[1500]
        ));
        let c = Arc::new(AtomicBool::new(false));
        let flaky = Flaky {
            data,
            step: 1000,
            dead,
        };
        let r = download(&f, &path, &flaky, &c, &mut |_, _| {
            c.store(cancel, Ordering::SeqCst)
        });
        assert_eq!(path.exists(), r.is_ok(), "a failed file is removed");
        let _ = std::fs::remove_file(&path);
        r
    }

    #[test]
    fn a_broken_transfer_continues_and_is_still_verified_as_a_whole() {
        let good: Vec<u8> = (0..3500u32).map(|i| (i % 251) as u8).collect();
        assert_eq!(run(good.clone(), &good, usize::MAX, false), Ok(()));
        // a wrong byte in a resumed part is caught
        let mut bad = good.clone();
        bad[1500] ^= 1;
        assert_eq!(
            run(bad, &good, usize::MAX, false),
            Err(InstallError::Integrity)
        );
    }

    #[test]
    fn a_dead_connection_is_given_up() {
        let good: Vec<u8> = (0..3500u32).map(|i| (i % 251) as u8).collect();
        assert_eq!(
            run(good.clone(), &good, 2000, false),
            Err(InstallError::Fetch(FetchError::Connect))
        );
    }
}
