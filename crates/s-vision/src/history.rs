//! Settings and the optional history in `<data>\vision`: plain, unencrypted files of the user's profile. Written atomically
//! and only when something changed. A deleted record is removed from the files; erasing the disk blocks is not promised.
use crate::model::{Record, Settings};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const MAX_RECORDS: usize = 200;
pub const MAX_IMAGES_BYTES: u64 = 200 * 1024 * 1024;
pub const MAX_TEXT: usize = 40_000;
const MAX_FILE: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub settings: Settings,
    /// newest first
    pub records: Vec<Record>,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(data: &Path) -> Store {
        Store {
            dir: data.join("vision"),
        }
    }
    fn file(&self) -> PathBuf {
        self.dir.join("state.json")
    }
    fn image(&self, id: &str) -> Option<PathBuf> {
        valid_id(id).then(|| self.dir.join(format!("{id}.png")))
    }
    /// An unreadable file is set aside, never overwritten.
    pub fn load(&self) -> State {
        let f = self.file();
        match std::fs::metadata(&f) {
            Ok(m) if m.len() <= MAX_FILE => {
                if let Some(s) = std::fs::read(&f)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<State>(&b).ok())
                {
                    return s;
                }
            }
            Ok(_) => {}
            Err(_) => return State::default(),
        }
        let _ = std::fs::rename(
            &f,
            self.dir
                .join(format!("state.unreadable-{}.json", crate::now_ms() as u64)),
        );
        State::default()
    }
    pub fn save(&self, s: &State) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join("state.json.tmp");
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec(s)?)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, self.file())
    }
    pub fn put_image(&self, id: &str, png: &[u8]) -> bool {
        self.image(id).is_some_and(|p| {
            std::fs::create_dir_all(&self.dir).is_ok() && std::fs::write(p, png).is_ok()
        })
    }
    pub fn get_image(&self, id: &str) -> Option<Vec<u8>> {
        let p = self.image(id)?;
        let m = std::fs::symlink_metadata(&p).ok()?;
        (m.is_file() && m.len() <= 64 * 1024 * 1024)
            .then(|| std::fs::read(p).ok())
            .flatten()
    }
    pub fn drop_image(&self, id: &str) {
        if let Some(p) = self.image(id) {
            let _ = std::fs::remove_file(p);
        }
    }
    fn image_len(&self, id: &str) -> u64 {
        self.image(id)
            .and_then(|p| std::fs::metadata(p).ok())
            .map_or(0, |m| m.len())
    }
    /// Retention: age, number of records, size of stored images. Returns whether something was removed.
    pub fn trim(&self, s: &mut State, now: f64) -> bool {
        let oldest = now - s.settings.history_days as f64 * 86_400_000.0;
        let before = s.records.len();
        let mut gone: Vec<String> = Vec::new();
        let mut n = 0;
        s.records.retain(|r| {
            n += 1;
            let keep = r.at >= oldest && n <= MAX_RECORDS;
            if !keep && r.image {
                gone.push(r.id.clone());
            }
            keep
        });
        let mut changed = s.records.len() != before;
        let mut sum = 0;
        for r in s.records.iter_mut().filter(|r| r.image) {
            sum += self.image_len(&r.id);
            if sum > MAX_IMAGES_BYTES {
                r.image = false;
                changed = true;
                gone.push(r.id.clone());
            }
        }
        gone.iter().for_each(|id| self.drop_image(id));
        changed
    }
    /// Bytes of stored images.
    pub fn images_size(&self, s: &State) -> u64 {
        s.records
            .iter()
            .filter(|r| r.image)
            .map(|r| self.image_len(&r.id))
            .sum()
    }
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
