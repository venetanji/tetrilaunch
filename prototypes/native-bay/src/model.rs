#[derive(Clone, Copy, Debug)]
pub enum Event {
    Shot,
    BondBreak(f32, f32),
    Sound(Cue),
    Blast(f32, f32),
    Volatile(f32, f32),
    Impact(f32, f32),
    Snap(f32, f32),
    Thaw(f32, f32),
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
    Thaw,
    Overload,
    Pick,
    Mount,
    Accept,
}
// Rows in cargo.png, shared by the belt, launch preview and field.
pub const REBAR: u8 = 1;
pub const VOLATILE: u8 = 2;
pub const CRYO: u8 = 3;
pub const FINISHES: [&str; 8] = [
    "STANDARD", "REBAR", "VOLATILE", "CRYO", "SLAG", "TAR", "MAGNETIC", "GOLD",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Scrap(u8),
    Special {
        finish: u8,
        cuts: u8,
    },
    Cargo {
        cell: u8,
        turn: u8,
        finish: u8,
        // Links for drawing. A twisted or hidden neighbor cannot cover a cut.
        linked: u8,
        intact: bool,
    },
}

pub struct Block {
    pub struck: bool,
    pub slow: bool,
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub color: u8,
    pub item: Item,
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
    pub multiplier: f32,
    pub chain_rungs: u8,
    pub full_chain: bool,
    pub reload: f32,
    pub lost: u32,
    pub won: bool,
    pub queue: [u8; 3],
    pub press_x: f32,
    pub pressing: bool,
    pub warning: bool,
    pub blocks: Vec<Block>,
    pub overloaded: bool,
    pub severe: bool,
    // Visual warning only. Unlanded cargo still affects the economy.
    pub pile_heat: f32,
    pub row_pay: i32,
    pub slots: usize,
    pub finish: u8,
    pub guide: Vec<[f32; 2]>,
    pub angle: f32,
    pub power: f32,
    pub lines: u32,
    pub ready: bool,
    pub rotation: u8,
    pub next: u8,
    pub settling: bool,
    pub song_run: bool,
    pub finish_age: Option<f32>,
    pub overtime: bool,
    pub broke: bool,
    pub over: bool,
    pub queue_finish: [u8; 3],
    pub queue_rotation: [u8; 3],
    pub thaw: u8,
    pub hint: String,
    pub size: u8,
    pub bombs: Vec<[f32; 2]>,
    pub wind: f32,
    pub survey: Option<f32>,
    pub press_top: f32,
    pub press_width: f32,
    pub fit_covered: Vec<[f32; 2]>,
    pub target_cells: Vec<[f32; 2]>,
    pub loaded_cells: Vec<[f32; 2]>,
    pub preview_cells: Vec<[f32; 2]>,
    pub launches_left: i32,
    pub pieces_left: i32,
    pub objective_current: u32,
    pub objective_goal: u32,
    pub objective_met: bool,
    pub timed: bool,
    pub hud: Option<crate::campaign::Hud>,
    pub menu: Option<crate::campaign::Menu>,
    pub focus: usize,
}
#[derive(Default, Clone, Copy)]
pub struct Dynamics {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub hit: f32,
    pub change: f32,
    pub build: f32,
    pub peak: f32,
    pub reveal: f32,
}

#[derive(Default, Clone, Copy)]
pub struct Beat {
    /// Position on the recording's tempo map, including any pickup.
    pub position: f32,
    pub dynamics: Dynamics,
    /// Fraction of the current musical bar, including the Foundry's 5/4.
    pub bar: f32,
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
