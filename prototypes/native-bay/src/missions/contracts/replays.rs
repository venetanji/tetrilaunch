use super::board;
use crate::sim::Sim;
use std::collections::HashSet;

#[test]
fn permanent_puzzle_board() {
    let mut ids = HashSet::new();
    let mut titles = HashSet::new();
    for tier in 1..=10 {
        let page = board(20261225, tier, &[]);
        assert_eq!(page.len(), 3);
        let claims: Vec<_> = page.iter().map(|card| card.id.clone()).collect();
        let later = board(20270101, tier, &claims);
        assert_eq!(later.len(), page.len());
        for (i, (a, b)) in page.iter().zip(later).enumerate() {
            let number = 3 * usize::from(tier - 1) + i + 1;
            assert_eq!(a.id, format!("puzzle-{number:02}"));
            assert!(ids.insert(a.id.clone()));
            assert!(titles.insert(a.bay.title.clone()));
            assert_eq!(a.id, b.id);
            assert_eq!(a.bay.seed, b.bay.seed);
            assert_eq!(a.tier, tier);
            assert_eq!(a.bay.track, usize::from(tier - 1));
            assert_eq!(a.bay.mode, "contract");
            let l = &a.bay.level;
            assert_eq!(*l, b.attempt(42).level);
            assert_eq!(l.id, tier);
            let pieces = l.piece_queue.as_ref().unwrap();
            assert!(!pieces.is_empty());
            assert_eq!(pieces.len(), l.piece_materials.len());
            let mut idle = Sim::for_bay(&a.bay);
            // Let the opening press close. A barrier of slag may span
            // the entire floor, but no starting row can sell itself.
            for _ in 0..300 {
                idle.step();
            }
            assert_eq!(idle.report().lines, 0, "{}", a.id);
            assert!(!idle.finished(), "{}", a.id);
        }
    }
    assert_eq!(ids.len(), 30);
    assert!(board(0, 0, &[]).is_empty());
    assert!(board(0, 11, &[]).is_empty());
}

#[test]
fn missed_last_piece_ends_the_attempt() {
    let puzzle = board(0, 1, &[]).remove(0);
    let mut sim = Sim::for_bay(&puzzle.bay);
    sim.aim_cursor(600., 590., 1.);
    sim.fire().unwrap();
    assert_eq!(sim.scene().pieces_left, 0);
    for _ in 0..120 * 31 {
        if sim.finished() {
            break;
        }
        sim.step();
    }
    assert!(sim.finished());
    assert!(!sim.report().won);
    let retry = Sim::for_bay(&puzzle.attempt(999));
    assert_eq!(retry.scene().pieces_left, 1);
}

// Tick from entry (120 Hz), cursor x/y, clockwise quarter turns. Use only
// controls a player has. In particular, keep the default loft and real
// reload, wait for the press and spend tools from the room's loaned rig.
#[derive(Clone, Copy, Debug)]
enum Input {
    Shot(u32, u16, u16, u8),
    Bomb(u32, u16, u16),
    Split(u32),
    Thaw(u32),
}
use Input::*;

#[rustfmt::skip]
const SOLUTIONS: [&[Input]; 30] = [
    &[Shot(0, 1200, 700, 0)],
    &[Shot(420, 1000, 680, 0)],
    &[Shot(420, 1180, 640, 1)],
    &[Shot(0, 1100, 680, 0)],
    &[Shot(420, 1200, 680, 0), Shot(956, 1040, 680, 0)],
    &[Shot(0, 1140, 700, 0), Split(100)],
    &[Shot(0, 1120, 700, 0), Thaw(10)],
    &[Shot(0, 1100, 680, 0), Thaw(185), Thaw(210)],
    &[Shot(0, 1120, 700, 0), Shot(536, 1120, 700, 0)],
    &[Shot(0, 1150, 680, 3)],
    &[Shot(420, 1040, 700, 0)],
    &[Shot(0, 1210, 700, 0), Shot(536, 1050, 700, 0)],
    &[Bomb(0, 1120, 700), Shot(536, 1120, 700, 0)],
    &[Shot(0, 1190, 700, 0)],
    &[Shot(0, 1120, 680, 0), Shot(536, 1120, 620, 0)],
    &[Shot(0, 1120, 700, 0), Shot(536, 1120, 700, 0)],
    &[Shot(0, 1260, 640, 1), Shot(536, 1120, 700, 0), Shot(1072, 1120, 700, 0)],
    &[Shot(0, 1210, 680, 0), Shot(536, 1050, 680, 0), Shot(1072, 890, 680, 0)],
    &[Shot(0, 1160, 680, 1)],
    &[Shot(0, 1140, 700, 0), Thaw(10), Thaw(35), Shot(536, 1140, 700, 0)],
    &[Shot(0, 1140, 680, 0), Split(100)],
    &[Shot(0, 1120, 680, 0)],
    &[Shot(0, 1080, 700, 0), Shot(540, 1080, 700, 0), Shot(1080, 1080, 700, 0)],
    &[Bomb(0, 1130, 660), Shot(536, 1130, 680, 0), Shot(1072, 1130, 680, 0)],
    &[Shot(50, 1080, 640, 0), Shot(586, 1100, 640, 1)],
    &[Shot(0, 1120, 700, 0), Thaw(10)],
    &[Shot(50, 1140, 640, 0), Split(150), Shot(586, 1130, 680, 0), Shot(1122, 1130, 680, 0)],
    &[Bomb(0, 1120, 660), Thaw(10), Thaw(35), Shot(536, 1120, 700, 0), Shot(1072, 1120, 700, 0)],
    &[Shot(90, 1120, 680, 0), Shot(626, 1040, 680, 0), Shot(1162, 1080, 700, 0), Shot(1698, 1080, 700, 0), Shot(2234, 1080, 700, 0)],
    &[Shot(0, 1130, 680, 0), Shot(536, 1130, 680, 0), Thaw(735), Thaw(760), Thaw(785), Thaw(810), Shot(1072, 1130, 680, 0), Shot(1608, 1130, 680, 0)],
];

#[test]
#[ignore = "plays all 30 fixed rooms with the physical cursor solver"]
fn physical_puzzle_board() {
    let rooms = (1..=10).flat_map(|tier| board(0, tier, &[]));
    for (room, actions) in rooms.zip(SOLUTIONS) {
        let bay = room.attempt(140);
        let mut sim = Sim::for_bay(&bay);
        let mut tick = 0;
        let mut delivered = 0;
        for &input in actions {
            let when = match input {
                Shot(t, ..) | Bomb(t, ..) | Split(t) | Thaw(t) => t,
            };
            while tick < when && !sim.finished() {
                sim.step();
                tick += 1;
            }
            assert!(!sim.finished(), "{} ended before {input:?}", room.id);
            match input {
                Split(_) => {
                    sim.bond().unwrap();
                }
                Thaw(_) => {
                    sim.thaw().unwrap();
                }
                Shot(_, x, y, _) | Bomb(_, x, y) => {
                    match input {
                        Shot(_, _, _, turns) => {
                            let scene = sim.scene();
                            let queue = &bay.level.piece_materials;
                            assert_eq!(scene.pieces_left, (queue.len() - delivered) as i32);
                            assert_eq!(scene.finish, queue[delivered]);
                            delivered += 1;
                            if let Some(&next) = queue.get(delivered) {
                                assert_eq!(scene.queue_finish[0], next);
                            } else {
                                assert_eq!(scene.queue[0], 255);
                            }
                            for _ in 0..turns {
                                sim.rotate();
                            }
                        }
                        _ => {
                            sim.toggle_bomb().unwrap();
                        }
                    }
                    sim.aim_cursor(f32::from(x), f32::from(y), 1.);
                    sim.fire()
                        .unwrap_or_else(|| panic!("{} cannot fire {input:?}", room.id));
                }
            }
        }
        for _ in 0..120 * 15 {
            if sim.finished() {
                break;
            }
            sim.step();
        }
        let result = sim.report();
        assert!(result.won, "{} {} {result:?}", room.id, bay.title);
        eprintln!(
            "{} {} • {} shots, {} rows",
            room.id, bay.title, result.shots, result.lines
        );
    }
}
