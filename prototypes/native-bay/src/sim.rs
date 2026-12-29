use crate::campaign::{Bay, LessonGoal, Level, PileTier, Report};
use crate::model::{Block, Cue, Event, Item, Scene, CRYO, REBAR, VOLATILE};
use crate::rules::{Bag, BayConfig, Random};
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
pub const CELL: f32 = 40.;
const SETTLE_SPEED_SQ: f32 = 192. * 192.;
const DOT_INTERVAL: usize = 3;
pub const DEFAULT_TIER: u8 = 5;
#[derive(Clone, Copy, Default)]
pub struct Economy {
    pub cost: i32,
    target: i32,
    pub fine: i32,
    seconds: u32,
}
impl Economy {
    // Bay 1 of the original level.ts ladder: round at the same boundaries
    // as launchCostFor, penaltyPerLostPieceFor and targetScoreFor.
    pub fn for_tier(tier: u8) -> Self {
        assert!((1..=10).contains(&tier));
        let n = i32::from(tier) - 1;
        let premium = 100 + 5 * (n - 7).max(0);
        Self {
            cost: 20 + (10 * n + 4) / 9,
            target: ((1080 + 36 * n) * premium + 50) / 100,
            fine: 1 + (24 * n + 4) / 9,
            seconds: 180 - 4 * n as u32,
        }
    }
}
const LIMIT: usize = 160;
pub const LOAD_LIMIT: usize = 32;
const MAX_SLOTS: usize = 14;
// level.ts PILE_TIERS and upgrades.ts Bay Extension. Bombs pay the
// current price but never count as four more pieces of scrap.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Load {
    #[default]
    Normal,
    Heavy,
    Critical,
}
impl Load {
    fn price(self, base: i32) -> i32 {
        match self {
            Self::Normal => base,
            Self::Heavy => (base * 5 + 2) / 4,
            Self::Critical => base * 2,
        }
    }
    fn cooldown(self, magazine: bool) -> u32 {
        // Round milliseconds first as in upgrades.ts, then admit the
        // first 120 Hz tick at or beyond the live cooldown.
        let ms: u32 = if magazine { 1148 } else { 1350 };
        let halves = match self {
            Self::Normal => 2,
            Self::Heavy => 3,
            Self::Critical => 4,
        };
        (ms * halves * 120).div_ceil(2000)
    }
    fn pay(self, base: i32, prior: u32) -> i32 {
        let quarters = match self {
            Self::Normal => 4 + prior as i32,
            Self::Heavy => 3,
            Self::Critical => 2,
        };
        (base * quarters + 2) / 4
    }
}
pub fn load_limit(extended: bool) -> usize {
    LOAD_LIMIT + 4 * usize::from(extended)
}
fn slots(face: f32) -> usize {
    (((1280. - face) / CELL).round() as usize).clamp(8, MAX_SLOTS)
}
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

// Cell order is shared by the original physics bodies and the cargo cutouts.
pub fn cells(color: u8) -> [[f32; 2]; 4] {
    match color {
        0 => [[0., 0.], [1., 0.], [2., 0.], [3., 0.]],
        1 => [[0., 0.], [1., 0.], [0., 1.], [1., 1.]],
        2 => [[0., 0.], [1., 0.], [2., 0.], [1., 1.]],
        3 => [[1., 0.], [2., 0.], [0., 1.], [1., 1.]],
        4 => [[0., 0.], [1., 0.], [1., 1.], [2., 1.]],
        5 => [[0., 0.], [0., 1.], [1., 1.], [2., 1.]],
        _ => [[0., 1.], [1., 1.], [2., 1.], [2., 0.]],
    }
}

// Missing neighbors expose the same faces whether the press sheared
// a spring or a row sale removed its other end. Whole sprites rotate in
// the renderer. Tiny and bulk tiles stay upright at launch, so turn the
// face directions themselves for those loads.
pub(crate) fn cut_faces(cells: &[[f32; 2]], cell: u8, linked: u8, turn: u8) -> u8 {
    let [x, y] = cells[cell as usize];
    let mut mask = 0;
    for (i, [a, b]) in cells.iter().copied().enumerate() {
        if linked & (1 << i) != 0 {
            continue;
        }
        let (mut dx, mut dy) = (a - x, b - y);
        for _ in 0..turn {
            (dx, dy) = (-dy, dx);
        }
        mask |= match (dx, dy) {
            (-1., 0.) => 1,
            (1., 0.) => 2,
            (0., -1.) => 4,
            (0., 1.) => 8,
            _ => 0,
        };
    }
    mask
}

pub fn centroid(color: u8) -> [f32; 2] {
    let shape = cells(color);
    std::array::from_fn(|axis| shape.iter().map(|p| p[axis]).sum::<f32>() / 4.)
}

// Centering here keeps rotation independent of both cursor and guide.
pub fn offsets(color: u8, rotation: u8) -> [[f32; 2]; 4] {
    let shape = cells(color);
    let [cx, cy] = centroid(color);
    shape.map(|[x, y]| {
        let mut p = [(x - cx) * CELL, (y - cy) * CELL];
        for _ in 0..rotation {
            p = [-p[1], p[0]];
        }
        p
    })
}

const TOPOUT_Y: f32 = 96.;
const AT_REST_SQ: f32 = 150. * 150.;

fn wind_eligible(velocity: Vector<f32>) -> bool {
    velocity.norm_squared() >= 180. * 180.
}

// Pixels, seconds. Apply the same gravity + drag recurrence to launched
// bodies and preview. Rapier integrates the resulting velocity and contacts.
fn flight_velocity(v: Vector<f32>, wind: f32, airborne_only: bool) -> Vector<f32> {
    let wind = if airborne_only && !wind_eligible(v) {
        0.
    } else {
        wind
    };
    advance(v + vector![wind * DT, 0.])
}

// cannon.ts stepFlight uses one acceleration and one drag update per
// 60Hz frame. Rapier resolves the result in two 120Hz contact substeps.
fn shot_velocity(v: Vector<f32>, wind: f32, gravity: f32) -> Vector<f32> {
    (v + vector![wind / 60., 2200. * gravity / 60.]) * 0.988
}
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

    // A spring holds centers at a distance but allows each cell to spin.
    // Compare both ends of the shared edge after the same turn used by
    // the sprite. Solver jitter under half a chamfer needn't open a crack.
    fn shares_edge(self, other: Self, [dx, dy]: [f32; 2], turn: u8) -> bool {
        let ends = |pose: Self, side: f32| {
            let (s, c) = (pose.angle + f32::from(turn) * FRAC_PI_2).sin_cos();
            let normal = vector![c * dx - s * dy, s * dx + c * dy] * (CELL / 2.);
            let tangent = vector![-normal.y, normal.x];
            let mid = vector![pose.x, pose.y] + normal * side;
            [mid - tangent, mid + tangent]
        };
        ends(self, 1.)
            .into_iter()
            .zip(ends(other, -1.))
            .all(|(a, b)| (a - b).norm_squared() <= 1.5 * 1.5)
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

#[derive(Clone, Copy, Default)]
struct Cargo {
    shipment: u32,
    turn: u8,
    finish: u8,
    landed: Option<u32>,
    landed_half: u32,
    struck: bool,
    torn: u8, // Original neighbors whose shared face has already opened.
    swept: bool,
    blink: Option<u32>,
}

const SLAG: u8 = 4;
const TAR: u8 = 5;
const MAGNETIC: u8 = 6;
const GOLD: u8 = 7;
fn slot(h: RigidBodyHandle) -> usize {
    h.into_raw_parts().0 as usize
}
#[path = "aim.rs"]
mod aim;
pub use aim::special_cells;
#[path = "materials.rs"]
mod materials;
use materials::MaterialBelt;
mod bay;

pub(crate) fn initial_turn(shape: u8) -> u8 {
    [0, 0, 2, 0, 0, 3, 1][shape as usize]
}
mod trajectory;
use bay::Live;
#[cfg(test)]
#[path = "sim/tests.rs"]
mod live_tests;
mod objectives;
mod payload;

#[path = "grades.rs"]
mod grades;

// Rapier stores the world in bodies, colliders, contacts and joints. Its
// pipeline only owns scratch buffers, so an undo can start with empty scratch.
#[derive(Default)]
struct Scratch(PhysicsPipeline);
impl Clone for Scratch {
    fn clone(&self) -> Self {
        Self::default()
    }
}
#[derive(Default, Clone)]
pub struct Sim {
    live: Option<Live>,
    aim_steps: Option<f32>,
    config: Option<BayConfig>,
    bag: Option<Bag>,
    weather: Weather,
    previous: Vec<Option<Pose>>,
    cargo: Vec<Cargo>,
    spring_counts: Vec<u8>,
    elapsed: u32,
    mods: [bool; 10],
    charges: [u8; 2],
    armed: bool,
    bomb: Option<RigidBodyHandle>,
    press: RigidBodyHandle,
    tick: u32,
    pipeline: Scratch,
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
    since_shot: u32,
    step_load: Load,
    lines: u32,
    economy: Economy,
    funds: i32,
    chain: u32,
    launches: u32,
    serial: u32,
    finish: u8,
    lost: u32,
    remaining: u32,
    grace: u32,
    broke_since: Option<u32>,
    overtime_since: Option<u32>,
    quota_since: Option<u32>,
    last_full_advance: u32,
    last_clear: u32,
    fixture: bool,
    over: bool,
}

#[derive(Clone, Copy, Default)]
struct Weather {
    rng: Random,
    average: f64,
    current: f64,
    max: f64,
    gust: f64,
}

impl Weather {
    fn new(seed: u32, cfg: &BayConfig) -> Self {
        let mut rng = Random(seed ^ u32::from(cfg.bay).wrapping_mul(0x9e3779b9));
        let max = f64::from(cfg.wind_max);
        let average = if max == 0. {
            0.
        } else {
            (2. * rng.next() - 1.) * max
        };
        Self {
            rng,
            gust: max * 0.015,
            max,
            average,
            current: average,
        }
    }

    fn advance(&mut self, elapsed: u32) {
        // game.ts advances its seeded wind once per 60 Hz step.
        if self.max == 0. || !elapsed.is_multiple_of(2) {
            return;
        }
        let gust = self.gust;
        self.current += (2. * self.rng.next() - 1.) * gust;
        self.current += (self.average - self.current) * (1. - (-1.0_f64 / 300.).exp());
        let cap = self.max + 16. * gust;
        self.current = self.current.clamp(-cap, cap);
    }
}

impl Sim {
    pub fn from_config(seed: u32, cfg: &BayConfig) -> Self {
        let mut bag = Bag::new(seed, cfg.bay);
        let mut sim = Self {
            config: Some(*cfg),
            weather: Weather::new(seed, cfg),
            next: bag.draw(),
            bag: Some(bag),
            funds: cfg.funds,
            remaining: cfg.seconds * 120,
            economy: Economy {
                cost: cfg.cost,
                target: cfg.target,
                fine: cfg.fine,
                seconds: cfg.seconds,
            },
            since_shot: u32::MAX,
            ..Self::default()
        };
        sim.init_world();
        sim
    }

    fn empty(seed: u64) -> Self {
        Self::configured(seed, [false; 10], 1)
    }
    pub fn configured(seed: u64, mods: [bool; 10], tier: u8) -> Self {
        let economy = Economy::for_tier(tier);
        let mut s = Self {
            seed,
            economy,
            mods,
            next: 1,
            charges: [2, 3],
            funds: economy.cost * 8 + 60 * i32::from(mods[4]),
            since_shot: u32::MAX,
            remaining: (economy.seconds - u32::from(mods[7])) * 120,
            ..Self::default()
        };
        s.init_world();
        s
    }

    fn init_world(&mut self) {
        for (x, y, w, h) in [
            (640., 740., 680., 20.),
            (-20., 60., 20., 660.),
            (1300., 60., 20., 660.),
            (640., -620., 640., 20.),
        ] {
            // The shipped world has no ceiling. Side walls extend 600 px into the sky.
            if self.live.is_some() && y < 0. {
                continue;
            }
            self.shapes.insert(
                ColliderBuilder::cuboid(w, h)
                    .translation(vector![x, y])
                    .friction(0.5)
                    .build(),
            );
        }
        let (width, top) = (self.press_width(), self.press_top());
        let half_height = (720. - top) * 0.5;
        self.press = self.bodies.insert(
            RigidBodyBuilder::kinematic_position_based()
                .translation(vector![self.open() - width * 0.5, top + half_height])
                .build(),
        );
        self.shapes.insert_with_parent(
            ColliderBuilder::cuboid(width * 0.5, half_height)
                .friction(if self.live.is_some() { 1. } else { 0.3 })
                .build(),
            self.press,
            &mut self.bodies,
        );
        self.aim(1000., 680.);
    }
    #[cfg(test)]
    fn practice(seed: u64) -> Self {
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
    fn open(&self) -> f32 {
        if let Some(cfg) = self.config {
            return cfg.open;
        }
        OPEN - 80. * u8::from(self.mods[0]) as f32 + 40. * u8::from(self.mods[9]) as f32
    }
    fn target(&self) -> i32 {
        self.economy.target + 300 * i32::from(self.mods[5])
    }
    fn dwell(&self) -> u32 {
        if self.config.is_some() {
            0
        } else {
            WARN
        }
    }
    fn stroke(&self) -> u32 {
        if self.fit_room() {
            return STROKE;
        }
        if let Some(cfg) = self.config {
            let span = cfg.closed - cfg.open;
            let speed = cfg.press_speed * span / (4. * CELL);
            return 2 * (span / speed).ceil().max(1.) as u32;
        }
        (STROKE as f32 / (1. + 0.08 * (u8::from(self.mods[2]) + u8::from(self.mods[9])) as f32))
            .round() as u32
    }
    pub fn scrap_count(&self) -> usize {
        // The press and an airborne Demolition charge occupy no scrap slots.
        self.bodies.len()
            - 1
            - self
                .live
                .as_ref()
                .map_or(usize::from(self.bomb.is_some()), |l| l.bombs.len())
    }
    fn fits_shipment(&self) -> bool {
        self.live.is_some() || self.scrap_count() + 4 <= LIMIT
    }
    fn load(&self) -> Load {
        self.load_for(self.scrap_count())
    }
    fn pile_heat(&self, load: Load) -> f32 {
        if load == Load::Normal {
            return 0.;
        }
        // Follow the landing sound's first external contact. Several shots
        // can overlap, and a blast can remove just part of a flying shape.
        let airborne = self
            .in_flight
            .iter()
            .flatten()
            .chain(
                self.live
                    .iter()
                    .flat_map(|l| l.special_flights.iter().flatten()),
            )
            .filter(|&&h| self.bodies.contains(h))
            .count();
        match self.load_for(self.scrap_count() - airborne) {
            Load::Normal => 0.,
            Load::Heavy => 0.5,
            Load::Critical => 1.,
        }
    }
    fn load_for(&self, count: usize) -> Load {
        if let Some(l) = &self.live {
            return match l
                .level
                .pile_tiers
                .iter()
                .rposition(|t| count as i32 > t.cubes as i32 + l.level.pile_allowance)
            {
                None => Load::Normal,
                Some(0) => Load::Heavy,
                Some(_) => Load::Critical,
            };
        }
        let limit = load_limit(self.mods[0]);
        if count > limit + 16 {
            Load::Critical
        } else if count > limit {
            Load::Heavy
        } else {
            Load::Normal
        }
    }
    fn reload_ticks(&self) -> u32 {
        if let Some(l) = &self.live {
            let mult = self.tier(self.load()).map_or(1., |t| t.reload_mult);
            return (l.level.cooldown_ms as f32 * mult * 120. / 1000.).ceil() as u32;
        }
        self.load().cooldown(self.mods[3])
    }
    fn line_base(&self) -> i32 {
        self.config
            .map_or(100 + 15 * i32::from(self.mods[4]), |cfg| cfg.row)
    }
    fn speed(&self) -> f32 {
        if let Some(l) = &self.live {
            return l.level.launch_power;
        }
        if self.mods[1] {
            1.06
        } else {
            1.
        }
    }
    fn wind(&self) -> f32 {
        if self.config.is_some() {
            return self.weather.current as f32 * 3600. * self.wind_factor();
        }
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
    fn wind_factor(&self) -> f32 {
        self.live
            .as_ref()
            .map_or(1., |l| 1. - l.level.wind_assist.clamp(0., 0.95))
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
        self.bag
            .as_mut()
            .map_or_else(|| Self::take(&mut self.seed), Bag::draw)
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
                .angular_damping(if self.live.is_some() { 0.726 } else { 2. })
                // Low byte remains the shape for replay comparisons.
                .user_data(u128::from(color) | (u128::from(item) << 8))
                .build(),
        );
        let slot = h.into_raw_parts().0 as usize;
        if slot >= self.cargo.len() {
            self.cargo.resize(slot + 1, Cargo::default());
        }
        self.cargo[slot] = Cargo::default();
        let collider = if self.live.is_some() {
            // Measured with Bodies.rectangle(40,40,{chamfer:{radius:3}}).
            // Matter applies a 4x inertia scale to the chamfered polygon.
            // Using the default round-cuboid inertia makes loads spin too
            // freely and changes which corners can close a sale.
            let scale = match self.size() {
                2 => 0.7,
                5 => 1.35,
                _ => 1.,
            };
            ColliderBuilder::round_cuboid(17., 17., 3.)
                .mass_properties(MassProperties::new(
                    point![0., 0.],
                    1.581124 * scale,
                    1659.8997 * scale,
                ))
                .friction_combine_rule(CoefficientCombineRule::Min)
                .restitution_combine_rule(CoefficientCombineRule::Max)
        } else {
            ColliderBuilder::round_cuboid(17., 17., 2.9)
        };
        self.shapes.insert_with_parent(
            collider.friction(0.5).restitution(0.05).build(),
            h,
            &mut self.bodies,
        );
        h
    }
    pub fn trim(&mut self, angle: f32, power: f32) {
        if angle != 0. || power != 0. {
            self.aim_steps = None;
        }
        self.angle = (self.angle + angle).clamp(-FRAC_PI_3, FRAC_PI_3);
        self.power = (self.power + power).clamp(0., 1.);
    }
    pub fn cycle_finish(&mut self) {
        if self.config.is_none() && !self.over {
            self.finish = (self.finish + 1) % crate::model::FINISHES.len() as u8;
        }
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
        self.launch_at(self.angle, self.power)
    }
    fn launch_at(&self, angle: f32, power: f32) -> (Vector<f32>, Vector<f32>) {
        let dir = vector![angle.cos(), angle.sin()];
        (
            vector![PIVOT[0], PIVOT[1]] + dir * BARREL,
            dir * self.speed() * (MIN + power * RANGE),
        )
    }
    pub fn toggle_bomb(&mut self) -> Option<Event> {
        if self.over
            || self.quota_since.is_some()
            || (self.live.is_none() && self.bomb.is_some())
            || self.charges[1] == 0
        {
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
        if self.live.is_some() {
            return self.split_payload();
        }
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
        if let Some(t) = self.tier(self.load()) {
            return (self.economy.cost as f32 * t.cost_mult).round() as i32;
        }
        self.load()
            .price(self.economy.cost + i32::from(self.mods[6]))
    }
    pub fn fire(&mut self) -> Option<Event> {
        if !self.ready() {
            return None;
        }
        let (p, v) = self.launch();
        self.funds -= self.cost();
        if self.armed {
            let h = self
                .bodies
                .insert(RigidBodyBuilder::dynamic().translation(p).linvel(v).build());
            self.shapes.insert_with_parent(
                ColliderBuilder::ball(CELL * 0.45).build(),
                h,
                &mut self.bodies,
            );
            self.bomb = Some(h);
            if let Some(l) = &mut self.live {
                l.bombs.push((h, self.elapsed));
            }
            self.charges[1] -= 1;
            self.armed = false;
        } else if self.live.is_some() {
            self.launch_payload(p, v);
        } else {
            let points = offsets(self.next, self.rotation);
            let group = std::array::from_fn(|i| {
                let [dx, dy] = points[i];
                self.spawn_item(p + vector![dx, dy], v, self.next, i as u8)
            });
            self.serial += 1;
            for h in group {
                let cargo = &mut self.cargo[h.into_raw_parts().0 as usize];
                cargo.shipment = self.serial;
                cargo.turn = self.rotation;
                cargo.finish = self.finish;
            }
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
            self.in_flight.push(group);
            self.next = self.draw();
            self.rotation = 0;
        }
        self.aim_steps = None;
        self.launches += 1;
        self.since_shot = 0;
        Some(Event::Shot)
    }
    pub(crate) fn ready(&self) -> bool {
        self.launches_left() != 0
            && (self.pieces_left() != 0 || self.armed)
            && self.remaining > 0
            && self.since_shot >= self.reload_ticks()
            && self.funds >= self.cost()
            && !self.over
            && self.overtime_since.is_none()
            && self.quota_since.is_none()
            && self.fits_shipment()
    }
    pub fn scene(&self) -> Scene {
        self.render_scene(1.)
    }
    pub fn render_scene(&self, alpha: f32) -> Scene {
        self.frame_scene(alpha, None)
    }
    pub fn desktop_scene(&self, alpha: f32, target: Option<[f32; 2]>, loft: f32) -> Scene {
        self.frame_scene(alpha, Some(self.display_guide(target, loft)))
    }
    // Once part of a load is gone, a surviving spring can let its faces
    // twist apart, then pull them flush again. Record the first opening at
    // physics rate. Interpolation must never decide whether a seam healed.
    fn remember_tears(&mut self) {
        if self.live.is_none() || self.impulse.is_empty() {
            return;
        }
        let size = self.size();
        let full = size * (size - 1) / 2;
        self.spring_counts.clear();
        self.spring_counts.resize(self.serial as usize + 1, 0);
        for (id, joint) in self.impulse.iter() {
            if !self.welded(id) {
                self.spring_counts[self.cargo[slot(joint.body1)].shipment as usize] += 1;
            }
        }
        let cell = |h: RigidBodyHandle| (self.bodies[h].user_data >> 8) as u8;
        for (id, joint) in self.impulse.iter() {
            let (a, b) = (joint.body1, joint.body2);
            let cargo = self.cargo[slot(a)];
            if cargo.shipment == 0
                || self.spring_counts[cargo.shipment as usize] == full
                || self.welded(id)
                || cargo.torn & (1 << cell(b)) != 0
            {
                continue;
            }
            let color = self.bodies[a].user_data as u8;
            let positions: &[_] = if size == 4 {
                &cells(color)
            } else {
                special_cells(color, size)
            };
            let [x, y] = positions[cell(a) as usize];
            let [u, v] = positions[cell(b) as usize];
            let (dx, dy) = (u - x, v - y);
            if dx.abs() + dy.abs() == 1.
                && !Pose::read(a, &self.bodies[a]).shares_edge(
                    Pose::read(b, &self.bodies[b]),
                    [dx, dy],
                    cargo.turn,
                )
            {
                self.cargo[slot(a)].torn |= 1 << cell(b);
                self.cargo[slot(b)].torn |= 1 << cell(a);
            }
        }
    }

    fn frame_scene(&self, alpha: f32, display: Option<(Vec<[f32; 2]>, f32, f32)>) -> Scene {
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
        let mut guide;
        let mut angle = self.angle;
        let mut power = self.power;
        if let Some(projection) = display {
            (guide, angle, power) = projection;
        } else if self.live.is_some() {
            guide = self.live_guide();
        } else {
            guide = Vec::with_capacity(240 / DOT_INTERVAL);
            let (mut p, mut v) = self.launch();
            let mut weather = self.weather;
            for i in 0..240 {
                if p.y > 700. || p.x > 1260. {
                    break;
                }
                if i % DOT_INTERVAL == 0 {
                    guide.push([p.x, p.y]);
                }
                weather.advance(self.elapsed + i as u32);
                let wind = if self.config.is_some() {
                    weather.current as f32 * 3600. * self.wind_factor()
                } else {
                    self.wind()
                };
                v = flight_velocity(v, wind, self.config.is_some());
                p += v * DT;
            }
        }
        // Read the live graph after the solver, press, clears and Demolition.
        // Neither contact nor proximity implies that a seam is broken or joined.
        let cell = |h: RigidBodyHandle| (self.bodies[h].user_data >> 8) as u8;
        let mut linked = vec![0u8; self.cargo.len()];
        let mut joints = vec![0u8; self.serial as usize + 1];
        for (id, joint) in self.impulse.iter() {
            if self.welded(id) {
                continue;
            }
            let (a, b) = (joint.body1, joint.body2);
            let (ca, cb) = (self.cargo[slot(a)], self.cargo[slot(b)]);
            // Keep the outline stable for the entire loss warning, including
            // the frames where the blinking cell is drawn again.
            if ca.blink.is_none() && cb.blink.is_none() {
                linked[slot(a)] |= (1 << cell(b)) & !ca.torn;
                linked[slot(b)] |= (1 << cell(a)) & !cb.torn;
            }
            joints[self.cargo[slot(a)].shipment as usize] += 1;
        }
        // The four body axes can rotate independently on distance springs.
        // Fit a single angle to their interpolated centers while all six
        // links survive. The tile offset already includes the launch turn.
        let mut fit = vec![];
        let size = self.size();
        if self.live.is_some() && self.size() == 4 {
            fit.resize(joints.len(), (0_f32, 0_f32, 0_u8));
            for (h, b) in self.bodies.iter().filter(|(h, _)| self.has_cargo(*h)) {
                let c = self.cargo[slot(h)];
                let i = c.shipment as usize;
                if i == 0 || joints[i] == 0 {
                    continue;
                }
                if joints[i] != 6 || c.blink.is_some() {
                    continue;
                }
                let [x, y] = offsets(b.user_data as u8, c.turn)[cell(h) as usize];
                let p = pose(h, b);
                fit[i].0 += x * p.x + y * p.y;
                fit[i].1 += x * p.y - y * p.x;
                fit[i].2 += 1;
            }
        }
        let visible = |h| {
            self.has_cargo(h)
                && self.cargo[slot(h)]
                    .blink
                    .is_none_or(|t| ((self.elapsed - t) * 1000 / 120 / 160).is_multiple_of(2))
        };
        let mut blocks = Vec::with_capacity(self.bodies.len());
        blocks.extend(
            self.bodies
                .iter()
                .filter(|(h, _)| visible(*h))
                .map(|(h, b)| {
                    let p = pose(h, b);
                    let cargo = self.cargo[slot(h)];
                    let color = b.user_data as u8;
                    let whole = fit.get(cargo.shipment as usize).filter(|f| f.2 == 4);
                    Block {
                        struck: cargo.finish != CRYO || cargo.struck,
                        slow: b.linvel().norm_squared() <= SETTLE_SPEED_SQ,
                        x: p.x,
                        y: p.y,
                        angle: whole.map_or(p.angle, |(dot, cross, _)| cross.atan2(*dot)),
                        color,
                        item: if self.live.is_some() && (cargo.shipment == 0 || self.size() != 4) {
                            Item::Special {
                                finish: cargo.finish,
                                cuts: if cargo.shipment == 0 {
                                    0
                                } else {
                                    cut_faces(
                                        special_cells(color, size),
                                        cell(h),
                                        linked[slot(h)],
                                        cargo.turn,
                                    )
                                },
                            }
                        } else if cargo.shipment == 0 {
                            Item::Scrap(cell(h))
                        } else {
                            Item::Cargo {
                                cell: cell(h),
                                turn: cargo.turn,
                                finish: cargo.finish,
                                linked: linked[slot(h)],
                                intact: if self.live.is_some() {
                                    whole.is_some()
                                } else {
                                    joints[cargo.shipment as usize]
                                        == if color == 1 { 4 } else { 3 }
                                },
                            }
                        },
                    }
                }),
        );
        let mut seed = self.seed;
        let mut bag = self.bag;
        let load = self.load();
        let mut scene = Scene {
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
            reload: (self.since_shot as f32 / self.reload_ticks().max(1) as f32).min(1.),
            lost: self.lost,
            won: if self.config.is_some() {
                self.over && self.quota_since.is_some()
            } else {
                !self.fixture && self.funds >= self.target()
            },
            queue: std::array::from_fn(|_| {
                bag.as_mut()
                    .map_or_else(|| Self::take(&mut seed), Bag::draw)
            }),
            press_x: pose(self.press, &self.bodies[self.press]).x + self.press_width() * 0.5,
            // A continuous press warns during the end of retraction.
            warning: self.tick <= self.dwell()
                || (self.config.is_some() && self.tick + WARN >= 2 * self.stroke()),
            pressing: self.pressing(),
            blocks,
            finish: self.finish,
            overloaded: load != Load::Normal,
            severe: load == Load::Critical,
            pile_heat: self.pile_heat(load),
            row_pay: self.pay_for(load, self.line_base()),
            slots: self
                .slots_at(self.bodies[self.press].translation().x + self.press_width() * 0.5),
            guide,
            angle,
            power,
            lines: self.lines,
            ready: self.ready(),
            next: self.next,
            rotation: self.rotation,
            overtime: self.overtime_since.is_some(),
            broke: self.broke_since.is_some() && self.quota_since.is_none(),
            settling: !self.over && (self.overtime_since.is_some() || self.quota_since.is_some()),
            over: self.over,
            ..Scene::default()
        };
        self.fill_scene(&mut scene);
        if let Some(l) = &self.live {
            scene.bombs = l
                .bombs
                .iter()
                .map(|&(h, _)| {
                    let p = pose(h, &self.bodies[h]);
                    [p.x, p.y]
                })
                .collect();
        }
        scene
    }
    pub fn step(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        if self.over {
            return events;
        }
        if let Some(l) = &mut self.live {
            events.append(&mut l.effects);
        }
        let was_ready = self.ready();
        self.since_shot = self.since_shot.saturating_add(1);
        // Price the crush before a blast or clear can lower this tick's load.
        let tier = self.load();
        if tier > self.step_load {
            self.chain = 0;
            if let Some(l) = &mut self.live {
                l.stats.congested = true;
            }
            events.push(Event::Overload(
                self.bodies[self.press].translation().x + self.press_width() * 0.5,
            ));
        }
        self.step_load = tier;
        self.weather.advance(self.elapsed);
        if self.elapsed.is_multiple_of(2) {
            self.step_auto(&mut events);
        }
        let wind = self.wind();
        let gated = self.config.is_some();
        let mut primed = Vec::new();
        let (width, top) = (self.press_width(), self.press_top());
        let bombs = self
            .live
            .as_ref()
            .map(|l| l.bombs.as_slice())
            .unwrap_or_default();
        let drag = self.rigid_drag();
        for (h, b) in self.bodies.iter_mut() {
            let slot = h.into_raw_parts().0 as usize;
            if slot >= self.previous.len() {
                self.previous.resize(slot + 1, None);
            }
            self.previous[slot] = Some(Pose::read(h, b));
            if b.is_dynamic()
                && Some(h) != self.bomb
                && !bombs.iter().any(|&(id, _)| h == id)
                && (self.cargo[slot].finish == VOLATILE
                    || (self.live.is_some() && matches!(self.cargo[slot].finish, CRYO | TAR)))
            {
                primed.push(h);
            }
            if b.is_dynamic() && !b.is_sleeping() {
                if let Some(l) = &self.live {
                    if self.elapsed.is_multiple_of(2) {
                        // Match Matter and the live guide. Gravity follows drag.
                        let v = shot_velocity(*b.linvel(), 0., 0.);
                        b.set_linvel(v + vector![0., 2200. * l.level.gravity / 60.], false);
                    }
                } else {
                    b.set_linvel(flight_velocity(*b.linvel(), wind, gated), false);
                }
            }
        }
        let stroke = self.stroke();
        self.elapsed += 1;
        let dwell = self.dwell();
        let advance_clock = if self.fit_room() {
            false
        } else if let Some(l) = &mut self.live {
            l.press_credit += if self.tick < stroke { drag } else { 1. };
            if l.press_credit >= 1. {
                l.press_credit -= 1.;
                true
            } else {
                false
            }
        } else {
            true
        };
        if advance_clock {
            self.tick = (self.tick + 1) % (dwell + 2 * stroke);
        }
        if advance_clock && self.tick + STROKE_LEAD == dwell + stroke {
            events.push(Event::Sound(Cue::PressStroke));
        }
        let phase = self.tick.saturating_sub(dwell);
        let advance = phase.min(2 * stroke - phase) as f32 / stroke as f32;
        let face = self.open() + advance * (self.config.map_or(CLOSED, |c| c.closed) - self.open());
        self.bodies[self.press]
            .set_next_kinematic_translation(vector![face - width * 0.5, (720. + top) * 0.5]);
        let params = IntegrationParameters {
            dt: DT,
            length_unit: CELL,
            ..Default::default()
        };
        // Matter reads relative speed at collision start. After the Rapier
        // solve the same pair may already be stationary.
        let mut speeds = Vec::new();
        let mut existing = Vec::new();
        if !primed.is_empty() {
            speeds.resize(self.previous.len(), Vector::zeros());
            for (h, b) in self.bodies.iter() {
                speeds[h.into_raw_parts().0 as usize] = *b.linvel();
            }
            speeds[self.press.into_raw_parts().0 as usize].x =
                (face - width * 0.5 - self.bodies[self.press].translation().x) / DT;
            existing.extend(self.volatile_contacts(&primed));
        }
        self.pipeline.0.step(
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

        // Game.applyWind accelerates airborne pieces after the reference
        // step. The resulting velocity enters the next drag update.
        if self.live.is_some() && self.elapsed.is_multiple_of(2) && wind != 0. {
            for (_, b) in self.bodies.iter_mut() {
                if b.is_dynamic() && wind_eligible(*b.linvel()) {
                    b.set_linvel(*b.linvel() + vector![wind / 60., 0.], false);
                }
            }
        }
        // Only the first contact outside a shipment earns an impact.
        let mut flying = |group: &[RigidBodyHandle]| {
            // A blast can remove just one corner in flight. Keep tracking
            // the surviving cells until they land or the last one is gone.
            let mut airborne = false;
            for h in group {
                let Some(b) = self.bodies.get(*h) else {
                    continue;
                };
                airborne = true;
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
                    if parent == Some(self.press) && b.translation().y < top + CELL * 0.5 {
                        events.push(Event::Sound(Cue::PressHit));
                    }
                    events.push(Event::Impact(b.translation().x, b.translation().y));
                    return false;
                }
            }
            airborne
        };
        self.in_flight.retain(|group| flying(group));
        if let Some(l) = &mut self.live {
            l.special_flights.retain(|group| flying(group));
        }
        if !primed.is_empty() {
            if self.live.is_some() {
                self.reactions(&primed, &existing, &speeds, &mut events);
            } else {
                self.resolve_volatile(&primed, &existing, &speeds, &mut events);
            }
        }
        if self.live.is_some() {
            self.detonate_bombs(&mut events);
        }
        self.fracture(face, &mut events);
        if self.live.is_none() {
            self.detonate_on_contact(&mut events);
        }
        let lost_before = self.lost;
        let lines_before = self.lines;
        self.settle(&mut events);
        self.remember_tears();
        if self.lost != lost_before {
            events.push(Event::Sound(Cue::PieceLost));
        }
        if self.remaining != u32::MAX {
            self.remaining = self.remaining.saturating_sub(1);
        }
        if self.config.is_some() {
            if advance_clock && self.tick == stroke {
                if self.live.is_some() {
                    self.sample_field();
                }
                self.last_full_advance = self.elapsed;
            }
            if advance_clock && (self.tick == stroke || self.tick == 0) {
                if let Some(l) = &mut self.live {
                    l.half_cycle += 1;
                }
            }
            if self.lines != lines_before {
                if let Some(l) = &mut self.live {
                    l.sample.clear();
                    l.quiet = false;
                }
                self.last_clear = self.elapsed;
            }
            self.over = self.campaign_finished(&mut events);
        } else {
            self.grace = if self.funds < self.cost() {
                self.grace + 1
            } else {
                0
            };
            self.over = !self.fits_shipment()
                || (!self.fixture
                    && (self.grace >= 840 || self.remaining == 0 || self.funds >= self.target()));
            if self.over && self.funds < self.target() {
                if self.remaining == 0 {
                    events.push(Event::Sound(Cue::TimeUp));
                } else if self.grace >= 840 {
                    events.push(Event::Sound(Cue::Broke));
                }
            }
        }
        if !was_ready && self.ready() {
            events.push(Event::Sound(Cue::ReloadReady));
        }
        if !self.over && (1..=20 * 120).contains(&self.remaining) {
            let interval = if self.remaining <= 10 * 120 { 60 } else { 120 };
            if self.remaining.is_multiple_of(interval)
                && !(self.bonus_play() && self.objective_met())
            {
                events.push(Event::Sound(Cue::TimeLow));
            }
        }
        events
    }

    fn cargo_at_rest(&self) -> bool {
        // game.ts isAtRest compares against 2.5 px per 60 Hz frame.
        self.bodies
            .iter()
            .all(|(_, b)| !b.is_dynamic() || b.linvel().norm_squared() < AT_REST_SQ)
    }

    fn campaign_finished(&mut self, events: &mut Vec<Event>) -> bool {
        if self.fit_room() {
            return self.finish_fit(events);
        }
        let timed_song = self.live.as_ref().is_some_and(|l| l.level.song_ticks > 0);
        let met = self.objective_met();
        if timed_song && met {
            // Remember the first crossing for the score breakdown only.
            // Every clear pays once, even if spending takes us below quota.
            self.live
                .as_mut()
                .unwrap()
                .first_quota_lines
                .get_or_insert(self.lines);
        }
        // Classic bays lock as soon as the target is met. A song bay must
        // survive until the final press and still cover the target then.
        let last_beat = timed_song && self.remaining == 0;
        if met && self.quota_since.is_none() && (!timed_song || last_beat) {
            if let Some(l) = &mut self.live {
                l.stats.full_chain = l.crushes > 0
                    && self.chain == l.crushes
                    && self.lost == 0
                    && !l.stats.congested;
            }
            self.quota_since = Some(self.elapsed);
            if !timed_song {
                events.push(Event::Sound(Cue::Settle));
            }
        }
        if last_beat {
            if !met {
                events.push(Event::Sound(Cue::TimeUp));
            }
            return true;
        }
        if let Some(start) = self.quota_since {
            return self.elapsed - start > 4 * 120
                || (self.last_full_advance > start && self.cargo_at_rest());
        }
        if self.live.is_some()
            && self.bodies.iter().any(|(h, b)| {
                self.has_cargo(h)
                    && b.translation().y < TOPOUT_Y
                    && b.linvel().norm_squared() < AT_REST_SQ
            })
        {
            return true;
        }
        if !self.fits_shipment() {
            return true;
        }

        let cycle = 2 * self.stroke();
        const BACKSTOP: u32 = 30 * 120;
        const BROKE_CUE_TICKS: u32 = 9600 * 120 / 1000;
        const TIME_UP_CUE_TICKS: u32 = 12 * 120;
        if self.funds >= self.cost() {
            self.broke_since = None;
        } else if let Some(start) = self.broke_since {
            // The 9.6s cue and one round trip plus two seconds are both floors.
            // Motion after latching cannot reset the countdown.
            let elapsed = self.elapsed - start;
            let floor = (cycle + 2 * 120).clamp(BROKE_CUE_TICKS, BACKSTOP);
            if elapsed > floor && (self.last_full_advance > start || elapsed > BACKSTOP) {
                return true;
            }
        } else if self.cargo_at_rest() {
            self.broke_since = Some(self.elapsed);
            events.push(Event::Sound(Cue::Broke));
        }

        if let Some(done) = self.exhaustion() {
            return done;
        }
        if self.remaining > 0 {
            return false;
        }
        let start = *self.overtime_since.get_or_insert_with(|| {
            events.push(Event::Sound(Cue::TimeUp));
            self.elapsed
        });
        let elapsed = self.elapsed - start;
        // A full advance after the last payout must find a resting field.
        // Keep the window open through the 12s cue, with the web game's
        // six-cycle backstop for a pile which never settles.
        elapsed >= TIME_UP_CUE_TICKS
            && (elapsed > (6 * cycle).min(BACKSTOP)
                || (self.last_full_advance > start.max(self.last_clear) && self.cargo_at_rest()))
    }

    fn fracture(&mut self, face: f32, events: &mut Vec<Event>) {
        if self.live.is_some() {
            self.fracture_payload(face, events);
            return;
        }
        let advancing = (self.dwell()..=self.dwell() + self.stroke()).contains(&self.tick);
        // Rapier fixed joints expose solver impulse rather than Matter's stretch.
        // Preserve the prototype impact calibration at the first bay and scale
        // that impulse threshold by the original bay-to-bay stretch ratio.
        let break_speed = BREAK_SPEED * self.config.map_or(1., |c| c.joint_stretch / 2.2);
        let mut torn = Vec::new();
        for (id, joint) in self.impulse.iter() {
            // pieces.ts exempts rebar from both impact and press fracture.
            if self.cargo[joint.body1.into_raw_parts().0 as usize].finish == REBAR {
                continue;
            }
            let a = &self.bodies[joint.body1];
            let b = &self.bodies[joint.body2];
            let pressed =
                |p: &Vector<f32>| advancing && p.y > PRESS_TOP && (p.x - face).abs() <= CELL * 0.55;
            // Normalize the linear impulse by one item's mass. Angular
            // impulse uses different units and would snap a glancing hit.
            let stress = joint.impulses.xy().norm_squared();
            if stress > (break_speed * a.mass()).powi(2)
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

    fn volatile_contacts<'a>(
        &'a self,
        primed: &'a [RigidBodyHandle],
    ) -> impl Iterator<Item = (RigidBodyHandle, ColliderHandle)> + 'a {
        primed.iter().flat_map(|&h| {
            let c = self.bodies[h].colliders()[0];
            self.narrow
                .contact_pairs_with(c)
                .filter(|p| p.has_any_active_contact)
                .map(move |p| {
                    (
                        h,
                        if p.collider1 == c {
                            p.collider2
                        } else {
                            p.collider1
                        },
                    )
                })
        })
    }

    fn resolve_volatile(
        &mut self,
        primed: &[RigidBodyHandle],
        existing: &[(RigidBodyHandle, ColliderHandle)],
        speeds: &[Vector<f32>],
        events: &mut Vec<Event>,
    ) {
        // Stock lineClear.ts uses pixels per 60 Hz frame and a 1.6-cell blast.
        const TRIGGER: f32 = 22. * 60.;
        const RADIUS: f32 = 1.6 * CELL;
        let speed = |h: RigidBodyHandle| speeds[h.into_raw_parts().0 as usize];
        let mut centers = Vec::new();
        for (h, other) in self.volatile_contacts(primed) {
            if existing.contains(&(h, other)) {
                continue;
            }
            let parent = self.shapes[other].parent();
            // primedLanding selects the earlier cube once for a pair of
            // volatile bodies. Arena slots can be reused in any order.
            let order = |id: RigidBodyHandle| {
                (
                    self.cargo[id.into_raw_parts().0 as usize].shipment,
                    self.bodies[id].user_data >> 8,
                )
            };
            if parent.is_some_and(|id| primed.contains(&id) && order(id) < order(h)) {
                continue;
            }
            let v = parent.map_or_else(Vector::zeros, speed);
            if (speed(h) - v).norm_squared() >= TRIGGER * TRIGGER {
                centers.push(*self.bodies[h].translation());
            }
        }
        if centers.is_empty() {
            return;
        }
        // Simultaneous detonations share a victim list and one bill.
        let mut removed = Vec::new();
        let mut sum = Vector::zeros();
        for (h, b) in self.bodies.iter() {
            if b.is_dynamic()
                && Some(h) != self.bomb
                && centers
                    .iter()
                    .any(|p| (b.translation() - p).norm_squared() <= RADIUS * RADIUS)
            {
                removed.push(h);
                sum += b.translation();
            }
        }
        let center = sum / removed.len() as f32;
        let per_cube = (self.economy.fine + 2) / 4;
        self.funds = (self.funds - removed.len() as i32 * per_cube).max(0);
        self.remove_and_wake(removed);
        events.push(Event::Volatile(center.x, center.y));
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

    fn pressing(&self) -> bool {
        (self.dwell() + 1..=self.dwell() + self.stroke()).contains(&self.tick)
    }
    fn settle(&mut self, events: &mut Vec<Event>) {
        if self.live.is_some() {
            self.settle_bay(events);
            return;
        }
        let pressing = self.pressing();
        let assist = if self.mods[2] { 1.6 } else { 1. };
        let back = self.bodies[self.press].translation().x - PRESS_WIDTH * 0.5;
        let face = back + PRESS_WIDTH;
        let needed = slots(face);
        let mut rows = [[None; MAX_SLOTS]; 9];
        let mut duplicate = [false; 9];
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
                self.funds = (self.funds - self.economy.fine).max(0);
                self.chain = 0;
                continue;
            }
            if b.linvel().norm_squared() >= SETTLE_SPEED_SQ {
                continue;
            }
            self.cargo[h.into_raw_parts().0 as usize]
                .landed
                .get_or_insert(self.elapsed);
            if !pressing {
                continue;
            }
            let col = ((1260. - p.x) / CELL).round();
            let row = ((700. - p.y) / CELL).round();
            let dx = 1260. - col * CELL - p.x;
            let dy = 700. - row * CELL - p.y;
            let angle = b.rotation().angle();
            let delta = (angle / FRAC_PI_2).round() * FRAC_PI_2 - angle;
            // Match lineClear.ts zoneGrid and settleZoneCubes at twice
            // the original tick rate. Never pull the next column into play.
            if !(0.0..9.).contains(&row) || p.x <= face - CELL * 0.5 || dy.abs() > 18. {
                continue;
            }
            let in_zone = (0.0..needed as f32).contains(&col);
            if in_zone && dx.abs() > 0.0001 {
                let nudge = 0.25 * assist;
                b.set_translation(p + vector![dx.clamp(-nudge, nudge), 0.], true);
            }
            let turn = if delta.abs() <= 0.65 && delta.abs() > 0.0001 {
                delta.clamp(-0.01 * assist, 0.01 * assist)
            } else {
                0.
            };
            if turn != 0. {
                b.set_rotation(Rotation::new(angle + turn), true);
            }
            if in_zone
                && (1260. - col * CELL - b.translation().x).abs() <= 12.
                && dy.abs() <= 12.
                && (delta - turn).abs() < 0.2
            {
                let r = row as usize;
                if rows[r][col as usize].replace(h).is_some() {
                    duplicate[r] = true;
                }
            }
        }
        // One advance of the combo per crush, even when several rows sell.
        let before = self.lines;
        for (row, slots) in rows.iter().enumerate() {
            if !duplicate[row] && slots[..needed].iter().all(Option::is_some) {
                removed.extend(slots[..needed].iter().flatten());
                self.lines += 1;
                let (grade, base) = self.grade(&slots[..needed]);
                let pay = self.step_load.pay(base, self.chain);
                self.funds += pay;
                events.push(Event::Clear {
                    y: 700. - row as f32 * CELL,
                    slots: needed,
                    pay,
                    grade,
                });
            }
        }
        if self.lines > before {
            self.chain += 1;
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
    fn quota_waits_for_the_next_crush_and_keeps_its_income() {
        let cfg = crate::rules::derive(1, 1, 0, 0, 0);
        let mut sim = Sim::from_config(140, &cfg);
        // Twelve slots span the opening bay. Only eight are needed at full
        // advance. The upper row can sell only after the press narrows the bay.
        for col in 0..12 {
            sim.spawn(vector![1260. - col as f32 * CELL, 700.], Vector::zeros(), 0);
            if col < 8 {
                sim.spawn(vector![1260. - col as f32 * CELL, 660.], Vector::zeros(), 0);
            }
        }
        sim.funds = cfg.target - 1;
        sim.step();
        let crossing = sim.scene();
        assert_eq!(crossing.lines, 1);
        assert!(crossing.settling && !crossing.over && !crossing.won);
        assert!(sim.fire().is_none());
        for _ in 0..=4 * 120 {
            sim.step();
        }
        let paid = sim.scene();
        assert!(paid.over && paid.won);
        assert_eq!(paid.lines, 2);
        assert!(paid.funds > crossing.funds);
    }

    #[test]
    fn quota_stays_won_after_a_spill_in_the_settlement_window() {
        let cfg = crate::rules::derive(1, 1, 0, 0, 0);
        let mut sim = Sim::from_config(140, &cfg);
        sim.funds = cfg.target;
        sim.step();
        assert!(sim.scene().settling);
        sim.spawn(vector![400., 490.], Vector::zeros(), 0);
        for _ in 0..=4 * 120 {
            sim.step();
        }
        let scene = sim.scene();
        assert_eq!((scene.lost, scene.funds), (1, cfg.target - cfg.fine));
        assert!(scene.over && scene.won && !scene.settling);
    }

    #[test]
    fn campaign_clock_keeps_the_last_paid_shipment_in_play() {
        let cfg = crate::rules::derive(1, 1, 0, 0, 0);
        let mut sim = Sim::from_config(140, &cfg);
        for col in 0..6 {
            sim.spawn(vector![1260. - CELL * col as f32, 700.], Vector::zeros(), 1);
        }
        sim.next = 1;
        sim.funds = cfg.target - 1;
        sim.remaining = 1;
        sim.fire().unwrap();
        // Pose the paid shipment just above the two vacant slots, still falling
        // when the last tick of the clock elapses.
        for (h, [dx, dy]) in sim.in_flight[0].into_iter().zip(offsets(1, 0)) {
            sim.bodies[h].set_translation(vector![1000. + dx, 640. + dy], true);
            sim.bodies[h].set_linvel(vector![0., 250.], true);
        }
        let events = sim.step();
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Sound(Cue::TimeUp))));
        assert!(sim.scene().settling);
        for _ in 0..800 {
            assert!(sim.fire().is_none());
            sim.step();
            if sim.over {
                break;
            }
        }
        assert!(sim.scene().won);
        assert!(!sim.scene().settling);
    }

    #[test]
    fn campaign_broke_waits_for_motion_and_allows_recovery() {
        let cfg = crate::rules::derive(1, 1, 0, 0, 0);
        let mut sim = Sim::from_config(140, &cfg);
        sim.funds = cfg.cost;
        sim.fire().unwrap();
        assert!(!sim
            .step()
            .iter()
            .any(|e| matches!(e, Event::Sound(Cue::Broke))));
        let mut latched = false;
        for _ in 0..1000 {
            if sim
                .step()
                .iter()
                .any(|e| matches!(e, Event::Sound(Cue::Broke)))
            {
                latched = true;
                break;
            }
        }
        assert!(latched && !sim.over);
        for col in 0..8 {
            sim.spawn(vector![1260. - CELL * col as f32, 700.], Vector::zeros(), 1);
        }
        for _ in 0..2400 {
            sim.step();
        }
        assert!(sim.ready());
    }

    #[test]
    fn campaign_broke_requires_a_new_press_or_the_backstop() {
        let mut sim = Sim::from_config(140, &crate::rules::derive(1, 1, 0, 0, 0));
        sim.funds = 0;
        sim.elapsed = 100;
        sim.last_full_advance = sim.elapsed;
        let mut events = Vec::new();
        assert!(!sim.campaign_finished(&mut events));
        sim.elapsed += 1200;
        assert!(!sim.campaign_finished(&mut events));
        sim.last_full_advance = sim.elapsed;
        assert!(sim.campaign_finished(&mut events));
        sim.last_full_advance = 100;
        sim.elapsed = 100 + 30 * 120 + 1;
        assert!(sim.campaign_finished(&mut events));
        assert!(matches!(events.as_slice(), [Event::Sound(Cue::Broke)]));
    }

    #[test]
    fn campaign_overtime_on_an_empty_bay_has_one_cue_and_a_verdict() {
        let cfg = crate::rules::derive(1, 1, 0, 0, 0);
        let mut sim = Sim::from_config(140, &cfg);
        sim.remaining = 1;
        let mut time_up = 0;
        for _ in 0..12 * 120 {
            time_up += sim
                .step()
                .iter()
                .filter(|e| matches!(e, Event::Sound(Cue::TimeUp)))
                .count();
            assert!(!sim.over && !sim.ready());
        }
        sim.step();
        assert!(sim.over && !sim.scene().won);
        assert_eq!(time_up, 1);
    }

    #[test]
    fn continuous_press_warns_before_reversing() {
        let mut sim = Sim::from_config(140, &crate::rules::derive(1, 1, 0, 0, 0));
        let warn = 2 * sim.stroke() - WARN;
        for _ in 0..warn - 1 {
            sim.step();
        }
        assert!(!sim.scene().warning);
        sim.step();
        assert!(sim.scene().warning);
        assert!(!sim.scene().pressing);
        for _ in 0..=WARN {
            sim.step();
        }
        assert!(sim.scene().pressing);
        assert!(!sim.scene().warning);
    }

    #[test]
    fn campaign_gusts_follow_the_preview_without_dealing_extra_shipments() {
        let cfg = crate::rules::derive(4, 1, 0, 0, 0);
        let mut sim = Sim::from_config(140, &cfg);
        sim.aim(1100., 550.);
        let scene = sim.scene();
        let before = sim.wind();
        sim.rotate();
        for _ in 0..3 {
            sim.rotate();
        }
        let guide = sim.scene().guide;
        assert_eq!(sim.scene().rotation, scene.rotation);
        sim.fire().unwrap();
        assert_eq!(sim.scene().next, scene.queue[0]);
        for expected in guide.iter().take(16) {
            let blocks = sim.scene().blocks;
            let center = blocks
                .iter()
                .fold(Vector::zeros(), |sum, b| sum + vector![b.x, b.y])
                / 4.;
            assert!((center.x - expected[0]).hypot(center.y - expected[1]) < 0.25);
            for _ in 0..DOT_INTERVAL {
                sim.step();
            }
        }
        assert_ne!(sim.wind(), before);
        assert!(sim.scene().press_x > cfg.open);
    }

    #[test]
    fn run_setup_changes_real_outputs_and_resets() {
        let mut s = Sim::configured(140, [true; 10], 1);
        let a = s.scene();
        assert_eq!((a.seconds, a.target, a.funds, a.cost), (179, 1380, 220, 21));
        assert_eq!(a.press_x, 760.);
        assert_eq!(a.mods, [true; 10]);
        s.fire();
        for _ in 0..138 {
            s.step();
        }
        assert!(s.scene().ready);
        assert_eq!(s.scene().funds, 199);
        for _ in 138..280 {
            s.step();
        }
        assert!(!s.scene().pressing);
        let fresh = Sim::practice(140).scene();
        assert_eq!(fresh.mods, [false; 10]);
    }
    #[test]
    fn interpolated_seams_follow_the_scrap_until_impact() {
        let mut sim = Sim::empty(140);
        sim.rotate();
        sim.cycle_finish();
        let before = sim.scene();
        sim.fire().unwrap();
        sim.cycle_finish();
        assert_eq!(sim.serial, 1);
        assert_eq!(sim.scene().next, before.queue[0]);
        for _ in 0..300 {
            let impact = sim.step().iter().any(|e| matches!(e, Event::Impact(..)));
            let s = sim.render_scene(0.5);
            assert_eq!(s.blocks.len(), 4);
            for (i, b) in s.blocks.iter().enumerate() {
                let Item::Cargo {
                    cell,
                    turn,
                    finish,
                    linked,
                    intact,
                } = b.item
                else {
                    panic!()
                };
                assert_eq!(
                    (b.color, cell, turn, finish),
                    (before.next, i as u8, 1, before.finish)
                );
                if !impact {
                    assert!(intact);
                    assert_eq!(linked, [6, 9, 9, 6][i]);
                }
            }
            if impact {
                assert!(sim.in_flight.is_empty());
                return;
            }
        }
        panic!("shipment never landed")
    }

    #[test]
    fn demolition_can_rescue_the_last_available_shipment() {
        for count in [LIMIT - 4, LIMIT - 3] {
            let mut s = Sim::empty(140);
            for i in 0..count {
                s.spawn(
                    vector![
                        1260. - (i % 10) as f32 * CELL,
                        700. - (i / 10) as f32 * CELL
                    ],
                    Vector::zeros(),
                    1,
                );
            }
            s.toggle_bomb().unwrap();
            if count > LIMIT - 4 {
                assert!(!s.ready());
                s.step();
                assert!(s.over);
                continue;
            }
            s.fire().unwrap();
            s.step();
            assert!(s.bomb.is_some() && !s.over, "the bomb counted as scrap");
            assert!((0..300).any(|_| s
                .step()
                .iter()
                .any(|event| matches!(event, Event::Blast(..)))));
            assert!(s.bomb.is_none() && !s.over);
            assert!(s.scene().blocks.len() < count);
        }
    }

    #[test]
    fn armed_bomb_preserves_queue_and_detonates_once() {
        let mut s = Sim::practice(1);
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
        assert_eq!(s.scene().cost, 20);
        assert!(s.fire().is_some());
        assert!(s.fire().is_none());
        let after = s.scene();
        assert_eq!(after.funds, before.funds - 20);
        assert_eq!(
            (after.next, after.queue, after.rotation),
            (before.next, before.queue, before.rotation)
        );
        assert_eq!(s.serial, 0);
        assert_eq!(after.finish, before.finish);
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
        let mut s = Sim::practice(140);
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
            let mut sim = Sim::configured(140, [upgraded; 10], 1);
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

        let mut sim = Sim::practice(140);
        sim.funds = 0;
        sim.grace = 839;
        assert!(matches!(sim.step().as_slice(), [Event::Sound(Cue::Broke)]));
        assert!(sim.step().is_empty());
    }

    #[test]
    fn plant_displays_real_spend_queue_reload_and_income() {
        let mut s = Sim::practice(140);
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
        assert_eq!((paid.chain, paid.funds, paid.scrap), (1, 260, 1));
        assert_eq!(paid.reload, 1.);
    }

    #[test]
    fn last_launch_can_rescue_the_bay() {
        let mut s = Sim::practice(140);
        s.funds = 20;
        s.fire();
        for _ in 0..620 {
            s.step();
        }
        assert!(!s.scene().over);
        assert_eq!(s.scene().funds, 120);
        s.remaining = 1;
        s.step();
        assert!(s.scene().over);
        assert!(s.fire().is_none());
    }
    use super::*;
    #[test]
    fn press_moves_loose_cargo_into_a_clear_then_returns() {
        let mut sim = Sim::practice(1);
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
    fn prefilled_practice_shot_clears_and_releases_supports() {
        let mut sim = Sim::practice(1);
        assert!(matches!(sim.fire(), Some(Event::Shot)));
        assert!(sim.fire().is_none());
        let mut impacts = 0;
        let mut clears = 0;
        for _ in 0..480 {
            for event in sim.step() {
                match event {
                    Event::Clear { y, .. } => {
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
        let mut sim = Sim::practice(2);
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
        let mut sim = Sim::practice(4);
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
        let mut sim = Sim::practice(8);
        sim.tick = WARN + STROKE;
        sim.bodies[sim.press].set_translation(vector![CLOSED - PRESS_WIDTH * 0.5, 540.], true);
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
        assert!(matches!(events.as_slice(), [Event::Clear { y: 700., .. }]));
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
        let mut sim = Sim::practice(140);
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
    fn press_tears_only_the_seams_it_reaches_and_rebar_resists_it() {
        for finish in [0, REBAR] {
            let mut sim = Sim::empty(140);
            sim.finish = finish;
            sim.fire().unwrap();
            let group = sim.in_flight[0];
            let mut events = Vec::new();
            sim.tick = sim.dwell() + 1;
            for y in [PRESS_TOP - CELL, 560.] {
                for (i, h) in group.into_iter().enumerate() {
                    let [dx, dy] = offsets(1, 0)[i];
                    sim.bodies[h].set_translation(vector![940. + dx, y + dy], true);
                    sim.bodies[h].set_linvel(Vector::zeros(), true);
                }
                sim.fracture(900., &mut events);
                if y < PRESS_TOP {
                    assert!(events.is_empty());
                }
            }
            if finish == REBAR {
                assert!(events.is_empty());
                assert_eq!(sim.impulse.iter().count(), 4);
                assert!(sim.bond().is_some());
                assert_eq!(sim.impulse.iter().count(), 0);
            } else {
                assert_eq!(events.len(), 3);
                assert_eq!(sim.impulse.iter().count(), 1);
                for b in sim.scene().blocks {
                    let Item::Cargo {
                        cell,
                        linked,
                        intact,
                        ..
                    } = b.item
                    else {
                        panic!()
                    };
                    assert!(!intact);
                    assert_eq!(linked, [0, 8, 0, 2][cell as usize]);
                }
            }
        }
    }

    #[test]
    fn removed_corner_and_recycled_slot_leave_only_surviving_texels() {
        let mut sim = Sim::empty(140);
        sim.fire().unwrap();
        let corner = sim.in_flight[0][0];
        sim.remove_and_wake(vec![corner]);
        let new = sim.spawn(vector![400., 100.], Vector::zeros(), 2);
        assert_eq!(new.into_raw_parts().0, corner.into_raw_parts().0);
        let mut seen = 0;
        for b in sim.scene().blocks {
            match b.item {
                Item::Scrap(_) => assert_eq!(b.color, 2),
                Item::Special { .. } => panic!("unexpected wall"),
                Item::Cargo {
                    cell,
                    linked,
                    intact,
                    ..
                } => {
                    assert!(!intact);
                    assert_eq!(linked, [0, 8, 8, 6][cell as usize]);
                    seen |= 1 << cell;
                }
            }
        }
        assert_eq!(seen, 0b1110);
    }

    #[test]
    fn volatile_requires_a_hard_landing_and_spares_distant_scrap() {
        for (speed, blast) in [(30., false), (1250., false), (1400., true)] {
            let mut sim = Sim::configured(140, [false; 10], 5);
            sim.finish = VOLATILE;
            sim.fire().unwrap();
            for (i, h) in sim.in_flight[0].into_iter().enumerate() {
                let [dx, dy] = offsets(1, 0)[i];
                let b = &mut sim.bodies[h];
                b.set_translation(vector![1160. + dx, 675. + dy], true);
                b.set_linvel(vector![0., speed], true);
            }
            let near = sim.spawn(vector![1096., 700.], Vector::zeros(), 0);
            let far = sim.spawn(vector![1040., 700.], Vector::zeros(), 0);
            let before = sim.funds;
            let fired = (0..20)
                .flat_map(|_| sim.step())
                .any(|e| matches!(e, Event::Volatile(..)));
            assert_eq!(fired, blast);
            assert_eq!(before - sim.funds, if blast { 15 } else { 0 });
            assert_eq!(sim.bodies.get(near).is_none(), blast);
            assert!(sim.bodies.get(far).is_some());
            assert_eq!(sim.scene().blocks.len(), if blast { 1 } else { 6 });
        }
    }

    #[test]
    fn random_volley_load() {
        let mut reached = 0;
        for seed in sweep::seeds() {
            let mut sim = Sim::configured(seed, [false; 10], DEFAULT_TIER);
            let mut rng = seed;
            let mut peak = 0;
            let mut alarm = false;
            for _ in 0..7200 {
                if sim.ready() {
                    sweep::random_aim(&mut sim, &mut rng);
                    sim.fire();
                }
                sim.step();
                peak = peak.max(sim.bodies.len() - 1);
                alarm |= sim.load() != Load::Normal;
                if sim.over || alarm {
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
            reached >= 12,
            "only {reached}/16 random volleys triggered overload"
        );
    }

    #[test]
    fn hard_offset_landing_tears_only_the_stressed_seam() {
        for (finish, expected) in [(0, 1), (REBAR, 0)] {
            let mut sim = Sim::empty(140);
            sim.finish = finish;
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
            assert_eq!(snaps, expected);
            assert_eq!(sim.impulse.iter().count(), 3 - expected);
            let mut ends = 0;
            for b in sim.scene().blocks {
                let Item::Cargo { linked, intact, .. } = b.item else {
                    panic!()
                };
                assert_eq!(intact, finish == REBAR);
                ends += linked.count_ones();
            }
            assert_eq!(ends, 2 * (3 - expected) as u32);
        }
    }

    #[test]
    fn overload_sounds_once_and_clears_at_threshold() {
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
        assert_eq!(s.reload_ticks(), 243);
        s.remove_and_wake(handles.split_off(LOAD_LIMIT - 3));
        assert!(!alarm(&mut s));
        assert!(s.scene().overloaded);
        s.remove_and_wake(vec![handles.pop().unwrap()]);
        assert!(!alarm(&mut s));
        assert!(!s.scene().overloaded);
    }
}

#[cfg(test)]
#[path = "sweep.rs"]
mod sweep;

#[cfg(test)]
mod pacing_tests {
    use super::*;

    #[test]
    fn live_price_and_reload_follow_the_pile_during_a_shot() {
        let mut s = Sim::empty(1);
        let handles: Vec<_> = (0..32)
            .map(|i| {
                s.spawn(
                    vector![990. + (i % 6) as f32 * 46., 650. - (i / 6) as f32 * 46.],
                    Vector::zeros(),
                    0,
                )
            })
            .collect();
        assert_eq!(s.scene().cost, 20);
        s.fire().unwrap();
        assert_eq!(s.scene().funds, 140);
        assert_eq!(s.scene().cost, 25);
        s.step();
        assert!((s.scene().reload - 1. / 243.).abs() < 1e-6);
        s.remove_and_wake(handles[..4].to_vec());
        assert_eq!(s.scene().cost, 20);
        assert!((s.scene().reload - 1. / 162.).abs() < 1e-6);
    }

    #[test]
    fn eight_slots_do_not_sell_at_the_open_stop() {
        let mut s = Sim::empty(1);
        for i in 0..8 {
            s.spawn(vector![1260. - i as f32 * CELL, 700.], Vector::zeros(), 0);
        }
        s.step();
        assert_eq!(s.lines, 0);
        for _ in 1..WARN + STROKE {
            s.step();
        }
        assert_eq!(s.lines, 1);
    }

    #[test]
    fn original_bay_one_economy_and_empty_start() {
        // makeBaseLevel(0, tier) in app/src/game/level.ts.
        let levels = [
            (20, 160, 1, 1080, 180),
            (21, 168, 4, 1116, 176),
            (22, 176, 6, 1152, 172),
            (23, 184, 9, 1188, 168),
            (24, 192, 12, 1224, 164),
            (26, 208, 14, 1260, 160),
            (27, 216, 17, 1296, 156),
            (28, 224, 20, 1332, 152),
            (29, 232, 22, 1436, 148),
            (30, 240, 25, 1544, 144),
        ];
        for (i, expected) in levels.into_iter().enumerate() {
            let sim = Sim::configured(140, [false; 10], i as u8 + 1);
            let hud = sim.scene();
            assert!(hud.blocks.is_empty());
            assert_eq!(
                (
                    hud.cost,
                    hud.funds,
                    sim.economy.fine,
                    hud.target,
                    hud.seconds
                ),
                expected
            );
        }
    }

    #[test]
    fn both_thresholds_shift_with_extension_and_apply_to_demolition() {
        for extended in [false, true] {
            let mut mods = [false; 10];
            mods[0] = extended;
            let mut s = Sim::configured(140, mods, 5);
            let limit = if extended { 36 } else { 32 };
            for n in 1..=limit + 17 {
                s.spawn(
                    vector![1260. - (n % 7) as f32 * CELL, 700. - (n / 7) as f32 * CELL],
                    Vector::zeros(),
                    1,
                );
                let expected = if n <= limit {
                    (24, 162)
                } else if n <= limit + 16 {
                    (30, 243)
                } else {
                    (48, 324)
                };
                assert_eq!((s.cost(), s.reload_ticks()), expected);
            }
            s.chain = 4;
            s.toggle_bomb().unwrap();
            s.fire().unwrap();
            assert_eq!(s.funds, 144);
            assert_eq!(s.scene().blocks.len(), limit + 17);
            assert_eq!(s.reload_ticks(), 324);
            s.step();
            assert_eq!(s.chain, 0);
            assert_eq!(s.scene().row_pay, 50);
        }
        assert_eq!(Load::Heavy.cooldown(true), 207);
        assert_eq!(Load::Critical.cooldown(true), 276);
    }

    #[test]
    fn simultaneous_rows_use_pre_clear_load_and_one_chain_step() {
        for jam in [false, true] {
            let mut s = Sim::empty(140);
            s.tick = WARN + STROKE - 1;
            s.elapsed = s.tick;
            s.bodies[s.press].set_translation(vector![CLOSED - PRESS_WIDTH * 0.5, 540.], true);
            for i in 0..16 {
                s.spawn(
                    vector![1260. - (i % 8) as f32 * CELL, 700. - (i / 8) as f32 * CELL],
                    Vector::zeros(),
                    1,
                );
            }
            if jam {
                for i in 0..17 {
                    s.spawn(
                        vector![980. + (i % 7) as f32 * CELL, 200. - (i / 7) as f32 * CELL],
                        Vector::zeros(),
                        1,
                    );
                }
            }
            s.chain = 2;
            s.step();
            assert_eq!(s.lines, 2);
            assert_eq!(s.load(), Load::Normal);
            assert_eq!((s.funds, s.chain), if jam { (310, 1) } else { (460, 3) });
        }
    }
}
