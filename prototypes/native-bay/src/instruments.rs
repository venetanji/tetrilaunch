// Native desktop readouts occupy the same space as the original plant.
// Keep the live values separate from the short presentation tween. In
// particular, the last affordable launch must disappear on the shot itself.
use super::*;
use crate::{campaign::Hud, progression::SYSTEMS};

#[derive(Default)]
struct Counter {
    from: f32,
    target: Option<i32>,
    change: i32,
    start: f32,
}

impl Counter {
    fn value(&self, now: f32) -> f32 {
        let left = (1. - (now - self.start) / 0.35).clamp(0., 1.);
        let goal = self.target.unwrap_or_default() as f32;
        goal + (self.from - goal) * left.powi(3)
    }
    fn update(&mut self, target: i32, now: f32, fx: bool) -> (i32, f32) {
        if !fx || self.target.is_none() || now < self.start {
            self.from = target as f32;
            self.change = 0;
        } else if let Some(old) = self.target.filter(|&v| v != target) {
            self.from = self.value(now);
            self.change = target - old;
            self.start = now;
        }
        self.target = Some(target);
        let pulse = if self.change == 0 {
            0.
        } else {
            (1. - (now - self.start) / 0.75).max(0.)
        };
        (self.value(now).round() as i32, pulse)
    }
}

#[derive(Default)]
pub(super) struct Counters {
    score: Counter,
    full_since: Option<f32>,
    scrap: Counter,
    chain: Counter,
    shots: Counter,
}

#[cfg(test)]
const NAMES: [&str; 10] = [
    "Bay", "Coils", "Press", "Loader", "Reactor", "Bond", "Demo", "Thaw", "Cushion", "Burner",
];
const UNDO: [f32; 4] = [457., 612., 199., 83.];
pub fn undo_at(x: f32, y: f32) -> bool {
    (x - UNDO[0]).abs() <= UNDO[2] / 2. && (y - UNDO[1]).abs() <= UNDO[3] / 2.
}
const BLUE: u32 = 0x7dcaff;

// Keep the original system IDs when collapsing empty slots. A drill can
// supply a tool without installing its upgrade, so count loaned charges too.
#[derive(Clone, Copy, Default)]
pub struct SystemRack([bool; 10]);

impl SystemRack {
    pub fn new(rig: [u8; 10], charges: [u8; 3]) -> Self {
        let mut visible = rig.map(|tier| tier > 0);
        for (bit, n) in visible[5..8].iter_mut().zip(charges) {
            *bit |= n > 0;
        }
        Self(visible)
    }

    fn plates(self) -> impl Iterator<Item = (usize, [f32; 4])> {
        let upper = self.0[..5].iter().filter(|v| **v).count();
        let total = self.0.iter().filter(|v| **v).count();
        self.0
            .into_iter()
            .enumerate()
            .filter_map(|(i, on)| on.then_some(i))
            .enumerate()
            .map(move |(n, i)| {
                let (col, count, y, height) = if total <= 5 {
                    (n, total, if crate::MOBILE { 618. } else { 603. }, 72.)
                } else if n < upper {
                    (n, upper, 580., 44.)
                } else if crate::MOBILE {
                    (n - upper, total - upper, 644., 72.)
                } else {
                    (n - upper, total - upper, 627., 44.)
                };
                let x = 300. + (col as f32 - (count - 1) as f32 * 0.5) * 106.;
                (i, [x, y, 103., height])
            })
    }

    pub fn at(self, x: f32, y: f32) -> Option<usize> {
        self.plates().find_map(|(i, [cx, cy, w, h])| {
            ((x - cx).abs() <= w * 0.5 && (y - cy).abs() <= h * 0.5).then_some(i)
        })
    }

    pub fn command(self, x: f32, y: f32) -> Option<usize> {
        self.at(x, y).filter(|i| (5..=7).contains(i)).map(|i| i + 2)
    }
}

const RAIL_X: f32 = 1280. + crate::RAIL * 0.5;
const BUTTONS: [(f32, f32, &str, usize); 3] = [
    (108., 112., "PAUSE", 11),
    (356., 144., "LEFT", 1),
    (522., 144., "RIGHT", 2),
];
pub fn touch_command(x: f32, y: f32) -> Option<usize> {
    BUTTONS
        .iter()
        .find(|(cy, h, _, _)| (x - RAIL_X).abs() <= 68. && (y - cy).abs() <= h * 0.5)
        .map(|b| b.3)
}

impl Batch {
    // One quad per machined plate. Store the frame color in screen RGB
    // and keep legends, charge readouts and level lights live on top.
    pub(super) fn switch_plate(&mut self, rect: [f32; 4], face: u32, rim: u32) -> &mut Shape {
        let key = self.shape(rect, face, 31.);
        key.glyph = [(rim << 8 | 255).swap_bytes(), junk::CONTROL_Y];
        key
    }

    pub(super) fn control_symbol(&mut self, [x, y]: [f32; 2], size: f32, pause: bool, left: bool) {
        let tile = if pause {
            [512, junk::CONTROL_Y, 128, 128]
        } else {
            [256, junk::CONTROL_Y, 256, 256]
        };
        self.refit_sprite([x, y, size, size], tile, 0.);
        if left {
            self.0.last_mut().unwrap().style[3] = -1.; // mirror the clockwise arrow
        }
    }

    pub(super) fn touch_rail(&mut self) -> u32 {
        let x = RAIL_X - crate::RAIL;
        self.rect(x, 360., crate::RAIL, 720., NAVY);
        for sign in [-1., 1.] {
            self.rect(x + sign * 78., 360., 8., 720., STEEL);
            self.rect(x + sign * 76., 360., 2., 720., EDGE);
            for y in [29., 183., 260., 626., 699.] {
                self.rect(x + sign * 78., y, 6., 8., IRON);
                self.rect(x + sign * 78., y + 1., 4., 4., NAVY);
            }
        }
        let controls = self.0.len() as u32;
        for y in [212., 652.] {
            for i in 0..4 {
                let row = y + i as f32 * 8.;
                self.rect(x, row, 78., 5., RECESS);
                self.rect(x, row - 1., 78., 3., 0x090915);
            }
        }
        for (y, h, label, command) in BUTTONS {
            let pause = command == 11;
            let ink = if pause { GOLD } else { COOL };
            let face = if pause { 0x39293a } else { 0x17333e };
            self.switch_plate([x, y, 136., h], face, ink).style[3] = 1.;
            self.control_symbol(
                [x, y - 12.],
                if pause { 53. } else { 82. },
                pause,
                command == 1,
            );
            self.caption(x, y + h * 0.5 - 23., 100., 17., WHITE, label);
        }
        controls
    }
}

fn launches(s: &Scene) -> i32 {
    if s.settling {
        return 0;
    }
    if s.launches_left >= 0 {
        return s.launches_left;
    }
    if s.pieces_left >= 0 {
        return s.pieces_left;
    }
    if s.cost > 0 {
        return s.funds.max(0) / s.cost;
    }
    -1
}

// Native 8x8 versions of the banknote, sight, offcuts and Workshop nut.
// Scrap belongs to this run. Salvage survives it and uses its own silhouette.
#[derive(Clone, Copy)]
pub(super) enum Resource {
    Funds,
    Shots,
    Scrap,
    Salvage,
}

impl Batch {
    pub(super) fn resource_icon(
        &mut self,
        resource: Resource,
        [x, y]: [f32; 2],
        size: f32,
        ink: u32,
    ) {
        let bits = match resource {
            Resource::Funds => [0, 0xff, 0xc3, 0x99, 0x99, 0xc3, 0xff, 0],
            Resource::Shots => [0x18, 0x7e, 0x42, 0xc3, 0xc3, 0x42, 0x7e, 0x18],
            Resource::Scrap => [0, 0x3e, 0x7c, 0, 0xfc, 0x7e, 0x3f, 0],
            Resource::Salvage => [0x3c, 0x7e, 0xff, 0xe7, 0xe7, 0xff, 0x7e, 0x3c],
        };
        self.glyph([x, y, size, size], ink, bits);
    }

    pub(super) fn system_art(&mut self, i: usize, at: [f32; 2], size: f32, age: f32, ink: u32) {
        let [x, y] = at;
        // The two rows follow the HUD order. Keep the same silhouette in
        // Workshop and the guide, with a brief glint on powered equipment.
        let u = (i % 5) as u32 * 128;
        let v = junk::CONTROL_Y + 256 + (i / 5) as u32 * 128;
        let side = size * 0.84;
        self.refit_sprite([x, y, side, side], [u, v, 128, 128], 0.);
        if (0.42..0.74).contains(&age) {
            self.0.last_mut().unwrap().style[3] = (age - 0.42) / 0.32;
        }
        if ink == HOT {
            self.light([x, y, size, size], HOT, 0.2);
        }
    }

    fn systems(&mut self, s: &Scene, h: &Hud, v: &View, rack: SystemRack) {
        for (i, rect @ [x, y, _, height]) in rack.plates() {
            let tier = h.rig[i];
            let tall = height > 44.;
            let stock = match i {
                5 => Some((s.charges[0], 7)),
                6 => Some((s.charges[1], 8)),
                7 => Some((s.thaw, 9)),
                _ => None,
            };
            let hot = i == 6 && s.active == 1;
            let ink = if hot {
                HOT
            } else if i < 5 {
                COOL
            } else {
                BLUE
            };
            let hover = v.hovered == Some(i);
            let rim = if hover { WHITE } else { ink };
            let face = if hot {
                0x542638
            } else if hover {
                0x363446
            } else {
                0x1d2a38
            };
            self.switch_plate(rect, face, rim);
            let age = if v.fx {
                (v.time + i as f32 * 0.78) % 5.
            } else {
                0.
            };
            // One silhouette, one level meter. Tools reserve the right side
            // for their live binding, with the charge count beside the icon.
            let size: f32 = if tall { 46. } else { 32. };
            let cy = y - if tall { 5. } else { 3. };
            let mut icon_x = x;
            if let Some((n, button)) = stock {
                let show_button = !crate::MOBILE
                    || matches!(h.bindings[button], crate::campaign::Binding::Pad(..));
                icon_x -= if show_button { 31. } else { 14. };
                let count_x = if show_button { x - 7. } else { x + 21. };
                let enabled = n != 0 || hot;
                let color = if enabled { GOLD } else { LABEL };
                self.caption(
                    count_x,
                    cy,
                    19.,
                    if tall { 21. } else { 18. },
                    color,
                    &n.to_string(),
                );
                if show_button {
                    let start = self.0.len();
                    self.prompt(
                        x + 23.,
                        cy,
                        44.,
                        if tall { 27. } else { 22. },
                        &h.bindings[button],
                    );
                    if !enabled {
                        self.fade_from(start, 0.5);
                    }
                }
            }
            let size = if stock.is_some() {
                size.min(32_f32)
            } else {
                size
            };
            self.system_art(i, [icon_x, cy], size, age, ink);
            for j in 0..3 {
                self.rect(
                    x + (j as f32 - 1.) * 22.,
                    y + if tall { 25. } else { 14. },
                    19.,
                    4.,
                    if j < tier { ink } else { STEEL },
                );
            }
        }
    }

    fn controls(&mut self, h: &Hud, y: f32) {
        self.rect(300., y, 532., 29., NAVY);
        self.prompt(72., y, 55., 22., &h.bindings[1]);
        self.prompt(129., y, 55., 22., &h.bindings[2]);
        self.fit(161., y - 7., 70., 14., LABEL, "ROTATE");
        self.prompt(285., y, 77., 22., &h.bindings[0]);
        self.fit(329., y - 7., 60., 14., LABEL, "FIRE");
        self.prompt(450., y, 70., 22., &h.bindings[11]);
        self.fit(489., y - 7., 66., 14., LABEL, "PAUSE");
    }

    fn bay_status(&mut self, h: &Hud, v: &View, rack: SystemRack) {
        if !crate::MOBILE {
            self.controls(h, 666.);
        }
        if let Some(i) = v.hovered.filter(|&i| rack.0.get(i) == Some(&true)) {
            let detail = if h.rig[i] == 0 {
                "LOANED".into()
            } else {
                format!("LEVEL {} / 3", h.rig[i])
            };
            self.fit(
                45.,
                685.,
                505.,
                16.,
                WHITE,
                &format!("{}   {detail}", SYSTEMS[i].to_uppercase()),
            );
        } else if h.bay.is_some() && h.hazards.iter().any(|n| *n > 0) {
            self.fit(45., 685., 310., 17., WHITE, &h.title);
            let risks: u16 = h.hazards.iter().copied().map(u16::from).sum();
            self.fit(
                405.,
                686.,
                147.,
                15.,
                GOLD,
                &format!("{risks} RISK{}", if risks == 1 { "" } else { "S" }),
            );
        } else if h.bay.is_some() {
            self.fit(45., 685., 310., 17., WHITE, &h.title);
            self.fit(370., 686., 181., 15., GOLD, &h.objective);
        } else {
            self.fit(45., 686., 170., 15., COOL, &h.banner);
            self.fit(219., 685., 339., 17., WHITE, &h.title);
        }
    }

    fn money_bar(&mut self, s: &Scene, v: &View, c: &mut Counters, accent: u32) {
        // Track the spendable balance even while the numerals count up.
        // Keep gold exclusive to a full bar and preserve the last-shot warning.
        let fill = (s.funds as f32 / s.target as f32).clamp(0., 1.);
        let full = s.funds >= s.target;
        let ink = if full || accent == HOT {
            accent
        } else if fill < 0.5 {
            tint(BLUE, COOL, fill * 2.)
        } else {
            tint(COOL, 0xd7f76c, (fill - 0.5) * 2.)
        };
        self.gauge(45., 473., 23, 11., fill, ink);
        if !full {
            c.full_since = None;
            return;
        }

        // A single glint at the crossing. Earning another row while above
        // quota never restarts it, and the badge remains with effects off.
        let age = v.time - *c.full_since.get_or_insert(v.time);
        if v.fx && (0. ..0.56).contains(&age) {
            let x = 45. + 253. * age / 0.56;
            self.light([x, 473., 56., 24.], GOLD, 0.5);
            for i in 0..23 {
                let cx = 50.5 + 11. * i as f32;
                let shine = (1. - (x - cx).abs() / 33.).max(0.);
                if shine > 0. {
                    self.shape([cx, 473., 9., 10.], WHITE, 0.).color[3] = (shine * 220.) as u8;
                }
            }
        }
        // MAX describes the meter. Bonus rows keep paying without a cap.
        let width = if s.song_run { 121. } else { 55. };
        let left = 171.5 - width * 0.5;
        self.rect(171.5, 474., width, 20., GOLD);
        self.fit(
            left + if s.song_run { 6. } else { 11. },
            466.,
            33.,
            16.,
            NAVY,
            "MAX",
        );
        if s.song_run {
            self.rect(193., 474., 74., 16., NAVY);
            self.glyph(
                [166., 474., 14., 14.],
                GOLD,
                [0x18, 0x18, 0x3c, 0xff, 0x7e, 0x3c, 0x66, 0x42],
            );
            self.fit(176., 467., 51., 14., GOLD, "BONUS");
        }
    }

    pub(super) fn instruments(&mut self, s: &Scene, h: &Hud, v: &View, c: &mut Counters) {
        let quota = s.target <= 0 || s.target == i32::MAX;
        let (score, goal) = if quota {
            (s.objective_current as i32, s.objective_goal as i32)
        } else {
            (s.funds, s.target)
        };
        let (visible, pulse) = c.score.update(score, v.time, v.fx);
        let met = score >= goal && goal > 0;
        // Never let the counter tween suggest the opposite verdict.
        let visible = if !quota && (visible >= goal) != met {
            score
        } else {
            visible
        };
        let shots = launches(s);
        let shot_count = if shots < 0 { s.launches as i32 } else { shots };
        let (_, spent) = c.shots.update(shot_count, v.time, v.fx);
        let scrap = h.reserve + s.scrap as i32;
        let (_, bank) = c.scrap.update(scrap, v.time, v.fx);
        let (_, chain) = c.chain.update(s.chain as i32, v.time, v.fx);
        let accent = if met {
            GOLD
        } else if shots == 0 && !s.settling {
            HOT
        } else {
            COOL
        };
        let delta = c.score.change;
        let flash = if delta > 0 { GOLD } else { HOT };
        self.rect(300., 442., 534., 88., NAVY);
        self.rect(300., 399., 534., 2., accent);
        self.rect(313., 442., 2., 64., STEEL);
        self.rect(432., 442., 2., 64., STEEL);
        if !quota {
            self.resource_icon(Resource::Funds, [54., 415.], 20., accent);
        }
        self.fit(
            if quota { 46. } else { 69. },
            408.,
            137.,
            14.,
            if s.song_run { accent } else { LABEL },
            if s.song_run {
                if met {
                    "QUOTA MET"
                } else {
                    "QUOTA"
                }
            } else if quota {
                h.goal_label
            } else {
                "FUNDS / TARGET"
            },
        );
        if s.song_run && pulse <= 0. {
            let margin = score - goal;
            let text = match margin.cmp(&0) {
                std::cmp::Ordering::Less => format!("${} SHORT", margin.unsigned_abs()),
                std::cmp::Ordering::Equal => "EXACT".to_string(),
                std::cmp::Ordering::Greater => format!("+${margin}"),
            };
            let risk = met && margin < s.cost || !met && s.seconds <= 10;
            self.fit(210., 408., 91., 14., if risk { HOT } else { accent }, &text);
        }
        if pulse > 0. {
            self.light([114., 445., 205., 70.], flash, pulse * 0.36);
            let start = self.0.len();
            let sign = if delta > 0 { "+" } else { "-" };
            let unit = if quota { "" } else { "$" };
            self.fit(
                212.,
                402. + pulse * 7.,
                89.,
                16.,
                flash,
                &format!("{sign}{unit}{}", delta.unsigned_abs()),
            );
            self.fade_from(start, (pulse * 2.).min(1.));
        }
        let unit = if quota { "" } else { "$" };
        self.fit(
            45.,
            430. - pulse * 3.,
            148.,
            34.,
            if pulse > 0.8 { flash } else { accent },
            &format!("{unit}{visible}"),
        );
        // Reserve the width of the final count throughout a sale.
        let digits = score.to_string().len().max(visible.to_string().len()) + unit.len();
        let after = 55. + (digits as f32 * 29.).min(142.);
        self.fit(after, 439., 301. - after, 22., WHITE, &format!("/{goal}"));
        if quota {
            self.gauge(
                45.,
                473.,
                23,
                11.,
                visible as f32 / goal.max(1) as f32,
                accent,
            );
        } else {
            self.money_bar(s, v, c, accent);
        }
        let low = (0..=2).contains(&shots) && !s.settling;
        self.resource_icon(
            Resource::Shots,
            [335., 415.],
            16.,
            if low { HOT } else { COOL },
        );
        self.fit(
            350.,
            408.,
            73.,
            14.,
            LABEL,
            if s.pieces_left >= 0 && s.launches_left < 0 {
                "LEFT"
            } else if shots < 0 {
                "FIRED"
            } else {
                "SHOTS"
            },
        );
        self.fit(
            327.,
            434. - 3. * spent,
            96.,
            30.,
            if low {
                HOT
            } else if spent > 0.7 {
                GOLD
            } else {
                WHITE
            },
            &shot_count.to_string(),
        );
        // Affordability can increase after a sale and fall after a spill.
        // Settling blocks launches but does not spend the remaining balance.
        if spent > 0. && !s.settling {
            let start = self.0.len();
            let change = c.shots.change;
            self.fit(
                328.,
                465.,
                94.,
                15.,
                if change > 0 { COOL } else { HOT },
                &format!("{change:+}"),
            );
            self.fade_from(start, (spent * 2.).min(1.));
        }
        let (label, value, ink) = if s.timed {
            (
                if s.song_run { "SONG" } else { "TIME" },
                format!("{}:{:02}", s.seconds / 60, s.seconds % 60),
                if s.song_run && met {
                    GOLD
                } else if s.seconds <= 10 {
                    HOT
                } else {
                    WHITE
                },
            )
        } else if quota {
            (
                "LOST",
                s.lost.to_string(),
                if s.lost > 0 { HOT } else { WHITE },
            )
        } else {
            ("LINES", s.lines.to_string(), WHITE)
        };
        self.fit(447., 408., 103., 14., LABEL, label);
        if s.timed && !(s.song_run && met) && s.seconds <= 10 && v.fx {
            self.light(
                [493., 448., 125., 72.],
                HOT,
                0.18 + 0.12 * (v.time * TAU).cos(),
            );
        }
        self.fit(447., 434., 110., 30., ink, &value);
        self.rect(300., 509., 534., 38., RECESS);
        if let Some(index) = h.fit_room {
            self.fit(
                45.,
                501.,
                507.,
                17.,
                WHITE,
                if met {
                    "HOLD THE SHAPE"
                } else if shots == 0 {
                    "Let it settle or undo the last shot"
                } else if crate::MOBILE {
                    "Aim on the grid and lift to fire"
                } else {
                    "Fill the outline with every piece"
                },
            );
            let disabled = s.launches == 0;
            let undo = &h.bindings[7];
            if crate::MOBILE && matches!(undo, crate::campaign::Binding::Key(_)) {
                self.lobby_button(UNDO, "UNDO", false, false, disabled);
            } else {
                self.lobby_button(UNDO, "", false, false, disabled);
                let start = self.0.len();
                self.prompt(419., 612., 75., 30., undo);
                self.fit(469., 602., 76., 20., WHITE, "UNDO");
                if disabled {
                    self.fade_from(start, 0.5);
                }
                if !crate::MOBILE {
                    self.controls(h, 667.);
                }
            }
            let pieces = crate::fit_rooms::ROOMS[index].pieces;
            self.fit(45., 552., 292., 14., LABEL, "FIRING ORDER");
            let step = (294. / pieces.len() as f32).min(70.);
            let start = self.0.len();
            for (i, &kind) in pieces.iter().enumerate() {
                let x = 45. + step * (i as f32 + 0.5);
                let n = self.0.len();
                let turn = crate::sim::initial_turn(kind);
                self.preview(kind, 0, turn, [x, 614.], (step / 4.4).min(17.));
                if i < (s.launches as usize) {
                    self.fade_from(n, 0.28);
                } else if i == s.launches as usize {
                    self.rect(x, 652., step - 5., 4., GOLD);
                }
            }
            self.cargo_set(start, index / 3 + 1);
            self.fit(45., 686., 170., 15., COOL, &h.banner);
            self.fit(219., 685., 339., 17., WHITE, &h.title);
            return;
        }
        for (x, w, label, value, color) in [
            (45., 83., "ROW", s.row_pay, GOLD),
            (238., 70., "COST", s.cost, if low { HOT } else { WHITE }),
        ] {
            self.fit(x, 493., w, 13., LABEL, label);
            self.fit(x, 509., w, 17., color, &format!("${value}"));
        }
        // The balance already includes this bay's earnings. Show those
        // earnings beside it throughout the bay, including with effects off.
        self.resource_icon(Resource::Scrap, [325., 500.], 16., GOLD);
        self.fit(338., 493., 66., 13., LABEL, "SCRAP");
        self.fit(317., 509., 43., 17., GOLD, &scrap.to_string());
        if s.scrap > 0 {
            self.light([383., 517., 60., 30.], COOL, bank * 0.38);
            self.fit(
                364.,
                509.,
                41.,
                16.,
                if bank > 0.7 { WHITE } else { COOL },
                &format!("+{}", s.scrap),
            );
        }
        let load = s.blocks.len();
        let ink = if s.overloaded {
            HOT
        } else if load >= h.limit.saturating_sub(8) {
            GOLD
        } else {
            COOL
        };
        self.fit(
            416.,
            493.,
            132.,
            13.,
            ink,
            if s.severe {
                "JAM 2X"
            } else if s.overloaded {
                "JAM 1.5X"
            } else {
                "BAY LOAD"
            },
        );
        self.gauge(415., 517., 8, 11., load as f32 / h.limit.max(1) as f32, ink);
        self.fit(510., 509., 47., 16., ink, &format!("{load:02}"));
        self.combo(s, h.goal_label == "STREAK", chain, c.chain.change < 0);
        let status = if !quota && s.objective_goal > 0 {
            format!(
                "{} {}/{}   {}",
                h.goal_label, s.objective_current, s.objective_goal, s.hint
            )
        } else if !s.hint.is_empty() {
            s.hint.clone()
        } else if s.timed {
            format!("{} LINES   {} LOST", s.lines, s.lost)
        } else if quota {
            if s.pieces_left >= 0 {
                format!("{} SHIPMENTS LEFT", s.pieces_left)
            } else {
                "NO LAUNCH FEE".to_string()
            }
        } else {
            format!("{} LOST", s.lost)
        };
        self.fit(
            247.,
            536.,
            311.,
            14.,
            if s.hint.is_empty() { LABEL } else { GOLD },
            &status,
        );
        let rack = SystemRack::new(h.rig, [s.charges[0], s.charges[1], s.thaw]);
        self.systems(s, h, v, rack);
        if !rack.0.contains(&true) {
            // Let the bay objective use the empty equipment row.
            let (heading, detail) = if h.bay.is_some() {
                (h.title.as_str(), h.objective.as_str())
            } else {
                (h.banner.as_str(), h.title.as_str())
            };
            self.fit(45., 576., 506., 17., LABEL, heading);
            self.fit(
                45.,
                603.,
                506.,
                25.,
                if h.bay.is_some() { GOLD } else { WHITE },
                detail,
            );
            if !crate::MOBILE {
                self.controls(h, 666.);
            }
        } else {
            self.bay_status(h, v, rack);
        }
        if s.menu.is_none() {
            self.bay_banner(s, h);
        }
    }

    // The cannon ring already reports reload. This strip prices the next
    // row and tracks successive crushes, including the timed goal on racks.
    fn combo(&mut self, s: &Scene, timed: bool, pulse: f32, dropped: bool) {
        // Default scenes lack a price. A real congestion cap can be below 1.
        let mult = if s.multiplier > 0. { s.multiplier } else { 1. };
        let total = match s.chain_rungs {
            1..=14 => u32::from(s.chain_rungs),
            _ => 14,
        };
        let capped = s.overloaded && !s.full_chain;
        let reset = dropped && pulse > 0.;
        let lit = if s.full_chain {
            total
        } else if capped {
            0
        } else {
            s.chain.min(total)
        };
        let ink = if s.full_chain {
            GOLD
        } else if capped || reset {
            HOT
        } else if mult > 1. {
            GOLD
        } else {
            COOL
        };
        let label = if s.full_chain {
            "FULL".into()
        } else if capped {
            "CAPPED".into()
        } else if reset {
            "RESET".into()
        } else if timed {
            format!("TIMED {}", s.chain)
        } else {
            format!("CHAIN {}", s.chain)
        };

        // Keep the live multiplier and the price above the ladder in sync.
        // Only the light responds to animation, including after a reset.
        self.light([175., 516., 110., 44.], ink, pulse * 0.4);
        self.fit(137., 493., 79., 13., LABEL, "COMBO");
        self.fit(
            135.,
            505.,
            82.,
            22.,
            if pulse > 0.8 && !reset { WHITE } else { ink },
            &format!("x{mult:.2}"),
        );
        self.fit(45., 535., 70., 15., ink, &label);

        // One outlined rung marks the next crush. Congestion closes the
        // ladder until the load falls, even if the underlying count is high.
        let step = 116. / total as f32;
        for i in 0..total {
            let x = 120. + (i as f32 + 0.5) * step;
            let width = step - 2.;
            if i < lit {
                let fill = if s.full_chain || i + 1 == lit {
                    GOLD
                } else {
                    COOL
                };
                self.rect(x, 542., width, 14., fill);
                self.rect(x, 536., width, 2., WHITE);
                if i + 1 == lit && !reset {
                    self.light([x, 542., step + 22., 35.], fill, pulse * 0.66)
                }
            } else if i == lit && !capped {
                self.rect(x, 542., width, 14., ink);
                self.rect(x, 542., width - 4., 10., NAVY);
            } else {
                self.rect(x, 542., width, 14., STEEL);
            }
        }
        if capped {
            self.rect(178., 542., 116., 3., HOT)
        }
    }

    fn bay_banner(&mut self, s: &Scene, h: &Hud) {
        let bottom = if let Some(bay) = h.bay {
            // Same centerline as the original bay-banner. The goal and
            // location stay at the plant so the strip can sit above high lobs.
            self.casing(640., 31., 404., 50.);
            self.rect(506., 32., 98., 28., RECESS);
            self.fit(465., 23., 84., 18., COOL, &h.banner);
            self.fit(571., 24., 38., 16., LABEL, "BAY");
            self.fit(610., 20., 82., 23., WHITE, &format!("{bay}/10"));
            for i in 1..=10 {
                let x = 705. + (i - 1) as f32 * 12.;
                let ink = if i < bay {
                    COOL
                } else if i == bay {
                    GOLD
                } else {
                    EDGE
                };
                self.rect(x, 32., 9., if i == bay { 13. } else { 8. }, ink);
            }
            56.
        } else if !h.objective.is_empty() {
            let width = h.objective.chars().count() as f32 * 11.2;
            if width <= 512. {
                self.casing(640., 31., (width + 54.).max(320.), 50.);
                self.fit(640. - width * 0.5, 24., 512., 16., WHITE, &h.objective);
                56.
            } else {
                self.casing(640., 39., 552., 66.);
                self.paragraph(384., 21., 512., 42., WHITE, &h.objective);
                72.
            }
        } else {
            return;
        };
        if h.wind_max <= 0. {
            return;
        }
        let ratio = (s.wind / h.wind_max).clamp(-1., 1.);
        let calm = ratio.abs() < 0.05;
        let ink = if calm {
            COOL
        } else {
            let t = (ratio.abs() - 0.05) / 0.95;
            let green = (176. - 106. * t).round() as u32;
            let blue = (32. + 50. * t).round() as u32;
            0xff0000 | green << 8 | blue
        };
        let y = bottom + 8.;
        self.rect(640., y, 266., 24., EDGE);
        self.rect(640., y - 1., 262., 22., NAVY);
        self.fit(519., y - 7., 45., 13., LABEL, "WIND");
        self.rect(640., y, 138., 6., STEEL);
        let reach = ratio * 68.;
        self.rect(640. + reach / 2., y, reach.abs(), 6., ink);
        if !calm {
            let tip = 640. + reach;
            let sign = reach.signum();
            for i in 0..4 {
                self.rect(
                    tip + sign * (i as f32 - 1.5),
                    y,
                    1.,
                    10. - 2. * i as f32,
                    ink,
                );
            }
        }
        self.rect(640., y, 2., 12., LABEL);
        if let Some(avg) = s.survey {
            let x = 640. + 68. * (avg / h.wind_max).clamp(-1., 1.);
            self.rect(x, y, 4., 12., NAVY);
            self.rect(x, y, 2., 12., WHITE);
        }
        if h.stabilized || calm {
            self.fit(
                718.,
                y - 7.,
                45.,
                13.,
                COOL,
                if h.stabilized { "STAB" } else { "CALM" },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyphs(b: &Batch) -> String {
        b.0.iter()
            .filter(|p| p.style[0] == 10.)
            .map(|p| (p.glyph[0] as u8 + 32) as char)
            .collect()
    }

    fn view(time: f32, fx: bool) -> View {
        View {
            practice_track: 0,
            session: None,
            pointer: None,
            hovered: None,
            draft: None,
            beat: Default::default(),
            time,
            paused: false,
            muted: false,
            fx,
        }
    }

    #[test]
    fn resource_changes_keep_live_totals_and_distinguish_the_two_shops() {
        use crate::campaign::{Career, Layout};
        let mut counters = Counters::default();
        let h = Hud {
            reserve: 30,
            ..Hud::default()
        };
        let mut draw = |funds, scrap, time, fx| {
            let mut b = Batch::default();
            let s = Scene {
                funds,
                scrap,
                target: 1000,
                cost: 20,
                launches_left: -1,
                pieces_left: -1,
                ..Scene::default()
            };
            b.instruments(&s, &h, &view(time, fx), &mut counters);
            b
        };
        let icon = |b: &Batch, x: f32, y: f32| {
            b.0.iter()
                .find(|s| s.style[0] == 4. && s.rect[0] == x && s.rect[1] == y)
                .unwrap()
                .glyph
        };
        let start = draw(200, 0, 0., true);
        let money = icon(&start, 54., 415.);
        let sight = icon(&start, 335., 415.);
        let metal = icon(&start, 325., 500.);
        assert_ne!(money, sight);
        assert_ne!(sight, metal);
        let shot = glyphs(&draw(180, 0, 0.1, true));
        assert!(shot.contains("SHOTS9-1"), "{shot}");
        let clear = glyphs(&draw(280, 2, 0.2, true));
        assert!(clear.contains("SHOTS14+5"), "{clear}");
        assert!(clear.contains("SCRAP32+2"), "{clear}");
        let quiet = glyphs(&draw(280, 2, 2., false));
        assert!(quiet.contains("SCRAP32+2"));
        assert!(!quiet.contains("SHOTS14+5"));

        let mut b = Batch::default();
        b.refit_yard(&Default::default(), 0, &[], 47, 35);
        assert_eq!(icon(&b, 806., 58.), metal);
        assert!(glyphs(&b).contains("SCRAP82STAGED-35LEFT47"));

        let mut c = Career::default();
        c.profile.licence = 10;
        c.profile.salvage = 60;
        c.action("run:workshop");
        let m = c.menu.as_ref().unwrap();
        let Layout::Workshop(shop) = &m.layout else {
            panic!("missing Workshop")
        };
        b.0.clear();
        b.workshop(m, shop, c.focus, &view(0., false));
        assert_ne!(icon(&b, 831., 78.), metal);
        assert!(glyphs(&b).contains("SALVAGE60"));
    }

    #[test]
    fn money_bar_warms_up_and_marks_only_the_live_bonus() {
        let mut c = Counters::default();
        let mut draw = |funds, time, fx, song_run| {
            let mut b = Batch::default();
            let s = Scene {
                funds,
                song_run,
                target: 1000,
                cost: 20,
                timed: true,
                launches_left: -1,
                pieces_left: -1,
                seconds: 40,
                ..Scene::default()
            };
            b.instruments(&s, &Hud::default(), &view(time, fx), &mut c);
            let fill =
                b.0.iter()
                    .find(|q| {
                        q.rect == [50.5, 473., 9., 10.] && q.color[..3] != STEEL.to_be_bytes()[1..]
                    })
                    .unwrap()
                    .color;
            (fill, glyphs(&b))
        };
        let far = draw(200, 0., true, true).0;
        let halfway = draw(500, 1., true, true).0;
        let (close, pending) = draw(999, 2., true, true);
        assert_ne!(far, halfway);
        assert_ne!(halfway, close);
        assert!(!pending.contains("MAX"));
        let (full, met) = draw(1000, 2.01, true, true);
        assert_eq!(full[..3], GOLD.to_be_bytes()[1..]);
        assert_ne!(close, full);
        assert!(met.contains("MAXBONUS"), "{met}");
        assert!(draw(1300, 2.1, false, true).1.contains("MAXBONUS"));
        let (back, short) = draw(999, 2.11, true, true);
        assert_eq!(back, close);
        assert!(!short.contains("MAXBONUS"));
        assert!(draw(1001, 2.12, true, true).1.contains("MAXBONUS"));
        assert!(!draw(1100, 4., false, false).1.contains("BONUS"));
    }

    #[test]
    fn money_tracks_both_crossings_even_mid_tween() {
        let mut c = Counters::default();
        let mut display = |funds, time| {
            let mut b = Batch::default();
            let s = Scene {
                funds,
                target: 1000,
                cost: 20,
                timed: true,
                song_run: true,
                seconds: 8,
                ..Scene::default()
            };
            let v = View {
                practice_track: 0,
                session: None,
                pointer: None,
                hovered: None,
                draft: None,
                beat: Default::default(),
                time,
                paused: false,
                muted: false,
                fx: true,
            };
            b.instruments(&s, &Hud::default(), &v, &mut c);
            let last =
                b.0.iter()
                    .filter(|p| p.rect[1] == 469.)
                    .map(|p| p.rect[2])
                    .next_back()
                    .unwrap();
            (glyphs(&b), last)
        };
        assert!(display(1010, 0.).0.contains("QUOTAMET+$10"));
        let (label, width) = display(990, 0.1);
        assert!(label.contains("QUOTA-$20$990"), "{label}");
        assert!(width < 9.);
        assert!(display(990, 1.).0.contains("$10SHORT"));
        let (label, width) = display(1000, 1.1);
        assert!(label.contains("QUOTAMET+$10$1000"), "{label}");
        assert_eq!(width, 9.);
    }

    #[test]
    fn combo_takes_the_second_bar_and_keeps_the_live_status() {
        let mut s = Scene {
            hint: "SHOT FALLS SHORT".into(),
            ..Scene::default()
        };
        let view = view(0., false);
        let panel = |s: &Scene| {
            let mut b = Batch::default();
            b.instruments(s, &Hud::default(), &view, &mut Counters::default());
            b.0.retain(|shape| (490.0..553.0).contains(&shape.rect[1]));
            b
        };
        let unloaded = panel(&s);
        let label = glyphs(&unloaded);
        assert!(label.contains("COMBOx1.00"), "{label}");
        assert!(label.contains("SHOTFALLSSHORT"));
        s.ready = true;
        s.reload = 1.;
        let ready = panel(&s);
        assert_eq!(
            bytemuck::cast_slice::<Shape, u8>(&unloaded.0),
            bytemuck::cast_slice::<Shape, u8>(&ready.0)
        );
    }

    #[test]
    fn ladder_displays_the_sim_price_independently_of_the_timed_streak() {
        let mut s = Scene {
            chain: 1,
            chain_rungs: 3,
            multiplier: 1.75,
            ..Scene::default()
        };
        let draw = |s: &Scene, reset: bool| {
            let mut b = Batch::default();
            b.combo(s, true, if reset { 1. } else { 0. }, reset);
            let lit =
                b.0.iter()
                    .filter(|p| p.rect[1] == 536. && p.rect[3] == 2.)
                    .count();
            let next = b.0.iter().any(|p| p.rect[1] == 542. && p.rect[3] == 10.);
            (glyphs(&b), lit, next)
        };
        assert_eq!(draw(&s, false), ("COMBOx1.75TIMED1".into(), 1, true));
        s.chain = 0;
        s.multiplier = 1.;
        assert_eq!(draw(&s, true), ("COMBOx1.00RESET".into(), 0, true));
        s.chain = 2;
        s.overloaded = true;
        s.multiplier = 0.75;
        assert_eq!(draw(&s, false), ("COMBOx0.75CAPPED".into(), 0, false));
        s.multiplier = 0.5;
        assert_eq!(draw(&s, false), ("COMBOx0.50CAPPED".into(), 0, false));
        s.full_chain = true;
        s.overloaded = false;
        s.multiplier = 1.5;
        assert_eq!(draw(&s, false), ("COMBOx1.50FULL".into(), 3, false));
    }

    #[test]
    fn run_banner_uses_the_current_bay_and_the_actual_rig() {
        use crate::{
            campaign::Career,
            progression::{play_run, Run},
        };
        let mut c = Career::default();
        c.profile.licence = 10;
        let mut run = Run::new(140, 1, [0; 10], 0);
        play_run(&mut c, run);
        let mut b = Batch::default();
        let first = c.hud();
        assert_eq!(first.banner, "TIER 1");
        assert_eq!(first.bay, Some(1));
        assert_eq!(first.wind_max, 0.);
        b.bay_banner(&Scene::default(), &first);
        assert!(!b.0.iter().any(|s| s.rect[1] > 56.));
        run.bay = 4;
        run.tiers[1] = 1;
        play_run(&mut c, run);
        let windy = c.hud();
        assert!(windy.stabilized && windy.wind_max > 0.);
        assert_eq!(windy.bay, Some(4));
        b.0.clear();
        b.bay_banner(&Scene::default(), &windy);
        let pips = b.0.iter().filter(|s| s.rect[2] == 9.).collect::<Vec<_>>();
        assert_eq!(pips.len(), 10);
        assert_eq!(pips[3].rect[3], 13.);
        assert_eq!(&pips[2].color[..3], &COOL.to_be_bytes()[1..]);
        assert_eq!(&pips[4].color[..3], &EDGE.to_be_bytes()[1..]);
    }

    #[test]
    fn wind_reaches_left_and_right_with_independent_survey_and_status() {
        let mut h = Hud {
            bay: Some(5),
            wind_max: 0.08,
            ..Default::default()
        };
        for (wind, center, width, assist, status) in [
            (-0.04, 623., 34., false, ""),
            (0.16, 674., 68., false, ""),
            (0., 640., 0., false, "CALM"),
            (0., 640., 0., true, "STAB"),
        ] {
            let s = Scene {
                wind,
                survey: Some(0.02),
                ..Default::default()
            };
            let mut b = Batch::default();
            h.stabilized = assist;
            b.bay_banner(&s, &h);
            assert!(b.0.iter().any(|p| p.rect == [center, 64., width, 6.]));
            assert!(b.0.iter().any(|p| p.rect == [657., 64., 2., 12.]));
            let label =
                b.0.iter()
                    .filter(|p| p.style[0] == 10. && p.rect[1] > 56.)
                    .map(|p| (p.glyph[0] as u8 + 32) as char)
                    .collect::<String>();
            assert_eq!(label, format!("WIND{status}"));
        }
    }

    #[test]
    fn sales_retarget_from_the_visible_count_and_stop_with_the_clock() {
        let mut c = Counter::default();
        assert_eq!(c.update(200, 1., true), (200, 0.));
        assert_eq!(c.update(300, 2., true), (200, 1.));
        let mid = c.update(300, 2.1, true);
        assert!(mid.0 > 200 && mid.0 < 300);
        assert_eq!(c.update(300, 2.1, true), mid);
        assert_eq!(c.update(450, 2.1, true).0, mid.0);
        assert_eq!(c.update(450, 3., true), (450, 0.));
        assert_eq!(c.update(320, 3.1, false), (320, 0.));
        assert_eq!(c.update(120, 0., true), (120, 0.));
    }

    #[test]
    fn ten_system_plates_keep_their_icons_counters_and_levels() {
        let mut b = Batch::default();
        let scene = Scene {
            charges: [2, 4],
            thaw: 6,
            active: 1,
            ..Default::default()
        };
        let hud = Hud {
            rig: [3; 10],
            ..Default::default()
        };
        let rack = SystemRack::new(hud.rig, [2, 4, 6]);
        b.systems(&scene, &hud, &view(0., false), rack);
        let plates: Vec<_> = b.0.iter().filter(|q| q.style[0] == 31.).collect();
        assert_eq!(plates.len(), 10);
        let icons: std::collections::HashSet<_> =
            b.0.iter()
                .filter(|q| q.style[0] == 9.)
                .map(|q| q.glyph[0])
                .collect();
        assert_eq!(icons.len(), 10);
        let labels = glyphs(&b);
        for (i, plate) in plates.iter().enumerate() {
            let [x, y, w, h] = plate.rect;
            assert_eq!(rack.at(x, y), Some(i));
            assert_eq!(w, 103.);
            assert_eq!(h, if crate::MOBILE && i >= 5 { 72. } else { 44. });
            assert!(!labels.contains(NAMES[i]), "{labels}");
        }
        assert!(
            ["2", "4", "6"].iter().all(|n| labels.contains(n)),
            "{labels}"
        );
        assert_eq!(plates[6].glyph[0], (HOT << 8 | 255).swap_bytes());
        let mut rail = Batch::default();
        rail.touch_rail();
        let faces: Vec<_> = rail.0.iter().filter(|q| q.style[0] == 31.).collect();
        assert_eq!(faces.len(), 3);
        let symbols: Vec<_> = rail.0.iter().filter(|q| q.style[0] == 9.).collect();
        assert_eq!(symbols.len(), 3);
        assert_ne!(symbols[0].glyph, symbols[1].glyph);
        assert_eq!(symbols[1].glyph, symbols[2].glyph);
        assert_eq!([symbols[1].style[3], symbols[2].style[3]], [-1., 0.]);
        for (face, (y, h, _, command)) in faces.into_iter().zip(BUTTONS) {
            assert_eq!(face.rect, [RAIL_X - crate::RAIL, y, 136., h]);
            assert_eq!(touch_command(face.rect[0] + crate::RAIL, y), Some(command));
        }
    }

    #[test]
    fn full_rack_has_one_risk_total_and_hover_reveals_a_single_name() {
        let h = Hud {
            rig: [2; 10],
            bay: Some(3),
            hazards: [1; 11],
            ..Default::default()
        };
        let rack = SystemRack::new(h.rig, [0; 3]);
        let mut v = view(0., false);
        let mut b = Batch::default();
        b.bay_status(&h, &v, rack);
        assert!(glyphs(&b).contains("11RISKS"));
        v.hovered = Some(6);
        b.0.clear();
        b.bay_status(&h, &v, rack);
        assert!(glyphs(&b).contains("DEMOLITIONRACKLEVEL2/3"));
    }

    #[test]
    fn only_fitted_or_supplied_systems_draw_and_accept_input() {
        let rig = [0, 0, 1, 0, 0, 0, 2, 0, 0, 1];
        let hud = Hud {
            rig,
            ..Hud::default()
        };
        let scene = Scene {
            thaw: 1,
            ..Scene::default()
        };
        let rack = SystemRack::new(rig, [0, 0, 1]);
        let mut b = Batch::default();
        b.systems(&scene, &hud, &view(0., false), rack);
        let plates = b.0.iter().filter(|q| q.style[0] == 31.).collect::<Vec<_>>();
        assert_eq!(plates.len(), 4);
        for (p, id) in plates.iter().zip([2, 6, 7, 9]) {
            let [x, y, _, _] = p.rect;
            assert_eq!(rack.at(x, y), Some(id));
            assert_eq!(
                rack.command(x, y),
                match id {
                    6 => Some(8),
                    7 => Some(9),
                    _ => None,
                }
            );
            assert!(!glyphs(&b).contains(NAMES[id]));
        }
        assert_eq!(rack.at(40., 600.), None);
        assert_eq!(SystemRack::default().at(300., 603.), None);
        let mut empty = Batch::default();
        empty.systems(
            &Scene::default(),
            &Hud::default(),
            &view(0., false),
            SystemRack::default(),
        );
        assert!(!empty.0.iter().any(|q| q.style[0] == 31.));
    }

    #[test]
    fn budget_and_rack_read_the_live_bay() {
        let mut scene = Scene {
            launches_left: -1,
            pieces_left: -1,
            funds: 19,
            cost: 10,
            ..Default::default()
        };
        assert_eq!(launches(&scene), 1);
        scene.funds = 9;
        assert_eq!(launches(&scene), 0);
        scene.cost = 0;
        assert_eq!(launches(&scene), -1);
        scene.pieces_left = 4;
        assert_eq!(launches(&scene), 4);
        scene.launches_left = 2;
        assert_eq!(launches(&scene), 2);
        scene.settling = true;
        assert_eq!(launches(&scene), 0);
        let rack = SystemRack::new([1; 10], [0; 3]);
        for (i, [x, y, _, _]) in rack.plates() {
            assert_eq!(rack.at(x, y), Some(i));
            assert!(crate::on_console(x, y));
        }
        assert_eq!(rack.at(600., 600.), None);
    }
}

#[test]
fn touch_targets_leave_the_pile_free() {
    let rack = SystemRack::new([1; 10], [0; 3]);
    for (i, [x, y, _, _]) in rack.plates().skip(5).take(3) {
        assert_eq!(rack.command(x, y), Some(i + 2));
    }
    for (y, h, _, command) in BUTTONS {
        for dx in [-60., 0., 60.] {
            for dy in [-0.45, 0., 0.45] {
                assert_eq!(touch_command(RAIL_X + dx, y + h * dy), Some(command));
            }
        }
        assert_eq!(touch_command(1279., y), None);
        assert_eq!(touch_command(479., 671.), None);
    }
    for y in 0..720 {
        assert!(touch_command(595., y as f32).is_none());
    }
}
