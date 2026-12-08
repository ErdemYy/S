//! Backup, verification, staged restore, schedule and retention. One operation at a time, on its own thread; nothing
//! runs while idle (the schedule is woken by the Automation coordinator through `tick`).
//!
//! Restore never touches the live database while S runs: the backup is unpacked and rebuilt in a staging folder, the
//! user sees the differences and confirms, S makes a safety backup, and the change is applied as one SQLite transaction
//! by [`boot`] at the next start, before any engine opens the database.
use crate::archive::{self, ArcError, Ctl, Entry, Manifest, ManifestCategory};
use crate::crypto::{self, KeyError, Protect};
use crate::model::*;
use crate::store::{Files, Journal, MAX_HISTORY, MAX_RECORDS, StateFile};
use s_persistence::backup::{self as db, BackupDbError, Group, Selection};
use s_persistence::{Db, LATEST_VERSION, PersistError};
use s_security::confirm::{Confirmations, random_hex, valid_token};
use s_security::scope::{canonical, is_reparse_point, is_within};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const MIB: u64 = 1 << 20;
const MINUTE: f64 = 60_000.0;
/// a scheduled time S reaches later than this counts as missed (same rule as Automation: not made up)
const LATE_MS: f64 = 5.0 * MINUTE;
/// how long a verified plan / a confirmed restore stays valid
const PLAN_MS: f64 = 10.0 * MINUTE;
const APPLY_MS: f64 = 15.0 * MINUTE;
const KEEP_SAFETY: usize = 5;

/// What the engine needs from the shell (replaced by a fake in tests).
pub trait Host: Send + Sync {
    fn now(&self) -> f64;
    /// local date and time for a file name: `2026-12-08_14-30`
    fn stamp(&self, ms: f64) -> String;
    /// next local `hh:mm` strictly after `after`
    fn daily(&self, hour: u8, minute: u8, after: f64) -> Option<f64>;
    /// ISO weekday (1 = Monday) of an instant, local time
    fn weekday(&self, ms: f64) -> u8;
    fn free(&self, p: &Path) -> Option<u64>;
    /// move a file S made to the Recycle Bin
    fn recycle(&self, p: &Path) -> bool;
    fn changed(&self);
    fn event(&self, e: BackupEvent);
}

pub fn next_due(h: &dyn Host, s: &BackupSchedule, after: f64) -> Option<f64> {
    let from = match s.every {
        BackupEvery::Days => after + (s.days as f64 - 1.0) * 24.0 * 60.0 * MINUTE,
        _ => after,
    };
    let mut t = h.daily(s.hour, s.minute, from)?;
    if s.every == BackupEvery::Weekly {
        for _ in 0..7 {
            if h.weekday(t) == s.weekday {
                return Some(t);
            }
            t = h.daily(s.hour, s.minute, t)?;
        }
        return None;
    }
    Some(t)
}

/// Why an operation did not finish; `key()` is an i18n key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    Busy,
    Pending,
    Cancelled,
    NoTarget,
    Target,
    DiskFull,
    Io,
    NotFound,
    Missing,
    NotABackup,
    NewerFormat,
    NewerSchema,
    Damaged,
    Unsafe,
    TimedOut,
    NeedPassword,
    WrongPassword,
    WeakPassword,
    OtherAccount,
    KeyUnsupported,
    PlainAck,
    Categories,
    Database,
    Token,
    Expired,
    NotOwn,
    Changed,
    Interrupted,
}
impl Fail {
    pub fn key(self) -> &'static str {
        match self {
            Fail::Busy => "bkp.err.busy",
            Fail::Pending => "bkp.err.pending",
            Fail::Cancelled => "bkp.err.cancelled",
            Fail::NoTarget => "bkp.err.noTarget",
            Fail::Target => "bkp.err.target",
            Fail::DiskFull => "bkp.err.diskFull",
            Fail::Io => "bkp.err.io",
            Fail::NotFound => "bkp.err.notFound",
            Fail::Missing => "bkp.err.missing",
            Fail::NotABackup => "bkp.err.notABackup",
            Fail::NewerFormat => "bkp.err.newerFormat",
            Fail::NewerSchema => "bkp.err.newerSchema",
            Fail::Damaged => "bkp.err.damaged",
            Fail::Unsafe => "bkp.err.unsafe",
            Fail::TimedOut => "bkp.err.timedOut",
            Fail::NeedPassword => "bkp.err.needPassword",
            Fail::WrongPassword => "bkp.err.wrongPassword",
            Fail::WeakPassword => "bkp.err.weakPassword",
            Fail::OtherAccount => "bkp.err.otherAccount",
            Fail::KeyUnsupported => "bkp.err.keyUnsupported",
            Fail::PlainAck => "bkp.err.plainAck",
            Fail::Categories => "bkp.err.categories",
            Fail::Database => "bkp.err.database",
            Fail::Token => "bkp.err.token",
            Fail::Expired => "bkp.err.expired",
            Fail::NotOwn => "bkp.err.notOwn",
            Fail::Changed => "bkp.err.changed",
            Fail::Interrupted => "bkp.err.interrupted",
        }
    }
}
impl From<ArcError> for Fail {
    fn from(e: ArcError) -> Self {
        match e {
            ArcError::Cancelled => Fail::Cancelled,
            ArcError::NotABackup => Fail::NotABackup,
            ArcError::NewerFormat => Fail::NewerFormat,
            ArcError::Damaged => Fail::Damaged,
            ArcError::Unsafe => Fail::Unsafe,
            ArcError::TimedOut => Fail::TimedOut,
            ArcError::DiskFull => Fail::DiskFull,
            ArcError::Io => Fail::Io,
            ArcError::Key(k) => match k {
                KeyError::NeedPassword => Fail::NeedPassword,
                KeyError::WrongPassword => Fail::WrongPassword,
                KeyError::OtherAccount => Fail::OtherAccount,
                KeyError::Unsupported => Fail::KeyUnsupported,
                KeyError::Failed => Fail::Io,
            },
        }
    }
}
impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Self {
        ArcError::from(e).into()
    }
}
impl From<BackupDbError> for Fail {
    fn from(e: BackupDbError) -> Self {
        match e {
            BackupDbError::Cancelled => Fail::Cancelled,
            BackupDbError::Corrupt | BackupDbError::Schema | BackupDbError::Inconsistent => {
                Fail::Damaged
            }
            BackupDbError::Newer { .. } => Fail::NewerSchema,
            BackupDbError::Db(PersistError::Sqlite(x)) if disk_full(&x.to_string()) => {
                Fail::DiskFull
            }
            BackupDbError::Db(_) => Fail::Database,
        }
    }
}
fn disk_full(m: &str) -> bool {
    m.contains("disk is full")
}

struct Staged {
    backup_id: String,
    categories: Vec<BackupCategory>,
    live_ok: bool,
}

struct Inner {
    file: StateFile,
    state_reset: bool,
    op: Option<BackupProgress>,
    plan: Option<BackupRestorePlan>,
    last_emit: Option<Instant>,
}

pub struct Engine {
    data: PathBuf,
    files: Files,
    app: String,
    host: Arc<dyn Host>,
    st: Mutex<Inner>,
    cancel: Arc<AtomicBool>,
    removals: Confirmations<String>,
    plans: Confirmations<Staged>,
}

type Task = Box<dyn FnOnce(&Engine) -> Result<(), Fail> + Send>;

fn row(
    at: f64,
    kind: BackupOpKind,
    state: BackupOpState,
    backup: Option<(BackupKind, &str)>,
    reason: Option<Fail>,
) -> BackupHistoryRow {
    BackupHistoryRow {
        at,
        kind,
        state,
        backup_kind: backup.map(|b| b.0),
        backup_id: backup.map(|b| b.1.to_owned()).filter(|b| !b.is_empty()),
        reason: reason.map(|f| f.key().to_owned()),
        count: 1,
    }
}
fn push(f: &mut StateFile, r: BackupHistoryRow) {
    f.history.push(r);
    let n = f.history.len();
    if n > MAX_HISTORY {
        f.history.drain(..n - MAX_HISTORY);
    }
}

impl Engine {
    pub fn new(data: &Path, app: &str, host: Arc<dyn Host>) -> Arc<Self> {
        let files = Files::new(data);
        let (file, state_reset) = files.load();
        Arc::new(Self {
            data: data.to_path_buf(),
            files,
            app: app.to_owned(),
            host,
            st: Mutex::new(Inner {
                file,
                state_reset,
                op: None,
                plan: None,
                last_emit: None,
            }),
            cancel: Arc::new(AtomicBool::new(false)),
            removals: Confirmations::new(Duration::from_secs(120)),
            plans: Confirmations::new(Duration::from_millis(PLAN_MS as u64)),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.st.lock().unwrap_or_else(|p| p.into_inner())
    }
    fn live(&self) -> PathBuf {
        self.data.join("s.db")
    }
    fn save(&self, i: &Inner) -> Result<(), Fail> {
        self.files.save(&i.file).map_err(Fail::from)
    }

    // ── reads ──

    pub fn status(&self) -> BackupStatus {
        let now = self.host.now();
        let pending = self.pending();
        let i = self.lock();
        let shown =
            |k: BackupOpKind| !matches!(k, BackupOpKind::Verify | BackupOpKind::PrepareRestore);
        BackupStatus {
            settings: i.file.settings.clone(),
            target: i.file.target.clone(),
            next_due: i.file.next_due.filter(|_| i.file.settings.schedule.enabled),
            missed: i.file.missed,
            last_missed: i.file.last_missed,
            op: i.op.clone(),
            plan: i.plan.clone().filter(|p| p.expires_at > now),
            pending,
            last: i.file.history.iter().rev().find(|h| shown(h.kind)).cloned(),
            last_backup_at: i
                .file
                .records
                .iter()
                .filter(|r| r.own && r.kind != BackupKind::PreRestore)
                .map(|r| r.created_at)
                .reduce(f64::max),
            backups: i.file.records.len() as u32,
            state_reset: i.state_reset,
        }
    }

    fn pending(&self) -> Option<BackupPending> {
        let j = self.files.load_journal()?;
        (j.kind == BackupOpKind::Restore
            && matches!(
                j.state,
                BackupOpState::Planned | BackupOpState::RecoveryRequired
            ))
        .then_some(BackupPending {
            state: j.state,
            categories: j.categories,
            expires_at: j.at + APPLY_MS,
            safety_id: j.safety_id,
        })
    }

    /// Newest first, with the state of each file on disk.
    pub fn list(&self) -> Vec<BackupItem> {
        let mut v = self.lock().file.records.clone();
        v.extend(self.checkpoints());
        v.sort_by(|a, b| b.created_at.total_cmp(&a.created_at));
        v.into_iter()
            .map(|r| BackupItem {
                missing: !plain_file(Path::new(&r.path)),
                compat: compat(r.schema_version),
                record: r,
            })
            .collect()
    }

    pub fn history(&self) -> Vec<BackupHistoryRow> {
        let mut h = self.lock().file.history.clone();
        h.reverse();
        h
    }

    pub fn estimate(&self) -> Result<Vec<BackupEstimate>, Fail> {
        Ok(db::estimate(&self.live())?
            .into_iter()
            .map(|g| {
                let c = BackupCategory::of(g.group);
                BackupEstimate {
                    category: c,
                    records: g.rows as u32,
                    bytes: g.bytes as f64,
                    sensitive: c.sensitive(),
                    config: c.config(),
                    strategy: g.group.strategy().into(),
                }
            })
            .collect())
    }

    /// Copies of the database file S made before a schema upgrade (`s.vN.bak`, next to the database).
    fn checkpoints(&self) -> Vec<BackupRecord> {
        let Ok(rd) = std::fs::read_dir(&self.data) else {
            return vec![];
        };
        rd.flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                let v: u32 = name
                    .strip_prefix("s.v")?
                    .strip_suffix(".bak")?
                    .parse()
                    .ok()?;
                let m = e.metadata().ok().filter(|m| m.is_file())?;
                let at = m
                    .modified()
                    .ok()?
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()?
                    .as_millis() as f64;
                Some(BackupRecord {
                    id: format!("{v:032x}"),
                    kind: BackupKind::PreMigration,
                    created_at: at,
                    size: m.len() as f64,
                    path: e.path().to_string_lossy().into_owned(),
                    protection: BackupProtection::None,
                    categories: BackupCategory::all(),
                    partial: false,
                    app_version: None,
                    schema_version: Some(v),
                    integrity: BackupIntegrity::Unchecked,
                    checked_at: None,
                    own: true,
                })
            })
            .collect()
    }

    fn record(&self, id: &str) -> Result<BackupRecord, Fail> {
        if !valid_token(id) {
            return Err(Fail::NotFound);
        }
        let r = self
            .lock()
            .file
            .records
            .iter()
            .find(|r| r.id == id)
            .cloned();
        r.or_else(|| self.checkpoints().into_iter().find(|r| r.id == id))
            .ok_or(Fail::NotFound)
    }

    /// The file of a record, re-checked: an ordinary file that still is this very backup.
    pub fn file_of(&self, id: &str) -> Result<PathBuf, Fail> {
        let r = self.record(id)?;
        let p = PathBuf::from(&r.path);
        if !plain_file(&p) {
            return Err(Fail::Missing);
        }
        if r.kind != BackupKind::PreMigration {
            let h = archive::peek(&p)?;
            if h.id != r.id || protection(&h) != r.protection {
                return Err(Fail::Changed);
            }
        }
        Ok(p)
    }

    // ── settings ──

    /// `p` comes from the native folder dialog.
    pub fn set_target(&self, p: &Path) -> Result<String, Fail> {
        let c = canonical(p).map_err(|_| Fail::Target)?;
        // S's own data folder is not a backup location (a lost folder would take the backups with it)
        let own = canonical(&self.data).map_err(|_| Fail::Target)?;
        if !c.is_dir() || is_within(&c, &own) {
            return Err(Fail::Target);
        }
        let s = c.to_string_lossy().into_owned();
        let mut i = self.lock();
        i.file.target = Some(s.clone());
        self.save(&i)?;
        drop(i);
        self.host.changed();
        Ok(s)
    }

    pub fn set_settings(&self, s: BackupSettings) -> Result<(), Fail> {
        s.valid().map_err(|_| Fail::Categories)?;
        let now = self.host.now();
        let mut i = self.lock();
        if s.schedule.enabled && i.file.target.is_none() {
            return Err(Fail::NoTarget);
        }
        if s.schedule != i.file.settings.schedule {
            i.file.next_due = s
                .schedule
                .enabled
                .then(|| next_due(self.host.as_ref(), &s.schedule, now))
                .flatten();
            i.file.missed = 0;
        }
        i.file.settings = s;
        self.save(&i)?;
        drop(i);
        self.host.changed();
        Ok(())
    }

    // ── operations ──

    fn busy(&self) -> Result<(), Fail> {
        if self.lock().op.is_some() {
            return Err(Fail::Busy);
        }
        if self.pending().is_some() {
            return Err(Fail::Pending);
        }
        Ok(())
    }

    /// Reserve the single operation slot and run `f` on its own thread.
    fn start(
        self: &Arc<Self>,
        kind: BackupOpKind,
        backup: Option<BackupKind>,
        f: Task,
    ) -> Result<(), Fail> {
        self.busy()?;
        {
            let mut i = self.lock();
            if i.op.is_some() {
                return Err(Fail::Busy);
            }
            i.op = Some(BackupProgress {
                kind,
                state: BackupOpState::Running,
                phase: BackupPhase::Preparing,
                done: 0.0,
                total: 0.0,
                estimate: 0.0,
                started_at: self.host.now(),
            });
            i.plan = None;
        }
        self.cancel.store(false, Ordering::SeqCst);
        let me = self.clone();
        let spawned = std::thread::Builder::new()
            .name("s-backup".into())
            .spawn(move || me.run(kind, backup, f));
        if spawned.is_err() {
            self.lock().op = None;
            return Err(Fail::Io);
        }
        self.host.changed();
        Ok(())
    }

    fn run(&self, kind: BackupOpKind, backup: Option<BackupKind>, f: Task) {
        let res = f(self);
        if let Err(e) = res {
            self.files.clear_staging();
            self.files.clear_journal();
            let state = if e == Fail::Cancelled {
                BackupOpState::Cancelled
            } else {
                BackupOpState::Failed
            };
            let mut i = self.lock();
            push(
                &mut i.file,
                row(
                    self.host.now(),
                    kind,
                    state,
                    backup.map(|b| (b, "")),
                    Some(e),
                ),
            );
            let _ = self.save(&i);
            drop(i);
            if state == BackupOpState::Failed && kind == BackupOpKind::Create {
                self.host.event(BackupEvent::Failed);
            }
        }
        self.lock().op = None;
        self.host.changed();
    }

    /// Update the progress; the UI is told at most five times a second.
    fn progress(&self, phase: BackupPhase, done: u64, total: u64) {
        let mut i = self.lock();
        let Some(p) = i.op.as_mut() else { return };
        let new_phase = p.phase != phase;
        p.phase = phase;
        p.state = if phase == BackupPhase::Checking {
            BackupOpState::Verifying
        } else {
            BackupOpState::Running
        };
        p.done = done as f64;
        p.total = total as f64;
        let due = i
            .last_emit
            .is_none_or(|t| t.elapsed() > Duration::from_millis(200));
        if new_phase || due {
            i.last_emit = Some(Instant::now());
            drop(i);
            self.host.changed();
        }
    }

    pub fn cancel(&self) -> bool {
        let on = self.lock().op.is_some();
        if on {
            self.cancel.store(true, Ordering::SeqCst);
        }
        on
    }

    /// Exit: a running operation is cancelled and cleans up after itself; S waits a moment for it.
    pub fn shutdown(&self) {
        if self.cancel() {
            for _ in 0..40 {
                if self.lock().op.is_none() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }

    // ── create ──

    pub fn create(self: &Arc<Self>, mut r: BackupRequest) -> Result<(), Fail> {
        if !valid_categories(&r.categories) {
            return Err(Fail::Categories);
        }
        let password = r.password.take().map(Zeroizing::new);
        match r.protection {
            BackupProtection::Password => {
                let n = password.as_ref().map_or(0, |p| p.chars().count());
                if !(crypto::PASSWORD_MIN..=crypto::PASSWORD_MAX).contains(&n) {
                    return Err(Fail::WeakPassword);
                }
            }
            BackupProtection::None => {
                if !r.plain_ack && r.categories.iter().any(|c| c.sensitive()) {
                    return Err(Fail::PlainAck);
                }
            }
            BackupProtection::Account => {}
        }
        let many = |n: usize| n == 0 || n > 10_000;
        if r.chats
            .as_ref()
            .is_some_and(|c| many(c.len()) || c.iter().any(|x| x.len() > 32))
            || r.notes.as_ref().is_some_and(|c| many(c.len()))
        {
            return Err(Fail::Categories);
        }
        let target = self.target()?;
        self.start(
            BackupOpKind::Create,
            Some(BackupKind::Manual),
            Box::new(move |e| {
                e.make(
                    BackupKind::Manual,
                    &r,
                    password.as_ref().map(|p| p.as_str()),
                    &target,
                )
                .map(|_| ())
            }),
        )
    }

    fn target(&self) -> Result<PathBuf, Fail> {
        let t = self.lock().file.target.clone().ok_or(Fail::NoTarget)?;
        let p = PathBuf::from(&t);
        // re-checked every time: an unplugged drive or a folder replaced by a link is an error, not a new location
        match canonical(&p) {
            Ok(c) if c == p && c.is_dir() => Ok(p),
            _ => Err(Fail::Target),
        }
    }

    fn ctl<'a>(&'a self, f: &'a mut dyn FnMut(u64)) -> Ctl<'a> {
        Ctl {
            cancel: &self.cancel,
            started: Instant::now(),
            progress: f,
        }
    }

    fn need(&self, p: &Path, bytes: u64) -> Result<(), Fail> {
        match self.host.free(p) {
            Some(f) if f < bytes => Err(Fail::DiskFull),
            _ => Ok(()),
        }
    }

    /// Create, verify and register one archive in `dir`. Runs inside an operation.
    fn make(
        &self,
        kind: BackupKind,
        r: &BackupRequest,
        password: Option<&str>,
        dir: &Path,
    ) -> Result<BackupRecord, Fail> {
        let id = random_hex(16);
        let now = self.host.now();
        let partial = dir.join(format!(".S-{id}.partial"));
        let est: u64 = db::estimate(&self.live())?
            .iter()
            .filter(|g| r.categories.contains(&BackupCategory::of(g.group)))
            .map(|g| g.bytes)
            .sum();
        if let Some(p) = self.lock().op.as_mut() {
            p.estimate = est as f64;
        }
        // worst case: pages are fuller than the raw text, and incompressible data is stored as it is
        let worst = est + est / 2 + 8 * MIB;
        self.need(dir, worst)?;
        self.files.save_journal(&Journal {
            op: id.clone(),
            kind: BackupOpKind::Create,
            state: BackupOpState::Running,
            at: now,
            partial: Some(partial.to_string_lossy().into_owned()),
            backup_kind: Some(kind),
            backup_id: Some(id.clone()),
            categories: r.categories.clone(),
            clean_sha: None,
            safety_id: None,
            live_ok: true,
        })?;
        let stage = self.files.new_staging()?;
        self.need(&stage, worst)?;
        let res = self.make_in(kind, r, password, dir, &id, now, &partial, &stage);
        self.files.clear_staging();
        if res.is_err() {
            // only the file this operation created itself (create_new with a random name)
            let _ = std::fs::remove_file(&partial);
        }
        self.files.clear_journal();
        let rec = res?;
        let mut i = self.lock();
        i.file.records.push(rec.clone());
        let n = i.file.records.len();
        if n > MAX_RECORDS {
            i.file.records.drain(..n - MAX_RECORDS);
        }
        push(
            &mut i.file,
            row(
                self.host.now(),
                BackupOpKind::Create,
                BackupOpState::Completed,
                Some((kind, &rec.id)),
                None,
            ),
        );
        self.save(&i)?;
        drop(i);
        self.host.event(BackupEvent::Created(kind));
        Ok(rec)
    }

    #[allow(clippy::too_many_arguments)]
    fn make_in(
        &self,
        kind: BackupKind,
        r: &BackupRequest,
        password: Option<&str>,
        dir: &Path,
        id: &str,
        now: f64,
        partial: &Path,
        stage: &Path,
    ) -> Result<BackupRecord, Fail> {
        let data = stage.join(archive::DATA);
        let sel = Selection {
            groups: r.categories.iter().map(|c| c.group()).collect(),
            chats: r.chats.clone(),
            notes: r
                .notes
                .as_ref()
                .map(|n| n.iter().map(|x| *x as i64).collect()),
        };
        let (schema, counts) = db::export(
            &self.live(),
            &data,
            &sel,
            &self.app,
            &self.cancel,
            &mut |a, b| self.progress(BackupPhase::Snapshot, a as u64, b as u64),
        )?;
        let (size, sha256) = archive::hash_file(&data, &mut self.ctl(&mut |_| {}))?;
        if size > archive::MAX_ENTRY {
            return Err(Fail::Unsafe);
        }
        let partial_sel = r.chats.is_some() || r.notes.is_some();
        let m = Manifest {
            format: archive::FORMAT,
            id: id.to_owned(),
            app_version: self.app.clone(),
            schema_version: schema,
            created_at: now,
            kind,
            categories: counts
                .iter()
                .map(|c| ManifestCategory {
                    id: BackupCategory::of(c.group),
                    records: c.rows as u32,
                })
                .collect(),
            partial: partial_sel,
            entries: vec![Entry {
                name: archive::DATA.into(),
                size,
                sha256,
            }],
        };
        let protect = match (r.protection, password) {
            (BackupProtection::None, _) => Protect::None,
            (BackupProtection::Account, _) => Protect::Account,
            (BackupProtection::Password, Some(p)) => Protect::Password(p),
            (BackupProtection::Password, None) => return Err(Fail::NeedPassword),
        };
        let total = archive::write(
            partial,
            &m,
            &data,
            &protect,
            &mut self.ctl(&mut |n| self.progress(BackupPhase::Writing, n, size)),
        )?;
        // read back from disk with the real key: only an archive that opens completely is called a backup
        let back = archive::read(
            partial,
            password,
            &mut |_| Ok(Box::new(std::io::sink())),
            &mut self.ctl(&mut |n| self.progress(BackupPhase::Checking, n, size)),
        )?;
        if back != m {
            return Err(Fail::Damaged);
        }
        let label = match kind {
            BackupKind::Scheduled => "-auto",
            BackupKind::PreRestore => "-before-restore",
            _ => "",
        };
        let base = format!("S-{}{label}", self.host.stamp(now));
        let path = (0..1000)
            .map(|n| {
                dir.join(if n == 0 {
                    format!("{base}.{}", archive::EXT)
                } else {
                    format!("{base}-{n}.{}", archive::EXT)
                })
            })
            .find(|p| std::fs::symlink_metadata(p).is_err())
            .ok_or(Fail::Io)?;
        std::fs::rename(partial, &path)?;
        Ok(BackupRecord {
            id: id.to_owned(),
            kind,
            created_at: now,
            size: total as f64,
            path: path.to_string_lossy().into_owned(),
            protection: r.protection,
            categories: r.categories.clone(),
            partial: partial_sel,
            app_version: Some(self.app.clone()),
            schema_version: Some(schema as u32),
            integrity: BackupIntegrity::Verified,
            checked_at: Some(self.host.now()),
            own: true,
        })
    }

    // ── verify / add / remove ──

    /// Register a `.sbackup` file the user chose in the native dialog. S never deletes it.
    pub fn add_existing(&self, p: &Path) -> Result<String, Fail> {
        let c = canonical(p).map_err(|_| Fail::Target)?;
        if !plain_file(&c) {
            return Err(Fail::NotABackup);
        }
        let h = archive::peek(&c)?;
        let path = c.to_string_lossy().into_owned();
        let size = std::fs::metadata(&c)?.len() as f64;
        let mut i = self.lock();
        match i.file.records.iter_mut().find(|r| r.id == h.id) {
            // a backup S knows, at a new place — but a copy never replaces a record whose file is still there
            Some(r) => {
                if r.path != path && !plain_file(Path::new(&r.path)) {
                    r.path = path;
                    r.size = size;
                    r.integrity = BackupIntegrity::Unchecked;
                    r.checked_at = None;
                    r.own = false;
                }
            }
            None => i.file.records.push(BackupRecord {
                id: h.id.clone(),
                kind: BackupKind::Manual,
                created_at: h.created_at,
                size,
                path,
                protection: protection(&h),
                categories: vec![],
                partial: false,
                app_version: None,
                schema_version: None,
                integrity: BackupIntegrity::Unchecked,
                checked_at: None,
                own: false,
            }),
        }
        self.save(&i)?;
        drop(i);
        self.host.changed();
        Ok(h.id)
    }

    pub fn verify(self: &Arc<Self>, id: &str, password: Option<String>) -> Result<(), Fail> {
        let r = self.record(id)?;
        let password = password.map(Zeroizing::new);
        self.start(
            BackupOpKind::Verify,
            Some(r.kind),
            Box::new(move |e| e.verify_now(&r, password.as_ref().map(|p| p.as_str()))),
        )
    }

    fn verify_now(&self, r: &BackupRecord, password: Option<&str>) -> Result<(), Fail> {
        let res: Result<(BackupIntegrity, Option<Manifest>), Fail> = (|| {
            let p = self.file_of(&r.id)?;
            let total = r.size as u64;
            if r.kind == BackupKind::PreMigration {
                let stage = self.files.new_staging()?;
                self.need(&stage, total * 2)?;
                self.progress(BackupPhase::Checking, 0, 0);
                db::import(
                    &p,
                    &stage.join("clean.db"),
                    &Group::ALL,
                    r.schema_version.map(i64::from),
                    &self.app,
                    &self.cancel,
                )?;
                self.files.clear_staging();
                return Ok((BackupIntegrity::Verified, None));
            }
            let mut tick = |n| self.progress(BackupPhase::Checking, n, total);
            if r.protection == BackupProtection::Password && password.is_none() {
                archive::checksum(&p, &mut self.ctl(&mut tick))?;
                return Ok((BackupIntegrity::ChecksumOnly, None));
            }
            let m = archive::read(
                &p,
                password,
                &mut |_| Ok(Box::new(std::io::sink())),
                &mut self.ctl(&mut tick),
            )?;
            Ok((BackupIntegrity::Verified, Some(m)))
        })();
        let (state, m, err) = match res {
            Ok((s, m)) => (Some(s), m, None),
            Err(e @ (Fail::Damaged | Fail::Unsafe | Fail::Changed | Fail::NotABackup)) => {
                (Some(BackupIntegrity::Damaged), None, Some(e))
            }
            Err(e) => (None, None, Some(e)),
        };
        let mut i = self.lock();
        let now = self.host.now();
        if let Some(x) = i.file.records.iter_mut().find(|x| x.id == r.id)
            && let Some(s) = state
        {
            x.integrity = s;
            x.checked_at = Some(now);
            if let Some(m) = &m {
                fill(x, m);
            }
        }
        if err.is_none() {
            push(
                &mut i.file,
                row(
                    now,
                    BackupOpKind::Verify,
                    BackupOpState::Completed,
                    Some((r.kind, &r.id)),
                    None,
                ),
            );
        }
        self.save(&i)?;
        err.map_or(Ok(()), Err)
    }

    /// Ask to remove a backup: `(token, file will be deleted)`. A file the user added only leaves the list.
    pub fn plan_remove(&self, id: &str) -> Result<(String, bool), Fail> {
        self.busy()?;
        let r = self.record(id)?;
        let file = r.own && plain_file(Path::new(&r.path));
        if file {
            self.file_of(id)?;
        }
        Ok((self.removals.issue(r.id), file))
    }

    pub fn execute_remove(&self, token: &str) -> Result<(), Fail> {
        let id = self.removals.take(token).map_err(|_| Fail::Token)?;
        self.busy()?;
        let r = self.record(&id)?;
        if r.own && plain_file(Path::new(&r.path)) && !self.host.recycle(&self.file_of(&id)?) {
            return Err(Fail::Io);
        }
        let mut i = self.lock();
        i.file.records.retain(|x| x.id != id);
        push(
            &mut i.file,
            row(
                self.host.now(),
                BackupOpKind::Remove,
                BackupOpState::Completed,
                Some((r.kind, &id)),
                None,
            ),
        );
        self.save(&i)?;
        drop(i);
        self.host.changed();
        Ok(())
    }

    /// Remove the oldest backups of one kind beyond `keep`: only files S made, verified, and that still are exactly
    /// that backup. Anything else in the folder is never looked at.
    fn retain(&self, kind: BackupKind, keep: usize) {
        let mut v: Vec<BackupRecord> = self
            .lock()
            .file
            .records
            .iter()
            .filter(|r| r.own && r.kind == kind && r.integrity == BackupIntegrity::Verified)
            .cloned()
            .collect();
        v.sort_by(|a, b| b.created_at.total_cmp(&a.created_at));
        let mut gone = Vec::new();
        for r in v.into_iter().skip(keep) {
            if self.file_of(&r.id).is_ok_and(|p| self.host.recycle(&p)) {
                gone.push(r.id);
            }
        }
        if gone.is_empty() {
            return;
        }
        let mut i = self.lock();
        i.file.records.retain(|r| !gone.contains(&r.id));
        let mut h = row(
            self.host.now(),
            BackupOpKind::Retention,
            BackupOpState::Completed,
            Some((kind, "")),
            None,
        );
        h.count = gone.len() as u32;
        push(&mut i.file, h);
        let _ = self.save(&i);
    }

    // ── schedule ──

    /// Called by the Automation coordinator. Starts a due backup and returns the next time to be called.
    pub fn tick(self: &Arc<Self>, now: f64) -> Option<f64> {
        let (due, sched) = {
            let i = self.lock();
            let s = &i.file.settings.schedule;
            if !s.enabled {
                return None;
            }
            (i.file.next_due, s.clone())
        };
        let Some(due) = due else {
            let n = next_due(self.host.as_ref(), &sched, now);
            let mut i = self.lock();
            i.file.next_due = n;
            let _ = self.save(&i);
            return n;
        };
        if due > now {
            return Some(due);
        }
        let late = now - due > LATE_MS;
        if !late && self.busy().is_err() {
            return Some(now + MINUTE);
        }
        let next = next_due(self.host.as_ref(), &sched, now);
        {
            let mut i = self.lock();
            i.file.next_due = next;
            if late {
                // every time that passed, bounded; a backup is never claimed for them
                let (mut n, mut t) = (1u32, due);
                while let Some(x) = next_due(self.host.as_ref(), &sched, t)
                    && x <= now
                    && n < 99
                {
                    n += 1;
                    t = x;
                }
                i.file.missed += n;
                i.file.last_missed = Some(t);
                let mut h = row(
                    now,
                    BackupOpKind::Schedule,
                    BackupOpState::Missed,
                    Some((BackupKind::Scheduled, "")),
                    None,
                );
                h.count = n;
                push(&mut i.file, h);
            } else {
                i.file.missed = 0;
            }
            let _ = self.save(&i);
        }
        if late {
            self.host.event(BackupEvent::Missed);
            self.host.changed();
        } else if self.start_scheduled().is_err() {
            self.host.event(BackupEvent::Failed);
        }
        next
    }

    fn start_scheduled(self: &Arc<Self>) -> Result<(), Fail> {
        let (categories, keep) = {
            let i = self.lock();
            (i.file.settings.categories.clone(), i.file.settings.keep)
        };
        self.start(
            BackupOpKind::Create,
            Some(BackupKind::Scheduled),
            Box::new(move |e| {
                let target = e.target()?;
                let r = BackupRequest {
                    categories,
                    chats: None,
                    notes: None,
                    protection: BackupProtection::Account,
                    password: None,
                    plain_ack: false,
                };
                e.make(BackupKind::Scheduled, &r, None, &target)?;
                e.retain(BackupKind::Scheduled, keep as usize);
                Ok(())
            }),
        )
    }

    // ── restore ──

    /// Verify a backup completely, rebuild it in staging and work out the differences. Changes nothing.
    pub fn prepare_restore(
        self: &Arc<Self>,
        id: &str,
        password: Option<String>,
    ) -> Result<(), Fail> {
        let r = self.record(id)?;
        let password = password.map(Zeroizing::new);
        self.start(
            BackupOpKind::PrepareRestore,
            Some(r.kind),
            Box::new(move |e| e.prepare_now(&r, password.as_ref().map(|p| p.as_str()))),
        )
    }

    fn prepare_now(&self, r: &BackupRecord, password: Option<&str>) -> Result<(), Fail> {
        let p = self.file_of(&r.id)?;
        let stage = self.files.new_staging()?;
        let (raw, clean) = (stage.join("raw.db"), stage.join("clean.db"));
        let (schema, cats, app, created, partial) = if r.kind == BackupKind::PreMigration {
            self.need(&stage, r.size as u64 * 2 + 8 * MIB)?;
            std::fs::copy(&p, &raw)?;
            let v = i64::from(r.schema_version.unwrap_or(0));
            (v, BackupCategory::all(), String::new(), r.created_at, false)
        } else {
            let m = archive::read(
                &p,
                password,
                &mut |m| {
                    if m.schema_version > LATEST_VERSION {
                        return Ok(Box::new(std::io::sink()));
                    }
                    let size: u64 = m.entries.iter().map(|e| e.size).sum();
                    if self.need(&stage, size * 2 + 8 * MIB).is_err() {
                        return Err(ArcError::DiskFull);
                    }
                    let f = std::fs::File::options()
                        .write(true)
                        .create_new(true)
                        .open(&raw)?;
                    Ok(Box::new(std::io::BufWriter::new(f)) as Box<dyn Write>)
                },
                &mut self.ctl(&mut |n| self.progress(BackupPhase::Reading, n, r.size as u64)),
            )?;
            if m.schema_version > LATEST_VERSION {
                return Err(Fail::NewerSchema);
            }
            let mut i = self.lock();
            if let Some(x) = i.file.records.iter_mut().find(|x| x.id == r.id) {
                x.integrity = BackupIntegrity::Verified;
                x.checked_at = Some(self.host.now());
                fill(x, &m);
            }
            self.save(&i)?;
            let cats = m.categories.iter().map(|c| c.id).collect();
            (
                m.schema_version,
                cats,
                m.app_version,
                m.created_at,
                m.partial,
            )
        };
        self.progress(BackupPhase::Importing, 0, 0);
        let groups: Vec<Group> = cats.iter().map(|c: &BackupCategory| c.group()).collect();
        db::import(&raw, &clean, &groups, Some(schema), &self.app, &self.cancel)?;
        std::fs::remove_file(&raw)?;
        // the current database may be the reason for the restore: if it cannot be read, say so instead of failing
        let live = self.live();
        let (diffs, live_ok) = match db::diff(&live, &clean, &groups, &self.cancel) {
            Ok(d) => (d, true),
            Err(BackupDbError::Cancelled) => return Err(Fail::Cancelled),
            Err(_) => {
                let empty = stage.join("empty.db");
                drop(Db::open(&empty, &self.app).map_err(BackupDbError::from)?);
                (db::diff(&empty, &clean, &groups, &self.cancel)?, false)
            }
        };
        let token = self.plans.issue(Staged {
            backup_id: r.id.clone(),
            categories: cats.clone(),
            live_ok,
        });
        let plan = BackupRestorePlan {
            token,
            backup_id: r.id.clone(),
            created_at: created,
            app_version: app,
            schema_version: schema as u32,
            compat: compat(Some(schema as u32)),
            partial,
            diffs: diffs
                .iter()
                .map(|d| BackupDiff {
                    category: BackupCategory::of(d.group),
                    strategy: d.group.strategy().into(),
                    current: d.current as u32,
                    backup: d.backup as u32,
                    add: d.add as u32,
                    change: d.change as u32,
                    remove: d.remove as u32,
                })
                .collect(),
            live_ok,
            expires_at: self.host.now() + PLAN_MS,
        };
        self.lock().plan = Some(plan);
        Ok(())
    }

    /// The user confirmed. S makes a safety backup of everything it has now and arms the restore; the data changes only
    /// when S starts the next time (within 15 minutes), in [`boot`].
    pub fn confirm_restore(
        self: &Arc<Self>,
        token: &str,
        categories: Vec<BackupCategory>,
    ) -> Result<(), Fail> {
        self.busy()?;
        if !valid_categories(&categories) {
            return Err(Fail::Categories);
        }
        let inside = self
            .plans
            .peek(token, |s| {
                categories.iter().all(|c| s.categories.contains(c))
            })
            .map_err(|_| Fail::Token)?;
        if !inside {
            return Err(Fail::Categories);
        }
        let s = self.plans.take(token).map_err(|_| Fail::Token)?;
        // out of the staging folder's way: the safety backup uses staging too
        let clean = self.files.staging().join("clean.db");
        let armed = self.files.dir.join("restore.db");
        let _ = std::fs::remove_file(&armed);
        std::fs::rename(&clean, &armed).map_err(|_| Fail::Expired)?;
        self.files.clear_staging();
        self.start(
            BackupOpKind::Restore,
            None,
            Box::new(move |e| {
                let res = e.arm(&s, categories, &armed);
                if res.is_err() {
                    let _ = std::fs::remove_file(&armed);
                }
                res
            }),
        )
    }

    fn arm(&self, s: &Staged, categories: Vec<BackupCategory>, armed: &Path) -> Result<(), Fail> {
        let mut safety_id = None;
        if s.live_ok {
            self.progress(BackupPhase::Safety, 0, 0);
            let dir = self.files.safety();
            std::fs::create_dir_all(&dir)?;
            let r = BackupRequest {
                categories: BackupCategory::all(),
                chats: None,
                notes: None,
                protection: BackupProtection::Account,
                password: None,
                plain_ack: false,
            };
            // no safety backup, no restore
            safety_id = Some(self.make(BackupKind::PreRestore, &r, None, &dir)?.id);
            self.retain(BackupKind::PreRestore, KEEP_SAFETY);
        }
        let (_, sha) = archive::hash_file(armed, &mut self.ctl(&mut |_| {}))?;
        self.files.save_journal(&Journal {
            op: random_hex(16),
            kind: BackupOpKind::Restore,
            state: BackupOpState::Planned,
            at: self.host.now(),
            partial: None,
            backup_kind: None,
            backup_id: Some(s.backup_id.clone()),
            categories,
            clean_sha: Some(sha),
            safety_id,
            live_ok: s.live_ok,
        })?;
        Ok(())
    }

    /// Forget a prepared, armed or interrupted restore. S's data stays as it is.
    pub fn discard_restore(&self) -> Result<(), Fail> {
        if self.lock().op.is_some() {
            return Err(Fail::Busy);
        }
        let armed = self.pending().is_some();
        self.files.clear_staging();
        let _ = std::fs::remove_file(self.files.dir.join("restore.db"));
        self.files.clear_journal();
        let mut i = self.lock();
        i.plan = None;
        if armed {
            push(
                &mut i.file,
                row(
                    self.host.now(),
                    BackupOpKind::Restore,
                    BackupOpState::Cancelled,
                    None,
                    None,
                ),
            );
            self.save(&i)?;
        }
        drop(i);
        self.host.changed();
        Ok(())
    }

    /// Try an interrupted restore again at the next start (only after the user asked for it).
    pub fn retry_restore(&self) -> Result<(), Fail> {
        if self.lock().op.is_some() {
            return Err(Fail::Busy);
        }
        let mut j = self
            .files
            .load_journal()
            .filter(|j| {
                j.kind == BackupOpKind::Restore && j.state == BackupOpState::RecoveryRequired
            })
            .ok_or(Fail::NotFound)?;
        j.state = BackupOpState::Planned;
        j.at = self.host.now();
        self.files.save_journal(&j)?;
        self.host.changed();
        Ok(())
    }
}

fn fill(x: &mut BackupRecord, m: &Manifest) {
    x.categories = m.categories.iter().map(|c| c.id).collect();
    x.partial = m.partial;
    x.app_version = Some(m.app_version.clone());
    x.schema_version = u32::try_from(m.schema_version).ok();
    if !x.own {
        x.kind = m.kind;
    }
}

fn protection(h: &archive::Header) -> BackupProtection {
    match h.protection {
        crypto::Wrap::None => BackupProtection::None,
        crypto::Wrap::Account { .. } => BackupProtection::Account,
        crypto::Wrap::Password { .. } => BackupProtection::Password,
    }
}

fn compat(v: Option<u32>) -> BackupCompat {
    match v.map(i64::from) {
        None => BackupCompat::Unknown,
        Some(v) if v == LATEST_VERSION => BackupCompat::Same,
        Some(v) if v < LATEST_VERSION => BackupCompat::Older,
        Some(_) => BackupCompat::Newer,
    }
}

/// An ordinary file (no link, no junction, no device).
fn plain_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && !is_reparse_point(&m))
}

// ── start-up ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootOutcome {
    /// nothing was open
    Clean,
    /// a backup was cut off; its unfinished file was removed
    Interrupted,
    Restored,
    /// the restore could not be applied; the data is as before
    RestoreFailed,
    /// S was cut off while applying; the data is as before and the user decides
    RecoveryRequired,
    /// confirmed too long ago: not applied
    Expired,
}

/// Settle what the last run left open. Must run before anything opens `s.db`.
pub fn boot(data: &Path, app: &str, now: f64) -> BootOutcome {
    let files = Files::new(data);
    let Some(mut j) = files.load_journal() else {
        files.clear_staging();
        return BootOutcome::Clean;
    };
    let armed = files.dir.join("restore.db");
    let live = data.join("s.db");
    let (mut f, _) = files.load();
    let b = j_backup(&j);
    let mut done = |state, reason: Option<Fail>, kind| {
        push(
            &mut f,
            row(
                now,
                kind,
                state,
                b.as_ref().map(|b| (b.0, b.1.as_str())),
                reason,
            ),
        );
        let _ = files.save(&f);
    };
    if j.kind != BackupOpKind::Restore {
        if let Some(p) = j.partial.as_deref().map(Path::new)
            && p.file_name().and_then(|n| n.to_str()) == Some(&format!(".S-{}.partial", j.op))
            && plain_file(p)
        {
            let _ = std::fs::remove_file(p);
        }
        done(BackupOpState::Interrupted, Some(Fail::Interrupted), j.kind);
        files.clear_staging();
        files.clear_journal();
        return BootOutcome::Interrupted;
    }
    files.clear_staging();
    let finish = |files: &Files| {
        files.clear_journal();
        let _ = std::fs::remove_file(&armed);
    };
    match j.state {
        BackupOpState::Planned => {
            if !(0.0..=APPLY_MS).contains(&(now - j.at)) {
                done(
                    BackupOpState::Cancelled,
                    Some(Fail::Expired),
                    BackupOpKind::Restore,
                );
                finish(&files);
                return BootOutcome::Expired;
            }
            let never = AtomicBool::new(false);
            let same = archive::hash_file(
                &armed,
                &mut Ctl {
                    cancel: &never,
                    started: Instant::now(),
                    progress: &mut |_| {},
                },
            )
            .is_ok_and(|(_, sha)| Some(sha) == j.clean_sha);
            if !same {
                done(
                    BackupOpState::Failed,
                    Some(Fail::Changed),
                    BackupOpKind::Restore,
                );
                finish(&files);
                return BootOutcome::RestoreFailed;
            }
            // written before the first change: a crash from here on is recognised at the next start
            j.state = BackupOpState::Running;
            if files.save_journal(&j).is_err() {
                done(BackupOpState::Failed, Some(Fail::Io), BackupOpKind::Restore);
                finish(&files);
                return BootOutcome::RestoreFailed;
            }
            match apply(&live, &armed, &j, app, now) {
                Ok(()) => {
                    done(BackupOpState::Completed, None, BackupOpKind::Restore);
                    finish(&files);
                    BootOutcome::Restored
                }
                Err(e) => {
                    done(BackupOpState::Failed, Some(e), BackupOpKind::Restore);
                    finish(&files);
                    BootOutcome::RestoreFailed
                }
            }
        }
        BackupOpState::Running => {
            // the marker is written by the same transaction as the data: it decides what really happened
            if db::last_restore(&live).as_deref() == Some(&j.op) {
                done(BackupOpState::Completed, None, BackupOpKind::Restore);
                finish(&files);
                return BootOutcome::Restored;
            }
            j.state = BackupOpState::RecoveryRequired;
            let _ = files.save_journal(&j);
            done(
                BackupOpState::RecoveryRequired,
                Some(Fail::Interrupted),
                BackupOpKind::Restore,
            );
            BootOutcome::RecoveryRequired
        }
        BackupOpState::RecoveryRequired => BootOutcome::RecoveryRequired,
        _ => {
            finish(&files);
            BootOutcome::Clean
        }
    }
}

fn j_backup(j: &Journal) -> Option<(BackupKind, String)> {
    j.backup_id
        .clone()
        .map(|id| (j.backup_kind.unwrap_or(BackupKind::Manual), id))
}

fn apply(live: &Path, armed: &Path, j: &Journal, app: &str, now: f64) -> Result<(), Fail> {
    match Db::open(live, app) {
        Ok(_) => {}
        // the file was already unreadable when the user confirmed, and is still: set it aside, start a new one
        Err(PersistError::Open(_) | PersistError::Sqlite(_)) if !j.live_ok => {
            for ext in ["db-wal", "db-shm", "db"] {
                let p = live.with_extension(ext);
                if p.exists() {
                    std::fs::rename(&p, live.with_extension(format!("damaged-{now:.0}.{ext}")))?;
                }
            }
            Db::open(live, app).map_err(BackupDbError::from)?;
        }
        Err(PersistError::NewerSchema { .. }) => return Err(Fail::NewerSchema),
        Err(_) => return Err(Fail::Database),
    }
    let groups: Vec<Group> = j.categories.iter().map(|c| c.group()).collect();
    db::apply(live, armed, &groups, &j.op)?;
    if db::last_restore(live).as_deref() != Some(&j.op) {
        return Err(Fail::Database);
    }
    Ok(())
}
