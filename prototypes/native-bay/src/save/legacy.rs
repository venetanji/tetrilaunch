// Read-only bridge from app/desktop/steam-save.js. Electron's account file
// wraps JSON-encoded localStorage strings. It contains no device preferences.
use super::{Career, Pilot, Profile};
use crate::progression::IDS;
use serde::{de::DeserializeOwned, Deserialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::Path,
};

const MAX_BYTES: usize = 1024 * 1024;
const SCHOOL_CONTRACT: &str = "378114-1-0";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Envelope {
    version: u8,
    account_id: String,
    values: BTreeMap<String, String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Onboarding {
    dev_mode: bool,
    seen_tutorial: bool,
    seen_drag_hint: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Meta {
    licence: Option<u8>,
    mark: u8,
    celebrated_mark: Option<u8>,
    runs: u32,
    best_bay: u8,
    salvage: i32,
    tier_contracts: u8,
    tier_run_done: bool,
    sealed_marks: Vec<u8>,
    seal_break_seen: bool,
    skydeck_celebrated: bool,
    claimed_contracts: Vec<String>,
    achievements: Vec<String>,
    unlocks: Vec<String>,
    loadout: BTreeMap<String, u8>,
    slots: Option<u8>,
    stowed: Vec<String>,
    system_drills_seen: Vec<String>,
    seen_contract_board: bool,
    seen_draft: bool,
    seen_refit: bool,
    acked: BTreeMap<String, String>,
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid legacy Steam progress. Original files retained.",
    )
}

fn object<T: DeserializeOwned + Default>(raw: Option<String>) -> io::Result<T> {
    let Some(text) = raw else {
        return Ok(T::default());
    };
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|_| invalid())?;
    if !value
        .as_object()
        .is_some_and(|o| o.values().all(|v| !v.is_null()))
    {
        return Err(invalid());
    }
    serde_json::from_value(value).map_err(|_| invalid())
}

fn score(raw: Option<String>) -> io::Result<i32> {
    let Some(s) = raw else { return Ok(0) };
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }
    s.parse().map_err(|_| invalid())
}

fn pilot(data: &[u8], owner: &str) -> io::Result<Pilot> {
    let doc: Envelope = serde_json::from_slice(data).map_err(|_| invalid())?;
    if doc.version != 1
        || owner.len() != 17
        || !owner.bytes().all(|b| b.is_ascii_digit())
        || doc.account_id != owner
    {
        return Err(invalid());
    }
    let mut values = doc.values;
    if serde_json::to_vec(&values)?.len() > MAX_BYTES {
        return Err(invalid());
    }
    let m: Meta = object(values.remove("tetrilaunch.meta"))?;
    let flags: Onboarding = object(values.remove("tetrilaunch.onboarding"))?;
    let best = score(values.remove("tetrilaunch.best"))?;
    let sandbox = score(values.remove("tetrilaunch.best.sandbox"))?;
    score(values.remove("tetrilaunch.bays"))?;
    if values
        .remove("tetrilaunch.name")
        .is_some_and(|name| name.encode_utf16().count() > 128)
        || !values.is_empty()
        || m.salvage < 0
        || m.acked
            .keys()
            .any(|k| matches!(k.as_str(), "__proto__" | "constructor" | "prototype"))
        || m.loadout.keys().any(|k| !IDS.contains(&k.as_str()))
    {
        return Err(invalid());
    }

    // store.ts graduates pre-licence players and graduates with filed runs.
    // An explicit mid-school licence alone must never skip the exam.
    let filed = m.runs > 0 || m.mark > 0;
    let played = filed
        || m.best_bay > 1
        || m.salvage > 0
        || !m.unlocks.is_empty()
        || !m.claimed_contracts.is_empty()
        || m.tier_contracts > 0
        || flags.seen_tutorial;
    let licence = match m.licence {
        None if played => 10,
        Some(4..=10) if filed => 10,
        other => other.unwrap_or_default(),
    };
    let mut profile = Profile {
        licence,
        mark: m.mark,
        runs: m.runs,
        best_bay: m.best_bay,
        salvage: m.salvage,
        celebrated_mark: Some(m.celebrated_mark.unwrap_or(m.mark).min(m.mark)),
        milestones: m.tier_contracts,
        tier_run_done: m.tier_run_done,
        sealed_marks: m.sealed_marks,
        seal_break_seen: m.seal_break_seen,
        skydeck_celebrated: m.skydeck_celebrated,
        claimed_contracts: m.claimed_contracts,
        unlocks: m.unlocks,
        ..Profile::default()
    };
    for (i, id) in IDS.iter().enumerate() {
        if let Some(&tier) = m.loadout.get(*id) {
            profile.loadout[i] = profile.loadout[i].max(tier);
        }
        profile.stowed[i] = m.stowed.iter().any(|k| k == id);
        profile.drill_seen[i] = m.system_drills_seen.iter().any(|k| k == id);
    }
    let owned = profile.loadout.iter().filter(|&&n| n > 0).count() as u8;
    profile.slots = m.slots.unwrap_or_else(|| profile.slots.max(owned));
    // Match meta.ts refundRetiredUnlocks, once per removed modifier.
    for (id, refund) in [
        ("demo", 45),
        ("bulk", 55),
        ("micro", 90),
        ("sturdy", 110),
        ("overclock", 140),
        ("short-lines", 150),
        ("bond-breaker", 320),
        ("auto", 360),
    ] {
        if profile.has(id) {
            profile.salvage = profile.salvage.checked_add(refund).ok_or_else(invalid)?;
            profile.unlocks.retain(|k| k != id);
        }
    }
    if !profile.valid() {
        return Err(invalid());
    }
    let mut c = Career::default();
    c.profile = profile;
    c.tier_s = flags.dev_mode;
    #[cfg(feature = "steam")]
    let allowed = crate::steam::catalog();
    #[cfg(not(feature = "steam"))]
    let allowed: Vec<String> = serde_json::from_str::<Vec<serde_json::Value>>(include_str!(
        "../../../../store/steam/achievements/catalog.json"
    ))?
    .iter()
    .map(|entry| entry["apiName"].as_str().unwrap().to_owned())
    .collect();
    for id in m.achievements {
        if allowed.contains(&id) {
            c.award(&id);
        }
    }
    if c.tier_s {
        c.award("SECRET_TIER_S");
    }
    if c.profile
        .claimed_contracts
        .iter()
        .any(|id| id != SCHOOL_CONTRACT)
    {
        c.award("FIRST_CONTRACT");
    }
    for (mode, n) in [("Deep Run", best), ("Tier S", sandbox)] {
        if n > 0 {
            c.score(mode, n, "Previous version");
        }
    }
    Ok(Pilot {
        profile: c.profile,
        records: c.records,
        awards: c.awards,
        tier_s: c.tier_s,
        checkpoint: None,
    })
}

pub(super) fn read(dir: &Path, owner: &str) -> io::Result<Option<Pilot>> {
    let file = dir.join("progress.json");
    match fs::symlink_metadata(&file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if dir.join("progress.json.bak").try_exists()? {
                return Err(io::Error::other("Missing Steam progress.json. Restore it from the legacy backup before starting."));
            }
            return Ok(None);
        }
        Err(e) => return Err(e),
        Ok(m) if !m.is_file() || m.len() > 2 * MAX_BYTES as u64 => return Err(invalid()),
        _ => {}
    }
    let mut bytes = vec![];
    fs::File::open(file)?
        .take((2 * MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 2 * MAX_BYTES {
        return Err(invalid());
    }
    pilot(&bytes, owner).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::Storage;
    use serde_json::json;

    const ACCOUNT: u64 = 76561198123456789;

    fn envelope() -> serde_json::Value {
        // app/desktop/steam-save.js stores web storage values as strings.
        json!({
            "version":1,"accountId":ACCOUNT.to_string(),"values":{
                "tetrilaunch.meta":json!({
                    "licence":10, "runs":6, "bestBay":10, "mark":4,
                    "celebratedMark":4, "sealBreakSeen":true, "skydeckCelebrated":false,
                    "salvage":80, "tierContracts":2, "tierRunDone":false,
                    "sealedMarks":[1,3,4], "claimedContracts":["378114-1-0","20261117-5-2"],
                    "loadout":{"bay":1,"reactor":2,"launcher":2,"hydraulics":1,"magazine":1,"bonds":1,"thaw":0,"demolition":0,"cushion":0,"incinerator":0},
                    "slots":5, "stowed":["hydraulics"], "systemDrillsSeen":["launcher","bonds"],
                    "seenContractBoard":true, "seenDraft":true, "seenRefit":false,
                    "acked":{"run":"5"}, "achievements":["TRIPLE_CLEAR","TRIPLE_CLEAR","UNKNOWN"],
                    "unlocks":["survey","scrap-cache"]
                }).to_string(),
                "tetrilaunch.onboarding":json!({"seenDragHint":true,"seenTutorial":true,"devMode":true}).to_string(),
                "tetrilaunch.best":"15230","tetrilaunch.best.sandbox":"123",
                "tetrilaunch.bays":"75","tetrilaunch.name":"Pilot"
            }
        })
    }

    #[test]
    fn imports_same_owner_once_and_leaves_electron_files_untouched() {
        let base = std::env::temp_dir().join(format!("bay-import-{}", std::process::id()));
        let dir = base.join("Tetrilaunch/saves").join(ACCOUNT.to_string());
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join("progress.json");
        let source = envelope().to_string();
        fs::write(&old, &source).unwrap();
        let mut store = Storage::account(base.clone(), ACCOUNT).unwrap();
        let mut c = store.enter(10, false);
        assert_eq!(c.profile.mark, 4);
        assert_eq!(c.profile.licence, 10);
        assert_eq!(c.profile.salvage, 80);
        assert_eq!(c.profile.milestones, 2);
        assert_eq!(c.profile.sealed_marks, [1, 3, 4]);
        assert_eq!(c.profile.loadout, [1, 2, 1, 1, 2, 1, 0, 0, 0, 0]);
        assert_eq!(c.profile.slots, 5);
        assert!(c.profile.stowed[2] && c.profile.drill_seen[1] && c.profile.drill_seen[5]);
        assert!(c.profile.has("survey") && c.profile.has("scrap-cache"));
        assert_eq!(c.profile.claimed_contracts.len(), 2);
        assert!(c.tier_s);
        assert!(c.awards.contains(&"FIRST_CONTRACT".into()));
        assert!(c.awards.contains(&"SECRET_TIER_S".into()));
        assert_eq!(c.awards.iter().filter(|s| *s == "TRIPLE_CLEAR").count(), 1);
        assert!(!c.awards.iter().any(|s| s == "UNKNOWN"));
        let scores = serde_json::to_value(&c.records).unwrap();
        assert_eq!(scores[0]["value"], 15230);
        assert_eq!(scores[1]["mode"], "Tier S");
        c.profile.salvage = 5;
        c.settings.music = false;
        store.flush(&mut c).unwrap();
        drop(store);
        assert_eq!(fs::read_to_string(&old).unwrap(), source);
        fs::write(&old, "unreadable").unwrap();
        let c = Storage::account(base.clone(), ACCOUNT)
            .unwrap()
            .enter(10, false);
        assert_eq!(c.profile.salvage, 5);
        assert!(!c.settings.music);
        assert_eq!(
            Storage::account(base.clone(), ACCOUNT + 1)
                .unwrap()
                .enter(10, false)
                .profile
                .mark,
            0
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn earlier_racks_keep_their_owned_tracks_and_school_does_not_graduate_early() {
        let mut doc = envelope();
        doc["values"]["tetrilaunch.meta"] = json!(json!({
            "mark":2,"runs":1,"salvage":25,"unlocks":["survey","demo","demo"],
            "loadout":{"bay":1,"launcher":1,"hydraulics":1,"magazine":1}
        })
        .to_string());
        let old = pilot(&serde_json::to_vec(&doc).unwrap(), &ACCOUNT.to_string()).unwrap();
        assert_eq!(old.profile.licence, 10);
        assert_eq!(old.profile.slots, 5);
        assert_eq!(old.profile.celebrated_mark, Some(2));
        assert_eq!(old.profile.salvage, 70);
        assert_eq!(old.profile.unlocks, ["survey"]);
        doc["values"]["tetrilaunch.meta"] = json!(json!({
            "licence":4, "tierContracts":1, "claimedContracts":[SCHOOL_CONTRACT]
        })
        .to_string());
        let pupil = pilot(&serde_json::to_vec(&doc).unwrap(), &ACCOUNT.to_string()).unwrap();
        assert_eq!(pupil.profile.licence, 4);
        assert!(!pupil.awards.iter().any(|id| id == "FIRST_CONTRACT"));
    }

    #[test]
    fn invalid_or_mismatched_progress_never_creates_a_career() {
        let base = std::env::temp_dir().join(format!("bay-invalid-import-{}", std::process::id()));
        let dir = base.join("Tetrilaunch/saves").join(ACCOUNT.to_string());
        fs::create_dir_all(&dir).unwrap();
        let old = dir.join("progress.json");
        let attempt = |bytes: &[u8]| {
            fs::write(&old, bytes).unwrap();
            assert!(Storage::account(base.clone(), ACCOUNT).is_err());
            assert_eq!(fs::read(&old).unwrap(), bytes);
            assert!(!dir.join("career.json").exists());
            assert!(!dir.join("device.json").exists());
        };
        attempt(b"{");
        attempt(&vec![b' '; MAX_BYTES * 2 + 1]);
        let mut wrong = envelope();
        wrong["accountId"] = json!((ACCOUNT + 1).to_string());
        attempt(&serde_json::to_vec(&wrong).unwrap());
        let mut bad = envelope();
        bad["version"] = json!(2);
        attempt(&serde_json::to_vec(&bad).unwrap());
        for (key, value) in [
            ("tetrilaunch.meta", r#"{"tierContracts":4}"#),
            ("tetrilaunch.meta", r#"{"salvage":-1}"#),
            ("tetrilaunch.meta", r#"{"tierRunDone":"true"}"#),
            ("tetrilaunch.meta", r#"{"licence":null}"#),
            ("tetrilaunch.meta", r#"{"loadout":{"launcher":3}}"#),
            ("tetrilaunch.meta", r#"{"sealedMarks":[8]}"#),
            ("tetrilaunch.onboarding", r#"{"devMode":"yes"}"#),
            ("tetrilaunch.settings", "{}"),
            ("tetrilaunch.best", "-4"),
        ] {
            let mut doc = envelope();
            doc["values"][key] = json!(value);
            attempt(&serde_json::to_vec(&doc).unwrap());
        }
        fs::rename(&old, dir.join("progress.json.bak")).unwrap();
        assert!(Storage::account(base.clone(), ACCOUNT).is_err());
        fs::write(&old, envelope().to_string()).unwrap();
        // A local device marker means this is a missing native Cloud save.
        fs::write(dir.join("device.json"), "{}").unwrap();
        assert!(Storage::account(base.clone(), ACCOUNT).is_err());
        assert!(!dir.join("career.json").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn imported_career_cannot_replace_a_late_cloud_download() {
        let base = std::env::temp_dir().join(format!("bay-import-race-{}", std::process::id()));
        let dir = base.join("Tetrilaunch/saves").join(ACCOUNT.to_string());
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("progress.json"), envelope().to_string()).unwrap();
        let mut store = Storage::account(base.clone(), ACCOUNT).unwrap();
        let mut c = store.enter(1, false);
        fs::write(dir.join("career.json"), "downloaded").unwrap();
        assert!(store.flush(&mut c).is_err());
        assert_eq!(
            fs::read_to_string(dir.join("career.json")).unwrap(),
            "downloaded"
        );
        drop(store);
        fs::remove_dir_all(base).unwrap();
    }
}
