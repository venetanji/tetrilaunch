// Keep native progress separate from the original desktop/Steam save. A
// process lock and atomic rename prevent simultaneous or interrupted writes.
use crate::{
    campaign::{today, Career, Record, Settings},
    progression::Profile,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::PathBuf,
};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Pilot {
    profile: Profile,
    awards: Vec<String>,
    records: Vec<Record>,
    tier_s: bool,
}
#[derive(Serialize, Deserialize)]
struct Store {
    version: u32,
    active: usize,
    settings: Settings,
    pilots: [Pilot; 3],
}
impl Default for Store {
    fn default() -> Self {
        Self {
            version: 1,
            active: 0,
            settings: Settings::default(),
            pilots: Default::default(),
        }
    }
}
pub struct Storage {
    path: Option<PathBuf>,
    _lock: Option<File>,
    store: Store,
}
impl Storage {
    pub fn open(memory: bool) -> io::Result<Self> {
        if memory {
            return Self::load(None);
        }
        let root = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .ok_or_else(|| io::Error::other("Cannot locate user data directory"))?;
        Self::load(Some(root.join("tetrilaunch-native")))
    }
    fn load(dir: Option<PathBuf>) -> io::Result<Self> {
        let mut s = Self {
            path: None,
            _lock: None,
            store: Store::default(),
        };
        if let Some(dir) = dir {
            fs::create_dir_all(&dir)?;
            let lock = File::options()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(dir.join("career.lock"))?;
            lock.try_lock()
                .map_err(|_| io::Error::other("Native profiles already open in another process"))?;
            s._lock = Some(lock);
            let path = dir.join("career.json");
            match fs::read(&path) {
                Ok(bytes) => {
                    s.store = serde_json::from_slice(&bytes)?;
                    if s.store.version != 1
                        || s.store.active >= 3
                        || s.store.pilots.iter().any(|p| !p.profile.valid())
                    {
                        return Err(io::Error::other(
                            "Unrecognized native save. Original retained.",
                        ));
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
            s.path = Some(path);
        }
        Ok(s)
    }
    pub fn enter(&mut self, seed: u32, practice: bool) -> Career {
        let slot = self.store.active;
        let p = std::mem::take(&mut self.store.pilots[slot]);
        let mut c = Career::default();
        c.slot = slot;
        c.day = today();
        c.practice = practice;
        c.profile = p.profile;
        c.tier = c.profile.tier();
        c.awards = p.awards;
        c.records = p.records;
        c.tier_s = p.tier_s;
        c.seed_word = seed;
        c.settings = self.store.settings.clone();
        c.save();
        c.home();
        c
    }
    pub fn flush(&mut self, c: &mut Career) -> io::Result<()> {
        if !c.dirty && c.switch.is_none() {
            return Ok(());
        }
        self.store.pilots[c.slot] = Pilot {
            profile: c.profile.clone(),
            awards: c.awards.clone(),
            records: c.records.clone(),
            tier_s: c.tier_s,
        };
        self.store.settings = c.settings.clone();
        self.store.active = c.switch.unwrap_or(c.slot);
        if !c.profile.valid() {
            return Err(io::Error::other("Invalid pilot data"));
        }
        if let Some(path) = &self.path {
            let tmp = path.with_extension("tmp");
            let mut f = File::create(&tmp)?;
            f.write_all(&serde_json::to_vec(&self.store)?)?;
            f.sync_all()?;
            fs::rename(tmp, path)?;
            #[cfg(unix)]
            File::open(path.parent().unwrap())?.sync_all()?;
        }
        c.dirty = false;
        if c.switch.is_some() {
            *c = self.enter(c.seed_word, c.practice);
        }
        Ok(())
    }
}
#[test]
fn profile_lock_roundtrip_isolation_and_corrupt_file_protection() {
    let path = std::env::temp_dir().join(format!("tetrilaunch-pilot-test-{}", std::process::id()));
    let load = || Storage::load(Some(path.clone()));
    let mut storage = load().unwrap();
    assert!(load().is_err());
    let mut c = storage.enter(10, false);
    c.profile.salvage = 15;
    c.settings.music = false;
    c.switch = Some(1);
    storage.flush(&mut c).unwrap();
    assert_eq!(c.profile.salvage, 0);
    c.switch = Some(0);
    storage.flush(&mut c).unwrap();
    drop(storage);
    let c = load().unwrap().enter(1, false);
    assert_eq!(c.profile.salvage, 15);
    assert!(!c.settings.music);
    let file = path.join("career.json");
    fs::write(&file, "invalid").unwrap();
    assert!(load().is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "invalid");
    fs::remove_dir_all(path).unwrap();
}
