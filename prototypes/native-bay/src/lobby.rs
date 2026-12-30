// The front door and the tier hub share the original 16:9 split. Bounds
// live with their actions so mouse, stick and keyboard see the same layout.
use super::{Career, Choice, Menu};
use crate::{missions, progression};
use std::time::{Duration, Instant};

#[derive(Default, Clone, Debug)]
pub enum Layout {
    #[default]
    List,
    Front,
    Offer,
    FullGame {
        owned: bool,
    },
    Tower(Hub),
    Puzzles(std::sync::Arc<[super::Bay]>),
    Workshop(Box<crate::progression::Workshop>),
    Refit {
        cards: Vec<progression::RefitCard>,
        left: i32,
        cost: i32,
    },
}

#[derive(Clone, Debug)]
pub struct Hub {
    pub floor: u8,
    pub denied: Option<(u8, Instant)>,
    ride: Option<Ride>,
    pub top: u8,
    pub licence: u8,
    pub seals: [bool; 10],
    pub run_done: bool,
    pub milestones: u8,
    pub cleared: bool,
    pub sky: bool,
    pub sandbox: bool,
    pub salvage: i32,
}

// screens.ts towerCelebrationMs and main.ts UNLOCK_MUSIC_TAIL_MS. Keep a
// single monotonic start across redraws and floor selections, independent
// of the simulation clock, FPS, audio device and effects setting.
const HOLD: u64 = 450;
const ARRIVAL: u64 = 1500;
const FANFARE_TAIL: u64 = 6000;

#[derive(Clone, Copy, Debug)]
struct Ride {
    start: Instant,
    to: u8,
    dismissed: bool,
}

impl Ride {
    fn rise_ms(self) -> u64 {
        900 + 190 * u64::from(self.to - 1)
    }

    fn duration(self) -> Duration {
        Duration::from_millis(HOLD + self.rise_ms() + ARRIVAL)
    }

    fn active(self) -> bool {
        !self.dismissed && self.start.elapsed() < self.duration()
    }

    fn audible(self) -> bool {
        self.start.elapsed() < self.duration() + Duration::from_millis(FANFARE_TAIL)
    }
}

impl Hub {
    /// Milliseconds since the climb began (negative during the hold),
    /// followed by the duration of the moving part of the trip.
    pub(crate) fn unlock_phase(&self) -> Option<(f32, f32)> {
        let r = self.ride.filter(|r| r.active())?;
        Some((
            r.start.elapsed().as_secs_f32() * 1000. - HOLD as f32,
            r.rise_ms() as f32,
        ))
    }

    pub(crate) fn unlock_car(&self, fx: bool) -> Option<f32> {
        let r = self.ride.filter(|r| r.to == self.floor)?;
        let end = f32::from(r.to);
        // A skipped ride parks immediately. Normal navigation to any other
        // floor still uses the lobby's ordinary travel animation.
        let Some((ms, rise)) = self.unlock_phase().filter(|_| fx) else {
            return Some(end);
        };
        Some(1. + (end - 1.) * rise_progress(ms / rise))
    }
}

// CSS cubic-bezier(0.45, 0, 0.15, 1) from tower-rise. Its parameter is
// not elapsed time. Invert the monotone x curve before evaluating y.
fn rise_progress(t: f32) -> f32 {
    if t <= 0. || t >= 1. {
        return t.clamp(0., 1.);
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..16 {
        let u = (lo + hi) * 0.5;
        let v = 1. - u;
        let x = 3. * u * v * (0.45 * v + 0.15 * u) + u * u * u;
        if x < t {
            lo = u
        } else {
            hi = u
        }
    }
    let u = (lo + hi) * 0.5;
    u * u * (3. - 2. * u)
}

impl Menu {
    pub(crate) fn unlock_fanfare(&self) -> bool {
        matches!(&self.layout, Layout::Tower(h) if h.ride.is_some_and(Ride::audible))
    }

    pub(crate) fn panel(&mut self, choice: Choice, bounds: [f32; 4]) {
        self.items.push(Choice {
            bounds: Some(bounds),
            ..choice
        });
    }

    pub fn neighbour(&self, focus: usize, dx: f32, dy: f32) -> usize {
        let Some([x, y, w, h]) = self.items.get(focus).and_then(|c| c.bounds) else {
            return focus;
        };
        if let Layout::Workshop(shop) = &self.layout {
            return shop.neighbour(self, focus, dx, dy);
        }
        if let Layout::Tower(h) = &self.layout {
            let selected = self
                .items
                .iter()
                .position(|c| c.action == format!("floor:{}", h.floor))
                .unwrap_or(0);
            if dx < 0. && (focus == 0 || self.items[focus].action == "mission:contracts") {
                return selected;
            }
            if self.items[focus].action.starts_with("floor:") {
                if dx > 0. {
                    return 0;
                }
                if dx < 0. {
                    return focus;
                }
                return self
                    .items
                    .iter()
                    .position(|c| {
                        c.bounds.is_some_and(|[u, v, _, _]| {
                            u == x && (v - y) * dy > 0. && (v - y).abs() <= 46.
                        })
                    })
                    .unwrap_or(focus);
            }
        }
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let [u, v, a, b] = c.bounds?;
                let forward = (u - x) * dx + (v - y) * dy;
                if forward <= 0. || c.disabled {
                    return None;
                }
                let transverse = ((u - x) * dy + (v - y) * dx).abs();
                let gap = (transverse - ((w + a) * dy.abs() + (h + b) * dx.abs()) * 0.5).max(0.);
                let distance = forward - ((w + a) * dx.abs() + (h + b) * dy.abs()) * 0.5;
                Some((i, distance + transverse * 0.45 + gap * 3.))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(focus, |(i, _)| i)
    }
}

impl Career {
    fn fresh(&self) -> bool {
        self.profile.licence == 0
            && !self.profile.rig_started()
            && self.profile.claimed_contracts.is_empty()
    }
    pub fn front(&mut self) {
        self.front_layout(crate::MOBILE);
    }

    pub(crate) fn front_layout(&mut self, mobile: bool) {
        if self.practice {
            return self.home();
        }
        missions::leave(self);
        let mut m = Menu::new("Tetrilaunch").back("exit");
        m.layout = Layout::Front;
        m.panel(
            Choice::new("PLAY", "play").detail(if self.fresh() {
                "Start with the tutorial"
            } else {
                "Fly the Tiers"
            }),
            if mobile {
                [1020., 180., 380., 124.]
            } else {
                [1004., 255., 358., 88.]
            },
        );
        m.panel(
            Choice::new("HOW TO PLAY", "mission:guide"),
            if mobile {
                [1020., 312., 380., 100.]
            } else {
                [1004., 350., 358., 54.]
            },
        );
        m.panel(
            Choice::new("SETTINGS", "controls"),
            if mobile {
                [1020., 552., 380., 100.]
            } else {
                [1004., 484., 358., 54.]
            },
        );
        if !self.store.full {
            m.panel(
                Choice::new("TRIAL   /   UNLOCK", "store:front"),
                if mobile {
                    [1020., 432., 380., 100.]
                } else {
                    [1004., 430., 358., 70.]
                },
            );
        }
        self.show(m);
    }
    pub(super) fn play(&mut self) {
        if !self.fresh() {
            return self.home();
        }
        let mut m = Menu::new("First flight").back("front");
        m.layout = Layout::Offer;
        m.panel(
            Choice::new("START FLIGHT SCHOOL", "mission:flight:0"),
            if crate::MOBILE {
                [640., 422., 514., 94.]
            } else {
                [640., 414., 470., 62.]
            },
        );
        m.panel(
            Choice::new("SKIP AND PLAY", "skip"),
            if crate::MOBILE {
                [640., 532., 514., 94.]
            } else {
                [640., 494., 470., 54.]
            },
        );
        self.show(m);
    }
    pub fn home(&mut self) {
        if self.practice {
            missions::leave(self);
            return self.setup();
        }
        let floor = if self.profile.licence < 10 {
            0
        } else {
            self.tier.clamp(1, self.open_tier())
        };
        self.hub(floor);
    }
    // A confirm during the ride only parks the car. It cannot start the
    // focused run as a side effect. After expiry no input is intercepted.
    pub(crate) fn dismiss_unlock(&mut self) -> bool {
        let Some(Layout::Tower(h)) = self.menu.as_mut().map(|m| &mut m.layout) else {
            return false;
        };
        let Some(ride) = h.ride.as_mut().filter(|r| r.active()) else {
            return false;
        };
        ride.dismissed = true;
        true
    }

    fn hub_ride(&mut self, floor: u8) -> (u8, Option<Ride>) {
        let p = &mut self.profile;
        if !self.practice
            && p.licence >= 10
            && floor != 12
            && (self.store.full || p.tier() <= crate::store::TRIAL)
        {
            let advanced = p.celebrated_mark.is_some_and(|m| m < p.mark);
            let roof = p.skydeck_open() && !p.skydeck_celebrated;
            if advanced || roof {
                // Mark both seen before the first frame. Completing tier 10
                // celebrates the ladder even with seals still outstanding.
                p.celebrated_mark = Some(p.mark);
                p.skydeck_celebrated |= roof;
                let to = if roof { 11 } else { p.tier() };
                self.save();
                return (
                    to,
                    Some(Ride {
                        start: Instant::now(),
                        to,
                        dismissed: false,
                    }),
                );
            }
        }
        // Picking a flyable floor ends the visual ride but does not restart
        // or stop the fanfare. A refused trip never reaches this branch.
        let old = match self.menu.as_ref().map(|m| &m.layout) {
            Some(Layout::Tower(h)) => h.ride.filter(|r| r.audible()).map(|r| Ride {
                dismissed: true,
                ..r
            }),
            _ => None,
        };
        (floor, old)
    }

    pub fn hub(&mut self, floor: u8) {
        if floor > 11 && !(floor == 12 && self.tier_s) {
            return;
        }
        if (4..=11).contains(&floor) && !self.store.full {
            self.offer_game("home");
            return;
        }
        missions::leave(self);
        self.day = super::today();
        let p = &self.profile;
        let top = self.open_tier();
        let licensed = p.licence >= 10;
        let open = match floor {
            0 => true,
            11 => p.skydeck_open(),
            12 => self.tier_s,
            _ => licensed && floor <= top,
        };
        if !open {
            if let Some(Layout::Tower(h)) = self.menu.as_mut().map(|m| &mut m.layout) {
                h.denied = Some((floor, std::time::Instant::now()));
            }
            return;
        }
        let (floor, ride) = self.hub_ride(floor);
        let p = &self.profile;
        if (1..=10).contains(&floor) {
            self.tier = floor;
        }
        let mut m = Menu::new("Tier hub").back("front");
        m.layout = Layout::Tower(Hub {
            floor,
            denied: None,
            ride,
            top,
            licence: p.licence,
            seals: std::array::from_fn(|i| p.sealed_marks.contains(&(i as u8 + 1))),
            run_done: p.tier_run_done,
            milestones: p.milestones,
            cleared: p.mark == 10,
            sky: p.skydeck_open() && self.store.full,
            sandbox: self.tier_s,
            salvage: p.salvage,
        });
        let (title, label, action, detail) = match floor {
            0 => (
                "Flight School",
                "START LESSON",
                "mission:school",
                format!("{} / 10 flights", p.licence),
            ),
            11 => (
                "Skydeck",
                "FLY SKYDECK",
                "mission:skydeck",
                "Daily inspection".into(),
            ),
            12 => ("Tier S", "SET UP", "mission:sandbox", "Sandbox".into()),
            n if self.saved_bay(n).is_some() => (
                "Saved run",
                "RESUME RUN",
                "run:deep",
                format!("Bay {} / 10", self.saved_bay(n).unwrap()),
            ),
            _ => (
                "Deep Run",
                "START RUN",
                "run:deep",
                if self.song_run {
                    "10 bays    27 min"
                } else {
                    "10 bays"
                }
                .into(),
            ),
        };
        m.subtitle = title.into();
        m.panel(
            Choice::new(label, action).detail(detail),
            [895., 211., 214., if crate::MOBILE { 76. } else { 54. }],
        );
        let ready = p.ready();
        m.info = if !self.store.full && (p.mark >= 3 || ready && top == 3) {
            "UNLOCK FULL GAME".into()
        } else if ready {
            if top == 10 {
                "CLAIM TIER 10".into()
            } else {
                format!("CLAIM TIER {}", top + 1)
            }
        } else if p.mark == 10 {
            if p.skydeck_open() {
                "ALL TIERS CLEARED".into()
            } else {
                "EARN ALL TEN SEALS".into()
            }
        } else if top == 10 {
            "CLEAR TIER 10".into()
        } else {
            format!("UNLOCK TIER {}", top + 1)
        };
        let offer = !self.store.full && p.mark >= 3;
        if ready || offer {
            m.panel(
                Choice::new("Claim tier", if offer { "store:lift" } else { "run:claim" }),
                [630., 126., 420., 62.],
            );
        }
        m.panel(
            Choice::new("Records", "records"),
            [
                900.,
                126.,
                if crate::MOBILE { 66. } else { 54. },
                if crate::MOBILE { 64. } else { 54. },
            ],
        );
        m.panel(
            Choice::new("Back", "front"),
            [
                977.,
                126.,
                if crate::MOBILE { 66. } else { 54. },
                if crate::MOBILE { 64. } else { 54. },
            ],
        );
        m.panel(
            Choice::new("BUY UPGRADES", "run:workshop").disabled(!licensed && p.licence < 4),
            [890., 590., 224., if crate::MOBILE { 70. } else { 51. }],
        );
        // Locked plates still take focus and explain a denied trip.
        for t in 0..=11 {
            m.panel(
                Choice::new(
                    if t == 0 {
                        "LS".into()
                    } else if t == 11 {
                        "SKY".into()
                    } else {
                        t.to_string()
                    },
                    format!("floor:{t}"),
                )
                .selected(floor == t),
                [
                    330.,
                    602. - 44. * t as f32,
                    140.,
                    if crate::MOBILE { 36. } else { 43. },
                ],
            );
        }
        if self.tier_s {
            m.panel(Choice::new("S", "floor:12"), [330., 72., 68., 38.]);
        }
        if (1..=10).contains(&floor) {
            let count = missions::puzzle_count(p, floor);
            m.panel(
                Choice::new(format!("PUZZLES   {count} / 3"), "mission:contracts"),
                [890., 501., 224., if crate::MOBILE { 72. } else { 54. }],
            );
        }
        self.show(m);
        self.focus = if ready { 1 } else { 0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_clock_reaches_every_floor_and_times_out_without_input() {
        let mut last = 0.;
        for tick in 0..=1000 {
            let progress = rise_progress(tick as f32 / 1000.);
            assert!(progress >= last);
            last = progress;
        }
        assert_eq!(last, 1.);
        for to in 2..=11 {
            let mut r = Ride {
                to,
                start: Instant::now(),
                dismissed: false,
            };
            let total = Duration::from_millis(3040 + 190 * u64::from(to - 2));
            assert_eq!(r.duration(), total);
            assert!(r.active() && r.audible());
            r.start = Instant::now() - total;
            assert!(!r.active() && r.audible());
            r.start -= Duration::from_millis(6000);
            assert!(!r.active() && !r.audible());
        }
    }
}
