// The original cannon.ts targets flight segments, including when the muzzle
// itself has moved past a close target. Angles here are positive upward.
use super::Sim;
#[cfg(test)]
use std::f64::consts::FRAC_PI_3 as CONE;

pub fn special_cells(shape: u8, size: u8) -> Vec<[f32; 2]> {
    if size == 2 {
        return vec![[0., 0.], [1., 0.]];
    }
    let cells = match shape {
        0 => [[0, 0], [1, 0], [2, 0], [3, 0], [3, 1]],
        1 => [[0, 0], [1, 0], [0, 1], [1, 1], [0, 2]],
        2 => [[0, 0], [1, 0], [2, 0], [1, 1], [1, 2]],
        3 => [[0, 0], [0, 1], [1, 1], [1, 2], [2, 2]],
        4 => [[0, 0], [1, 0], [1, 1], [1, 2], [2, 2]],
        5 => [[1, 0], [1, 1], [1, 2], [0, 3], [1, 3]],
        _ => [[0, 0], [0, 1], [0, 2], [0, 3], [1, 3]],
    };
    cells
        .into_iter()
        .map(|[x, y]| [x as f32, y as f32])
        .collect()
}

#[cfg(test)]
struct Target {
    x: f64,
    y: f64,
    min: f64,
    max: f64,
    gravity: f64,
    wind: f64,
}
#[cfg(test)]
impl Target {
    fn probe(&self, angle: f64, power: f64) -> (f64, f64) {
        let (s, c) = angle.sin_cos();
        let (mut x, mut y) = (150. + 64. * c, 288. - 64. * s);
        let (mut vx, mut vy) = (power * c, -power * s);
        let mut miss = f64::INFINITY;
        let mut drop = f64::INFINITY;
        for _ in 0..140 {
            vx = (vx + self.wind) * 0.988;
            vy = (vy + self.gravity) * 0.988;
            let (dx, dy) = (self.x - x, self.y - y);
            let len = vx * vx + vy * vy;
            let t = if len == 0. {
                0.
            } else {
                ((dx * vx + dy * vy) / len).clamp(0., 1.)
            };
            miss = miss.min((dx - vx * t).powi(2) + (dy - vy * t).powi(2));
            if drop.is_infinite() && dx >= 0. && dx <= vx {
                drop = vy * (if vx > 0. { dx / vx } else { 0. }) - dy;
            }
            x += vx;
            y += vy;
            if !(0.0..=1280.).contains(&x) || y > 720. {
                break;
            }
        }
        (drop, miss.sqrt())
    }
    fn power(&self, a: f64) -> (f64, f64) {
        let (mut low, mut high) = (self.min, self.max);
        let (drop, miss) = self.probe(a, low);
        if drop <= 0. {
            return (low, miss);
        }
        let (drop, miss) = self.probe(a, high);
        if drop > 0. {
            return (high, miss);
        }
        for _ in 0..22 {
            let mid = (low + high) * 0.5;
            if self.probe(a, mid).0 > 0. {
                low = mid;
            } else {
                high = mid;
            }
        }
        (high, self.probe(a, high).1)
    }
    fn solve(&self, loft: f64) -> (f64, f64) {
        let step = 2. * CONE / 48.;
        let mut best = (0., f64::INFINITY);
        let mut near = (0., self.min, f64::INFINITY);
        for i in 0..49 {
            let a = -CONE + i as f64 * step;
            let (power, miss) = self.power(a);
            if miss <= 20. && power < best.1 {
                best = (a, power);
            }
            if miss < near.2 {
                near = (a, power, miss);
            }
        }
        if !best.1.is_finite() {
            return (near.0, near.1);
        }
        let cost = |angle: f64| {
            if angle.abs() > CONE {
                return f64::INFINITY;
            }
            let (p, d) = self.power(angle);
            if d <= 20. {
                p
            } else {
                f64::INFINITY
            }
        };
        let (mut lo, mut hi) = (best.0 - step, best.0 + step);
        for _ in 0..12 {
            let d = (hi - lo) / 3.;
            if cost(lo + d) <= cost(hi - d) {
                hi -= d;
            } else {
                lo += d;
            }
        }
        let a = (lo + hi) * 0.5;
        let power = cost(a);
        if power <= best.1 {
            best = (a, power);
        }
        if loft <= 0. {
            return best;
        }
        lo = best.0;
        hi = CONE;
        if cost(hi).is_finite() {
            lo = hi;
        } else {
            for _ in 0..12 {
                let mid = (lo + hi) * 0.5;
                if cost(mid).is_finite() {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
        }
        let a = best.0 + (lo - best.0) * loft.min(1.);
        let p = cost(a);
        if p.is_finite() {
            (a, p)
        } else {
            best
        }
    }
}

// cannon.ts keeps a full horizontal pull one cell inside the playfield.
// The fixed dead zone belongs to the thumb, even when the cannon moves.
const DRAG_MIN: f32 = 28.;
const DRAG_MAX: f32 = super::PIVOT[0] - super::CELL;

impl Sim {
    pub const MIN_FIRE_RATIO: f32 = 0.3;

    pub fn drag_for_power(ratio: f32) -> f32 {
        DRAG_MIN + (DRAG_MAX - DRAG_MIN) * ratio.clamp(0., 1.)
    }

    pub fn finished(&self) -> bool {
        self.over
    }
    pub fn pull(&mut self, dx: f32, dy: f32) -> f32 {
        let length = dx.hypot(dy);
        if length < 4. {
            return 0.;
        }
        self.aim_steps = None;
        self.angle = -dy
            .atan2(-dx)
            .clamp(-std::f32::consts::FRAC_PI_3, std::f32::consts::FRAC_PI_3);
        self.power = ((length - DRAG_MIN) / (DRAG_MAX - DRAG_MIN)).clamp(0., 1.);
        self.power
    }
    // Replay original recorded angles independently of the live pointer.
    #[cfg(test)]
    pub fn aim_at(&mut self, x: f32, y: f32, loft: f32) {
        let speed = f64::from(self.speed());
        let gravity = self
            .live
            .as_ref()
            .map_or(1., |l| f64::from(l.level.gravity));
        let target = Target {
            x: f64::from(x.max(278.)),
            y: f64::from(y),
            min: 9. * speed,
            max: 28. * speed,
            gravity: gravity * 0.0022 * (1000. / 60.) * (1000. / 60.),
            wind: f64::from(self.wind()) / 3600.,
        };
        let (angle, power) = target.solve(f64::from(loft));
        self.angle = -angle as f32;
        self.power = ((power - target.min) / (target.max - target.min)) as f32;
    }
}
#[test]
fn ports_game_aim_at_for_lobs_minimum_power_and_unreachable_targets() {
    for (x, y, loft, a, p) in [
        (1150., 675., 1., 0.8720461452210957, 28.),
        (980., 560., 0., 0.5064009402897232, 22.45213031768799),
        (1200., 240., 0.5, 0.6544984694978737, 28.),
        (250., 550., 1., -0.8076120395701396, 9.),
        (120., 44., 1., CONE, 28.),
    ] {
        let t = Target {
            x: f64::max(x, 278.),
            y,
            min: 9.,
            max: 28.,
            wind: 0.,
            gravity: 0.0022 * (1000. / 60.) * (1000. / 60.),
        };
        let (angle, power) = t.solve(loft);
        assert!(
            (a - angle).abs() < 1e-7 && (p - power).abs() < 1e-7,
            "{x} {angle} {power}"
        );
    }
}
