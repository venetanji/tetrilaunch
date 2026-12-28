// app/src/game/{level,upgrades,hazards,finals,run}.ts. Preview and launch
// both enter through level_for_run. Bay and mark are one-based.
use super::Run;
use crate::campaign::Level;
use crate::rules::Random;

pub const NAMES: [&str; 10] = [
    "Launch Bay",
    "Cargo Dock",
    "Freight Yard",
    "Assembly Line",
    "Foundry",
    "Cryo Bay",
    "Reactor Deck",
    "Orbital Ramp",
    "Gravity Well",
    "Compactor Core",
];
pub const HAZARDS: [&str; 11] = [
    "Quota Raise",
    "Fuel Levy",
    "Shift Cut",
    "Crosswind",
    "Sweeper Detail",
    "Cryo Cargo",
    "Rebar Cargo",
    "Slag Cargo",
    "Volatile Cargo",
    "Tar Cargo",
    "Magnetic Cargo",
];
pub const FINALS: [&str; 20] = [
    "Rush Order",
    "Rate Cut",
    "Head Gale",
    "Tail Gale",
    "Double Shift",
    "Tight Gauge",
    "Cold Chain",
    "Ice Wall",
    "Rebar Run",
    "Cold Weld",
    "Slag Run",
    "Slag Wall",
    "Powder Keg",
    "Hair Trigger",
    "Tar Run",
    "Fouled Bay",
    "Bled Hydraulics",
    "Haulage Bond",
    "Odd Lots",
    "Full Rebar",
];
pub const FINAL_DETAIL: [&str; 20] = [
    "Add $875 to the quota.",
    "Each row pays 20% less after upgrades.",
    "A steady headwind at the bay limit.",
    "A tailwind at the limit with triple gusts.",
    "Double the press speed.",
    "Lose two columns. Each column already at the limit cuts four cells of congestion allowance.",
    "At least 22% cryo. Thaw frozen cells before selling them.",
    "Start with 11 frozen cells and at least 16% cryo.",
    "At least 32% rebar. Only Bond Breaker separates it.",
    "No seams break on landing or under the press.",
    "At least 17% slag. Slag cannot complete a row.",
    "Start with 11 slag cells and at least 8% slag.",
    "All ordinary cargo becomes volatile. Use a soft landing.",
    "At least 20% volatile. Detonations trigger 15% sooner.",
    "At least 18% tar. Its welds survive Bond Breaker.",
    "At least 12% tar. Congestion starts 12 cells earlier.",
    "Press alignment assistance runs at 35%.",
    "Triple the spill fine.",
    "Only special shipments. All six materials share the belt.",
    "All ordinary cargo becomes rebar.",
];
pub const HAZARD_DETAIL: [&str; 11] = [
    "Add $300 to every quota.",
    "Raise the launch cost for every remaining bay.",
    "Cut the clock in every remaining bay, down to 45 seconds.",
    "Raise the wind cap and gust strength.",
    "Speed up the press 8% and lose one open column.",
    "Adds cryo to the belt. Strike frozen cells with another shipment to thaw them before the press hits.",
    "Adds rebar to the belt. It stays whole under pressure. Aim flat to fill a row.",
    "Slag occupies a slot but cannot complete a row.",
    "Volatile cargo alone bears the flame. A hard landing takes nearby cells and costs funds.",
    "Tar welds to nearby cargo. Bond Breaker leaves the welds intact.",
    "Magnetic cargo snaps into alignment with nearby cells.",
];
// Source MaterialMix property order is significant to seeded floating-point draws.
const BELT: [usize; 6] = [4, 3, 1, 2, 5, 6];
const MATERIALS: [usize; 6] = [3, 1, 4, 2, 5, 6];
const BELT_CAP: f64 = 1.0 / 3.0;
const GUST: f32 = 0.015;
const REACTOR_FUNDS: i32 = 60;

// Extra net funds per reference shift, before scaling to the song.
// Five base rows on opening tiers. Taper as press speed, harder cargo
// and spill fines take over. The last two tiers already carry a premium.
const SONG_PRESSURE: [i32; 10] = [500, 500, 450, 400, 350, 300, 250, 200, 100, 0];

fn economy(level: &mut Level, rung: u8) {
    let n = i32::from(rung) - 1;
    let i = i32::from(level.id) - 1;
    let base = 1080 + 36 * n + (180 + 4 * n) * i;
    let premium = 1.0 + 0.05 * f64::from((n - 7).max(0));
    level.target_score = (f64::from(base) * premium).round() as i32;
    level.launch_cost = 20 + (10 * n + 4) / 9;
    level.starting_funds = 8 * level.launch_cost;
}
pub fn base_level(tier: u8, bay: u8) -> Level {
    let mark = tier.clamp(1, 10);
    let id = bay.clamp(1, 10);
    let n = i32::from(mark) - 1;
    let i = i32::from(id) - 1;
    let fine = 1 + ((24 + 2 * i) * n + 4) / 9;
    let wind = if i < 3 {
        0.
    } else {
        (3 + 2 * (i - 3)) as f32 / 100.
    };
    let mut level = Level {
        mark,
        id,
        name: NAMES[i as usize].into(),
        compactor_speed: 1.2 + 0.05 * i as f32,
        joint_break_stretch: if mark == 10 && id == 10 {
            f32::INFINITY
        } else {
            2.2 * (1. + i as f32 / 9.) * (1. + 0.1 * n as f32)
        },
        joint_stiffness: (0.9 + 0.01 * i as f32).min(0.98),
        score_per_line: 100 + 10 * i,
        penalty_per_lost_piece: fine,
        volatile_loss: (fine + 2) / 4,
        time_limit_sec: 180 - 4 * n as u32,
        wind_max: wind,
        wind_gust: wind * GUST,
        ..Level::default()
    };
    economy(&mut level, mark);
    level
}
pub fn apply_upgrades(l: &mut Level, rig: [u8; 10]) {
    let [bay, launcher, press, magazine, reactor, bonds, demo, thaw, cushion, incinerator] =
        rig.map(|v| v.min(3));
    l.compactor_open_cells = (l.compactor_open_cells + 2 * bay).min(18);
    l.pile_allowance += i32::from(bay) * 4;
    l.launch_power *= 1. + 0.06 * f32::from(launcher);
    l.wind_assist = (l.wind_assist + 0.2 * f32::from(launcher)).min(0.85);
    l.compactor_speed *= 1. + 0.08 * f32::from(press);
    l.settle_assist *= 1. + 0.6 * f32::from(press);
    if magazine > 0 {
        l.cooldown_ms = (f64::from(l.cooldown_ms) * (1. - 0.15 * f64::from(magazine)))
            .round()
            .max(120.) as u32;
    }
    l.starting_funds += REACTOR_FUNDS * i32::from(reactor);
    l.score_per_line += 15 * i32::from(reactor);
    l.bond_breaker_charges += bonds;
    if bonds >= 2 {
        l.weak_bond_types = vec![3, 4];
        l.weak_bond_mult = if bonds == 3 { 0.5 } else { 0.7 };
    }
    l.bomb_charges += 2 * demo;
    if demo == 3 {
        l.bomb_resupply_lines = 4;
        l.bomb_blast_mult *= 1.35;
        l.salvage_per_cube = (l.salvage_per_cube * 3 + 1) / 2;
    }
    l.thaw_charges += 3 * thaw;
    if cushion > 0 {
        l.cushion_cells = 2 + 2 * cushion;
        l.cushion_mult = [1., 1.15, 1.3, 1.4][usize::from(cushion)];
    }
    if incinerator > 0 {
        l.incinerator_relief = 0.25 * f32::from(incinerator);
    }
}

// Keep stable hazard IDs for profiles, the HUD and the sandbox. The new
// unlock order is not a prefix of HAZARDS. Zero is the retired quota axis.
pub const HAZARD_TIERS: [u8; 11] = [0, 1, 1, 2, 3, 3, 1, 6, 7, 8, 9];

pub fn hazard_axes(tier: u8) -> impl Iterator<Item = usize> {
    (1..HAZARDS.len()).filter(move |&id| HAZARD_TIERS[id] <= tier)
}

pub fn hazard_offers(seed: u32, mark: u8, cleared: u8) -> [usize; 2] {
    // Preserve the early tiers' numeric alternative at every stop. From
    // Tier 4 on, the three material hands always have at least two choices.
    let forced = mark >= 4 && matches!(cleared, 2 | 5 | 8);
    let mark = mark.clamp(1, 10);
    let mut pool: Vec<_> = hazard_axes(mark).filter(|&id| !forced || id >= 5).collect();
    let salt = if forced { 0x9e3779b9 } else { 0x85ebca6b };
    let mut rng = Random(seed ^ u32::from(cleared).wrapping_mul(salt));
    for i in (1..pool.len()).rev() {
        let j = (rng.next() * (i + 1) as f64) as usize;
        pool.swap(i, j);
    }
    // Introduce rebar and cryo as choices, with the first shuffled numeric
    // card as the alternative. Only taking the hazard changes the belt.
    if cleared == 1 && matches!(mark, 1 | 3) {
        let material = if mark == 1 { 6 } else { 5 };
        return [*pool.iter().find(|&&id| id < 5).unwrap(), material];
    }
    let first = pool[0];
    let second = *pool[1..]
        .iter()
        .find(|&&id| forced || first < 5 || id < 5)
        .unwrap();
    [first.min(second), first.max(second)]
}
fn price(mark: u8, notches: u8, mut next: i32) -> i32 {
    let skip = (mark - 1) / 2;
    let mut prev = 1;
    let mut sum = 0;
    for i in 0..skip + notches {
        if i >= skip {
            sum += prev;
        }
        (prev, next) = (next, prev + next);
    }
    sum
}
fn ratchets(l: &mut Level, h: [u8; 11], song: bool) {
    l.target_score += 300 * i32::from(h[0]);
    // In song mode a late charge lasts the whole track. Preserve the original
    // Tier 1 ramp through its first three levies and four cuts. Then ease off:
    // Reactor I buys eight launches even under the maximum levy, and the
    // shortest 144s shift loses at most one sixth of its earning window.
    let (levy, cut) = if song {
        let levy = price(1, h[1].min(3), 1) + i32::from(h[1].saturating_sub(3));
        let cut = price(1, h[2].min(4), 2) + i32::from(h[2].saturating_sub(4));
        (levy.min(REACTOR_FUNDS / 8), cut.min(24))
    } else {
        (price(l.mark, h[1], 1), price(l.mark, h[2], 2))
    };
    l.launch_cost += levy;
    l.time_limit_sec = l.time_limit_sec.saturating_sub(cut as u32).max(45);
    l.wind_max += 0.03 * f32::from(h[3]);
    l.wind_gust = l.wind_max * GUST;
    l.compactor_speed *= 1. + 0.08 * f32::from(h[4]);
    l.compactor_open_cells = l
        .compactor_open_cells
        .saturating_sub(h[4])
        .max(l.compactor_min_line_cells + 1);
    for (i, id) in MATERIALS.iter().enumerate() {
        let n = h[i + 5];
        if n > 0 {
            l.material_mix[*id] = (0.07 + 0.05 * f64::from(n - 1)).min(0.32);
        }
    }
    let total: f64 = BELT.iter().map(|&k| l.material_mix[k]).sum();
    if total > BELT_CAP {
        for k in BELT {
            l.material_mix[k] *= BELT_CAP / total;
        }
    }
}
fn clause(l: &mut Level, id: usize) {
    let schedule = |l: &mut Level, k: usize, rate: f64| {
        l.material_mix[k] = (l.material_mix[k] + 0.05).min(BELT_CAP).max(rate);
    };
    match id {
        0 => l.target_score += 875,
        1 => l.score_per_line = (l.score_per_line * 4 + 2) / 5,
        2 => {
            l.wind_lock = Some(-1.);
            l.wind_gust = 0.;
        }
        3 => {
            l.wind_lock = Some(1.);
            l.wind_gust = l.wind_max * GUST * 3.;
        }
        4 => l.compactor_speed *= 2.,
        5 => {
            let take = (l.compactor_open_cells - l.compactor_min_line_cells - 1).min(2);
            l.compactor_open_cells -= take;
            l.pile_allowance -= 4 * i32::from(2 - take);
        }
        6 => schedule(l, 3, 0.22),
        7 | 11 => {
            let material = if id == 7 { 3 } else { 4 };
            l.standing_wall = vec![2, 2, 2, 0, 2, 2, 1, 0];
            l.standing_wall_material = material;
            schedule(l, material as usize, if id == 7 { 0.16 } else { 0.08 });
        }
        8 => schedule(l, 1, 0.32),
        9 => {
            l.joint_break_stretch = f32::INFINITY;
            l.weak_bond_types.clear();
            l.weak_bond_mult = 1.;
        }
        10 => schedule(l, 4, 0.17),
        12 | 19 => {
            let k = if id == 12 { 2 } else { 1 };
            let other: f64 = BELT
                .iter()
                .filter(|&&i| i != k)
                .map(|&i| l.material_mix[i])
                .sum();
            l.material_mix[k] = (1. - other).max(0.);
        }
        13 => {
            schedule(l, 2, 0.2);
            l.volatile_trigger_mult = 0.85;
        }
        14 => schedule(l, 5, 0.18),
        15 => {
            schedule(l, 5, 0.12);
            l.pile_allowance -= 12;
        }
        16 => l.settle_assist *= 0.35,
        17 => l.penalty_per_lost_piece *= 3,
        18 => {
            let mut left = 1. - BELT.iter().map(|&k| l.material_mix[k]).sum::<f64>();
            let mut pool = BELT.to_vec();
            while left > 1e-9 && !pool.is_empty() {
                let share = left / pool.len() as f64;
                left = 0.;
                for &k in &pool {
                    let add = share.min(BELT_CAP - l.material_mix[k]);
                    l.material_mix[k] += add;
                    left += share - add;
                }
                pool.retain(|&k| l.material_mix[k] < BELT_CAP - 1e-9);
            }
        }
        _ => {}
    }
}
fn apply_clauses(l: &mut Level, ids: &[usize]) {
    if ids.is_empty() {
        return;
    }
    let before = l.material_mix;
    for &id in ids {
        clause(l, id);
    }
    if matches!(ids.last(), Some(12 | 18 | 19)) {
        return;
    }
    // Newly scheduled materials keep their full share. Only shrink the rest.
    let mut held = 0.;
    let mut rest = 0.;
    for k in BELT {
        if l.material_mix[k] > before[k] {
            held += l.material_mix[k];
        } else {
            rest += l.material_mix[k];
        }
    }
    if held + rest > BELT_CAP && rest > 0. {
        let scale = (BELT_CAP - held).max(0.) / rest;
        for k in BELT {
            if l.material_mix[k] <= before[k] {
                l.material_mix[k] *= scale;
            }
        }
    }
}
pub fn level_for_run(run: &Run) -> Level {
    let mut l = base_level(run.mark, run.bay);
    if run.skydeck.is_some() {
        economy(&mut l, run.mark + 1);
        l.scrap_per_line = 1;
        l.scrap_per_bay = 5;
    }
    // Price the shift against the eight base launches plus Reactor I.
    // Extra reactor funds and carry remain a head start for the player.
    let stock_funds = l.starting_funds + REACTOR_FUNDS;
    apply_upgrades(&mut l, run.tiers);
    ratchets(&mut l, run.hazards, run.song_run);
    if run.bay == 10 {
        if let Some(id) = run.inspection {
            apply_clauses(&mut l, &[id]);
        }
    }
    if let Some(ids) = run.skydeck {
        let count = usize::from((run.bay - 1) / 3);
        apply_clauses(&mut l, &ids[..count]);
    }
    if run.song_run {
        // Both capstone hands remove ordinary shipments. Packing whole
        // shapes takes more shots per sale, so each row earns a premium.
        if run.bay == 10 && matches!(run.inspection, Some(18 | 19)) {
            l.score_per_line = l.score_per_line * 5 / 2;
            if run.inspection == Some(18) {
                // Reserve three quarters for rebar, cryo and magnetic loads.
                // The rest retains all six materials in their draft ratios.
                // Test sweeps with a larger demolition multiplier won without
                // a single row. Pay most for taking out slag with volatiles.
                for i in BELT {
                    l.material_mix[i] *= 0.25;
                }
                for i in [1, 3, 6] {
                    l.material_mix[i] += 0.25;
                }
                l.salvage_per_cube *= 3;
                l.slag_bounty *= 7;
            }
        }
        // Add the same base work to each bay of the tier, including practice.
        // The shorter ninth song asks for proportionally less. Shift Cuts
        // still raise the required rate. No surcharge on Skydeck or Tier 10.
        // Only the displayed seconds round up. The quota uses the exact ticks.
        let ticks = crate::tempo::ticks(l.id);
        let net = f64::from(l.target_score - stock_funds + SONG_PRESSURE[usize::from(l.mark - 1)]);
        let shift = f64::from(l.time_limit_sec * 120);
        l.target_score = stock_funds + (net * f64::from(ticks) / shift).round() as i32;
        l.song_ticks = ticks;
        l.time_limit_sec = ticks.div_ceil(120);
    }
    if run.bay > 1 {
        l.starting_funds += run.carry
    }
    l.bond_breaker_charges = run.bonds;
    l.thaw_charges = run.thaw;
    if run.sandbox {
        crate::missions::apply_sandbox(&mut l, run.material);
    }
    l
}
