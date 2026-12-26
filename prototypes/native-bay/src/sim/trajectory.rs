// Pointer aiming uses the rendered footprint, including the asymmetric J,
// L and T. The calibrated launch is still a normal angle and power setting.
use super::*;

#[derive(Clone, Copy)]
struct Footprint {
    offset: Vector<f32>,
    radius: Vector<f32>,
}
#[derive(Clone, Copy)]
struct Travel {
    gravity: f32,
    weather: Weather,
    assist: f32,
    tick: u32,
    // At any time before contact, position is the pivot plus bias plus
    // direction * (barrel + distance * launch speed), in 60 Hz units.
    bias: Vector<f32>,
    velocity: Vector<f32>,
    drag: f32,
    distance: f32,
    highest_at_rest: f32,
}
impl Travel {
    fn new(s: &Sim) -> Self {
        Self {
            gravity: 2200. * s.live.as_ref().unwrap().level.gravity / 3600.,
            weather: s.weather,
            assist: s.wind_factor(),
            tick: s.elapsed,
            bias: Vector::zeros(),
            velocity: Vector::zeros(),
            drag: 1.,
            distance: 0.,
            highest_at_rest: f32::INFINITY,
        }
    }
    fn advance(&mut self, launch: Option<Vector<f32>>) {
        self.weather.advance(self.tick);
        if self.tick.is_multiple_of(2) {
            self.drag *= 0.988;
            self.velocity *= 0.988;
            self.velocity.y += self.gravity;
        }
        self.bias += self.velocity * 0.5;
        self.distance += self.drag * 0.5;
        self.tick += 1;
        if self.tick.is_multiple_of(2)
            && launch.is_none_or(|v| wind_eligible((self.velocity + v * self.drag) * 60.))
        {
            self.velocity.x += self.weather.current as f32 * self.assist;
        }
        if let Some(v) = launch {
            if ((self.velocity + v * self.drag) * 60.).norm_squared() < AT_REST_SQ {
                let y = PIVOT[1] + self.bias.y + v.y * (self.distance + BARREL / v.norm());
                self.highest_at_rest = self.highest_at_rest.min(y);
            }
        }
    }
    fn interpolate(&self, next: Self, t: f32) -> Self {
        let mut sample = *self;
        sample.bias += (next.bias - self.bias) * t;
        sample.distance += (next.distance - self.distance) * t;
        sample
    }
    // Once a candidate exists, replay its wind decisions. An almost
    // stationary load at the apex can miss several frames of gusts.
    fn sample(mut self, step: f32, launch: Option<Vector<f32>>) -> Self {
        for _ in 0..step.floor() as usize {
            self.advance(launch);
        }
        let mut next = self;
        next.advance(launch);
        self.interpolate(next, step.fract())
    }

    fn solve(self, target: Vector<f32>, scale: f32, step: f32) -> Shot {
        let d = target - self.bias;
        let angle = d.y.atan2(d.x).clamp(-FRAC_PI_3, FRAC_PI_3);
        let dir = vector![angle.cos(), angle.sin()];
        let speed = ((d.dot(&dir) - BARREL) / self.distance).clamp(9. * scale, 28. * scale);
        let miss = (dir * (BARREL + speed * self.distance) - d).norm_squared();
        Shot {
            angle,
            speed,
            step,
            miss,
        }
    }
}
#[derive(Clone, Copy)]
struct Shot {
    angle: f32,
    speed: f32,
    step: f32,
    miss: f32,
}
impl Shot {
    fn power(self, scale: f32) -> f32 {
        // Travel measures speed in pixels per 60 Hz frame.
        ((self.speed / scale - 9.) / 19.).clamp(0., 1.)
    }
}
impl Sim {
    fn footprint(&self) -> Footprint {
        if self.armed {
            return Footprint {
                offset: Vector::zeros(),
                radius: Vector::repeat(CELL * 0.45),
            };
        }
        let mut low = Vector::repeat(f32::INFINITY);
        let mut high = Vector::repeat(f32::NEG_INFINITY);
        for [x, y] in self.points(self.next, self.turn(self.next, self.rotation)) {
            low = low.inf(&vector![x, y]);
            high = high.sup(&vector![x, y]);
        }
        Footprint {
            offset: (low + high) * 0.5,
            radius: (high - low + Vector::repeat(CELL)) * 0.5,
        }
    }

    pub fn move_target(&self, from: Option<[f32; 2]>, [dx, dy]: [f32; 2]) -> [f32; 2] {
        let r = self.footprint().radius;
        // Start from the current endpoint. A low-power manual shot can end
        // behind the instrument panel, so start those at the rack instead.
        let [x, y] = from.unwrap_or_else(|| {
            let end = *self.live_guide().last().unwrap();
            if end[0] < 590. + r.x || end[1] < 0. {
                [(self.open() + 1280.) / 2., 720. - r.y]
            } else {
                end
            }
        });
        // Clamp before applying motion as well, so rotating a long piece at
        // the wall never leaves a hidden distance to travel on the way back.
        let shift = |v: f32, d: f32, lo: f32, hi: f32| (v.clamp(lo, hi) + d).clamp(lo, hi);
        [
            shift(x, dx, 590. + r.x, 1280. - r.x),
            shift(y, dy, r.y, 720. - r.y),
        ]
    }

    pub fn aim_cursor(&mut self, x: f32, y: f32, loft: f32) {
        let pick = self.cursor_shot(x, y, loft, Travel::new(self));
        self.angle = pick.angle;
        self.power = pick.power(self.speed());
        self.aim_steps = Some(pick.step);
    }

    fn cursor_shot(&self, x: f32, y: f32, loft: f32, origin: Travel) -> Shot {
        let shape = self.footprint();
        let target = vector![
            x.clamp(278., 1280. - shape.radius.x),
            y.min(720. - shape.radius.y)
        ] - shape.offset
            - vector![PIVOT[0], PIVOT[1]];
        let mut pick = self.solve_cursor(origin, target, loft, None);
        if self.weather.max > 0. {
            // A slow corner above the ceiling ends a run even in free flight.
            // Use a lower lob only when it still reaches the selected point.
            let top_cell = shape.offset.y - shape.radius.y + CELL / 2.;
            let (preferred, highest) = self.correct_wind(origin, target, loft, pick);
            pick = preferred;
            if !self.armed && highest + top_cell < TOPOUT_Y {
                for i in 1..=5 {
                    let lower = (loft - i as f32 * 0.2).max(0.);
                    let (candidate, highest) = self.correct_wind(
                        origin,
                        target,
                        lower,
                        self.solve_cursor(origin, target, lower, None),
                    );
                    if candidate.miss < 0.01 && highest + top_cell >= TOPOUT_Y {
                        pick = candidate;
                        break;
                    }
                    if lower == 0. {
                        break;
                    }
                }
            }
        }
        pick
    }

    fn correct_wind(
        &self,
        origin: Travel,
        target: Vector<f32>,
        loft: f32,
        mut shot: Shot,
    ) -> (Shot, f32) {
        let mut highest = f32::INFINITY;
        let mut best = shot;
        best.miss = f32::INFINITY;
        // The first pass assumes wind is always active. Check the chosen
        // launch against the same speed threshold used by moving bodies,
        // then fit again with the inactive wind steps removed.
        const FITS: usize = 4;
        const NEIGHBOURS: usize = 8;
        let mut anchor = shot.step;
        for pass in 0..=FITS * (1 + NEIGHBOURS) {
            let dir = vector![shot.angle.cos(), shot.angle.sin()];
            let launch = Some(dir * shot.speed);
            let actual = origin.sample(shot.step, launch);
            let miss = (actual.bias + dir * (BARREL + actual.distance * shot.speed) - target)
                .norm_squared();
            if miss < best.miss {
                best = Shot { miss, ..shot };
                highest = actual.highest_at_rest;
            }
            if best.miss < 0.0004 {
                break;
            }
            if pass < FITS {
                if (miss - shot.miss).abs() < 0.0001 {
                    break;
                }
                shot = self.solve_cursor(origin, target, loft, launch);
                anchor = best.step;
            } else {
                // Near the cutoff, successive fits can alternate between
                // two gust histories. Try adjacent arrival times instead.
                let step = (anchor - (pass / FITS) as f32 * 0.5).max(1.);
                shot = origin
                    .sample(step, launch)
                    .solve(target, self.speed(), step);
            }
        }
        (best, highest)
    }

    fn solve_cursor(
        &self,
        origin: Travel,
        target: Vector<f32>,
        loft: f32,
        launch: Option<Vector<f32>>,
    ) -> Shot {
        let mut flight = origin;
        let scale = self.speed();
        let mut closest = Shot {
            angle: 0.,
            speed: 0.,
            step: 0.,
            miss: f32::INFINITY,
        };
        let mut drive = closest;
        let mut lob = closest;
        let mut last = flight;
        for tick in 1..=280 {
            flight.advance(launch);
            let shot = flight.solve(target, scale, tick as f32);
            if shot.miss < closest.miss {
                closest = shot;
            }
            if shot.miss < 0.0001 {
                if shot.speed < drive.speed || drive.step == 0. {
                    drive = shot;
                }
                lob = shot;
                last = flight;
            }
        }
        if lob.step == 0. {
            closest
        } else {
            // Find the final reachable point within the last half step. A
            // whole-step cutoff makes the barrel jump when crossing a slot.
            let mut next = last;
            next.advance(launch);
            let (mut lo, mut hi) = (0., 1.);
            for _ in 0..10 {
                let t = (lo + hi) * 0.5;
                if last
                    .interpolate(next, t)
                    .solve(target, scale, lob.step + t)
                    .miss
                    < 0.0001
                {
                    lo = t
                } else {
                    hi = t
                }
            }
            let tick = drive.step + loft.clamp(0., 1.) * (lob.step + lo - drive.step);
            let shot = origin.sample(tick, launch).solve(target, scale, tick);
            if shot.miss < 0.01 {
                shot
            } else {
                drive
            }
        }
    }

    pub(super) fn live_guide(&self) -> Vec<[f32; 2]> {
        self.trace(self.elapsed, self.angle, self.power, self.aim_steps)
    }

    // One launch phase for the display. The solver and integrator both
    // need the same clock: the other half-step starts without drag/gravity,
    // which can move the apex even when the target has not moved.
    pub(super) fn display_guide(
        &self,
        target: Option<[f32; 2]>,
        loft: f32,
    ) -> (Vec<[f32; 2]>, f32, f32) {
        let mut origin = Travel::new(self);
        origin.tick += origin.tick % 2;
        let (angle, power, steps) = if let Some([x, y]) = target {
            let shot = self.cursor_shot(x, y, loft, origin);
            (shot.angle, shot.power(self.speed()), Some(shot.step))
        } else {
            (self.angle, self.power, None)
        };
        (self.trace(origin.tick, angle, power, steps), angle, power)
    }

    fn trace(&self, start: u32, angle: f32, power: f32, steps: Option<f32>) -> Vec<[f32; 2]> {
        let shape = self.footprint();
        let (mut p, mut v) = self.launch_at(angle, power);
        p += shape.offset;
        let mut guide = vec![[p.x, p.y]];
        let mut weather = self.weather;
        let gravity = self.live.as_ref().unwrap().level.gravity;
        let end = steps.unwrap_or(280.);
        for tick in 0..280 {
            let elapsed = start + tick;
            weather.advance(elapsed);
            if elapsed.is_multiple_of(2) {
                v *= 0.988;
                v.y += 2200. * gravity / 60.;
            }
            let delta = v * DT;
            let mut t = (end - tick as f32).min(1.);
            for (d, gap) in [
                (delta.x, 1280. - shape.radius.x - p.x),
                (delta.y, 720. - shape.radius.y - p.y),
            ] {
                if d > 0. {
                    t = t.min(gap / d);
                }
            }
            p += delta * t.max(0.);
            let stop = t < 1. || tick + 1 >= end.ceil() as u32;
            if stop || (tick + 1) % (2 * DOT_INTERVAL as u32) == 0 {
                guide.push([p.x, p.y])
            }
            if stop {
                break;
            }
            if !elapsed.is_multiple_of(2) && wind_eligible(v) {
                v.x += weather.current as f32 * 60. * self.wind_factor();
            }
        }
        guide
    }
}

impl Scene {
    pub(crate) fn preview_pivot(&self, center: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|axis| {
            let (lo, hi) = self
                .loaded_cells
                .iter()
                .map(|p| p[axis])
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                    (lo.min(p), hi.max(p))
                });
            center[axis] - (lo + hi) * CELL * 0.5
        })
    }

    // Sweep the actual loaded cells between dots. A single bounding
    // rectangle would catch the empty corners of a rotated L or T.
    // The pile is a snapshot: predict first contact, never a bounce.
    pub(crate) fn clip_to_stack(&mut self) {
        use rapier2d::parry::query::{cast_shapes, ShapeCastOptions};
        if self.blocks.is_empty() || self.loaded_cells.is_empty() && self.active != 1 {
            return;
        }
        let cube = SharedShape::round_cuboid(17., 17., 3.);
        let bomb = self.active == 1;
        let load = if bomb {
            SharedShape::ball(CELL * 0.45)
        } else {
            // Leave a subpixel clearance so sliding flush past a slot
            // edge does not count as striking the top of that column.
            SharedShape::round_cuboid(17., 17., 2.95)
        };
        let cells: &[[f32; 2]] = if bomb {
            &[[0., 0.]]
        } else {
            &self.loaded_cells
        };
        let [px, py] = if bomb {
            [0., 0.]
        } else {
            self.preview_pivot([0., 0.])
        };
        for i in 1..self.guide.len() {
            let [x, y] = self.guide[i - 1];
            let [u, v] = self.guide[i];
            let delta = vector![u - x, v - y];
            let mut first = 1.;
            for &[cx, cy] in cells {
                let a = x + px + cx * CELL;
                let b = y + py + cy * CELL;
                // Cull distant cells before doing any shape casts. Two
                // half-diagonals cover even the most tilted stack.
                let reach = CELL * std::f32::consts::SQRT_2;
                let start = Isometry::translation(a, b);
                for block in &self.blocks {
                    if !block.slow
                        || (block.x - a - delta.x * 0.5).abs() > reach + delta.x.abs() * 0.5
                        || (block.y - b - delta.y * 0.5).abs() > reach + delta.y.abs() * 0.5
                    {
                        continue;
                    }
                    let obstacle = Isometry::new(vector![block.x, block.y], block.angle);
                    if let Ok(Some(hit)) = cast_shapes(
                        &start,
                        &delta,
                        load.as_ref(),
                        &obstacle,
                        &Vector::zeros(),
                        cube.as_ref(),
                        ShapeCastOptions::with_max_time_of_impact(first),
                    ) {
                        first = first.min(hit.time_of_impact);
                    }
                }
            }
            if first < 1. {
                self.guide[i] = [x + first * delta.x, y + first * delta.y];
                self.guide.truncate(i + 1);
                return;
            }
        }
    }
}
