use crate::run::Run;

// Both active Tier 1 hazards are always dealt. The original game retires
// Target Rise from the offer pool, keeping it available in practice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Fuel,
    Time,
}

impl Hazard {
    pub fn apply(self, mut run: Run) -> Run {
        match self {
            Self::Fuel => run.levy += 1,
            Self::Time => run.cut += 1,
        }
        run
    }
}
#[test]
fn escalating_notches() {
    for (i, (extra, removed)) in [(1, 1), (2, 3), (4, 6)].into_iter().enumerate() {
        let mut run = Run::new(140);
        run.bay += i as u8 + 1;
        let mut fuel = run;
        let mut time = run;
        for _ in 0..=i {
            fuel = Hazard::Fuel.apply(fuel);
            time = Hazard::Time.apply(time);
        }
        assert_eq!(fuel.config().cost, 20 + extra);
        assert_eq!(time.config().seconds, 180 - removed);
    }
}
