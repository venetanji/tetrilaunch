use super::{
    catalogue::{Topic, CHAPTERS, DRILLS, LESSONS, TOPICS},
    leave,
};
use crate::{
    campaign::{Bay, Career, Choice, LandingCell, LessonGoal, Menu},
    progression::{apply_upgrades, base_level, level_for_run, Run},
};

fn open(c: &Career, i: usize) -> bool {
    let p = &c.profile;
    i <= LESSONS.len()
        && i <= usize::from(p.licence)
        && (i < 4 || p.licence >= 10 || (!p.claimed_contracts.is_empty() && p.rig_started()))
}

pub(super) fn school(c: &mut Career) {
    leave(c);
    let p = &c.profile;
    let n = usize::from(p.licence);
    let mut menu=Menu::new("Flight School").back("home")
        .subtitle(format!("{n} / 10 flights    {} salvage",p.salvage))
        .info("Clear four lessons, stamp a contract and buy an upgrade. Fly five more lessons with your own rig, then pass the Final Exam.");
    let mut next = 0;
    for i in 0..=LESSONS.len() {
        if i == 4 && n < 10 {
            let done = !p.claimed_contracts.is_empty();
            menu.items.push(
                Choice::new("School contract", "mission:contracts")
                    .disabled(n < 4)
                    .selected(done)
                    .detail("Earn salvage for your first upgrade."),
            );
            menu.items.push(
                Choice::new("Workshop", "run:workshop")
                    .disabled(!done || n < 4)
                    .selected(p.rig_started())
                    .detail("Buy an upgrade to unlock the next flight."),
            );
            if n == 4 {
                next = 4 + usize::from(done) + usize::from(done && p.rig_started());
            }
        }
        if n == i && open(c, i) {
            next = menu.items.len()
        }
        let (name, desc) = LESSONS.get(i).map_or(
            (
                "Final Exam",
                "Clear a real Tier 1 bay with your mounted rig before the shift ends.",
            ),
            |s| (s.name, s.notes),
        );
        menu.items.push(
            Choice::new(format!("{}. {name}", i + 1), format!("mission:flight:{i}"))
                .disabled(!open(c, i))
                .selected(i < n)
                .detail(desc),
        );
    }
    c.show(menu);
    c.focus = next;
}

// The first seven lessons deal one I or O forever. A zero run in a wall
// gives one hint in wall-outward coordinates, matching landingTargetFor.
fn target(wall: &[u8], shape: u8) -> Vec<LandingCell> {
    let mut cells = vec![];
    let mut start = 0;
    while start < wall.len() {
        if wall[start] > 0 {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < wall.len() && wall[end] == 0 {
            end += 1
        }
        let width = end - start;
        if matches!((shape, width), (0, 1 | 4) | (1, 2)) {
            for row in (0..4 / width).rev() {
                for col in (start..end).rev() {
                    cells.push(LandingCell {
                        col: col as i32,
                        row: row as i32,
                    });
                }
            }
        }
        start = end;
    }
    cells
}

fn lesson(i: usize, rig: [u8; 10]) -> Bay {
    let seed = 0x5c400 + i as u32;
    let Some(f) = LESSONS.get(i) else {
        let level = level_for_run(&Run::new(0, 1, rig, 0));
        return Bay {
            rig,
            seed,
            track: 0,
            title: "Final Exam".into(),
            objective: format!("Reach ${} before the clock runs out.", level.target_score),
            level,
            mode: "exam".into(),
        };
    };
    let mut level = base_level(1, 1);
    level.name = f.name.into();
    level.time_limit_sec = 0;
    level.objective_lines = [1, 0, 4, 2, 0, 0, 0, 2, 2][i];
    level.grade_callout = i >= 4;
    level.penalty_per_lost_piece = i32::from(i >= 7);
    level.lesson_goal = match i {
        1 => Some(LessonGoal::AtOnce { lines: 2 }),
        4 => Some(LessonGoal::Grade {
            grade: "good".into(),
            count: 2,
        }),
        6 => Some(LessonGoal::Combo { to: 3 }),
        _ => None,
    };
    if i < 4 {
        level.launch_cost = 0;
        level.starting_funds = 0;
        level.target_score = i32::MAX;
    } else {
        // Targets are priced from stock. Reactor increases the float, not the goal.
        level.starting_funds = [18, 12, 12, 16, 20][i - 4] * level.launch_cost;
        level.target_score = level.starting_funds + [1, 3, 2, 1, 1][i - 4] * level.score_per_line;
        apply_upgrades(&mut level, rig);
    }
    let wall = [
        "11000011", "22200222", "22202222", "00222200", "11000011", "11100111", "22220022", "",
        "77101777",
    ][i];
    level.standing_wall = wall.bytes().map(|b| b - b'0').collect();
    if i < 7 {
        let shape = [0, 1, 0, 1, 0, 1, 1][i];
        level.piece_sequence = Some(vec![shape]);
        level.standing_wall_material = 7;
        level.board_resets = true;
        level.board_reset_attempts = if i == 3 { 2 } else { 1 };
        level.board_reset_strokes = if i == 3 { 8 } else { 1 };
        level.landing_target = Some(target(&level.standing_wall, shape));
    }
    Bay {
        rig: if i < 4 { [0; 10] } else { rig },
        level,
        seed,
        track: 0,
        title: f.name.into(),
        objective: f.brief.into(),
        mode: "lesson".into(),
    }
}

fn drill(id: &str) -> Option<Bay> {
    let &(_, name, brief, goal, launches) = DRILLS.iter().find(|d| d.0 == id)?;
    let mut l = base_level(1, 1);
    l.name = name.into();
    l.time_limit_sec = if matches!(id, "clock" | "sys-magazine") {
        60
    } else {
        0
    };
    if !matches!(id, "funds" | "sys-reactor" | "sys-incinerator") {
        l.launch_cost = 0;
        l.starting_funds = 0;
        l.target_score = i32::MAX;
        l.penalty_per_lost_piece = 0;
        l.objective_lines = goal;
        l.launch_budget = launches;
    }
    let wall = match id {
        "row" | "compactor" | "mat-cryo" | "mat-volatile" | "bondbreaker" | "sys-thaw" => 3,
        "topout" | "sys-hydraulics" => 5,
        "congestion" => 7,
        "demolition-charge" => 2,
        _ => 0,
    };
    if wall != 0 {
        l.standing_wall = vec![wall, wall, 1, 0, 1, wall, wall, wall]
    }
    match id {
        "rotate" => l.piece_sequence = Some(vec![3, 4, 6, 5, 2, 3, 4, 5, 6, 2]),
        "bonds" => l.joint_break_stretch *= 0.33,
        "sizes" => l.piece_size = 5,
        "mat-cryo" | "sys-thaw" => l.material_mix[3] = 0.5,
        "mat-rebar" | "bondbreaker" => l.material_mix[1] = 1.,
        "mat-slag" | "sys-demolition" => l.material_mix[4] = 0.34,
        "mat-volatile" => l.material_mix[2] = 0.5,
        "mat-tar" => l.material_mix[5] = 0.5,
        "mat-magnetic" => l.material_mix[6] = 1.,
        "axis-wind" => l.wind_max = 0.15,
        "axis-sweeper" => {
            l.compactor_speed *= 1.5;
            l.compactor_open_cells = 10
        }
        "demolition-charge" => l.standing_wall_material = 4,
        "sys-launcher" => l.wind_max = 0.22,
        "sys-bonds" => l.piece_sequence = Some(vec![3, 4, 3, 4]),
        "sys-cushion" => l.material_mix[2] = 1.,
        _ => {}
    }
    l.wind_gust = l.wind_max * 0.015;
    let mut rig = [0; 10];
    match id {
        "mat-tar" | "mat-rebar" => rig[5] = 1,
        "bondbreaker" => rig[5] = 2,
        "mat-slag" | "topout" => rig[6] = 2,
        "demolition-charge" => rig[6] = 3,
        _ => {
            if let Some(i) = [
                "sys-bay",
                "sys-launcher",
                "sys-hydraulics",
                "sys-magazine",
                "sys-reactor",
                "sys-bonds",
                "sys-demolition",
                "sys-thaw",
                "sys-cushion",
                "sys-incinerator",
            ]
            .iter()
            .position(|&s| s == id)
            {
                rig[i] = 3
            }
        }
    }
    apply_upgrades(&mut l, rig);
    if id == "mat-slag" {
        l.bomb_charges = 5
    }
    let seed = id.bytes().fold(0x811c9dc5u32, |s, b| {
        (s ^ u32::from(b)).wrapping_mul(0x01000193)
    });
    Some(Bay {
        rig,
        level: l,
        seed,
        title: name.into(),
        objective: brief.into(),
        track: 0,
        mode: "drill".into(),
    })
}

fn guide(c: &mut Career, paused: bool) {
    c.missions.guide_paused = paused;
    let mut m = Menu::new("Field guide")
        .back(if paused { "pause" } else { "front" })
        .info(if paused {
            "Return to the yard to launch a practice drill."
        } else {
            "Read any entry. Drills open as you reach the corresponding tier."
        });
    if !paused {
        m.items.push(
            Choice::new("Flight School", "mission:school")
                .detail("Practice launching, rotating and clearing rows."),
        );
    }
    for (i, &(name, detail)) in CHAPTERS.iter().enumerate() {
        m.items
            .push(Choice::new(name, format!("mission:chapter:{i}")).detail(detail));
    }
    c.show(m);
}

fn guide_text(c: &Career, topic: &Topic) -> (&'static str, &'static str) {
    match (c.song_run, topic.id) {
        (true, "funds") => (
            "In Bay 1, each launch costs ${cost}. Finish with at least ${quota}.",
            "Each launch spends funds and each row earns them back. The quota scales with song length. If you spend below the target, recover before the last beat. Up to $150 of your final surplus carries into the next bay.",
        ),
        (true, "clock") => (
            "One song per bay. The Bay 1 clock starts at {clock}s. Contracts stay untimed.",
            "Your balance on the last beat decides the win. Keep shooting for 100 points and 2 refit scrap per extra row, or protect your lead. The Skydeck pays 1 scrap per row. Leave time for the press to pay out. There is no overtime.",
        ),
        (true, "axis-time") => (
            "Shift Cut raises the quota in every remaining bay. The song length stays the same.",
            "Each cut raises the rate you need to earn. Check the next target in the draft before you choose. Loader Magazine gives you more launches per song.",
        ),
        (true, "deeprun") => (
            "Ten bays, ten songs. Finish each song at or above quota.",
            "Each song sets the clock for its bay. Keep your balance above the target or risk another shot for points and scrap. Choose hazards between bays and spend scrap on mounted systems after bays 3, 6 and 9.",
        ),
        _ => (topic.summary, topic.body),
    }
}

fn prices(c: &Career, text: &str) -> String {
    let l = if c.song_run {
        let tier = c.run.map_or(c.tier, |r| r.mark);
        let mut run = Run::new(0, tier, c.profile.mounted(), 0);
        run.song_run = true;
        level_for_run(&run)
    } else {
        base_level(c.profile.tier(), 1)
    };
    let tier = l.mark;
    let step = usize::from(tier - 1) / 2;
    text.replace("{funds}", &l.starting_funds.to_string())
        .replace("{cost}", &l.launch_cost.to_string())
        .replace("{quota}", &l.target_score.to_string())
        .replace("{fine}", &l.penalty_per_lost_piece.to_string())
        .replace("{clock}", &l.time_limit_sec.to_string())
        .replace("{bill}", &l.volatile_loss.to_string())
        .replace("{levy}", &[1, 1, 2, 3, 5][step].to_string())
        .replace("{cut}", &[1, 2, 3, 5, 8][step].to_string())
}

fn chapter(c: &mut Career, i: usize) {
    let Some(&(name, detail)) = CHAPTERS.get(i) else {
        return;
    };
    let mut m = Menu::new(name)
        .info(detail)
        .back(if c.missions.guide_paused {
            "mission:pause-guide"
        } else {
            "mission:guide"
        });
    for (j, t) in TOPICS.iter().enumerate().filter(|(_, t)| t.chapter == i) {
        let (summary, _) = guide_text(c, t);
        m.items
            .push(Choice::new(t.name, format!("mission:topic:{j}")).detail(prices(c, summary)));
    }
    c.show(m);
}

fn topic(c: &mut Career, i: usize) {
    let Some(t) = TOPICS.get(i) else { return };
    let (summary, body) = guide_text(c, t);
    let back = format!("mission:chapter:{}", t.chapter);
    let mut m = Menu::new(t.name)
        .subtitle(format!("{}    Tier {}", CHAPTERS[t.chapter].0, t.tier))
        .info(prices(c, summary))
        .back(&back);
    let body = prices(c, body);
    if !c.missions.guide_paused {
        if let Some(d) = DRILLS.iter().find(|d| d.0 == t.id) {
            let locked = t.tier > c.profile.tier();
            let label = if locked {
                format!("Drill opens at Tier {}", t.tier)
            } else {
                format!("Drill   {}", d.1)
            };
            m.items.push(
                Choice::new(label, format!("mission:practice-drill:{}", t.id))
                    .detail(&body)
                    .disabled(locked),
            );
        } else if t.id == "tutorial" {
            m.items
                .push(Choice::new("Flight School", "mission:school").detail(&body))
        } else if t.id == "controls" {
            m.items
                .push(Choice::new("Settings and controls", "controls").detail(&body))
        }
    }
    c.show(m.item(Choice::new("Back to chapter", back).detail(body)));
}

pub(super) fn action(c: &mut Career, key: &str, arg: &str) -> bool {
    let n = arg.parse::<usize>().unwrap_or(usize::MAX);
    match key {
        "school" => school(c),
        "flight" if open(c, n) => {
            c.missions.flight = n;
            c.run = None;
            c.start(lesson(n, c.profile.mounted()));
        }
        "guide" | "pause-guide" => guide(c, c.paused || key == "pause-guide"),
        "chapter" => chapter(c, n),
        "topic" => topic(c, n),
        "drill" | "practice-drill" if !c.paused => {
            let from_shop = key == "drill";
            let id = if from_shop {
                format!("sys-{arg}")
            } else {
                arg.into()
            };
            let Some(i) = TOPICS
                .iter()
                .position(|t| t.id == id && t.tier <= c.profile.tier())
            else {
                return false;
            };
            let Some(b) = drill(&id) else { return false };
            c.missions.drill_topic = i;
            c.missions.drill_shop = from_shop;
            c.run = None;
            c.start(b);
        }
        _ => return false,
    }
    true
}
