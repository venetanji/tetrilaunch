// Same comparison as app/sim/bots.ts: fixed, randomized and pile-aware.
// Keep the bot's target stream separate from the game's sequence.
use super::*;

pub(super) fn seeds() -> impl Iterator<Item = u64> {
    (1..=15).chain([crate::SEED])
}

pub(super) fn random_aim(s: &mut Sim, rng: &mut u64) {
    let x = 965. + 48. * Sim::take(rng) as f32;
    let y = 362. + 53. * Sim::take(rng) as f32;
    s.aim(x, y);
    for _ in 0..Sim::take(rng) % 4 {
        s.rotate();
    }
}

#[test]
#[ignore = "full runs, cargo test --release --locked -- --ignored --nocapture"]
fn balance_sweep() {
    std::thread::scope(|scope| {
        for tier in [3, 4, 5, 6, 7] {
            scope.spawn(move || sweep(tier));
        }
    });
}
fn sweep(tier: u8) {
    for policy in ["random", "aim", "fixed"] {
        let mut wins = 0;
        let mut alarms = 0;
        let mut shots = 0;
        let mut rows = 0;
        let mut seconds = 0;
        let mut stock = false;
        for seed in seeds() {
            let mut s = Sim::configured(seed, [false; 10], tier);
            let mut rng = seed;
            let mut congested = false;
            while !s.over {
                if s.ready() {
                    match policy {
                        "random" => random_aim(&mut s, &mut rng),
                        "aim" if s.launches != 0 => {
                            // Aim at the lowest open column pair.
                            let mut heights = [0; 8];
                            for (_, b) in s.bodies.iter() {
                                let p = b.translation();
                                if (960.0..1280.0).contains(&p.x) && p.y >= PRESS_TOP {
                                    heights[((p.x - 960.) / CELL) as usize] += 1;
                                }
                            }
                            let col = (0..7)
                                .min_by_key(|&i| (heights[i] + heights[i + 1], i.abs_diff(3)))
                                .unwrap();
                            s.aim(1050. + col as f32 * 28., 550.);
                        }
                        _ => {}
                    }
                    s.fire().unwrap();
                }
                s.step();
                congested |= s.load() != Load::Normal;
            }
            let won = s.funds >= s.target();
            if seed == crate::SEED {
                stock = won;
            }
            wins += u32::from(won);
            alarms += u32::from(congested);
            shots += s.launches;
            rows += s.lines;
            seconds += (s.economy.seconds * 120 - s.remaining) / 120;
        }
        eprintln!("tier={tier} {policy} wins={wins}/16 seed140={stock} congestion={alarms}/16 shots={shots} rows={rows} seconds={seconds}");
    }
}
