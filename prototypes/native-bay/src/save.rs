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
    #[serde(default)]
    settings: Settings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner: Option<String>,
    pilots: [Pilot; 3],
}
impl Default for Store {
    fn default() -> Self {
        Self {
            version: 1,
            active: 0,
            settings: Settings::default(),
            owner: None,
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
    #[cfg(feature = "steam")]
    pub fn steam(id: u64) -> io::Result<Self> {
        let env = |key| {
            std::env::var_os(key)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let root = if cfg!(windows) {
            env("APPDATA")
        } else {
            env("HOME").map(|p| {
                p.join(if cfg!(target_os = "macos") {
                    "Library/Application Support"
                } else {
                    ".config"
                })
            })
        }
        .ok_or_else(|| io::Error::other("Cannot locate Steam save root"))?;
        Self::account(root, id)
    }
    #[cfg(any(feature = "steam", test))]
    fn account(root: PathBuf, id: u64) -> io::Result<Self> {
        if id == 0 {
            return Err(io::Error::other("Missing Steam identity"));
        }
        let owner = id.to_string();
        let dir = root.join("Tetrilaunch/saves").join(&owner);
        Self::load_for(Some(dir), Some(owner))
    }
    pub(crate) fn load(dir: Option<PathBuf>) -> io::Result<Self> {
        Self::load_for(dir, None)
    }
    fn load_for(dir: Option<PathBuf>, owner: Option<String>) -> io::Result<Self> {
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
            if owner.is_some() && path.try_exists()? && path.metadata()?.len() > 1024 * 1024 {
                return Err(io::Error::other("Steam career exceeds 1 MiB"));
            }
            match fs::read(&path) {
                Ok(bytes) => {
                    s.store = serde_json::from_slice(&bytes)?;
                    if s.store.owner != owner {
                        return Err(io::Error::other("Native save belongs to another account"));
                    }
                    if s.store.version != 1
                        || s.store.active >= 3
                        || s.store.pilots.iter().any(|p| !p.profile.valid())
                    {
                        return Err(io::Error::other(
                            "Unrecognized native save. Original retained.",
                        ));
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if owner.is_some() && dir.join("device.json").try_exists()? {
                        return Err(io::Error::other(
                            "Missing Steam career. Check Cloud sync before restarting.",
                        ));
                    }
                    s.store.owner = owner;
                }
                Err(e) => return Err(e),
            }
            if s.store.owner.is_some() {
                let local = dir.join("device.json");
                s.store.settings = if local.try_exists()? {
                    serde_json::from_slice(&fs::read(local)?)?
                } else {
                    Settings::default()
                };
            }
            s.path = Some(path);
        }
        Ok(s)
    }
    #[cfg(feature = "steam")]
    pub fn saved_awards(&self) -> impl Iterator<Item = &String> {
        self.store.pilots.iter().flat_map(|p| p.awards.iter())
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
            if self.store.owner.is_some() {
                // Only career.json is included by the native Auto-Cloud rule.
                let mut career = serde_json::to_value(&self.store)?;
                career.as_object_mut().unwrap().remove("settings");
                let data = serde_json::to_vec(&career)?;
                if data.len() > 1024 * 1024 {
                    return Err(io::Error::other("Steam career exceeds 1 MiB"));
                }
                atomic_save(path, &data)?;
                atomic_save(
                    &path.with_file_name("device.json"),
                    &serde_json::to_vec(&self.store.settings)?,
                )?;
            } else {
                atomic_save(path, &serde_json::to_vec(&self.store)?)?;
            }
        }
        c.dirty = false;
        if c.switch.is_some() {
            // The active controller belongs to the session, outside pilot data.
            let pad_style = c.pad_style;
            let song_run = c.song_run;
            *c = self.enter(c.seed_word, c.practice);
            c.pad_style = pad_style;
            c.song_run = song_run;
        }
        Ok(())
    }
}
fn atomic_save(path: &std::path::Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path)?;
    #[cfg(unix)]
    File::open(path.parent().unwrap())?.sync_all()?;
    Ok(())
}

#[test]
fn steam_cloud_isolates_accounts_and_preserves_desktop_and_local_preferences() {
    let base = std::env::temp_dir().join(format!("bay-cloud-{}", std::process::id()));
    let account = |id| Storage::account(base.clone(), id);
    let dir = |id: u64| base.join("Tetrilaunch/saves").join(id.to_string());
    let first = 76561198123456789;
    let second = first + 1;
    assert!(account(0).is_err());
    let mut a = account(first).unwrap();
    let old = dir(first).join("progress.json");
    fs::write(&old, b"original").unwrap();
    let mut c = a.enter(1, false);
    c.profile.salvage = 52;
    c.settings.music = false;
    a.flush(&mut c).unwrap();
    drop(a);
    let path = dir(first).join("career.json");
    let data = fs::read(&path).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(json["owner"], first.to_string());
    assert!(json.get("settings").is_none());
    let c = account(first).unwrap().enter(1, false);
    assert!(!c.settings.music);
    assert_eq!(c.profile.salvage, 52);
    assert_eq!(account(second).unwrap().enter(1, false).profile.salvage, 0);
    fs::write(dir(second).join("career.json"), data).unwrap();
    assert!(account(second).is_err());
    fs::remove_file(path).unwrap();
    assert!(account(first).is_err());
    assert_eq!(fs::read(old).unwrap(), b"original");
    fs::remove_dir_all(base).unwrap();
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
    c.settings.haptics = false;
    c.switch = Some(1);
    storage.flush(&mut c).unwrap();
    assert_eq!(c.profile.salvage, 0);
    c.switch = Some(0);
    storage.flush(&mut c).unwrap();
    drop(storage);
    let c = load().unwrap().enter(1, false);
    assert_eq!(c.profile.salvage, 15);
    assert!(!c.settings.music);
    assert!(!c.settings.haptics);
    assert!(
        serde_json::from_str::<Settings>(r#"{"sound":false}"#)
            .unwrap()
            .haptics
    );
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
