// The 4K master is painted once at atlas upload. All measurements below are
// in 40-unit game cells. Curved edges, enamel wear and seams resolve at 3x.
use super::super::tint;
use super::{cells, LEFT, TEXELS, WIDTH};
use std::f32::consts::TAU;

const S: i32 = TEXELS as i32 / 40;
const W: i32 = 160 * S;
const H: i32 = 80 * S;
const INK: u32 = 0x110f24;
const IRON: u32 = 0x3c3854;
const STEEL: u32 = 0x99a7bd;
const MILK: u32 = 0xfff0cd;
const BRASS: u32 = 0xf3a43f;
const LENS: u32 = 0x16345a;

struct Paint {
    dots: Vec<u32>,
    mirror: bool,
}

// Hull, trim, signal and deep shadow. Keep a separate value range for each
// part even in monochrome so the face still reads at belt scale.
const PAINTS: [[u32; 4]; 9] = [
    [0x167988, 0xe6803e, 0x7dffdf, 0x283753],
    [0xbb4725, 0xfcc24c, 0xffefac, 0x324661],
    [0x983975, 0x36cce2, 0xffeca3, 0x473361],
    [0x7b3740, 0xf17726, 0xffdf61, 0x393344],
    [0x3f78ba, 0x60e1d6, 0xeaffff, 0x454284],
    [0x137065, 0x9acd47, 0x88fff3, 0x253848],
    [0xc4c5dc, 0xe25a36, 0x67e6ff, 0x414873],
    [0x6445a7, 0xf48ba9, 0x86e8ff, 0x28275d],
    [0x8b2828, 0xe79435, 0xffef77, 0x412339],
];

impl Paint {
    fn dot(&mut self, x: i32, y: i32, c: u32) {
        if (0..W).contains(&x) && (0..H).contains(&y) {
            self.dots[(y * W + x) as usize] = c;
        }
    }
    // Rounded and clipped corners, with a directional bevel, inset
    // shadow, brushed midtones and a narrow reflected edge below.
    fn panel(&mut self, rect: [i32; 4], radius: i32, bevel: i32, ink: u32) {
        let [x, y, w, h] = rect.map(|v| v * S);
        let r = (radius * S).min(w / 2).min(h / 2);
        for v in 0..h {
            let b = v.min(h - 1 - v);
            let face = if bevel == 0 {
                ink
            } else {
                let depth = v * 16 / h;
                match depth {
                    0..=2 => tint(ink, MILK, 0.15),
                    3 => tint(ink, MILK, 0.32),
                    4..=7 => ink,
                    8..=11 => tint(ink, INK, 0.17),
                    12..=14 => tint(ink, INK, 0.39),
                    _ => tint(ink, INK, 0.22),
                }
            };
            for u in 0..w {
                let a = u.min(w - 1 - u);
                let edge = if a < r && b < r {
                    r - (((a - r).pow(2) + (b - r).pow(2)) as f32).sqrt().round() as i32
                } else {
                    a.min(b)
                };
                if edge < 0 {
                    continue;
                }
                let lit = if b <= a { v < h / 2 } else { u < w / 2 };
                let c = if bevel == 0 {
                    ink
                } else if edge < bevel * S / 2 {
                    INK
                } else if edge < bevel * S {
                    if lit {
                        tint(ink, MILK, 0.64)
                    } else {
                        tint(ink, INK, 0.64)
                    }
                } else if edge < bevel * S + 2 && !lit {
                    tint(ink, MILK, 0.23)
                } else {
                    face
                };
                self.dot(u + x, v + y, c);
            }
        }
    }
    fn plate(&mut self, rect: [i32; 4], c: u32) {
        self.panel(rect, 5, 2, c);
    }
    fn bar(&mut self, rect: [i32; 4], c: u32) {
        self.panel(rect, 0, 0, c);
    }
    fn disk(&mut self, x: i32, y: i32, r: i32, c: u32) {
        self.panel([x - r, y - r, 2 * r, 2 * r], r, 0, c);
    }
    fn line(&mut self, [x, y]: [i32; 2], [u, v]: [i32; 2], width: i32, c: u32) {
        let n = ((u - x).abs().max((v - y).abs()) * S).max(1);
        let r = width * S / 2;
        for j in 0..=n {
            let a = x * S + j * (u - x) * S / n;
            let b = y * S + j * (v - y) * S / n;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dy * dy <= r * r {
                        self.dot(a + dx, b + dy, c);
                    }
                }
            }
        }
    }
    fn ring(&mut self, x: i32, y: i32, r: i32, c: u32, glass: u32) {
        self.panel([x - r, y - r, 2 * r, 2 * r], r, 2, c);
        let inner = (r * 3 / 4).min(r - 3);
        self.disk(x, y, inner, INK);
        self.disk(x, y, inner - 2, glass);
        self.disk(x - r / 4, y - r / 4, (r / 7).max(1), MILK);
    }
    fn bolts(&mut self, x: i32, y: i32, r: i32, n: i32, c: u32) {
        for i in 0..n {
            let (s, k) = (TAU * i as f32 / n as f32).sin_cos();
            let a = x + (r as f32 * k).round() as i32;
            let b = y + (r as f32 * s).round() as i32;
            self.disk(a, b, 2, INK);
            self.disk(a, b - 1, 1, c);
        }
    }
    fn grille(&mut self, x: i32, y: i32, n: i32, h: i32, c: u32) {
        self.plate([x, y, n * 5 + 6, h], IRON);
        for j in 0..n {
            self.bar([x + 4 + j * 5, y + 3, 3, h - 6], INK);
            self.bar([x + 4 + j * 5, y + 4, 2, h - 9], c);
        }
    }
    fn hub(&mut self, x: i32, y: i32, r: i32, c: u32) {
        self.ring(x, y, r, IRON, STEEL);
        self.disk(x, y, r / 2, INK);
        self.disk(x, y, r / 3, c);
        self.bar([x - 2, y - 2, 3, 2], MILK);
    }
    fn wheel(&mut self, x: i32, y: i32, r: i32, c: u32) {
        self.ring(x, y, r, STEEL, INK);
        for i in 0..8 {
            let (s, k) = (TAU * i as f32 / 8.).sin_cos();
            let at = |q: f32| [x + (q * k) as i32, y + (q * s) as i32];
            self.line(at(0.), at(r as f32 * 0.65), 2, c);
        }
        self.hub(x, y, r / 3 + 2, BRASS);
    }
    fn window(&mut self, rect: [i32; 4], c: u32) {
        let [x, y, w, h] = rect;
        self.panel(rect, 4, 1, INK);
        self.panel([x + 3, y + 3, w - 6, h - 6], 2, 0, tint(LENS, c, 0.27));
        self.bar([x + 4, y + 4, w - 8, 2], c);
        self.bar([x + 4, y + h - 6, w - 8, 2], LENS);
        self.line([x + 5, y + h / 2], [x + w.min(h) / 2, y + 5], 2, MILK);
    }
    fn turbine(&mut self, x: i32, y: i32, r: i32, c: u32, d: u32) {
        self.ring(x, y, r, c, INK);
        for i in 0..10 {
            let angle = TAU * i as f32 / 10.;
            let at = |t: f32, l: f32| {
                [
                    x + ((t + angle).cos() * l * r as f32).round() as i32,
                    y + ((t + angle).sin() * l * r as f32).round() as i32,
                ]
            };
            self.line(at(0., 0.26), at(0.48, 0.58), r / 6, d);
            self.line(at(0., 0.21), at(0.4, 0.61), 2, MILK);
        }
        self.hub(x, y, r / 3, d);
    }
    fn tank(&mut self, rect: [i32; 4], c: u32, band: u32) {
        let [x, y, w, h] = rect;
        self.panel(rect, h / 2, 3, c);
        for a in [x + h / 2, x + w - h / 2 - 6] {
            self.plate([a, y, 7, h], band);
        }
    }
    // Rounded housings are contiguous across the joints. No outlines run
    // down internal cell boundaries until the simulation severs a joint.
    fn finish(&self, out: &mut [u8], shape: u8) {
        let cells = cells(shape);
        let mut state = 0x7ff14329u32;
        let get = |x: i32, y: i32| {
            if (0..W).contains(&x) && (0..H).contains(&y) {
                self.dots[(y * W + x) as usize]
            } else {
                0
            }
        };
        for [i, j] in cells {
            for dy in 0..TEXELS {
                let y = (dy + j as u32 * TEXELS) as i32;
                for dx in 0..TEXELS {
                    let col = (dx + i as u32 * TEXELS) as i32;
                    let x = if self.mirror { 120 * S - 1 - col } else { col };
                    let mut c = get(x, y);
                    if c == 0 {
                        continue;
                    }
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    let hash = state >> 24;
                    let rim = |r| {
                        [get(x - r, y), get(x + r, y), get(x, y - r), get(x, y + r)].contains(&0)
                    };
                    if rim(3) {
                        c = INK;
                    } else if rim(6) {
                        c = tint(c, 0xbdefff, 0.69);
                    } else if hash > 252 && c != INK {
                        c = tint(c, MILK, 0.34);
                    } else {
                        let scratch = ((x + 2 * y).rem_euclid(139) < 2 && hash > 80) || hash < 5;
                        c = tint(
                            c,
                            INK,
                            if scratch {
                                0.42
                            } else {
                                (hash % 25) as f32 / 300.
                            },
                        );
                    }
                    let offset = ((y as u32 * WIDTH + LEFT[shape as usize] * TEXELS + col as u32)
                        * 4) as usize;
                    let [_, r, g, b] = c.to_be_bytes();
                    out[offset..offset + 4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
    }
    fn square(&mut self, bay: u8, [h, t, g, d]: [u32; 4]) {
        self.panel(
            [1, 1, 78, 78],
            if matches!(bay, 2 | 8 | 9) { 19 } else { 10 },
            3,
            h,
        );
        for x in [9, 71] {
            for y in [10, 70] {
                self.hub(x, y, 6, t);
            }
        }
        match bay {
            2 => {
                // Bathysphere with a little fish behind the glass
                self.ring(40, 40, 38, BRASS, LENS);
                self.bolts(40, 40, 32, 12, MILK);
                self.disk(40, 39, 23, 0x137c91);
                self.disk(40, 44, 18, 0x184263);
                self.line([27, 31], [34, 25], 4, g);
                self.panel([33, 39, 20, 11], 5, 0, t);
                self.line([35, 44], [28, 39], 4, BRASS);
                self.line([35, 44], [28, 49], 4, BRASS);
                self.disk(48, 43, 2, INK);
                self.disk(54, 35, 3, g);
            }
            3 => {
                // Face of a diesel locomotive
                self.plate([6, 5, 68, 60], h);
                self.window([9, 11, 30, 25], g);
                self.window([41, 11, 30, 25], g);
                self.bar([9, 38, 62, 6], t);
                self.grille(17, 50, 8, 26, STEEL);
                for x in [15, 65] {
                    self.ring(x, 48, 10, BRASS, g);
                }
                self.bar([5, 64, 70, 4], INK);
                self.plate([29, 60, 22, 17], d);
            }
            4 => {
                // Robot inspection head
                self.plate([6, 5, 68, 65], t);
                self.window([10, 12, 60, 36], g);
                for x in [25, 55] {
                    self.bar([x - 5, 21, 10, 19], INK);
                    self.bar([x - 3, 22, 6, 12], g);
                    self.bar([x - 2, 22, 4, 5], MILK);
                }
                self.grille(17, 51, 8, 24, h);
                for x in [0, 68] {
                    self.plate([x, 25, 12, 31], h);
                }
            }
            5 => {
                // Firebox
                self.plate([6, 5, 68, 59], d);
                self.panel([11, 10, 58, 48], 14, 3, t);
                for i in 0..9 {
                    let y = 20 + (i * 17) % 21;
                    self.bar([17 + 5 * i, y, 7, 52 - y], 0xca3922);
                    self.bar([18 + 5 * i, y + 6, 4, 49 - y], g);
                }
                for i in 0..5 {
                    self.plate([17 + i * 10, 12, 6, 45], IRON);
                }
                self.plate([12, 59, 56, 14], IRON);
                self.bar([25, 63, 30, 4], t);
            }
            6 => {
                // Frozen specimen case
                self.window([8, 7, 64, 66], t);
                for i in 0..6 {
                    let (s, c) = (TAU * i as f32 / 6.).sin_cos();
                    let p = |r: f32, a: f32| {
                        [
                            40 + (c * r - s * a).round() as i32,
                            40 + (s * r + c * a).round() as i32,
                        ]
                    };
                    self.line([40, 40], p(23., 0.), 3, g);
                    for side in [-7., 7.] {
                        self.line(p(12., 0.), p(18., side), 3, t);
                    }
                }
                self.ring(40, 40, 9, h, g);
            }
            7 => {
                self.turbine(40, 40, 37, t, g);
                self.bolts(40, 40, 32, 12, INK);
            }
            8 => {
                // EVA helmet
                self.panel([5, 1, 70, 77], 25, 3, h);
                self.panel([9, 9, 62, 48], 19, 3, INK);
                self.panel([15, 14, 50, 35], 14, 0, 0x9c3d32);
                self.panel([17, 15, 46, 26], 13, 0, BRASS);
                self.bar([20, 31, 40, 5], t);
                self.line([23, 27], [33, 19], 5, MILK);
                for x in [0, 67] {
                    self.plate([x, 23, 13, 31], t);
                }
                self.grille(22, 56, 6, 20, g);
            }
            9 => {
                // Containment lens
                self.ring(40, 40, 37, d, INK);
                self.bolts(40, 40, 32, 12, t);
                for j in 0..3 {
                    for k in 0..45 {
                        let angle = TAU * (j as f32 / 3. + k as f32 / 60.);
                        let r = 23. - k as f32 * 0.30;
                        self.disk(
                            40 + (angle.cos() * r) as i32,
                            40 + (angle.sin() * r) as i32,
                            2,
                            if k < 24 { g } else { t },
                        );
                    }
                }
                self.disk(40, 40, 10, INK);
            }
            _ => {
                // Interlocking shredder jaws
                self.window([6, 7, 68, 66], t);
                for i in 0..5 {
                    let x = 12 + i * 11;
                    for a in 0..5 {
                        self.bar([x + a, 17 + 4 * a, 10 - a * 2, 5], MILK);
                        self.bar([x + a + 3, 60 - 4 * a, 10 - a * 2, 5], BRASS);
                    }
                }
                self.plate([4, 5, 72, 15], t);
                self.plate([4, 59, 72, 15], h);
                for x in [21, 59] {
                    self.bar([x - 6, 10, 12, 4], INK);
                }
            }
        }
    }
    fn long(&mut self, bay: u8, [h, t, g, d]: [u32; 4]) {
        match bay {
            2 => {
                // Research sub
                self.tank([3, 2, 151, 36], t, h);
                self.plate([0, 3, 14, 33], STEEL);
                self.bar([32, 23, 95, 5], h);
                for x in [42, 68, 94, 120] {
                    self.ring(x, 18, 11, BRASS, LENS);
                    self.disk(x, 17, 4, g);
                }
            }
            3 => {
                // Passenger car
                self.plate([1, 1, 158, 32], h);
                self.bar([5, 22, 150, 5], t);
                for i in 0..7 {
                    self.window([6 + i * 21, 5, 20, 17], g);
                }
                for x in [17, 36, 124, 143] {
                    self.hub(x, 31, 9, d);
                }
            }
            4 => {
                // Powered conveyor
                self.plate([1, 1, 158, 38], h);
                self.panel([4, 4, 152, 32], 14, 3, d);
                for x in [20, 44, 68, 92, 116, 140] {
                    self.hub(x, 20, 12, t);
                }
                self.bar([18, 5, 124, 2], g);
            }
            5 => {
                // Ingot mould
                self.plate([1, 1, 158, 38], d);
                self.plate([5, 6, 150, 28], t);
                self.bar([12, 12, 136, 7], g);
                for x in [16, 48, 80, 112, 144] {
                    self.plate([x - 6, 0, 12, 40], IRON);
                }
            }
            6 => {
                // Ice organ
                self.plate([1, 1, 158, 38], h);
                for i in 0..11 {
                    self.plate([4 + 14 * i, 3, 12, 34], if i % 3 == 1 { g } else { t });
                    self.bar([7 + 14 * i, 10 + i % 4 * 4, 6, 7], LENS);
                }
            }
            7 => {
                // Glass battery
                self.tank([0, 1, 160, 38], d, t);
                self.window([31, 4, 98, 32], g);
                for i in 0..8 {
                    self.bar([36 + 11 * i, 9, 8, 22], if i < 6 { t } else { h });
                }
            }
            8 => {
                // Orbital booster
                self.tank([13, 1, 146, 38], h, t);
                self.plate([0, 2, 26, 36], d);
                self.grille(34, 7, 5, 25, g);
                self.bar([70, 10, 51, 7], 0x344387);
                self.bar([70, 19, 32, 4], t);
                self.ring(139, 19, 13, IRON, g);
            }
            9 => {
                // Telescope
                self.tank([0, 5, 153, 30], d, h);
                for i in 0..3 {
                    self.plate([2 + i * 34, 4 - i, 37, 32 + 2 * i], h);
                }
                self.plate([102, 1, 53, 38], t);
                self.plate([135, 1, 24, 38], d);
                self.panel([144, 5, 14, 30], 7, 2, g);
            }
            _ => {
                // Rack of crusher teeth
                self.plate([1, 1, 158, 32], h);
                for i in 0..8 {
                    self.plate([3 + i * 19, 12, 18, 27], STEEL);
                    self.bar([7 + i * 19, 24, 10, 10], IRON);
                }
                self.plate([1, 1, 158, 17], t);
                for x in [11, 40, 80, 120, 149] {
                    self.hub(x, 10, 6, h);
                }
            }
        }
    }
    fn tee(&mut self, bay: u8, [h, t, g, d]: [u32; 4]) {
        self.plate([42, 17, 36, 62], d);
        self.plate([46, 25, 28, 51], STEEL);
        self.plate([1, 2, 118, 36], t);
        match bay {
            2 => {
                // Mooring bollard wrapped in rope
                self.tank([0, 1, 120, 38], h, BRASS);
                for i in 0..6 {
                    self.line([43, 40 + i * 6], [76, 35 + i * 6], 5, BRASS);
                }
                self.ring(60, 19, 15, BRASS, LENS);
            }
            3 => {
                // Signal tree
                self.plate([3, 3, 114, 34], d);
                for (x, c) in [(24, 0xff6154), (60, BRASS), (96, 0x76efae)] {
                    self.ring(x, 20, 16, IRON, c);
                }
                self.grille(46, 42, 4, 33, h);
            }
            4 => {
                // Arc welder
                for x in [2, 77] {
                    self.grille(x, 2, 7, 36, h);
                }
                self.plate([44, 6, 32, 49], h);
                self.hub(60, 23, 13, t);
                self.plate([42, 49, 36, 20], t);
                self.bar([49, 69, 22, 5], g);
            }
            5 => {
                // Piston hammer
                self.plate([16, 1, 88, 38], IRON);
                self.grille(30, 8, 11, 24, t);
                for i in 0..4 {
                    self.plate([41, 40 + i * 9, 38, 10], h);
                }
            }
            6 => {
                // Refrigeration fan
                for x in [3, 81] {
                    self.grille(x, 4, 6, 32, g);
                }
                self.turbine(60, 20, 20, h, g);
                self.window([43, 39, 34, 39], g);
                self.bar([57, 46, 6, 20], g);
                self.disk(60, 65, 7, t);
            }
            7 => {
                // Induction coil
                self.tank([1, 2, 118, 36], IRON, t);
                for i in 0..7 {
                    self.plate([40, 5 + i * 10, 40, 11], if i % 2 == 0 { h } else { g });
                }
            }
            8 => {
                // Satellite with twin solar wings
                for x in [4, 80] {
                    self.window([x, 3, 36, 34], g);
                    for i in 1..4 {
                        self.bar([x + 8 * i, 7, 1, 26], STEEL);
                    }
                    self.bar([x + 3, 19, 30, 1], STEEL);
                }
                self.plate([41, 1, 38, 58], h);
                self.ring(60, 20, 16, IRON, LENS);
                self.plate([42, 59, 36, 19], t);
            }
            9 => {
                // Binocular probe
                self.plate([1, 1, 118, 38], d);
                for x in [22, 98] {
                    self.ring(x, 20, 19, h, g);
                }
                self.turbine(60, 36, 17, t, g);
                self.grille(47, 53, 4, 23, t);
            }
            _ => {
                for x in [4, 81] {
                    self.plate([x, 4, 35, 32], h);
                    self.hub(x + 17, 21, 12, BRASS);
                }
                self.plate([40, 1, 40, 53], d);
                self.grille(47, 5, 4, 40, g);
                self.plate([41, 54, 38, 25], t);
            }
        }
    }
    // Paired elbows and offset machines share a common bolt pattern. Work
    // left-handed, then mirror before lighting for the opposite footprint.
    fn elbow(&mut self, bay: u8, shape: u8, [h, t, g, d]: [u32; 4]) {
        self.mirror = matches!(shape, 3 | 6);
        let offset = shape < 5;
        let (a, b) = if offset { (60, 40) } else { (20, 0) };
        let end = if offset { 79 } else { 39 };
        let main = if self.mirror { h } else { t };
        let trim = if self.mirror { t } else { h };
        self.plate([a - 18, 3, 36, 73], d);
        self.plate([1, 1, end, 38], main);
        self.plate([b + 1, 41, 118 - b, 38], trim);
        if offset {
            // Continuous drive shaft, cast around both bends.
            for (w, c) in [(23, INK), (17, main), (9, trim), (3, g)] {
                for (from, to) in [
                    ([16, 20], [60, 20]),
                    ([60, 20], [60, 60]),
                    ([60, 60], [103, 60]),
                ] {
                    self.line(from, to, w, c);
                }
            }
        } else {
            self.plate([3, 3, 34, 70], main);
            self.bar([7, 11, 4, 53], MILK);
        }
        match bay {
            2 => {
                // Winch, deck crane, tug and diving boot
                if self.mirror {
                    self.wheel(20, 20, 19, BRASS);
                    self.plate([b + 2, 45, 116 - b, 28], h);
                    for i in 0..(4 - b / 40) {
                        self.ring(50 + 19 * i, 58, 9, BRASS, LENS);
                    }
                } else {
                    self.window([4, 5, 32, 30], g);
                    self.tank([b + 2, 42, 116 - b, 36], t, h);
                    self.wheel(95, 60, 17, g);
                }
            }
            3 => {
                // Locomotive cab and rail bogies
                self.window([4, 4, 32, 30], g);
                if self.mirror {
                    self.grille(47, 44, 13, 17, t);
                } else {
                    self.bar([b + 5, 47, 109 - b, 5], t);
                }
                let n = if offset { 3 } else { 4 };
                for i in 0..n {
                    self.wheel(104 - i * 26, 65, 14, main);
                }
                self.line([104, 66], [104 - (n - 1) * 26, 66], 3, MILK);
            }
            4 => {
                if self.mirror {
                    self.turbine(20, 20, 19, t, g);
                    self.grille(45, 45, 13, 30, h);
                } else {
                    self.grille(4, 4, 5, 32, t);
                    self.panel([b + 2, 43, 116 - b, 34], 14, 3, IRON);
                    for i in 0..(4 - b / 20) {
                        self.hub(100 - 26 * i, 60, 14, t);
                    }
                }
            }
            5 => {
                self.plate([4, 5, 31, 29], d);
                for i in 0..3 {
                    self.bar([9, 10 + i * 7, 21, 4], g);
                }
                if self.mirror {
                    self.grille(45, 44, 13, 32, t);
                } else {
                    self.plate([b + 4, 44, 109 - b, 32], d);
                    self.bar([b + 10, 50, 98 - b, 13], t);
                    self.bar([b + 10, 54, 98 - b, 4], g);
                    self.hub(99, 60, 16, h);
                    self.bar([b + 13, 67, 39, 5], h);
                }
            }
            6 => {
                if self.mirror {
                    self.turbine(20, 20, 18, h, g);
                    self.window([b + 4, 44, 112 - b, 31], g);
                    for i in 0..(6 - b / 10) {
                        self.line([53 + i * 10, 50], [46 + i * 10, 67], 3, t);
                    }
                } else {
                    self.ring(20, 20, 18, STEEL, g);
                    for i in 0..(6 - b / 20) {
                        self.plate(
                            [b + 5 + i * 17, 42, 17, 35],
                            if i % 2 == 0 { t } else { STEEL },
                        );
                    }
                }
            }
            7 => {
                if self.mirror {
                    self.ring(20, 20, 18, t, g);
                    self.tank([b + 1, 42, 118 - b, 36], d, t);
                    self.window([b + 18, 47, 84 - b, 25], g);
                    for i in 0..(5 - b / 20) {
                        self.bar([b + 28 + 12 * i, 55, 6, 12], t);
                    }
                } else {
                    self.grille(4, 4, 5, 32, g);
                    for x in [60, 100] {
                        self.turbine(x, 60, 19, h, t);
                    }
                }
            }
            8 => {
                self.window([5, 4, 30, 30], g);
                if self.mirror {
                    self.tank([b + 1, 44, 117 - b, 32], h, t);
                    self.ring(98, 60, 14, d, g);
                } else {
                    self.bar([b + 8, 46, 99 - b, 7], MILK);
                    for i in 0..(4 - b / 20) {
                        self.hub(103 - i * 27, 65, 14, STEEL);
                    }
                }
            }
            9 => {
                self.ring(20, 20, 19, main, d);
                self.disk(20, 20, 8, g);
                if self.mirror {
                    self.window([b + 3, 43, 114 - b, 34], t);
                    for i in 0..(11 - b / 8) {
                        self.line([b + 9 + i * 9, 66], [b + 19 + i * 9, 51], 3, g);
                    }
                } else {
                    self.turbine(98, 60, 20, t, g);
                    self.turbine(59, 60, 17, h, g);
                }
            }
            _ => {
                self.wheel(20, 20, 19, t);
                if self.mirror {
                    self.turbine(99, 60, 19, t, g);
                } else {
                    self.grille(45, 45, 13, 29, t);
                }
                for i in 0..4 {
                    self.plate([39 + i * 10, 41, 10, 32], STEEL);
                }
            }
        }
        if offset {
            self.hub(a, 20, 13, trim);
            self.bar([a - 10, 32, 20, 4], d);
            self.bar([a - 9, 39, 18, 3], MILK);
        } else {
            self.hub(a, 56, 15, trim);
            self.bar([6, 34, 28, 5], d);
            for x in [9, 31] {
                self.bar([x, 34, 2, 3], STEEL);
            }
        }
    }
}

pub(super) fn paint(out: &mut [u8]) {
    let mut p = Paint {
        dots: vec![0; (W * H) as usize],
        mirror: false,
    };
    for (row, inks) in PAINTS.into_iter().enumerate() {
        let bay = row as u8 + 2;
        for shape in 0..7 {
            p.dots.fill(0);
            p.mirror = false;
            match shape {
                0 => p.long(bay, inks),
                1 => p.square(bay, inks),
                2 => p.tee(bay, inks),
                _ => p.elbow(bay, shape, inks),
            }
            p.finish(&mut out[row * WIDTH as usize * H as usize * 4..], shape);
        }
    }
}

// The last five columns of the equipment strip fit 15 pairs of parts.
// Use the cargo brush at three texels per unit, including the bolt heads
// and broken highlights. Nothing here samples the gameplay random stream.
pub(super) fn paint_pistons(out: &mut [u8]) {
    use super::super::arc_jitter;
    let mut p = Paint {
        dots: vec![0; (W * H) as usize],
        mirror: false,
    };
    for id in 0..15 {
        p.dots.fill(0);
        let pick = |step, count| ((arc_jitter(id, step, 21) + 1.) * 0.5 * count as f32) as i32;
        let steel = [0x48445a, 0x424863, 0x514351, 0x394559][pick(1, 4) as usize];
        let trim = [0x776773, 0x686080, 0x84634e, 0x516984][pick(2, 4) as usize];
        let rod = 6 + pick(3, 3);
        p.bar([20 - rod, 4, rod * 2, 16], INK);
        p.bar([21 - rod, 5, rod * 2 - 2, 14], 0x59596d);
        p.bar([22 - rod, 6, 3, 13], 0x96909a);
        p.bar([23 - rod, 6, 1, 13], 0xc1aaa0);
        p.bar([16 + rod, 6, 2, 13], 0x343149);
        if id % 3 == 0 {
            p.bar([19, 5, 2, 14], INK);
            p.bar([22, 5, 1, 14], 0x887b82);
        }
        let cap = 13 + pick(4, 4);
        p.panel([20 - cap, 1, cap * 2, 6], 2, 1, steel);
        let collar = 10 + pick(5, 3);
        let neck = 10 + pick(6, 4);
        p.panel([20 - collar, neck, collar * 2, 4], 1, 1, trim);
        if id % 3 == 1 {
            p.bar([11, neck + 4, 18, 1], 0x43384a);
        }
        for x in [23 - cap, 17 + cap] {
            p.disk(x, 4, 1, INK);
        }

        // The lower half stays fixed as the ram slides behind its lip.
        let body = 12 + pick(7, 3);
        p.panel([20 - body, 21, 2 * body, 15], 3, 2, steel);
        p.panel([5, 20, 30, 4], 1, 1, trim);
        p.panel([4, 33, 32, 5], 2, 1, steel);
        for x in [10, 30] {
            match id / 5 {
                0 => {
                    for y in [26, 28, 30] {
                        p.bar([x - 2, y, 4, 1], INK);
                    }
                }
                1 => {
                    p.disk(x, 28, 2, INK);
                    p.disk(x, 28, 1, trim);
                }
                _ => {
                    p.bar([x - 1, 25, 2, 6], INK);
                    p.bar([x - 1, 25, 1, 5], trim);
                }
            }
        }
        p.panel([14, 25, 12, 6], 2, 0, INK);
        p.bar([16, 30, 8, 1], 0x575468);

        let ox = (16 + id % 5) * TEXELS;
        let oy = (id / 5) * TEXELS;
        for y in 0..TEXELS {
            for x in 0..TEXELS {
                let mut c = p.dots[(y as i32 * W + x as i32) as usize];
                if c == 0 {
                    continue;
                }
                let grain = arc_jitter(id, x, y);
                if (x + 2 * y + id * 17) % 71 < 2 && grain > -0.4 {
                    c = tint(c, INK, 0.47);
                } else if grain > 0.975 && c != INK {
                    c = tint(c, MILK, 0.21);
                } else {
                    c = tint(c, INK, 0.14 + grain * 0.1);
                }
                let i = (((oy + y) * WIDTH + ox + x) * 4) as usize;
                out[i..i + 4].copy_from_slice(&((c << 8) | 255).to_be_bytes());
            }
        }
    }
}
