use crate::run::Run;

const COST: [u32; 2] = [35, 55];

pub fn next_price(reactor: u8) -> Option<u32> {
    COST.get(usize::from(reactor.checked_sub(1)?)).copied()
}

// Tier 1's yard sells only Reactor rungs. A rig at zero is not mounted.
pub fn quote_refit(mut run: Run, add: u8) -> Option<Run> {
    let start = usize::from(run.reactor.checked_sub(1)?);
    let total = COST.get(start..start + usize::from(add))?.iter().sum();
    run.scrap = run.scrap.checked_sub(total)?;
    run.reactor += add;
    Some(run)
}
#[test]
fn reject_invalid_orders() {
    let mut run = Run::new(140);
    run.scrap = 89;
    assert!(quote_refit(run, 2).is_none());
    assert_eq!(next_price(2), Some(55));
    assert_eq!(next_price(3), None);
    assert_eq!(quote_refit(run, 0), Some(run));
    assert_eq!(quote_refit(run, 1).unwrap().scrap, 54);
    for tier in [0, 3] {
        run.reactor = tier;
        assert!(quote_refit(run, 1).is_none());
    }
}
