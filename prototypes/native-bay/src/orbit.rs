// The four upper bays use the recording's beat position, including tempo
// drift. A seek, pause or frame drop does not leave a particle system behind.
use super::{tint, Batch, Beat, TAU};

const ICE: u32 = 0x91eaff;
const MINT: u32 = 0x73ffc2;
const SUN: u32 = 0xffb54d;
const EMBER: u32 = 0xfd532b;
const PEARL: u32 = 0xfff5ce;

fn px(v: f32) -> f32 {
    (v * 0.5).round() * 2.
}

fn rise(v: f32) -> f32 {
    let t = v.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Fade voices in and out over the first and last two beats of a phrase.
fn phrase(t: f32, start: f32, end: f32) -> f32 {
    rise(0.5 * (t - start).min(end - t))
}

impl Batch {
    pub(super) fn orbit(&mut self, bay: usize, beat: Beat) {
        if !beat.available {
            return;
        }
        match bay {
            7 => self.reactor(beat),
            8 => self.orbital_ramp(beat),
            9 => self.gravity_well(beat),
            10 => self.core_eruption(beat),
            _ => {}
        }
    }

    fn glint(&mut self, x: f32, y: f32, r: f32, color: u32) {
        self.light([x, y, 6. * r, 5. * r], color, 0.55);
        self.rect(x, y, r * 2., 2., color);
        self.rect(x, y, 2., r, color);
        self.rect(x, y, 4., 4., PEARL);
    }

    // Layer three glyphs on one rotating eight-pixel silhouette. The chipped
    // corner and the shadows turn with the rock, the plasma stays in its wake.
    fn cinder(&mut self, x: f32, y: f32, size: f32, angle: f32, hot: bool) {
        let (s, c) = angle.sin_cos();
        let colors = if hot {
            [0x691e2a, 0xd25535, 0xffb84a]
        } else {
            [0x201735, 0x6f507e, 0xc9939c]
        };
        let masks = [
            [0x38, 0x7e, 0x7f, 0xff, 0xff, 0x7f, 0x7e, 0x1c],
            [0x38, 0x7e, 0x3f, 0x77, 0xe7, 0x46, 0x0e, 0x00],
            [0x38, 0x46, 0x03, 0x31, 0x05, 0x00, 0x00, 0x00],
        ];
        for (color, bits) in colors.into_iter().zip(masks) {
            self.glyph([x, y, size, size], color, bits);
            self.0.last_mut().unwrap().style = [4., c, s, 0.];
        }
    }

    // Magnetic bottle between the electrode caps painted at (550,82) and
    // (748,82). The phrase splits the plasma. Bass and mids color its rim.
    fn reactor(&mut self, beat: Beat) {
        let t = beat.position;
        let d = beat.dynamics;
        let split = phrase(t, 160., 224.) + phrase(t, 256., 288.);
        let arc = phrase(t, 128., 144.) + phrase(t, 240., 256.) + phrase(t, 288., 318.);
        let charge = phrase(t, 32., 328.);
        let x = 648.;
        let y = px(169. + 15. * (TAU * t / 16.).sin() - 18. * d.build);
        let radius = 21. + 10. * charge;
        let span = 64. + 21. * charge + 35. * split;
        let color = tint(MINT, ICE, 0.55 * arc + 0.45 * d.mid);

        // Current rises inside the four painted coolant windows, in pairs.
        for (i, column) in [470., 542., 754., 828.].into_iter().enumerate() {
            let age = (t / 2. + i as f32 * 0.25).rem_euclid(1.);
            let power = (4. * age * (1. - age)) * (0.3 + 0.7 * d.bass);
            let cy = px(312. - 186. * age);
            self.light([column, cy, 62., 124.], color, power);
            self.shape([column, cy, 8., 34.], PEARL, 0.).color[3] = (power * 188.) as u8;
        }
        for side in [-1., 1.] {
            let node = x + side * split * 48.;
            let mut last = [x + side * 98., 82.];
            self.glint(last[0], last[1], 14., tint(color, PEARL, d.treble * 0.5));
            for j in 1..=17 {
                let f = j as f32 / 17.;
                let bend = 4. * f * (1. - f);
                let noise = (13.7 * j as f32 + (t * 7.).floor() * 5.2 * side).sin();
                let next = [
                    px((x + side * 98.) * (1. - f) + node * f + side * bend * (13. + noise * 10.)),
                    px(82. * (1. - f) + y * f + bend * noise * 10.),
                ];
                self.rod(last, next, 5. + 3. * arc, 0x198b87);
                self.rod(last, next, 2., tint(color, 0xcaffed, d.treble));
                if j % 4 == 1 {
                    self.light([next[0], next[1], 48., 48.], color, 0.32 + 0.45 * d.treble);
                }
                last = next;
            }
        }
        // Two counter-rotating electron trails. Draw the rear halves first.
        for front in [false, true] {
            if front {
                for side in [-1., 1.] {
                    if side > 0. && split == 0. {
                        continue;
                    }
                    let cx = px(x + side * split * 48.);
                    let r = radius * (1. - 0.28 * split);
                    self.light([cx, y, 6. * r, 6. * r], color, 0.56 + 0.2 * d.bass);
                    for (scale, ink) in [
                        (1., 0x068489),
                        (0.83, color),
                        (0.62, tint(0xc7ff7b, PEARL, d.bass * 0.68)),
                        (0.4, PEARL),
                    ] {
                        let w = px(2. * r * scale);
                        self.glyph(
                            [cx, y, w, w],
                            ink,
                            [0x3c, 0x7e, 0xff, 0xff, 0xff, 0xff, 0x7e, 0x3c],
                        );
                    }
                    self.glint(cx, y, r, tint(0xffdb97, PEARL, d.hit));
                }
            }
            for side in [-1., 1.] {
                for j in (0..48).rev() {
                    let a = side * (TAU * t / 8. - j as f32 * 0.112);
                    let (s, c) = a.sin_cos();
                    if (s > 0.) != front {
                        continue;
                    }
                    let u = px(x + span * c);
                    let v = px(y + 28. * s + side * c * 46.);
                    let trail = 1. - j as f32 / 48.;
                    let width = 2. + px(5. * trail);
                    self.shape(
                        [u, v, width * 1.4, width],
                        if side > 0. { color } else { 0xb4ff42 },
                        0.,
                    )
                    .color[3] = (210. * trail) as u8;
                    if j == 0 {
                        self.glint(u, v, 15., tint(color, PEARL, d.treble * 0.42));
                    }
                }
            }
        }
        // Corona bursts turn into a sustained spray in the last chorus.
        for i in 0..24 {
            let angle = TAU * i as f32 / 24. + t * 0.09;
            let age = (t * 0.42 + i as f32 * 0.618).rem_euclid(1.);
            let r = radius + age * (58. + 47. * arc + 40. * d.peak);
            let (s, c) = angle.sin_cos();
            let x = px(x + c * r);
            let y = px(y + s * r * 0.74);
            let size = 2. + px(4. * (1. - age));
            self.shape([x, y, size, size], color, 0.).color[3] =
                (205. * (1. - age) * (0.5 + 0.5 * d.treble)) as u8;
        }
    }

    // Staggered launch windows follow Neon Circuit's section entrances.
    // Small ice fragments rain across the limb in the intervening bars.
    fn orbital_ramp(&mut self, beat: Beat) {
        let t = beat.position;
        let d = beat.dynamics;
        let storm = phrase(t, 66., 114.)
            + phrase(t, 128., 202.)
            + phrase(t, 210., 298.)
            + phrase(t, 306., 330.);
        for i in 0..11 {
            let f = i as f32;
            let period = 8. + (i % 4) as f32 * 1.5;
            let cycle = t / period + f * 0.618;
            let age = cycle.rem_euclid(1.) * 1.45;
            if age >= 1. {
                continue;
            }
            let scale = if i < 4 { 1. } else { storm };
            if scale < 0.03 {
                continue;
            }
            let x = px(240. + (f * 511. + cycle.floor() * 149.).rem_euclid(1190.) - age * 340.);
            let y = px(-32. + age * 331.);
            let size = (if i % 3 == 0 { 26. } else { 14. }) * scale;
            let hot = i % 2 == 0;
            let tint = if hot { SUN } else { ICE };
            let first = self.0.len();
            // The upper harmonics light the ragged edge of the wake.
            for j in (0..13).rev() {
                let k = j as f32;
                let dx = k * 6.;
                let width = (size * (0.86 - k * 0.06)).max(2.);
                let spark = px((t * 19. + k * 31.7 + f).sin() * k * 0.5);
                self.shape([x + px(dx), y - px(dx) + spark, width, width], tint, 0.)
                    .color[3] = ((224. - 16. * k) * (0.65 + 0.35 * d.treble)) as u8;
            }
            self.light([x, y, 4. * size, 4. * size], tint, 0.75);
            self.cinder(x, y, size, t * (0.68 + 0.05 * f), hot);
            self.rect(x - size * 0.25, y + size * 0.25, 0.5 * size, 4., PEARL);
            let fade = rise((1. - age) * 5.) * scale;
            for q in &mut self.0[first..] {
                q.color[3] = (q.color[3] as f32 * fade) as u8;
            }
        }
        for (i, launch) in [
            0., 26., 46., 66., 82., 98., 114., 128., 144., 172., 202., 210., 234., 256., 278.,
            298., 306., 330.,
        ]
        .into_iter()
        .enumerate()
        {
            let age = t - launch;
            if !(0. ..14.).contains(&age) {
                continue;
            }
            let dir = if i % 2 == 0 { -1. } else { 1. };
            let x = px(638. + dir * (246. + age.powi(2) * 0.59));
            let y = px(277. - 2.56 * age.powi(2));
            let first = self.0.len();
            // Cooled vapour expands away from the exhaust trench.
            for j in 0..12 {
                let a = age * 0.19 - j as f32 / 16.;
                if !(0. ..1.).contains(&a) {
                    continue;
                }
                let spread = if j % 2 == 0 { 108. } else { -108. };
                let cx = px(638. + dir * 246. + spread * a);
                let cy = px(306. - a * (12. + (j % 4) as f32 * 9.));
                let w = 12. + px(56. * a);
                self.glyph(
                    [cx, cy, w, w * 0.67],
                    if j % 3 == 0 { 0xffdfcf } else { 0xb5c4ef },
                    [0x18, 0x3c, 0x7e, 0xff, 0xff, 0xff, 0x7e, 0x3c],
                );
                self.0.last_mut().unwrap().color[3] = (160. * (1. - a)) as u8;
            }
            let thrust = rise(age * 0.5) * 0.73;
            for side in [-1., 0., 1.] {
                let u = x + side * 14.;
                let len = (if side == 0. { 98. } else { 68. }) * thrust;
                for j in (0..10).rev() {
                    let f = j as f32 / 10.;
                    let cy = px(y + 36. + len * f);
                    if cy > 324. {
                        continue;
                    }
                    let w = px(12. * (1. - f) + 3. * (1. + (17. * t + f * 8.).sin())).max(2.);
                    self.rect(
                        u,
                        cy,
                        w,
                        12.,
                        if j > 6 {
                            EMBER
                        } else if j > 2 {
                            SUN
                        } else {
                            PEARL
                        },
                    );
                }
                self.light(
                    [u, y + 52., 58., 96.],
                    tint(EMBER, SUN, d.bass * 0.5),
                    thrust,
                );
                // Twin striped booster tanks and their engine skirts.
                self.rect(u, y + 13., 14., 50., 0x201c3d);
                self.rect(u, y + 11., 10., 44., 0xaf6381);
                self.rect(u - 2., y + 8., 6., 38., 0xff8b58);
                self.rect(u, y + 19., 10., 6., 0xffddaa);
                self.rect(u, y - 12., 8., 8., 0x55345d);
            }
            for (dx, dy, w, h, c) in [
                (0., -2., 24., 72., 0x171831),
                (0., -37., 16., 14., 0x171831),
                (0., -46., 8., 12., 0x171831),
                (0., -52., 4., 12., 0xccddee),
                (0., -38., 10., 10., 0xf95754),
                (0., -4., 20., 60., 0x8891bf),
                (-3., -4., 12., 60., 0xe8e7ea),
                (-6., -4., 4., 56., 0xfff4ca),
                (0., -18., 16., 10., 0x20284b),
                (-2., -20., 8., 4., ICE),
                (0., 8., 20., 6., 0xc64244),
                (0., 26., 16., 10., 0x33355f),
            ] {
                self.rect(x + dx, y + dy, w, h, c);
            }
            self.glint(x + 9., y - 12., 7., tint(ICE, PEARL, d.mid));
            let fade = rise(age * 2.);
            for q in &mut self.0[first..] {
                q.color[3] = (q.color[3] as f32 * fade) as u8;
            }
        }
    }

    // Instead of looping around the painted disk, each convoy grazes the
    // upper accretion arc and falls through the horizon. A pair of panel
    // wings peels away from the tug as the gravity gradient rises.
    fn gravity_well(&mut self, beat: Beat) {
        let t = beat.position;
        let d = beat.dynamics;
        let storm = phrase(t, 48., 64.) + phrase(t, 80., 144.) + phrase(t, 160., 188.);
        let jet = phrase(t, 16., 204.);
        for i in 0..9 {
            let scale = if i < 5 { 1. } else { storm };
            if scale < 0.04 {
                continue;
            }
            let f = i as f32;
            let period = if i == 0 {
                20.
            } else {
                9. + (i % 4) as f32 * 2.
            };
            let cycle = t / period + f * 0.391;
            let age = cycle.rem_euclid(1.);
            let side = if (cycle.floor() as i32 + i) % 2 == 0 {
                1.
            } else {
                -1.
            };
            let at = |u: f32| {
                let angle = u * 2.26 + f * 0.15;
                let rad = 1. - u * u;
                [
                    px(643. + side * rad * (692. - u * 228.) * angle.cos()),
                    px(340.
                        - rad * (88. + (169. + 27. * f.sin()) * angle.sin())
                        - 32. * side * rad * angle.cos()),
                ]
            };
            let [x, y] = at(age);
            let first = self.0.len();
            for j in 0..11 {
                let (a, b) = (age - 0.01 * j as f32, age - 0.01 * (j + 1) as f32);
                self.rod(
                    at(a),
                    at(b),
                    2. + (11 - j) as f32 * 0.35,
                    if i % 2 == 0 { 0xe58c56 } else { 0x968aff },
                );
                self.0.last_mut().unwrap().color[3] =
                    ((11 - j) as f32 * 14. * (0.5 + 0.5 * d.treble)) as u8;
            }
            let size = (1. - rise((age - 0.72) * 3.65) * 0.88) * scale;
            if i == 0 {
                let spin = side * (age * 6. + age.powi(6) * 10.);
                let (s, c) = spin.sin_cos();
                let shear = rise((age - 0.43) * 2.6);
                let at = |u: f32, v: f32| [x + size * (u * c - v * s), y + size * (u * s + v * c)];
                for k in [-1., 1.] {
                    let off = k * (28. + 42. * shear);
                    self.rod(at(k * 8., 0.), at(k * 22., 0.), 5. * size, 0xa87f73);
                    self.rod(at(off - 12., 0.), at(off + 12., 0.), 32. * size, 0x271e42);
                    for m in [-1., 0., 1.] {
                        let u = off + m * 8.;
                        self.rod(at(u, -13.), at(u, 13.), 6. * size, 0x5164a5);
                        self.rod(at(u, -12.), at(u, -6.), 6. * size, 0x9dd0e1);
                    }
                    let p = at(off, k * 14.);
                    self.glint(p[0], p[1], (6. + 14. * shear) * size, SUN);
                }
                self.rod(at(0., -21.), at(0., 21.), 22. * size, 0x271e42);
                self.rod(at(0., -17.), at(0., 15.), 16. * size, 0xb16d4d);
                self.rod(at(-4., -16.), at(-4., 12.), 5. * size, SUN);
                self.rod(at(-10., 0.), at(10., 0.), 7. * size, 0x362843);
                self.glint(x, y, 12., tint(ICE, PEARL, d.mid));
            } else {
                self.light([x, y, 68. * size, 68. * size], SUN, age);
                self.cinder(
                    x,
                    y,
                    (18. + (i % 3) as f32 * 10.) * size,
                    t * 0.6 + f,
                    age > 0.62,
                );
            }
            let fade = scale * rise(age * 7.) * rise((1. - age) * 7.);
            for q in &mut self.0[first..] {
                q.color[3] = (q.color[3] as f32 * fade) as u8;
            }
        }
        // Blue, braided polar jets emerge from behind the dark horizon.
        for side in [-1., 1.] {
            for j in 0..38 {
                let u = (j as f32 + (t * 8.).fract()) / 38.;
                let wave = side * (8. + u * 40.) * (t * 1.27 - u * 10.).sin();
                let x = px(628. - 33. * u + wave);
                let y = px(250. - u * (154. + 94. * jet));
                let w = 2. + px((1. - u) * 12.);
                self.shape(
                    [x, y, w, 8.],
                    if side < 0. {
                        ICE
                    } else {
                        tint(0xc7a1ff, ICE, d.mid * 0.7)
                    },
                    0.,
                )
                .color[3] = (205. * (1. - u) * (0.37 + 0.63 * jet)) as u8;
                if j % 6 == 0 {
                    self.light(
                        [x, y, w * 4., w * 5.],
                        ICE,
                        (0.25 + 0.65 * d.bass) * (1. - u),
                    );
                }
            }
        }
    }

    // The jaw's molten core at (640,424) throws paired fans of burning
    // fragments up past the teeth. The drops lift the core out of its socket.
    fn core_eruption(&mut self, beat: Beat) {
        let t = beat.position;
        let d = beat.dynamics;
        let cold = phrase(t, 14., 30.)
            + phrase(t, 64., 96.)
            + phrase(t, 176., 184.)
            + phrase(t, 256., 278.)
            + phrase(t, 312., 320.);
        let lift = phrase(t, 30., 64.) + phrase(t, 96., 128.) + phrase(t, 278., 312.);
        let eruption = phrase(t, 128., 176.) + phrase(t, 184., 256.) + phrase(t, 320., 376.);
        let finale = phrase(t, 320., 400.);
        let hot = tint(if cold > 0.5 { ICE } else { SUN }, PEARL, d.mid * 0.38);
        let tail = if cold > 0.5 { 0x477ee8 } else { EMBER };
        let energy = 0.31 + 0.29 * lift + 0.49 * eruption + 0.18 * finale + 0.14 * d.peak;
        let height = px(85. + 89. * energy + 64. * eruption + 17. * (t * TAU / 8.).sin());
        let cx = 640.;
        let cy = 424. - height;
        for side in [-1., 1.] {
            // Cooling tubes overlap the painted vertical piston housings.
            for j in 0..15 {
                let u = j as f32 / 15.;
                let wave = (1. - (u - t * 0.25 + side * 0.125).rem_euclid(1.)).powi(3);
                let y = px(292. - u * 238.);
                let x = cx + side * 253.;
                self.shape([x, y, 16., 10.], hot, 0.).color[3] = (180. * wave) as u8;
                self.light([x, y, 78., 40.], tail, wave * d.bass);
            }
            // An arcing prominence bends from the core toward the crown.
            for j in 0..25 {
                let f = j as f32 / 24.;
                let dx = (f * TAU * 0.5).sin() * 34. * (f * 8. - t * 1.1).cos();
                let x = px(cx + side * dx);
                let y = px(423. - f * height);
                let width = px(20. * (1. - 0.49 * f));
                self.rect(x, y, width, 14., tail);
                self.rect(x, y, width * 0.5, 12., hot);
            }
        }
        let r = px(19. + energy * 18.);
        self.light([cx, cy, 6. * r, 6. * r], tail, 0.52 + 0.24 * d.bass);
        for (scale, tint) in [(1.22, 0x651c38), (1.06, tail), (0.87, hot), (0.52, PEARL)] {
            let size = px(scale * 2. * r);
            self.glyph(
                [cx, cy, size, size],
                tint,
                [0x3c, 0x7e, 0xff, 0xff, 0xff, 0xff, 0x7e, 0x3c],
            );
        }
        self.glint(cx, cy, r, tint(0xffdb97, PEARL, d.hit));
        // The final downbeat throws the outer crust out in a single salvo.
        for i in 0..16 {
            let f = i as f32;
            let (s, c) = (f * TAU / 16. + t * 0.25).sin_cos();
            let detach = rise((t - 375.) / 8.);
            let rr =
                r + 7. + 8. * (1. + (t * 1.5 + f * 2.).cos()) + detach * (156. + 84. * f.cos());
            let x = px(cx + rr * c);
            let y = px(cy + rr * s);
            if y > 394. || (y > 344. && !(576. ..768.).contains(&x)) {
                continue;
            }
            let size = px(14. * (1. - 0.76 * detach));
            self.cinder(x, y, size, t * 0.8 + f, true);
        }
        // Stagger the showers so molten jets overlap while the music builds.
        for i in 0..14 {
            let side = if i % 2 == 0 { 1. } else { -1. };
            let f = (i / 2) as f32;
            let cycle = t / (5. + f * 0.6) + f * 0.42 + side * 0.11;
            let age = cycle.rem_euclid(1.);
            let span = (135. + 45. * f) * (0.72 + 0.38 * energy);
            let peak = 104. + (48. + 125. * energy) * (0.8 + 0.2 * (cycle.floor() + f).sin());
            let at = |u: f32| {
                [
                    px(cx + side * (32. + span * u)),
                    px(364. - 4. * peak * u * (1. - u)),
                ]
            };
            let [x, y] = at(age);
            let spread = if f >= 4. {
                rise((energy - 0.45) * 5.)
            } else {
                1.
            };
            if y > 328. || spread == 0. {
                continue;
            }
            let size = px(9. + (1. + (f * 1.3).cos()) * 6.);
            let first = self.0.len();
            for j in (0..9).rev() {
                let u = j as f32 / 9.;
                let [x, y] = at((age - u * (0.08 + 0.06 * energy)).max(0.));
                let w = px((1. - u) * size).max(2.);
                self.rect(x, y, w, w, if j > 3 { tail } else { hot });
            }
            self.light([x, y, size * 4., size * 4.], tail, 0.43 + 0.33 * d.treble);
            self.cinder(x, y, size, side * (t + f), true);
            let fade = rise((328. - y) / 45.) * spread;
            for q in &mut self.0[first..] {
                q.color[3] = (q.color[3] as f32 * fade) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Dynamics;

    fn music(position: f32) -> Beat {
        Beat {
            position,
            available: true,
            dynamics: Dynamics {
                bass: 1.,
                mid: 1.,
                treble: 1.,
                hit: 1.,
                peak: 1.,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn orbit_stays_inside_the_quad_budget_through_all_four_recordings() {
        let mut batch = Batch::default();
        for bay in 7..=10 {
            for step in 0..3240 {
                batch.0.clear();
                let t = step as f32 / 8.;
                batch.orbit(bay, music(t));
                assert!(
                    batch.0.len() <= 450,
                    "bay {bay} beat {t}: {} quads",
                    batch.0.len()
                );
                for shape in &batch.0 {
                    let [x, y, w, h] = shape.rect;
                    assert!(x.is_finite() && y.is_finite() && w > 0. && h > 0.);
                    assert!(x < 790. || y <= 368., "bay {bay} beat {t}: {x} {y}");
                }
            }
        }
    }

    #[test]
    fn orbit_tracks_the_recording_and_independent_instruments() {
        let render = |bay, beat| {
            let mut batch = Batch::default();
            batch.orbit(bay, beat);
            batch
                .0
                .into_iter()
                .map(|s| (s.rect, s.color, s.style, s.glyph))
                .collect::<Vec<_>>()
        };
        assert!(render(6, music(124.)).is_empty());
        for (bay, t) in [(7, 168.), (8, 150.), (9, 84.), (10, 328.)] {
            assert!(render(bay, Beat::default()).is_empty());
            let scene = render(bay, music(t));
            assert_eq!(scene, render(bay, music(t)));
            assert_ne!(scene, render(bay, music(t + 16.)));
            for band in 0..3 {
                let mut b = music(t);
                match band {
                    0 => b.dynamics.bass = 0.,
                    1 => b.dynamics.mid = 0.,
                    _ => b.dynamics.treble = 0.,
                }
                assert_ne!(scene, render(bay, b), "bay {bay} band {band}");
            }
        }
    }
}
