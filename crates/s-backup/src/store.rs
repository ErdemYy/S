//! S Backup's own small files in `<data dir>\backup`: the backup list, settings and history (`state.json`) and the
//! recovery journal (`op.json`). They are outside the database on purpose: a restore replaces database content, and the
//! journal must be readable before the database is opened. Written atomically (temp file, flush, rename). No secrets.
use crate::model::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAX_RECORDS: usize = 500;
pub const MAX_HISTORY: usize = 200;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StateFile {
    pub settings: BackupSettings,
    pub target: Option<String>,
    pub next_due: Option<f64>,
    pub missed: u32,
    pub last_missed: Option<f64>,
    pub records: Vec<BackupRecord>,
    pub history: Vec<BackupHistoryRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Journal {
    pub op: String,
    pub kind: BackupOpKind,
    pub state: BackupOpState,
    pub at: f64,
    /// create: the unfinished file this operation owns
    pub partial: Option<String>,
    pub backup_kind: Option<BackupKind>,
    /// restore
    pub backup_id: Option<String>,
    pub categories: Vec<BackupCategory>,
    pub clean_sha: Option<String>,
    pub safety_id: Option<String>,
    pub live_ok: bool,
}

pub struct Files {
    pub dir: PathBuf,
}
impl Files {
    pub fn new(data: &Path) -> Self {
        Self {
            dir: data.join("backup"),
        }
    }
    pub fn staging(&self) -> PathBuf {
        self.dir.join("staging")
    }
    pub fn safety(&self) -> PathBuf {
        self.dir.join("safety")
    }
    fn state(&self) -> PathBuf {
        self.dir.join("state.json")
    }
    fn journal(&self) -> PathBuf {
        self.dir.join("op.json")
    }

    /// `(state, reset)`: an unreadable file is set aside, never overwritten.
    pub fn load(&self) -> (StateFile, bool) {
        match read::<StateFile>(&self.state()) {
            Ok(Some(mut s)) => {
                if s.settings.valid().is_err() {
                    s.settings = BackupSettings::default();
                }
                (s, false)
            }
            Ok(None) => (StateFile::default(), false),
            Err(()) => {
                let aside = self
                    .dir
                    .join(format!("state.unreadable-{}.json", s_persistence::now_ms()));
                let _ = std::fs::rename(self.state(), aside);
                (StateFile::default(), true)
            }
        }
    }
    pub fn save(&self, s: &StateFile) -> std::io::Result<()> {
        write(&self.state(), s)
    }
    pub fn load_journal(&self) -> Option<Journal> {
        read(&self.journal()).ok().flatten()
    }
    pub fn save_journal(&self, j: &Journal) -> std::io::Result<()> {
        write(&self.journal(), j)
    }
    pub fn clear_journal(&self) {
        let _ = std::fs::remove_file(self.journal());
    }
    /// S's own staging folder only; a link in its place is removed, not followed.
    pub fn clear_staging(&self) {
        let p = self.staging();
        match std::fs::symlink_metadata(&p) {
            Ok(m) if s_security::scope::is_reparse_point(&m) => {
                let _ = std::fs::remove_dir(&p);
            }
            Ok(_) => {
                let _ = std::fs::remove_dir_all(&p);
            }
            Err(_) => {}
        }
    }
    pub fn new_staging(&self) -> std::io::Result<PathBuf> {
        self.clear_staging();
        let p = self.staging();
        std::fs::create_dir_all(&self.dir)?;
        std::fs::create_dir(&p)?;
        Ok(p)
    }
}

fn read<T: DeserializeOwned>(p: &Path) -> Result<Option<T>, ()> {
    match std::fs::metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.len() <= 4 << 20 => {}
        _ => return Err(()),
    }
    let t = std::fs::read(p).map_err(|_| ())?;
    serde_json::from_slice(&t).map(Some).map_err(|_| ())
}

fn write<T: Serialize>(p: &Path, v: &T) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&serde_json::to_vec(v)?)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, p)
}
