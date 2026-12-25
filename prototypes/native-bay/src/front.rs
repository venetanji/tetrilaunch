// Native versions of menuScreen, tutorialOfferModal and tierHubScreen.
// The attract bay owns its own physics world and never accesses a pilot.
use super::*;
use crate::campaign::{Bay, Hub, Layout, Menu};
use crate::sim::Sim;

struct Demo {
    sim: Sim,
    time: f32,
    carry: f32,
    target: [f32; 2],
    shot: usize,
}

impl Demo {
    fn new() -> Self {
        let mut level = crate::progression::base_level(1, 1);
        level.time_limit_sec = 0;
        level.launch_cost = 0;
        level.target_score = 1_000_000_000;
        let sim = Sim::for_bay(&Bay {
            level,
            seed: 140,
            ..Default::default()
        });
        let mut demo = Self {
            sim,
            time: 0.,
            carry: 0.,
            target: [1100., 690.],
            shot: 0,
        };
        // Same three seconds of warm-up as the original attract scene.
        for _ in 0..360 {
            demo.tick();
        }
        demo
    }
    fn tick(&mut self) {
        if self.sim.ready() {
            let lanes = [1210., 1050., 1130., 997., 1190., 1080., 1240., 1020.];
            self.target = [lanes[self.shot % lanes.len()], 692.];
            self.sim.aim_cursor(self.target[0], self.target[1], 0.46);
            self.sim.fire();
            self.shot += 1;
        }
        self.sim.step();
        self.time += 1. / 120.;
    }
    fn draw(&mut self, b: &mut Batch, v: &View, dt: f32) {
        if self.sim.finished() || self.time > 55. || self.sim.scrap_count() > 112 {
            *self = Self::new();
        }
        self.carry += dt * 120.;
        while self.carry >= 1. {
            self.tick();
            self.carry -= 1.;
        }
        let s = self.sim.desktop_scene(self.carry, Some(self.target), 0.46);
        b.casing(450., 360., 720., 410.);
        let start = b.0.len();
        b.0.push(b.0[0]);
        b.yard_skyline();
        b.rails(&s, v.fx, v.beat);
        b.compactor(&s, true, v.beat);
        b.guide(&s, self.time, true);
        b.cannon(&s);
        for block in &s.blocks {
            if block.x >= 22. && block.x <= 1258. && block.y >= 22. {
                b.cargo(block);
            }
        }
        // Reuse the actual renderer at 55% scale. Clip any off-screen
        // lob dots so they cannot spill into the menu.
        for shape in &mut b.0[start..] {
            let [x, y, w, h] = shape.rect;
            if !(0.0..=1280.).contains(&x) || !(0.0..=720.).contains(&y) {
                shape.color[3] = 0;
            }
            shape.rect = [98. + x * 0.55, 162. + y * 0.55, w * 0.55, h * 0.55];
            if shape.style[0] == 2. {
                shape.style[3] *= 0.55;
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Lobby {
    demo: Option<Box<Demo>>,
    car: f32,
}

impl Lobby {
    pub(super) fn draw(
        &mut self,
        b: &mut Batch,
        m: &Menu,
        focus: usize,
        v: &View,
        dt: f32,
    ) -> bool {
        if !matches!(m.layout, Layout::Front) || !v.fx {
            self.demo = None;
        }
        if matches!(m.layout, Layout::List) {
            return false;
        }
        b.shape([640., 360., 1280., 720.], 0x070817, 0.).color[3] = 192;
        match &m.layout {
            Layout::Front => {
                if v.fx {
                    self.demo
                        .get_or_insert_with(|| Box::new(Demo::new()))
                        .draw(b, v, dt);
                }
                b.front(m, focus, v.fx);
            }
            Layout::Offer => {
                b.casing(640., 360., 666., if crate::MOBILE { 514. } else { 426. });
                b.fit(403., 192., 430., 16., COOL, "FIRST FLIGHT");
                b.fit(403., 238., 485., 30., GOLD, "LEARN THE ROPES?");
                b.paragraph(403.,296.,484.,77.,WHITE,"Learn to aim, clear rows and time the press in Flight School. You can always return from How to Play.");
                for (i, c) in m.items.iter().enumerate() {
                    b.lobby_button(c.bounds.unwrap(), &c.label, i == focus, i == 0, false);
                }
            }
            Layout::Tower(h) => {
                let goal = h.floor.min(11) as f32;
                let step = dt * 14.;
                self.car = if let Some(car) = h.unlock_car(v.fx) {
                    car
                } else if v.fx {
                    self.car + (goal - self.car).clamp(-step, step)
                } else {
                    goal
                };
                b.tower(m, h, focus, self.car, v);
                b.unlock_ride(h, v.fx);
            }
            Layout::Workshop(shop) => b.workshop(m, shop, focus, v),
            Layout::Refit { cards, left, cost } => b.refit_yard(m, focus, cards, *left, *cost),
            Layout::List => unreachable!(),
        }
        true
    }
}

impl Batch {
    pub(super) fn caption(&mut self, x: f32, y: f32, width: f32, size: f32, c: u32, s: &str) {
        let w = (size * 0.70).min(width / s.len().max(1) as f32);
        self.condensed(x - w * s.len() as f32 / 2., y - size / 2., w, size, c, s);
    }
    pub(super) fn lobby_button(
        &mut self,
        [x, y, w, h]: [f32; 4],
        label: &str,
        on: bool,
        primary: bool,
        disabled: bool,
    ) {
        let filled = primary && !disabled;
        let ink = if disabled {
            DIM
        } else if filled {
            NAVY
        } else if on {
            GOLD
        } else {
            WHITE
        };
        let rim = if on {
            GOLD
        } else if filled {
            COOL
        } else {
            EDGE
        };
        self.rect(x, y + 4., w, h, NAVY);
        self.rect(x, y, w, h, rim);
        self.rect(
            x,
            y,
            w - 6.,
            h - 6.,
            if filled {
                COOL
            } else if on {
                0x3c3041
            } else {
                PANEL
            },
        );
        if filled {
            self.rect(x, y - h / 2. + 4., w - 8., 2., WHITE);
        }
        if on {
            for side in [-1., 1.] {
                self.rect(x + side * (w / 2. + 3.), y, 4., h * 0.5, GOLD);
            }
        }
        self.caption(x, y, w - 18., if w > 265. { 19. } else { 16. }, ink, label);
    }
    fn front(&mut self, m: &Menu, focus: usize, live: bool) {
        if live {
            self.casing(280., 454., 334., 174.);
            for (name, y, ink) in [("TETRI", 393., COOL), ("LAUNCH", 456., GOLD)] {
                self.condensed(141., y + 5., 47., 54., NAVY, name);
                self.condensed(141., y, 47., 54., ink, name);
            }
        } else {
            self.fit(95., 270., 682., 62., COOL, "TETRILAUNCH");
            self.paragraph(97.,358.,654.,124.,WHITE,"Load the cannon, arc your cargo across the bay and feed full rows into the compactor. Clear ten bays and choose a new hazard at each stop.");
        }
        for (i, c) in m.items.iter().enumerate() {
            let rect = c.bounds.unwrap();
            let [x, y, _, _] = rect;
            self.lobby_button(
                rect,
                if i == 0 { "" } else { &c.label },
                focus == i,
                i == 0,
                false,
            );
            if i == 0 {
                self.glyph([891., y, 24., 24.], NAVY, [1, 7, 31, 127, 127, 31, 7, 1]);
                self.fit(930., 227., 222., 26., NAVY, &c.label);
                self.fit(931., 266., 230., 14., NAVY, &c.detail);
            } else {
                let icon = if i == 1 {
                    [0, 127, 73, 73, 73, 73, 127, 0]
                } else {
                    [24, 90, 126, 231, 231, 126, 90, 24]
                };
                self.glyph(
                    [x - 125., y, 22., 22.],
                    if focus == i { GOLD } else { COOL },
                    icon,
                );
            }
        }
        let badge = if crate::MOBILE { 430. } else { 417. };
        self.rect(1004., badge, 358., 53., 0x825330);
        self.rect(1004., badge, 354., 49., 0x30202a);
        self.caption(1004., badge, 302., 18., GOLD, "* FULL GAME");
    }

    fn tower(&mut self, m: &Menu, h: &Hub, focus: usize, car: f32, v: &View) {
        self.casing(330., 360., 158., 546.);
        self.rect(330., 360., 141., 528., NAVY);
        self.rect(276., 360., 4., 526., STEEL);
        self.rect(276., 83., 6., 24., IRON);
        self.circle(276., 74., 10., 0., NAVY);
        self.circle(276., 74., 6., 0., HOT);
        self.light(
            [276., 74., 55., 55.],
            HOT,
            if v.fx {
                0.5 + 0.23 * (v.time * 4.).cos()
            } else {
                0.5
            },
        );
        let car_y = 602. - 44. * car;
        let refused = h
            .denied
            .map(|(floor, t)| (floor, t.elapsed().as_secs_f32()))
            .filter(|(_, age)| *age < 1.25);
        for (i, ch) in m.items.iter().enumerate() {
            let Some(n) = ch
                .action
                .strip_prefix("floor:")
                .and_then(|s| s.parse::<u8>().ok())
            else {
                continue;
            };
            let [x, y, w, height] = ch.bounds.unwrap();
            let on = focus == i;
            if n == 12 {
                self.lobby_button([x, y, w, height], &ch.label, on, h.floor == 12, false);
                continue;
            }
            let open = match n {
                0 => true,
                11 => h.sky,
                _ => h.licence == 10 && n <= h.top,
            };
            let denied = refused.filter(|&(floor, _)| floor == n);
            let shift = denied.filter(|_| v.fx).map_or(0., |(_, age)| {
                5. * (age * 64.).sin() * (1. - age * 2.).max(0.)
            });
            let x = x + shift;
            let ink = if denied.is_some() {
                HOT
            } else if !open {
                INACTIVE
            } else if n == 0 || n == 11 {
                GOLD
            } else {
                COOL
            };
            self.rect(
                x,
                y,
                w,
                height,
                if on {
                    GOLD
                } else if ch.selected {
                    ink
                } else {
                    STEEL
                },
            );
            self.rect(
                x,
                y,
                w - 4.,
                height - 4.,
                if ch.selected { 0x193239 } else { PANEL },
            );
            self.rect(276., y, 8., height, NAVY);
            self.caption(
                309. + shift,
                y,
                43.,
                17.,
                if denied.is_some() {
                    HOT
                } else if on {
                    GOLD
                } else if ch.selected {
                    ink
                } else if open {
                    WHITE
                } else {
                    INACTIVE
                },
                &ch.label,
            );
            if n == 0 {
                for k in 0..10 {
                    self.rect(
                        352. + 8. * (k % 5) as f32,
                        y - 5. + 10. * (k / 5) as f32,
                        6.,
                        6.,
                        if k < h.licence { GOLD } else { STEEL },
                    );
                }
            } else if n <= 10 {
                let stamped = n < h.top || h.cleared;
                self.circle(
                    344.,
                    y,
                    5.,
                    0.,
                    if h.seals[n as usize - 1] {
                        GOLD
                    } else if refused.is_some_and(|(n, _)| n == 11) {
                        HOT
                    } else if stamped || n == h.top && h.run_done {
                        COOL
                    } else {
                        STEEL
                    },
                );
                for k in 0..3 {
                    self.rect(
                        361. + 11. * k as f32,
                        y,
                        7.,
                        7.,
                        if stamped || n == h.top && k < h.contracts {
                            GOLD
                        } else {
                            STEEL
                        },
                    );
                }
            } else {
                self.fit(
                    350.,
                    y - 6.,
                    44.,
                    12.,
                    ink,
                    &format!("{}/10", h.seals.iter().filter(|x| **x).count()),
                );
            }
        }
        let car_ink = if h.sandbox && h.floor == 12 {
            STEEL
        } else {
            COOL
        };
        self.light([276., car_y, 56., 68.], car_ink, 0.42);
        self.rect(276., car_y, 21., 37., car_ink);
        self.rect(276., car_y, 17., 33., RECESS);
        self.rect(276., car_y, 6., 6., car_ink);

        let claim = m.items.get(1).is_some_and(|c| c.action == "run:claim");
        let unlock = h.unlock_phase();
        self.rect(
            630.,
            126.,
            420.,
            62.,
            if unlock.is_some() || (claim && focus == 1) {
                GOLD
            } else {
                EDGE
            },
        );
        self.rect(630., 126., 414., 56., PANEL);
        if let Some((elapsed, rise)) = unlock {
            let name = if h.floor == 11 {
                "SKYDECK".to_string()
            } else {
                format!("TIER {}", h.floor)
            };
            let arrived = !v.fx || elapsed >= rise;
            if v.fx && arrived {
                self.light(
                    [630., 126., 540., 110.],
                    GOLD,
                    0.36 * (1. - (elapsed - rise) / 1500.).max(0.),
                );
            }
            self.caption(
                630.,
                126.,
                384.,
                25.,
                if arrived { GOLD } else { COOL },
                &format!("{name} UNLOCKED"),
            );
        } else {
            self.fit(
                436.,
                106.,
                286.,
                17.,
                if claim { GOLD } else { COOL },
                &m.info,
            );
            let objective = if let Some((floor, _)) = refused {
                if floor == 11 {
                    "Clear 10 tiers and seal each".into()
                } else if h.licence < 10 {
                    "Finish Flight School".into()
                } else {
                    format!("Clear Tier {} first", floor - 1)
                }
            } else if h.cleared {
                format!("{} of 10 seals", h.seals.iter().filter(|s| **s).count())
            } else {
                format!(
                    "{}   Contracts {}/3",
                    if h.run_done {
                        "Run clear"
                    } else {
                        "Clear a run"
                    },
                    h.contracts
                )
            };
            self.fit(436., 134., 290., 13., LABEL, &objective);
            self.circle(
                742.,
                126.,
                9.,
                0.,
                if h.run_done || h.cleared { COOL } else { STEEL },
            );
            for k in 0..3 {
                self.rect(
                    767. + 22. * k as f32,
                    126.,
                    15.,
                    15.,
                    if k < h.contracts || h.cleared {
                        GOLD
                    } else {
                        STEEL
                    },
                );
            }
        }
        self.rect(716., 211., 592., 81., EDGE);
        self.rect(716., 211., 588., 77., NAVY);
        self.rect(467., 211., 68., 64., if h.floor == 0 { GOLD } else { COOL });
        self.rect(467., 211., 64., 60., PANEL);
        let (label, num) = match h.floor {
            0 => ("FLIGHT", "*".to_owned()),
            11 => ("SKY", "*".to_owned()),
            12 => ("TIER", "S".to_owned()),
            n => ("TIER", n.to_string()),
        };
        self.caption(467., 193., 58., 12., LABEL, label);
        self.caption(467., 221., 54., 26., WHITE, &num);
        self.fit(519., 189., 250., 20., WHITE, &m.subtitle);
        self.fit(519., 218., 250., 14., LABEL, &m.items[0].detail);
        self.rect(716., 590., 592., 73., EDGE);
        self.rect(716., 590., 588., 69., NAVY);
        self.equipment(4, 461., 589., 53., if v.fx { v.time % 4. } else { 0. });
        self.fit(510., 569., 224., 18., WHITE, "WORKSHOP");
        self.resource_icon(
            super::instruments::Resource::Salvage,
            [518., 604.],
            16.,
            COOL,
        );
        self.fit(
            533.,
            596.,
            217.,
            16.,
            COOL,
            &format!("{} SALVAGE", h.salvage),
        );
        for (i, ch) in m.items.iter().enumerate() {
            let rect = ch.bounds.unwrap();
            let [x, y, w, height] = rect;
            let on = i == focus;
            match ch.action.as_str() {
                "records" | "front" => {
                    self.lobby_button(rect, "", on, false, false);
                    let bits = if ch.action == "front" {
                        [0x81, 0x42, 0x24, 0x18, 0x18, 0x24, 0x42, 0x81]
                    } else {
                        [0, 0x0c, 0x0c, 0x0d, 0x6d, 0x6d, 0x6d, 0]
                    };
                    self.glyph([x, y, 24., 24.], WHITE, bits);
                }
                "run:claim" => (),
                id if id.starts_with("floor:") => (),
                id if id.starts_with("mission:ticket:") => {
                    let ink = if ch.disabled {
                        INACTIVE
                    } else if on {
                        GOLD
                    } else {
                        WHITE
                    };
                    self.rect(x, y, w, height, if on { GOLD } else { EDGE });
                    self.rect(x, y, w - 5., height - 5., NAVY);
                    self.fit(x - 80., 305., 138., 15., ink, &ch.label);
                    self.rect(
                        x + 71.,
                        313.,
                        15.,
                        15.,
                        if ch.selected { GOLD } else { STEEL },
                    );
                    if ch.disabled {
                        self.glyph(
                            [x, 381., 38., 38.],
                            STEEL,
                            [60, 102, 102, 255, 231, 231, 255, 0],
                        );
                    } else if !ch.preview.is_empty() {
                        let count = ch.preview.len() as f32;
                        let size = if count == 1. { 30. } else { 13. };
                        for (j, &shape) in ch.preview.iter().enumerate() {
                            let offset = (j as f32 - (count - 1.) * 0.5) * 55.;
                            self.preview(shape, 0, 0, [x + offset, 374.], size);
                        }
                    } else {
                        for k in 0..6 {
                            self.rect(
                                x - 52. + 21. * k as f32,
                                377.,
                                18.,
                                18.,
                                if k == 2 { STEEL } else { COOL },
                            );
                        }
                        self.rect(x - 10., 355., 18., 18., GOLD);
                    }
                    self.caption(x, 421., 158., 13., LABEL, &ch.detail);
                    let pay = if ch.disabled {
                        "Locked".into()
                    } else if ch.reward > 0 {
                        format!("+{} salvage", ch.reward)
                    } else if ch.selected {
                        "Stamped".into()
                    } else {
                        "Practice".into()
                    };
                    self.fit(
                        x - 79.,
                        440.,
                        162.,
                        15.,
                        if ch.disabled { INACTIVE } else { COOL },
                        &pay,
                    );
                    self.lobby_button(
                        [x, 481., 159., 43.],
                        if ch.disabled { "LOCKED" } else { "PLAY" },
                        on,
                        true,
                        ch.disabled,
                    );
                }
                _ => self.lobby_button(rect, &ch.label, on, i == 0 && !claim, ch.disabled),
            }
        }
    }
}
const INACTIVE: u32 = 0x77758c;
