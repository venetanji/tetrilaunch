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
    scrap: Counter,
    chain: Counter,
    shots: Counter,
}

const NAMES: [&str; 10] = [
    "Bay", "Coils", "Press", "Loader", "Reactor", "Bond", "Demo", "Thaw", "Cushion", "Burner",
];
const INACTIVE: u32 = 0x73758a;
const BLUE: u32 = 0x7dcaff;
fn slot(i: usize) -> [f32; 2] {
    [88. + (i % 5) as f32 * 106., 580. + (i / 5) as f32 * 47.]
}
pub fn system_at(x: f32, y: f32) -> Option<usize> {
    (0..10).find(|&i| {
        let [cx, cy] = slot(i);
        (x - cx).abs() < 52. && (y - cy).abs() < 22.
    })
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

impl Batch {
    pub(super) fn system_art(&mut self, i: usize, at: [f32; 2], size: f32, age: f32, ink: u32) {
        let [x, y] = at;
        if i < 5 {
            self.equipment(i, x, y, size, age);
        } else {
            let bits = [
                [0x30, 0x18, 0x0c, 0x7e, 0x38, 0x18, 0x0c, 0x04],
                [0x80, 0x50, 0x0c, 0x3e, 0x77, 0x7f, 0x3e, 0x1c],
                [0x18, 0x5a, 0x3c, 0xff, 0x3c, 0x5a, 0x18, 0],
                [0x18, 0x7e, 0xff, 0x18, 0x3c, 0x66, 0x3c, 0xff],
                [0x10, 0x18, 0x3a, 0x7e, 0xff, 0xe7, 0x66, 0x3c],
            ][i - 5];
            self.glyph([x, y, size * 0.72, size * 0.72], ink, bits);
        }
    }

    fn systems(&mut self, s: &Scene, h: &Hud, v: &View) {
        let key = |i: usize| {
            h.pad_hints
                .as_ref()
                .map_or(h.hint_keys[i].as_str(), |p| p[i])
        };
        for (i, &tier) in h.rig.iter().enumerate() {
            let [x, y] = slot(i);
            let stock = match i {
                5 => Some((s.charges[0], 3)),
                6 => Some((s.charges[1], 4)),
                7 => Some((s.thaw, 0)),
                _ => None,
            };
            let hot = i == 6 && s.active == 1;
            let live = hot || tier > 0 || stock.is_some_and(|(n, _)| n > 0);
            let ink = if hot {
                HOT
            } else if !live {
                INACTIVE
            } else if i < 5 {
                COOL
            } else {
                BLUE
            };
            let hover = v.hovered == Some(i);
            self.rect(
                x,
                y,
                103.,
                44.,
                if hover {
                    EDGE
                } else if hot {
                    0x542638
                } else if live {
                    RECESS
                } else {
                    NAVY
                },
            );
            let start = self.0.len();
            let age = if v.fx && live {
                (v.time + i as f32 * 0.78) % 5.
            } else {
                0.
            };
            let active = stock.filter(|_| live);
            let icon = if active.is_some() {
                [x - 36., y - 9.]
            } else {
                [x - 32., y]
            };
            self.system_art(i, icon, if active.is_some() { 25. } else { 34. }, age, ink);
            if !live {
                self.fade_from(start, 0.5);
            }
            self.fit(
                if active.is_some() { x - 22. } else { x - 12. },
                y - 15.,
                if active.is_some() { 45. } else { 60. },
                14.,
                if live { WHITE } else { ink },
                NAMES[i],
            );
            let pips = if let Some((n, button)) = active {
                self.fit(
                    x + 29.,
                    y - 15.,
                    18.,
                    15.,
                    if n == 0 && !hot { LABEL } else { GOLD },
                    &n.to_string(),
                );
                self.fit(
                    x - 43.,
                    y + 1.,
                    87.,
                    13.,
                    if n == 0 && !hot { LABEL } else { ink },
                    key(button),
                );
                y + 18.
            } else {
                y + 9.
            };
            for j in 0..3 {
                self.rect(
                    x - 3. + j as f32 * 19.,
                    pips,
                    16.,
                    4.,
                    if j < tier { ink } else { STEEL },
                );
            }
        }
        self.rect(300., 666., 532., 25., NAVY);
        if let Some(i) = v.hovered.filter(|&i| i < SYSTEMS.len()) {
            self.fit(
                45.,
                659.,
                500.,
                15.,
                WHITE,
                &format!("{}   LEVEL {} / 3", SYSTEMS[i].to_uppercase(), h.rig[i]),
            );
        } else {
            let hazard = h
                .hazards
                .iter()
                .enumerate()
                .filter(|(_, n)| **n > 0)
                .map(|(i, n)| {
                    format!(
                        "{}{}",
                        [
                            "Quota",
                            "Fuel",
                            if s.song_run { "Rate" } else { "Time" },
                            "Wind",
                            "Sweep",
                            "Ice",
                            "Bar",
                            "Slag",
                            "Vol",
                            "Tar",
                            "Mag"
                        ][i],
                        n
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            if hazard.is_empty() {
                self.fit(
                    45.,
                    659.,
                    291.,
                    14.,
                    LABEL,
                    &format!("ROTATE  {} / {}", key(1), key(2)),
                );
                self.fit(371., 659., 182., 14., LABEL, &format!("PAUSE  {}", key(5)));
            } else {
                self.fit(45., 659., 66., 14., HOT, "RISKS");
                self.fit(118., 659., 434., 14., WHITE, &hazard);
            }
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
        let shots = launches(s);
        let (_, spent) = c.shots.update(shots, v.time, v.fx);
        let (scrap, bank) = c.scrap.update(h.reserve + s.scrap as i32, v.time, v.fx);
        let (_, chain) = c.chain.update(s.chain as i32, v.time, v.fx);
        let accent = if s.banked || (score >= goal && goal > 0) {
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
        self.fit(
            46.,
            408.,
            164.,
            14.,
            LABEL,
            if s.banked {
                "QUOTA BANKED"
            } else if quota {
                h.goal_label
            } else {
                "FUNDS / TARGET"
            },
        );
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
        self.gauge(
            45.,
            473.,
            23,
            11.,
            if s.banked {
                1.
            } else {
                visible as f32 / goal.max(1) as f32
            },
            accent,
        );
        let low = (0..=2).contains(&shots) && !s.settling;
        self.fit(
            327.,
            408.,
            96.,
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
            &if shots < 0 {
                s.launches.to_string()
            } else {
                shots.to_string()
            },
        );
        let (label, value, ink) = if s.timed {
            (
                if s.song_run { "SONG" } else { "TIME" },
                format!("{}:{:02}", s.seconds / 60, s.seconds % 60),
                if s.banked {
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
        if s.timed && !s.banked && s.seconds <= 10 && v.fx {
            self.light(
                [493., 448., 125., 72.],
                HOT,
                0.18 + 0.12 * (v.time * TAU).cos(),
            );
        }
        self.fit(447., 434., 110., 30., ink, &value);
        self.rect(300., 509., 534., 38., RECESS);
        for (x, w, label, value, color, k) in [
            (45., 83., "ROW", format!("${}", s.row_pay), GOLD, 0.),
            (
                137.,
                78.,
                "CHAIN",
                format!("x{}", s.chain),
                if s.chain > 0 { COOL } else { LABEL },
                chain,
            ),
            (
                224.,
                85.,
                "COST",
                format!("${}", s.cost),
                if low { HOT } else { WHITE },
                0.,
            ),
            (317., 87., "SCRAP", scrap.to_string(), GOLD, bank),
        ] {
            self.fit(x, 493., w, 13., LABEL, label);
            self.fit(
                x,
                509. - 2. * k,
                w,
                17.,
                if k > 0.7 { WHITE } else { color },
                &value,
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
        let ready = s.ready;
        self.fit(
            45.,
            536.,
            70.,
            13.,
            if ready { COOL } else { GOLD },
            if !ready && (s.settling || s.reload >= 1.) {
                "HOLD"
            } else if ready {
                "READY"
            } else {
                "RELOAD"
            },
        );
        self.gauge(
            121.,
            542.,
            12,
            9.,
            s.reload,
            if ready { COOL } else { GOLD },
        );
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
        self.systems(s, h, v);
        if h.bay.is_some() {
            self.fit(45., 685., 310., 17., WHITE, &h.title);
            self.fit(370., 686., 181., 15., GOLD, &h.objective);
        } else {
            self.fit(45., 686., 170., 15., COOL, &h.banner);
            self.fit(219., 685., 339., 17., WHITE, &h.title);
        }
        if s.menu.is_none() {
            self.bay_banner(s, h);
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
        for i in 0..10 {
            let [x, y] = slot(i);
            assert_eq!(system_at(x, y), Some(i));
            assert!(crate::on_console(x, y));
        }
        assert_eq!(system_at(600., 600.), None);
    }
}
