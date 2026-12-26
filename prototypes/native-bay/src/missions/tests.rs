// These exercise the production menu dispatcher and the live native bay. The
// reports supplied after launching isolate progression from shot accuracy.
use super::{
    catalogue::{DRILLS, TOPICS},
    *,
};
use crate::{
    progression::{level_for_run, Run},
    sim::Sim,
};

fn win(c: &mut Career) {
    assert!(c.bay.is_some());
    c.finish(Report {
        won: true,
        ..Report::default()
    });
}

fn choose(c: &mut Career, id: &str) {
    let menu = c.menu.as_ref().unwrap();
    assert!(
        menu.items.iter().any(|i| i.action == id && !i.disabled),
        "{id} missing from {}",
        menu.title
    );
    c.action(id);
}

#[test]
fn school_requires_first_upgrade_then_uses_it_in_the_real_exam() {
    let mut c = Career::default();
    c.home();
    choose(&mut c, "mission:school");
    for i in 0..4 {
        choose(&mut c, &format!("mission:flight:{i}"));
        let b = c.bay.as_ref().unwrap();
        assert_eq!(b.level.standing_wall_material, 7);
        assert_eq!(
            b.level.landing_target.as_ref().unwrap().len(),
            if i == 3 { 8 } else { 4 }
        );
        assert_eq!(b.level.launch_cost, 0);
        assert_eq!(b.level.board_reset_strokes, if i == 3 { 8 } else { 1 });
        let mut sim = Sim::for_bay(b);
        assert_eq!(sim.scene().next, [0, 1, 0, 1][i]);
        assert!(sim.fire().is_some());
        sim.step();
        win(&mut c);
    }
    assert!(!action(&mut c, "mission:flight:4"));
    assert_eq!(c.profile.salvage, 15);
    assert_eq!(c.profile.milestones, 1);
    assert!(!c.awards.iter().any(|s| s == "FIRST_CONTRACT"));
    assert!(!action(&mut c, "mission:flight:4"));
    choose(&mut c, "run:workshop");
    choose(&mut c, "run:system:4");
    choose(&mut c, "run:buy:4");
    choose(&mut c, "mission:school");
    for i in 4..10 {
        choose(&mut c, &format!("mission:flight:{i}"));
        let l = &c.bay.as_ref().unwrap().level;
        assert_eq!(l.launch_cost, 20);
        assert_eq!(l.starting_funds, [480, 360, 360, 440, 520, 280][i - 4]);
        assert_eq!(l.target_score, [460, 540, 440, 420, 500, 1080][i - 4]);
        if i == 9 {
            assert_eq!(l, &level_for_run(&Run::new(0, 1, c.profile.mounted(), 0)))
        }
        win(&mut c);
    }
    assert_eq!(c.profile.licence, 10);
    assert_eq!(c.profile.runs, 0);
    choose(&mut c, "home");
    choose(&mut c, "mission:contracts");
    choose(&mut c, "mission:ticket:0");
    win(&mut c);
    assert_eq!(c.profile.salvage, 0);
    assert!(c.awards.iter().any(|s| s == "FIRST_CONTRACT"));
    choose(&mut c, "mission:retry");
    win(&mut c);
    assert_eq!(c.profile.salvage, 0);
    choose(&mut c, "mission:ticket:1");
    win(&mut c);
    assert_eq!(c.profile.milestones, 1);
    assert_eq!(c.profile.salvage, 0);
}

#[test]
fn every_drill_is_in_the_guide_and_flies_in_the_live_sim() {
    let mut c = Career::default();
    assert!(!action(&mut c, "mission:practice-drill:mat-volatile"));
    c.profile.mark = 9;
    c.profile.licence = 10;
    for &(id, _, _, lines, shots) in DRILLS {
        let i = TOPICS.iter().position(|t| t.id == id).unwrap();
        let t = &TOPICS[i];
        c.action("mission:guide");
        choose(&mut c, &format!("mission:chapter:{}", t.chapter));
        choose(&mut c, &format!("mission:topic:{i}"));
        choose(&mut c, &format!("mission:practice-drill:{id}"));
        let b = c.bay.as_ref().unwrap();
        assert_eq!(b.mode, "drill");
        assert_eq!(
            (b.level.objective_lines, b.level.launch_budget),
            (lines, shots)
        );
        assert_eq!(
            b.level.time_limit_sec > 0,
            matches!(id, "sys-magazine" | "clock")
        );
        let mut sim = Sim::for_bay(b);
        assert!(sim.fire().is_some(), "{id}");
        sim.step();
        c.pause();
        choose(&mut c, "mission:pause-guide");
        choose(&mut c, &format!("mission:chapter:{}", t.chapter));
        choose(&mut c, &format!("mission:topic:{i}"));
        assert_eq!(c.menu.as_ref().unwrap().items.len(), 1);
        assert!(!action(&mut c, "mission:practice-drill:aim"));
        c.resume();
        win(&mut c);
        choose(&mut c, &format!("mission:topic:{i}"));
    }
    assert!(!c.dirty);
}

#[test]
fn practice_and_tier_s_launch_without_paying_or_stamp_leaks() {
    let mut c = Career::default();
    assert!(!action(&mut c, "mission:sandbox"));
    c.practice = true;
    c.home();
    choose(&mut c, "mission:belt");
    choose(&mut c, "mission:set-belt:3");
    choose(&mut c, "mission:launch");
    assert_eq!(c.run.unwrap().mark, 5);
    assert!(c.run.unwrap().sandbox);
    assert_eq!(Sim::for_bay(c.bay.as_ref().unwrap()).scene().finish, 2);
    c.pause();
    choose(&mut c, "run:quit");
    choose(&mut c, "mission:target");
    choose(&mut c, "mission:set-target:0");
    choose(&mut c, "mission:launch");
    let b = c.bay.as_ref().unwrap();
    assert_eq!(b.mode, "sandbox-contract");
    assert!(b.level.piece_queue.is_some());
    win(&mut c);
    assert!(c.profile.claimed_contracts.is_empty());
    assert!(!c.tier_s);
    assert_eq!(c.profile.salvage, 0);
}

#[test]
fn skydeck_requires_all_ten_seals_and_arms_the_same_daily_clauses() {
    let mut c = Career::default();
    c.day = "2026-12-25".into();
    c.profile.mark = 10;
    c.profile.licence = 10;
    c.profile.sealed_marks = (1..10).collect();
    assert!(!action(&mut c, "mission:skydeck"));
    c.profile.sealed_marks.push(10);
    c.action("mission:skydeck");
    choose(&mut c, "mission:daily");
    let r = c.run.unwrap();
    assert_eq!(r.skydeck, Some([4, 17, 19]));
    assert_eq!(r.mark, 10);
    assert_eq!(r.seed, 20261225 ^ 0x5b7dec00);
    c.pause();
    assert!(c
        .menu
        .as_ref()
        .unwrap()
        .items
        .iter()
        .any(|i| i.action == "run:retry" && i.disabled));
}

#[test]
fn forced_material_applies_to_the_whole_belt_even_on_domino_and_bulk_jobs() {
    use crate::campaign::Bay;
    for size in [2, 4, 5] {
        for material in 0..=6 {
            for seed in [0, 140, 20261225, u32::MAX] {
                let mut bay = Bay {
                    seed,
                    ..Bay::default()
                };
                bay.level.piece_size = size;
                bay.level.material_mix[1] = 0.2;
                apply_sandbox(&mut bay.level, Some(material));
                let mut sim = Sim::for_bay(&bay);
                assert_eq!(sim.scene().finish, material);
                assert!(sim.fire().is_some());
                assert_eq!(sim.scene().finish, material);
            }
        }
    }
}

#[test]
fn tier_s_inspection_and_hazards_only_follow_their_own_tier() {
    let mut c = Career::default();
    c.tier_s = true;
    c.home();
    choose(&mut c, "floor:12");
    choose(&mut c, "mission:sandbox");
    choose(&mut c, "mission:target");
    choose(&mut c, "mission:set-target:3");
    choose(&mut c, "mission:tier");
    choose(&mut c, "mission:set-tier:9");
    choose(&mut c, "mission:axes");
    choose(&mut c, "mission:axis:10");
    let back = c.menu.as_ref().unwrap().back.clone();
    c.action(&back);
    choose(&mut c, "mission:final");
    choose(&mut c, "mission:set-final:17");
    choose(&mut c, "mission:launch");
    let run = c.run.unwrap();
    assert_eq!(run.bay, 10);
    assert_eq!(run.inspection, Some(17));
    assert_eq!(run.hazards[10], 1);
    c.pause();
    choose(&mut c, "run:quit");
    choose(&mut c, "floor:12");
    choose(&mut c, "mission:sandbox");
    choose(&mut c, "mission:tier");
    choose(&mut c, "mission:set-tier:2");
    choose(&mut c, "mission:launch");
    let run = c.run.unwrap();
    assert_eq!(run.inspection, None);
    assert_eq!(run.hazards, [0; 11]);
    assert!(c.profile.claimed_contracts.is_empty());
}

#[test]
fn early_material_drills_launch_from_the_guide_without_rewards() {
    for (name, tier, material) in [("mat-rebar", 1, 1), ("mat-cryo", 3, 3)] {
        let mut c = Career::default();
        let id = format!("mission:practice-drill:{name}");
        if tier > 1 {
            c.profile.mark = tier - 2;
            assert!(!action(&mut c, &id));
        }
        c.profile.mark = tier - 1;
        let before = c.profile.clone();
        let topic = TOPICS.iter().position(|t| t.id == name).unwrap();
        c.front();
        choose(&mut c, "mission:guide");
        choose(&mut c, "mission:chapter:2");
        choose(&mut c, &format!("mission:topic:{topic}"));
        choose(&mut c, &id);
        let b = c.bay.as_ref().unwrap();
        assert_eq!(b.mode, "drill");
        let mut sim = Sim::for_bay(b);
        for _ in 0..12 {
            if sim.scene().finish == material {
                break;
            }
            sim.aim_cursor(1120., 660., 1.);
            sim.fire().unwrap();
            for _ in 0..400 {
                sim.step();
                if sim.ready() {
                    break;
                }
            }
        }
        assert_eq!(sim.scene().finish, material);
        sim.fire().unwrap();
        sim.step();
        let intact = sim.scene().blocks.into_iter().filter(|b| {
            matches!(b.item, crate::model::Item::Cargo { finish, intact: true, .. } if finish == material)
        }).count();
        assert_eq!(intact, 4);
        c.finish(Report {
            won: true,
            full_chain: true,
            lines: 4,
            ..Default::default()
        });
        assert_eq!(c.profile, before);
        assert!(!c.dirty && c.awards.is_empty() && c.records.is_empty());
    }
}

#[test]
fn lowering_sandbox_tier_preserves_rebar_but_removes_cryo() {
    let mut c = Career::default();
    c.tier_s = true;
    c.home();
    choose(&mut c, "floor:12");
    choose(&mut c, "mission:sandbox");
    choose(&mut c, "mission:target");
    choose(&mut c, "mission:set-target:3");
    choose(&mut c, "mission:tier");
    choose(&mut c, "mission:set-tier:3");
    choose(&mut c, "mission:axes");
    choose(&mut c, "mission:axis:5");
    choose(&mut c, "mission:axis:6");
    c.action("mission:sandbox");
    choose(&mut c, "mission:tier");
    choose(&mut c, "mission:set-tier:1");
    choose(&mut c, "mission:axes");
    for id in [0, 3, 4, 5, 7, 8, 9, 10] {
        assert!(!action(&mut c, &format!("mission:axis:{id}")));
    }
    c.action("mission:sandbox");
    choose(&mut c, "mission:launch");
    assert_eq!(c.run.unwrap().hazards, [0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
}

#[test]
fn each_floor_adds_exactly_three_optional_puzzles() {
    let mut c = Career::default();
    c.action("skip");
    let salvage = c.profile.salvage;
    for tier in 1..=10 {
        c.profile.mark = tier - 1;
        c.tier = tier;
        c.home();
        choose(&mut c, "mission:contracts");
        assert_eq!(c.missions.board.len(), 3);
        assert!(c.missions.board.iter().all(|t| t.tier == tier));
        assert!(!c
            .menu
            .as_ref()
            .unwrap()
            .items
            .iter()
            .any(|i| i.action == format!("mission:set:{}", tier + 1)));
        for idx in 0..3 {
            choose(&mut c, &format!("mission:ticket:{idx}"));
            assert_eq!(c.bay.as_ref().unwrap().track, usize::from(tier - 1));
            if idx == 0 {
                let hint = c.missions.ticket.as_ref().unwrap().hint;
                let bay = c.bay.as_ref().unwrap().clone();
                c.finish(Report::default());
                assert_eq!(c.menu.as_ref().unwrap().info, hint);
                choose(&mut c, "mission:retry");
                assert_eq!(c.bay.as_ref().unwrap().level, bay.level);
            }
            win(&mut c);
            assert_eq!(puzzle_count(&c.profile, tier), idx + 1);
        }
        assert_eq!(c.profile.salvage, salvage);
        assert_eq!(c.profile.mark, tier - 1);
        assert!(!c.profile.ready());
    }
    assert_eq!(c.menu.as_ref().unwrap().info, "All 30 puzzles solved!");
}
