#[derive(Clone, Copy, Debug)]
pub enum Event {
    Shot,
    BondBreak(f32, f32),
    Sound(Cue),
    Blast(f32, f32),
    Impact(f32, f32),
    Clear(f32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Shoot,
    LineClear,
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
}
pub struct Block {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub color: u8,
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
    pub guide: Vec<[f32; 2]>,
    pub angle: f32,
    pub power: f32,
    pub lines: u32,
    pub ready: bool,
    pub rotation: u8,
    pub next: u8,
    pub over: bool,
}
#[derive(Default, Clone, Copy)]
pub struct Beat {
    pub phase: f32,
    pub energy: f32,
    pub weights: [f32; 3],
    pub available: bool,
}
pub struct View {
    pub draft: Option<[bool; 10]>,
    pub beat: Beat,
    pub time: f32,
    pub paused: bool,
    pub muted: bool,
    pub fx: bool,
}
