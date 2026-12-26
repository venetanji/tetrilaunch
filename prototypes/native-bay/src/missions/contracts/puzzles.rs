use super::Ticket;
use crate::{
    campaign::{Bay, Level},
    fit_rooms::ROOMS,
};

fn fit_bay(tier: u8, index: usize) -> Bay {
    let room = &ROOMS[index];
    // The press grid is indexed from the floor and the right wall.
    let target = room
        .rows
        .iter()
        .rev()
        .enumerate()
        .flat_map(|(row, text)| {
            text.bytes()
                .rev()
                .enumerate()
                .filter(|&(_, ch)| ch == b'#')
                .map(move |(col, _)| crate::campaign::LandingCell {
                    col: col as i32,
                    row: row as i32,
                })
        })
        .collect();
    Bay {
        title: room.title.into(),
        objective: "Fill the outline".into(),
        track: usize::from(tier - 1),
        level: Level {
            id: tier,
            name: room.title.into(),
            fit_room: Some(index),
            compactor_open_cells: 8,
            compactor_min_line_cells: 8,
            time_limit_sec: 0,
            starting_funds: 0,
            launch_cost: 0,
            penalty_per_lost_piece: 0,
            target_score: i32::MAX,
            piece_queue: Some(room.pieces.to_vec()),
            landing_target: Some(target),
            wind_max: 0.,
            wind_gust: 0.,
            ..Default::default()
        },
        mode: "contract".into(),
        ..Default::default()
    }
}

pub fn board(tier: u8) -> Vec<Ticket> {
    if !(1..=10).contains(&tier) {
        return vec![];
    }
    let start = usize::from(tier - 1) * 3;
    (start..start + 3)
        .map(|index| {
            let room = &ROOMS[index];
            let n = room.pieces.len();
            Ticket {
                id: format!("fit-{:02}", index + 1),
                tier,
                detail: format!("{n} pieces   /   {} cells", 4 * n),
                pattern: None,
                bay: fit_bay(tier, index),
            }
        })
        .collect()
}
