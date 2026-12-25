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
                            "Quota", "Fuel", "Time", "Wind", "Sweep", "Ice", "Bar", "Slag", "Vol",
                            "Tar", "Mag"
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
        let accent = if score >= goal && goal > 0 {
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
            if quota {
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
        self.fit(after, 439., 301. - after, 22., WHITE, &format!("/ {goal}"));
        self.gauge(
            45.,
            473.,
            23,
            11.,
            visible as f32 / goal.max(1) as f32,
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
                "TIME",
                format!("{}:{:02}", s.seconds / 60, s.seconds % 60),
                if s.seconds <= 10 { HOT } else { WHITE },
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
        if s.timed && s.seconds <= 10 && v.fx {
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
        self.fit(45., 686., 320., 16., WHITE, &h.title);
        self.fit(
            374.,
            686.,
            185.,
            14.,
            if s.wind < 0. { HOT } else { COOL },
            &s.survey.map_or_else(
                || format!("WIND {:+.2}", s.wind),
                |w| format!("WIND {:+.2} AVG {:+.2}", s.wind, w),
            ),
        );
        if !h.objective.is_empty() && s.menu.is_none() {
            self.casing(402., 41., 526., 66.);
            self.paragraph(155., 23., 493., 40., WHITE, &h.objective);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
