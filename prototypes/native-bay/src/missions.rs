// Standalone bays and their return routes. The active ticket survives a retry
// (including midnight) and only the real contract board issues stamps.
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

fn board(c: &mut Career, sky: bool) {
    leave(c);
    if sky && !c.profile.skydeck_open() {
        return c.home();
    }
    let school = c.profile.licence < 10;
    if c.profile.licence < 4 {
        return training::school(c);
    }
    let tier = if sky {
        11
    } else {
        c.tier.clamp(1, c.profile.tier())
    };
    let back = if sky {
        "mission:skydeck"
    } else if school {
        "mission:school"
    } else {
        "home"
    };
    let claims = &c.profile.claimed_contracts;
    c.missions.board = if school {
        vec![contracts::school_card()]
    } else {
        contracts::board(day(c), tier, claims)
    };
    let mut m = Menu::new(if school {
        "School contract"
    } else if sky {
        "Skydeck contracts"
    } else {
        "Daily contracts"
    })
    .back(back)
    .subtitle(format!(
        "Tier {tier}    {}    {} salvage",
        c.day, c.profile.salvage
    ))
    .info(if school {
        "Clear this job to buy your first Workshop upgrade."
    } else if sky {
        "Build with five-cell cargo. These jobs are outside the tier ladder."
    } else {
        "Stamp all three tickets to reveal another page. Each job has a limited supply of cargo."
    });
    for (i, t) in c.missions.board.iter().enumerate() {
        let kind = if t.bay.level.lesson_goal.is_some() {
            "Timing"
        } else if i == 2 {
            "Pattern"
        } else {
            "Lines"
        };
        let done = claims.contains(&t.id);
        m.items.push(
            Choice::new(
                format!("{kind}   {}", t.bay.title),
                format!("mission:ticket:{i}"),
            )
            .selected(done)
            .detail(format!(
                "{}{}",
                if done { "Stamped. " } else { "" },
                t.detail
            )),
        );
    }
    if school && !claims.is_empty() {
        m.items.push(Choice::new("Visit Workshop", "run:workshop"))
    }
    c.show(m);
}

fn launch_ticket(c: &mut Career, t: Ticket) {
    let bay = t.attempt(c.seed());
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
        Some("contract") if c.missions.ticket.as_ref().is_some_and(|t| t.tier == 11) => {
            "mission:sky-contracts".into()
        }
        Some("contract") => "mission:contracts".into(),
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
    let mut info = b.objective.clone();
    let mut next = None;
    if r.won {
        match b.mode.as_str() {
            "contract" | "school-contract" => {
                if let Some(t) = &c.missions.ticket {
                    let paid = c.profile.record_contract(&t.id, t.tier);
                    info = format!(
                        "Contract stamped    +{paid} salvage    {} banked",
                        c.profile.salvage
                    );
                    if b.mode == "contract" {
                        let tier = t.tier;
                        c.award("FIRST_CONTRACT");
                        let claims = &c.profile.claimed_contracts;
                        c.missions.board = contracts::board(day(c), tier, claims);
                        if c.profile.ready() && tier != 11 {
                            next = Some(Choice::new("Claim tier", "run:tiers"));
                        } else if let Some((i, t)) = c
                            .missions
                            .board
                            .iter()
                            .enumerate()
                            .find(|(_, t)| !claims.contains(&t.id))
                        {
                            next = Some(
                                Choice::new("Next contract", format!("mission:ticket:{i}"))
                                    .detail(format!("{}   {}", t.bay.title, t.detail)),
                            );
                        }
                    } else if !c.profile.rig_started() {
                        next = Some(Choice::new("Visit Workshop", "run:workshop"));
                    }
                    c.save();
                }
            }
            "lesson" | "exam" => {
                let i = c.missions.flight;
                if c.profile.licence <= i as u8 {
                    c.profile.licence = (i + 1) as u8;
                    if i == 9 {
                        c.tier = 1;
                    }
                    c.save();
                }
                next = Some(match i {
                    9 => Choice::new("Enter the yard", "home"),
                    3 if c.profile.licence < 10 && c.profile.claimed_contracts.is_empty() => {
                        Choice::new("School contract", "mission:contracts")
                    }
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
            "mission:contracts" | "mission:sky-contracts" => "Contract board",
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
        "contracts" => board(c, false),
        "sky-contracts" => board(c, true),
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

// Reuse the ticket itself for launching. Rendering or travelling through
// floors must never deal a new Pattern attempt or advance the career seed.
pub(crate) fn hub_cards(c: &mut Career, m: &mut Menu, floor: u8) {
    let school = floor == 0;
    let tier = floor.max(1);
    let claims = &c.profile.claimed_contracts;
    c.missions.board = if school {
        vec![contracts::school_card()]
    } else {
        contracts::board(day(c), tier, claims)
    };
    for (i, t) in c.missions.board.iter().enumerate() {
        let stamped = claims.contains(&t.id);
        let mut preview = c.profile.clone();
        let reward = preview.record_contract(&t.id, t.tier);
        let mut card = Choice::new(&t.bay.title, format!("mission:ticket:{i}"))
            .selected(stamped)
            .disabled(school && c.profile.licence < 4)
            .detail(t.bay.objective.clone());
        card.bounds = Some([513. + 200. * i as f32, 402., 185., 225.]);
        card.reward = reward;
        if let Some(pattern) = &t.pattern {
            card.detail = format!("{} rows / {} pcs", pattern.goal, pattern.queue.len());
            card.preview = pattern.queue.iter().take(3).copied().collect();
        } else if let Some(seq) = &t.bay.level.piece_sequence {
            card.preview = seq.iter().take(3).copied().collect();
        }
        m.items.push(card);
    }
}
