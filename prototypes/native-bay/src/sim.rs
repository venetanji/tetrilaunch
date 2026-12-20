use crate::model::{Block, Cue, Event, Scene};
use rapier2d::prelude::*;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_3};

pub const PRESS_TOP: f32 = 360.;
pub const PRESS_WIDTH: f32 = 26.;
const OPEN: f32 = 800.;
const CLOSED: f32 = 960.;
const WARN: u32 = 48;
// Match app/src/main.ts: the shipped compactorStroke cue starts 910 ms before full advance.
const STROKE_LEAD: u32 = (910 * 120 + 500) / 1000;
const STROKE: u32 = 267; // 160px at Bay 1's 1.2px / 60Hz frame, rounded to the nearest tick
const DT: f32 = 1. / 120.;
const CELL: f32 = 40.;
const SETTLE_SPEED_SQ: f32 = 192. * 192.;
const DOT_INTERVAL: usize = 3;
const SHOT_COST: i32 = 20;
const TARGET: i32 = 1080;
const RELOAD_TICKS: u32 = 54;
const LIMIT: usize = 160;
// First congestion tier from app/src/game/level.ts. Require a row of
// headroom to reset so a marginal clear cannot chatter the alarm.
pub const LOAD_LIMIT: usize = 32;
pub const RESET_LOAD: usize = LOAD_LIMIT - 8;
const BREAK_SPEED: f32 = 200.;
const PIVOT: [f32; 2] = [150., 288.];
const BARREL: f32 = 64.;
const MIN: f32 = 9. * 60.;
const RANGE: f32 = (28. - 9.) * 60.;

// Share exactly the same seams between the two previews and physical joints.
pub fn seams(points: &[[f32; 2]; 4]) -> impl Iterator<Item = (usize, usize)> + '_ {
    (0..4).flat_map(move |i| {
        (0..i).filter_map(move |j| {
            let [x, y] = points[i];
            let [u, v] = points[j];
            ((x - u).abs() + (y - v).abs() == CELL).then_some((i, j))
        })
    })
}

// Centering here keeps rotation independent of both cursor and guide.
pub fn offsets(color: u8, rotation: u8) -> [[f32; 2]; 4] {
    let shape: [[f32; 2]; 4] = match color {
        0 => [[0., 0.], [1., 0.], [2., 0.], [3., 0.]],
        1 => [[0., 0.], [1., 0.], [0., 1.], [1., 1.]],
        2 => [[0., 0.], [1., 0.], [2., 0.], [1., 1.]],
        3 => [[1., 0.], [2., 0.], [0., 1.], [1., 1.]],
        4 => [[0., 0.], [1., 0.], [1., 1.], [2., 1.]],
        5 => [[0., 0.], [0., 1.], [1., 1.], [2., 1.]],
        _ => [[0., 1.], [1., 1.], [2., 1.], [2., 0.]],
    };
    let cx = shape.iter().map(|p| p[0]).sum::<f32>() / 4.;
    let cy = shape.iter().map(|p| p[1]).sum::<f32>() / 4.;
    shape.map(|[x, y]| {
        let mut p = [(x - cx) * CELL, (y - cy) * CELL];
        for _ in 0..rotation {
            p = [-p[1], p[0]];
        }
        p
    })
}

// Pixels, seconds. Apply the same gravity + drag recurrence to launched
// bodies and preview. Rapier integrates the resulting velocity and contacts.
fn advance(v: Vector<f32>) -> Vector<f32> {
    (v + vector![0., 2200. * DT]) * 0.993982
}

#[derive(Clone, Copy)]
struct Pose {
    handle: RigidBodyHandle,
    x: f32,
    y: f32,
    angle: f32,
}

impl Pose {
    fn read(handle: RigidBodyHandle, body: &RigidBody) -> Self {
        Self {
            handle,
            x: body.translation().x,
            y: body.translation().y,
            angle: body.rotation().angle(),
        }
    }

    fn interpolate(self, next: Self, alpha: f32) -> Self {
        // Rapier wraps angles at ±π. Take the short arc across that seam.
        let delta = next.angle - self.angle;
        let arc = delta - std::f32::consts::TAU * (delta / std::f32::consts::TAU).round();
        Self {
            x: self.x + (next.x - self.x) * alpha,
            y: self.y + (next.y - self.y) * alpha,
            angle: self.angle + arc * alpha,
            ..next
        }
    }
}

#[derive(Default)]
pub struct Sim {
    previous: Vec<Option<Pose>>,
    mods: [bool; 10],
    charges: [u8; 2],
    armed: bool,
    bomb: Option<RigidBodyHandle>,
    press: RigidBodyHandle,
    tick: u32,
    pipeline: PhysicsPipeline,
    islands: IslandManager,
    broad: BroadPhaseMultiSap,
    narrow: NarrowPhase,
    bodies: RigidBodySet,
    shapes: ColliderSet,
    impulse: ImpulseJointSet,
    multi: MultibodyJointSet,
    ccd: CCDSolver,
    in_flight: Vec<[RigidBodyHandle; 4]>,
    angle: f32,
    power: f32,
    rotation: u8,
    next: u8,
    seed: u64,
    reload: u32,
    reload_duration: u32,
    overloaded: bool,
    lines: u32,
    funds: i32,
    chain: u32,
    launches: u32,
    serial: u32,
    lost: u32,
    remaining: u32,
    grace: u32,
    fixture: bool,
    over: bool,
}

impl Sim {
    fn empty(seed: u64) -> Self {
        let mut s = Self {
            seed,
            next: 1,
            charges: [2, 3],
            funds: 160,
            remaining: 180 * 120,
            ..Self::default()
        };
        for (x, y, w, h) in [
            (640., 740., 680., 20.),
            (-20., 60., 20., 660.),
            (1300., 60., 20., 660.),
            (640., -620., 640., 20.),
        ] {
            s.shapes.insert(
                ColliderBuilder::cuboid(w, h)
                    .translation(vector![x, y])
                    .friction(0.5)
                    .build(),
            );
        }
        let half_height = (720. - PRESS_TOP) * 0.5;
        s.press = s.bodies.insert(
            RigidBodyBuilder::kinematic_position_based()
                .translation(vector![OPEN - PRESS_WIDTH * 0.5, PRESS_TOP + half_height])
                .build(),
        );
        s.shapes.insert_with_parent(
            ColliderBuilder::cuboid(PRESS_WIDTH * 0.5, half_height)
                .friction(0.3)
                .build(),
            s.press,
            &mut s.bodies,
        );
        s.aim(1000., 680.);
        s
    }
    pub fn new(seed: u64) -> Self {
        let mut s = Self::empty(seed);
        for col in 0..6 {
            s.spawn(
                vector![1260. - CELL * col as f32, 700.],
                Vector::zeros(),
                2 + col % 5,
            );
        }
        s
    }
    pub fn configured(seed: u64, mods: [bool; 10]) -> Self {
        let mut s = Self::new(seed);
        s.mods = mods;
        s.funds += 60 * i32::from(mods[4]);
        s.remaining -= 120 * u32::from(mods[7]);
        let face = s.open();
        s.bodies[s.press].set_translation(
            vector![face - PRESS_WIDTH * 0.5, (PRESS_TOP + 720.) * 0.5],
            true,
        );
        s.aim(1000., 680.);
        s
    }
    fn open(&self) -> f32 {
        OPEN - 80. * u8::from(self.mods[0]) as f32 + 40. * u8::from(self.mods[9]) as f32
    }
    fn target(&self) -> i32 {
        TARGET + 300 * i32::from(self.mods[5])
    }
    fn stroke(&self) -> u32 {
        (STROKE as f32 / (1. + 0.08 * (u8::from(self.mods[2]) + u8::from(self.mods[9])) as f32))
            .round() as u32
    }
    fn reload_ticks(&self) -> u32 {
        if self.mods[3] {
            46
        } else {
            RELOAD_TICKS
        }
    }
    fn speed(&self) -> f32 {
        if self.mods[1] {
            1.06
        } else {
            1.
        }
    }
    fn wind(&self) -> f32 {
        if self.mods[8] {
            if self.mods[1] {
                48.
            } else {
                60.
            }
        } else {
            0.
        }
    }
    pub fn busy(seed: u64) -> Self {
        let mut s = Self::empty(seed);
        s.fixture = true;
        // Leave a channel above the first clear so the seeded pile remains
        // dense for the entire comparison, including the opening collapse.
        for col in 0..11 {
            let count = if col == 7 { 1 } else { 9 + s.draw() as usize };
            for row in 0..count {
                let color = s.draw();
                s.spawn(
                    vector![1260. - CELL * col as f32, 700. - CELL * row as f32],
                    Vector::zeros(),
                    color,
                );
            }
        }
        s.fire();
        s
    }
    fn draw(&mut self) -> u8 {
        Self::take(&mut self.seed)
    }
    fn take(seed: &mut u64) -> u8 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((*seed >> 32) % 7) as u8
    }
    fn spawn(&mut self, p: Vector<f32>, v: Vector<f32>, color: u8) -> RigidBodyHandle {
        // The standing pile cycles through the sheet in spawn order.
        self.spawn_item(p, v, color, (self.bodies.len() % 16) as u8)
    }
    fn spawn_item(
        &mut self,
        p: Vector<f32>,
        v: Vector<f32>,
        color: u8,
        item: u8,
    ) -> RigidBodyHandle {
        let h = self.bodies.insert(
            RigidBodyBuilder::dynamic()
                .translation(p)
                .linvel(v)
                .angular_damping(2.)
                // Low byte remains the shape for replay comparisons.
                .user_data(u128::from(color) | (u128::from(item) << 8))
                .build(),
        );
        self.shapes.insert_with_parent(
            ColliderBuilder::round_cuboid(17., 17., 2.9)
                .friction(0.5)
                .restitution(0.05)
                .build(),
            h,
            &mut self.bodies,
        );
        h
    }
    pub fn trim(&mut self, angle: f32, power: f32) {
        self.angle = (self.angle + angle).clamp(-FRAC_PI_3, FRAC_PI_3);
        self.power = (self.power + power).clamp(0., 1.);
    }
    pub fn rotate(&mut self) {
        self.rotation = (self.rotation + 1) % 4;
    }
    pub fn aim(&mut self, x: f32, y: f32) {
        // For each flight time the displacement is gravity drop plus an
        // angle-aligned component, barrel included. Measure reachable miss
        // after clamping, preferring lower energy among accurate arcs.
        let dx = (x - PIVOT[0]).max(BARREL + CELL);
        // Lift deep targets over the compactor instead of driving a low arc into its back.
        let loft = x >= self.open() && y > PRESS_TOP;
        let mut v = vector![1., 0.];
        let mut travel = Vector::zeros();
        let mut best = f32::INFINITY;
        for _ in 0..240 {
            v = advance(v);
            travel += v * DT;
            let dx = dx - self.wind() * travel.y / 2200.;
            let dy = y - PIVOT[1] - travel.y;
            let angle = dy.atan2(dx).clamp(-FRAC_PI_3, FRAC_PI_3);
            let power =
                (((dx.hypot(dy) - BARREL) / (travel.x * self.speed()) - MIN) / RANGE).clamp(0., 1.);
            let d = BARREL + travel.x * self.speed() * (MIN + RANGE * power);
            let cost = (dx - angle.cos() * d).hypot(dy - angle.sin() * d)
                + if loft {
                    (angle + 0.755).abs() * 4.
                } else {
                    power * 4.
                };
            if cost < best {
                self.angle = angle;
                self.power = power;
                best = cost;
            }
        }
    }
    fn launch(&self) -> (Vector<f32>, Vector<f32>) {
        let dir = vector![self.angle.cos(), self.angle.sin()];
        (
            vector![PIVOT[0], PIVOT[1]] + dir * BARREL,
            dir * self.speed() * (MIN + self.power * RANGE),
        )
    }
    pub fn toggle_bomb(&mut self) -> Option<Event> {
        if self.over || self.bomb.is_some() || self.charges[1] == 0 {
            return None;
        }
        self.armed = !self.armed;
        Some(Event::Sound(if self.armed {
            Cue::BombArm
        } else {
            Cue::BombDisarm
        }))
    }

    pub fn bond(&mut self) -> Option<Event> {
        if self.over || self.charges[0] == 0 {
            return None;
        }
        // Release settled joints before kicking the pile. A shot still
        // crossing the sky keeps its fasteners.
        let eligible: Vec<_> = self
            .bodies
            .iter()
            .filter(|(h, b)| {
                b.is_dynamic()
                    && Some(*h) != self.bomb
                    && b.translation().x >= self.open()
                    && b.linvel().norm_squared() < SETTLE_SPEED_SQ
            })
            .map(|(h, _)| h)
            .collect();
        if eligible.len() < 2 {
            return None;
        }
        let links: Vec<_> = self
            .impulse
            .iter()
            .filter(|(_, j)| eligible.contains(&j.body1) || eligible.contains(&j.body2))
            .map(|(id, _)| id)
            .collect();
        for id in links {
            self.impulse.remove(id, true);
        }
        let mut center = Vector::zeros();
        for (i, h) in eligible.iter().enumerate() {
            let b = &mut self.bodies[*h];
            center += b.translation();
            let a = b.rotation().angle();
            let delta = (a / FRAC_PI_2).round() * FRAC_PI_2 - a;
            b.set_rotation(Rotation::new(a + delta.clamp(-0.15, 0.15)), true);
            b.set_angvel(0., true);
            let side = if i % 2 == 0 { -1. } else { 1. };
            b.set_linvel(vector![side * 60., -240. + side * 45.], true);
        }
        self.charges[0] -= 1;
        center /= eligible.len() as f32;
        Some(Event::BondBreak(center.x, center.y))
    }

    fn cost(&self) -> i32 {
        SHOT_COST + i32::from(self.mods[6])
    }
    pub fn fire(&mut self) -> Option<Event> {
        if self.over
            || self.funds < self.cost()
            || self.reload != 0
            || self.bodies.len() - 1 + 4 > LIMIT
        {
            return None;
        }
        let (p, v) = self.launch();
        self.funds -= self.cost();
        let demolition = self.armed;
        if demolition {
            let h = self
                .bodies
                .insert(RigidBodyBuilder::dynamic().translation(p).linvel(v).build());
            self.shapes.insert_with_parent(
                ColliderBuilder::ball(CELL * 0.45).build(),
                h,
                &mut self.bodies,
            );
            self.bomb = Some(h);
            self.charges[1] -= 1;
            self.armed = false;
        } else {
            let items = crate::model::shipment(self.next, self.serial);
            let points = offsets(self.next, self.rotation);
            let group = std::array::from_fn(|i| {
                let [dx, dy] = points[i];
                self.spawn_item(p + vector![dx, dy], v, self.next, items[i])
            });
            for (i, j) in seams(&points) {
                let [x, y] = points[i];
                let [u, v] = points[j];
                let half = vector![(u - x) * 0.5, (v - y) * 0.5];
                let clamp = FixedJointBuilder::new()
                    .local_anchor1(half.into())
                    .local_anchor2((-half).into())
                    .contacts_enabled(false);
                self.impulse.insert(group[i], group[j], clamp, true);
            }
            self.serial += 1;
            self.in_flight.push(group);
            self.next = self.draw();
            self.rotation = 0;
        }
        self.launches += 1;
        self.reload_duration = self.reload_ticks();
        if self.overloaded && !demolition {
            self.reload_duration += self.reload_duration / 2;
        }
        self.reload = self.reload_duration;
        Some(Event::Shot)
    }
    fn ready(&self) -> bool {
        self.reload == 0 && self.funds >= self.cost() && !self.over
    }
    pub fn scene(&self) -> Scene {
        self.render_scene(1.)
    }
    pub fn render_scene(&self, alpha: f32) -> Scene {
        // Only presentation lags by a fraction of a tick. Never blend across
        // a recycled arena slot, a reset or the frozen end-of-run state.
        let pose = |h: RigidBodyHandle, b: &RigidBody| {
            let current = Pose::read(h, b);
            if alpha < 1. && !self.over {
                if let Some(Some(prev)) = self.previous.get(h.into_raw_parts().0 as usize) {
                    if prev.handle == h {
                        return prev.interpolate(current, alpha);
                    }
                }
            }
            current
        };
        let mut guide = Vec::with_capacity(240 / DOT_INTERVAL);
        let (mut p, mut v) = self.launch();
        for i in 0..240 {
            if p.y > 700. || p.x > 1260. {
                break;
            }
            if i % DOT_INTERVAL == 0 {
                guide.push([p.x, p.y]);
            }
            v = advance(v + vector![self.wind() * DT, 0.]);
            p += v * DT;
        }
        let mut blocks = Vec::with_capacity(self.bodies.len());
        blocks.extend(
            self.bodies
                .iter()
                .filter(|(h, b)| b.is_dynamic() && Some(*h) != self.bomb)
                .map(|(h, b)| {
                    let p = pose(h, b);
                    Block {
                        slow: b.linvel().norm_squared() <= SETTLE_SPEED_SQ,
                        x: p.x,
                        y: p.y,
                        angle: p.angle,
                        color: b.user_data as u8,
                        item: (b.user_data >> 8) as u8,
                    }
                }),
        );
        let mut seed = self.seed;
        Scene {
            active: self.armed as u8,
            charges: self.charges,
            mods: self.mods,
            bomb: self.bomb.map(|h| {
                let p = pose(h, &self.bodies[h]);
                [p.x, p.y]
            }),
            funds: self.funds,
            target: self.target(),
            seconds: self.remaining.div_ceil(120),
            launches: self.launches,
            cost: self.cost(),
            scrap: self.lines,
            chain: self.chain,
            reload: 1. - self.reload as f32 / self.reload_duration.max(1) as f32,
            lost: self.lost,
            won: !self.fixture && self.funds >= self.target(),
            queue: std::array::from_fn(|_| Self::take(&mut seed)),
            press_x: pose(self.press, &self.bodies[self.press]).x + PRESS_WIDTH * 0.5,
            warning: self.tick < WARN,
            pressing: (WARN..WARN + self.stroke()).contains(&self.tick),
            blocks,
            serial: self.serial,
            overloaded: self.overloaded,
            joints: self
                .impulse
                .iter()
                .map(|(_, joint)| {
                    [joint.body1, joint.body2].map(|h| {
                        let body = pose(h, &self.bodies[h]);
                        [body.x, body.y]
                    })
                })
                .collect(),
            guide,
            angle: self.angle,
            power: self.power,
            lines: self.lines,
            ready: self.ready(),
            next: self.next,
            rotation: self.rotation,
            over: self.over,
        }
    }
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        if self.over {
            return events;
        }
        let was_ready = self.ready();
        self.reload = self.reload.saturating_sub(1);
        let wind = vector![self.wind() * DT, 0.];
        for (h, b) in self.bodies.iter_mut() {
            let slot = h.into_raw_parts().0 as usize;
            if slot >= self.previous.len() {
                self.previous.resize(slot + 1, None);
            }
            self.previous[slot] = Some(Pose::read(h, b));
            if b.is_dynamic() && !b.is_sleeping() {
                b.set_linvel(advance(*b.linvel() + wind), false);
            }
        }
        let stroke = self.stroke();
        self.tick = (self.tick + 1) % (WARN + 2 * stroke);
        if self.tick + STROKE_LEAD == WARN + stroke {
            events.push(Event::Sound(Cue::PressStroke));
        }
        let phase = self.tick.saturating_sub(WARN);
        let advance = phase.min(2 * stroke - phase) as f32 / stroke as f32;
        let face = self.open() + advance * (CLOSED - self.open());
        self.bodies[self.press].set_next_kinematic_translation(vector![
            face - PRESS_WIDTH * 0.5,
            (720. + PRESS_TOP) * 0.5
        ]);
        let params = IntegrationParameters {
            dt: DT,
            length_unit: CELL,
            ..Default::default()
        };
        self.pipeline.step(
            &Vector::zeros(),
            &params,
            &mut self.islands,
            &mut self.broad,
            &mut self.narrow,
            &mut self.bodies,
            &mut self.shapes,
            &mut self.impulse,
            &mut self.multi,
            &mut self.ccd,
            None,
            &(),
            &(),
        );

        // Only the first contact outside a shipment earns an impact.
        self.in_flight.retain(|group| {
            for h in group {
                let Some(b) = self.bodies.get(*h) else {
                    return false;
                };
                let c = b.colliders()[0];
                for pair in self.narrow.contact_pairs_with(c) {
                    if !pair.has_any_active_contact {
                        continue;
                    }
                    let other = if pair.collider1 == c {
                        pair.collider2
                    } else {
                        pair.collider1
                    };
                    let parent = self.shapes[other].parent();
                    if parent.is_some_and(|id| group.contains(&id)) {
                        continue;
                    }
                    // Only an airborne corner clipping the press tip gets the metallic accent.
                    if parent == Some(self.press) && b.translation().y < PRESS_TOP + CELL * 0.5 {
                        events.push(Event::Sound(Cue::PressHit));
                    }
                    events.push(Event::Impact(b.translation().x, b.translation().y));
                    return false;
                }
            }
            true
        });
        self.fracture(face, &mut events);
        self.detonate_on_contact(&mut events);
        let lost_before = self.lost;
        self.settle(&mut events);
        if self.lost != lost_before {
            events.push(Event::Sound(Cue::PieceLost));
        }
        // Count live cargo anywhere in the bay, excluding the press and
        // demolition round. A clear or blast relieves the load immediately.
        let load = self.bodies.len() - 1 - usize::from(self.bomb.is_some());
        if load <= RESET_LOAD {
            self.overloaded = false;
        } else if load > LOAD_LIMIT && !self.overloaded {
            self.overloaded = true;
            events.push(Event::Overload(face));
        }
        self.remaining = self.remaining.saturating_sub(1);
        // Keep the last shipment alive through flight and a complete press cycle.
        self.grace = if self.funds < self.cost() {
            self.grace + 1
        } else {
            0
        };
        self.over = self.bodies.len() - 1 + 4 > LIMIT
            || (!self.fixture
                && (self.grace >= 840 || self.remaining == 0 || self.funds >= self.target()));
        if !was_ready && self.ready() {
            events.push(Event::Sound(Cue::ReloadReady));
        }
        if self.over {
            if self.funds < self.target() {
                if self.remaining == 0 {
                    events.push(Event::Sound(Cue::TimeUp));
                } else if self.grace >= 840 {
                    events.push(Event::Sound(Cue::Broke));
                }
            }
        } else if self.remaining <= 20 * 120 {
            let interval = if self.remaining <= 10 * 120 { 60 } else { 120 };
            if self.remaining.is_multiple_of(interval) {
                events.push(Event::Sound(Cue::TimeLow));
            }
        }
        events
    }

    fn fracture(&mut self, face: f32, events: &mut Vec<Event>) {
        let advancing = (WARN..=WARN + self.stroke()).contains(&self.tick);
        let mut torn = Vec::new();
        for (id, joint) in self.impulse.iter() {
            let a = &self.bodies[joint.body1];
            let b = &self.bodies[joint.body2];
            let pressed =
                |p: &Vector<f32>| advancing && p.y > PRESS_TOP && (p.x - face).abs() <= CELL * 0.55;
            // Normalize the linear impulse by one item's mass. Angular
            // impulse uses different units and would snap a glancing hit.
            let stress = joint.impulses.xy().norm_squared();
            if stress > (BREAK_SPEED * a.mass()).powi(2)
                || pressed(a.translation())
                || pressed(b.translation())
            {
                let mid = (a.translation() + b.translation()) * 0.5;
                torn.push(id);
                events.push(Event::Snap(mid.x, mid.y));
            }
        }
        for id in torn {
            self.impulse.remove(id, true);
        }
    }

    fn detonate_on_contact(&mut self, events: &mut Vec<Event>) {
        let Some(h) = self.bomb else {
            return;
        };
        let bomb = &self.bodies[h];
        if !self
            .narrow
            .contact_pairs_with(bomb.colliders()[0])
            .any(|p| p.has_any_active_contact)
        {
            return;
        }
        let center = *bomb.translation();
        let mut removed = vec![h];
        self.bomb = None;
        let radius = 2.4 * CELL;
        for (id, b) in self.bodies.iter_mut() {
            if !b.is_dynamic() || id == h {
                continue;
            }
            let delta = b.translation() - center;
            let d = delta.norm();
            if d <= radius {
                removed.push(id);
            } else if d < 2. * radius {
                b.set_linvel(
                    b.linvel() + delta / d * (600. * (1. - d / (2. * radius))),
                    true,
                );
            }
        }
        self.remove_and_wake(removed);
        events.push(Event::Blast(center.x, center.y));
    }

    fn settle(&mut self, events: &mut Vec<Event>) {
        let open = self.open();
        let assist = if self.mods[2] { 0.4 } else { 0.25 };
        let back = self.bodies[self.press].translation().x - PRESS_WIDTH * 0.5;
        let mut rows = [[None; 8]; 18];
        let mut removed = Vec::new();
        for (h, b) in self.bodies.iter_mut() {
            if !b.is_dynamic() || Some(h) == self.bomb {
                continue;
            }
            let p = *b.translation();
            if (p.x < 582. && p.y >= 385.)
                || (p.x < back && p.y > 690. && b.linvel().norm_squared() <= SETTLE_SPEED_SQ)
            {
                removed.push(h);
                self.lost += 1;
                self.funds = (self.funds - 1).max(0);
                self.chain = 0;
                continue;
            }
            if b.linvel().norm_squared() > SETTLE_SPEED_SQ {
                continue;
            }
            let col = ((1260. - p.x) / CELL).round();
            let row = ((700. - p.y) / CELL).round();
            let dx = 1260. - col * CELL - p.x;
            let dy = 700. - row * CELL - p.y;
            let angle = b.rotation().angle();
            let delta = (angle / FRAC_PI_2).round() * FRAC_PI_2 - angle;
            // Small per-tick compaction assists. Never replace a flying
            // body's position or count a tilted cube as a filled slot.
            if p.x >= open && dy.abs() < 18. && !b.is_sleeping() {
                let nudge = dx.clamp(-assist, assist);
                b.set_translation(p + vector![nudge, 0.], false);
                b.set_rotation(Rotation::new(angle + delta.clamp(-0.01, 0.01)), false);
            }
            if (0.0..8.).contains(&col)
                && (0.0..18.).contains(&row)
                && dx.abs() < 12.
                && dy.abs() < 12.
                && delta.abs() < 0.2
            {
                rows[row as usize][col as usize] = Some(h);
            }
        }
        for (row, slots) in rows.iter().enumerate() {
            if slots.iter().all(Option::is_some) {
                removed.extend(slots.iter().flatten());
                self.lines += 1;
                self.funds += 100 + 15 * i32::from(self.mods[4]) + 10 * self.chain.min(12) as i32;
                self.chain += 1;
                events.push(Event::Clear(700. - row as f32 * CELL));
            }
        }
        self.remove_and_wake(removed);
    }
    fn remove_and_wake(&mut self, removed: Vec<RigidBodyHandle>) {
        if !removed.is_empty() {
            for h in removed {
                self.bodies.remove(
                    h,
                    &mut self.islands,
                    &mut self.shapes,
                    &mut self.impulse,
                    &mut self.multi,
                    true,
                );
            }
            for (_, b) in self.bodies.iter_mut() {
                b.wake_up(true);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn run_setup_changes_real_outputs_and_resets() {
        let mut s = Sim::configured(140, [true; 10]);
        let a = s.scene();
        assert_eq!((a.seconds, a.target, a.funds, a.cost), (179, 1380, 220, 21));
        assert_eq!(a.press_x, 760.);
        assert_eq!(a.mods, [true; 10]);
        s.fire();
        for _ in 0..46 {
            s.step();
        }
        assert!(s.scene().ready);
        assert_eq!(s.scene().funds, 199);
        for _ in 46..280 {
            s.step();
        }
        assert!(!s.scene().pressing);
        let fresh = Sim::new(140).scene();
        assert_eq!(fresh.mods, [false; 10]);
    }
    #[test]
    fn interpolated_seams_follow_the_scrap_until_impact() {
        use crate::model::shipment;
        let mut sim = Sim::empty(140);
        sim.rotate();
        let before = sim.scene();
        let expected = shipment(before.next, before.serial);
        sim.fire().unwrap();
        let scene = sim.scene();
        assert_eq!(scene.serial, 1);
        assert_eq!(
            shipment(scene.next, scene.serial),
            shipment(before.queue[0], before.serial + 1)
        );
        assert_eq!(scene.joints.len(), 4);
        for _ in 0..300 {
            let impact = sim.step().iter().any(|e| matches!(e, Event::Impact(..)));
            let s = sim.render_scene(0.5);
            assert_eq!(
                s.blocks.iter().map(|b| b.item).collect::<Vec<_>>(),
                expected
            );
            if impact {
                assert!(sim.in_flight.is_empty());
                return;
            }
            assert_eq!(s.joints.len(), 4);
            for [x, y] in s.joints.into_iter().flatten() {
                assert!(s.blocks.iter().any(|b| [b.x, b.y] == [x, y]));
            }
        }
        panic!("shipment never landed")
    }

    #[test]
    fn armed_bomb_preserves_queue_and_detonates_once() {
        let mut s = Sim::new(1);
        s.rotate();
        let before = s.scene();
        assert!(matches!(s.toggle_bomb(), Some(Event::Sound(Cue::BombArm))));
        assert_eq!(s.scene().active, 1);
        assert!(matches!(
            s.toggle_bomb(),
            Some(Event::Sound(Cue::BombDisarm))
        ));
        assert_eq!(s.scene().active, 0);
        assert_eq!(s.scene().charges, [2, 3]);
        s.toggle_bomb();
        assert_eq!(s.scene().cost, SHOT_COST);
        assert!(s.fire().is_some());
        assert!(s.fire().is_none());
        let after = s.scene();
        assert_eq!(after.funds, before.funds - SHOT_COST);
        assert_eq!(
            (after.next, after.queue, after.rotation),
            (before.next, before.queue, before.rotation)
        );
        assert_eq!(after.serial, before.serial);
        assert_eq!(after.charges, [2, 2]);
        assert_eq!(after.active, 0);
        assert_eq!(after.blocks.len(), 6);
        assert_eq!(after.bomb, Some(before.guide[0]));
        assert!(s.toggle_bomb().is_none());
        let mut blasts = 0;
        for _ in 0..300 {
            for event in s.step() {
                if let Event::Blast(_, _) = event {
                    blasts += 1;
                }
            }
        }
        let end = s.scene();
        assert!(end.bomb.is_none());
        assert_eq!(blasts, 1);
        assert!((1..6).contains(&end.blocks.len()));
        assert_eq!(end.lost, 0);
    }
    #[test]
    fn bond_needs_a_pile_and_has_limited_stock() {
        let mut s = Sim::empty(140);
        assert!(s.bond().is_none());
        assert_eq!(s.scene().charges, [2, 3]);
        let mut s = Sim::new(140);
        assert!(matches!(s.bond(), Some(Event::BondBreak(..))));
        assert_eq!(s.scene().charges, [1, 3]);
        for _ in 0..8 {
            s.step();
        }
        assert!(s.scene().blocks.iter().any(|b| b.y < 695.));
        for _ in 0..150 {
            s.step();
        }
        assert!(matches!(s.bond(), Some(Event::BondBreak(..))));
        assert!(s.bond().is_none());
        assert_eq!(s.scene().charges, [0, 3]);
    }
    #[test]
    fn reload_and_press_emit_once_at_their_deadlines() {
        for upgraded in [false, true] {
            let mut sim = Sim::configured(140, [upgraded; 10]);
            sim.fire();
            let mut cues = Vec::new();
            for tick in 1..=WARN + 2 * sim.stroke() {
                for event in sim.step() {
                    if let Event::Sound(cue @ (Cue::ReloadReady | Cue::PressStroke)) = event {
                        cues.push((tick, cue));
                    }
                }
            }
            assert_eq!(
                cues,
                [
                    (sim.reload_ticks(), Cue::ReloadReady),
                    (WARN + sim.stroke() - STROKE_LEAD, Cue::PressStroke)
                ]
            );
        }
    }

    #[test]
    fn press_tip_contact_rings_once_for_the_whole_shipment() {
        let mut sim = Sim::empty(140);
        let group = offsets(1, 0).map(|[x, y]| {
            sim.spawn(
                vector![OPEN + x, PRESS_TOP - CELL + y],
                vector![0., 240.],
                1,
            )
        });
        sim.in_flight.push(group);
        let hits = (0..60)
            .flat_map(|_| sim.step())
            .filter(|event| matches!(event, Event::Sound(Cue::PressHit)))
            .count();
        assert_eq!(hits, 1);
    }

    #[test]
    fn cargo_loss_and_end_cues_follow_actual_state_changes() {
        let mut sim = Sim::empty(140);
        sim.spawn(vector![360., 490.], Vector::zeros(), 1);
        sim.spawn(vector![400., 490.], Vector::zeros(), 1);
        sim.remaining = 61;
        assert!(matches!(
            sim.step().as_slice(),
            [Event::Sound(Cue::PieceLost), Event::Sound(Cue::TimeLow)]
        ));
        assert_eq!(sim.lost, 2);
        for _ in 0..59 {
            sim.step();
        }
        assert!(matches!(sim.step().as_slice(), [Event::Sound(Cue::TimeUp)]));
        assert!(sim.step().is_empty());

        let mut sim = Sim::new(140);
        sim.funds = 0;
        sim.grace = 839;
        assert!(matches!(sim.step().as_slice(), [Event::Sound(Cue::Broke)]));
        assert!(sim.step().is_empty());
    }

    #[test]
    fn plant_displays_real_spend_queue_reload_and_income() {
        let mut s = Sim::new(140);
        let before = s.scene();
        assert_eq!(
            (before.funds, before.target, before.seconds),
            (160, 1080, 180)
        );
        assert!(s.fire().is_some());
        assert!(s.fire().is_none());
        let after = s.scene();
        assert_eq!(after.funds, 140);
        assert_eq!(after.launches, 1);
        assert_eq!(after.next, before.queue[0]);
        assert_eq!(after.queue[..2], before.queue[1..]);
        assert_eq!(after.reload, 0.);
        for _ in 0..360 {
            s.step();
        }
        let paid = s.scene();
        assert_eq!(paid.seconds, 177);
        assert_eq!((paid.chain, paid.funds, paid.scrap), (1, 240, 1));
        assert_eq!(paid.reload, 1.);
    }

    #[test]
    fn last_launch_can_rescue_the_bay() {
        let mut s = Sim::new(140);
        s.funds = 20;
        s.fire();
        for _ in 0..620 {
            s.step();
        }
        assert!(!s.scene().over);
        assert_eq!(s.scene().funds, 100);
        s.remaining = 1;
        s.step();
        assert!(s.scene().over);
        assert!(s.fire().is_none());
    }
    use super::*;
    #[test]
    fn press_moves_loose_cargo_into_a_clear_then_returns() {
        let mut sim = Sim::new(1);
        for x in [830., 890.] {
            sim.spawn(vector![x, 700.], Vector::zeros(), 0);
        }
        let start = sim.scene();
        assert_eq!(start.press_x, 800.);
        assert!(start.warning);
        for _ in 0..180 {
            sim.step();
        }
        let mid = sim.scene();
        assert!(mid.pressing && !mid.warning);
        assert!(mid.press_x > 860. && mid.press_x < 920.);
        assert!(mid.blocks.iter().all(|b| b.x >= mid.press_x + 18.));
        assert_eq!(mid.lines, 0);
        for _ in 180..360 {
            sim.step();
        }
        let returning = sim.scene();
        assert!(!returning.pressing && returning.press_x < 960.);
        assert_eq!(returning.lines, 1);
        assert!(returning.blocks.is_empty());
        for _ in 360..582 {
            sim.step();
        }
        assert_eq!(sim.scene().press_x, 800.);
        assert!(sim.scene().warning);
    }
    #[test]
    fn opening_shot_clears_and_releases_supports() {
        let mut sim = Sim::new(1);
        assert!(matches!(sim.fire(), Some(Event::Shot)));
        assert!(sim.fire().is_none());
        let mut impacts = 0;
        let mut clears = 0;
        for _ in 0..480 {
            for event in sim.step() {
                match event {
                    Event::Clear(y) => {
                        assert_eq!(y, 700.);
                        clears += 1;
                    }
                    Event::Impact(_, _) => impacts += 1,
                    _ => {}
                }
            }
        }
        let scene = sim.scene();
        assert_eq!(clears, 1);
        assert_eq!(impacts, 1);
        assert_eq!(scene.lines, 1);
        assert_eq!(scene.blocks.len(), 2);
        assert!(scene.blocks.iter().all(|b| b.y > 695.));
    }
    #[test]
    fn aim_guide_follows_the_launched_center() {
        let mut sim = Sim::new(2);
        sim.aim(900., 400.);
        let guide = sim.scene().guide;
        assert!(guide.iter().any(|[x, y]| (x - 900.).hypot(y - 400.) < 25.));
        sim.fire();
        for point in guide.iter().take(10) {
            let scene = sim.scene();
            let shot = &scene.blocks[6..];
            let x = shot.iter().map(|b| b.x).sum::<f32>() / 4.;
            let y = shot.iter().map(|b| b.y).sum::<f32>() / 4.;
            assert!((x - point[0]).hypot(y - point[1]) < 0.25);
            for _ in 0..DOT_INTERVAL {
                sim.step();
            }
        }
    }
    #[test]
    fn rotate_in_place_and_clamp_trim() {
        let mut sim = Sim::new(4);
        sim.trim(10., 10.);
        let s = sim.scene();
        assert_eq!(s.power, 1.);
        assert_eq!(s.angle, std::f32::consts::FRAC_PI_3);
        sim.rotate();
        assert_eq!(sim.scene().rotation, 1);
        assert_eq!(sim.scene().guide, s.guide);
        for _ in 0..3 {
            sim.rotate();
        }
        assert_eq!(sim.scene().rotation, 0);
    }
    #[test]
    fn only_a_complete_set_of_slow_aligned_slots_clears() {
        let mut sim = Sim::new(8);
        let mut events = Vec::new();
        sim.spawn(vector![980., 700.], Vector::zeros(), 0);
        let h = sim.spawn(vector![980., 700.], Vector::zeros(), 0);
        sim.settle(&mut events);
        assert!(events.is_empty(), "a duplicate slot cannot fill a gap");
        sim.bodies[h].set_translation(vector![1020., 700.], true);
        sim.bodies[h].set_rotation(Rotation::new(0.5), true);
        sim.settle(&mut events);
        assert!(events.is_empty(), "tilted cube");
        sim.bodies[h].set_rotation(Rotation::new(0.), true);
        sim.bodies[h].set_linvel(vector![0., 300.], true);
        sim.settle(&mut events);
        assert!(events.is_empty(), "passing cube");
        sim.bodies[h].set_linvel(Vector::zeros(), true);
        sim.settle(&mut events);
        assert!(matches!(events.as_slice(), [Event::Clear(700.)]));
        assert!(sim.scene().blocks.is_empty());
    }
    #[test]
    fn seeded_pile_is_busy_and_repeatable() {
        let mut a = Sim::busy(99);
        let mut b = Sim::busy(99);
        for _ in 0..36 {
            a.step();
            b.step();
        }
        let a = a.scene();
        let b = b.scene();
        assert!(a.blocks.len() >= 60);
        assert_eq!(a.blocks.len(), b.blocks.len());
        for (x, y) in a.blocks.iter().zip(b.blocks) {
            assert_eq!((x.color, x.x, x.y, x.angle), (y.color, y.x, y.y, y.angle));
        }
    }

    #[test]
    fn in_between_frames_move_without_advancing_the_simulation() {
        let mut sim = Sim::new(140);
        sim.fire().unwrap();
        let before = sim.scene();
        sim.step();
        let after = sim.scene();
        let middle = sim.render_scene(0.5);
        let i = before.blocks.len() - 1;
        let dx = after.blocks[i].x - before.blocks[i].x;
        assert!(dx > 1.);
        assert!((middle.blocks[i].x - before.blocks[i].x - dx * 0.5).abs() < 0.001);
        assert_eq!(sim.scene().blocks[i].x, after.blocks[i].x);
        assert_eq!(middle.guide, after.guide);
        assert_eq!(middle.funds, after.funds);
    }

    #[test]
    fn a_recycled_slot_never_animates_from_deleted_cargo() {
        let mut sim = Sim::empty(140);
        let a = sim.spawn(vector![800., 120.], Vector::zeros(), 1);
        sim.step();
        sim.remove_and_wake(vec![a]);
        let b = sim.spawn(vector![400., 120.], Vector::zeros(), 2);
        assert_eq!(a.into_raw_parts().0, b.into_raw_parts().0);
        assert_ne!(a, b);
        assert_eq!(sim.render_scene(0.5).blocks[0].x, 400.);
        let p = Pose {
            handle: b,
            x: 0.,
            y: 0.,
            angle: 3.1,
        };
        assert!(
            (p.interpolate(Pose { angle: -3.1, ..p }, 0.5).angle - std::f32::consts::PI).abs()
                < 0.001
        );
    }
}

#[cfg(test)]
mod load_tests {
    use super::*;

    #[test]
    fn soft_landing_keeps_the_square_until_bond_breaker() {
        let mut sim = Sim::empty(140);
        sim.fire();
        for (i, h) in sim.in_flight[0].into_iter().enumerate() {
            let [dx, dy] = offsets(1, 0)[i];
            let b = &mut sim.bodies[h];
            b.set_translation(vector![1160. + dx, 675. + dy], true);
            b.set_linvel(vector![0., 30.], true);
        }
        for _ in 0..80 {
            sim.step();
        }
        assert!(sim.in_flight.is_empty());
        assert_eq!(sim.impulse.iter().count(), 4);
        assert!(sim.bond().is_some());
        assert_eq!(sim.impulse.iter().count(), 0);
    }

    #[test]
    fn random_volley_load() {
        let mut reached = 0;
        for seed in 1..=12 {
            let mut sim = Sim::new(seed);
            let mut rng = seed;
            let mut peak = 0;
            let mut alarm = false;
            for tick in 0..1800 {
                if tick % 72 == 0 && sim.ready() {
                    let x = 965. + 48. * Sim::take(&mut rng) as f32;
                    let y = 362. + 53. * Sim::take(&mut rng) as f32;
                    sim.aim(x, y);
                    for _ in 0..Sim::take(&mut rng) % 4 {
                        sim.rotate();
                    }
                    sim.fire();
                }
                sim.step();
                peak = peak.max(sim.bodies.len() - 1);
                alarm |= sim.overloaded;
                if sim.over {
                    break;
                }
            }
            eprintln!(
                "seed={seed} peak={peak} shots={} lines={} lost={}",
                sim.launches, sim.lines, sim.lost
            );
            reached += u32::from(alarm);
        }
        assert!(
            reached >= 9,
            "only {reached}/12 random volleys triggered overload"
        );
    }

    #[test]
    fn hard_offset_landing_tears_only_the_stressed_seam() {
        let mut sim = Sim::empty(140);
        sim.next = 3;
        sim.fire();
        for (i, h) in sim.in_flight[0].into_iter().enumerate() {
            let [dx, dy] = offsets(3, 0)[i];
            let b = &mut sim.bodies[h];
            b.set_translation(vector![1160. + dx, 600. + dy], true);
            b.set_linvel(vector![0., 1280.], true);
        }
        let snaps = (0..40)
            .flat_map(|_| sim.step())
            .filter(|e| matches!(e, Event::Snap(..)))
            .count();
        assert_eq!(snaps, 1);
        assert_eq!(sim.scene().joints.len(), 2);
    }

    #[test]
    fn overload_sounds_once_and_clears_with_headroom() {
        let mut s = Sim::empty(140);
        let mut handles = Vec::new();
        for i in 0..=LOAD_LIMIT {
            handles.push(s.spawn(
                vector![1000. + (i % 6) as f32 * 45., 650. - (i / 6) as f32 * 45.],
                Vector::zeros(),
                0,
            ));
        }
        let alarm = |s: &mut Sim| s.step().iter().any(|e| matches!(e, Event::Overload(_)));
        assert!(alarm(&mut s));
        assert!(!alarm(&mut s));
        assert!(s.scene().overloaded);
        s.fire().unwrap();
        assert_eq!(s.reload, RELOAD_TICKS * 3 / 2);
        s.remove_and_wake(handles.split_off(RESET_LOAD - 3));
        assert!(!alarm(&mut s));
        assert!(s.scene().overloaded);
        s.remove_and_wake(vec![handles.pop().unwrap()]);
        assert!(!alarm(&mut s));
        assert!(!s.scene().overloaded);
    }
}
