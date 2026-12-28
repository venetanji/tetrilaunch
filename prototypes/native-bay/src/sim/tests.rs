use super::*;

fn bay(f: impl FnOnce(&mut Level)) -> Sim {
    let mut bay = Bay {
        seed: 140,
        ..Default::default()
    };
    f(&mut bay.level);
    Sim::for_bay(&bay)
}

#[test]
fn shape_preview_survives_demolition_and_matches_the_physical_shot() {
    for shape in 0..7 {
        for size in [2, 4, 5] {
            let mut s = bay(|l| {
                l.piece_queue = Some(vec![shape, 4]);
                l.hide_next_preview = true;
                l.piece_size = size;
                l.bomb_charges = 1;
            });
            s.rotate();
            let before = s.scene();
            assert_eq!(before.queue[0], 254);
            assert!(before.preview_cells.is_empty());
            s.toggle_bomb().unwrap();
            assert_eq!(s.scene().queue[0], shape);
            s.fire().unwrap();
            assert_eq!(s.scene().next, shape);
            assert_eq!(s.scene().bombs.len(), 1);
            s.since_shot = u32::MAX;
            let (p, _) = s.launch();
            s.fire().unwrap();
            let shot = s.scene();
            assert_eq!(shot.queue[0], 255);
            assert_eq!(shot.blocks.len(), size as usize);
            for block in shot.blocks {
                assert!(before.loaded_cells.iter().any(|[x, y]| {
                    (block.x - p.x - x * CELL).abs() < 0.001
                        && (block.y - p.y - y * CELL).abs() < 0.001
                }));
                if size == 4 {
                    assert!(matches!(block.item, Item::Cargo { intact: true, .. }));
                }
            }
        }
    }
}

#[test]
fn a_surviving_spring_does_not_hide_a_twisted_or_separated_face() {
    for turn in 0..4 {
        let mut s = bay(|l| l.piece_sequence = Some(vec![1]));
        for _ in 0..turn {
            s.rotate();
        }
        s.fire().unwrap();
        let [corner, top, left, bottom] = s.in_flight[0];
        let links = |s: &Sim, alpha| {
            let mut masks = [0; 4];
            for b in s.render_scene(alpha).blocks {
                if let Item::Cargo {
                    cell,
                    linked,
                    intact,
                    ..
                } = b.item
                {
                    assert!(!intact);
                    masks[cell as usize] = linked;
                }
            }
            masks
        };
        // A disappearing corner exposes the same faces as its removal.
        // The remaining three corners share two edges and a diagonal spring.
        s.cargo[slot(corner)].blink = Some(0);
        s.elapsed = 20;
        assert_eq!(links(&s, 1.), [0, 12, 10, 6]);
        s.elapsed = 40;
        assert_eq!(links(&s, 1.), [0, 12, 10, 6]);
        s.remove_and_wake(vec![corner]);
        s.bodies[top].set_rotation(Rotation::new(0.03), true);
        s.remember_tears();
        assert_eq!(links(&s, 1.), [0, 12, 10, 6]);
        // Independent body rotation turns both sides of that seam into
        // exposed cuts, even with the exact original center distance.
        s.bodies[top].set_rotation(Rotation::new(FRAC_PI_2), true);
        s.remember_tears();
        assert_eq!(links(&s, 1.), [0, 4, 10, 4]);
        let away = s.bodies[left].translation() - s.bodies[bottom].translation();
        let origin = *s.bodies[left].translation();
        let pos = origin + away * 0.25;
        s.bodies[left].set_translation(pos, true);
        s.remember_tears();
        assert_eq!(links(&s, 1.), [0, 4, 2, 0]);
        // The spring can pull the pieces flush again. That cannot heal a cut.
        s.bodies[top].set_rotation(Rotation::new(0.), true);
        s.bodies[left].set_translation(origin, true);
        s.remember_tears();
        for alpha in [0., 0.25, 0.5, 0.75, 1.] {
            assert_eq!(links(&s, alpha), [0, 4, 2, 0]);
        }
        assert_eq!(s.impulse.len(), 3);
    }
}

// Inspect the final render data by original cell ID. Arena iteration order
// changes when the next load occupies the slots freed by a sale.
fn fragment_links(scene: Scene, shape: u8, turn: u8) -> [Option<u8>; 4] {
    let mut masks = [None; 4];
    for b in scene.blocks {
        if let Item::Cargo {
            cell,
            turn: actual,
            linked,
            intact,
            ..
        } = b.item
        {
            assert_eq!((b.color, actual), (shape, turn));
            assert!(!intact, "whole stamp after losing a joint on cell {cell}");
            assert!(masks[cell as usize].replace(linked).is_none());
        }
    }
    masks
}

#[test]
fn pressure_exposes_both_faces_even_when_the_stem_stays_flush() {
    for returning in [false, true] {
        let mut s = bay(|l| l.piece_sequence = Some(vec![2]));
        // Turn the T so just its stem (cell 3) meets the press.
        for _ in 0..3 {
            s.rotate();
        }
        s.fire().unwrap();
        let group = s.in_flight[0];
        for (h, [x, y]) in
            group
                .into_iter()
                .zip([[860., 520.], [860., 560.], [860., 600.], [820., 560.]])
        {
            s.bodies[h].set_translation(vector![x, y], true);
            s.bodies[h].set_linvel(Vector::zeros(), true);
        }
        s.tick = if returning { s.stroke() + 3 } else { 3 };
        let mut events = vec![];
        s.fracture(800., &mut events);
        assert_eq!(events.len(), 3);
        assert_eq!(s.impulse.len(), 3);
        let expected = [6, 5, 3, 0].map(Some);
        assert_eq!(fragment_links(s.scene(), 2, 1), expected);
        // Even if it falls back into the same gap it cannot hide the break.
        for y in [650., 560.] {
            s.bodies[group[3]].set_translation(vector![820., y], true);
            assert_eq!(fragment_links(s.scene(), 2, 1), expected);
        }
    }
}

#[test]
fn selling_a_row_keeps_only_surviving_links_after_slot_reuse() {
    for shape in 0..7 {
        for turn in 0..4 {
            let points = offsets(shape, turn);
            let right = points.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
            let bottom = points.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            let cells = points.map(|[x, y]| [1260. + x - right, 700. + y - bottom]);
            // Sell each distinct occupied row, including middle rows where
            // the survivors may share only a long, non-face spring.
            for (row, [_, y]) in cells.into_iter().enumerate() {
                if cells[..row].iter().any(|p| p[1] == y) || cells.iter().all(|p| p[1] == y) {
                    continue;
                }
                let mut s = bay(|l| l.piece_sequence = Some(vec![shape]));
                for _ in 0..(turn + 4 - initial_turn(shape)) % 4 {
                    s.rotate();
                }
                s.fire().unwrap();
                let group = s.in_flight[0];
                let mut remaining = 0u8;
                for (i, h) in group.into_iter().enumerate() {
                    let [x, v] = cells[i];
                    s.bodies[h].set_translation(vector![x, v], true);
                    s.bodies[h].set_linvel(Vector::zeros(), true);
                    if v != y {
                        remaining |= 1 << i;
                    }
                }
                for col in 0..8 {
                    let x = 1260. - col as f32 * CELL;
                    if !cells.contains(&[x, y]) {
                        s.spawn(vector![x, y], Vector::zeros(), 0);
                    }
                }
                s.bodies[s.press].set_translation(vector![947., 540.], true);
                s.tick = 1;
                let mut events = vec![];
                s.settle(&mut events);
                assert!(
                    matches!(events.as_slice(), [Event::Clear { y: sold, slots: 8, .. }] if *sold == y)
                );
                let expected = std::array::from_fn(|i| {
                    (remaining & (1 << i) != 0).then_some(remaining & !(1 << i))
                });
                assert_eq!(fragment_links(s.scene(), shape, turn), expected);

                // Refill the same eight slots with unrelated cargo. Neither
                // matching coordinates nor recycled handles can heal the seam.
                let replacements: [_; 8] = std::array::from_fn(|col| {
                    s.spawn(
                        vector![1260. - col as f32 * CELL, y],
                        Vector::zeros(),
                        shape,
                    )
                });
                for (i, h) in group.into_iter().enumerate() {
                    if cells[i][1] == y {
                        assert!(!s.bodies.contains(h));
                        assert!(replacements.iter().any(|&r| slot(r) == slot(h)));
                    }
                }
                assert_eq!(fragment_links(s.render_scene(0.5), shape, turn), expected);
            }
        }
    }
}

#[test]
fn bulk_cut_persists_even_when_no_frame_was_drawn_during_the_twist() {
    let mut s = bay(|l| {
        l.piece_size = 5;
        l.piece_sequence = Some(vec![0]);
    });
    s.fire().unwrap();
    let group = s.live.as_ref().unwrap().special_flights[0].clone();
    s.remove_and_wake(vec![group[4]]);
    for (i, &h) in group[..4].iter().enumerate() {
        s.bodies[h].set_translation(vector![1000. + i as f32 * CELL, 520.], true);
        s.bodies[h].set_linvel(Vector::zeros(), true);
    }
    let first = group[0];
    s.bodies[first].set_rotation(Rotation::new(FRAC_PI_2), true);
    s.step();
    s.bodies[first].set_rotation(Rotation::new(0.), true);
    s.step();
    for alpha in [0., 0.5, 1.] {
        let mut blocks = s.render_scene(alpha).blocks;
        blocks.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert!(matches!(blocks[0].item, Item::Special { cuts: 2, .. }));
        assert!(matches!(blocks[1].item, Item::Special { cuts: 1, .. }));
    }
}

#[test]
fn tiny_and_bulk_keep_the_cut_on_the_side_of_the_sold_row() {
    for size in [2, 5] {
        let mut s = bay(|l| {
            l.piece_size = size;
            l.piece_sequence = Some(vec![0]);
        });
        if size == 2 {
            s.rotate();
        }
        s.fire().unwrap();
        let group = s.live.as_ref().unwrap().special_flights[0].clone();
        // The turned domino and the long L both have one cell hanging
        // below the right end. Only its top should tear when the row sells.
        for (i, h) in group.into_iter().enumerate() {
            let pos = if i + 1 == size as usize {
                vector![1260., 700.]
            } else {
                vector![1260. - (size as usize - 2 - i) as f32 * CELL, 660.]
            };
            s.bodies[h].set_translation(pos, true);
            s.bodies[h].set_linvel(Vector::zeros(), true);
            s.bodies[h].set_rotation(Rotation::new(0.12), true);
        }
        assert!(
            s.scene()
                .blocks
                .iter()
                .all(|b| matches!(b.item, Item::Special { cuts: 0, .. })),
            "unbroken {size}-cell shipment"
        );
        for col in size - 1..8 {
            s.spawn(vector![1260. - col as f32 * CELL, 660.], Vector::zeros(), 0);
        }
        s.bodies[s.press].set_translation(vector![947., 540.], true);
        s.tick = 1;
        s.settle(&mut vec![]);
        let scene = s.scene();
        assert_eq!(scene.lines, 1);
        assert_eq!(scene.blocks.len(), 1);
        assert!(matches!(
            scene.blocks[0].item,
            Item::Special { cuts: 4, .. }
        ));
    }
}

#[test]
fn press_breaks_only_incident_bonds_in_both_directions_and_bond_breaker_ignores_speed() {
    for material in [0, REBAR] {
        let mut s = bay(|l| {
            l.piece_sequence = Some(vec![0]);
            l.bond_breaker_charges = 1;
        });
        s.finish = material;
        s.fire().unwrap();
        let mut fx = vec![];
        assert_eq!(s.impulse.len(), 6);
        s.tick = s.stroke() + 3;
        for (i, h) in s.in_flight[0].into_iter().enumerate() {
            s.bodies[h].set_translation(vector![820. + i as f32 * CELL, 520.], true);
        }
        s.fracture(800., &mut fx);
        assert_eq!(fx.len(), if material == REBAR { 0 } else { 3 });
        assert!(s.bond().is_some());
        assert_eq!(s.impulse.len(), 0);
        assert_eq!(s.report().charges[0], 0);
    }
}

#[test]
fn gold_is_persistent_and_materials_control_slot_eligibility() {
    for finish in [0, SLAG, CRYO] {
        let mut s = bay(|l| {
            l.standing_wall = vec![1; 7];
            l.standing_wall_material = GOLD;
            l.thaw_charges = 1;
            l.objective_lines = 1;
            l.target_score = i32::MAX;
            l.scrap_per_line = 3;
            l.bomb_resupply_lines = 1;
            l.bomb_charges = 0;
        });
        let h = s.spawn(vector![980., 700.], Vector::zeros(), 0);
        s.cargo[slot(h)].finish = finish;
        let x = 960. - s.press_width() / 2.;
        s.bodies[s.press].set_translation(vector![x, 540.], true);
        s.tick = 1;
        if finish == CRYO {
            assert!(matches!(s.thaw(), Some(Event::Thaw(980., 700.))));
            assert_eq!(s.report().charges[2], 0);
            assert!(s.thaw().is_none());
        }
        s.settle(&mut vec![]);
        if finish == SLAG {
            assert_eq!(s.lines, 0);
            continue;
        }
        assert_eq!(s.lines, 1);
        assert_eq!(s.scrap_count(), 7);
        assert_eq!(s.report().scrap, 3);
        assert_eq!(s.report().charges[1], 1);
        assert!(s.scene().objective_met);
    }
}

#[test]
fn rotated_tv_follows_the_shipped_arc_and_survives_an_ordinary_landing() {
    // Measured on app Game(makeBaseLevel(0), {}, 140), O, rotateRight,
    // aimAt(1150,675). These are actual center and speed observations.
    for material in [0, REBAR] {
        let mut s = bay(|l| l.piece_sequence = Some(vec![1]));
        s.finish = material;
        s.aim_at(1150., 675., 1.);
        s.rotate();
        let guide = s.scene().guide;
        s.fire().unwrap();
        let group = s.in_flight[0];
        for tick in 1..=240 {
            s.step();
            let p = group
                .iter()
                .map(|&h| *s.bodies[h].translation())
                .sum::<Vector<f32>>()
                / 4.;
            let speed = s.bodies[group[0]].linvel().norm() / 60.;
            let expected = match tick {
                2 => Some((208.96, 218.43, 27.20)),
                20 => Some((359.81, 70.70, 20.72)),
                60 => Some((641.74, -43.50, 12.55)),
                120 => Some((955.42, 224.04, 18.10)),
                _ => None,
            };
            if let Some((x, y, v)) = expected {
                assert!(
                    (p.x - x).hypot(p.y - y) < 0.2 && (speed - v).abs() < 0.05,
                    "tick {tick}: {p:?} {speed}"
                );
            }
            if tick <= 120 && tick % 6 == 0 {
                let [x, y] = guide[tick / 6];
                assert!((p.x - x).abs() < 0.2 && (p.y - y).abs() < CELL * 0.5);
            }
            if tick == 240 {
                assert!((p.y - 680.).abs() < 5. && speed < 2.5, "{p:?}, {speed}");
            }
            assert_eq!(s.impulse.len(), 6, "tick {tick}");
        }
    }
}

#[test]
fn first_school_shot_closes_the_trench_and_keeps_the_gold_for_the_verdict() {
    let mut s = bay(|l| {
        l.name = "Close the Row".into();
        l.launch_cost = 0;
        l.time_limit_sec = 0;
        l.starting_funds = 0;
        l.target_score = i32::MAX;
        l.piece_sequence = Some(vec![0]);
        l.standing_wall = vec![1, 1, 0, 0, 0, 0, 1, 1];
        l.standing_wall_material = GOLD;
        l.board_resets = true;
        l.objective_lines = 1;
    });
    s.fire().unwrap();
    for _ in 0..850 {
        s.step();
    }
    assert!(s.report().won, "{:?}", s.report());
    assert_eq!(s.scrap_count(), 4);
    assert_eq!(s.report().lines, 1);
    assert!(s.report().full_chain);
}

#[test]
fn volatile_billing_honors_slag_bounty_and_incinerator_relief() {
    let mut s = bay(|l| {
        l.volatile_loss = 10;
        l.incinerator_relief = 0.5;
        l.slag_bounty = 20;
    });
    for (i, finish) in [VOLATILE, SLAG, 0].into_iter().enumerate() {
        let h = s.spawn(vector![1000. + i as f32 * 40., 300.], Vector::zeros(), 2);
        s.cargo[slot(h)].finish = finish;
    }
    s.blast_volatile(&[vector![1040., 300.]], &mut vec![]);
    assert_eq!(s.scrap_count(), 0);
    assert_eq!(s.report().funds, 170);
    assert_eq!(s.report().incinerated, 10);
    assert_eq!(s.report().volatile_loss, 10);
}

#[test]
fn autoloader_obeys_held_input_and_finite_launch_count() {
    let mut s = bay(|l| {
        l.auto_launch_ms = 100;
        l.cooldown_ms = 50;
        l.launch_budget = 2;
    });
    s.set_auto_held(true);
    s.step();
    assert_eq!(s.launches, 1);
    s.set_auto_held(false);
    for _ in 0..90 {
        s.step();
    }
    assert_eq!(s.launches, 1);
    s.set_auto_held(true);
    for _ in 0..90 {
        s.step();
    }
    assert_eq!(s.launches, 2);
    assert!(!s.ready());
}

#[test]
fn glancing_press_contact_emits_one_spark_per_cut_and_protects_rebar() {
    // Same O and rotation as the clean landing, aimed at x=1030. The
    // original shot first touches the passing tip on reference step 72.
    for finish in [0, REBAR] {
        let mut s = bay(|l| l.piece_sequence = Some(vec![1]));
        s.aim_at(1030., 675., 1.);
        s.rotate();
        s.finish = finish;
        s.fire().unwrap();
        let mut snaps = 0;
        for i in 1..=180 {
            for event in s.step() {
                if let Event::Snap(x, y) = event {
                    assert!((140..=180).contains(&i), "{i}");
                    assert!((x - s.scene().press_x).abs() < 2. * CELL && y > 300.);
                    snaps += 1;
                }
            }
        }
        assert_eq!(s.impulse.len() + snaps, 6);
        if finish == REBAR {
            assert_eq!(snaps, 0);
        } else {
            assert!(snaps > 0);
        }
        assert_eq!(s.scene().blocks.len(), 4);
    }
}

#[test]
fn fresh_volatile_impact_obeys_liner_and_speed() {
    for (cells, speed, expected) in [(0, 1200., false), (0, 1400., true), (4, 1400., false)] {
        let mut s = bay(|l| {
            l.cushion_cells = cells;
            l.cushion_mult = 1.4;
        });
        let h = s.spawn(vector![1240., 680.], vector![0., speed], 1);
        s.cargo[slot(h)].finish = VOLATILE;
        let mut detonated = false;
        for _ in 0..12 {
            detonated |= s.step().iter().any(|e| matches!(e, Event::Volatile(..)));
        }
        assert_eq!(detonated, expected);
    }
}

#[test]
fn tar_welds_survive_bond_breaker_and_never_reconnect_cargo_art() {
    let mut s = bay(|l| l.bond_breaker_charges = 1);
    let h = s.spawn(vector![1200., 700.], Vector::zeros(), 1);
    s.cargo[slot(h)].finish = TAR;
    s.spawn(vector![1240., 700.], vector![-60., 0.], 2);
    for _ in 0..10 {
        s.step();
    }
    assert_eq!(s.impulse.len(), 1);
    assert!(s.bond().is_none());
    assert_eq!(s.report().charges[0], 1);
    s.fire().unwrap();
    s.bond().unwrap();
    assert_eq!(s.impulse.len(), 1);
    for b in s.scene().blocks {
        if let Item::Cargo { linked, intact, .. } = b.item {
            assert_eq!(linked, 0);
            assert!(!intact);
        }
    }
}

#[test]
fn matching_sold_rows_count_once_per_crush_and_satisfy_a_lesson() {
    let mut s = bay(|l| {
        l.target_score = i32::MAX;
        l.lesson_goal = Some(LessonGoal::AtOnce { lines: 2 });
        l.scrap_per_line = 3;
        l.bomb_resupply_lines = 2;
    });
    s.bodies[s.press].set_translation(vector![947., 540.], true);
    s.tick = 1;
    s.serial = 1;
    for row in 0..2 {
        for col in 0..8 {
            let h = s.spawn(
                vector![1260. - col as f32 * CELL, 700. - row as f32 * CELL],
                Vector::zeros(),
                0,
            );
            s.cargo[slot(h)].shipment = 1;
        }
    }
    s.settle(&mut vec![]);
    assert_eq!(s.report().grades, [2, 0, 0, 0]);
    assert_eq!(s.chain, 1);
    assert_eq!(s.report().funds, 460);
    assert_eq!(s.report().scrap, 6);
    assert_eq!(s.report().charges[1], 1);
    assert!(s.objective_met());
}

#[test]
fn weather_survey_is_raw_while_live_gusts_receive_launcher_assist() {
    // Game(makeBaseLevel(8), {}, 140) with 25% wind assist, sampled
    // from the original after one and 120 reference frames.
    for (lock, average, first, last) in [
        (None, 0.06132093, 0.04569414, 0.05716459),
        (Some(-0.6), -0.078, -0.05879656, -0.04732611),
    ] {
        let mut s = bay(|l| {
            l.id = 9;
            l.wind_max = 0.13;
            l.wind_gust = 0.00195;
            l.wind_assist = 0.25;
            l.wind_lock = lock;
        });
        for i in 1..=240 {
            s.step();
            assert!((s.wind_average() - average).abs() < 0.000001);
            if i == 2 {
                assert!((s.scene().wind - first).abs() < 0.000001);
            }
        }
        assert!((s.scene().wind - last).abs() < 0.000001);
    }
}

#[test]
fn stranded_cargo_can_be_rescued_behind_the_press_until_the_blink_expires() {
    let mut s = bay(|l| l.penalty_per_lost_piece = 7);
    let stranded = s.spawn(vector![720., 700.], Vector::zeros(), 0);
    let saved = s.spawn(vector![660., 700.], Vector::zeros(), 0);
    s.step();
    assert_eq!(s.cargo[slot(stranded)].blink, Some(1));
    assert_eq!(s.cargo[slot(saved)].blink, Some(1));
    s.bodies[saved].set_translation(vector![1180., 700.], true);
    for _ in 0..168 {
        s.step();
    }
    assert_eq!(s.cargo[slot(saved)].blink, None);
    assert_eq!(s.lost, 0);
    assert!(s
        .step()
        .iter()
        .any(|e| matches!(e, Event::Sound(Cue::PieceLost))));
    assert!(!s.bodies.contains(stranded) && s.bodies.contains(saved));
    assert_eq!(s.report().lost, 1);
    assert_eq!(s.report().funds, 153);
}

#[test]
fn hitting_settled_ice_signals_only_the_first_thaw() {
    let mut s = bay(|_| {});
    let h = s.spawn(vector![1100., 700.], Vector::zeros(), 0);
    s.cargo[slot(h)].finish = CRYO;
    for expected in [1, 0] {
        let striker = s.spawn(vector![1100., 610.], vector![0., 620.], 0);
        let thaws = (0..24)
            .flat_map(|_| s.step())
            .filter(|e| matches!(e, Event::Thaw(..)))
            .count();
        assert_eq!(thaws, expected);
        assert!(s.cargo[slot(h)].struck);
        s.remove_and_wake(vec![striker]);
    }
}

#[test]
fn cold_cryo_shatters_on_the_press_without_counting_as_lost_or_a_sale() {
    let mut s = bay(|_| {});
    let h = s.spawn(vector![820., 700.], Vector::zeros(), 0);
    s.cargo[slot(h)].finish = CRYO;
    let events = s.step();
    assert!(!events.iter().any(|e| matches!(e, Event::Thaw(..))));
    assert!(events.iter().any(|e| matches!(e, Event::Snap(..))));
    assert!(!s.bodies.contains(h));
    assert_eq!(
        (s.report().lost, s.report().lines, s.report().funds),
        (0, 0, 160)
    );
}

#[test]
fn only_volatile_loads_detonate_on_a_hard_landing() {
    for finish in 0..=GOLD {
        let mut s = bay(|_| {});
        let h = s.spawn(vector![1240., 680.], vector![0., 1500.], 1);
        s.cargo[slot(h)].finish = finish;
        let blasts = (0..24)
            .flat_map(|_| s.step())
            .filter(|e| matches!(e, Event::Volatile(..) | Event::Blast(..)))
            .count();
        assert_eq!(blasts, usize::from(finish == VOLATILE), "finish {finish}");
    }
}

#[test]
fn shredder_loss_does_not_detonate_standard_cargo() {
    let mut s = bay(|_| {});
    let h = s.spawn(vector![450., 660.], Vector::zeros(), 1);
    let mut events = vec![];
    for _ in 0..120 {
        events.extend(s.step());
        if !s.bodies.contains(h) {
            break;
        }
    }
    assert_eq!(s.report().lost, 1);
    assert!(events.iter().any(|e| matches!(e, Event::Snap(..))));
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::Volatile(..) | Event::Blast(..))));
}

#[test]
fn pointer_centres_every_rotated_load_on_the_selected_point() {
    for size in [2, 4, 5] {
        for shape in 0..7 {
            let mut s = bay(|l| {
                l.piece_sequence = Some(vec![shape]);
                l.piece_size = size;
            });
            for turn in 0..4 {
                for loft in [0., 0.5, 1.] {
                    s.aim_cursor(1090., 550., loft);
                    let [x, y] = *s.scene().guide.last().unwrap();
                    assert!(
                        (x - 1090.).hypot(y - 550.) < 0.1,
                        "{size} {shape} {turn} at {x},{y}"
                    );
                }
                s.rotate();
                s.step();
            }
        }
    }
    let mut s = bay(|l| l.piece_queue = Some(vec![0]));
    s.rotate();
    s.aim_cursor(1278., 718., 1.);
    let [x, y] = *s.scene().guide.last().unwrap();
    assert!((x - 1260.).hypot(y - 640.) < 0.1, "{x},{y}");
}

#[test]
fn guide_tracks_actual_free_flight_on_both_physics_phases() {
    for phase in 0..2 {
        let mut s = bay(|l| {
            l.piece_sequence = Some(vec![5]);
            l.wind_max = 0.13;
            l.wind_gust = 0.00195;
            l.wind_assist = 0.25;
        });
        if phase == 1 {
            s.step();
        }
        s.aim_cursor(1090., 550., 1.);
        let guide = s.scene().guide;
        s.fire().unwrap();
        for (i, [x, y]) in guide.into_iter().take(19).enumerate() {
            if i > 0 {
                for _ in 0..2 * DOT_INTERVAL {
                    s.step();
                }
            }
            let blocks = s.scene().blocks;
            assert_eq!(blocks.len(), 4);
            let center = |f: fn(&crate::model::Block) -> f32| {
                let (min, max) = blocks
                    .iter()
                    .map(f)
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), a| {
                        (l.min(a), h.max(a))
                    });
                (min + max) * 0.5
            };
            let (u, v) = (center(|b| b.x), center(|b| b.y));
            assert!(
                (x - u).hypot(y - v) < 0.15,
                "phase {phase} dot {i} at {x},{y}, actual {u},{v}"
            );
        }
    }
}

#[test]
fn head_gale_aim_respects_the_low_speed_cutoff_at_the_apex() {
    let mut s = bay(|l| {
        l.piece_sequence = Some(vec![1]);
        l.wind_max = 0.30;
        l.wind_gust = 0.;
        l.wind_lock = Some(-1.);
        l.wind_assist = 0.;
    });
    s.aim_cursor(280., 300., 1.);
    let [x, y] = *s.scene().guide.last().unwrap();
    assert!((x - 280.).hypot(y - 300.) < 0.1, "{x},{y}");
    // Compare against the actual four bodies across the sub-frame when
    // the guide ends. A preview and solver sharing the same bug cannot pass.
    let end = s.aim_steps.unwrap();
    s.fire().unwrap();
    // Stranded cargo blinks as it crosses the left side of the press.
    // Read the rigid bodies directly even on an invisible frame.
    let center = |s: &Sim| {
        s.in_flight[0]
            .iter()
            .map(|&h| *s.bodies[h].translation())
            .sum::<Vector<f32>>()
            / 4.
    };
    let mut slow = false;
    for _ in 0..end.floor() as usize {
        s.step();
        assert!(!s.finished(), "top out at the apex");
        slow |= !wind_eligible(*s.bodies[s.in_flight[0][0]].linvel());
    }
    assert!(slow);
    let before = center(&s);
    s.step();
    let p = before + (center(&s) - before) * end.fract();
    assert!((p - vector![280., 300.]).norm() < 0.15, "{p:?}");
}

#[test]
fn close_lobs_stay_centred_across_headwind_cutoffs() {
    for wind in [0.08, 0.15, 0.2, 0.25, 0.3] {
        let mut s = bay(|l| {
            l.piece_sequence = Some(vec![1]);
            l.wind_max = wind;
            l.wind_gust = 0.;
            l.wind_lock = Some(-1.);
            l.wind_assist = 0.;
        });
        // These targets remain reachable even at the strongest headwind.
        for phase in 0..2 {
            for x in (280..=660).step_by(20) {
                for y in (100..=660).step_by(40) {
                    for loft in [0., 0.5, 1.] {
                        let (x, y) = (x as f32, y as f32);
                        s.aim_cursor(x, y, loft);
                        let [u, v] = *s.scene().guide.last().unwrap();
                        assert!(
                            (u - x).hypot(v - y) < 0.1,
                            "{x},{y} phase {phase} wind {wind} loft {loft} reached {u},{v}"
                        );
                    }
                }
            }
            s.step();
        }
    }
}

#[test]
fn desktop_dots_stay_still_across_half_steps_for_a_held_target() {
    let mut s = bay(|l| {
        l.wind_max = 0.;
        l.piece_sequence = Some(vec![5]);
    });
    for target in [Some([1090., 550.]), None] {
        if target.is_none() {
            s.trim(0.05, -0.1);
        }
        let mut first: Option<Vec<[f32; 2]>> = None;
        for _ in 0..8 {
            if let Some([x, y]) = target {
                s.aim_cursor(x, y, 1.);
            }
            let shown = s.desktop_scene(0.5, target, 1.);
            assert!(shown.ready);
            if let Some(points) = &first {
                let movement = points
                    .iter()
                    .zip(&shown.guide)
                    .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
                    .fold(0_f32, f32::max);
                assert!(
                    movement < 0.001,
                    "fixed aim shifted {movement} px between ticks"
                );
                assert_eq!(points.len(), shown.guide.len());
            }
            first = Some(shown.guide);
            s.step();
        }
    }
}

#[test]
fn demolition_pays_a_quarter_of_the_line_rate_per_cube_rounded_per_blast() {
    for (rate, cubes, scrap) in [(2, 2, 1), (2, 4, 2), (1, 3, 0), (1, 4, 1), (3, 3, 2)] {
        let mut s = bay(|l| {
            l.bomb_charges = 1;
            l.salvage_per_cube = 7;
            l.scrap_per_line = rate;
        });
        s.toggle_bomb().unwrap();
        s.fire().unwrap();
        let center = *s.bodies[s.bomb.unwrap()].translation();
        for i in 0..cubes {
            s.spawn(
                center + vector![(i as f32 - 1.5) * CELL, 0.],
                Vector::zeros(),
                0,
            );
        }
        s.elapsed += 600;
        s.detonate_bombs(&mut vec![]);
        assert_eq!(s.report().salvaged, cubes * 7);
        assert_eq!(s.report().scrap, scrap, "{cubes} cubes at line rate {rate}");
    }
}

#[test]
fn shipment_impact_sounds_once_on_landing_even_when_contact_persists() {
    for (site, x, y, expected) in [
        ("floor", 1150., 675., [1174., 708.]),
        ("wall", 1278., 510., [1264., 554.]),
        ("pile", 1150., 640., [1160., 627.]),
        ("press", 1030., 675., [893., 347.]),
    ] {
        let mut s = bay(|l| {
            l.piece_sequence = Some(vec![1]);
            if site == "pile" {
                l.standing_wall = vec![2; 6];
            }
        });
        s.rotate();
        if site == "press" {
            // Same glancing tip shot as the fracture test.
            s.aim_at(x, y, 1.);
        } else {
            s.aim_cursor(x, y, 1.);
        }
        s.fire().unwrap();
        let mut hits = 0;
        for _ in 0..300 {
            let events = s.step();
            for event in &events {
                if let Event::Impact(x, y) = *event {
                    hits += 1;
                    assert!(
                        (x - expected[0]).hypot(y - expected[1]) < CELL / 2.,
                        "{site}: {x},{y}"
                    );
                    assert_eq!(
                        events
                            .iter()
                            .any(|e| matches!(e, Event::Sound(Cue::PressHit))),
                        site == "press"
                    );
                }
            }
        }
        assert_eq!(hits, 1, "{site}");
    }
}

#[test]
fn shipment_impact_survives_a_missing_corner_but_retires_a_destroyed_load() {
    for removed in [1, 4] {
        let mut s = bay(|l| l.piece_sequence = Some(vec![1]));
        s.rotate();
        s.aim_cursor(1150., 675., 1.);
        s.fire().unwrap();
        s.remove_and_wake(s.in_flight[0][..removed].to_vec());
        let hits = (0..300)
            .flat_map(|_| s.step())
            .filter(|e| matches!(e, Event::Impact(..)))
            .count();
        assert_eq!(hits, usize::from(removed == 1));
        assert!(s.in_flight.is_empty());
    }
}

#[test]
fn song_can_lose_after_spending_below_quota() {
    let mut s = bay(|l| {
        l.song_ticks = 3;
        l.starting_funds = 300;
        l.target_score = 290;
    });
    s.step();
    assert!(s.bonus_play() && !s.finished() && s.ready());
    assert!(s.scene().objective_met && !s.scene().settling);
    s.fire().unwrap();
    s.step();
    assert!(!s.scene().objective_met && !s.finished());
    assert_eq!(s.report().funds, 280);
    let events = s.step();
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Sound(Cue::TimeUp))));
    assert!(s.finished() && !s.report().won && !s.scene().won);
    assert_eq!(s.report().funds, 280);
    assert!(s.step().is_empty());
}

#[test]
fn song_can_recover_on_the_last_beat_without_resetting_rewards_or_charges() {
    let mut s = bay(|l| {
        l.song_ticks = 6;
        l.starting_funds = 300;
        l.target_score = 290;
        l.bond_breaker_charges = 1;
    });
    s.lines = 2;
    s.live.as_mut().unwrap().stats.scrap = 4;
    s.step();
    s.fire().unwrap();
    s.bond().unwrap();
    for funds in [280, 300, 275, 280, 390] {
        s.funds = funds;
        if funds >= s.target() {
            s.lines += 1;
            s.live.as_mut().unwrap().stats.scrap += 2;
        }
        s.step();
        assert_eq!(s.scene().objective_met, funds >= s.target());
        assert_eq!(s.report().funds, funds);
        assert_eq!(s.scene().scrap, s.lines * 2);
        assert_eq!(s.report().scrap, s.lines * 2);
    }
    let report = s.report();
    assert!(s.finished() && report.won);
    assert_eq!(report.charges[0], 0);
    assert_eq!(report.scrap, 8);
    assert_eq!((report.lines, report.bonus_lines), (4, 2));
    assert_eq!(s.scene().hint, "BONUS   +200 PTS   +4 SCRAP");
}

#[test]
fn song_extra_row_earns_the_live_scrap_rate_once() {
    for rate in [1, 2] {
        let mut s = bay(|l| {
            l.name = "Close the Row".into();
            l.song_ticks = 850;
            l.starting_funds = l.target_score;
            l.scrap_per_line = rate;
            l.piece_sequence = Some(vec![0]);
            l.standing_wall = vec![1, 1, 0, 0, 0, 0, 1, 1];
            l.standing_wall_material = GOLD;
        });
        s.step();
        assert!(s.bonus_play());
        s.fire().unwrap();
        assert!(!s.scene().objective_met);
        for _ in 1..850 {
            s.step();
        }
        let report = s.report();
        assert!(report.won);
        assert_eq!((report.lines, report.bonus_lines), (1, 1));
        assert_eq!(report.scrap, rate);
        assert_eq!(s.scene().scrap, rate);
    }
}

#[test]
fn song_judges_the_full_chain_and_congestion_at_the_end() {
    for (lost, congested) in [(0, false), (1, false), (0, true)] {
        let mut s = bay(|l| {
            l.song_ticks = 2;
            l.starting_funds = l.target_score;
        });
        s.live.as_mut().unwrap().crushes = 1;
        s.chain = 1;
        s.step();
        assert!(!s.scene().full_chain);
        s.lost = lost;
        s.live.as_mut().unwrap().stats.congested = congested;
        s.step();
        let report = s.report();
        assert!(report.won);
        assert_eq!(report.congested, congested);
        assert_eq!(report.full_chain, !congested && lost == 0);
        assert_eq!(s.scene().full_chain, report.full_chain);
    }
}

#[test]
fn song_decides_on_final_tick_with_no_extra_settlement() {
    for win in [true, false] {
        let mut s = bay(|l| l.song_ticks = 2);
        s.step();
        assert!(!s.finished());
        if win {
            s.funds = s.target();
        }
        s.step();
        assert!(s.finished());
        assert_eq!(s.report().won, win);
        assert!(!s.scene().overtime);
    }
}

#[test]
fn live_multiplier_and_ladder_match_the_level_and_congestion_price() {
    let mut s = bay(|level| {
        level.pile_tiers[0].cubes = 0;
        level.pile_tiers[1].cubes = 1;
    });
    s.chain = 3;
    for (i, mult) in [1.75, 0.75, 0.5].into_iter().enumerate() {
        if i > 0 {
            s.spawn(vector![1200., 700. - 40. * i as f32], Vector::zeros(), 1);
        }
        let scene = s.scene();
        assert_eq!(scene.multiplier, mult);
        assert_eq!(scene.row_pay, (100. * mult).round() as i32);
        assert_eq!(scene.chain_rungs, 6);
    }
    let timed = bay(|level| level.lesson_goal = Some(LessonGoal::TimedStreak { to: 3 }));
    assert_eq!(timed.scene().chain_rungs, 3);
}

#[test]
fn song_countdown_warns_only_while_short_after_first_crossing() {
    let mut s = bay(|l| {
        l.song_ticks = 181;
        l.starting_funds = l.target_score;
    });
    let warning = |events: Vec<Event>| {
        events
            .iter()
            .any(|e| matches!(e, Event::Sound(Cue::TimeLow)))
    };
    assert!(!warning(s.step()));
    s.fire().unwrap();
    for _ in 0..59 {
        s.step();
    }
    assert!(warning(s.step()));
    s.funds = s.target();
    for _ in 0..59 {
        s.step();
    }
    assert!(!warning(s.step()));
}

#[test]
fn sling_preview_meets_the_first_support_instead_of_the_floor() {
    let block = |x, y, slow| Block {
        x,
        y,
        slow,
        angle: 0.,
        color: 0,
        struck: false,
        item: Item::Scrap(0),
    };
    let mut scene = Scene {
        guide: vec![[1080., 400.], [1080., 530.], [1080., 660.], [1080., 680.]],
        // Offset origin, as for the asymmetric cargo pieces.
        loaded_cells: vec![[0., 0.], [0., 1.], [1., 0.]],
        blocks: vec![
            block(1060., 700., true),
            block(1060., 620., true),
            block(1060., 500., false),
        ],
        ..Default::default()
    };
    scene.clip_to_stack();
    assert!((scene.guide.last().unwrap()[1] - 560.).abs() < 0.1);
    assert_eq!(scene.guide.len(), 3);
    // The empty corner can hang over a block.
    scene.guide = vec![[1080., 400.], [1080., 680.]];
    scene.blocks = vec![block(1100., 620., true)];
    scene.clip_to_stack();
    assert!((scene.guide.last().unwrap()[1] - 600.).abs() < 0.2);
}

#[test]
fn congestion_fire_waits_for_landing_while_the_price_tracks_live_cargo() {
    for (size, loaded) in [(2, false), (4, false), (5, false), (4, true)] {
        let mut sim = bay(|l| {
            l.piece_sequence = Some(vec![1]);
            l.piece_size = size;
            l.pile_tiers[0].cubes = 0;
            l.pile_tiers[1].cubes = if loaded { 1 } else { 12 };
        });
        if loaded {
            sim.spawn(vector![1260., 700.], Vector::zeros(), 1);
        }
        let before = if loaded { 0.5 } else { 0. };
        sim.aim_cursor(1150., 675., 1.);
        sim.fire().unwrap();
        assert!(sim.scene().overloaded);
        assert_eq!(sim.scene().pile_heat, before);
        let mut landed = false;
        for _ in 0..300 {
            if sim.step().iter().any(|e| matches!(e, Event::Impact(..))) {
                landed = true;
                break;
            }
            assert_eq!(sim.scene().pile_heat, before);
        }
        assert!(landed);
        assert_eq!(sim.scene().pile_heat, if loaded { 1. } else { 0.5 });
    }
}
