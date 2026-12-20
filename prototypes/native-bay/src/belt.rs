use super::{Batch, Scene, CYAN, EDGE, GOLD, LABEL, NAVY, PANEL, RECESS, WHITE};
use std::f32::consts::TAU;

const RED: u32 = 0xff2859;
const VIOLET: u32 = 0x9b7aff;
const SETUP: [(&str, &str); 10] = [
    ("BAY EXTENSION", "+2 OPEN CELLS"),
    ("LAUNCHER COILS", "+6% SPEED / -20% WIND"),
    ("PRESS HYDRAULICS", "+8% SPEED / +60% ASSIST"),
    ("LOADER MAGAZINE", "15% FASTER RELOAD"),
    ("REACTOR OUTPUT", "+$60 START / +$15 ROW"),
    ("TARGET RISE", "+$300 TARGET"),
    ("FUEL LEVY", "+$1 PER SHOT"),
    ("SHIFT CUT", "-1 SECOND"),
    ("CROSSWIND", "RIGHTWARD DRIFT"),
    ("SWEEPER DETAIL", "+8% SPEED / -1 OPEN CELL"),
];
impl Batch {
    pub(super) fn belt(&mut self, scene: &Scene) {
        self.rod([-14., 257.], [134., 313.], 34., EDGE);
        self.rod([-14., 257.], [134., 313.], 30., RECESS);
        for i in 0..7 {
            let x = i as f32 * 17.;
            self.rod([x, 275. + x * 0.38], [x + 10., 256. + x * 0.38], 3., EDGE);
        }
        for (i, &color) in scene.queue[..2].iter().enumerate() {
            let x = 88. - i as f32 * 63.;
            for [dx, dy] in crate::sim::offsets(color, 0) {
                self.tile(
                    x + dx * 0.29 - dy * 0.11,
                    215. + x * 0.38 + dy * 0.29 + dx * 0.11,
                    12.,
                    color,
                    0.36,
                );
            }
        }
    }
    fn bolt(&mut self, x: f32, y: f32, color: u32) {
        for (a, b) in [
            ([4., -10.], [-5., 1.]),
            ([-5., 1.], [4., -1.]),
            ([4., -1.], [-4., 10.]),
        ] {
            self.rod([x + a[0], y + a[1]], [x + b[0], y + b[1]], 3., color);
        }
    }
    fn cross(&mut self, x: f32, y: f32, c: u32) {
        for dx in [-1., 1.] {
            for dy in [-1., 1.] {
                self.rod(
                    [x + dx * 4., y + dy * 4.],
                    [x + dx * 10., y + dy * 10.],
                    3.,
                    c,
                );
            }
        }
    }
    fn rail(&mut self, s: &Scene) {
        for (i, key) in ["", "P", "Q", "E", "B", "X"].iter().enumerate() {
            let x = 1238.;
            let y = 38. + i as f32 * 66.;
            let c = match i {
                2 | 3 => CYAN,
                4 => GOLD,
                5 => RED,
                _ => WHITE,
            };
            self.rect(x, y, 60., 60., if i < 2 { EDGE } else { c });
            self.rect(
                x,
                y,
                56.,
                56.,
                if i == 5 && s.active == 1 {
                    0x771630
                } else {
                    PANEL
                },
            );
            self.rect(x, y - 26., 50., 4., EDGE);
            self.rect(x, y + 26., 50., 4., RECESS);
            for dx in [-28., 28.] {
                for dy in [-28., 28.] {
                    self.rect(x + dx, y + dy, 4., 4., NAVY);
                }
            }
            if i != 0 {
                self.rect(x, y + 14., 16., 15., RECESS);
                self.condensed(x - 4., y + 9., 9., 10., WHITE, key);
            }
            let cy = y - 8.;
            match i {
                0 => {
                    for dx in [-1., 1.] {
                        for dy in [-1., 1.] {
                            self.rect(x + dx * 9., y + dy * 6., 2., 8., WHITE);
                            self.rect(x + dx * 6., y + dy * 9., 8., 2., WHITE);
                        }
                    }
                }
                1 => {
                    for dx in [-4., 4.] {
                        self.rect(x + dx, cy, 4., 16., WHITE);
                    }
                }
                2 | 3 => {
                    let dir = if i == 2 { 1. } else { -1. };
                    let arc = |j: usize| {
                        let a = j as f32 * TAU / 24.;
                        [x + dir * a.cos() * 9., cy + a.sin() * 9.]
                    };
                    for j in 1..22 {
                        self.rod(arc(j), arc(j + 1), 2.6, c);
                    }
                    self.rod(arc(22), [x + dir * 8., cy - 12.], 2.6, c);
                    self.rod(arc(22), [x + dir * 1., cy - 4.], 2.6, c);
                }
                4 => self.bolt(x, cy, c),
                _ => self.cross(x, cy, c),
            }
            if i >= 4 {
                self.rect(x + 24., y - 25., 18., 18., c);
                self.condensed(
                    x + 20.,
                    y - 31.,
                    9.,
                    12.,
                    NAVY,
                    &s.charges[i - 4].to_string(),
                );
            }
        }
    }
    // Native strokes of the shipping 16-unit system marks (app/src/ui/icons.ts).
    fn system(&mut self, i: usize, x: f32, c: u32) {
        let edges: &[[i8; 4]] = match i {
            0 => &[[13, 2, 13, 14], [3, 8, 11, 8], [6, 5, 3, 8], [3, 8, 6, 11]],
            1 => &[
                [2, 12, 12, 2],
                [4, 9, 6, 11],
                [6, 7, 8, 9],
                [8, 5, 10, 7],
                [11, 2, 14, 2],
                [14, 2, 14, 5],
            ],
            2 => &[
                [2, 12, 14, 12],
                [4, 10, 12, 10],
                [8, 2, 8, 7],
                [6, 4, 8, 2],
                [8, 2, 10, 4],
            ],
            3 => &[
                [2, 6, 14, 6],
                [14, 6, 14, 12],
                [14, 12, 2, 12],
                [2, 12, 2, 6],
                [5, 6, 5, 3],
                [8, 6, 8, 3],
                [11, 6, 11, 3],
            ],
            4 => &[
                [6, 9, 10, 9],
                [3, 13, 3, 10],
                [8, 13, 8, 11],
                [13, 13, 13, 4],
                [3, 5, 5, 3],
                [5, 3, 7, 5],
            ],
            5 => &[[11, 1, 4, 9], [4, 9, 11, 7], [11, 7, 5, 15]],
            _ => &[
                [2, 2, 6, 6],
                [10, 10, 14, 14],
                [2, 14, 6, 10],
                [10, 6, 14, 2],
            ],
        };
        let p = |u: i8, v: i8| [x + (u as f32 - 8.) * 1.25, 635. + (v as f32 - 8.) * 1.25];
        for &[a, b, d, e] in edges {
            self.rod(p(a, b), p(d, e), 2., c);
        }
    }
    pub(super) fn rack(&mut self, s: &Scene) {
        self.rail(s);
        self.rect(301., 552., 522., 1., EDGE);
        let count = s.mods[5..].iter().filter(|v| **v).count();
        let ink = if count > 0 { RED } else { LABEL };
        for j in 0..3 {
            self.rect(
                44. + 4. * j as f32,
                581. - 2. * j as f32,
                4.,
                4. + 4. * j as f32,
                ink,
            );
        }
        self.condensed(66., 567., 11., 18., ink, &count.to_string());
        self.rect(90., 577., 1., 21., EDGE);
        let mut x = 105.;
        for (&on, tag) in s.mods[5..]
            .iter()
            .zip(["GOAL", "LEVY", "TIME", "WIND", "SWEEP"])
        {
            if on {
                self.condensed(x, 570., 11., 14., GOLD, tag);
                x += 84.;
            }
        }
        if count == 0 {
            self.rect(114., 577., 16., 2., LABEL);
        }
        for (j, ch) in "BUILD".chars().enumerate() {
            self.condensed(40., 613. + j as f32 * 11., 9., 10., LABEL, &ch.to_string());
        }
        for (i, (a, b, k)) in [("BOND", "BRK", "B"), ("DEMO", "", "X")].iter().enumerate() {
            let x = 86. + i as f32 * 62.;
            let c = if i == 0 { VIOLET } else { RED };
            self.rect(x, 641., 60., 66., c);
            self.rect(
                x,
                641.,
                57.,
                62.,
                if i == 0 {
                    0x211c42
                } else if s.active == 1 {
                    0x811335
                } else {
                    0x3e1024
                },
            );
            self.rect(x + 15., 609., 28., 14., c);
            self.condensed(x + 5., 603., 10., 12., NAVY, &format!("x{}", s.charges[i]));
            if i == 0 {
                self.bolt(x, 627., WHITE);
            } else {
                self.cross(x, 627., WHITE);
            }
            self.condensed(x - 19., 641., 10., 10., WHITE, a);
            self.condensed(x - 14., 652., 10., 10., WHITE, b);
            self.rect(x, 673., 16., 16., RECESS);
            self.condensed(x - 4., 667., 9., 12., WHITE, k);
        }
        for i in 0..10 {
            let x = 201. + i as f32 * 37.;
            let on = if i < 5 { s.mods[i] } else { i < 7 };
            let c = if on { CYAN } else { EDGE };
            self.rect(x, 641., 34., 48., c);
            self.rect(x, 642., 30., 42., PANEL);
            self.rect(x, 624., 26., 4., RECESS);
            if i >= 7 {
                self.rect(x, 641., 8., 8., EDGE);
                self.rect(x, 641., 6., 6., PANEL);
            } else {
                self.system(i, x, if on { CYAN } else { LABEL });
                for k in 0..3 {
                    self.rect(
                        x - 7. + k as f32 * 7.,
                        652.,
                        5.,
                        4.,
                        if on && k == 0 { CYAN } else { EDGE },
                    );
                }
            }
        }
    }
    pub(super) fn setup(&mut self, draft: [bool; 10]) {
        self.shape([640., 360., 1280., 720.], NAVY, 0.).color[3] = 198;
        self.rect(640., 360., 1020., 562., EDGE);
        self.rect(640., 360., 1016., 558., PANEL);
        self.text(178., 117., 28., WHITE, "RUN BUILD");
        self.condensed(178., 191., 16., 20., CYAN, "SYSTEMS");
        self.condensed(665., 191., 16., 20., RED, "NOTCHES");
        for (i, (name, effect)) in SETUP.iter().enumerate() {
            let x = if i < 5 { 178. } else { 665. };
            let y = 242. + (i % 5) as f32 * 60.;
            let c = if draft[i] {
                if i < 5 {
                    CYAN
                } else {
                    RED
                }
            } else {
                LABEL
            };
            self.rect(x + 216., y + 26., 445., 52., RECESS);
            self.rect(x + 18., y + 26., 30., 30., c);
            self.text(x + 10., y + 18., 16., NAVY, &((i + 1) % 10).to_string());
            self.condensed(x + 47., y + 8., 14., 16., c, name);
            self.condensed(x + 47., y + 30., 11., 13., WHITE, effect);
            self.text(
                x + 381.,
                y + 17.,
                15.,
                c,
                if draft[i] { "ON" } else { "OFF" },
            );
        }
        self.condensed(178., 578., 14., 16., LABEL, "ESC  CANCEL");
        self.condensed(827., 578., 14., 16., CYAN, "ENTER  RESTART BAY");
    }
}
