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
// Use paths local to a Windows user even when launched from a shell that
// happens to provide HOME. Keep Unix and existing XDG overrides intact.
fn data_home(windows: bool, env: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let absolute = |name: &str| env(name).filter(|p| p.is_absolute());
    let xdg = || absolute("XDG_DATA_HOME");
    let home = || absolute("HOME").map(|p| p.join(".local/share"));
    if windows {
        xdg()
            .or_else(|| absolute("LOCALAPPDATA"))
            .or_else(|| absolute("APPDATA"))
            .or_else(|| absolute("USERPROFILE").map(|p| p.join("AppData").join("Local")))
            .or_else(home)
    } else {
        xdg().or_else(home)
    }
}
impl Storage {
    pub fn open(memory: bool) -> io::Result<Self> {
        if memory {
            return Self::load(None);
        }
        let root = data_home(cfg!(windows), |key| {
            std::env::var_os(key).map(PathBuf::from)
        })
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
        c.front();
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
            // The active controller belongs to the session, outside pilot data.
            let pad_style = c.pad_style;
            *c = self.enter(c.seed_word, c.practice);
            c.pad_style = pad_style;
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

#[test]
fn windows_uses_local_app_data_without_unix_environment() {
    let root = std::env::temp_dir();
    for key in ["LOCALAPPDATA", "APPDATA", "USERPROFILE"] {
        let path = data_home(true, |k| (k == key).then(|| root.clone()));
        assert_eq!(
            path.unwrap(),
            if key == "USERPROFILE" {
                root.join("AppData").join("Local")
            } else {
                root.clone()
            }
        );
    }
    assert_eq!(
        data_home(true, |k| Some(root.join(k))),
        Some(root.join("XDG_DATA_HOME"))
    );
    assert_eq!(data_home(false, |_| Some(PathBuf::from("relative"))), None);
}

#[test]
fn switching_pilots_preserves_current_controller_labels() {
    use crate::campaign::PadStyle;
    let mut storage = Storage::open(true).unwrap();
    let mut c = storage.enter(10, false);
    c.pad_style = Some(PadStyle::PlayStation);
    c.switch = Some(1);
    storage.flush(&mut c).unwrap();
    assert_eq!(c.slot, 1);
    c.bindings(true);
    assert_eq!(c.menu.as_ref().unwrap().items[0].label, "Fire   Cross");
    c.pad_style = None;
    c.switch = Some(0);
    storage.flush(&mut c).unwrap();
    assert!(c.pad_style.is_none());
}
