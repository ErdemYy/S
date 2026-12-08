//! The `.sbackup` container, format 1:
//!
//! ```text
//! "SBACKUP1" | u32 LE header length | header JSON | payload | SHA-256 of everything before it
//! payload (encrypted as a whole unless the user chose "no protection"):
//!   u32 LE manifest length | manifest JSON | one DEFLATE stream per manifest entry, in order
//! ```
//!
//! The header holds only what is needed to open the file (id, time, key wrap). Categories, counts, versions, sizes and
//! hashes are in the manifest, inside the encryption; the header is bound to it as associated data. The trailing
//! SHA-256 finds accidental damage without a key; tampering is detected by the encryption (and only by it).
//!
//! An archive is untrusted input. Entry names are not paths: they must be on a fixed list and are written only to names
//! S chooses inside its own staging folder, so traversal, absolute paths, links and duplicates cannot exist. Sizes are
//! declared up front, bounded, and enforced while inflating.
use crate::crypto::{self, KeyError, Opener, Sealer, Wrap};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const MAGIC: &[u8; 8] = b"SBACKUP1";
pub const FORMAT: u32 = 1;
pub const EXT: &str = "sbackup";
pub const DATA: &str = "data.db";
/// Every entry this build can read. A future format adds names here.
const ENTRIES: &[&str] = &[DATA];

pub const MAX_HEADER: u32 = 16 * 1024;
pub const MAX_MANIFEST: u32 = 64 * 1024;
/// largest unpacked database S accepts
pub const MAX_ENTRY: u64 = 4 << 30;
/// an unpacked size beyond `MAX_RATIO` × the archive size (plus a small allowance) is treated as a bomb
pub const MAX_RATIO: u64 = 200;
const RATIO_FREE: u64 = 64 << 20;
pub const MAX_TIME: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Header {
    pub format: u32,
    pub id: String,
    pub created_at: f64,
    pub protection: Wrap,
    /// STREAM nonce prefix (hex, 19 bytes; empty without encryption)
    pub nonce: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManifestCategory {
    pub id: crate::model::BackupCategory,
    pub records: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub id: String,
    pub app_version: String,
    pub schema_version: i64,
    pub created_at: f64,
    pub kind: crate::model::BackupKind,
    pub categories: Vec<ManifestCategory>,
    /// chats / notes were picked one by one: the category is not complete
    pub partial: bool,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArcError {
    Cancelled,
    /// not an S backup
    NotABackup,
    /// written by a newer S
    NewerFormat,
    /// damaged or changed
    Damaged,
    /// refused: sizes, counts, names or ratio outside the limits
    Unsafe,
    TimedOut,
    Key(KeyError),
    DiskFull,
    Io,
}
impl From<KeyError> for ArcError {
    fn from(e: KeyError) -> Self {
        ArcError::Key(e)
    }
}
impl From<io::Error> for ArcError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::Interrupted => ArcError::Cancelled,
            io::ErrorKind::TimedOut => ArcError::TimedOut,
            io::ErrorKind::InvalidData
            | io::ErrorKind::InvalidInput
            | io::ErrorKind::UnexpectedEof => ArcError::Damaged,
            io::ErrorKind::StorageFull => ArcError::DiskFull,
            _ => ArcError::Io,
        }
    }
}

/// Cancellation, time limit and progress of one pass over a file.
pub struct Ctl<'a> {
    pub cancel: &'a AtomicBool,
    pub started: Instant,
    pub progress: &'a mut dyn FnMut(u64),
}
impl Ctl<'_> {
    fn check(&self) -> io::Result<()> {
        if self.cancel.load(Ordering::SeqCst) {
            // not `Interrupted`: std's copy / read_exact would retry that kind forever
            return Err(io::Error::other(Stop::Cancelled));
        }
        if self.started.elapsed() > MAX_TIME {
            return Err(io::Error::other(Stop::TimedOut));
        }
        Ok(())
    }
}
#[derive(Debug)]
enum Stop {
    Cancelled,
    TimedOut,
}
impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Stop {}

fn io_err(e: io::Error) -> ArcError {
    match e.get_ref().and_then(|x| x.downcast_ref::<Stop>()) {
        Some(Stop::Cancelled) => ArcError::Cancelled,
        Some(Stop::TimedOut) => ArcError::TimedOut,
        None => e.into(),
    }
}

/// Copy with a fixed buffer; `limit` is a hard upper bound on the bytes accepted.
fn pump(
    from: &mut dyn Read,
    to: &mut dyn Write,
    limit: u64,
    ctl: &mut Ctl<'_>,
) -> Result<(u64, [u8; 32]), ArcError> {
    let mut buf = vec![0u8; crypto::CHUNK];
    let mut h = Sha256::new();
    let mut n = 0u64;
    loop {
        ctl.check().map_err(io_err)?;
        let k = from.read(&mut buf).map_err(io_err)?;
        if k == 0 {
            return Ok((n, h.finalize().into()));
        }
        n += k as u64;
        if n > limit {
            return Err(ArcError::Unsafe);
        }
        h.update(&buf[..k]);
        to.write_all(&buf[..k]).map_err(io_err)?;
        (ctl.progress)(n);
    }
}

pub fn hash_file(p: &Path, ctl: &mut Ctl<'_>) -> Result<(u64, String), ArcError> {
    let mut f = File::open(p)?;
    let (n, h) = pump(&mut f, &mut io::sink(), u64::MAX, ctl)?;
    Ok((n, crypto::hex(&h)))
}

struct HashWriter<W: Write> {
    out: W,
    h: Sha256,
    n: u64,
}
impl<W: Write> Write for HashWriter<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let k = self.out.write(b)?;
        self.h.update(&b[..k]);
        self.n += k as u64;
        Ok(k)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

fn len_prefix(b: &[u8], max: u32) -> Result<[u8; 4], ArcError> {
    u32::try_from(b.len())
        .ok()
        .filter(|n| *n <= max)
        .map(u32::to_le_bytes)
        .ok_or(ArcError::Unsafe)
}

/// Write `data` (an existing staging file described by `m.entries[0]`) as a new archive at `out` (must not exist).
pub fn write(
    out: &Path,
    m: &Manifest,
    data: &Path,
    protect: &crypto::Protect<'_>,
    ctl: &mut Ctl<'_>,
) -> Result<u64, ArcError> {
    let (key, wrap) = crypto::new_key(protect, &m.id)?;
    let nonce = if key.is_some() {
        crypto::hex(&crypto::random(19))
    } else {
        String::new()
    };
    let header = serde_json::to_vec(&Header {
        format: FORMAT,
        id: m.id.clone(),
        created_at: m.created_at,
        protection: wrap,
        nonce: nonce.clone(),
    })
    .map_err(|_| ArcError::Io)?;
    let f = File::options().write(true).create_new(true).open(out)?;
    let mut w = HashWriter {
        out: BufWriter::with_capacity(1 << 17, f),
        h: Sha256::new(),
        n: 0,
    };
    w.write_all(MAGIC)?;
    w.write_all(&len_prefix(&header, MAX_HEADER)?)?;
    w.write_all(&header)?;
    let aad: [u8; 32] = w.h.clone().finalize().into();
    let n = crypto::unhex(&nonce).unwrap_or_default();
    let mut s = Sealer::new(w, key.as_ref().map(|k| &k[..]), &n, aad)?;
    let manifest = serde_json::to_vec(m).map_err(|_| ArcError::Io)?;
    s.write_all(&len_prefix(&manifest, MAX_MANIFEST)?)?;
    s.write_all(&manifest)?;
    let mut z = flate2::write::DeflateEncoder::new(s, flate2::Compression::new(6));
    let mut src = File::open(data)?;
    let want = m.entries.first().ok_or(ArcError::Io)?;
    let (size, hash) = pump(&mut src, &mut z, MAX_ENTRY, ctl)?;
    if size != want.size || crypto::hex(&hash) != want.sha256 {
        return Err(ArcError::Damaged); // the staging file changed under us
    }
    let mut w = z.finish()?.finish()?;
    let sum = w.h.clone().finalize();
    w.out.write_all(&sum)?;
    let total = w.n + 32;
    let f = w
        .out
        .into_inner()
        .map_err(|e| ArcError::from(e.into_error()))?;
    f.sync_all()?;
    Ok(total)
}

fn read_header(f: &mut impl Read) -> Result<(Header, Vec<u8>), ArcError> {
    let mut pre = [0u8; 12];
    f.read_exact(&mut pre).map_err(|_| ArcError::NotABackup)?;
    if pre[..7] != MAGIC[..7] {
        return Err(ArcError::NotABackup);
    }
    if pre[..8] != MAGIC[..] {
        return Err(ArcError::NewerFormat);
    }
    let n = u32::from_le_bytes([pre[8], pre[9], pre[10], pre[11]]);
    if n == 0 || n > MAX_HEADER {
        return Err(ArcError::Unsafe);
    }
    let mut raw = pre.to_vec();
    raw.resize(12 + n as usize, 0);
    f.read_exact(&mut raw[12..])?;
    // the format number is looked at first: a newer header may have fields this build does not know
    #[derive(Deserialize)]
    struct Probe {
        format: u32,
    }
    let p: Probe = serde_json::from_slice(&raw[12..]).map_err(|_| ArcError::Damaged)?;
    if p.format > FORMAT {
        return Err(ArcError::NewerFormat);
    }
    let h: Header = serde_json::from_slice(&raw[12..]).map_err(|_| ArcError::Damaged)?;
    if h.format != FORMAT || !valid_id(&h.id) || !h.created_at.is_finite() {
        return Err(ArcError::Damaged);
    }
    Ok((h, raw))
}

pub fn valid_id(s: &str) -> bool {
    s_security::confirm::valid_token(s)
}

/// Public facts of an archive (no key needed).
pub fn peek(p: &Path) -> Result<Header, ArcError> {
    read_header(&mut File::open(p)?).map(|x| x.0)
}

/// The trailing SHA-256: finds damage without a key, says nothing about who wrote the file.
pub fn checksum(p: &Path, ctl: &mut Ctl<'_>) -> Result<(), ArcError> {
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    read_header(&mut f)?;
    let body = len.checked_sub(32).ok_or(ArcError::Damaged)?;
    f.seek(SeekFrom::Start(0))?;
    let (n, h) = pump(&mut (&mut f).take(body), &mut io::sink(), body, ctl)?;
    let mut sum = [0u8; 32];
    f.read_exact(&mut sum)?;
    if n != body || sum != h {
        return Err(ArcError::Damaged);
    }
    Ok(())
}

fn check_manifest(m: &Manifest, h: &Header, payload: u64) -> Result<(), ArcError> {
    if m.format != FORMAT || m.id != h.id || m.created_at != h.created_at {
        return Err(ArcError::Damaged);
    }
    if m.app_version.len() > 64 || m.app_version.chars().any(char::is_control) {
        return Err(ArcError::Unsafe);
    }
    let mut cats: Vec<_> = m.categories.iter().map(|c| c.id).collect();
    cats.sort();
    cats.dedup();
    if cats.is_empty() || cats.len() != m.categories.len() {
        return Err(ArcError::Unsafe);
    }
    if m.entries.is_empty() || m.entries.len() > ENTRIES.len() {
        return Err(ArcError::Unsafe);
    }
    let mut total = 0u64;
    for (i, e) in m.entries.iter().enumerate() {
        if !ENTRIES.contains(&e.name.as_str())
            || m.entries[..i].iter().any(|o| o.name == e.name)
            || e.sha256.len() != 64
            || e.size > MAX_ENTRY
        {
            return Err(ArcError::Unsafe);
        }
        total = total.saturating_add(e.size);
    }
    if total > MAX_ENTRY || total > payload.saturating_mul(MAX_RATIO).saturating_add(RATIO_FREE) {
        return Err(ArcError::Unsafe);
    }
    Ok(())
}

/// Decides where the data goes once the manifest is known (an error stops before anything is unpacked).
pub type Sink<'a> = dyn FnMut(&Manifest) -> Result<Box<dyn Write>, ArcError> + 'a;

/// Open, authenticate and unpack an archive. `sink` is asked for the target once the manifest passed every limit
/// (return `io::sink()` to only verify). Nothing is accepted before the last byte was checked: the caller must ignore
/// what was written if this returns an error.
pub fn read(
    p: &Path,
    password: Option<&str>,
    sink: &mut Sink<'_>,
    ctl: &mut Ctl<'_>,
) -> Result<Manifest, ArcError> {
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    let (h, raw) = read_header(&mut f)?;
    let payload = len
        .checked_sub(raw.len() as u64 + 32)
        .ok_or(ArcError::Damaged)?;
    let key = crypto::open_key(&h.protection, &h.id, password)?;
    let nonce = crypto::unhex(&h.nonce).ok_or(ArcError::Damaged)?;
    if key.is_none() {
        // no encryption: the checksum is the only protection, so it is verified before anything is parsed
        checksum(p, ctl)?;
    }
    let aad: [u8; 32] = Sha256::digest(&raw).into();
    let o = Opener::new(
        BufReader::with_capacity(1 << 17, f),
        payload,
        key.as_ref().map(|k| &k[..]),
        &nonce,
        aad,
    )?;
    let mut r = BufReader::with_capacity(crypto::CHUNK, o);
    let mut n = [0u8; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n);
    if n == 0 || n > MAX_MANIFEST {
        return Err(ArcError::Unsafe);
    }
    let mut mj = vec![0u8; n as usize];
    r.read_exact(&mut mj)?;
    let m: Manifest = serde_json::from_slice(&mj).map_err(|_| ArcError::Damaged)?;
    check_manifest(&m, &h, payload)?;
    let mut out = sink(&m)?;
    for e in &m.entries {
        let mut z = flate2::bufread::DeflateDecoder::new(&mut r);
        let (size, hash) = pump(&mut z, &mut out, e.size, ctl)?;
        if size != e.size || crypto::hex(&hash) != e.sha256 {
            return Err(ArcError::Damaged);
        }
    }
    out.flush()?;
    // nothing may follow the last entry, and the encrypted stream must have ended with its last chunk
    if !r.fill_buf()?.is_empty() {
        return Err(ArcError::Unsafe);
    }
    Ok(m)
}
