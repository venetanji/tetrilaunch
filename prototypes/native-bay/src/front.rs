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
        b.0.push(Shape {
            aspect: 1.,
            ..b.0[0]
        });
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
        if !crate::MOBILE {
            b.shape([640., 360., 1280., 720.], 0x070817, 0.).color[3] = 192;
        }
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
            Layout::FullGame { owned } => b.full_game(m, focus, *owned),
            Layout::Puzzles(bays) => b.puzzle_board(m, bays, focus),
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
        if !crate::MOBILE && !m.items.is_empty() && !m.unlock_fanfare() {
            let back = !m.back.is_empty();
            let x = if back { 560. } else { 639. };
            b.rect(640., 699., if back { 326. } else { 176. }, 36., NAVY);
            b.prompt(
                x - 39.,
                699.,
                75.,
                25.,
                &crate::campaign::Binding::menu(m.pad, true),
            );
            b.fit(x + 6., 692., 78., 15., WHITE, "SELECT");
            if back {
                b.prompt(
                    x + 132.,
                    699.,
                    66.,
                    25.,
                    &crate::campaign::Binding::menu(m.pad, false),
                );
                b.fit(
                    x + 172.,
                    692.,
                    66.,
                    15.,
                    WHITE,
                    if m.back == "exit" { "EXIT" } else { "BACK" },
                );
            }
        }
        true
    }
}

impl Batch {
    pub(super) fn caption(&mut self, x: f32, y: f32, width: f32, size: f32, c: u32, s: &str) {
        let w = (size * 0.70).min(width / s.len().max(1) as f32);
        self.lettering([x, y - size / 2.], [w, size], true, c, s);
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
        let face = if filled {
            COOL
        } else if on {
            0x3c3041
        } else {
            PANEL
        };
        self.switch_plate([x, y, w, h], face, rim);
        if on {
            for side in [-1., 1.] {
                self.rect(x + side * (w / 2. + 3.), y, 4., h * 0.5, GOLD);
            }
        }
        let size = if crate::MOBILE && w > 265. {
            23.
        } else if w > 265. {
            19.
        } else {
            16.
        };
        self.caption(x, y, w - 18., size, ink, label);
    }
    fn front(&mut self, m: &Menu, focus: usize, live: bool) {
        if live {
            self.casing(280., 454., 334., 174.);
            for (name, y, ink) in [("TETRI", 393., COOL), ("LAUNCH", 456., GOLD)] {
                self.condensed(141., y + 5., 47., 54., NAVY, name);
                self.condensed(141., y, 47., 54., ink, name);
            }
        } else {
            if crate::MOBILE {
                self.casing(443., 349., 722., 261.);
            }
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
            if c.action == "store:front" {
                continue;
            }
            if i == 0 {
                let size = if crate::MOBILE { 35. } else { 24. };
                self.glyph(
                    [x - 113., y, size, size],
                    NAVY,
                    [1, 7, 31, 127, 127, 31, 7, 1],
                );
                if crate::MOBILE {
                    self.fit(x - 68., y - 38., 238., 36., NAVY, &c.label);
                    self.fit(x - 67., y + 14., 238., 19., NAVY, &c.detail);
                } else {
                    self.fit(930., 227., 222., 26., NAVY, &c.label);
                    self.fit(931., 266., 230., 14., NAVY, &c.detail);
                }
            } else {
                let icon = if i == 1 {
                    [0, 127, 73, 73, 73, 73, 127, 0]
                } else {
                    [24, 90, 126, 231, 231, 126, 90, 24]
                };
                self.glyph(
                    if crate::MOBILE {
                        [x - 141., y, 29., 29.]
                    } else {
                        [x - 125., y, 22., 22.]
                    },
                    if focus == i { GOLD } else { COOL },
                    icon,
                );
            }
        }
        if m.items.iter().any(|c| c.action == "store:front") {
            return;
        }
        let (x, badge, w) = if crate::MOBILE {
            (1020., 432., 380.)
        } else {
            (1004., 417., 358.)
        };
        self.rect(x, badge, w, 53., 0x825330);
        self.rect(x, badge, w - 4., 49., 0x30202a);
        self.caption(x, badge, 302., 18., GOLD, "* FULL GAME");
    }

    fn full_game(&mut self, m: &Menu, focus: usize, owned: bool) {
        self.casing(640., 360., 1176., 562.);
        self.rect(640., 360., 1140., 528., NAVY);
        self.refit_sprite([338., 330., 452., 452.], [0, junk::UNLOCK_Y, 512, 512], 0.);
        self.caption(338., 586., 496., 22., GOLD, &m.subtitle);

        self.fit(634., 122., 538., 19., COOL, "TETRILAUNCH");
        self.fit(
            630.,
            165.,
            540.,
            44.,
            GOLD,
            if owned {
                "FULL GAME OWNED"
            } else {
                "UNLOCK FULL GAME"
            },
        );
        self.rect(903., 230., 542., 2., STEEL);
        for (x, num, what) in [
            (763., if owned { "10" } else { "+7" }, "TIERS"),
            (1044., if owned { "30" } else { "+21" }, "PUZZLES"),
        ] {
            self.caption(x, 283., 200., 44., COOL, num);
            self.caption(x, 329., 225., 21., WHITE, what);
        }
        self.rect(903., 290., 2., 88., STEEL);
        self.caption(
            903.,
            381.,
            540.,
            20.,
            WHITE,
            if owned {
                "Keep climbing to open each tier."
            } else {
                "One-time purchase. No subscription."
            },
        );
        self.caption(903., 415., 544., 17., LABEL, &m.info);
        for (i, c) in m.items.iter().enumerate() {
            self.lobby_button(
                c.bounds.unwrap(),
                &c.label,
                i == focus,
                c.action == "store:buy" || (owned && c.action != "store:restore"),
                c.disabled,
            );
        }
    }

    fn puzzle_board(&mut self, m: &Menu, bays: &[Bay], focus: usize) {
        self.casing(640., 355., 1064., 660.);
        self.rect(640., 122., 1014., 152., NAVY);
        let inset = self.shape([901., 122., 486., 152.], 0, 1.);
        inset.color = [20 + bays[0].level.id, 0, 0, 0];
        self.fit(154., 65., 482., 25., GOLD, &m.title.to_uppercase());
        self.fit(155., 108., 483., 18., COOL, &m.subtitle);
        self.fit(
            155.,
            151.,
            475.,
            15.,
            LABEL,
            "Fixed order   /   Aim, rotate and fire",
        );
        for (i, ch) in m.items.iter().enumerate() {
            let bounds = ch.bounds.unwrap();
            let [_, y, _, _] = bounds;
            let on = focus == i;
            let Some(b) = bays.get(i) else {
                self.lobby_button(bounds, &ch.label, on, false, false);
                continue;
            };
            let ink = if on {
                GOLD
            } else if ch.selected {
                COOL
            } else {
                EDGE
            };
            self.switch_plate(bounds, if on { 0x33283a } else { NAVY }, ink);
            self.rect(149., y, 6., 87., ink);
            self.fit(
                170.,
                y - 33.,
                302.,
                20.,
                if ch.selected { COOL } else { WHITE },
                &ch.label,
            );
            self.fit(170., y + 5., 304., 16., LABEL, &b.objective);
            let index = b.level.fit_room.unwrap();
            let room = &crate::fit_rooms::ROOMS[index];
            let cols = room.rows[0].len() as f32;
            let rows = room.rows.len() as f32;
            let size = (82. / rows).min(153. / cols).min(22.);
            for (dy, row) in room.rows.iter().enumerate() {
                for (dx, ch) in row.bytes().enumerate() {
                    if ch != b'.' {
                        let x = 548. + (dx as f32 + 0.5 - cols / 2.) * size;
                        let cy = y + (dy as f32 + 0.5 - rows / 2.) * size;
                        self.rect(x, cy, size - 1., size - 1., if on { GOLD } else { COOL });
                    }
                }
            }
            let step = (397. / room.pieces.len() as f32).min(82.);
            let start = self.0.len();
            for (j, &kind) in room.pieces.iter().enumerate() {
                let px = 847. + (j as f32 + 0.5 - room.pieces.len() as f32 * 0.5) * step;
                self.preview(
                    kind,
                    0,
                    crate::sim::initial_turn(kind),
                    [px, y],
                    (step / 4.3).min(21.),
                );
            }
            self.cargo_set(start, 1 + index / 3);
            if ch.selected {
                self.glyph([1082., y, 31., 31.], COOL, [0, 1, 3, 134, 204, 120, 48, 0]);
            } else {
                self.caption(1084., y, 81., 16., if on { GOLD } else { LABEL }, "PLAY >");
            }
        }
        if let Some(ch) = m.items.get(focus) {
            self.paragraph(329., 588., 301., 62., LABEL, &ch.detail);
        }
        if m.items.len() == 4 {
            self.fit(
                696.,
                607.,
                425.,
                17.,
                COOL,
                "Clear Tier 1 to open the next set",
            );
        }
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
            self.switch_plate(
                [x, y, w, height],
                if ch.selected { 0x193239 } else { PANEL },
                if on {
                    GOLD
                } else if ch.selected {
                    ink
                } else {
                    STEEL
                },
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
                        if stamped || n == h.top && k < h.milestones {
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

        let claim = m
            .items
            .get(1)
            .is_some_and(|c| matches!(c.action.as_str(), "run:claim" | "store:lift"));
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
                &if h.floor == 10 && h.cleared {
                    "CAMPAIGN COMPLETE".into()
                } else if h.floor == 11 {
                    "TEN SEALS   SKYDECK OPEN".into()
                } else {
                    format!("{name} UNLOCKED")
                },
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
                format!(
                    "{} of 10 seals   /   No retries for a seal",
                    h.seals.iter().filter(|s| **s).count()
                )
            } else if h.licence < 10 {
                "Earn your pilot licence".into()
            } else if h.run_done {
                "Run clear. Collect your promotion.".into()
            } else {
                format!("Clear all 10 bays on Tier {}", h.top)
            };
            self.fit(436., 134., 382., 13., LABEL, &objective);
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
        if (1..=10).contains(&h.floor) {
            self.rect(716., 399., 592., 268., EDGE);
            let pic = self.shape([716., 399., 586., 262.], 0, 1.);
            pic.color = [20 + h.floor, 0, 0, 0];
            self.rect(716., 501., 586., 70., NAVY);
            self.0.last_mut().unwrap().color[3] = 221;
            self.fit(
                440.,
                477.,
                306.,
                19.,
                WHITE,
                crate::progression::level_name(h.floor),
            );
            self.fit(
                440.,
                505.,
                322.,
                15.,
                LABEL,
                "Optional   /   Fill the outline",
            );
            if h.floor == h.top && !h.cleared {
                for (i, bay) in [3, 6, 9, 10].into_iter().enumerate() {
                    let x = 472. + i as f32 * 72.;
                    let paid = if i == 3 {
                        h.run_done
                    } else {
                        i < usize::from(h.milestones)
                    };
                    self.rect(x, 300., 67., 35., NAVY);
                    self.caption(
                        x,
                        300.,
                        60.,
                        13.,
                        if paid { GOLD } else { LABEL },
                        &format!("BAY {bay}"),
                    );
                }
                self.rect(905., 300., 171., 35., NAVY);
                self.caption(905., 300., 162., 14., COOL, "+15 SALVAGE EACH");
            }
        } else {
            if crate::MOBILE {
                self.rect(716., 399., 592., 268., NAVY);
            }
            let (name, desc) = match h.floor {
                0 => (
                    "FLIGHT SCHOOL",
                    "Learn the cannon, fit Reactor II and earn your licence.",
                ),
                11 => ("SKYDECK", "Ten seals earned. A new inspection every day."),
                _ => ("SANDBOX", "Try any rig, cargo or puzzle condition."),
            };
            self.caption(716., 370., 545., 34., GOLD, name);
            self.caption(716., 420., 554., 16., WHITE, desc);
        }
        self.rect(716., 590., 592., 73., EDGE);
        self.rect(716., 590., 588., 69., NAVY);
        self.system_art(
            4,
            [461., 589.],
            53.,
            if v.fx { v.time % 4. } else { 0. },
            COOL,
        );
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
            let [x, y, _, _] = rect;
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
                "run:claim" | "store:lift" => (),
                id if id.starts_with("floor:") => (),
                _ => self.lobby_button(rect, &ch.label, on, i == 0 && !claim, ch.disabled),
            }
        }
    }
}
const INACTIVE: u32 = 0x77758c;
