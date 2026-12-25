// The front door and the tier hub share the original 16:9 split. Bounds
// live with their actions so mouse, stick and keyboard see the same layout.
use super::{Career, Choice, Menu};
use crate::{missions, progression};

#[derive(Default, Clone, Debug)]
pub enum Layout {
    #[default]
    List,
    Front,
    Offer,
    Tower(Hub),
}

#[derive(Clone, Debug)]
pub struct Hub {
    pub floor: u8,
    pub denied: Option<(u8, std::time::Instant)>,
    pub top: u8,
    pub licence: u8,
    pub seals: [bool; 10],
    pub run_done: bool,
    pub contracts: u8,
    pub cleared: bool,
    pub sky: bool,
    pub sandbox: bool,
    pub salvage: i32,
}

impl Menu {
    fn panel(&mut self, choice: Choice, bounds: [f32; 4]) {
        self.items.push(Choice {
            bounds: Some(bounds),
            ..choice
        });
    }

    pub fn neighbour(&self, focus: usize, dx: f32, dy: f32) -> usize {
        let Some([x, y, w, h]) = self.items.get(focus).and_then(|c| c.bounds) else {
            return focus;
        };
        if let Layout::Tower(h) = &self.layout {
            let selected = self
                .items
                .iter()
                .position(|c| c.action == format!("floor:{}", h.floor))
                .unwrap_or(0);
            if dx < 0. && (focus == 0 || self.items[focus].action == "mission:ticket:0") {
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
            [1004., 255., 358., 88.],
        );
        m.panel(
            Choice::new("HOW TO PLAY", "mission:guide"),
            [1004., 350., 358., 54.],
        );
        m.panel(
            Choice::new("SETTINGS", "controls"),
            [1004., 484., 358., 54.],
        );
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
            [640., 414., 470., 62.],
        );
        m.panel(
            Choice::new("SKIP AND PLAY", "skip"),
            [640., 494., 470., 54.],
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
            self.tier.clamp(1, self.profile.tier())
        };
        self.hub(floor);
    }
    pub fn hub(&mut self, floor: u8) {
        if floor > 11 && !(floor == 12 && self.tier_s) {
            return;
        }
        missions::leave(self);
        self.day = super::today();
        let p = &self.profile;
        let top = p.tier();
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
        if (1..=10).contains(&floor) {
            self.tier = floor;
        }
        let mut m = Menu::new("Tier hub").back("front");
        m.layout = Layout::Tower(Hub {
            floor,
            denied: None,
            top,
            licence: p.licence,
            seals: std::array::from_fn(|i| p.sealed_marks.contains(&(i as u8 + 1))),
            run_done: p.tier_run_done,
            contracts: p.tier_contracts,
            cleared: p.mark == 10,
            sky: p.skydeck_open(),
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
            n => {
                let seconds = progression::base_level(n, 1).time_limit_sec;
                let sub = format!(
                    "10 bays   {}:{:02}   Best bay {}",
                    seconds / 60,
                    seconds % 60,
                    p.best_bay
                );
                ("New Run", "START NEW RUN", "run:deep", sub)
            }
        };
        m.subtitle = title.into();
        m.panel(
            Choice::new(label, action).detail(detail),
            [895., 211., 214., 54.],
        );
        let ready = p.ready();
        m.info = if ready {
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
        if ready {
            m.panel(
                Choice::new("Claim tier", "run:claim"),
                [630., 126., 420., 62.],
            );
        }
        m.panel(Choice::new("Records", "records"), [900., 126., 54., 54.]);
        m.panel(Choice::new("Back", "front"), [977., 126., 54., 54.]);
        m.panel(
            Choice::new("BUY UPGRADES", "run:workshop")
                .disabled(!licensed && (p.licence < 4 || p.claimed_contracts.is_empty())),
            [890., 590., 224., 51.],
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
                [330., 602. - 44. * t as f32, 140., 43.],
            );
        }
        if self.tier_s {
            m.panel(Choice::new("S", "floor:12"), [330., 72., 68., 38.]);
        }
        if floor != 12 {
            missions::hub_cards(self, &mut m, floor);
        }
        self.show(m);
        self.focus = if ready { 1 } else { 0 };
    }
}
