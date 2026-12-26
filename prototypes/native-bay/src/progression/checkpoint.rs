// A checkpoint contains the next decision or an already launched bay's
// opening state. Never serialize a live physics world or a payable receipt.
use super::{
    deep_run, draft, launch, refit, Career, Choice, Menu, Phase, Profile, Progress, Run, BONDS,
    THAW,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Stop {
    Refit([u8; 10]),
    Draft(Vec<usize>),
    Retry,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Checkpoint {
    run: Run,
    stop: Stop,
}

impl Checkpoint {
    pub(crate) fn tier(&self) -> u8 {
        self.run.mark
    }

    pub(crate) fn valid(&self, profile: &Profile) -> bool {
        let r = &self.run;
        if !r.ladder()
            || r.material.is_some()
            || profile.licence < 10
            || !(1..=profile.tier()).contains(&r.mark)
            || !(2..=10).contains(&r.bay)
            // Profile validates ownership. The mounted rack can omit any tool,
            // including the Reactor, and can change after this snapshot.
            || !r.tiers.iter().all(|&level| level <= 3)
            || r.bonds > r.tiers[BONDS]
            || r.thaw > 3 * r.tiers[THAW]
            || !(0..=150).contains(&r.carry)
            || !(0..=r.scrap_earned).contains(&r.scrap)
            || r.hazards.iter().map(|&n| u32::from(n)).sum::<u32>() > 16
            || r.inspection.is_some() != (r.inspection_due() && self.stop == Stop::Retry)
            || r.inspection.is_some_and(|id| !r.hand().contains(&id))
        {
            return false;
        }
        match &self.stop {
            Stop::Refit(order) => r.refit() && r.quote(*order).is_some(),
            Stop::Draft(picks) => {
                if picks.len() > r.quota() {
                    return false;
                }
                let mut selected = vec![];
                for &id in picks {
                    r.toggle(&mut selected, id);
                }
                &selected == picks
            }
            Stop::Retry => true,
        }
    }
}

impl Career {
    pub(crate) fn saved_bay(&self, tier: u8) -> Option<u8> {
        self.checkpoint
            .as_ref()
            .filter(|s| s.tier() == tier)
            .map(|s| s.run.bay)
    }

    // Capture at decisions, before the next simulated frame. The ordinary
    // career flush writes milestones and the checkpoint in one atomic rename.
    pub(crate) fn checkpoint_run(&mut self) {
        let Some(run) = self.run.filter(Run::ladder) else {
            return;
        };
        let stop = match self.progress.phase {
            _ if run.bay == 1 || self.practice => None,
            Phase::Result if self.report.is_some_and(|r| r.won) => None,
            Phase::Result | Phase::Flying => Some(Stop::Retry),
            Phase::Receipt if run.refit() => Some(Stop::Refit([0; 10])),
            Phase::Receipt => Some(Stop::Draft(vec![])),
            Phase::Refit => Some(Stop::Refit(self.progress.order)),
            Phase::Draft => Some(Stop::Draft(self.progress.picks.clone())),
        };
        let next = stop.map(|stop| Checkpoint { run, stop });
        if self.checkpoint != next {
            self.checkpoint = next;
            self.dirty = true;
        }
    }

    pub(crate) fn checkpoint_action(&mut self, action: &str) -> bool {
        if action == "run:abandon" {
            if self.run.is_some_and(|r| r.ladder()) {
                self.checkpoint = None;
                self.dirty = true;
            }
            self.home();
            return true;
        }
        if !matches!(
            action,
            "run:deep" | "run:replace" | "run:fresh" | "run:recover"
        ) {
            return false;
        }
        let Some(saved) = &self.checkpoint else {
            return false;
        };
        let mut run = saved.run;
        let heading = || {
            format!(
                "Tier {}   Bay {} / 10   {} scrap",
                run.mark, run.bay, run.scrap
            )
        };
        match action {
            "run:deep" => {
                let detail = match saved.stop {
                    Stop::Refit(_) => "Resume in the refit yard.",
                    Stop::Draft(_) if run.inspection_due() => "Resume Final Inspection.",
                    Stop::Draft(_) => "Resume the hazard draft.",
                    Stop::Retry if run.seal_at_stake(&self.profile) => {
                        "Restarting this bay counts as a retry and costs this run its seal."
                    }
                    Stop::Retry => "Restart this bay with its original funds and cargo.",
                };
                self.show(
                    Menu::new("Saved run")
                        .subtitle(heading())
                        .info(detail)
                        .back("home")
                        .item(Choice::new(
                            format!("Resume Tier {}", run.mark),
                            "run:recover",
                        ))
                        .item(Choice::new(
                            format!("New Tier {} run", self.tier),
                            "run:replace",
                        )),
                );
            }
            "run:replace" => self.show(
                Menu::new("Discard saved run?")
                    .subtitle(heading())
                    .info("Discard this run's scrap and refits. Your permanent upgrades stay.")
                    .back("run:deep")
                    .item(Choice::new("Cancel", "run:deep"))
                    .item(Choice::new("Discard and start over", "run:fresh")),
            ),
            "run:fresh" => deep_run(self),
            "run:recover" => {
                self.tier = run.mark;
                self.progress = Progress::default();
                self.run = Some(run);
                match saved.stop.clone() {
                    Stop::Refit(order) => {
                        self.progress.phase = Phase::Refit;
                        self.progress.order = order;
                        refit(self, run);
                    }
                    Stop::Draft(picks) => {
                        self.progress.phase = Phase::Draft;
                        self.progress.picks = picks;
                        draft(self, run);
                    }
                    Stop::Retry => {
                        run.restarts = run.restarts.saturating_add(1);
                        launch(self, run);
                    }
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::REACTOR;
    use super::*;
    use crate::campaign::Report;
    use crate::save::Storage;

    fn press(c: &mut Career, id: &str) {
        let menu = c.menu.as_ref().unwrap();
        assert!(
            menu.items.iter().any(|i| i.action == id && !i.disabled),
            "{id} unavailable in {}",
            menu.title
        );
        c.action(id);
    }

    fn arrive(bay: u8) -> Career {
        let mut c = Career::default();
        c.tier = 5;
        c.profile.mark = 4;
        c.profile.licence = 10;
        c.profile.celebrated_mark = Some(4);
        c.profile.loadout[BONDS] = 2;
        c.profile.loadout[THAW] = 2;
        let mut run = Run::new(140, 5, c.profile.mounted(), 50);
        run.bay = bay - 1;
        c.song_run = true;
        super::super::play_run(&mut c, run);
        c.finish(Report {
            won: true,
            lines: 11,
            funds: 10_000,
            scrap: 22,
            charges: [1, 0, 3],
            ..Default::default()
        });
        c
    }

    fn relaunch(c: &mut Career) {
        let mut store = Storage::open(true).unwrap();
        c.dirty = true;
        store.flush(c).unwrap();
        *c = store.enter(73, false);
        press(c, "play");
        press(c, "run:deep");
        press(c, "run:recover");
    }

    #[test]
    fn save_and_resume_a_run_with_the_reactor_stowed() {
        let mut c = Career::default();
        c.action("skip");
        assert!(c.profile.mount(REACTOR));
        assert_eq!(c.profile.mounted()[REACTOR], 0);
        press(&mut c, "run:deep");
        c.finish(Report {
            won: true,
            funds: c.bay.as_ref().unwrap().level.target_score,
            ..Default::default()
        });
        let saved = c.run.unwrap();
        assert_eq!(saved.bay, 2);
        relaunch(&mut c);
        assert_eq!(c.run, Some(saved));
        assert_eq!(saved.tiers[REACTOR], 0);
        assert!(c.profile.stowed[REACTOR]);
    }

    #[test]
    fn restore_refit_order_draft_and_clean_seal_across_restarts() {
        let mut c = arrive(10);
        let next = c.run.unwrap();
        assert_eq!(next.bonds, 1);
        assert_eq!(next.thaw, 6);
        let earned = c.profile.salvage;
        relaunch(&mut c);
        assert_eq!(c.progress.phase, Phase::Refit);
        press(&mut c, "run:add:4");
        relaunch(&mut c);
        assert_eq!(c.progress.order[REACTOR], 1);
        assert_eq!(c.run, Some(next));
        press(&mut c, "run:pay");
        let paid = c.run.unwrap();
        assert!(paid.scrap < next.scrap);
        assert_eq!(paid.tiers[REACTOR], 2);
        let card = paid.hand()[0];
        press(&mut c, &format!("run:pick:{card}"));
        relaunch(&mut c);
        assert_eq!(c.run, Some(paid));
        assert_eq!(c.profile.salvage, earned);
        assert_eq!(c.progress.picks, [card]);
        press(&mut c, "run:launch");
        let flight = c.run.unwrap();
        assert_eq!(flight.inspection, Some(card));
        assert_eq!(flight.restarts, 0);
        c.finish(Report {
            won: true,
            funds: 10_000,
            ..Default::default()
        });
        assert!(c.checkpoint.is_none());
        assert!(c.profile.sealed_marks.contains(&5));
        assert_eq!(c.profile.runs, 1);
    }

    #[test]
    fn interrupted_launch_retries_keep_charges_and_cannot_duplicate_rewards() {
        let mut c = arrive(10);
        press(&mut c, "run:continue");
        press(&mut c, "run:pay");
        let card = c.run.unwrap().hand()[1];
        press(&mut c, &format!("run:pick:{card}"));
        press(&mut c, "run:launch");
        let before = c.bay.as_ref().unwrap().level.clone();
        let opening = c.run.unwrap();
        let credits = c.profile.salvage;
        relaunch(&mut c);
        assert_eq!(
            c.run,
            Some(Run {
                restarts: 1,
                ..opening
            })
        );
        assert_eq!(c.bay.as_ref().unwrap().level, before);
        assert_eq!(credits, c.profile.salvage);
        c.finish(Report::default());
        assert_eq!(c.profile.runs, 1);
        relaunch(&mut c);
        assert_eq!(c.run.unwrap().restarts, 2);
        c.finish(Report {
            won: true,
            funds: 10_000,
            ..Default::default()
        });
        assert_eq!(c.profile.runs, 1);
        assert!(c.profile.sealed_marks.is_empty());
        assert!(c.checkpoint.is_none());
    }

    #[test]
    fn abandoning_a_save_requires_confirmation_and_preserves_career() {
        let mut c = arrive(4);
        let profile = c.profile.clone();
        c.home();
        press(&mut c, "run:deep");
        press(&mut c, "run:replace");
        press(&mut c, "run:deep");
        assert_eq!(c.saved_bay(5), Some(4));
        press(&mut c, "run:replace");
        press(&mut c, "run:fresh");
        assert_eq!(c.run.unwrap().bay, 1);
        assert!(c.checkpoint.is_none());
        assert_eq!(c.profile, profile);
    }

    #[test]
    fn a_puzzle_between_bays_keeps_the_saved_deep_run_intact() {
        let mut c = arrive(4);
        let next = c.run;
        let salvage = c.profile.salvage;
        press(&mut c, "home");
        press(&mut c, "mission:contracts");
        press(&mut c, "mission:ticket:0");
        assert_eq!(c.hud().banner, "PUZZLE");
        c.finish(Report {
            won: true,
            ..Report::default()
        });
        press(&mut c, "mission:set:5");
        press(&mut c, "home");
        assert_eq!(c.profile.salvage, salvage);
        assert_eq!(c.saved_bay(5), Some(4));
        press(&mut c, "run:deep");
        press(&mut c, "run:recover");
        assert_eq!(c.run, next);
        assert_eq!(c.progress.phase, Phase::Refit);
        assert_eq!(c.profile.claimed_contracts.len(), 1);
    }

    #[test]
    fn invalid_checkpoint_is_rejected_before_indexing_level_data() {
        let c = arrive(10);
        let mut saved = c.checkpoint.unwrap();
        assert!(saved.valid(&c.profile));
        saved.stop = Stop::Draft(vec![usize::MAX]);
        assert!(!saved.valid(&c.profile));
        saved.stop = Stop::Retry;
        saved.run.inspection = Some(usize::MAX);
        assert!(!saved.valid(&c.profile));
        saved.run.bay = 0;
        assert!(!saved.valid(&c.profile));
    }
}
