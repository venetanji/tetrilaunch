// One permanent three-puzzle set per song. Draw the room as the player sees
// it, from ceiling to floor and left to right. Gold survives row sales. Cold
// plugs and slag are physical cells, with the same rules as launched cargo.
use super::Ticket;
use crate::{
    campaign::{Bay, LessonGoal, Level},
    model::{REBAR, VOLATILE},
    progression::apply_upgrades,
};

const PLAIN: u8 = 0;
const CRYO: u8 = 3;
const SLAG: u8 = 4;
const TAR: u8 = 5;
const MAG: u8 = 6;
const GOLD: u8 = 7;
const I: u8 = 0;
const O: u8 = 1;
const T: u8 = 2;
const S: u8 = 3;
const Z: u8 = 4;
const J: u8 = 5;
const L: u8 = 6;

#[derive(Clone, Copy)]
enum Goal {
    Rows(u32),
    Together(u32),
    Chain(u32),
    Timed(u32),
}
use Goal::*;

struct Puzzle {
    title: &'static str,
    room: &'static [&'static str],
    belt: &'static [(u8, u8)],
    goal: Goal,
    clue: &'static str,
    size: u8,
    wind: i8,
    rig: [u8; 10],
}

const BREAKER: usize = 5;
const DEMOLITION: usize = 6;
const THAW: usize = 7;
const CUSHION: usize = 8;

const fn puzzle(
    title: &'static str,
    room: &'static [&'static str],
    belt: &'static [(u8, u8)],
    goal: Goal,
    clue: &'static str,
) -> Puzzle {
    Puzzle {
        title,
        room,
        belt,
        goal,
        clue,
        size: 4,
        wind: 0,
        rig: [0; 10],
    }
}
impl Puzzle {
    const fn size(mut self, n: u8) -> Self {
        self.size = n;
        self
    }
    const fn wind(mut self, n: i8) -> Self {
        self.wind = n;
        self
    }
    const fn loan(mut self, system: usize, rank: u8) -> Self {
        self.rig[system] = rank;
        self
    }
    // Teach the mechanic up front. Save the tactical hint for a missed attempt.
    fn rule(&self) -> &'static str {
        match self.goal {
            Timed(_) => "The press grades your landing as it closes.",
            Chain(_) => "Clear again before the combo bar runs out.",
            _ if self.rig[THAW] > 0 && self.rig[DEMOLITION] > 0 => {
                "Frozen plugs and slag both block row sales."
            }
            _ if self.rig[THAW] > 0 => "Frozen cells cannot count toward a row.",
            _ if self.rig[DEMOLITION] > 0 => "Slag blocks a row until it is destroyed.",
            _ if self.rig[BREAKER] > 0 => "The breaker splits a piece in flight.",
            _ if self.rig[CUSHION] > 0 => "Hard impacts can ignite volatile cargo.",
            _ if self.wind != 0 => "The wind stays fixed on every attempt.",
            _ if self.belt.iter().any(|&(_, m)| m == REBAR) => "The press cannot break rebar.",
            Together(_) => "All required rows must clear on the same press.",
            _ => "Gold counts toward a row and stays in place.",
        }
    }
    fn ticket(&self, number: usize, tier: u8) -> Ticket {
        let width = self.room[0].len();
        let mut level = Level {
            id: tier,
            name: self.title.into(),
            mark: tier,
            compactor_min_line_cells: width as u8,
            compactor_open_cells: (width + 4) as u8,
            starting_funds: 0,
            launch_cost: 0,
            penalty_per_lost_piece: 0,
            time_limit_sec: 0,
            target_score: i32::MAX,
            piece_size: self.size,
            wind_lock: Some(self.wind.signum() as f32),
            wind_max: f32::from(self.wind.abs()) / 100.,
            ..Level::default()
        };
        for (row, line) in self.room.iter().rev().enumerate() {
            assert_eq!(line.len(), width);
            for (col, cell) in line.bytes().rev().enumerate() {
                let material = match cell {
                    b'#' => GOLD,
                    b'*' => CRYO,
                    b'%' => SLAG,
                    b'.' => continue,
                    _ => unreachable!(),
                };
                level.obstacles.push([col as u8, row as u8, material]);
            }
        }
        let (shapes, materials) = self.belt.iter().copied().unzip();
        level.piece_queue = Some(shapes);
        level.piece_materials = materials;
        apply_upgrades(&mut level, self.rig);
        let objective = match self.goal {
            Rows(n) => {
                level.objective_lines = n;
                if n == 1 {
                    "Clear one row".into()
                } else {
                    format!("Clear {n} rows")
                }
            }
            Together(n) => {
                level.lesson_goal = Some(LessonGoal::AtOnce { lines: n });
                format!("{n} rows in one press")
            }
            Chain(n) => {
                level.lesson_goal = Some(LessonGoal::Combo { to: n });
                format!("Chain {n} clears")
            }
            Timed(n) => {
                level.lesson_goal = Some(LessonGoal::TimedStreak { to: n });
                if n == 1 {
                    "One Good or better".into()
                } else {
                    format!("{n} Good or better in a row")
                }
            }
        };
        let count = self.belt.len();
        let unit = if count == 1 { "piece" } else { "pieces" };
        Ticket {
            id: format!("puzzle-{number:02}"),
            tier,
            detail: format!("{count} {unit}. {}", self.rule()),
            hint: self.clue,
            pattern: None,
            bay: Bay {
                rig: self.rig,
                level,
                seed: 0x4354_0000 + number as u32,
                title: self.title.into(),
                objective,
                track: usize::from(tier - 1),
                mode: "contract".into(),
            },
        }
    }
}

pub fn board(_day: u32, tier: u8, _claims: &[String]) -> Vec<Ticket> {
    let Some(i) = tier.checked_sub(1).map(usize::from) else {
        return vec![];
    };
    let Some(room) = SETS.get(i) else {
        return vec![];
    };
    room.iter()
        .enumerate()
        .map(|(j, p)| p.ticket(i * 3 + j + 1, tier))
        .collect()
}

// # gold fixture   * frozen plug   % slag   . empty
#[rustfmt::skip]
const SETS:[[Puzzle;3];10]=[
    [
        puzzle("Last Train", &["####...."], &[(I,PLAIN)], Rows(1),
            "Slide the bar into the far corner."),
        puzzle("Twin Locks", &["..######","..######"], &[(O,PLAIN)], Together(2),
            "Drop the square between the press and the gold."),
        puzzle("Steel Needle", &["####.###","####.###","####.###"], &[(I,REBAR)], Together(3),
            "Turn the rebar upright. The press cannot break it."),
    ],[
        puzzle("Tee Junction", &["##...###"], &[(T,PLAIN)], Rows(1),
            "Set the wide edge on the floor."),
        puzzle("Twin Berths", &["##..##..","##..##.."], &[(O,PLAIN),(O,PLAIN)], Together(2),
            "One square goes in each berth."),
        puzzle("Split Decision", &["###.#.##"], &[(I,REBAR)], Rows(1),
            "Fire the bar across the tooth. Break its bonds in flight.").loan(BREAKER,1),
    ],[
        puzzle("Ice Plug", &["#*....##"], &[(I,PLAIN)], Rows(1),
            "Thaw the blue plug before closing the row.").loan(THAW,1),
        puzzle("Cold Freight", &["###..###"], &[(O,CRYO)], Rows(1),
            "Use the lance after landing. Only the bottom pair must thaw.").loan(THAW,1),
        puzzle("Short Circuit", &["##....##"], &[(I,PLAIN),(I,MAG),(I,PLAIN)], Chain(2),
            "Gold stays put. Reuse the same channel on the next press."),
    ],[
        puzzle("Dock Hook", &["###...##","#####.##"], &[(J,MAG)], Together(2),
            "Turn the hook to fit the notch. Magnets help it settle."),
        puzzle("Cross Traffic", &["#....####"], &[(I,PLAIN),(I,REBAR)], Timed(1),
            "Use the tailwind. Land on the closing stroke.").wind(12),
        puzzle("Port and Starboard", &["#..##..#"], &[(I,MAG),(I,MAG)], Rows(1),
            "Keep both dominoes flat, one on each side.").size(2),
    ],[
        puzzle("Spoil Heap", &["##.%%.##"], &[(I,PLAIN),(I,PLAIN)], Rows(1),
            "Blast the grey slag before filling the hole.").loan(DEMOLITION,1),
        puzzle("Hot Drop", &["####...."], &[(I,VOLATILE)], Rows(1),
            "Set the volatile bar down inside the cushioned far side.").loan(CUSHION,1),
        puzzle("The Anvil", &["##....##","###..###","###..###"], &[(O,MAG),(I,REBAR)], Rows(3),
            "Sink the square first, then cap the shaft with steel."),
    ],[
        puzzle("Offbeat", &["###..###"], &[(I,PLAIN),(I,MAG),(I,PLAIN)], Timed(2),
            "Land flat on consecutive closing strokes.").size(2),
        puzzle("Blacktop", &["##....##"], &[(I,TAR),(I,PLAIN),(I,MAG)], Rows(2),
            "Park the sticky bar on a shoulder. Leave the channel clear."),
        puzzle("Island Hopping", &["..##..##.."], &[(O,MAG),(O,PLAIN),(O,MAG)], Rows(1),
            "Three islands of open floor. Start at the back wall.").wind(-6),
    ],[
        puzzle("Stairwell", &["###...##","###.####"], &[(L,REBAR),(T,PLAIN)], Together(2),
            "Fit the heel of the hook into the left step."),
        puzzle("Flash Freeze", &["##....#*","##....#*"], &[(I,PLAIN),(I,PLAIN),(I,MAG)], Rows(2),
            "Unfreeze both plugs and stack the bars under the crosswind.").wind(9).loan(THAW,1),
        puzzle("Dogleg", &["##...###","####.###","####.###"], &[(Z,REBAR),(T,PLAIN)], Rows(1),
            "Split the zigzag over the shaft to drop a single cell.").loan(BREAKER,1),
    ],[
        puzzle("Heavy Haul", &["##....##","#####.##"], &[(I,PLAIN),(I,MAG)], Together(2),
            "The long pallet has a fifth cell under its right tip.").size(5),
        puzzle("Three Beats", &["##....###"], &[(I,MAG),(I,REBAR),(I,PLAIN),(I,MAG)], Chain(3),
            "Use the same gap three times. Rebar slows the closing press.").wind(-9),
        puzzle("Controlled Burn", &["###%%###","###%%###"], &[(O,MAG),(O,TAR),(I,PLAIN)], Rows(2),
            "Blast both layers of slag, then stack into the breach.").loan(DEMOLITION,1),
    ],[
        puzzle("Current Reversal", &["###..###","###..###","####.###"], &[(O,MAG),(I,PLAIN),(O,MAG)], Rows(3),
            "Turn the second shipment upright. Aim through the notch.").wind(-15),
        puzzle("Hot and Cold", &["#*....##"], &[(I,VOLATILE),(I,CRYO)], Timed(1),
            "Thaw the stopper and land a cushioned bar as the press closes.").loan(THAW,1).loan(CUSHION,2),
        puzzle("Switchback", &["###..###","###...##"], &[(S,REBAR),(O,MAG),(O,PLAIN),(O,PLAIN)], Rows(2),
            "Split the steel zigzag. Save the squares for the upper slot.").loan(BREAKER,1),
    ],[
        puzzle("Dead Freight", &["##.%%.##","#*....*#"], &[(I,PLAIN),(I,REBAR),(I,MAG),(I,PLAIN)], Rows(2),
            "Thaw the plugs and blast the slag. Keep the gold ledges intact.").loan(DEMOLITION,1).loan(THAW,1),
        puzzle("Storm Drain", &["##....##","##....##","##....##","##....##"], &[(O,MAG),(O,PLAIN),(I,MAG),(I,REBAR),(I,MAG),(I,PLAIN)], Rows(3),
            "Build a double in the headwind, then make room for one more.").wind(-14),
        puzzle("Last Call", &["###..###","###..###"], &[(O,MAG),(O,CRYO),(O,REBAR),(O,PLAIN)], Chain(3),
            "Three presses. Thaw a frozen row before the chain expires.").loan(THAW,2),
    ],
];
