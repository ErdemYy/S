//! Synthetic data in `%TEMP%\s-test-*` only; DPAPI is the real Windows one, the Recycle Bin is a fake.
use crate::archive::{self, ArcError, Ctl, Entry, Header, Manifest, ManifestCategory};
use crate::crypto::{self, KeyError, Opener, Protect, Sealer, Wrap};
use crate::model::*;
use crate::store::Files;
use crate::*;
use s_persistence::{Db, LATEST_VERSION};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DAY: f64 = 86_400_000.0;
/// 2026-12-07 00:00 UTC, a Monday
const MON: f64 = 1_796_601_600_000.0;
const PW: &str = "doğru at pili";

struct Fake {
    now: Mutex<f64>,
    free: AtomicU64,
    recycled: Mutex<Vec<PathBuf>>,
    events: Mutex<Vec<BackupEvent>>,
    changed: AtomicUsize,
}
impl Host for Fake {
    fn now(&self) -> f64 {
        *self.now.lock().unwrap()
    }
    fn stamp(&self, ms: f64) -> String {
        format!("{ms:.0}")
    }
    fn daily(&self, h: u8, m: u8, after: f64) -> Option<f64> {
        let t = (after / DAY).floor() * DAY + (h as f64 * 60.0 + m as f64) * 60_000.0;
        Some(if t > after { t } else { t + DAY })
    }
    fn weekday(&self, ms: f64) -> u8 {
        (((ms - MON) / DAY).floor() as i64).rem_euclid(7) as u8 + 1
    }
    fn free(&self, _: &Path) -> Option<u64> {
        Some(self.free.load(Ordering::SeqCst))
    }
    fn recycle(&self, p: &Path) -> bool {
        self.recycled.lock().unwrap().push(p.to_path_buf());
        std::fs::remove_file(p).is_ok()
    }
    fn changed(&self) {
        self.changed.fetch_add(1, Ordering::SeqCst);
    }
    fn event(&self, e: BackupEvent) {
        self.events.lock().unwrap().push(e);
    }
}

struct Rig {
    root: PathBuf,
    data: PathBuf,
    target: PathBuf,
    host: Arc<Fake>,
    e: Arc<Engine>,
}
impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
fn tmp(n: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("s-test-bk-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    s_security::scope::canonical(&p).unwrap()
}
fn rig(n: &str) -> Rig {
    let root = tmp(n);
    let (data, target) = (root.join("data"), root.join("target"));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&target).unwrap();
    let (db, _) = Db::open(&data.join("s.db"), "t").unwrap();
    db.meta_set("control.snippets", r#"["first"]"#).unwrap();
    drop(db);
    let host = Arc::new(Fake {
        now: Mutex::new(MON),
        free: AtomicU64::new(1 << 40),
        recycled: Mutex::default(),
        events: Mutex::default(),
        changed: AtomicUsize::new(0),
    });
    let e = Engine::new(&data, "0.0.0-test", host.clone());
    e.set_target(&target).unwrap();
    Rig {
        root,
        data,
        target,
        host,
        e,
    }
}
impl Rig {
    fn wait(&self) {
        let t = Instant::now();
        while self.e.status().op.is_some() {
            assert!(t.elapsed() < Duration::from_secs(60), "operation hangs");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn snippet(&self) -> String {
        let (db, _) = Db::open(&self.data.join("s.db"), "t").unwrap();
        db.meta_get("control.snippets").unwrap().unwrap_or_default()
    }
    fn set_snippet(&self, v: &str) {
        let (db, _) = Db::open(&self.data.join("s.db"), "t").unwrap();
        db.meta_set("control.snippets", v).unwrap();
    }
    fn backup(&self, p: BackupProtection) -> BackupRecord {
        self.e.create(req(p)).unwrap();
        self.wait();
        let h = self.e.history();
        assert_eq!(h[0].state, BackupOpState::Completed, "{:?}", h[0]);
        let id = h[0].backup_id.clone().unwrap();
        self.e
            .list()
            .into_iter()
            .find(|r| r.record.id == id)
            .unwrap()
            .record
    }
    fn last(&self) -> (BackupOpState, Option<String>) {
        let h = self.e.history().remove(0);
        (h.state, h.reason)
    }
    fn files(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.target)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    }
    fn plan(&self, id: &str, pw: Option<&str>) -> BackupRestorePlan {
        self.e.prepare_restore(id, pw.map(String::from)).unwrap();
        self.wait();
        self.e
            .status()
            .plan
            .unwrap_or_else(|| panic!("{:?}", self.last()))
    }
    fn boot(&self) -> BootOutcome {
        boot(&self.data, "t", self.host.now())
    }
}
fn req(p: BackupProtection) -> BackupRequest {
    BackupRequest {
        categories: BackupCategory::all(),
        chats: None,
        notes: None,
        protection: p,
        password: (p == BackupProtection::Password).then(|| PW.to_owned()),
        plain_ack: p == BackupProtection::None,
    }
}
fn failed(f: Fail) -> (BackupOpState, Option<String>) {
    (BackupOpState::Failed, Some(f.key().into()))
}

// ── crypto and container ──

#[test]
fn stream_round_trips_at_every_chunk_edge_and_detects_any_change() {
    let (key, nonce, aad) = (crypto::random(32), crypto::random(19), [7u8; 32]);
    for n in [
        0,
        1,
        crypto::CHUNK - 1,
        crypto::CHUNK,
        crypto::CHUNK + 1,
        3 * crypto::CHUNK,
    ] {
        let data: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
        let mut s = Sealer::new(Vec::new(), Some(&key), &nonce, aad).unwrap();
        s.write_all(&data).unwrap();
        let c = s.finish().unwrap();
        let open = |c: &[u8], aad| {
            let mut v = Vec::new();
            Opener::new(c, c.len() as u64, Some(&key), &nonce, aad)
                .unwrap()
                .read_to_end(&mut v)
                .map(|_| v)
        };
        assert_eq!(open(&c, aad).unwrap(), data, "{n}");
        assert!(open(&c, [8u8; 32]).is_err(), "header bound");
        assert!(open(&c[..c.len() - 1], aad).is_err());
        assert!(
            open(&[], aad).is_err(),
            "an empty file is not an empty stream"
        );
        let mut x = c.clone();
        x[n / 2] ^= 1;
        assert!(open(&x, aad).is_err());
        if n == 3 * crypto::CHUNK {
            let k = crypto::CHUNK + 16;
            assert!(open(&c[..k], aad).is_err(), "cut at a chunk border");
            let mut y = c.clone();
            let (a, b) = y.split_at_mut(k);
            a.swap_with_slice(&mut b[..k]);
            assert!(open(&y, aad).is_err(), "chunks swapped");
        }
    }
}

#[test]
fn keys_open_only_for_the_right_secret_and_archive() {
    let (k, w) = crypto::new_key(&Protect::Password(PW), "id1").unwrap();
    assert_eq!(crypto::open_key(&w, "id1", Some(PW)).unwrap(), k);
    assert_eq!(
        crypto::open_key(&w, "id1", None).err(),
        Some(KeyError::NeedPassword)
    );
    assert_eq!(
        crypto::open_key(&w, "id1", Some("wrong")).err(),
        Some(KeyError::WrongPassword)
    );
    assert_eq!(
        crypto::open_key(&w, "id2", Some(PW)).err(),
        Some(KeyError::WrongPassword)
    );
    // a hostile header cannot ask for 4 GiB of memory, nor for a trivial derivation
    let Wrap::Password {
        t,
        p,
        salt,
        nonce,
        key,
        ..
    } = w
    else {
        panic!()
    };
    for m in [1, 4 << 20] {
        let w = Wrap::Password {
            m_kib: m,
            t,
            p,
            salt: salt.clone(),
            nonce: nonce.clone(),
            key: key.clone(),
        };
        assert_eq!(
            crypto::open_key(&w, "id1", Some(PW)).err(),
            Some(KeyError::Unsupported)
        );
    }
    let (k, w) = crypto::new_key(&Protect::Account, "id1").unwrap();
    assert_eq!(crypto::open_key(&w, "id1", None).unwrap(), k);
    assert_eq!(
        crypto::open_key(&w, "id2", None).err(),
        Some(KeyError::OtherAccount)
    );
    assert!(
        !serde_json::to_string(&w)
            .unwrap()
            .contains(&crypto::hex(&k.unwrap()))
    );
}

/// Hand-build an unencrypted archive (what an attacker can do): any manifest, any body.
fn forge(p: &Path, manifest: &str, body: &[u8]) {
    let h = serde_json::to_vec(&Header {
        format: 1,
        id: "0".repeat(32),
        created_at: 1.0,
        protection: Wrap::None,
        nonce: String::new(),
    })
    .unwrap();
    let mut b = archive::MAGIC.to_vec();
    b.extend((h.len() as u32).to_le_bytes());
    b.extend(h);
    b.extend((manifest.len() as u32).to_le_bytes());
    b.extend(manifest.as_bytes());
    b.extend(body);
    let s = Sha256::digest(&b);
    b.extend(s);
    std::fs::write(p, b).unwrap();
}
fn deflate(b: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(9));
    z.write_all(b).unwrap();
    z.finish().unwrap()
}
fn manifest(entries: Vec<Entry>) -> Manifest {
    Manifest {
        format: 1,
        id: "0".repeat(32),
        app_version: "x".into(),
        schema_version: LATEST_VERSION,
        created_at: 1.0,
        kind: BackupKind::Manual,
        categories: vec![ManifestCategory {
            id: BackupCategory::Control,
            records: 1,
        }],
        partial: false,
        entries,
    }
}
fn entry(name: &str, b: &[u8]) -> Entry {
    Entry {
        name: name.into(),
        size: b.len() as u64,
        sha256: crypto::hex(&Sha256::digest(b)),
    }
}
fn read(p: &Path) -> Result<(Manifest, usize), ArcError> {
    static OFF: AtomicBool = AtomicBool::new(false);
    let opened = Arc::new(AtomicUsize::new(0));
    let o = opened.clone();
    let m = archive::read(
        p,
        None,
        &mut |_| {
            o.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(std::io::sink()))
        },
        &mut Ctl {
            cancel: &OFF,
            started: Instant::now(),
            progress: &mut |_| {},
        },
    )?;
    Ok((m, opened.load(Ordering::SeqCst)))
}

#[test]
fn hostile_archives_are_refused() {
    let d = tmp("hostile");
    let p = d.join("x.sbackup");
    let body = b"hello".to_vec();
    let z = deflate(&body);
    let js = |m: &Manifest| serde_json::to_string(m).unwrap();
    forge(&p, &js(&manifest(vec![entry("data.db", &body)])), &z);
    assert_eq!(
        read(&p).unwrap().1,
        1,
        "the forged control file is accepted"
    );
    for name in [
        "../data.db",
        r"..\..\s.db",
        r"C:\Windows\x.dll",
        "/etc/x",
        r"\\srv\share\x",
        "data.db:ads",
        "DATA.DB",
        "data.db ",
        "con",
        "run.exe",
        "",
    ] {
        forge(&p, &js(&manifest(vec![entry(name, &body)])), &z);
        assert_eq!(read(&p).err(), Some(ArcError::Unsafe), "{name:?}");
    }
    let two = vec![entry("data.db", &body), entry("data.db", &body)];
    forge(&p, &js(&manifest(two)), &[z.clone(), z.clone()].concat());
    assert_eq!(read(&p).err(), Some(ArcError::Unsafe), "duplicate names");
    forge(&p, &js(&manifest(vec![])), &z);
    assert_eq!(read(&p).err(), Some(ArcError::Unsafe), "no entries");
    let mut m = manifest(vec![entry("data.db", &body)]);
    m.categories.push(m.categories[0].clone());
    forge(&p, &js(&m), &z);
    assert_eq!(
        read(&p).err(),
        Some(ArcError::Unsafe),
        "duplicate categories"
    );
    // bombs: an honest huge size, a size hidden behind a small declaration, an absurd declaration
    let zeros = vec![0u8; 100 << 20];
    forge(
        &p,
        &js(&manifest(vec![entry("data.db", &zeros)])),
        &deflate(&zeros),
    );
    assert_eq!(read(&p).err(), Some(ArcError::Unsafe), "ratio");
    forge(
        &p,
        &js(&manifest(vec![entry("data.db", &body)])),
        &deflate(&zeros),
    );
    assert_eq!(read(&p).err(), Some(ArcError::Unsafe), "more than declared");
    let mut e = entry("data.db", &body);
    e.size = u64::MAX;
    forge(&p, &js(&manifest(vec![e])), &z);
    assert_eq!(read(&p).err(), Some(ArcError::Unsafe), "declared size");
    // content that does not match, trailing bytes, broken or foreign JSON
    forge(&p, &js(&manifest(vec![entry("data.db", b"other")])), &z);
    assert_eq!(read(&p).err(), Some(ArcError::Damaged));
    forge(
        &p,
        &js(&manifest(vec![entry("data.db", &body)])),
        &[z.clone(), vec![1]].concat(),
    );
    assert_eq!(read(&p).err(), Some(ArcError::Unsafe), "trailing data");
    for bad in ["{", "[]", r#"{"format":1}"#, "null"] {
        forge(&p, bad, &z);
        assert_eq!(read(&p).err(), Some(ArcError::Damaged), "{bad}");
    }
    forge(
        &p,
        &js(&manifest(vec![entry("data.db", &body)])).replacen('{', r#"{"run":"calc.exe","#, 1),
        &z,
    );
    assert_eq!(read(&p).err(), Some(ArcError::Damaged), "unknown field");
    // not archives, newer ones, absurd lengths
    for (b, e) in [
        (b"".to_vec(), ArcError::NotABackup),
        (
            b"PK\x03\x04 some zip file ......".to_vec(),
            ArcError::NotABackup,
        ),
        (b"SBACKUP2\x05\0\0\0.....".to_vec(), ArcError::NewerFormat),
        (b"SBACKUP1\xff\xff\xff\xff.....".to_vec(), ArcError::Unsafe),
        (
            b"SBACKUP1\x0c\0\0\0{\"format\":9}".to_vec(),
            ArcError::NewerFormat,
        ),
    ] {
        std::fs::write(&p, &b).unwrap();
        assert_eq!(read(&p).err(), Some(e));
    }
    let _ = std::fs::remove_dir_all(d);
}

// ── engine ──

#[test]
fn a_backup_is_complete_verified_and_unreadable_without_its_key() {
    let r = rig("create");
    r.set_snippet(r#"["UNIQUE-MARKER-TEXT"]"#);
    for p in [
        BackupProtection::Account,
        BackupProtection::Password,
        BackupProtection::None,
    ] {
        let b = r.backup(p);
        assert_eq!(
            (b.integrity, b.protection, b.own),
            (BackupIntegrity::Verified, p, true)
        );
        let raw = std::fs::read(&b.path).unwrap();
        assert_eq!(raw.len() as f64, b.size);
        let has = |s: &str| raw.windows(s.len()).any(|w| w == s.as_bytes());
        // categories and versions are inside the encryption
        assert_eq!(has("schemaVersion"), p == BackupProtection::None);
        assert!(!has(PW));
        std::thread::sleep(Duration::from_millis(2));
        *r.host.now.lock().unwrap() += 1000.0;
    }
    assert_eq!(r.files().len(), 3);
    assert!(
        r.files().iter().all(|f| f.ends_with(".sbackup")),
        "no partial file left"
    );
    assert!(!r.data.join("backup/staging").exists());
    let state = std::fs::read_to_string(r.data.join("backup/state.json")).unwrap();
    assert!(!state.contains(PW) && !state.contains("UNIQUE-MARKER"));
    assert_eq!(r.host.events.lock().unwrap().len(), 3);
}

#[test]
fn bad_requests_are_refused_before_anything_is_written() {
    let r = rig("req");
    let bad = |f: &dyn Fn(&mut BackupRequest)| {
        let mut q = req(BackupProtection::Password);
        f(&mut q);
        r.e.create(q).err()
    };
    assert_eq!(
        bad(&|q| q.password = Some("short".into())),
        Some(Fail::WeakPassword)
    );
    assert_eq!(bad(&|q| q.password = None), Some(Fail::WeakPassword));
    assert_eq!(bad(&|q| q.categories.clear()), Some(Fail::Categories));
    assert_eq!(
        bad(&|q| q.categories.push(BackupCategory::Notes)),
        Some(Fail::Categories)
    );
    assert_eq!(bad(&|q| q.chats = Some(vec![])), Some(Fail::Categories));
    assert_eq!(
        bad(&|q| q.protection = BackupProtection::None),
        Some(Fail::PlainAck)
    );
    // plain settings need no special choice
    let mut q = req(BackupProtection::None);
    (q.plain_ack, q.categories) = (false, vec![BackupCategory::Appearance]);
    r.e.create(q).unwrap();
    r.wait();
    assert_eq!(r.last().0, BackupOpState::Completed);
    assert_eq!(
        r.e.set_target(&r.data),
        Err(Fail::Target),
        "not inside S's own data"
    );
    std::fs::remove_dir_all(&r.target).unwrap();
    assert_eq!(
        r.e.create(req(BackupProtection::Account)),
        Err(Fail::Target),
        "folder gone"
    );
}

#[test]
fn no_space_and_cancel_leave_nothing_behind() {
    let r = rig("space");
    r.host.free.store(1000, Ordering::SeqCst);
    r.e.create(req(BackupProtection::Account)).unwrap();
    r.wait();
    assert_eq!(r.last(), failed(Fail::DiskFull));
    assert!(r.files().is_empty() && r.e.list().is_empty());
    assert_eq!(*r.host.events.lock().unwrap(), [BackupEvent::Failed]);
    r.host.free.store(1 << 40, Ordering::SeqCst);
    r.e.create(req(BackupProtection::Password)).unwrap();
    assert_eq!(
        r.e.create(req(BackupProtection::Account)),
        Err(Fail::Busy),
        "one at a time"
    );
    assert!(r.e.cancel());
    r.wait();
    assert_eq!(r.last().0, BackupOpState::Cancelled);
    assert!(r.files().is_empty() && r.e.list().is_empty());
    assert!(!r.data.join("backup/op.json").exists() && !r.data.join("backup/staging").exists());
}

#[test]
fn verification_tells_damage_wrong_password_and_replacement_apart() {
    let r = rig("verify");
    let b = r.backup(BackupProtection::Password);
    let check = |pw: Option<&str>| {
        r.e.verify(&b.id, pw.map(String::from)).unwrap();
        r.wait();
        (r.e.list()[0].record.integrity, r.last())
    };
    assert_eq!(check(None).0, BackupIntegrity::ChecksumOnly);
    assert_eq!(check(Some(PW)).0, BackupIntegrity::Verified);
    let (i, l) = check(Some("not the password"));
    assert_eq!(
        (i, l),
        (BackupIntegrity::Verified, failed(Fail::WrongPassword)),
        "a typo is not damage"
    );
    let good = std::fs::read(&b.path).unwrap();
    let mut x = good.clone();
    let mid = x.len() / 2;
    x[mid] ^= 0x10;
    std::fs::write(&b.path, &x).unwrap();
    assert_eq!(check(None).0, BackupIntegrity::Damaged);
    // tampered and the public checksum repaired: the encryption still notices
    let n = x.len() - 32;
    let s = Sha256::digest(&x[..n]);
    x[n..].copy_from_slice(&s);
    std::fs::write(&b.path, &x).unwrap();
    assert_eq!(check(Some(PW)).0, BackupIntegrity::Damaged);
    std::fs::write(&b.path, &good[..n / 2]).unwrap();
    assert_eq!(check(Some(PW)).0, BackupIntegrity::Damaged);
    // another file in its place is neither opened nor removed as this backup
    std::fs::write(&b.path, b"my holiday photo").unwrap();
    assert!(r.e.file_of(&b.id).is_err());
    assert!(r.e.plan_remove(&b.id).is_err());
    std::fs::remove_file(&b.path).unwrap();
    assert!(r.e.list()[0].missing);
}

#[test]
fn a_restore_changes_nothing_until_the_confirmed_restart() {
    let r = rig("restore");
    let b = r.backup(BackupProtection::Password);
    r.set_snippet(r#"["second"]"#);
    let p = r.plan(&b.id, Some(PW));
    assert!(p.live_ok && p.compat == BackupCompat::Same);
    let d = p
        .diffs
        .iter()
        .find(|d| d.category == BackupCategory::Control)
        .unwrap();
    assert_eq!(d.add + d.change, 1);
    let only = vec![BackupCategory::Control];
    assert_eq!(
        r.e.confirm_restore(&"0".repeat(32), only.clone()),
        Err(Fail::Token)
    );
    assert_eq!(r.e.confirm_restore(&p.token, vec![]), Err(Fail::Categories));
    r.e.confirm_restore(&p.token, only.clone()).unwrap();
    r.wait();
    assert_eq!(
        r.e.confirm_restore(&p.token, only).err(),
        Some(Fail::Pending)
    );
    assert_eq!(r.snippet(), r#"["second"]"#, "not yet");
    let st = r.e.status().pending.unwrap();
    assert_eq!(st.state, BackupOpState::Planned);
    let safety =
        r.e.list()
            .into_iter()
            .find(|x| Some(&x.record.id) == st.safety_id.as_ref())
            .unwrap();
    assert_eq!(safety.record.kind, BackupKind::PreRestore);
    assert_eq!(
        r.e.create(req(BackupProtection::Account)),
        Err(Fail::Pending)
    );
    assert_eq!(r.boot(), BootOutcome::Restored);
    assert_eq!(r.snippet(), r#"["first"]"#);
    assert_eq!(r.boot(), BootOutcome::Clean, "applied once");
    // and the safety backup brings the state before it back
    let e2 = Engine::new(&r.data, "t", r.host.clone());
    assert_eq!(e2.history()[0].state, BackupOpState::Completed);
    let p = r.plan(&safety.record.id, None);
    r.e.confirm_restore(&p.token, vec![BackupCategory::Control])
        .unwrap();
    r.wait();
    assert_eq!(r.boot(), BootOutcome::Restored);
    assert_eq!(r.snippet(), r#"["second"]"#);
}

#[test]
fn expired_changed_or_discarded_restores_are_not_applied() {
    let r = rig("expire");
    let b = r.backup(BackupProtection::Account);
    r.set_snippet("[2]");
    let arm = || {
        let p = r.plan(&b.id, None);
        r.e.confirm_restore(&p.token, vec![BackupCategory::Control])
            .unwrap();
        r.wait();
        assert!(r.e.status().pending.is_some(), "{:?}", r.last());
    };
    arm();
    *r.host.now.lock().unwrap() += 16.0 * 60_000.0;
    assert_eq!(r.boot(), BootOutcome::Expired);
    arm();
    let f = r.data.join("backup/restore.db");
    let mut x = std::fs::read(&f).unwrap();
    x[5000] ^= 1;
    std::fs::write(&f, x).unwrap();
    assert_eq!(r.boot(), BootOutcome::RestoreFailed);
    arm();
    r.e.discard_restore().unwrap();
    assert_eq!(r.boot(), BootOutcome::Clean);
    assert_eq!(r.snippet(), "[2]");
    // no safety backup, no restore
    let p = r.plan(&b.id, None);
    r.host.free.store(0, Ordering::SeqCst);
    r.e.confirm_restore(&p.token, vec![BackupCategory::Control])
        .unwrap();
    r.wait();
    assert!(r.e.status().pending.is_none());
    assert_eq!(r.last(), failed(Fail::DiskFull));
    assert_eq!(r.boot(), BootOutcome::Clean);
}

#[test]
fn an_interrupted_restore_waits_for_the_user() {
    let r = rig("crash");
    let b = r.backup(BackupProtection::Account);
    r.set_snippet("[2]");
    let p = r.plan(&b.id, None);
    r.e.confirm_restore(&p.token, vec![BackupCategory::Control])
        .unwrap();
    r.wait();
    let files = Files::new(&r.data);
    let mut j = files.load_journal().unwrap();
    // S died after "running" was written and before the transaction was committed
    j.state = BackupOpState::Running;
    files.save_journal(&j).unwrap();
    assert_eq!(r.boot(), BootOutcome::RecoveryRequired);
    assert_eq!(
        r.boot(),
        BootOutcome::RecoveryRequired,
        "never repeated on its own"
    );
    assert_eq!(r.snippet(), "[2]");
    let e = Engine::new(&r.data, "t", r.host.clone());
    assert_eq!(
        e.status().pending.unwrap().state,
        BackupOpState::RecoveryRequired
    );
    e.retry_restore().unwrap();
    assert_eq!(r.boot(), BootOutcome::Restored);
    assert_eq!(r.snippet(), r#"["first"]"#);
    // S died right after the commit: the marker in the database proves it was done
    files.save_journal(&j).unwrap();
    assert_eq!(r.boot(), BootOutcome::Restored);
}

#[test]
fn an_interrupted_backup_removes_only_its_own_partial_file() {
    let r = rig("cut");
    let files = Files::new(&r.data);
    let op = "a".repeat(32);
    let mine = r.target.join(format!(".S-{op}.partial"));
    let other = r.target.join("thesis.docx");
    for (path, gone) in [(&mine, true), (&other, false)] {
        std::fs::write(path, b"x").unwrap();
        let j = serde_json::json!({"op": op, "kind": "create", "state": "running", "at": 1.0, "partial": path,
            "backupKind": "manual", "backupId": op, "categories": [], "cleanSha": null, "safetyId": null, "liveOk": true});
        files
            .save_journal(&serde_json::from_value(j).unwrap())
            .unwrap();
        files.new_staging().unwrap();
        assert_eq!(r.boot(), BootOutcome::Interrupted);
        assert_eq!(!path.exists(), gone);
        assert!(!files.staging().exists());
    }
    let e = Engine::new(&r.data, "t", r.host.clone());
    assert_eq!(e.history()[0].state, BackupOpState::Interrupted);
}

#[test]
fn an_unreadable_database_is_set_aside_not_deleted() {
    let r = rig("broken");
    let b = r.backup(BackupProtection::Account);
    let live = r.data.join("s.db");
    for x in ["s.db-wal", "s.db-shm"] {
        let _ = std::fs::remove_file(r.data.join(x));
    }
    std::fs::write(&live, b"this is no longer a database, sorry about that").unwrap();
    let p = r.plan(&b.id, None);
    assert!(!p.live_ok);
    r.e.confirm_restore(&p.token, BackupCategory::all())
        .unwrap();
    r.wait();
    assert_eq!(r.boot(), BootOutcome::Restored);
    assert_eq!(r.snippet(), r#"["first"]"#);
    let aside = std::fs::read_dir(&r.data)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("damaged")
        })
        .count();
    assert_eq!(aside, 1);
}

#[test]
fn newer_and_older_schemas() {
    let r = rig("schema");
    // a migration checkpoint next to the database is listed and can be restored through the same steps
    std::fs::copy(
        r.data.join("s.db"),
        r.data.join(format!("s.v{LATEST_VERSION}.bak")),
    )
    .unwrap();
    std::fs::write(r.data.join("s.vX.bak"), b"no").unwrap();
    let l = r.e.list();
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].record.kind, BackupKind::PreMigration);
    r.set_snippet("[2]");
    let p = r.plan(&l[0].record.id, None);
    assert!(
        p.diffs
            .iter()
            .any(|d| d.category == BackupCategory::Control && d.add + d.change > 0)
    );
    r.e.discard_restore().unwrap();
    let body = b"irrelevant".to_vec();
    let mut m = manifest(vec![entry("data.db", &body)]);
    m.schema_version = LATEST_VERSION + 1;
    let f = r.target.join("newer.sbackup");
    forge(&f, &serde_json::to_string(&m).unwrap(), &deflate(&body));
    let id = r.e.add_existing(&f).unwrap();
    r.e.prepare_restore(&id, None).unwrap();
    r.wait();
    assert_eq!(r.last(), failed(Fail::NewerSchema));
    // a well-formed archive around something that is no S database
    m.schema_version = LATEST_VERSION;
    forge(&f, &serde_json::to_string(&m).unwrap(), &deflate(&body));
    r.e.prepare_restore(&id, None).unwrap();
    r.wait();
    assert!(r.e.status().plan.is_none());
    assert_eq!(r.last().0, BackupOpState::Failed);
    assert_eq!(r.snippet(), "[2]");
    // a file the user added only leaves the list
    let (t, file) = r.e.plan_remove(&id).unwrap();
    assert!(!file);
    r.e.execute_remove(&t).unwrap();
    assert!(f.exists() && r.host.recycled.lock().unwrap().is_empty());
    assert_eq!(r.e.execute_remove(&t), Err(Fail::Token), "single use");
}

#[test]
fn schedule_runs_on_time_reports_missed_times_and_keeps_only_its_own_newest() {
    let r = rig("sched");
    assert_eq!(r.e.tick(MON), None, "off by default");
    let manual = r.backup(BackupProtection::Account);
    std::fs::write(r.target.join("S-old-auto.sbackup"), b"not from S").unwrap();
    let mut s = r.e.status().settings;
    s.schedule.enabled = true;
    s.schedule.every = BackupEvery::Daily;
    s.keep = 2;
    r.e.set_settings(s.clone()).unwrap();
    let noon = MON + 0.5 * DAY;
    assert_eq!(r.e.tick(MON + 1.0), Some(noon));
    for d in 0..4 {
        let t = noon + d as f64 * DAY;
        *r.host.now.lock().unwrap() = t;
        assert_eq!(r.e.tick(t + 10.0), Some(t + DAY));
        r.wait();
        assert_eq!(r.last().0, BackupOpState::Completed, "{:?}", r.last());
    }
    let auto = |r: &Rig| {
        r.e.list()
            .iter()
            .filter(|x| x.record.kind == BackupKind::Scheduled)
            .count()
    };
    assert_eq!(auto(&r), 2);
    assert_eq!(r.host.recycled.lock().unwrap().len(), 2);
    assert!(Path::new(&manual.path).exists() && r.target.join("S-old-auto.sbackup").exists());
    // S was closed for three days: three missed times, no made-up backup
    let t = noon + 6.0 * DAY + 3_600_000.0;
    *r.host.now.lock().unwrap() = t;
    assert_eq!(r.e.tick(t), Some(noon + 7.0 * DAY));
    let st = r.e.status();
    assert_eq!((st.missed, st.last_missed), (3, Some(noon + 6.0 * DAY)));
    assert!(st.op.is_none() && auto(&r) == 2);
    // weekly and every n days
    s.schedule.every = BackupEvery::Weekly;
    assert_eq!(
        next_due(r.host.as_ref(), &s.schedule, MON),
        Some(noon + 6.0 * DAY),
        "Sunday"
    );
    s.schedule.every = BackupEvery::Days;
    assert_eq!(
        next_due(r.host.as_ref(), &s.schedule, noon),
        Some(noon + 3.0 * DAY)
    );
    s.keep = 0;
    assert!(r.e.set_settings(s).is_err());
}

#[test]
fn an_unreadable_state_file_is_kept_aside() {
    let r = rig("state");
    std::fs::write(r.data.join("backup/state.json"), b"{broken").unwrap();
    let e = Engine::new(&r.data, "t", r.host.clone());
    assert!(e.status().state_reset && e.list().is_empty());
    assert!(std::fs::read_dir(r.data.join("backup")).unwrap().any(|x| {
        x.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with("state.unreadable")
    }));
}
