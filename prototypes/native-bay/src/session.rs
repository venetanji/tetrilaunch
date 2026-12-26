use crate::{
    draft::Hazard,
    model::Scene,
    refit::quote_refit,
    run::{Receipt, Run, LAST},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Playing,
    Refit(u8),
    Draft(Option<Hazard>),
    Complete,
    Lost,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Select(Hazard),
    Add,
    Undo,
    Confirm,
    Retry,
    New,
}

#[derive(Clone, Copy, Debug)]
pub struct Session {
    pub run: Run,
    pub phase: Phase,
    pub receipt: Option<Receipt>,
    pub opened: f32,
}

impl Session {
    pub fn new(seed: u32) -> Self {
        Self {
            run: Run::new(seed),
            phase: Phase::Playing,
            receipt: None,
            opened: 0.,
        }
    }
    pub fn observe(&mut self, scene: &Scene, now: f32) {
        if self.phase != Phase::Playing || !scene.over {
            return;
        }
        self.opened = now;
        if !scene.won {
            self.phase = Phase::Lost;
            return;
        }
        let receipt = self.run.settle(scene.funds, scene.lines);
        self.receipt = Some(receipt);
        self.phase = match receipt.bay {
            LAST => Phase::Complete,
            3 if (1..3).contains(&self.run.reactor) => Phase::Refit(0),
            _ => Phase::Draft(None),
        };
    }

    // The only path from preview to a paid order. None means the action is
    // unavailable, including a stale confirmation after changing screens.
    pub fn preview(self) -> Option<Run> {
        match self.phase {
            Phase::Refit(n) => quote_refit(self.run, n),
            Phase::Draft(Some(h)) => Some(h.apply(self.run)),
            _ => None,
        }
    }

    // True requests a fresh simulation. UI changes never step the old one.
    pub fn dispatch(&mut self, action: Action, now: f32) -> bool {
        use Action::*;
        use Phase::*;
        match (self.phase, action) {
            (Refit(n), Add) if quote_refit(self.run, n + 1).is_some() => self.phase = Refit(n + 1),
            (Refit(n), Undo) if n > 0 => self.phase = Refit(n - 1),
            (Draft(_), Select(h)) => self.phase = Draft(Some(h)),
            (Refit(_), Confirm) => {
                let Some(next) = self.preview() else {
                    return false;
                };
                self.run = next;
                self.phase = Draft(None);
            }
            (Draft(Some(_)), Confirm) => {
                self.run = self.preview().unwrap();
                self.phase = Playing;
            }
            (Lost, Retry) => self.phase = Playing,
            (Lost | Complete, New) => *self = Self::new(self.run.seed),
            _ => return false,
        }
        self.opened = now;
        self.phase == Playing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn win(s: &Session, excess: i32) -> Scene {
        Scene {
            funds: s.run.config().target + excess,
            lines: 10,
            over: true,
            won: true,
            ..Scene::default()
        }
    }

    #[test]
    fn settle_once() {
        let mut s = Session::new(140);
        let scene = win(&s, 200);
        assert_eq!(scene.funds, 1280);
        s.observe(&scene, 1.);
        s.observe(&scene, 2.);
        assert_eq!((s.run.bay, s.run.scrap, s.run.carry), (2, 30, 150));
        assert!(!s.dispatch(Action::Confirm, 2.));
        s.dispatch(Action::Select(Hazard::Fuel), 3.);
        let quote = s.preview().unwrap();
        assert!(s.dispatch(Action::Confirm, 4.));
        assert!(!s.dispatch(Action::Confirm, 4.));
        assert_eq!(s.run, quote);
        s.observe(
            &Scene {
                over: true,
                ..Scene::default()
            },
            5.,
        );
        assert!(s.dispatch(Action::Retry, 6.));
        assert_eq!(s.run, quote);
    }

    #[test]
    fn maxed_reactor_skips_refit_and_cut_preview_survives_retry() {
        let mut s = Session::new(140);
        s.run.bay = 3;
        s.run.reactor = 3;
        s.run.cut = 2;
        s.observe(&win(&s, 60), 1.);
        assert_eq!(s.phase, Phase::Draft(None));
        s.dispatch(Action::Select(Hazard::Time), 2.);
        let quoted = s.preview().unwrap();
        assert_eq!(quoted.config().seconds, 174);
        assert!(s.dispatch(Action::Confirm, 3.));
        s.observe(
            &Scene {
                over: true,
                ..Scene::default()
            },
            4.,
        );
        assert!(s.dispatch(Action::Retry, 5.));
        assert_eq!(s.run, quoted);
    }

    #[test]
    fn first_refit_receipt() {
        for (add, left, funds, row) in [(0, 90, 370, 145), (1, 55, 430, 160), (2, 0, 490, 175)] {
            let mut s = Session::new(140);
            for bay in 1..=3 {
                s.observe(&win(&s, 200), 1.);
                if bay == 3 {
                    assert_eq!(s.phase, Phase::Refit(0));
                    s.dispatch(Action::Add, 2.);
                    s.dispatch(Action::Undo, 3.);
                    assert_eq!(s.preview(), Some(s.run));
                    for _ in 0..add {
                        s.dispatch(Action::Add, 4.);
                    }
                    assert_eq!(s.run.scrap, 90);
                    assert!(!s.dispatch(Action::Confirm, 5.));
                    assert!(!s.dispatch(Action::Confirm, 5.));
                    assert_eq!(s.run.scrap, left);
                }
                assert_eq!(s.phase, Phase::Draft(None));
                s.dispatch(Action::Select(Hazard::Fuel), 6.);
                let quoted = s.preview().unwrap();
                assert!(s.dispatch(Action::Confirm, 7.));
                assert_eq!(s.run, quoted);
            }
            let cfg = s.run.config();
            assert_eq!(
                (cfg.funds, cfg.row, cfg.cost, cfg.target),
                (funds, row, 24, 1620)
            );
            s.observe(&win(&s, 0), 8.);
            assert_eq!(s.phase, Phase::Complete);
            assert!(s.dispatch(Action::New, 9.));
            assert_eq!(s.run, Run::new(140));
        }
    }
}

// A physical route through the same simulation and menu reducer as play.
// No grants or forced outcomes. Aiming is based only on the visible pile.
#[test]
#[ignore = "runs four complete bays in the release simulator"]
fn first_shift_playthrough() {
    let mut s = Session::new(140);
    for bay in 1..=LAST {
        assert_eq!(s.run.bay, bay);
        let cfg = s.run.config();
        let mut sim = crate::sim::Sim::from_config(s.run.seed, &cfg);
        let opening = sim.scene();
        assert_eq!(
            (
                opening.funds,
                opening.target,
                opening.cost,
                opening.seconds,
                opening.row_pay
            ),
            (cfg.funds, cfg.target, cfg.cost, cfg.seconds, cfg.row)
        );
        for _ in 0..=(cfg.seconds + 31) * 120 {
            let scene = sim.scene();
            if scene.over {
                eprintln!(
                    "bay {bay} {} shots, {} lines, {} lost, funds {} / {}. scrap before {}",
                    scene.launches, scene.lines, scene.lost, scene.funds, scene.target, s.run.scrap
                );
                s.observe(&scene, 1.);
                break;
            }
            if scene.ready {
                let mut counts = [0u32; 8];
                for b in &scene.blocks {
                    if (960.0..1280.0).contains(&b.x) && b.y >= 360. {
                        counts[((b.x - 960.) / 40.) as usize] += 1;
                    }
                }
                let i = (0..7usize)
                    .min_by_key(|&i| (counts[i] + counts[i + 1], i.abs_diff(3)))
                    .unwrap();
                sim.aim(1050. + 28. * i as f32, 550.);
                sim.fire().unwrap();
            }
            sim.step();
        }
        if bay == LAST {
            assert_eq!(s.phase, Phase::Complete);
            break;
        }
        if bay == 3 {
            assert_eq!(s.phase, Phase::Refit(0));
            s.dispatch(Action::Add, 2.);
            s.dispatch(Action::Confirm, 3.);
            assert_eq!(s.run.reactor, 2);
        }
        assert_eq!(s.phase, Phase::Draft(None));
        s.dispatch(Action::Select(Hazard::Fuel), 4.);
        assert!(s.dispatch(Action::Confirm, 5.));
    }
}
