//! Install flow with a local stand-in transport (no network): digest / size enforcement, nothing unverified left
//! behind, archive allowlist (no links, no paths, no unexpected files), cancel, removal.
use s_voice::catalog::{Kind, find};
use s_voice::install::{Fetch, FetchError, InstallError, Store, kws_pick, safe_name, unpack};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Serves fixed bytes for any URL.
struct Fixed(Vec<u8>);
impl Fetch for Fixed {
    fn get(
        &self,
        _: &str,
        max: u64,
        cancel: &Arc<AtomicBool>,
        on: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<(), FetchError> {
        for c in self.0.chunks(4096) {
            if cancel.load(Ordering::SeqCst) {
                return Err(FetchError::Cancelled);
            }
            if !on(c) {
                return Err(FetchError::Cancelled);
            }
        }
        if self.0.len() as u64 > max {
            return Err(FetchError::TooLarge);
        }
        Ok(())
    }
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("s-test-voice-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn names_are_flat() {
    assert!(safe_name("silero_vad.onnx"));
    for bad in [
        "",
        "..",
        ".hidden",
        "a/b",
        "a\\b",
        "c:x",
        "a b",
        &"x".repeat(129),
    ] {
        assert!(!safe_name(bad), "{bad}");
    }
}

#[test]
fn integrity_mismatch_leaves_nothing() {
    let root = tmp("integrity");
    let s = Store::new(root.clone());
    let it = find("runtime-sherpa-2.0.3").unwrap();
    // wrong bytes of the wrong size
    let r = s.install(
        it,
        &Fixed(vec![7u8; 1000]),
        &Arc::new(AtomicBool::new(false)),
        &mut |_| {},
    );
    assert_eq!(r, Err(InstallError::Integrity));
    assert!(s.installed(it).is_none());
    assert_eq!(s.bytes(it), 0);
    assert!(
        !root.join(".staging").join(it.id).exists(),
        "staging removed"
    );
    // a model needing the runtime is refused before any download
    let vad = find("vad-silero").unwrap();
    assert_eq!(
        s.install(
            vad,
            &Fixed(vec![]),
            &Arc::new(AtomicBool::new(false)),
            &mut |_| {}
        ),
        Err(InstallError::NeedsRuntime)
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn oversize_and_cancel() {
    let root = tmp("cancel");
    let s = Store::new(root.clone());
    let it = find("runtime-sherpa-2.0.3").unwrap();
    let big = vec![0u8; it.size() as usize + 10];
    assert_eq!(
        s.install(
            it,
            &Fixed(big),
            &Arc::new(AtomicBool::new(false)),
            &mut |_| {}
        ),
        Err(InstallError::Integrity)
    );
    let c = Arc::new(AtomicBool::new(true));
    assert_eq!(
        s.install(it, &Fixed(vec![1; 10]), &c, &mut |_| {}),
        Err(InstallError::Cancelled)
    );
    assert!(s.installed(it).is_none());
    let _ = std::fs::remove_dir_all(root);
}

fn archive(path: &Path, members: &[(&str, &[u8])], link: Option<&str>) {
    let f = std::fs::File::create(path).unwrap();
    let bz = bzip2::write::BzEncoder::new(f, bzip2::Compression::fast());
    let mut b = tar::Builder::new(bz);
    for (name, data) in members {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_entry_type(tar::EntryType::Regular);
        h.set_cksum();
        b.append_data(&mut h, name, *data).unwrap();
    }
    if let Some(l) = link {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::Symlink);
        h.set_size(0);
        b.append_link(&mut h, l, "C:/Windows/System32/x.dll")
            .unwrap();
    }
    b.into_inner().unwrap().finish().unwrap();
}

#[test]
fn archive_allowlist() {
    let d = tmp("unpack");
    let a = d.join("rt.tar.bz2");
    archive(
        &a,
        &[
            ("sherpa/lib/sherpa-onnx-c-api.dll", b"MZ1"),
            ("sherpa/lib/onnxruntime.dll", b"MZ22"),
            ("sherpa/bin/sherpa-onnx.exe", b"MZ333"),
            ("sherpa/lib/readme.txt", b"x"),
            ("sherpa/include/c-api.h", b"h"),
        ],
        Some("sherpa/lib/evil.dll"),
    );
    let out = d.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let got = unpack(&a, &out, Kind::Runtime).unwrap();
    let mut names: Vec<_> = got.iter().map(|g| g.0.as_str()).collect();
    names.sort();
    assert_eq!(
        names,
        ["onnxruntime.dll", "sherpa-onnx-c-api.dll"],
        "only the runtime DLLs"
    );
    let on_disk: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(on_disk.len(), 2, "no exe, no link, no header: {on_disk:?}");

    // duplicate flat names (two folders, same file) are refused instead of overwriting
    let b = d.join("dup.tar.bz2");
    archive(
        &b,
        &[
            ("a/lib/onnxruntime.dll", b"1"),
            ("b/lib/onnxruntime.dll", b"2"),
        ],
        None,
    );
    let out2 = d.join("out2");
    std::fs::create_dir_all(&out2).unwrap();
    assert_eq!(unpack(&b, &out2, Kind::Runtime), Err(InstallError::Archive));

    // a keyword model takes .onnx + tokens.txt only
    let k = d.join("kws.tar.bz2");
    archive(
        &k,
        &[
            ("m/encoder-epoch-12-avg-2-chunk-16-left-64.onnx", b"e"),
            ("m/encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx", b"e8"),
            ("m/decoder-epoch-12-avg-2-chunk-16-left-64.onnx", b"d"),
            ("m/joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx", b"j8"),
            ("m/tokens.txt", b"t"),
            ("m/test_wavs/0.wav", b"RIFF"),
            ("m/keywords.txt", b"k"),
        ],
        None,
    );
    let out3 = d.join("out3");
    std::fs::create_dir_all(&out3).unwrap();
    let got = unpack(&k, &out3, Kind::Kws).unwrap();
    assert_eq!(got.len(), 5);
    let p = kws_pick(got.iter().map(|g| g.0.as_str())).unwrap();
    assert_eq!(
        p[0], "encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
        "int8 preferred"
    );
    assert_eq!(p[3], "tokens.txt");
    // not an archive at all
    std::fs::write(d.join("junk"), b"not bz2").unwrap();
    assert_eq!(
        unpack(&d.join("junk"), &out3, Kind::Kws),
        Err(InstallError::Archive)
    );
    let _ = std::fs::remove_dir_all(d);
}
