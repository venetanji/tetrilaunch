#[cfg(any(test, feature = "steam"))]
pub(crate) use profile::IDS;
// Native career state machine. As in run.ts, a run snapshots the state at
// launch. A spent charge or a bad landing never writes through that snapshot.
mod checkpoint;
pub(crate) use checkpoint::Checkpoint;
mod level;
mod profile;
mod shop;
use crate::campaign::{Bay, Career, Choice, Level, Menu, Report};
pub use level::{
    apply_upgrades, base_level, hazard_axes, level_for_run, FINALS, HAZARDS, HAZARD_TIERS,
};
use level::{hazard_offers, FINAL_DETAIL, HAZARD_DETAIL};
pub use profile::{Profile, SYSTEMS};
use profile::{BONDS, REACTOR, THAW};
pub use shop::{workshop_focus, Workshop};

pub(crate) fn level_name(tier: u8) -> &'static str {
    level::NAMES[usize::from(tier - 1)]
}
const REFIT_COST: [i32; 3] = [20, 35, 55];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Run {
    pub seed: u32,
    pub mark: u8,
    pub bay: u8,
    pub tiers: [u8; 10],
    pub hazards: [u8; 11],
    pub inspection: Option<usize>,
    pub skydeck: Option<[usize; 3]>,
    pub sandbox: bool,
    pub song_run: bool,
    pub material: Option<u8>,
    pub scrap: i32,
    pub scrap_earned: i32,
    pub carry: i32,
    pub bonds: u8,
    pub thaw: u8,
    pub lines: u32,
    pub restarts: u32,
    pub filed: bool,
    pub congested: bool,
    pub grades: [u32; 4],
    pub salvaged: i32,
    pub volatile_loss: i32,
    pub incinerated: i32,
}

impl Run {
    pub fn new(seed: u32, mark: u8, tiers: [u8; 10], scrap: i32) -> Self {
        Self {
            seed,
            mark,
            tiers,
            scrap,
            scrap_earned: scrap,
            bay: 1,
            bonds: tiers[BONDS],
            thaw: 3 * tiers[THAW],
            ..Self::default()
        }
    }
    fn ladder(&self) -> bool {
        !self.sandbox && self.skydeck.is_none()
    }
    pub(crate) fn mode(&self) -> String {
        if self.sandbox {
            "Tier S".into()
        } else if self.skydeck.is_some() {
            "Skydeck".into()
        } else {
            format!("Tier {}", self.mark)
        }
    }
    fn seal_at_stake(&self, p: &Profile) -> bool {
        self.ladder() && self.restarts == 0 && !p.sealed_marks.contains(&self.mark)
    }
    fn advance(&mut self, level: &Level, r: Report) {
        self.bay += 1;
        self.carry = (r.funds - level.target_score).clamp(0, 150);
        let payout = (r.scrap + level.scrap_per_bay) as i32;
        self.scrap += payout;
        self.scrap_earned += payout;
        self.bonds = self.bonds.min(r.charges[0]);
        self.thaw = if self.skydeck.is_some() {
            self.thaw.min(r.charges[2])
        } else {
            3 * self.tiers[THAW]
        };
        self.lines += r.lines;
        for (total, n) in self.grades.iter_mut().zip(r.grades) {
            *total += n
        }
        self.salvaged += r.salvaged;
        self.volatile_loss += r.volatile_loss;
        self.incinerated += r.incinerated;
        self.congested |= r.congested;
    }
    fn score(&self, r: Report) -> i32 {
        let clears = self.bay - 1 + u8::from(r.won);
        i32::from(clears) * 500 + (self.lines + r.lines) as i32 * 100 + r.funds.max(0)
    }
    fn sells(&self, i: usize) -> bool {
        i < 10 && self.tiers[i] > 0 && (self.mark > 1 || i == REACTOR)
    }
    fn refit(&self) -> bool {
        matches!(self.bay, 4 | 7 | 10) && (0..10).any(|i| self.sells(i) && self.tiers[i] < 3)
    }
    // Quote an entire order on a copy. Rejected orders are never half-paid.
    fn quote(&self, order: [u8; 10]) -> Option<Self> {
        let mut next = *self;
        for (i, n) in order.into_iter().enumerate() {
            if n > 0 && !self.sells(i) {
                return None;
            }
            for _ in 0..n {
                next.scrap -= REFIT_COST.get(next.tiers[i] as usize)?;
                if next.scrap < 0 {
                    return None;
                }
                next.tiers[i] += 1;
                if i == BONDS {
                    next.bonds += 1
                }
                if i == THAW {
                    next.thaw += 3
                }
            }
        }
        Some(next)
    }
    fn inspection_due(&self) -> bool {
        self.skydeck.is_none() && self.bay == 10
    }
    fn hand(&self) -> [usize; 2] {
        if self.inspection_due() {
            let a = (self.mark as usize - 1) * 2;
            [a, a + 1]
        } else {
            hazard_offers(self.seed, self.mark, self.bay - 1)
        }
    }
    fn quota(&self) -> usize {
        if self.mark >= 10 && !self.inspection_due() && self.skydeck.is_none() {
            2
        } else {
            1
        }
    }
    fn toggle(&self, picks: &mut Vec<usize>, id: usize) {
        if !self.hand().contains(&id) {
            return;
        }
        // main.ts deals from the cleared bay. Its onPickHazard asks about
        // the already-advanced index when it caps a repeated numeric card.
        let capped = !self.inspection_due()
            && matches!(self.bay, 2 | 5 | 8)
            && id < 5
            && picks.contains(&id);
        if picks.len() < self.quota() && !capped {
            picks.push(id)
        } else if let Some(i) = picks.iter().rposition(|&p| p == id) {
            picks.remove(i);
        } else {
            picks.remove(0);
            picks.push(id);
        }
    }
    fn project(&self, picks: &[usize]) -> Self {
        let mut next = *self;
        if self.inspection_due() {
            next.inspection = picks.first().copied();
        } else {
            for &id in picks {
                next.hazards[id] += 1;
            }
        }
        next
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    #[default]
    Flying,
    Receipt,
    Refit,
    Draft,
    Result,
}
#[derive(Default, Clone, Debug)]
pub struct Progress {
    phase: Phase,
    opening: Option<Run>,
    order: [u8; 10],
    picks: Vec<usize>,
    reward: i32,
    earned_seal: bool,
    confirming_retry: bool,
}

pub fn deep_run(c: &mut Career) {
    let scrap = if c.profile.has("scrap-cache") { 30 } else { 0 };
    let seed = c.seed();
    play_run(c, Run::new(seed, c.tier, c.profile.mounted(), scrap));
}
pub fn play_run(c: &mut Career, mut run: Run) {
    if run.mark > c.ceiling() || (run.skydeck.is_some() && !c.store.full) {
        c.offer_game("home");
        return;
    }
    run.song_run = c.song_run;
    if !(1..=10).contains(&run.bay)
        || !(1..=10).contains(&run.mark)
        || (run.ladder() && (run.mark > c.profile.tier() || c.profile.licence < 10))
        || (run.skydeck.is_some() && !c.profile.skydeck_open())
    {
        c.home();
        return;
    }
    c.progress = Progress {
        opening: Some(run),
        ..Default::default()
    };
    launch(c, run)
}

fn launch(c: &mut Career, run: Run) {
    c.progress.phase = Phase::Flying;
    c.progress.order = [0; 10];
    c.progress.picks.clear();
    c.progress.reward = 0;
    c.progress.earned_seal = false;
    c.progress.confirming_retry = false;
    c.run = Some(run);
    c.report = None;
    let level = level_for_run(&run);
    c.start(Bay {
        rig: run.tiers,
        seed: run.seed,
        title: format!("Bay {} / 10 - {}", run.bay, level.name),
        objective: if run.song_run {
            format!("{}   Finish with ${}", run.mode(), level.target_score)
        } else {
            format!("{}   Earn ${}", run.mode(), level.target_score)
        },
        level,
        track: usize::from(run.bay - 1),
        mode: "run".into(),
    });
}

pub fn finish(c: &mut Career, r: Report) {
    let (Some(mut run), Some(bay)) = (c.run, c.bay.as_ref()) else {
        return;
    };
    if c.progress.phase != Phase::Flying || bay.mode != "run" {
        return;
    }
    let level = bay.level.clone();
    run.congested |= r.congested;
    c.report = Some(r);
    if r.won && !run.sandbox && r.full_chain {
        c.award("FULL_CHAIN");
    }
    if r.won && run.bay < 10 && !(run.sandbox && c.practice) {
        if run.ladder() {
            c.progress.reward = c.profile.milestone(run.mark, run.bay);
            if c.progress.reward > 0 {
                c.save();
            }
        }
        run.advance(&level, r);
        c.run = Some(run);
        c.progress.phase = Phase::Receipt;
        receipt(c, run, r);
        return;
    }
    c.progress.phase = Phase::Result;
    if r.won && !run.sandbox {
        if !run.congested {
            c.award("CLEAN_RUN");
        }
        if run.skydeck.is_some() {
            c.award("SKYDECK_WIN");
        }
    }
    if run.ladder() {
        c.progress.earned_seal = r.won && run.seal_at_stake(&c.profile);
        c.progress.reward = c
            .profile
            .record_run(run.mark, run.bay, r.won, run.restarts, run.filed);
        run.filed = true;
    }
    c.run = Some(run);
    let board = if run.sandbox {
        "Tier S"
    } else if run.skydeck.is_some() {
        "Skydeck"
    } else {
        "Deep Run"
    };
    let details = format!(
        "{} / Bay {} / {} lines",
        run.mode(),
        run.bay,
        run.lines + r.lines
    );
    c.score(board, run.score(r), &details);
    c.save();
    result(c, run, r);
}

// These rows are already included in the line count and scrap payout.
fn song_bonus(level: &Level, r: Report) -> String {
    format!(
        "After quota +{} points, +{} scrap.",
        r.bonus_lines * 100,
        r.bonus_lines * level.scrap_per_line
    )
}

fn receipt(c: &mut Career, run: Run, r: Report) {
    let heading = format!(
        "{}   {}   ${}   {} lines",
        run.mode(),
        level::NAMES[usize::from(run.bay - 2)],
        r.funds,
        r.lines
    );
    let next = if run.refit() {
        "Refit yard"
    } else if run.inspection_due() {
        "Final Inspection"
    } else {
        "Hazard draft"
    };
    let level = &c.bay.as_ref().unwrap().level;
    let mut detail = if c.progress.reward > 0 {
        format!(
            "+{} salvage   {} banked. ",
            c.progress.reward, c.profile.salvage
        )
    } else {
        String::new()
    };
    detail.push_str(&format!("{} shots, {} lost cells.", r.shots, r.lost));
    if run.song_run {
        detail.push(' ');
        detail.push_str(&song_bonus(level, r));
    }
    c.show(
        Menu::new("Bay cleared")
            .payout(run.carry, r.scrap + level.scrap_per_bay, run.scrap)
            .subtitle(heading)
            .info(detail)
            .item(
                Choice::new(format!("Continue - {next}"), "run:continue").detail(format!(
                    "Grades   Excellent {}   Good {}   Swept {}   Lucky {}",
                    r.grades[0], r.grades[1], r.grades[2], r.grades[3]
                )),
            )
            .item(if run.ladder() {
                Choice::new("Save and leave", "home")
            } else {
                Choice::new("Leave run", "run:quit")
            }),
    );
}
fn result(c: &mut Career, run: Run, r: Report) {
    let score = run.score(r);
    let subtitle = format!(
        "{}   {} bays   {} lines   ${} left   Score {score}",
        run.mode(),
        run.bay - 1 + u8::from(r.won),
        run.lines + r.lines,
        r.funds
    );
    let mut info = if !r.won {
        format!(
            "Bay {} ended. Sold ${} of ${}. {} retries.",
            run.bay,
            r.funds,
            level_for_run(&run).target_score,
            run.restarts
        )
    } else if run.ladder() {
        format!(
            "+{} salvage. {} {}",
            c.progress.reward,
            if c.progress.earned_seal {
                "Tier sealed."
            } else {
                ""
            },
            if !c.store.full && c.profile.tier() >= crate::store::TRIAL && c.profile.ready() {
                "Trial complete. Your tier win is saved."
            } else if c.profile.ready() {
                "Claim your tier at the lift."
            } else if c.profile.skydeck_open() {
                "Skydeck is open."
            } else {
                ""
            }
        )
    } else {
        "This run keeps its own score and leaves ladder progress unchanged.".into()
    };
    if run.song_run {
        info.push_str(&format!(" Earned {} scrap. ", r.scrap));
        info.push_str(&song_bonus(&c.bay.as_ref().unwrap().level, r));
    }
    let title = match (r.won, run.sandbox && c.practice) {
        (true, _) if run.skydeck.is_some() => {
            info = format!("All ten bays cleared under today's inspection. Score {score}.");
            "Skydeck conquered"
        }
        (true, _) if run.ladder() && run.mark == 10 && c.profile.ready() => {
            info = format!(
                "+{} salvage. Claim the last tier. {}",
                c.progress.reward,
                if c.profile.sealed_marks.len() == 10 {
                    "Ten seals collected. Skydeck awaits!"
                } else {
                    "Replay unsealed tiers without retries to open Skydeck."
                }
            );
            "Campaign complete"
        }
        (true, true) => "Practice complete",
        (true, false) => "Run complete",
        _ => "Bay lost",
    };
    let grades = std::array::from_fn::<_, 4, _>(|i| run.grades[i] + r.grades[i]);
    let summary = format!(
        "Scrap earned {}. Excellent {}   Good {}   Swept {}   Lucky {}. \
         Salvaged ${}   Volatile losses ${}   Incinerator returns ${}",
        run.scrap_earned + r.scrap as i32,
        grades[0],
        grades[1],
        grades[2],
        grades[3],
        run.salvaged + r.salvaged,
        run.volatile_loss + r.volatile_loss,
        run.incinerated + r.incinerated
    );
    let mut menu = Menu::new(title).subtitle(subtitle).info(info).back("home");
    if r.won && run.skydeck.is_some() {
        menu.medal = Some("SKYDECK");
    } else if r.won && run.ladder() && run.mark == 10 && c.profile.ready() {
        menu.medal = Some("CAMPAIGN CLEAR");
    }
    let promote =
        r.won && run.ladder() && (c.profile.ready() || shop::recommend_workshop(&c.profile));
    if promote {
        menu.items.push(shop::result_link(c));
    }
    menu.items.push(
        Choice::new("Play again", "run:restart")
            .detail(format!("Start from the opening bay. {summary}")),
    );
    if !r.won && run.skydeck.is_none() && !(run.ladder() && run.bay == 1) {
        let detail = if run.seal_at_stake(&c.profile) {
            "Retrying costs this run's chance to earn a seal."
        } else {
            "Replay with the original opening funds and cargo."
        };
        menu.items
            .push(Choice::new(format!("Retry bay {}", run.bay), "run:retry").detail(detail));
    }
    if run.sandbox {
        menu.items
            .push(Choice::new("Tier S setup", "mission:sandbox"));
    }
    if run.ladder() && !promote {
        menu.items
            .push(Choice::new("Workshop", "run:workshop").detail("Buy or fit systems."));
    }
    menu.items
        .push(Choice::new("Return to hub", "home").detail(summary));
    c.show(menu)
}
fn preview(before: &Level, after: &Level) -> String {
    let mut delta = vec![];
    macro_rules! change {
        ($label:literal,$key:ident) => {
            if before.$key != after.$key {
                delta.push(format!("{} {} > {}", $label, before.$key, after.$key));
            }
        };
    }
    change!("Target", target_score);
    change!("Start", starting_funds);
    change!("Row", score_per_line);
    change!("Shot", launch_cost);
    change!("Demo $/cell", salvage_per_cube);
    change!("Slag $/cell", slag_bounty);
    change!("Seconds", time_limit_sec);
    change!("Columns", compactor_open_cells);
    change!("Reload ms", cooldown_ms);
    change!("Spill", penalty_per_lost_piece);
    change!("Bond", bond_breaker_charges);
    change!("Thaw", thaw_charges);
    change!("Bomb", bomb_charges);
    change!("Liner", cushion_cells);
    change!("Pile", pile_allowance);
    for (name, a, b) in [
        ("Press", before.compactor_speed, after.compactor_speed),
        ("Wind", before.wind_max, after.wind_max),
        ("Assist", before.settle_assist, after.settle_assist),
        ("Speed", before.launch_power, after.launch_power),
        (
            "Relief",
            before.incinerator_relief,
            after.incinerator_relief,
        ),
        ("Gust", before.wind_gust, after.wind_gust),
    ] {
        if a != b {
            delta.push(format!("{name} {a:.2} > {b:.2}"));
        }
    }
    if before.wind_lock != after.wind_lock {
        delta.push(
            if after.wind_lock == Some(-1.) {
                "Headwind"
            } else {
                "Tailwind"
            }
            .into(),
        );
    }
    if !before.joint_break_stretch.is_infinite() && after.joint_break_stretch.is_infinite() {
        delta.push("Rigid seams".into());
    }
    for (i, (&a, &b)) in before
        .material_mix
        .iter()
        .zip(&after.material_mix)
        .enumerate()
    {
        if (a - b).abs() >= 0.0001 {
            delta.push(format!(
                "{} {:.0}% > {:.0}%",
                crate::model::FINISHES[i],
                100. * a,
                100. * b
            ));
        }
    }
    if delta.is_empty() {
        format!(
            "Start ${}   Target ${}   Row ${}   Shot ${}   {}s",
            before.starting_funds,
            before.target_score,
            before.score_per_line,
            before.launch_cost,
            before.time_limit_sec
        )
    } else {
        delta.join("   ")
    }
}

#[derive(Debug, Clone)]
pub struct RefitCard {
    pub id: usize,
    pub owned: u8,
    pub tier: u8,
    pub buy: usize,
}

fn refit(c: &mut Career, run: Run) {
    let order = c.progress.order;
    let paid = run.quote(order).unwrap_or(run);
    let cost = run.scrap - paid.scrap;
    let pay = if cost == 0 {
        "Undock".to_string()
    } else {
        format!("Install for {cost} scrap and undock")
    };
    let mut menu = Menu::new("Refit yard")
        .subtitle(format!(
            "TIER {}    REFIT AFTER BAY {}",
            run.mark,
            run.bay - 1
        ))
        .info(preview(&level_for_run(&run), &level_for_run(&paid)))
        .item(Choice::new(pay, "run:pay"));
    menu.items[0].bounds = Some([1017., 619., 398., if crate::MOBILE { 88. } else { 60. }]);
    let mut cards = Vec::new();
    let count = (0..10).filter(|&i| run.sells(i)).count();
    for i in (0..10).filter(|&i| run.sells(i)) {
        let tier = paid.tiers[i];
        let price = REFIT_COST.get(tier as usize);
        let label = price.map_or("MAX".to_owned(), |n| format!("T{}   {n} scrap", tier + 1));
        let k = cards.len();
        let x = if count == 1 {
            640.
        } else {
            349. + (k % 2) as f32 * 582.
        };
        let y = 350. + (k / 2) as f32 * 85. - (count.div_ceil(2) - 1) as f32 * 42.5;
        cards.push(RefitCard {
            id: i,
            owned: run.tiers[i],
            tier,
            buy: menu.items.len(),
        });
        let mut buy = Choice::new(label, format!("run:add:{i}"))
            .disabled(price.is_none_or(|&p| p > paid.scrap));
        buy.bounds = Some([x + 195., y, 150., if crate::MOBILE { 72. } else { 46. }]);
        menu.items.push(buy);
        if tier > run.tiers[i] {
            let refund: i32 = REFIT_COST[run.tiers[i] as usize..tier as usize]
                .iter()
                .sum();
            let mut undo = Choice::new(format!("Undo +{refund}"), format!("run:undo:{i}"));
            undo.bounds = Some([x + 56., y, 106., if crate::MOBILE { 72. } else { 46. }]);
            menu.items.push(undo);
        }
    }
    menu.layout = crate::campaign::Layout::Refit {
        cards,
        left: paid.scrap,
        cost,
    };
    c.show(menu);
}
fn draft(c: &mut Career, run: Run) {
    let inspection = run.inspection_due();
    let picks = &c.progress.picks;
    let count = picks.len();
    let need = run.quota();
    let changes = preview(&level_for_run(&run), &level_for_run(&run.project(picks)));
    let mut menu = Menu::new(if inspection {
        "Final Inspection"
    } else {
        "Hazard draft"
    })
    .subtitle(format!(
        "{}   Bay {}   Picks {count}/{need}   Scrap {}   Carry ${}",
        run.mode(),
        run.bay,
        run.scrap,
        run.carry
    ))
    .info(&changes);
    for i in run.hand() {
        let n = picks.iter().filter(|&&p| p == i).count();
        let (name, mut detail) = if inspection {
            let detail = if run.song_run && i == 0 {
                let target = level_for_run(&run.project(&[i])).target_score;
                format!("Raise the final quota to ${target}.")
            } else {
                if run.song_run && i == 18 {
                    "Six materials. Rows pay 2.5x, demolition 3x and volatile slag clears 7x."
                } else if run.song_run && i == 19 {
                    "All ordinary cargo becomes rebar. Rows pay 2.5x."
                } else {
                    FINAL_DETAIL[i]
                }
                .into()
            };
            (FINALS[i], detail)
        } else {
            (
                HAZARDS[i],
                format!(
                    "{}   Existing notches {}.",
                    if run.song_run && i == 0 {
                        "Raise every remaining quota in proportion to the song length."
                    } else if run.song_run && i == 2 {
                        "Raise the required earning rate. Every song still plays in full."
                    } else {
                        HAZARD_DETAIL[i]
                    },
                    run.hazards[i]
                ),
            )
        };
        if need == 2 && !(matches!(run.bay, 2 | 5 | 8) && i < 5) {
            detail.push_str(" Choose twice to double this notch.");
        }
        let label = if n > 0 {
            format!("{name}   x{n}")
        } else {
            name.into()
        };
        menu.items.push(
            Choice::new(label, format!("run:pick:{i}"))
                .selected(n > 0)
                .detail(detail),
        );
    }
    let detail = if let Some(ids) = run.skydeck {
        let active = ids
            .iter()
            .take(usize::from((run.bay - 1) / 3))
            .map(|&id| FINALS[id])
            .collect::<Vec<_>>();
        if active.is_empty() {
            changes
        } else {
            format!("Standing clauses - {}. {changes}", active.join(", "))
        }
    } else {
        changes
    };
    menu.items.push(
        Choice::new(format!("Launch bay {}", run.bay), "run:launch")
            .disabled(count != need)
            .detail(detail),
    );
    c.show(menu)
}
fn restart(c: &mut Career, run: Run) {
    if run.ladder() {
        c.tier = run.mark;
        deep_run(c)
    } else if let Some(opening) = c.progress.opening {
        play_run(c, opening)
    }
}
fn retry(c: &mut Career, run: Run, confirmed: bool) {
    if run.skydeck.is_some() {
        return;
    }
    if run.ladder() && run.bay == 1 {
        return restart(c, run);
    }
    if !confirmed && run.seal_at_stake(&c.profile) {
        c.progress.confirming_retry = true;
        let info = if !c.profile.seal_break_seen {
            c.profile.seal_break_seen = true;
            c.save();
            "Clear all ten tiers without retries to earn their seals and open Skydeck. Existing seals are permanent."
        } else {
            "Start a fresh run for another chance at the seal."
        };
        let text = format!(
            "You can still clear Tier {}, but this run will no longer earn its seal.",
            run.mark
        );
        let menu = Menu::new(format!("Retry bay {}?", run.bay))
            .subtitle(text)
            .info(info)
            .back("run:back")
            .item(Choice::new("Cancel", "run:back"))
            .item(Choice::new("Spend seal chance and retry", "run:accept"));
        c.show(menu)
    } else {
        launch(
            c,
            Run {
                restarts: run.restarts + u32::from(!run.sandbox),
                ..run
            },
        );
    }
}
fn leave(c: &mut Career, run: Run) {
    if run.bay == 1 || run.sandbox {
        c.home();
        return;
    }
    let menu = Menu::new("Leave this run?").back("run:back")
        .subtitle(format!("{}   Bay {} / 10",run.mode(),run.bay))
        .info("Leaving discards this run, its scrap and refits. Permanent upgrades stay with your rig.")
        .item(Choice::new("Cancel","run:back")).item(Choice::new("Leave run","run:abandon"));
    c.show(menu);
}

pub fn action(c: &mut Career, action: &str) -> bool {
    let Some(key) = action.strip_prefix("run:") else {
        return false;
    };
    let (verb, arg) = key.split_once(':').unwrap_or((key, ""));
    let i = arg.parse::<usize>().unwrap_or(usize::MAX);
    if shop::action(c, verb, i) {
        return true;
    }
    if verb == "deep" {
        deep_run(c);
        return true;
    }
    let Some(run) = c.run else { return false };
    let phase = c.progress.phase;
    match verb {
        "continue" if phase == Phase::Receipt => {
            if run.refit() {
                c.progress.phase = Phase::Refit;
                refit(c, run)
            } else {
                c.progress.phase = Phase::Draft;
                draft(c, run)
            }
        }
        "add" | "undo" if phase == Phase::Refit && run.sells(i) => {
            let mut order = c.progress.order;
            if verb == "add" {
                order[i] += 1
            } else {
                order[i] = 0
            }
            if run.quote(order).is_some() {
                if verb == "add" {
                    c.feedback = Some(crate::haptics::Pulse::Success);
                }
                c.progress.order = order;
                refit(c, run);
                // After removing a line the Undo button is gone. Keep
                // confirm on the same system, away from the payment button.
                if verb == "undo" {
                    if let Some(button) = c.menu.as_ref().and_then(|m| {
                        m.items
                            .iter()
                            .position(|item| item.action == format!("run:add:{i}"))
                    }) {
                        c.focus = button;
                    }
                }
            }
        }
        "pay" if phase == Phase::Refit => {
            if let Some(paid) = run.quote(c.progress.order) {
                if c.progress.order.iter().any(|&n| n > 0) {
                    c.feedback = Some(crate::haptics::Pulse::Success);
                }
                c.run = Some(paid);
                c.progress.phase = Phase::Draft;
                draft(c, paid)
            }
        }
        "pick" if phase == Phase::Draft => {
            run.toggle(&mut c.progress.picks, i);
            draft(c, run)
        }
        "launch" if phase == Phase::Draft && c.progress.picks.len() == run.quota() => {
            launch(c, run.project(&c.progress.picks))
        }
        "restart" if phase == Phase::Result => restart(c, run),
        "retry" | "accept"
            if phase == Phase::Flying
                || (phase == Phase::Result && c.report.is_some_and(|r| !r.won)) =>
        {
            if verb == "accept" && !c.progress.confirming_retry {
                return false;
            }
            retry(c, run, verb == "accept")
        }
        "quit" => leave(c, run),
        "back" => {
            c.progress.confirming_retry = false;
            match (phase, c.report) {
                (Phase::Receipt, Some(r)) => receipt(c, run, r),
                (Phase::Result, Some(r)) => result(c, run, r),
                _ => c.pause(),
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests;
