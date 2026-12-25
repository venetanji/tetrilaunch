// The Steam depot is a separate binary. Never relaunch through Steam or
// initialize the SDK from a standalone build or a disposable test run.
use std::{
    collections::BTreeSet,
    io,
    time::{Duration, Instant},
};
use steamworks::{AppId, CallbackResult, Client};

const APP: AppId = AppId(5270760);
const RETRY: Duration = Duration::from_secs(120);

pub fn restart() -> bool {
    !std::env::args().any(|a| {
        matches!(
            a.as_str(),
            "--practice" | "--no-save" | "--bench" | "--reference-refit"
        )
    }) && steamworks::restart_app_if_necessary(APP)
}

#[derive(Default)]
struct Awards {
    known: BTreeSet<String>,
    pending: BTreeSet<String>,
    // Steam can report a local unlock even after its StoreStats failed.
    // Remember those writes until the matching store callback succeeds.
    staged: BTreeSet<String>,
    sent: Option<Instant>,
    retry: Option<Instant>,
}

fn catalog() -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct Entry {
        #[serde(rename = "apiName")]
        id: String,
    }
    serde_json::from_str::<Vec<Entry>>(include_str!(
        "../../../store/steam/achievements/catalog.json"
    ))
    .unwrap()
    .into_iter()
    .map(|e| e.id)
    .collect()
}

impl Awards {
    fn queue<'a>(&mut self, allowed: &[String], earned: impl IntoIterator<Item = &'a String>) {
        for id in earned {
            if allowed.contains(id) && !self.known.contains(id) && !self.staged.contains(id) {
                self.pending.insert(id.clone());
            }
        }
    }
    fn stored(&mut self, ok: bool, now: Instant) {
        if self.sent.take().is_none() {
            return;
        }
        if ok {
            self.known.append(&mut self.staged);
        } else {
            self.retry = Some(now + RETRY);
        }
    }
    fn due(&self, now: Instant) -> bool {
        (!self.pending.is_empty() || !self.staged.is_empty())
            && self
                .sent
                .is_none_or(|sent| now.duration_since(sent) >= RETRY)
            && self.retry.is_none_or(|retry| now >= retry)
    }
    fn sync(&mut self, client: &Client) {
        let now = Instant::now();
        if !self.due(now) {
            return;
        }
        let stats = client.user_stats();
        self.pending.retain(|id| {
            let achievement = stats.achievement(id);
            match achievement.get() {
                Ok(true) => {
                    self.known.insert(id.clone());
                }
                Ok(false) if achievement.set().is_ok() => {
                    self.staged.insert(id.clone());
                }
                _ => return true,
            }
            false
        });
        self.retry = (!self.pending.is_empty()).then_some(now + Duration::from_secs(30));
        if !self.staged.is_empty() {
            self.sent = Some(now);
            if stats.store_stats().is_err() {
                self.stored(false, now);
            }
        }
    }
}

pub struct Session {
    client: Client,
    owner: u64,
    allow: Vec<String>,
    awards: Awards,
    pub overlay: bool,
    location: String,
}
impl Session {
    pub fn open() -> io::Result<(Self, crate::save::Storage)> {
        let client = Client::init()
            .map_err(|e| io::Error::other(format!("Steam initialization failed: {e:?}")))?;
        if client.utils().app_id() != APP {
            return Err(io::Error::other("Unexpected Steam App ID"));
        }
        let owner = client.user().steam_id().raw();
        let storage = crate::save::Storage::steam(owner)?;
        client.user_stats().request_user_stats(owner);
        Ok((
            Self {
                client,
                owner,
                allow: catalog(),
                awards: Awards::default(),
                overlay: false,
                location: String::new(),
            },
            storage,
        ))
    }
    pub fn current(&self) -> bool {
        self.client.user().steam_id().raw() == self.owner
    }
    pub fn saved<'a>(&mut self, earned: impl IntoIterator<Item = &'a String>) {
        self.awards.queue(&self.allow, earned);
        self.awards.sync(&self.client);
    }
    pub fn update(&mut self, place: &str) {
        self.client.process_callbacks(|event| match event {
            CallbackResult::GameOverlayActivated(e) => self.overlay = e.active,
            CallbackResult::UserStatsStored(e) if e.game_id.app_id() == APP => {
                self.awards.stored(e.result.is_ok(), Instant::now())
            }
            _ => (),
        });
        if !self.current() {
            return;
        }
        if self.location != place {
            self.client
                .friends()
                .set_rich_presence("status", Some(place));
            self.location = place.to_owned();
        }
        self.awards.sync(&self.client);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_only_and_failed_store_survives_the_local_unlock() {
        let ids = catalog();
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 21);
        let mut awards = Awards::default();
        let earned = [
            "TRIPLE_CLEAR".to_string(),
            "fake".to_string(),
            "TRIPLE_CLEAR".to_string(),
        ];
        awards.queue(&ids, &earned);
        assert_eq!(awards.pending.len(), 1);
        let now = Instant::now();
        assert!(awards.due(now));
        awards.staged.append(&mut awards.pending);
        awards.sent = Some(now);
        assert!(!awards.due(now));
        awards.stored(false, now);
        awards.queue(&ids, &earned);
        assert!(awards.pending.is_empty());
        assert!(!awards.due(now));
        assert!(awards.due(now + RETRY));
        awards.sent = Some(now + RETRY);
        awards.stored(true, now + RETRY);
        awards.queue(&ids, &earned);
        assert!(!awards.due(now + RETRY + RETRY));
        assert!(awards.known.contains("TRIPLE_CLEAR"));
    }
}
