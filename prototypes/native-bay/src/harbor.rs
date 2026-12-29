// The breakwater crab climbs the hotel in Ecstasy of the Senses.
// Plant feet in world space on alternating beats. Sample the pose from
// the recording so a dropped frame, pause or restart never loses a grip.
use super::{Batch, Beat};
use std::f32::consts::{PI, TAU};

const SHELL: u32 = 0xbc3949;
const LIP: u32 = 0xff9154;
const DARK: u32 = 0x130f26;
const SHADE: u32 = 0x57203c;
const ICE: u32 = 0x49ded5;
const BONE: u32 = 0xffdc93;
type Point = [f32; 2];

fn snap(x: f32) -> f32 {
    (x * 0.5).round() * 2.
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn along([x, y]: Point, [u, v]: Point, t: f32) -> Point {
    [x + t * (u - x), y + t * (v - y)]
}

// The hotel spans x=334..924, with just the narrow central tower
// above the two wings. Descend ahead of each strike and traverse the
// cornice before climbing again. Stay on the surviving lower floors.
fn path(t: f32) -> Point {
    const KEYS: &[(f32, Point)] = &[
        (-2., [806., 490.]),
        (5., [834., 367.]),
        (16., [788., 313.]),
        (32., [647., 317.]),
        (52., [632., 192.]),
        (64., [634., 176.]),
        (80., [653., 213.]),
        (94., [635., 176.]),
        (98., [638., 195.]),
        (104., [630., 308.]),
        (116., [421., 319.]),
        (128., [514., 370.]),
        (140., [638., 306.]),
        (151., [638., 183.]),
        (160., [645., 263.]),
        (165., [655., 315.]),
        (176., [824., 349.]),
        (187., [656., 306.]),
        (192., [647., 352.]),
        (200., [746., 388.]),
        (210., [831., 327.]),
        (216., [825., 362.]),
        (224., [771., 485.]),
    ];
    for pair in KEYS.windows(2) {
        let [(start, a), (end, b)] = [pair[0], pair[1]];
        if t <= end {
            let k = ((t - start) / (end - start)).clamp(0., 1.);
            return along(a, b, smooth(k));
        }
    }
    KEYS.last().unwrap().1
}

fn foot(t: f32, side: f32, i: usize) -> Point {
    let phase = t + if (i % 2 == 1) == (side < 0.) { 1. } else { 0. };
    let step = phase.rem_euclid(2.);
    let reach = |when: f32| {
        let [x, y] = path(when);
        // Pick a hold once per step. The supporting tripod only widens
        // when it can transfer its weight onto the wings. Reserve enough
        // stone to last the entire stance, even across a collapsing floor.
        let spread = smooth((y - 288.) / 32.);
        let end = when + 0.55;
        let crown = if end >= 192. {
            352.
        } else if end >= 160. {
            260.
        } else {
            180.
        };
        let reach = [74., 85., 63.][i];
        let inset = [4., 0., 8.][i] * (1. - spread);
        let u =
            (x + side * reach).clamp(584. + inset - 236. * spread, 688. - inset + 222. * spread);
        let ledge = if (584.0..=688.).contains(&u) {
            crown
        } else {
            356.
        };
        let v = (y + [-6., 38., 70.][i]).clamp(ledge, 530.);
        [u, v]
    };
    let start = t - step + 0.65;
    let swing = ((step - 1.18) / 0.82).clamp(0., 1.);
    let mut tip = along(reach(start), reach(start + 2.), smooth(swing));
    let lift = (PI * swing).sin();
    tip[0] += lift * side * 13.;
    tip[1] -= lift * 19.;
    tip.map(snap)
}

impl Batch {
    fn carapace_link(&mut self, a: Point, b: Point, width: f32, ink: u32) {
        self.rod(a, b, width + 5., DARK);
        self.rod(a, b, width, ink);
        let [x, y] = along(a, b, 0.78);
        self.rod(
            [a[0], a[1] - width * 0.28],
            [x, y - width * 0.28],
            (width * 0.23).max(2.),
            LIP,
        );
        self.circle(b[0], b[1], width * 0.52 + 2., 0., DARK);
        self.circle(b[0], b[1], width * 0.41, 0., SHADE);
        self.rect(b[0], b[1] - 2., 4., 4., BONE);
    }

    fn claw(&mut self, center: Point, side: f32, beat: Beat) {
        let [x, y] = center;
        let t = beat.position;
        let sweep = (t * PI * 0.5 + side * PI * 0.5).sin();
        let grip = 0.5 + 0.5 * (TAU * t).cos();
        let crash = [98., 160., 192.]
            .map(|hit| (1. - (t - hit).abs()).max(0.))
            .into_iter()
            .sum::<f32>();
        let slam = 0.2 + grip * 0.25 + crash * 0.5;
        let elbow = [x + side * 82., y - 2. + 16. * sweep];
        let wrist = [
            x + side * (97. + sweep * 23. - 29. * crash),
            y - 49. + 29. * sweep + 16. * slam + 34. * crash,
        ];
        self.carapace_link([x + side * 34., y - 4.], elbow, 17., SHADE);
        self.carapace_link(elbow, wrist, 21., SHELL);
        let open = 0.26 + 0.46 * (1. - slam);
        let ray = |r: f32, angle: f32| {
            let (s, c) = (angle - 0.22 + 0.34 * sweep).sin_cos();
            [snap(wrist[0] + r * s * side), snap(wrist[1] - r * c)]
        };
        let pivot = ray(16., 0.);
        self.carapace_link(wrist, pivot, 32., SHELL);
        for (sign, w) in [(-1., 10.), (1., 17.)] {
            let knuckle = ray(34., open * sign * 0.74);
            let tip = ray(57., open * sign * 0.29);
            self.carapace_link(pivot, knuckle, w, SHELL);
            self.rod(knuckle, tip, w * 0.75 + 4., DARK);
            self.rod(knuckle, tip, w * 0.75, BONE);
            self.rod(
                along(knuckle, tip, 0.60),
                ray(61., open * sign * 0.24),
                4.,
                BONE,
            );
        }
    }

    fn dock_crab(&mut self, beat: Beat) {
        let t = beat.position;
        let d = beat.dynamics;
        let [cx, cy] = path(t);
        let x = snap(cx + 5. * (PI * t).cos());
        let y = snap(cy + 3. * (TAU * t).cos() + 3.);
        self.light([x, y, 309., 212.], DARK, 0.82);
        for side in [-1., 1.] {
            for i in (0..3).rev() {
                let n = i as f32;
                let foot = foot(t, side, i);
                let hip = [x + side * 30., y - 7. + n * 16.];
                // Bend away from the body. The knee follows the shin
                // as the opposite tripod pulls the shell up the facade.
                let knee = [
                    (hip[0] + foot[0]) * 0.5 + side * (32. - 4. * n),
                    (hip[1] + foot[1]) * 0.5 - 25. + 6. * n,
                ];
                self.carapace_link(hip, knee, 11., SHADE);
                self.carapace_link(knee, foot, 8., SHELL);
                self.rod(foot, [foot[0] - side * 10., foot[1] + 7.], 5., BONE);
            }
            self.claw([x, y], side, beat);
        }
        // Mirrored enamel shell. Keep the stepped contour at two world
        // pixels even as the animal crouches and reaches with its pincers.
        for (i, w) in [
            20., 34., 42., 50., 60., 56., 59., 55., 58., 54., 51., 46., 44., 39., 36., 31., 25.,
            18.,
        ]
        .into_iter()
        .enumerate()
        {
            let row = y - 38. + i as f32 * 5.;
            self.rect(x, row, w * 2. + 6., 5., DARK);
            self.rect(
                x,
                row,
                w * 2.,
                5.,
                if i < 2 {
                    LIP
                } else if i < 10 {
                    SHELL
                } else {
                    SHADE
                },
            );
            if i > 1 && i < 12 {
                for sign in [-1., 1.] {
                    self.rect(
                        x + sign * (w - 5.),
                        row,
                        10.,
                        5.,
                        if i % 3 == 0 { BONE } else { LIP },
                    );
                    self.rect(x + sign * (w - 14.), row, 8., 5., SHADE);
                }
            }
        }
        for sign in [-1., 1.] {
            let u = x + sign * 27.;
            let v = y - 34.;
            self.rod([x + sign * 15., y - 7.], [u, v], 14., DARK);
            self.rect(u, v, 30., 19., DARK);
            self.rect(u, v - 1., 22., 13., ICE);
            self.rect(u + sign * 3., v - 1., 6., 14., DARK);
            self.rect(u + sign * 6., v - 6., 6., 4., 0xe0ffff);
            self.light([u, v, 62., 46.], ICE, 0.13 + 0.61 * d.treble);
            self.rod([x + sign * 5., y - 9.], [x + sign * 32., y - 18.], 6., LIP);
            for i in 0..3 {
                let dy = i as f32 * 10.;
                self.rod(
                    [x + sign * 21., y + 10. + dy],
                    [x + sign * 32., y + 6. + dy],
                    4.,
                    if d.mid * 3. > i as f32 { ICE } else { SHELL },
                );
            }
        }
        self.rect(x, y + 11., 36., 28., DARK);
        self.rect(x, y + 12., 22., 18., 0x1e687c);
        self.rect(x, y + 12., 16., 10., super::tint(0x37a9bc, ICE, d.bass));
        self.light([x, y + 11., 69., 54.], ICE, 0.29 + d.bass * 0.38);
        for dx in [-13., -5., 5., 13.] {
            self.rect(x + dx, y - 1., 4., 8., BONE);
            self.rect(x + dx, y + 23., 4., 6., BONE);
        }
    }

    fn masonry(&mut self, center: Point, age: f32, seed: f32, force: f32, collapse: bool) {
        if !(0.0..4.).contains(&age) {
            return;
        }
        let [x, y] = center;
        let first = self.0.len();
        self.light(
            [x, y, 162. * force, 136. * force],
            LIP,
            (1. - age * 2.).max(0.) * 0.52,
        );
        for i in 0..21 {
            let k = i as f32 + seed * 31.;
            // At the three major hits, let the second wave peel away
            // along the facade as the delayed columns cave in.
            let slide = collapse && i >= 8;
            let drift = (k * 5.21).sin();
            let (px, py, u) = if slide {
                let u = age - 0.45 - (i - 8) as f32 * 0.13;
                if u < 0. {
                    continue;
                }
                (638. + drift * (49. + u * 29.), y + 20. + u * u * 64., u)
            } else {
                let u = age * (0.88 + (k * 0.217).sin() * 0.17);
                (
                    x + force * drift * (u * 86. + 13.),
                    y + u * (42. * u - force * (31. + 58. * (k * 4.13).cos())),
                    u,
                )
            };
            let size = force * (4. + (i % 6) as f32 * 2.);
            if py > 574. {
                continue;
            }
            let ink = [0x553742, 0x935638, 0xd67e43, 0x3d2b37, BONE][i % 5];
            let (s, c) = (u * (k.sin() * 5.)).sin_cos();
            self.shape([snap(px), snap(py), size, size * 0.74], ink, 0.)
                .style = [0., c, s, 0.];
            if i % 3 == 0 {
                let offset = size * 0.24;
                self.shape(
                    [
                        snap(px) + s * offset,
                        snap(py) - c * offset,
                        size * 0.87,
                        2.,
                    ],
                    BONE,
                    0.,
                )
                .style = [0., c, s, 0.];
            }
        }
        self.fade_from(first, ((4. - age) * 0.55).min(1.));
    }

    pub(super) fn harbor(&mut self, beat: Beat) {
        let t = beat.position;
        // Descending fireballs meet the cornices on the phrase changes.
        for (i, (impact, x, y)) in [
            (8., 412., 271.),
            (32., 843., 269.),
            (48., 577., 204.),
            (64., 472., 316.),
            (80., 873., 273.),
            (98., 639., 86.),
            (112., 342., 369.),
            (128., 864., 286.),
            (144., 398., 274.),
            (160., 674., 194.),
            (176., 864., 289.),
            (192., 612., 289.),
            (200., 668., 321.),
            (216., 858., 327.),
            (224., 749., 513.),
            (230., 377., 319.),
            (236., 1014., 365.),
        ]
        .into_iter()
        .enumerate()
        {
            let age = t - impact;
            if (-4.0..0.).contains(&age) {
                let dir = if x < 630. { 1. } else { -1. };
                let u = x + age * dir * 176.;
                let v = y + age * 112.;
                for n in (0..17).rev() {
                    let r = n as f32;
                    let size = 21. - r;
                    let h = u - dir * r * 11.;
                    let k = v - r * 7. + (i as f32 + 2.4 * r).sin() * r * 0.31;
                    let color = if n < 3 {
                        BONE
                    } else if n < 8 {
                        LIP
                    } else {
                        SHELL
                    };
                    self.shape([h, k, size * 1.4, size], color, 0.).color[3] =
                        ((1. - r / 17.) * 255.) as u8;
                }
                self.light([u, v, 132., 116.], LIP, 0.64 + beat.dynamics.treble * 0.34);
                self.circle(u, v, 9., 0., DARK);
                self.circle(u + dir * 4., v + 4., 6., 0., LIP);
            }
            self.masonry(
                [x, y],
                age,
                i as f32,
                1.4,
                matches!(impact as i32, 98 | 160 | 192),
            );
        }
        let first = self.0.len();
        if t < 225. {
            self.dock_crab(beat);
            self.fade_from(first, smooth((t + 1.) / 4.) * smooth((225. - t) / 3.));
        }
        // Chips break off as the next weight-bearing foot takes hold.
        if t >= 224. {
            return;
        }
        let landing = t.floor();
        let sign = if landing.rem_euclid(2.) == 0. {
            1.
        } else {
            -1.
        };
        let pt = foot(landing, sign, 1);
        self.masonry(pt, (t - landing) * 3., landing, 0.48, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_feet_on_surviving_masonry_even_during_impacts() {
        // Independently sample the stable part of the painted facade.
        for step in 0..225 * 16 {
            let t = step as f32 / 16.;
            let [cx, cy] = path(t);
            let mut held = 0;
            for side in [-1., 1.] {
                for i in 0..3 {
                    let [x, y] = foot(t, side, i);
                    if foot(t + 0.01, side, i) != [x, y] || foot(t - 0.01, side, i) != [x, y] {
                        continue;
                    }
                    let top = if (582.0..=690.).contains(&x) {
                        if t >= 192. {
                            352.
                        } else if t >= 160. {
                            260.
                        } else {
                            176.
                        }
                    } else {
                        356.
                    };
                    if (346.0..=912.).contains(&x) && (top..=532.).contains(&y) {
                        held += 1;
                    }
                    assert!(
                        (x - cx).hypot(y - cy) < 125.,
                        "overextended leg at {t} ({cx},{cy}) -> ({x},{y})"
                    );
                }
            }
            assert!(held >= 3, "{held} secure grips at beat {t}");
        }
    }

    #[test]
    fn dock_survives_the_full_recording_including_the_three_collapses() {
        let mut b = Batch::default();
        for i in -3..1904 {
            let mut beat = Beat {
                position: i as f32 / 8.,
                available: true,
                ..Beat::default()
            };
            beat.dynamics.bass = 1.;
            beat.dynamics.mid = 1.;
            beat.dynamics.treble = 1.;
            b.0.clear();
            b.harbor(beat);
            assert!(b.0.len() <= 450);
            assert!(b
                .0
                .iter()
                .all(|q| q.rect.into_iter().chain(q.style).all(f32::is_finite)));
        }
    }

    #[test]
    fn alternating_grips_hold_on_the_facade_until_the_next_step() {
        for n in 0..200 {
            let t = n as f32;
            let side = if n % 2 == 0 { 1. } else { -1. };
            assert_eq!(foot(t, side, 1), foot(t + 1., side, 1));
            assert_ne!(foot(t, side, 1), foot(t + 1.55, side, 1));
        }
    }
}
