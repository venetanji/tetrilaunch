#[derive(Clone, Copy, Debug)]
pub enum Event {
    Shot,
    BondBreak(f32, f32),
    Sound(Cue),
    Blast(f32, f32),
    Impact(f32, f32),
    Snap(f32, f32),
    Overload(f32),
    Clear {
        y: f32,
        slots: usize,
        pay: i32,
        grade: &'static str,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Shoot,
    LineClear,
    Excellent,
    Settle,
    Impact,
    Explosion,
    BondBreak,
    BombArm,
    BombDisarm,
    ReloadReady,
    PressStroke,
    PressHit,
    PieceLost,
    TimeLow,
    TimeUp,
    Broke,
    Snap,
    Overload,
    Pick,
    Mount,
    Accept,
}
pub struct Block {
    pub slow: bool,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub color: u8,
    pub item: u8,
}
#[derive(Default)]
pub struct Scene {
    pub charges: [u8; 2],
    pub active: u8,
    pub mods: [bool; 10],
    pub bomb: Option<[f32; 2]>,
    pub funds: i32,
    pub target: i32,
    pub seconds: u32,
    pub launches: u32,
    pub cost: i32,
    pub scrap: u32,
    pub chain: u32,
    pub reload: f32,
    pub lost: u32,
    pub won: bool,
    pub queue: [u8; 3],
    pub press_x: f32,
    pub pressing: bool,
    pub warning: bool,
    pub blocks: Vec<Block>,
    pub joints: Vec<[[f32; 2]; 2]>,
    pub overloaded: bool,
    pub severe: bool,
    pub row_pay: i32,
    pub slots: usize,
    pub serial: u32,
    pub guide: Vec<[f32; 2]>,
    pub angle: f32,
    pub power: f32,
    pub lines: u32,
    pub ready: bool,
    pub rotation: u8,
    pub next: u8,
    pub settling: bool,
    pub overtime: bool,
    pub broke: bool,
    pub over: bool,
}
#[derive(Default, Clone, Copy)]
pub struct Beat {
    pub phase: f32,
    pub energy: f32,
    pub weights: [f32; 3],
    pub available: bool,
}
#[derive(Clone, Copy)]
pub struct Build {
    pub tier: u8,
    pub mods: [bool; 10],
}
pub struct View {
    pub practice_track: usize,
    pub session: Option<crate::session::Session>,
    pub pointer: Option<[f32; 2]>,
    pub hovered: Option<usize>,
    pub draft: Option<Build>,
    pub beat: Beat,
    pub time: f32,
    pub paused: bool,
    pub muted: bool,
    pub fx: bool,
}

// Rotate through all five salvage families without advancing the physics RNG.
pub fn shipment(shape: u8, serial: u32) -> [u8; 4] {
    const LOADS: [[u8; 4]; 5] = [
        [0, 1, 6, 12],    // TV, washer, armchair, radio
        [16, 17, 18, 19], // throne, wreck, safe, piano
        [4, 5, 13, 14],   // carton, bag, crushed can, crate
        [8, 9, 10, 11],   // gearbox, motor, fuel can, cable
        [7, 2, 15, 3],    // microwave, drum, fan, tire
    ];
    let mut load = LOADS[serial as usize % LOADS.len()];
    load.rotate_left(((serial / LOADS.len() as u32 + shape as u32) % 4) as usize);
    load
}
