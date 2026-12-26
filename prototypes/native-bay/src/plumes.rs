// Painted at two samples per world unit, then filtered with the cargo mips.
// A single flight cycle serves both sides of the palace.
use super::{Batch, FLIGHT_Y, WIDTH};
use std::f32::consts::TAU;

pub(super) const W: u32 = 312;
pub(super) const H: u32 = 216;
pub(super) const FRAMES: u32 = 32;
const ACROSS: u32 = 8;
const INK: u32 = 0x152450;
const INDIGO: u32 = 0x334186;
const BLUE: u32 = 0x236fa1;
const JADE: u32 = 0x22bfa6;
const SEA: u32 = 0x73fbe2;
const GOLD: u32 = 0xffbb50;
const IVORY: u32 = 0xfff1bc;
const ICE: u32 = 0xe1fcff;
type Point = [f32; 2];

pub(super) fn origin(frame: u32) -> [u32; 2] {
    [frame % ACROSS * W, frame / ACROSS * H]
}

impl Batch {
    pub(in crate::art) fn ice_bird(
        &mut self,
        x: f32,
        y: f32,
        side: f32,
        phase: f32,
        strength: f32,
    ) {
        let frame = (phase.rem_euclid(1.) * FRAMES as f32).round() as u32 % FRAMES;
        let [u, v] = origin(frame);
        // Hold the shoulder on its flight path through the entire stroke.
        self.sprite(
            [x - side * 18., y, W as f32 * 0.5, H as f32 * 0.5],
            [u, FLIGHT_Y + v, W, H],
            0.,
        );
        let q = self.0.last_mut().unwrap();
        q.style[0] = 13.;
        q.style[3] = side;
        q.color[3] = (strength * 255.) as u8;
    }
}

struct Brush<'a> {
    rgba: &'a mut [u8],
}

impl Brush<'_> {
    fn fill(&mut self, color: u32, points: &[Point]) {
        let [_, r, g, b] = color.to_be_bytes();
        let top = points
            .iter()
            .map(|p| (p[1] * 2.).floor() as u32)
            .min()
            .unwrap();
        let end = points
            .iter()
            .map(|p| (p[1] * 2.).ceil() as u32)
            .max()
            .unwrap();
        for y in top..end.min(H) {
            let sy = (y as f32 + 0.5) * 0.5;
            let mut cuts = [0u32; 32];
            let mut count = 0;
            let mut a = *points.last().unwrap();
            for &z in points {
                if (a[1] > sy) != (z[1] > sy) {
                    let x = a[0] + (z[0] - a[0]) * (sy - a[1]) / (z[1] - a[1]);
                    cuts[count] = (2. * x).round() as u32;
                    count += 1;
                }
                a = z;
            }
            cuts[..count].sort_unstable();
            for pair in cuts[..count].as_chunks::<2>().0 {
                for x in pair[0]..pair[1].min(W) {
                    let i = ((WIDTH * y + x) * 4) as usize;
                    self.rgba[i..i + 4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
    }

    fn oval(&mut self, c: u32, x: f32, y: f32, w: f32, h: f32) {
        let points: [Point; 24] = std::array::from_fn(|i| {
            let (s, k) = (i as f32 * TAU / 24.).sin_cos();
            [x + w * k, y + h * s]
        });
        self.fill(c, &points);
    }

    // The shaft bends independently of the vanes. A dark leading edge and
    // a fine pale barb remain visible where the primaries overlap.
    fn feather(&mut self, a: Point, z: Point, bend: f32, width: f32, c: u32, glint: u32) {
        let dx = z[0] - a[0];
        let dy = z[1] - a[1];
        let len = dx.hypot(dy).max(0.01);
        let at = |t: f32, offset: f32| {
            let arc = 4. * t * (1. - t);
            let d = arc * (bend + offset * (1.25 - t * 0.6)) / len;
            [a[0] + dx * t - dy * d, a[1] + dy * t + dx * d]
        };
        for (ink, l, r) in [
            (INK, -width - 1.3, width + 1.3),
            (c, -width, width),
            (glint, -0.85, 0.45),
        ] {
            let p: [Point; 24] = std::array::from_fn(|i| {
                if i <= 12 {
                    at(i as f32 / 12., l)
                } else {
                    at((24 - i) as f32 / 12., r)
                }
            });
            self.fill(ink, &p);
        }
    }

    fn wing(&mut self, phase: f32, near: bool) {
        let root = [96., 54.];
        // Elbow leads wrist, wrist leads tips. On recovery the primaries
        // fold back towards the tail before fanning out on the downstroke.
        let fold = (-phase.sin()).max(0.);
        let span = if near { 1. } else { 0.79 };
        let spread = if near { -1. } else { 1.06 };
        let elbow = [94. + spread * 7., 54. - span * 15. * (phase + 0.45).cos()];
        let wrist = [
            94. + spread * 16. - fold * 9.,
            53. - span * 25. * phase.cos(),
        ];
        let shade = if near { BLUE } else { INDIGO };
        let tip = |f: f32| {
            let sweep = (phase - 0.38 - f * 0.4).cos();
            [
                94. + spread * (30. + f * 31. + 4. * (f * TAU * 0.5).sin())
                    - fold * 12.
                    - f * 13. * (1. + spread),
                54. - span * (48. - f * f * 37. - (4. * TAU * f).cos()) * sweep + f * 3.,
            ]
        };
        self.fill(
            INK,
            &[
                root,
                elbow,
                wrist,
                tip(0.12),
                tip(0.62),
                tip(1.),
                [76., 55.],
            ],
        );
        for i in (0..9).rev() {
            let f = i as f32 / 8.;
            let start = [
                wrist[0] + (root[0] - wrist[0]) * f * 0.82,
                wrist[1] + (root[1] - wrist[1]) * f * 0.82,
            ];
            let t = tip(f);
            let edge = if i < 2 {
                IVORY
            } else if near {
                SEA
            } else {
                0x75c9ef
            };
            self.feather(start, t, spread * phase.cos() * 3., 4.8 - fold, shade, edge);
            let base = [
                root[0] + (elbow[0] - root[0]) * (1. - f),
                root[1] + (elbow[1] - root[1]) * (1. - f),
            ];
            let end = [
                base[0] + (t[0] - base[0]) * 0.68,
                base[1] + (t[1] - base[1]) * 0.68,
            ];
            self.feather(
                base,
                end,
                0.8,
                4.,
                if near { JADE } else { BLUE },
                if i == 0 { GOLD } else { ICE },
            );
        }
        self.feather([100., 55.], wrist, 2., 5., shade, IVORY);
        self.feather([104., 54.], [elbow[0] - 6., elbow[1]], 1., 4., JADE, SEA);
    }

    fn pose(&mut self, phase: f32) {
        self.wing(phase - 0.15, false);
        for (i, c) in [BLUE, JADE, INDIGO, GOLD, JADE].into_iter().enumerate() {
            let f = i as f32;
            let tip = [5. + f * 8., 56. + f * 7. + 7. * (phase - f * 0.42).sin()];
            self.feather(
                [91., 55.],
                tip,
                5. * (phase - f * 0.33 + 1.1).sin() - 3.,
                3.4,
                c,
                if i == 3 { IVORY } else { SEA },
            );
        }
        // Forked tail, white breast and a dark cheek stripe.
        self.fill(
            INK,
            &[
                [51., 52.],
                [85., 51.],
                [110., 42.],
                [122., 48.],
                [113., 62.],
                [100., 67.],
                [82., 64.],
            ],
        );
        self.oval(INK, 97., 55., 20., 12.);
        self.oval(BLUE, 97., 55., 18., 10.);
        self.oval(ICE, 101., 56., 14., 8.5);
        self.fill(
            JADE,
            &[
                [67., 53.],
                [101., 47.],
                [114., 44.],
                [111., 55.],
                [92., 60.],
            ],
        );
        self.feather([111., 53.], [85., 64.], -3., 2.8, BLUE, SEA);
        self.wing(phase, true);
        // Keep the gaze stable as the shoulders flex.
        let h = 47. + 0.9 * phase.sin();
        self.feather(
            [119., h - 3.],
            [91., h - 17. + 3. * phase.sin()],
            1.,
            3.1,
            JADE,
            ICE,
        );
        self.feather(
            [117., h - 5.],
            [100., h - 21. + 2. * phase.sin()],
            0.,
            2.1,
            GOLD,
            IVORY,
        );
        self.oval(INK, 116., h, 11.5, 10.5);
        self.oval(JADE, 116., h, 10., 9.);
        self.oval(ICE, 117., h + 2., 9., 6.);
        self.fill(
            INK,
            &[
                [106., h - 4.],
                [122., h - 3.],
                [126., h + 1.],
                [112., h + 3.],
                [101., h + 1.],
            ],
        );
        self.fill(
            SEA,
            &[
                [104., h - 5.],
                [116., h - 8.],
                [124., h - 5.],
                [114., h - 4.],
            ],
        );
        self.fill(INK, &[[123., h - 3.], [152., h + 1.], [123., h + 4.]]);
        self.fill(GOLD, &[[124., h - 1.5], [147., h + 1.], [124., h + 2.]]);
        self.fill(IVORY, &[[124., h - 1.5], [147., h + 1.], [124., h]]);
        self.oval(GOLD, 118., h, 3.8, 3.8);
        self.oval(INK, 118.5, h, 2.9, 3.);
        self.oval(ICE, 119.5, h - 1., 1.1, 1.1);
        self.feather([121., h + 5.], [99., h + 14.], -2., 2.3, GOLD, IVORY);
    }
}

pub(super) fn paint(out: &mut [u8]) {
    for i in 0..FRAMES {
        let [x, y] = origin(i);
        let rgba = &mut out[((x + y * WIDTH) * 4) as usize..];
        Brush { rgba }.pose(TAU * i as f32 / FRAMES as f32);
    }
}
