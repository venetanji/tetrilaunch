use super::board;

#[test]
fn permanent_puzzle_board() {
    assert!(board(0).is_empty());
    assert!(board(11).is_empty());
    for tier in 1..=10 {
        let page = board(tier);
        assert_eq!(page.len(), 3);
        for (n, ticket) in page.iter().enumerate() {
            let i = 3 * usize::from(tier - 1) + n;
            assert_eq!(ticket.id, format!("fit-{:02}", i + 1));
            assert_eq!(ticket.tier, tier);
            assert_eq!(ticket.bay.track, usize::from(tier - 1));
            assert_eq!(ticket.bay.level.fit_room, Some(i));
            let room = &crate::fit_rooms::ROOMS[i];
            assert!(room
                .rows
                .iter()
                .all(|row| row.len() == 8 && row.bytes().all(|c| matches!(c, b'.' | b'#'))));
            assert!(!crate::fit_rooms::ROOMS[..i]
                .iter()
                .any(|other| other.rows == room.rows));
            assert_eq!(
                ticket.bay.level.landing_target.as_ref().unwrap().len(),
                4 * room.pieces.len()
            );
            assert_eq!(ticket.attempt(42).level, ticket.bay.level);
        }
    }
}

#[test]
#[ignore = "30 physical puzzles, including a second run with a different cadence"]
fn physical_puzzle_board() {
    use crate::{fit_rooms::ROOMS, sim::Sim};
    for tier in 1..=10 {
        for ticket in board(tier) {
            let room = &ROOMS[ticket.bay.level.fit_room.unwrap()];
            assert_eq!(room.proof.len(), room.pieces.len());
            for cadence in [480, 600] {
                let mut sim = Sim::for_bay(&ticket.bay);
                for &(turns, x, y) in room.proof {
                    assert!(sim.ready(), "{} blocked", room.title);
                    for _ in 0..turns {
                        sim.rotate();
                    }
                    sim.aim_cursor(f32::from(x), f32::from(y), 1.);
                    assert!(sim.fire().is_some());
                    for _ in 0..cadence {
                        sim.step();
                    }
                }
                let scene = sim.scene();
                let report = sim.report();
                assert!(
                    report.won,
                    "{} at {cadence} ticks only filled {}/{}",
                    room.title, scene.objective_current, scene.objective_goal
                );
                assert_eq!(report.shots, room.pieces.len() as u32);
                assert_eq!(report.lines, 0);
                assert_eq!(report.lost, 0);
                assert_eq!(scene.objective_current, scene.objective_goal);
            }
            println!(
                "{} {} solved with {} shots",
                ticket.id,
                room.title,
                room.pieces.len()
            );
        }
    }
}
