// The three industrial districts of locations.png. All choreography is a
// function of the device cursor, so a pause or skipped frame costs no events.
use super::{tint, Batch, Beat};
use std::f32::consts::TAU;

const IRON: u32 = 0x231732;
const VIOLET: u32 = 0x685080;
const CYAN: u32 = 0x66e9fc;
const PINK: u32 = 0xfa4d98;
const SUN: u32 = 0xffcc57;
const ICE: u32 = 0xceffff;
const FIRE: u32 = 0xff7325;
const LAVA: u32 = 0xbc3117;

fn px(x: f32) -> f32 {
    (x * 0.5).round() * 2.
}
fn pt(x: f32, y: f32) -> [f32; 2] {
    [px(x), px(y)]
}
fn rise(t: f32) -> f32 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}
fn passage(t: f32, a: f32, b: f32) -> f32 {
    rise((t - a) * 0.5) * rise((b - t) * 0.5)
}

// The high melody enters on bar 17 (25.88 s), eight bars after the
// rhythm section. Use the same beat index as the song's palette change.
const FOUNDRY_LEAD: f32 = 80.;
const METER: f32 = 5.;

pub(super) fn foundry_sides(t: f32) -> f32 {
    // Leave the central mouth singing through the break and the tail.
    rise((t - FOUNDRY_LEAD) / 0.32)
        * (1. - rise((t - 355.) / 5.) + rise((t - 395.) / 0.6))
        * (1. - rise((t - 475.) / 5.))
}

fn foundry_hits(t: f32) -> [f32; 2] {
    // Bass attacks at 1.05 and the bright answer at 3.95 in the source
    // grid. Hear three beats between them and two back to the kick.
    [1.05, 3.95].map(|hit| (1. - (t - hit).rem_euclid(METER) / 0.82).max(0.).powi(2))
}

impl Batch {
    pub(super) fn works(&mut self, bay: usize, beat: Beat) {
        if !beat.available {
            return;
        }
        match bay {
            4 => self.assembly_line(beat),
            5 => self.caldera(beat),
            6 => self.ice_choir(beat),
            _ => {}
        }
    }

    // The snare stops each carriage under a welding head. The line indexes
    // one whole chassis between stops. The two joints have fixed lengths,
    // solved from each moving torch back to the rail in traffic::gantry.
    fn assembly_line(&mut self, b: Beat) {
        let t = b.position;
        let d = b.dynamics;
        // Every section entrance from 34 onward is a stop, two beats
        // after a bar line. The final double shift adds a second weld.
        let cycle = (t - 2.).rem_euclid(4.);
        let advance = rise((cycle - 2.) / 2.);
        let shift = ((t - 2.) / 4.).floor() as i32;
        let rush = passage(t, 98., 154.) + passage(t, 194., 218.) + passage(t, 250., 322.);
        let paint = passage(t, 34., 154.) + passage(t, 162., 186.) + passage(t, 194., 322.);
        let charge = passage(t, 82., 100.) + passage(t, 162., 186.) + passage(t, 218., 226.);
        self.rect(560., 284., 580., 18., IRON);
        self.rect(560., 278., 580., 4., VIOLET);
        self.rect(560., 292., 580., 2., 0x9c417a);
        for i in 0..19 {
            let x = px(286. + (i as f32 + advance * 5.).rem_euclid(19.) * 30.4);
            self.rect(x, 284., 19., 6., 0x43365c);
            self.rect(
                x + 5.,
                284.,
                6.,
                6.,
                if (i + shift * 5).rem_euclid(5) == 0 {
                    SUN
                } else {
                    0xa85595
                },
            );
        }
        for i in -1..=3 {
            let x = px(408. + (i as f32 + advance) * 152.);
            if !(254.0..866.).contains(&x) {
                continue;
            }
            let k = self.0.len();
            let color = [PINK, CYAN, SUN, 0xb396ff][(i - shift).rem_euclid(4) as usize];
            let body = if x < 400. { VIOLET } else { color };
            let roof = px(244. - paint * 4.);
            // A low coupe, with a stepped glass roof and split rear deck.
            self.rect(x, 262., 98., 16., IRON);
            self.rect(x - 6., roof + 9., 48., 14., IRON);
            self.rect(x - 5., roof + 4., 34., 6., body);
            self.rect(x - 6., roof + 10., 38., 6., 0x4d6295);
            self.rect(x + 6., roof + 10., 6., 6., CYAN);
            self.rect(x, 256., 86., 8., body);
            self.rect(x + 44., 258., 12., 4., ICE);
            self.rect(x - 47., 260., 10., 4., PINK);
            self.rect(x + 2., 265., 42., 3., VIOLET);
            if rush > 0.4 {
                self.rod([x - 34., 254.], [x - 43., 244.], 4., IRON);
                self.rect(x - 43., 244., 22., 4., body);
            }
            for dx in [-30., 30.] {
                self.circle(x + dx, 266., 10., 0., IRON);
                self.circle(x + dx, 266., 6., 2., VIOLET);
                self.rect(x + dx, 266., 4., 4., body);
            }
            self.light([x + 46., 258., 56., 28.], color, 0.2 + 0.6 * d.bass);
            self.fade_from(k, rise((x - 254.) / 56.) * rise((866. - x) / 56.));
        }
        for side in [-1., 1.] {
            let ink = if side < 0. { CYAN } else { PINK };
            let stop = 560. + 152. * side;
            let stroke = (cycle + if side > 0. { 0.32 * (1. - rush) } else { 0. }).rem_euclid(4.);
            let dock = rise((2.24 - stroke) / 0.64) + rise((stroke - 3.25) / 0.75);
            let mount = pt(
                stop + side * (80. + 22. * charge + 18. * (t * TAU / 16.).sin()),
                148.,
            );
            let x = stop + side * (20. * (stroke * TAU / 4.).cos() + 34. * (1. - dock));
            let y = 244. - paint * 4. - 12. - (1. - dock) * 46.;
            let tip = pt(x, y);
            let dx = tip[0] - mount[0];
            let dy = tip[1] - mount[1];
            let dist = dx.hypot(dy);
            let bend = (78. * 78. - dist * dist * 0.25).max(0.).sqrt() / dist;
            let joint = pt(
                mount[0] + dx * 0.5 + side * dy * bend,
                mount[1] + dy * 0.5 - side * dx * bend,
            );
            self.rect(mount[0], 145., 74., 18., IRON);
            self.rect(mount[0], 140., 66., 4., VIOLET);
            for (a, z, w) in [(mount, joint, 21.), (joint, tip, 15.)] {
                self.rod(a, z, w + 5., IRON);
                self.rod(a, z, w, 0x584463);
                self.rod(a, z, w * 0.44, 0xb37660);
                self.rod(a, z, 2., SUN);
            }
            for [u, v] in [mount, joint, tip] {
                for (r, c) in [(14., IRON), (10., VIOLET), (8., IRON), (4., ink)] {
                    self.circle(u, v, r, 0., c);
                }
            }
            let [x, y] = tip;
            self.rect(x, y + 12., 6., 10., IRON);
            let arc = (1. - stroke.rem_euclid(1.)).powi(2) * (0.6 + d.treble * 0.4);
            if stroke < 1.8 && (stroke < 1. || rush + charge > 0.45) {
                self.light([x, y + 14., 105., 86.], ink, arc);
                self.rect(x, y + 13., 6., 6., ICE);
                for k in 0..10 {
                    let f = (stroke * 1.8 + k as f32 * 0.149).fract();
                    let vx = (k as f32 * 2.4).sin() * 46.;
                    let vy = 42. + (k * 13 % 31) as f32;
                    let at = |a: f32| pt(x + vx * a, y + 14. - vy * a + 65. * a * a);
                    self.rod(
                        at(f),
                        at((f - 0.13).max(0.)),
                        2.,
                        if k % 3 == 0 {
                            ink
                        } else {
                            tint(SUN, ICE, d.mid * 0.5)
                        },
                    );
                }
            }
        }
    }

    // A solo central vent, two answering sides and a quieter return
    // through the breakdown. Every path is evaluated at the device cursor.
    fn caldera(&mut self, b: Beat) {
        let t = b.position.max(0.);
        let d = b.dynamics;
        let bar = (t / METER).floor();
        let sides = foundry_sides(t);
        let [bass, snare] = foundry_hits(t);
        let opening = (1. - (t - FOUNDRY_LEAD).abs() / 1.1).max(0.);
        for (i, (x, y, offset)) in [(178., 210., 0.85), (1138., 210., 3.75), (648., 152., 0.)]
            .into_iter()
            .enumerate()
        {
            let c = i == 2;
            if !c && sides == 0. {
                continue;
            }
            let start = self.0.len();
            // Launch together on the first note. On the next bar, return
            // to the staggered bass and treble hits after the arcs finish.
            let unison = (FOUNDRY_LEAD..FOUNDRY_LEAD + METER).contains(&t);
            let age = if unison {
                t - FOUNDRY_LEAD
            } else {
                (t - offset).rem_euclid(METER)
            };
            let hit = t - age;
            let count = (hit / METER).floor() as i32;
            let furious = (FOUNDRY_LEAD..110.).contains(&hit)
                || (200.0..360.).contains(&hit)
                || (395.0..440.).contains(&hit);
            let breaking = (360.0..395.).contains(&hit) || (110.0..200.).contains(&hit);
            let accent = [bass, snare, opening.max(0.64 * bass + 0.39 * snare)][i];
            // Bass warms the vent. The bar determines the shape of the plume.
            let heat = if furious {
                1.
            } else if breaking {
                0.46
            } else if (40.0..480.).contains(&hit) {
                0.76
            } else {
                0.38
            };
            // Do not materialize an already airborne bomb on the first frame.
            let armed = c || (hit >= FOUNDRY_LEAD && !(360.0..395.).contains(&hit));
            let blast = if armed && hit >= 0. {
                rise(age / 0.24) * rise((2.65 - age) / 2.41)
            } else {
                0.
            };
            let blast = blast.max(opening * 0.83);
            let h = if c { 54. } else { 112. };
            let flame = h * blast * 0.62 * heat;
            self.light(
                [x, y, 184., 126.],
                FIRE,
                0.14 + 0.25 * d.bass + 0.24 * blast + 0.36 * accent,
            );
            for k in 0..9 {
                let p = (k as f32 * 0.257 + t * 0.27).fract();
                let size = px((10. + 40. * p) * (1.1 - 0.6 * p));
                let drift = (k as f32 * 2.4).sin();
                let u = px(x + drift * (12. + 20. * p) + 30. * p);
                let v = px(y - 14. - p * (65. + heat * h));
                let col = if p < 0.33 { 0x9c3b25 } else { 0x301b27 };
                self.shape([u, v, size, size * 0.84], col, 0.).color[3] = (124. * (1. - p)) as u8;
                let z = (k as f32 - 4.) / 4.;
                let len = px((12. + flame)
                    * (1. - z.abs() * 0.66)
                    * (0.85 + 0.055 * (t * 5. + k as f32).sin()));
                let foot = pt(x + z * 19., y + 5.);
                let tip = pt(x + z * (19. + blast * 22.), y - len);
                self.rod(
                    foot,
                    tip,
                    8.,
                    if k % 2 == 0 {
                        LAVA
                    } else {
                        tint(FIRE, SUN, d.bass * 0.65)
                    },
                );
                self.rod(foot, pt((foot[0] + tip[0]) * 0.5, y - len * 0.58), 4., SUN);
            }
            let n = if !armed || hit < 0. {
                0
            } else if c {
                4
            } else if furious {
                8
            } else {
                5
            };
            for k in 0..n {
                let seed = (count * 43 + k * 117 + i as i32 * 521).rem_euclid(991) as f32;
                let p = (age - (k % 3) as f32 * 0.13) / (3.45 + 0.6 * seed.sin());
                if !(0.0..1.).contains(&p) {
                    continue;
                }
                let dir = (k as f32 + 0.5) / n as f32 * 2. - 1.;
                let dx = dir * if c { 370. } else { 288. } * (0.65 + 0.35 * heat);
                let top = h * (0.62 + 0.88 * heat) * (0.76 + 0.20 * (seed * 11.).cos());
                let at = |q: f32| pt(x + dx * q, y - top * 4. * q * (1. - q) + q * q * 86.);
                let [u, v] = at(p);
                let start = self.0.len();
                let size = if k % 3 == 1 { 16. } else { 9. };
                self.rod(at((p - 0.12).max(0.)), [u, v], size * 0.53, LAVA);
                self.rod(at((p - 0.08).max(0.)), [u, v], size * 0.28, SUN);
                self.light([u, v, size * 4., size * 4.], FIRE, 0.48 + d.mid * 0.35);
                let angle = seed + p * 8.;
                let bit = |z: f32| pt(u + angle.cos() * z, v + angle.sin() * z);
                // Split the heavy bombs on the backbeat. The fragments
                // inherit the parent's velocity and fan away from its path.
                if k % 3 == 1 && p > 0.46 && !breaking {
                    for f in 0..4 {
                        let a = seed + f as f32 * TAU * 0.25;
                        let len = (p - 0.46) * (74. + 14. * f as f32);
                        let [x, y] = pt(u + a.cos() * len, v + a.sin() * len);
                        self.rect(x, y, 10., 8., 0x4c2124);
                        self.rect(x - 1., y + 1., 6., 4., if f % 2 == 0 { SUN } else { FIRE });
                    }
                } else {
                    self.rod(bit(-size * 0.6), bit(size * 0.6), size, 0x321824);
                    self.rod(bit(-size * 0.52), bit(size * 0.35), size * 0.65, FIRE);
                    self.rect(u + 2., v - 2., 4., 4., SUN);
                }
                self.fade_from(start, rise((1. - p) * 5.));
            }
            if !c {
                self.fade_from(start, sides);
            }
        }
        // The big entrances throw out a concentric shock front. The
        // central boiler vents on every bar, including the quiet coda.
        let big = [20., 40., 80., 110., 200., 360., 395., 440., 480.].contains(&(bar * 5.));
        let wave = t.rem_euclid(5.) / 5.;
        let power = if big { 1. } else { 0.36 + d.hit * 0.16 };
        for side in [-1., 1.] {
            for k in 0..13 {
                let f = k as f32 / 13.;
                let angle = f * 1.3;
                let [x, y] = pt(
                    648. + side * wave * 480. * angle.cos(),
                    152. + wave * 132. * angle.sin(),
                );
                let s = px(8. + wave * 12.);
                self.shape([x, y, s, 4.], SUN, 0.).color[3] = (220. * power * (1. - wave)) as u8;
                if big {
                    self.light([x, y, 76., 54.], FIRE, (1. - wave) * 0.52);
                }
            }
        }
        // Five fixed rivets on the pot. The brightness traces the long
        // group of three and the shorter reply without scaling the scenery.
        for k in 0..5 {
            let age = (t - 1. - k as f32).rem_euclid(METER);
            let strike = if k == 0 || k == 3 { 1. } else { 0.5 };
            let power = (1. - age / 1.45).max(0.).powi(2) * strike;
            let x = 672. + 18. * k as f32;
            self.rect(x, 374., 10., 4., tint(0x883626, SUN, power));
            self.light([x, 373., 32., 24.], SUN, 0.82 * power);
        }
        // High percussion skips along the rim of the actual pouring pot.
        for k in 0..16 {
            let p = (t * 0.53 + k as f32 / 16.).fract();
            let x = px(708. + (k as f32 * 2.4).cos() * p * 98.);
            let y = px(376. - p * (1. - p) * 108.);
            self.rect(x, y, 4., 6., tint(FIRE, SUN, d.treble));
        }
    }
    // The two birds trade phrases over the painted palace. Bass plays
    // the pipes, the skank drives the wings and cymbals light the plumes.
    fn ice_choir(&mut self, b: Beat) {
        let t = b.position;
        let d = b.dynamics;
        let chorus = passage(t, 128., 168.) + passage(t, 232., 264.) + passage(t, 296., 400.);
        let hush = passage(t, 202., 216.) + passage(t, 264., 288.) + rise((t - 400.) / 4.);
        let lift = passage(t, 128., 136.) + passage(t, 216., 232.) + passage(t, 288., 296.);
        let navy = 0x18355d;
        for (s, hue, lead, delay) in [
            (
                -1.,
                0x44ffc0,
                1. - rise((t - 72.) / 4.) + passage(t, 168., 202.),
                1.,
            ),
            (
                1.,
                0xff8470,
                passage(t, 72., 128.) + passage(t, 136., 168.),
                3.,
            ),
        ] {
            let accent = (t - delay) * TAU / 4.;
            let voice = (0.5 + 0.5 * accent.cos()).powi(3);
            for k in 0..9 {
                let i = k as f32;
                let note = (0.5 + 0.5 * (accent - i * 0.77).cos()).powi(3);
                let foot = px(272. + i * 7.);
                // Keep the pipe lengths legible. The running notes live in the enamel.
                let h = px(42. + (16. + 10. * chorus) * (1. + (i * 0.77).cos()) + 14. * lift);
                let x = 640. + s * (116. + 24. * i);
                let y = foot - h;
                let color = if k % 3 == 1 {
                    SUN
                } else if k % 3 == 2 {
                    CYAN
                } else {
                    hue
                };
                let color = tint(0x4782b3, color, 0.45 + note * (0.23 + 0.32 * d.bass));
                self.rect(x, foot - h / 2., 22., h, navy);
                self.rect(x, foot - h / 2., 18., h, 0x3874ad);
                self.rect(x - s * 5., foot - h / 2., 6., h, color);
                self.rect(x + s * 5., foot - h / 2., 2., h, CYAN);
                self.rect(x, y, 14., 12., color);
                self.rect(x, y - 8., 6., 10., ICE);
                self.rect(x, y + 8., 20., 4., ICE);
                self.rect(x, foot, 24., 6., navy);
                self.light([x, y, 64., 80.], color, note * (0.35 + 0.3 * d.bass));
            }
            let arc = (t * TAU / 32. + s * 0.6).cos();
            let x = 640. + s * (275. + arc * (87. + 38. * chorus) + 36. * lead);
            let y = 163. - 25. * lead - 23. * lift
                + 28. * hush
                + 18. * (t * TAU / 16.).sin()
                + 9. * voice;
            // Two beats per stroke. Stagger the replies and only change
            // the light with the groove, keeping the silhouette at one scale.
            let glow = voice * (0.18 + 0.22 * d.treble);
            self.light([x, y, 166., 102.], hue, 0.12 + glow);
            self.ice_bird(
                x,
                y,
                s,
                t * 0.5 + s * 0.19,
                0.8 + 0.09 * lead + 0.06 * chorus + 0.05 * d.mid - 0.13 * hush,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mix(position: f32) -> Beat {
        let mut b = Beat {
            available: true,
            position,
            ..Beat::default()
        };
        b.dynamics.bass = 1.;
        b.dynamics.mid = 1.;
        b.dynamics.treble = 1.;
        b.dynamics.hit = 1.;
        b
    }

    #[test]
    fn foundry_opens_solo_then_answers_three_beats_later() {
        let mouths = |t| {
            let mut batch = Batch::default();
            batch.works(5, mix(t));
            batch
                .0
                .iter()
                .filter(|q| q.rect[2..] == [184., 126.])
                .count()
        };
        assert_eq!(mouths(0.), 1);
        assert_eq!(mouths(40.5), 1); // The band enters before the lead.
        assert_eq!(mouths(79.99), 1);
        assert_eq!(mouths(80.5), 3);
        let mut lead = Batch::default();
        lead.works(5, mix(80.7));
        // Each rim must already be throwing incandescent fragments.
        for x in [178., 648., 1138.] {
            assert!(lead.0.iter().any(|q| (q.rect[0] - x).abs() < 100.
                && q.rect[1] < 150.
                && q.rect[2..] == [4., 4.]));
        }
        assert_eq!(mouths(365.), 1);
        assert_eq!(mouths(396.), 3);
        assert_eq!(mouths(485.), 1);
        for bar in 0..96 {
            let t = bar as f32 * 5.;
            let first = foundry_hits(t + 1.06);
            let reply = foundry_hits(t + 3.96);
            assert!(first[0] > 0.95 && first[1] == 0.);
            assert!(reply[0] == 0. && reply[1] > 0.95);
        }
    }

    #[test]
    fn district_frames_follow_the_cursor_and_ignore_other_bays() {
        let mut batch = Batch::default();
        batch.works(5, Beat::default());
        batch.works(3, mix(18.));
        batch.works(7, mix(80.));
        assert!(batch.0.is_empty());
        let frame = |bay, t| {
            let mut batch = Batch::default();
            batch.works(bay, mix(t));
            batch
                .0
                .into_iter()
                .map(|q| (q.rect, q.style, q.color))
                .collect::<Vec<_>>()
        };
        for (bay, a, z) in [(4, 18.15, 114.15), (5, 122.5, 202.5), (6, 208.5, 304.5)] {
            let sample = frame(bay, a);
            assert_ne!(sample, frame(bay, z));
            assert_eq!(sample, frame(bay, a));
        }
    }

    #[test]
    fn full_mix_stays_finite_and_within_the_district_budget() {
        let mut batch = Batch::default();
        for bay in 4..=6 {
            for i in 0..=4000 {
                batch.0.clear();
                let t = i as f32 / 8.;
                batch.works(bay, mix(t));
                assert!(
                    (1..=450).contains(&batch.0.len()),
                    "bay {bay} beat {t}: {} quads",
                    batch.0.len()
                );
                assert!(batch.0.iter().all(|q| q
                    .rect
                    .into_iter()
                    .chain(q.style)
                    .all(f32::is_finite)));
            }
        }
    }
}
