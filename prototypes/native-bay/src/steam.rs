// The Steam depot is a separate binary. Never relaunch through Steam or
// initialize the SDK from a standalone build or a disposable test run.
use crate::haptics::Pulse;
use std::{
    collections::BTreeSet,
    io,
    time::{Duration, Instant},
};
use steamworks::{sys, AppId, CallbackResult, Client};

const APP: AppId = AppId(5270760);
const RETRY: Duration = Duration::from_secs(120);

pub fn restart() -> bool {
    !std::env::args().any(|a| crate::disposable_flag(&a))
        && steamworks::restart_app_if_necessary(APP)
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

pub(crate) fn catalog() -> Vec<String> {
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

// Some Steam virtual pads expose only FF_RUMBLE, which gilrs on Linux
// does not consider a full force-feedback device. Steam motor commands
// latch until explicitly cleared, unlike bounded HD pulses.
struct Rumble {
    id: u64,
    pulse: Pulse,
    start: Instant,
    last: (u16, u16),
}
impl Rumble {
    fn speeds(pulse: Pulse, elapsed: Duration) -> Option<(u16, u16)> {
        let (low, high, duration) = pulse.motors();
        match elapsed.as_millis() {
            t if t < duration as u128 => Some((low, high)),
            50..100 if pulse == Pulse::Success => Some((0, 0)),
            100..150 if pulse == Pulse::Success => Some((low / 2, high / 4 * 3)),
            _ => None,
        }
    }
    fn set(&mut self, speeds: (u16, u16)) {
        if speeds == self.last {
            return;
        }
        // SAFETY: Only used between Steam Input initialization and shutdown
        // on the event thread. The handle comes from the live SDK.
        unsafe {
            let api = sys::SteamAPI_SteamInput_v006();
            if !api.is_null() {
                sys::SteamAPI_ISteamInput_TriggerVibration(api, self.id, speeds.0, speeds.1);
            }
        }
        self.last = speeds;
    }
}

pub struct Session {
    client: Client,
    input_ready: bool,
    rumble: Option<Rumble>,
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
                input_ready: client.input().init(false),
                rumble: None,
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
    // Steam Input can expose a DualSense to the OS as a virtual Xbox pad.
    // Only override that identity when there is a single unambiguous device.
    pub fn playstation(&self) -> bool {
        use steamworks::InputType;
        if !self.input_ready {
            return false;
        }
        let input = self.client.input();
        let mut ids = [0; sys::STEAM_INPUT_MAX_COUNT as usize];
        input.get_connected_controllers_slice(&mut ids) == 1
            && matches!(
                input.get_input_type_for_handle(ids[0]),
                InputType::PS3Controller | InputType::PS4Controller | InputType::PS5Controller
            )
    }

    // These devices expose short high-definition pulses through Steam Input.
    // Leave mixed-device setups to gilrs so we only rumble the active pad.
    pub fn haptic(&mut self, pulse: Pulse, has_motors: bool) -> bool {
        use steamworks::InputType;
        use sys::ESteamControllerPad::{
            k_ESteamControllerPad_Left as Left, k_ESteamControllerPad_Right as Right,
        };
        if !self.input_ready {
            return false;
        }
        let input = self.client.input();
        let mut ids = [0; sys::STEAM_INPUT_MAX_COUNT as usize];
        self.stop_rumble();
        if input.get_connected_controllers_slice(&mut ids) != 1 {
            return false;
        }
        if !matches!(
            input.get_input_type_for_handle(ids[0]),
            InputType::SteamController
                | InputType::SteamDeckController
                | InputType::SwitchProController
        ) {
            if has_motors {
                return false;
            }
            self.rumble = Some(Rumble {
                id: ids[0],
                pulse,
                start: Instant::now(),
                last: (0, 0),
            });
            self.advance_rumble();
            return true;
        }
        // Microseconds. A short high-frequency click for ready, a heavier
        // burst on both sides for impacts and a separated pair for success.
        let (on, off, count) = match pulse {
            Pulse::Ready => (550, 3450, 3),
            Pulse::Tap => (1250, 3750, 5),
            Pulse::Impact => (3700, 4300, 7),
            Pulse::Success => (4800, 65000, 2),
        };
        // SAFETY: Session owns the live initialized Steam client. The handle
        // was just enumerated from this interface. Pulses self-terminate.
        unsafe {
            let api = sys::SteamAPI_SteamInput_v006();
            if api.is_null() {
                return false;
            }
            for side in [Right, Left] {
                sys::SteamAPI_ISteamInput_Legacy_TriggerRepeatedHapticPulse(
                    api, ids[0], side, on, off, count, 0,
                );
                if pulse == Pulse::Ready {
                    break;
                }
            }
        }
        true
    }
    pub fn stop_rumble(&mut self) {
        if let Some(mut rumble) = self.rumble.take() {
            rumble.set((0, 0));
        }
    }
    fn advance_rumble(&mut self) {
        if let Some(rumble) = &mut self.rumble {
            if let Some(speeds) = Rumble::speeds(rumble.pulse, rumble.start.elapsed()) {
                rumble.set(speeds);
            } else {
                self.stop_rumble();
            }
        }
    }
    pub fn current(&self) -> bool {
        self.client.user().steam_id().raw() == self.owner
    }
    pub fn saved<'a>(&mut self, earned: impl IntoIterator<Item = &'a String>) {
        self.awards.queue(&self.allow, earned);
        self.awards.sync(&self.client);
    }
    pub fn update(&mut self, place: &str) {
        self.advance_rumble();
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

impl Drop for Session {
    fn drop(&mut self) {
        self.stop_rumble();
        if self.input_ready {
            self.client.input().shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steam_motor_commands_have_a_stop_and_a_separate_success_beat() {
        let sample = |pulse, t| Rumble::speeds(pulse, Duration::from_millis(t));
        assert_eq!(sample(Pulse::Ready, 0), Some((0, 14000)));
        assert_eq!(sample(Pulse::Ready, 50), None);
        assert_eq!(sample(Pulse::Success, 65), Some((0, 0)));
        assert_eq!(sample(Pulse::Success, 100), Some((9000, 24000)));
        for p in [Pulse::Tap, Pulse::Success, Pulse::Ready, Pulse::Impact] {
            assert_eq!(sample(p, 150), None);
        }
    }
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
