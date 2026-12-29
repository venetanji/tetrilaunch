use super::*;
use profile::STOCK;

#[path = "balance.rs"]
mod balance;

// Expected values here come from the original levelForRun, hazardOffers,
// togglePick and notchPrice functions, with no script engine in the tests.
#[test]
fn every_bay_uses_the_original_quota_and_stock_row_price() {
    let targets = [
        [1080, 1260, 1440, 1620, 1800, 1980, 2160, 2340, 2520, 2700],
        [1116, 1300, 1484, 1668, 1852, 2036, 2220, 2404, 2588, 2772],
        [1152, 1340, 1528, 1716, 1904, 2092, 2280, 2468, 2656, 2844],
        [1188, 1380, 1572, 1764, 1956, 2148, 2340, 2532, 2724, 2916],
        [1224, 1420, 1616, 1812, 2008, 2204, 2400, 2596, 2792, 2988],
        [1260, 1460, 1660, 1860, 2060, 2260, 2460, 2660, 2860, 3060],
        [1296, 1500, 1704, 1908, 2112, 2316, 2520, 2724, 2928, 3132],
        [1332, 1540, 1748, 1956, 2164, 2372, 2580, 2788, 2996, 3204],
        [1436, 1659, 1882, 2104, 2327, 2549, 2772, 2995, 3217, 3440],
        [1544, 1782, 2020, 2257, 2495, 2732, 2970, 3208, 3445, 3683],
    ];
    for (m, row) in targets.iter().enumerate() {
        let mut run = Run::new(140, m as u8 + 1, STOCK, 0);
        for (i, &target) in row.iter().enumerate() {
            run.bay = i as u8 + 1;
            let bare = base_level(run.mark, run.bay);
            let stock = level_for_run(&run);
            assert_eq!(bare.target_score, target);
            assert_eq!(stock.target_score, target);
            assert_eq!(stock.song_ticks, 0);
            assert_eq!(bare.score_per_line, 100 + i as i32 * 10);
            assert_eq!(stock.score_per_line, bare.score_per_line + 15);
            assert_eq!(stock.starting_funds, 8 * stock.launch_cost + 60);
            assert_eq!(stock.joint_break_stretch.is_infinite(), (m, i) == (9, 9));
        }
    }
}

#[test]
fn song_quotas_follow_each_bays_net_rate_and_full_track() {
    // Ticks from the decoded tracks, including the short penultimate song.
    let ticks = [
        23232, 18567, 19484, 19735, 19908, 19447, 19802, 19721, 12569, 21569,
    ];
    for mark in 1..=10 {
        let mut run = Run::new(140, mark, STOCK, 0);
        for (i, &duration) in ticks.iter().enumerate() {
            run.bay = i as u8 + 1;
            run.song_run = false;
            let original = level_for_run(&run);
            run.song_run = true;
            let timed = level_for_run(&run);
            assert_eq!(timed.song_ticks, duration);
            assert_eq!(timed.time_limit_sec, duration.div_ceil(120));
            // Comparing cross-products bounds rounding to half a dollar.
            let shift = i64::from(original.time_limit_sec) * 120;
            let net = |level: &Level| i64::from(level.target_score - original.starting_funds);
            let pressure = [500, 500, 450, 400, 350, 300, 250, 200, 100, 0][mark as usize - 1];
            let error = net(&timed) * shift - (net(&original) + pressure) * i64::from(duration);
            assert!(error.abs() * 2 <= shift, "Tier {mark}, bay {}", run.bay);
        }
    }
}

#[test]
fn every_song_costs_more_at_each_higher_tier() {
    for bay in 1..=10 {
        let mut previous = 0;
        for mark in 1..=10 {
            let mut run = Run::new(140, mark, STOCK, 0);
            run.song_run = true;
            run.bay = bay;
            let l = level_for_run(&run);
            assert!(l.target_score > previous, "Tier {mark}, bay {bay}");
            previous = l.target_score;
        }
    }
}

#[test]
fn song_quotas_preserve_rig_and_carry_benefits_and_price_the_final() {
    let mut run = Run::new(140, 1, STOCK, 0);
    run.song_run = true;
    assert_eq!(level_for_run(&run).target_score, 1683);
    run.bay = 9;
    assert_eq!(level_for_run(&run).target_score, 1849);
    run.carry = 150;
    run.tiers[REACTOR] = 3;
    run.hazards[1] = 3;
    let ninth = level_for_run(&run);
    assert_eq!((ninth.starting_funds, ninth.launch_cost), (490, 24));
    assert_eq!(ninth.target_score, 1849);
    run.bay = 10;
    run.hazards[2] = 4;
    assert_eq!(level_for_run(&run).target_score, 3389);
    run.inspection = Some(0);
    let rush = level_for_run(&run);
    assert_eq!((rush.target_score, rush.time_limit_sec), (4320, 180));
    run.song_run = false;
    let original = level_for_run(&run);
    assert_eq!(
        (original.target_score, original.time_limit_sec),
        (3575, 169)
    );
}

#[test]
fn song_shift_cut_respects_the_floor_and_skydeck_uses_its_own_economy() {
    let mut run = Run::new(140, 10, STOCK, 0);
    run.song_run = true;
    run.bay = 9;
    for (n, quota) in [(3, 2687), (5, 2796), (6, 2815), (16, 3022)] {
        run.hazards[2] = n;
        let level = level_for_run(&run);
        assert_eq!((level.target_score, level.time_limit_sec), (quota, 105));
    }
    run.hazards[2] = 0;
    run.bay = 10;
    run.skydeck = Some([2, 6, 18]);
    let roof = level_for_run(&run);
    assert_eq!((roof.starting_funds, roof.target_score), (308, 4833));
    assert_eq!(roof.scrap_per_line, 1);
}

#[test]
fn song_hub_and_practice_preview_match_the_launch() {
    let mut c = career();
    c.song_run = true;
    c.home();
    let start = &c.menu.as_ref().unwrap().items[0].detail;
    assert!(start.contains("10 bays") && start.contains("27 min"));
    click(&mut c, "front");
    click(&mut c, "mission:guide");
    click(&mut c, "mission:chapter:1");
    let money = &c.menu.as_ref().unwrap().items;
    assert!(money.iter().any(|i| i.detail.contains("$1683")));
    assert!(money.iter().any(|i| i.detail.contains("194s")));
    c.home();
    click(&mut c, "run:deep");
    assert_eq!(c.bay.as_ref().unwrap().level.target_score, 1683);

    let mut c = Career::default();
    c.song_run = true;
    c.practice = true;
    c.home();
    click(&mut c, "mission:bay");
    click(&mut c, "mission:set-bay:9");
    let detail = &c.menu.as_ref().unwrap().items[0].detail;
    assert!(detail.contains("$2098 target") && detail.contains("105 s"));
    click(&mut c, "mission:launch");
    let l = &c.bay.as_ref().unwrap().level;
    assert_eq!((l.target_score, l.song_ticks), (2098, 12569));
    c.pause();
    click(&mut c, "run:quit");
    click(&mut c, "mission:tier");
    click(&mut c, "mission:set-tier:1");
    click(&mut c, "mission:final");
    let rush = &c.menu.as_ref().unwrap().items[1].detail;
    assert!(rush.contains("$4069 target"));
    click(&mut c, "mission:set-final:0");
    click(&mut c, "mission:launch");
    assert_eq!(c.bay.as_ref().unwrap().level.target_score, 4069);
}

#[test]
fn later_tiers_keep_the_original_seeded_deals() {
    // Each pair of hexadecimal digits is the original hand after a bay.
    for (seed, mark, expected) in [
        (0, 6, "2557474656453667"),
        (0, 10, "239a132989281468"),
        (140, 6, "1457271457342657"),
        (140, 10, "255a15286a49346a"),
        (u32::MAX, 6, "4556452657234767"),
        (u32::MAX, 10, "285735385923265a"),
    ] {
        let actual: String = (1..=8)
            .flat_map(|bay| hazard_offers(seed, mark, bay))
            .map(|id| char::from_digit(id as u32, 16).unwrap())
            .collect();
        assert_eq!(actual, expected, "seed {seed}, tier {mark}");
    }
}

#[test]
fn early_deals_never_offer_locked_hazards() {
    for (mark, pool) in [
        (1, &[1, 2, 6][..]),
        (2, &[1, 2, 3, 6][..]),
        (3, &[1, 2, 3, 4, 5, 6][..]),
        (4, &[1, 2, 3, 4, 5, 6][..]),
        (5, &[1, 2, 3, 4, 5, 6][..]),
    ] {
        assert_eq!(hazard_axes(mark).collect::<Vec<_>>(), pool);
        for seed in 0..128 {
            for bay in 1..=8 {
                let [a, b] = hazard_offers(seed, mark, bay);
                assert!(a < b && pool.contains(&a) && pool.contains(&b));
                assert_eq!(a >= 5, mark >= 4 && matches!(bay, 2 | 5 | 8));
            }
        }
    }
}

#[test]
fn capstone_taps_use_the_same_indices_as_the_shipped_draft() {
    let mut run = Run::new(140, 10, STOCK, 0);
    run.bay = 2;
    let mut h = vec![];
    assert_eq!(run.hand(), [2, 5]);
    for axis in [2, 2] {
        run.toggle(&mut h, axis);
    }
    assert!(h.is_empty());
    run.bay = 3;
    for axis in [5, 5] {
        run.toggle(&mut h, axis);
    }
    assert_eq!(h, [5, 5]);
    run.toggle(&mut h, 10);
    assert_eq!(h, [5, 10]);
    run.toggle(&mut h, 5);
    assert_eq!(h, [10]);
    run.bay = 4;
    h.clear();
    for axis in [1, 1] {
        run.toggle(&mut h, axis);
    }
    assert_eq!(h, [1, 1]);
    assert_eq!(run.project(&h).hazards[1], 2);
    run.bay = 10;
    assert_eq!(run.hand(), [18, 19]);
    assert_eq!(run.quota(), 1);
}

#[test]
fn ratchets_scale_by_mark_and_cap_the_clock_board_and_belt() {
    let prices = [
        (4, 6, 2583),
        (6, 10, 4179),
        (10, 16, 6762),
        (16, 26, 10941),
        (26, 42, 17703),
    ];
    for mark in 1..=10 {
        let (levy, cut, full) = prices[usize::from((mark - 1u8) / 2)];
        let mut run = Run::new(140, mark, STOCK, 0);
        let base = level_for_run(&run);
        run.hazards = [0, 3, 3, 0, 0, 0, 0, 0, 0, 0, 0];
        let third = level_for_run(&run);
        assert_eq!(third.launch_cost - base.launch_cost, levy);
        assert_eq!(base.time_limit_sec - third.time_limit_sec, cut);
        run.hazards = [16; 11];
        let capped = level_for_run(&run);
        assert_eq!(capped.launch_cost - base.launch_cost, full);
        assert_eq!(capped.time_limit_sec, 45);
        assert_eq!(capped.compactor_open_cells, 9);
        assert!((capped.material_mix.iter().sum::<f64>() - 1. / 3.).abs() < 1e-12);
    }
}

#[test]
fn all_final_clauses_arm_only_on_the_last_bay() {
    for (id, name) in FINALS.iter().enumerate() {
        let mut run = Run::new(0, id as u8 / 2 + 1, [3; 10], 0);
        run.bay = 9;
        let ninth = level_for_run(&run);
        run.inspection = Some(id);
        assert_eq!(level_for_run(&run), ninth);
        run.bay = 10;
        let last = level_for_run(&run);
        run.inspection = None;
        assert_ne!(last, level_for_run(&run), "{name}");
        if [12, 18, 19].contains(&id) {
            assert!((last.material_mix.iter().sum::<f64>() - 1.).abs() < 1e-12);
        }
        if id == 9 {
            assert!(last.joint_break_stretch.is_infinite());
            assert!(last.weak_bond_types.is_empty());
        }
    }
}

fn career() -> Career {
    let mut c = Career::default();
    c.profile.licence = 10;
    c.seed_word = 140;
    c.tier = 1;
    c.home();
    c
}
fn click(c: &mut Career, id: &str) {
    let menu = c.menu.as_ref().unwrap();
    assert!(
        menu.items.iter().any(|i| i.action == id && !i.disabled),
        "{id} unavailable: {menu:?}"
    );
    c.action(id);
}
fn clear(c: &mut Career) {
    let l = &c.bay.as_ref().unwrap().level;
    let r = Report {
        won: true,
        funds: l.target_score + 220,
        lines: 10,
        scrap: l.scrap_per_line * 10,
        ..Default::default()
    };
    c.finish(r);
    c.finish(r);
}
fn next(c: &mut Career) {
    click(c, "run:continue");
    if c.progress.phase == Phase::Refit {
        let before = c.run.unwrap();
        click(c, "run:add:4");
        click(c, "run:undo:4");
        assert_eq!(c.run, Some(before));
        click(c, "run:add:4");
        click(c, "run:pay");
        assert_eq!(
            c.run.unwrap().scrap,
            before.scrap - REFIT_COST[before.tiers[REACTOR] as usize]
        );
    }
    let run = c.run.unwrap();
    for pick in &run.hand()[..run.quota()] {
        click(c, &format!("run:pick:{pick}"));
    }
    let preview = level_for_run(&run.project(&c.progress.picks));
    click(c, "run:launch");
    assert_eq!(c.bay.as_ref().unwrap().level, preview);
}

#[test]
fn song_extra_rows_pay_for_a_refit_once_and_carry_the_final_surplus() {
    let mut c = career();
    c.song_run = true;
    let mut run = Run::new(140, 1, STOCK, 0);
    run.bay = 3;
    play_run(&mut c, run);
    let l = &c.bay.as_ref().unwrap().level;
    // Ten rows plus bay pay would leave 30 scrap, short of the 35 for
    // Reactor II. Three additional rows make the purchase possible.
    let report = Report {
        won: true,
        funds: l.target_score + 73,
        lines: 13,
        bonus_lines: 3,
        scrap: 13 * l.scrap_per_line,
        ..Report::default()
    };
    c.finish(report);
    c.finish(report);
    let after = c.run.unwrap();
    assert_eq!((after.carry, after.lines, after.scrap), (73, 13, 36));
    let receipt = c.menu.as_ref().unwrap();
    let payout = receipt.payout.unwrap();
    assert_eq!((payout.carry, payout.earned, payout.balance), (73, 36, 36));
    assert_eq!(c.hud().bay, Some(3));
    assert_eq!(c.hud().reserve + report.scrap as i32, payout.balance);
    assert!(receipt.info.contains("+300 points, +6 scrap"));
    assert!(receipt.info.len() <= 85);
    click(&mut c, "run:continue");
    click(&mut c, "run:add:4");
    click(&mut c, "run:pay");
    let paid = c.run.unwrap();
    assert_eq!(
        (paid.tiers[REACTOR], paid.scrap, paid.scrap_earned),
        (2, 1, 36)
    );
    assert_eq!(c.profile.loadout, STOCK);
}

#[test]
fn play_the_ladder_by_menu_through_all_ten_tier_claims() {
    let mut c = career();
    for tier in 1..=10 {
        click(&mut c, "run:deep");
        for bay in 1..=10 {
            let run = c.run.unwrap();
            assert_eq!((run.mark, run.bay), (tier, bay));
            assert_eq!(run.carry, if bay == 1 { 0 } else { 150 });
            assert_eq!(
                run.tiers[REACTOR],
                match bay {
                    1..=3 => 1,
                    4..=6 => 2,
                    _ => 3,
                }
            );
            clear(&mut c);
            if bay < 10 {
                next(&mut c);
            }
        }
        assert_eq!(c.profile.runs, u32::from(tier));
        assert_eq!(c.profile.sealed_marks.len(), tier as usize);
        assert_eq!(c.records.len(), tier as usize);
        assert!(c.profile.ready());
        assert!(!c.profile.skydeck_open());
        assert_eq!(c.profile.loadout, STOCK);
        assert_eq!(c.profile.salvage, 60 * i32::from(tier));
        click(&mut c, "home");
        click(&mut c, "run:claim");
        assert!(!c.profile.ready());
        assert_eq!(c.profile.mark, tier);
        // Tier 10 plus the final seal is a single trip to the roof.
        assert_eq!(tower(&c).floor, tier + 1);
        assert!(c.dismiss_unlock());
        assert!(!c.dismiss_unlock());
    }
    assert!(c.profile.skydeck_open());
    assert!(c.profile.skydeck_celebrated);
    assert_eq!(c.profile.record_run(10, 10, true, 0, false), 60);
    assert_eq!(c.profile.milestones, 0);
    assert!(!c.profile.tier_run_done);
    assert_eq!(c.profile.salvage, 660);
}

#[test]
fn retry_restores_snapshot_and_refiles_once_without_a_seal() {
    let mut c = career();
    click(&mut c, "run:deep");
    c.pause();
    click(&mut c, "run:retry");
    assert_ne!(c.run.unwrap().seed, 140);
    assert_eq!(c.run.unwrap().restarts, 0);
    clear(&mut c);
    next(&mut c);
    let start = c.bay.clone().unwrap();
    c.finish(Report::default());
    click(&mut c, "run:retry");
    click(&mut c, "run:back");
    assert_eq!(c.run.unwrap().restarts, 0);
    click(&mut c, "run:retry");
    click(&mut c, "run:accept");
    assert_eq!(c.run.unwrap().restarts, 1);
    assert_eq!(start.seed, c.bay.as_ref().unwrap().seed);
    assert_eq!(start.level, c.bay.as_ref().unwrap().level);
    for bay in 2..=10 {
        clear(&mut c);
        if bay < 10 {
            next(&mut c);
        }
    }
    assert_eq!(c.profile.runs, 1);
    assert_eq!(c.profile.best_bay, 10);
    assert!(c.profile.sealed_marks.is_empty());
    assert_eq!(c.profile.salvage, 60);
}

#[test]
fn school_rescue_budget_locks_mounting_and_shed() {
    let mut p = Profile {
        licence: 4,
        ..Profile::default()
    };
    assert_eq!(p.school_grant(), 15);
    assert_eq!(p.school_grant(), 0);
    p.salvage = 0;
    assert_eq!(p.school_grant(), 15);
    assert!(!p.buy(1));
    assert!(p.buy(REACTOR));
    assert_eq!(p.school_grant(), 0);
    p.licence = 10;
    p.salvage = 500;
    assert!(p.buy(1));
    assert!(!p.buy(0));
    assert!(p.buy(3));
    assert!(!p.buy(3));
    p.mark = 1;
    assert!(p.buy(0));
    assert!(p.buy(2));
    assert!(p.stowed[2]);
    assert!(!p.mount(2));
    let cost = p.cost();
    assert!(p.mount(3));
    assert!(p.mount(2));
    assert_eq!(p.cost(), cost);
    assert_eq!(p.mounted()[3], 0);
    assert!(p.buy_slot());
    assert!(p.mount(3));
    assert_eq!(p.count(), 5);
    assert!(p.valid());
    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(p, serde_json::from_str(&json).unwrap());
}

#[test]
fn skydeck_and_tier_s_keep_their_own_records_without_ladder_rewards() {
    let mut c = career();
    c.profile.mark = 10;
    c.profile.sealed_marks = (1..=10).collect();
    let before = c.profile.clone();
    let mut sky = Run::new(140, 10, [2; 10], 120);
    sky.skydeck = Some([0, 2, 4]);
    sky.advance(&level_for_run(&sky), Report::default());
    assert_eq!(sky.thaw, 0);
    assert_eq!(sky.bonds, 0);
    let mut order = [0; 10];
    order[THAW] = 1;
    order[BONDS] = 1;
    let updated = sky.quote(order).unwrap();
    assert_eq!((updated.bonds, updated.thaw, updated.scrap), (1, 3, 15));
    sky.bay = 10;
    assert!(!sky.inspection_due());
    assert_eq!(sky.quota(), 1);
    play_run(&mut c, sky);
    c.pause();
    c.action("run:retry");
    assert!(c.paused);
    assert_eq!(c.run, Some(sky));
    c.resume();
    clear(&mut c);
    assert_eq!(before, c.profile);
    let mut sandbox = Run::new(140, 10, STOCK, 0);
    sandbox.sandbox = true;
    sandbox.bay = 10;
    play_run(&mut c, sandbox);
    clear(&mut c);
    assert_eq!(before, c.profile);
    assert_eq!(c.records.len(), 2);
}

#[test]
fn workshop_routes_paid_systems_to_real_drills_and_fits_the_run() {
    let mut c = career();
    c.profile.salvage = 600;
    click(&mut c, "run:workshop");
    click(&mut c, "run:system:1");
    click(&mut c, "run:buy:1");
    assert_eq!(c.profile.salvage, 585);
    assert!(c.profile.drill_seen[1]);
    click(&mut c, "run:drill:1");
    assert_eq!(c.bay.as_ref().unwrap().mode, "drill");
    c.pause();
    click(&mut c, "mission:quit");
    assert_eq!(c.menu.as_ref().unwrap().title, "Workshop");
    click(&mut c, "run:system:1");
    click(&mut c, "run:buy:1");
    assert_eq!(c.profile.loadout[1], 2);
    click(&mut c, "run:mount:1");
    assert_eq!(c.profile.mounted(), STOCK);
    click(&mut c, "run:mount:1");
    click(&mut c, "run:inspect:12");
    assert_eq!(c.profile.salvage, 570);
    click(&mut c, "run:extra:1");
    click(&mut c, "run:inspect:11");
    click(&mut c, "run:extra:0");
    c.action("run:extra:0");
    assert_eq!(c.profile.salvage, 425);
    assert!(c.profile.has("survey"));
    click(&mut c, "home");
    click(&mut c, "run:deep");
    let run = c.run.unwrap();
    assert_eq!((run.tiers[1], run.scrap), (2, 30));
    assert!((c.bay.unwrap().level.launch_power - 1.12).abs() < 1e-5);
}

#[test]
fn only_a_complete_staged_order_can_spend_scrap() {
    let mut c = career();
    let mut run = Run::new(140, 1, STOCK, 89);
    run.bay = 3;
    play_run(&mut c, run);
    clear(&mut c);
    click(&mut c, "run:continue");
    click(&mut c, "run:add:4");
    click(&mut c, "run:add:4");
    let balance = c.run.unwrap().scrap;
    c.action("run:add:4");
    assert_eq!(c.run.unwrap().scrap, balance);
    assert_eq!(c.progress.order[4], 2);
    click(&mut c, "run:pay");
    c.action("run:pay");
    assert_eq!(c.run.unwrap().scrap, balance - 90);
    assert_eq!(c.run.unwrap().scrap_earned, balance);
    assert_eq!(c.run.unwrap().tiers[4], 3);
    assert_eq!(c.profile.loadout, STOCK);
    c.action("run:launch");
    assert_eq!(c.progress.phase, Phase::Draft);
}

#[test]
fn one_bay_practice_replays_the_same_setup_and_leaves_the_ladder_unchanged() {
    let mut c = career();
    c.practice = true;
    let mut run = Run::new(140, 5, STOCK, 0);
    run.sandbox = true;
    run.material = Some(2);
    let before = c.profile.clone();
    play_run(&mut c, run);
    let l = c.bay.as_ref().unwrap().level.clone();
    assert_eq!(l.material_mix[2], 1.);
    clear(&mut c);
    assert_eq!(c.progress.phase, Phase::Result);
    assert_eq!(c.profile, before);
    click(&mut c, "run:restart");
    assert_eq!(c.bay.unwrap().level, l);
}

#[test]
fn early_material_offer_is_optional_and_never_a_free_upgrade() {
    for (tier, axis, material) in [(1, 6, 1), (3, 5, 3)] {
        for seed in 0..256 {
            let [partner, offer] = hazard_offers(seed, tier, 1);
            assert!((1..=4).contains(&partner));
            assert_eq!(offer, axis);
        }
        let mut c = career();
        c.profile.mark = tier - 1;
        c.tier = tier;
        c.home();
        click(&mut c, "run:deep");
        let start = c.profile.clone();
        assert_eq!(c.bay.as_ref().unwrap().level.material_mix, [0.; 8]);
        clear(&mut c);
        click(&mut c, "run:continue");
        let run = c.run.unwrap();
        let plain = run.project(&[run.hand()[0]]);
        assert_eq!(level_for_run(&plain).material_mix, [0.; 8]);
        click(&mut c, &format!("run:pick:{axis}"));
        click(&mut c, "run:launch");
        let l = &c.bay.as_ref().unwrap().level;
        assert_eq!(l.id, 2);
        let mut expected = [0.; 8];
        expected[material] = 0.07;
        assert_eq!(l.material_mix, expected);
        assert_eq!(c.profile, start);
        assert_eq!(c.run.unwrap().tiers, STOCK);
    }
}

fn tower(c: &Career) -> &crate::campaign::Hub {
    let crate::campaign::Layout::Tower(h) = &c.menu.as_ref().unwrap().layout else {
        panic!("expected the tier hub")
    };
    h
}

#[test]
fn unlock_begins_on_claim_and_survives_a_restart_as_seen() {
    let mut c = career();
    c.profile.tier_run_done = true;
    c.profile.milestones = 3;
    c.home();
    assert!(c.profile.ready());
    assert!(tower(&c).unlock_phase().is_none());
    assert!(!c.menu.as_ref().unwrap().unlock_fanfare());
    click(&mut c, "run:claim");
    assert_eq!(c.profile.salvage, 0);
    assert_eq!(c.profile.celebrated_mark, Some(1));
    assert!(c.dirty);
    assert_eq!(tower(&c).floor, 2);
    assert_eq!(tower(&c).unlock_car(false), Some(2.));
    assert_eq!(tower(&c).unlock_car(true), Some(1.));
    assert!(c.menu.as_ref().unwrap().unlock_fanfare());
    let save = serde_json::to_vec(&c.profile).unwrap();
    click(&mut c, "floor:3");
    assert!(tower(&c).unlock_phase().is_some());
    assert!(c.dismiss_unlock());
    assert!(!c.dismiss_unlock());
    assert_eq!(tower(&c).unlock_car(true), Some(2.));
    assert!(c.menu.as_ref().unwrap().unlock_fanfare());
    assert!(c.run.is_none());
    c.front();
    assert!(!c.menu.as_ref().unwrap().unlock_fanfare());
    let mut reloaded = career();
    reloaded.profile = serde_json::from_slice(&save).unwrap();
    reloaded.home();
    assert!(!reloaded.menu.as_ref().unwrap().unlock_fanfare());
    assert!(!reloaded.dismiss_unlock());
}

#[test]
fn unlock_waits_for_the_last_seal_after_claiming_tier_ten() {
    let mut c = career();
    c.profile.mark = 9;
    c.profile.sealed_marks = (1..=10).filter(|&n| n != 3).collect();
    c.profile.milestones = 3;
    c.profile.tier_run_done = true;
    c.home();
    click(&mut c, "run:claim");
    assert_eq!(c.profile.celebrated_mark, Some(10));
    assert_eq!(tower(&c).floor, 10);
    assert!(c.menu.as_ref().unwrap().unlock_fanfare());
    assert_eq!(c.profile.record_run(3, 10, true, 0, false), 0);
    assert!(c.profile.skydeck_open());
    assert!(!c.profile.skydeck_celebrated);
    c.home();
    assert_eq!(tower(&c).floor, 11);
    assert_eq!(tower(&c).unlock_car(false), Some(11.));
    assert!(c.profile.skydeck_celebrated);
    assert!(c.menu.as_ref().unwrap().unlock_fanfare());
    click(&mut c, "floor:11");
    assert!(!c.dismiss_unlock());
    assert!(c.menu.as_ref().unwrap().unlock_fanfare());
    c.front();
    c.home();
    assert!(!c.menu.as_ref().unwrap().unlock_fanfare());
}

#[test]
fn unlock_legacy_profiles_skip_old_ladder_rides_but_keep_future_claims() {
    let mut c = career();
    c.profile = serde_json::from_str(r#"{"mark":6,"licence":10}"#).unwrap();
    c.home();
    assert!(!c.menu.as_ref().unwrap().unlock_fanfare());
    c.profile.milestones = 3;
    c.profile.tier_run_done = true;
    assert!(c.profile.claim());
    c.profile = serde_json::from_slice(&serde_json::to_vec(&c.profile).unwrap()).unwrap();
    c.home();
    assert_eq!(tower(&c).floor, 8);
    assert!(c.menu.as_ref().unwrap().unlock_fanfare());
    click(&mut c, "floor:4");
    assert_eq!(tower(&c).floor, 4);
    assert!(tower(&c).unlock_phase().is_none());
    assert!(c.menu.as_ref().unwrap().unlock_fanfare());
}

#[test]
fn dry_dock_quote_and_undo_remain_reachable_by_direction() {
    let mut c = career();
    let mut run = Run::new(140, 10, [1; 10], 500);
    run.bay = 7;
    c.run = Some(run);
    c.progress.phase = Phase::Refit;
    c.progress.order = [1; 10];
    refit(&mut c, run);
    let menu = c.menu.as_ref().unwrap();
    assert!(matches!(
        menu.layout,
        crate::campaign::Layout::Refit {
            left: 150,
            cost: 350,
            ..
        }
    ));
    let mut visited = vec![false; menu.items.len()];
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        if std::mem::replace(&mut visited[i], true) {
            continue;
        }
        for (dx, dy) in [(-1., 0.), (1., 0.), (0., 1.), (0., -1.)] {
            stack.push(menu.neighbour(i, dx, dy));
        }
    }
    for (ch, seen) in menu.items.iter().zip(visited) {
        assert!(seen, "unreachable {}", ch.action);
    }
    click(&mut c, "run:undo:3");
    let menu = c.menu.as_ref().unwrap();
    assert!(matches!(
        menu.layout,
        crate::campaign::Layout::Refit {
            left: 185,
            cost: 315,
            ..
        }
    ));
    assert_eq!(menu.items[c.focus].action, "run:add:3");
    assert_eq!(c.run, Some(run));
}
