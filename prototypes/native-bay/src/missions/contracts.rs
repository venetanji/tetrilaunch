// contracts.ts. Keep the board seed separate from the attempt seed, since a
// retry may reorder a Pattern but must never change the stamped ticket.
use super::patterns::{choose, shuffle, Pattern, VARIANTS};
use crate::{
    campaign::{Bay, LessonGoal, Level},
    model::FINISHES,
    progression::base_level,
    rules::Random,
};

const SCHOOL_SEED: u32 = 0x5c502;
const NAMES: [&str; 8] = [
    "Backlog Clearance",
    "Overflow Dock",
    "Quota Run",
    "Scrap Line",
    "Holding Bay",
    "Transfer Yard",
    "Freight Ramp",
    "Sorting Floor",
];
// (material row, first tier, expected fraction unavailable for selling).
const MATERIALS: [(usize, u8, f64); 5] = [
    (3, 4, 0.5),
    (1, 5, 0.35),
    (2, 7, 1.),
    (5, 8, 0.6),
    (6, 9, 0.),
];

#[derive(Clone, Debug)]
pub struct Ticket {
    pub id: String,
    pub tier: u8,
    pub detail: String,
    pub bay: Bay,
    pub(super) pattern: Option<Pattern>,
}

impl Ticket {
    pub fn attempt(&self, seed: u32) -> Bay {
        let mut bay = self.bay.clone();
        if let Some(p) = &self.pattern {
            bay.level.piece_queue = Some(p.deal(&mut Random(seed)));
        }
        bay
    }
}

pub fn school_card() -> Ticket {
    ticket(SCHOOL_SEED, 1, 0, None, false)
}

pub fn board(day: u32, tier: u8, claims: &[String]) -> Vec<Ticket> {
    // The native desktop build supports the original full-game board policy.
    let mut first = 0;
    while (first..first + 3).all(|i| claims.contains(&format!("{day}-{tier}-{i}"))) {
        first += 3;
    }
    (first..first + 3)
        .map(|i| ticket(day, tier, i, None, false))
        .collect()
}

pub fn ticket(
    day: u32,
    tier: u8,
    slot: u32,
    forced: Option<usize>,
    force_setpiece: bool,
) -> Ticket {
    let seed = day.wrapping_add(slot.wrapping_mul(7919));
    let mut rng = Random(seed);
    let name = NAMES[(day as usize + slot as usize * 3) % 8].to_string();
    let school = day == SCHOOL_SEED && tier == 1 && slot == 0;
    let rack_day = (2..=10).contains(&tier) && day % 2 == 1;
    let mut level = Level {
        id: 1,
        name: name.clone(),
        launch_cost: 0,
        time_limit_sec: 0,
        starting_funds: 0,
        target_score: i32::MAX,
        penalty_per_lost_piece: 0,
        wind_max: 0.,
        wind_gust: 0.,
        material_mix: [0.; 8],
        ..base_level(1, (tier + 1).min(10))
    };
    let mut pattern = None;
    let (objective, detail) = if slot % 3 == 2 {
        let p = Pattern::generate(tier, forced, &mut rng);
        level.objective_lines = p.goal;
        level.piece_size = p.size;
        level.compactor_min_line_cells = p.cols;
        level.compactor_open_cells = level.compactor_open_cells.max(p.cols + 1);
        level.hide_next_preview = p.variant == 5;
        level.standing_wall = p.wall.clone();
        match p.variant {
            3 => level.material_mix[1] = 1.,
            6 => level.material_mix[6] = 1.,
            _ => {}
        }
        let objective = format!("{} rows / {} pieces / no waste", p.goal, p.queue.len());
        let detail = format!(
            "{} / {}. {} cells per row. {}-cell pieces. {}",
            VARIANTS[p.variant].0,
            objective,
            p.cols,
            p.size,
            if level.hide_next_preview {
                "Next preview hidden."
            } else {
                ""
            }
        );
        pattern = Some(p);
        (objective, detail)
    } else if slot % 3 == 1 && (rack_day || force_setpiece && (2..=10).contains(&tier)) {
        let passes = match tier {
            2..=3 => 1,
            4..=6 => 2,
            _ => 3,
        };
        let depth = if passes == 3 { 5 } else { 3 };
        level.launch_budget = u32::from(depth) + 6;
        level.lesson_goal = Some(LessonGoal::TimedStreak { to: passes });
        level.standing_wall = vec![depth, depth, 0, 0, 0, 0, depth, depth];
        level.piece_sequence = Some(vec![0]);
        let objective = format!("{passes} timed in a row");
        let detail = format!(
            "{} / {} shots. All I pieces. Close the trench just before each crush.",
            objective, level.launch_budget
        );
        (objective, detail)
    } else {
        line_goal(&mut level, tier, slot, rack_day, school, &mut rng)
    };
    Ticket {
        id: format!("{day}-{tier}-{slot}"),
        tier,
        detail,
        pattern,
        bay: Bay {
            rig: [0; 10],
            level,
            seed,
            title: name,
            objective,
            track: 10 + (slot % 3) as usize,
            mode: if school {
                "school-contract"
            } else {
                "contract"
            }
            .into(),
        },
    }
}

fn line_goal(
    level: &mut Level,
    tier: u8,
    slot: u32,
    rack_day: bool,
    school: bool,
    rng: &mut Random,
) -> (String, String) {
    let goal = 3 + choose(rng, 3) as u32 + u32::from((tier / 2).min(4));
    level.objective_lines = goal;
    let wind_first = (slot + u32::from(rack_day)).is_multiple_of(2);
    // Preserve the RNG draw count of the two shuffled suffixes in contracts.ts.
    #[derive(Clone, Copy)]
    enum Dial {
        Cargo,
        Wind,
        Tight,
        Micro,
    }
    use Dial::*;
    let mut choices = if wind_first {
        [Wind, Cargo, Tight, Micro]
    } else {
        [Cargo, Tight, Micro, Wind]
    };
    if wind_first {
        shuffle(&mut choices[1..], rng);
    }
    let mut slack = 1.15;
    let mut waste = 0.;
    let mut notes = vec![];
    let pool = MATERIALS.partition_point(|v| v.1 <= tier);
    let max = if school {
        0
    } else {
        (1 + usize::from(tier / 3)).min(3)
    };
    if tier == 11 {
        level.piece_size = 5;
    }
    for choice in choices {
        if notes.len() >= max {
            break;
        }
        match choice {
            Cargo if pool > 0 && level.piece_size >= 4 => {
                let i = if rng.next() < 0.5 {
                    pool - 1
                } else {
                    choose(rng, pool)
                };
                let (id, gate, loss) = MATERIALS[i];
                let rate = (0.15 + 0.03 * f64::from(tier - gate)).min(0.3);
                level.material_mix[id] = rate;
                waste = rate * loss;
                notes.push(FINISHES[id]);
            }
            Wind => {
                let cap = (0.025 + f64::from(tier - 1) * 0.015).min(0.15);
                level.wind_max = (cap * (0.6 + rng.next() * 0.4)) as f32;
                level.wind_gust = level.wind_max * 0.015;
                notes.push("crosswind");
            }
            Tight => {
                slack = 1.02;
                notes.push("tight budget");
            }
            Micro
                if !wind_first
                    && level.piece_size == 4
                    && level.material_mix == [0.; 8]
                    && rng.next() <= 0.4 =>
            {
                level.piece_size = 2;
                notes.push("dominoes");
            }
            _ => {}
        }
    }
    let bulk = level.piece_size == 5;
    let efficiency = 0.6 * if bulk { 0.85 } else { 1. } * (1. - waste);
    let shots =
        (f64::from(goal * 8) / (f64::from(level.piece_size) * efficiency) * slack).ceil() as u32;
    level.launch_budget = shots.max(3);
    if school {
        notes.push("no weather or hazards");
    }
    if bulk {
        notes.insert(0, "pentominoes");
    }
    let objective = format!("{goal} rows / {} shots", level.launch_budget);
    let detail = format!("{} / {}", objective, notes.join(" / "));
    (objective, detail)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daily_lines_and_rack_match_the_original() {
        let expected = [20, 21, 21, 26, 26, 30, 32, 34, 35, 36, 34];
        for tier in 1..=11 {
            let t = ticket(20261225, tier, 0, None, false);
            assert_eq!(t.bay.level.launch_budget, expected[tier as usize - 1]);
            if tier == 7 {
                assert_eq!(t.bay.level.material_mix[2], 0.15);
                assert!((t.bay.level.wind_max - 0.07707954).abs() < 1e-6);
            }
        }
        let rack = ticket(20261225, 7, 1, None, false).bay.level;
        assert_eq!(rack.lesson_goal, Some(LessonGoal::TimedStreak { to: 3 }));
        assert_eq!(rack.launch_budget, 11);
        assert_eq!(rack.standing_wall, [5, 5, 0, 0, 0, 0, 5, 5]);
        assert_eq!(school_card().id, "378114-1-0");
        assert_eq!(school_card().bay.level.launch_budget, 12);
    }

    #[test]
    fn three_stamps_turn_the_page_but_midnight_starts_at_slot_zero() {
        let cards = board(20261225, 11, &[]);
        let claims: Vec<_> = cards.iter().map(|card| card.id.clone()).collect();
        assert_eq!(cards[2].bay.level.piece_size, 5);
        assert_eq!(cards[2].bay.level.compactor_min_line_cells, 10);
        assert_eq!(board(20261225, 11, &claims[..2])[0].id, claims[0]);
        assert_eq!(board(20261225, 11, &claims)[0].id, "20261225-11-3");
        assert_eq!(board(20261226, 11, &claims)[0].id, "20261226-11-0");
    }
}
