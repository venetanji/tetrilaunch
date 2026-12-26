// Only permanent puzzles count toward the collection. Sandbox tickets stay separate.
mod catalogue;
mod contracts;
mod patterns;
mod setup;
#[cfg(test)]
mod tests;
mod training;

use crate::campaign::{Career, Choice, Menu, Report};
use contracts::Ticket;
pub use setup::apply_sandbox;

#[derive(Default)]
pub struct Missions {
    board: Vec<Ticket>,
    ticket: Option<Ticket>,
    flight: usize,
    guide_paused: bool,
    drill_topic: usize,
    drill_shop: bool,
    setup: setup::Setup,
}

fn day(c: &Career) -> u32 {
    c.day.replace('-', "").parse().unwrap_or_default()
}

pub(crate) fn leave(c: &mut Career) {
    c.bay = None;
    c.run = None;
    c.report = None;
    c.paused = false;
    c.start_pending = false;
}

pub(crate) fn puzzle_count(p: &crate::progression::Profile, tier: u8) -> usize {
    let start = 3 * (tier - 1);
    (1..=3)
        .filter(|i| {
            p.claimed_contracts
                .contains(&format!("puzzle-{:02}", start + i))
        })
        .count()
}

fn board(c: &mut Career, tier: u8) {
    if c.profile.licence < 10 || !(1..=c.open_tier()).contains(&tier) {
        return c.home();
    }
    leave(c);
    let claims = &c.profile.claimed_contracts;
    c.missions.board = contracts::board(0, tier, claims);
    let total: usize = (1..=10).map(|n| puzzle_count(&c.profile, n)).sum();
    let mut m = Menu::new(format!(
        "Puzzles   /   {}",
        crate::progression::level_name(tier)
    ))
    .back("home")
    .subtitle(format!("Set {tier} of 10     {total} / 30 solved"))
    .info("Clear a tier to open three more puzzles. Retries keep the same pieces.");
    m.layout =
        crate::campaign::Layout::Puzzles(c.missions.board.iter().map(|t| t.bay.clone()).collect());
    let mut first = None;
    for (i, t) in c.missions.board.iter().enumerate() {
        let done = claims.contains(&t.id);
        if !done && first.is_none() {
            first = Some(i)
        }
        let n = (usize::from(tier) - 1) * 3 + i + 1;
        m.panel(
            Choice::new(
                format!("{n:02}   {}", t.bay.title),
                format!("mission:ticket:{i}"),
            )
            .selected(done)
            .detail(t.detail.clone()),
            [640., 268. + i as f32 * 119., 1010., 110.],
        );
    }
    if c.open_tier() > 1 {
        for (label, t, x) in [("< PREV", tier - 1, 771.), ("NEXT >", tier + 1, 1030.)] {
            if !(1..=c.open_tier()).contains(&t) {
                continue;
            }
            m.panel(
                Choice::new(label, format!("mission:set:{t}"))
                    .detail(crate::progression::level_name(t)),
                [x, 618., 231., 75.],
            );
        }
    }
    m.panel(Choice::new("BACK", "home"), [224., 618., 176., 75.]);
    c.show(m);
    c.focus = first.unwrap_or(0);
}

pub(crate) fn brief(c: &Career) -> &str {
    c.missions.ticket.as_ref().map_or("", |t| t.detail.as_str())
}

fn launch_ticket(c: &mut Career, t: Ticket) {
    if t.tier > c.ceiling() {
        return c.offer_game("home");
    }
    if t.bay.mode == "contract" && (t.tier > c.open_tier() || c.profile.licence < 10) {
        return c.home();
    }
    let bay = if t.bay.mode == "contract" {
        t.bay.clone()
    } else {
        t.attempt(c.seed())
    };
    c.missions.ticket = Some(t);
    c.run = None;
    c.start(bay);
}

fn exit_action(c: &Career) -> String {
    match c.bay.as_ref().map(|b| b.mode.as_str()) {
        Some("drill") if c.missions.drill_shop => "run:workshop".into(),
        Some("drill") => format!("mission:topic:{}", c.missions.drill_topic),
        Some("lesson" | "exam" | "school-contract") => "mission:school".into(),
        Some("sandbox-contract") => "mission:sandbox".into(),
        Some("contract") => c
            .missions
            .ticket
            .as_ref()
            .map(|t| format!("mission:set:{}", t.tier))
            .unwrap_or_else(|| "home".into()),
        _ => "home".into(),
    }
}

fn retry(c: &mut Career) {
    if let Some(b) = c.bay.clone() {
        if b.mode.ends_with("contract") {
            if let Some(t) = c.missions.ticket.clone() {
                launch_ticket(c, t)
            }
        } else if b.mode != "run" {
            c.start(b)
        }
    }
}

pub fn finish(c: &mut Career, r: Report) {
    let Some(b) = c.bay.as_ref() else { return };
    let back = exit_action(c);
    let school = matches!(b.mode.as_str(), "lesson" | "exam");
    let puzzle = b.mode == "contract";
    let mut info = b.objective.clone();
    let mut next = None;
    if r.won {
        match b.mode.as_str() {
            "contract" => {
                if let Some(t) = &c.missions.ticket {
                    let tier = t.tier;
                    c.profile.record_puzzle(&t.id);
                    c.award("FIRST_CONTRACT");
                    let count = puzzle_count(&c.profile, tier);
                    let total: usize = (1..=10).map(|n| puzzle_count(&c.profile, n)).sum();
                    info = format!("Set {tier}    {count} / 3 solved     Collection {total} / 30");
                    if let Some((i, t)) = c
                        .missions
                        .board
                        .iter()
                        .enumerate()
                        .find(|(_, t)| !c.profile.claimed_contracts.contains(&t.id))
                    {
                        next = Some(
                            Choice::new("Next puzzle", format!("mission:ticket:{i}"))
                                .detail(format!("{}   {}", t.bay.title, t.detail)),
                        );
                    } else if total == 30 {
                        info = "All 30 puzzles solved!".into();
                    } else if let Some(n) = (1..c.open_tier())
                        .map(|i| (tier - 1 + i) % c.open_tier() + 1)
                        .find(|&n| puzzle_count(&c.profile, n) < 3)
                    {
                        next = Some(Choice::new(
                            format!("Next set   {}", crate::progression::level_name(n)),
                            format!("mission:set:{n}"),
                        ));
                    }
                    c.save();
                }
            }
            "lesson" | "exam" => {
                let i = c.missions.flight;
                if c.profile.licence <= i as u8 {
                    c.profile.licence = (i + 1) as u8;
                    if i == 3 && c.profile.school_grant() > 0 {
                        info="15 salvage banked. Fit Reactor II in the Workshop to fly the next lesson.".into();
                    }
                    if i == 9 {
                        c.tier = 1;
                    }
                    c.save();
                }
                next = Some(match i {
                    9 => Choice::new("Enter the yard", "home"),
                    3 if c.profile.licence < 10 && !c.profile.rig_started() => {
                        Choice::new("Visit Workshop", "run:workshop")
                    }
                    _ => Choice::new("Next flight", format!("mission:flight:{}", i + 1)),
                });
            }
            _ => {}
        }
    }
    let mut m = Menu::new(if r.won { "Job cleared" } else { "Job failed" })
        .subtitle(format!(
            "{} rows    {} shots    {} lost    ${}",
            r.lines, r.shots, r.lost, r.funds
        ))
        .info(info)
        .back(&back);
    if puzzle {
        m.title = if r.won {
            "Puzzle solved"
        } else {
            "Out of pieces"
        }
        .into();
        if !r.won {
            m.info = c.missions.ticket.as_ref().map_or("", |t| t.hint).into();
        }
        m.subtitle = format!(
            "{}   /   {}   /   {} shot{}",
            c.bay.as_ref().unwrap().title,
            c.bay.as_ref().unwrap().objective,
            r.shots,
            if r.shots == 1 { "" } else { "s" }
        );
        if r.won {
            m.medal = Some(if m.info.starts_with("All 30") {
                "ALL 30 SOLVED"
            } else {
                "PUZZLE SOLVED"
            });
        }
    }
    if school && r.won {
        let flight = c.missions.flight as u8 + 1;
        m.flight = Some(flight);
        m.subtitle = format!(
            "{} row{}    {} shot{}    {} lost    ${}",
            r.lines,
            if r.lines == 1 { "" } else { "s" },
            r.shots,
            if r.shots == 1 { "" } else { "s" },
            r.lost,
            r.funds
        );
        m.title = if flight == 10 {
            m.info =
                "Pilot licence earned. Your rig is cleared for the first tier of the yard.".into();
            "Flight School complete".into()
        } else {
            format!("Flight {flight} passed")
        };
    }
    if let Some(item) = next {
        m.items.push(item)
    }
    let again = Choice::new(if r.won { "Replay" } else { "Retry" }, "mission:retry");
    let leave = Choice::new(
        match back.as_str() {
            "run:workshop" => "Workshop",
            "mission:school" => "Flight School",
            "mission:sandbox" => "Tier S setup",
            id if id.starts_with("mission:set:") => "Puzzle set",
            _ => "Field guide",
        },
        back,
    );
    c.show(if r.won {
        m.item(leave).item(again)
    } else {
        m.item(again).item(leave)
    });
}

pub fn action(c: &mut Career, action: &str) -> bool {
    let Some(id) = action.strip_prefix("mission:") else {
        return false;
    };
    let (key, arg) = id.split_once(':').unwrap_or((id, ""));
    match key {
        "contracts" => board(c, c.tier),
        "set" => board(c, arg.parse().unwrap_or(0)),
        "ticket" => {
            if let Some(t) = arg
                .parse::<usize>()
                .ok()
                .and_then(|i| c.missions.board.get(i))
                .cloned()
            {
                launch_ticket(c, t)
            }
        }
        "retry" => retry(c),
        "quit" => {
            let back = exit_action(c);
            leave(c);
            c.action(&back)
        }
        _ => return training::action(c, key, arg) || setup::action(c, key, arg),
    }
    true
}
