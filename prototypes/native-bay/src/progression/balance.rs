//! Play the real inspection with a prepared late career. Only the earlier
//! flights are supplied. Shots, rig, refits, drafts and verdict use game code.
use super::*;
use crate::sim::Sim;

const ODD_LOTS: usize = 18;
const FULL_REBAR: usize = 19;

fn inspect(seed: u32, last: usize) -> Run {
    // Six slots, 9 completed tiers of earnings. No puzzle rewards required.
    let mut p = Profile {
        licence: 10,
        mark: 9,
        salvage: 9 * 60,
        ..Profile::default()
    };
    assert!(p.buy_slot());
    assert!(p.buy_slot());
    for id in [4, 1, 1, 3, 3, 2, 7, 7, 6, 6] {
        assert!(p.buy(id));
    }
    assert!(p.valid());
    let mut run = Run::new(seed, 10, p.mounted(), 0);
    run.song_run = true;
    // Simulate the nine preceding receipts only. Purchase each refit from
    // its actual scrap budget, then choose cards through the same draft.
    for bay in 2..=10 {
        let l = level_for_run(&run);
        run.advance(
            &l,
            Report {
                won: true,
                lines: 19,
                scrap: 19 * l.scrap_per_line,
                charges: [0, 0, 0],
                funds: l.target_score + 150,
                ..Default::default()
            },
        );
        if run.refit() {
            for id in [4, 6, 3, 2, 2, 7, 1] {
                if run.tiers[id] < 3 {
                    let mut order = [0; 10];
                    order[id] = 1;
                    if let Some(next) = run.quote(order) {
                        run = next;
                    }
                }
            }
        }
        let mut hand = run.hand();
        let mut pick = vec![];
        if bay == 10 {
            run.toggle(&mut pick, last);
        } else {
            // Prefer rigid or magnetic cargo, double down when legal.
            let pref = [10, 6, 4, 9, 3, 5, 1, 2, 7, 8];
            hand.sort_by_key(|n| pref.iter().position(|x| x == n).unwrap());
            if hand[0] >= 5 || ![2, 5, 8].contains(&bay) {
                hand[1] = hand[0];
            }
            for id in hand {
                run.toggle(&mut pick, id);
            }
        }
        assert_eq!(run.quota(), pick.len());
        run = run.project(&pick);
    }
    run
}

// Based on native::tests::fly, with the live cursor solver. The control
// case fires into the center without turning pieces or using the thaw tool.
fn pilot(run: &Run, policy: usize, fixed: bool) -> Report {
    let level = level_for_run(run);
    let mut sim = Sim::for_bay(&Bay {
        rig: run.tiers,
        seed: run.seed,
        level: level.clone(),
        mode: "run".into(),
        ..Default::default()
    });
    // Policies 0..4 fire as soon as the loader is ready. 5..8 leave
    // roughly 1.6 seconds to settle and aim one row lower.
    let mut next = policy % 8 * 13;
    let (spacing, y) = if policy < 5 { (0, 510.) } else { (194, 550.) };
    let mut rng = crate::rules::Random(policy as u32);
    for step in 0..level.song_ticks as usize {
        if step >= next && sim.ready() && sim.report().funds < level.target_score {
            let s = sim.scene();
            let mut counts = [0; 8];
            for block in &s.blocks {
                if (960.0..1280.0).contains(&block.x) && block.y >= 360. {
                    counts[((block.x - 960.) / 40.) as usize] += 1;
                }
            }
            let col = (0..7usize)
                .min_by_key(|&i| (counts[i] + counts[i + 1], i.abs_diff(3)))
                .unwrap();
            let rotates = match policy % 5 {
                0 => 0,
                1 | 2 => usize::from(s.next >= 5),
                3 => usize::from([0, 3, 4].contains(&s.next)),
                _ => (rng.next() * 4.) as usize,
            };
            if !fixed {
                for _ in 0..rotates {
                    sim.rotate();
                }
                sim.thaw();
            }
            let mut x =
                (998. + col as f32 * 39. + (rng.next() as f32 - 0.5) * 48.).clamp(980., 1240.);
            if policy % 2 == 1 {
                x = 1090. + rng.next() as f32 * 125.;
            }
            if s.blocks.len() >= [20, 26, 32, 38, usize::MAX][policy % 5]
                && s.launches.is_multiple_of(3)
            {
                sim.toggle_bomb();
            }
            sim.aim_cursor(if fixed { 1120. } else { x }, y, 1.);
            sim.fire().unwrap();
            next = step + spacing;
        }
        sim.step();
        if sim.finished() {
            let r = sim.report();
            if r.won {
                assert_eq!(step + 1, level.song_ticks as usize);
                assert!(r.funds >= level.target_score);
            }
            return r;
        }
    }
    panic!("missing last-beat verdict")
}

#[test]
fn song_hazards_respect_launch_and_earning_limits() {
    for mark in 1..=10 {
        let mut run = Run::new(140, mark, STOCK, 0);
        run.song_run = true;
        for b in 1..=10 {
            run.bay = b;
            run.hazards = [0; 11];
            let base = level_for_run(&run);
            for notch in 1..=16 {
                run.hazards[1] = notch;
                run.hazards[2] = notch;
                let l = level_for_run(&run);
                assert!(
                    l.starting_funds >= 8 * l.launch_cost,
                    "{mark}/{b} levy {notch}: ${}",
                    l.launch_cost
                );
                assert!(
                    l.target_score <= base.target_score * 120 / 100,
                    "{mark}/{b} shift {notch}: ${}",
                    l.target_score
                );
            }
        }
    }
}

#[test]
fn final_premiums_only_apply_to_the_song_inspection() {
    for seed in 140..150 {
        for id in [ODD_LOTS, FULL_REBAR] {
            let mut run = inspect(seed, id);
            let song = level_for_run(&run);
            run.song_run = false;
            let clock = level_for_run(&run);
            assert_eq!(song.score_per_line, clock.score_per_line * 5 / 2);
            assert_eq!(song.song_ticks, crate::tempo::ticks(10));
            assert!((song.material_mix.iter().sum::<f64>() - 1.).abs() < 1e-10);
            if id == ODD_LOTS {
                assert_eq!(song.salvage_per_cube, clock.salvage_per_cube * 3);
                assert_eq!(song.slag_bounty, clock.slag_bounty * 7);
                assert!(song.material_mix[1..=6]
                    .iter()
                    .all(|&w| w > 0. && w <= 1. / 3. + 1e-10));
            } else {
                assert_eq!(song.salvage_per_cube, clock.salvage_per_cube);
                assert_eq!(song.material_mix, clock.material_mix);
            }
            run.song_run = true;
            run.bay = 9;
            let ninth = level_for_run(&run);
            run.inspection = None;
            assert_eq!(ninth, level_for_run(&run));
        }
    }
}

// The inspection pilot stops shooting at quota. This one keeps shooting
// through the final beat, alternating two low landing targets. It earned
// $2,597 against the old $1,145 opening quota with the school Reactor.
#[test]
#[ignore = "plays the opening song past quota"]
fn physical_opening_surplus() {
    let mut rig = STOCK;
    rig[REACTOR] = 2;
    let mut run = Run::new(146, 1, rig, 0);
    run.song_run = true;
    let level = level_for_run(&run);
    let mut sim = Sim::for_bay(&Bay {
        rig,
        seed: run.seed,
        level: level.clone(),
        mode: "run".into(),
        ..Default::default()
    });
    let mut next = 78;
    for step in 0..level.song_ticks {
        if step >= next && sim.ready() {
            let scene = sim.scene();
            if scene.next >= 5 {
                sim.rotate();
            }
            let x = if scene.launches.is_multiple_of(2) {
                1020.
            } else {
                1120.
            };
            sim.aim_cursor(x, 700., 1.);
            sim.fire().unwrap();
            next = step + 245;
        }
        sim.step();
    }
    let r = sim.report();
    assert!(
        r.won && r.bonus_lines > 0 && r.funds < 2 * level.target_score,
        "{r:?}"
    );
}

#[test]
#[ignore = "plays Tier 10 Full Rebar until the last beat"]
fn physical_full_rebar() {
    let run = inspect(149, FULL_REBAR);
    let r = pilot(&run, 4, false);
    assert!(r.won && r.lines > 0 && r.salvaged == 0, "{r:?}");
}

#[test]
#[ignore = "plays Tier 10 Odd Lots until the last beat"]
fn physical_odd_lots() {
    let run = inspect(157, ODD_LOTS);
    let r = pilot(&run, 6, false);
    assert!(r.won && r.lines > 0 && r.salvaged > 0, "{r:?}");
}

#[test]
#[ignore = "360 physical inspections, a balance sample rather than a player win rate"]
fn survey_song_inspections() {
    for id in [ODD_LOTS, FULL_REBAR] {
        for (fixed, seeds, policies) in [
            (false, 140..150, 0..5),
            (true, 140..150, 0..5),
            (false, 140..160, 5..9),
        ] {
            let trials = seeds.len() * policies.len();
            let wins = std::thread::scope(|s| {
                let jobs: Vec<_> = seeds
                    .map(|seed| {
                        let policies = policies.clone();
                        s.spawn(move || {
                            let run = inspect(seed, id);
                            policies
                                .filter(|&policy| pilot(&run, policy, fixed).won)
                                .count()
                        })
                    })
                    .collect();
                jobs.into_iter().map(|j| j.join().unwrap()).sum::<usize>()
            });
            eprintln!(
                "{} fixed={fixed} policies={policies:?} wins={wins}/{trials}",
                FINALS[id]
            );
        }
    }
}
