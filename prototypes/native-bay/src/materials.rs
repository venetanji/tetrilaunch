// belt.ts and cannon.ts. The shape and wind RNGs must never consume these rolls.
use crate::{campaign::Level, rules::Random};

#[derive(Clone)]
pub struct MaterialBelt {
    rng: Random,
    weights: [f64; 8],
    total: f64,
    spaced: bool,
    credit: f64,
    cooling: u8,
}

const ORDER: [usize; 6] = [4, 3, 1, 2, 5, 6];
const CEILING: f64 = 1. / 3.;
impl MaterialBelt {
    pub fn new(seed: u32, level: &Level) -> Self {
        let stated: f64 = ORDER.iter().map(|&i| level.material_mix[i]).sum();
        let weights = level
            .material_mix
            .map(|w| w * (4. / f64::from(level.piece_size)));
        Self {
            rng: Random(seed ^ 0x2f9a1b3d ^ u32::from(level.id).wrapping_mul(0xc2b2ae35)),
            weights,
            total: ORDER.iter().map(|&i| weights[i]).sum(),
            spaced: stated <= CEILING + 1e-9,
            credit: 0.,
            cooling: 0,
        }
    }
    pub fn draw(&mut self) -> u8 {
        let gate = self.rng.next();
        let pick = self.rng.next();
        let target = if self.spaced {
            self.credit = (self.credit + self.total.min(CEILING)).min(1.);
            if self.cooling > 0 {
                self.cooling -= 1;
                return 0;
            }
            if gate >= self.credit {
                return 0;
            }
            self.credit -= 1.;
            self.cooling = 2;
            pick * self.total
        } else {
            gate
        };
        let mut end = 0.;
        for i in ORDER {
            end += self.weights[i];
            if target < end {
                return i as u8;
            }
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shipment_streams_match_original_cannon() {
        // Cannon(makeBaseLevel(4,6),140) with the mix below. Each next
        // symbol is read before markShot, including the first two previews.
        for (piece_size, expected) in [
            (2, "003004005003005002003005004002005003002003003002"),
            (4, "000020010050030000060000300002005000030003000002"),
            (5, "000020005000030002000200000002000300000030000002"),
        ] {
            let mut belt = MaterialBelt::new(
                140,
                &Level {
                    id: 5,
                    piece_size,
                    material_mix: [0., 0.03, 0.05, 0.08, 0.02, 0.025, 0.03, 0.],
                    ..Default::default()
                },
            );
            let actual: String = (0..48).map(|_| char::from(b'0' + belt.draw())).collect();
            assert_eq!(actual, expected);
        }
    }
    #[test]
    fn forced_material_drill_bypasses_gap() {
        let mut cfg = Level::default();
        cfg.material_mix[2] = 1.;
        let mut belt = MaterialBelt::new(7, &cfg);
        assert!((0..100).all(|_| belt.draw() == 2));
    }
    #[test]
    fn first_material_draft_fills_bay_two_and_respects_spacing() {
        use crate::progression::{level_for_run, Run};
        for (tier, axis, material) in [(1, 6, 1), (3, 5, 3)] {
            let mut run = Run::new(140, tier, [0; 10], 0);
            run.bay = 2;
            run.hazards[axis] = 1;
            let level = level_for_run(&run);
            let mut by_shot = [0u32; 15];
            for seed in 0..10_000 {
                let mut belt = MaterialBelt::new(seed, &level);
                let first = (0..15).find(|_| belt.draw() == material).unwrap();
                by_shot[first] += 1;
                assert_eq!([belt.draw(), belt.draw()], [0, 0]);
            }
            // A 7% notch starts with a 7% chance on the first draw. Credit
            // builds until the first shipment and can never wait past 15.
            assert_eq!(
                by_shot,
                [671, 1312, 1710, 1753, 1608, 1230, 850, 479, 242, 106, 27, 12, 0, 0, 0]
            );
        }
    }
}
