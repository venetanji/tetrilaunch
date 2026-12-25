// First-refit slice of level.ts → upgrades.ts → hazards.ts → run.ts.
// All rates are in the web game's units (pixels per 60 Hz reference step).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BayConfig {
    pub bay: u8,
    pub funds: i32,
    pub target: i32,
    pub cost: i32,
    pub seconds: u32,
    pub row: i32,
    pub fine: i32,
    pub open: f32,
    pub closed: f32,
    pub press_speed: f32,
    pub wind_max: f32,
    pub joint_stretch: f32,
}

fn notch_total(count: u8, mut first: i32, mut second: i32) -> i32 {
    let mut total = 0;
    for _ in 0..count {
        total += first;
        (first, second) = (second, first + second);
    }
    total
}

pub fn derive(bay: u8, reactor: u8, carry: i32, levy: u8, cut: u8) -> BayConfig {
    assert!((1..=4).contains(&bay) && reactor <= 3 && levy <= 3 && cut <= 3);
    let index = i32::from(bay - 1);
    let level = i32::from(reactor);
    BayConfig {
        bay,
        funds: 160 + 60 * level + if bay > 1 { carry } else { 0 },
        target: 1080 + 180 * index,
        cost: 20 + notch_total(levy, 1, 1),
        seconds: (180 - notch_total(cut, 1, 2)) as u32,
        row: 100 + 10 * index + 15 * level,
        fine: 1,
        open: 800.,
        closed: 960.,
        press_speed: 1.2 + 0.05 * index as f32,
        wind_max: if bay < 4 { 0. } else { 0.03 },
        joint_stretch: 2.2 * (1. + index as f32 / 9.),
    }
}

// The same unsigned-word operations as mods.ts mulberry32.
#[derive(Clone, Copy, Default)]
pub(super) struct Random(pub u32);
impl Random {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(self.0 | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4294967296.
    }
}

#[derive(Clone, Copy)]
pub(super) struct Bag {
    rng: Random,
    bag: [u8; 7],
    index: usize,
}
impl Bag {
    pub fn new(seed: u32, bay: u8) -> Self {
        Self {
            rng: Random(seed ^ 0x1c69b3f5 ^ u32::from(bay).wrapping_mul(0x9e3779b9)),
            bag: [0; 7],
            index: 7,
        }
    }

    pub fn draw(&mut self) -> u8 {
        if self.index == 7 {
            // Web's I O T L J S Z order, encoded in the native shape palette.
            self.bag = [0, 1, 2, 6, 5, 3, 4];
            for i in (1..7).rev() {
                let j = (self.rng.next() * (i + 1) as f64) as usize;
                self.bag.swap(i, j);
            }
            self.index = 0;
        }
        self.index += 1;
        self.bag[self.index - 1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Sim;

    #[test]
    fn stock_openers() {
        for (i, (target, row)) in [(1080, 115), (1260, 125), (1440, 135), (1620, 145)]
            .into_iter()
            .enumerate()
        {
            let cfg = derive(i as u8 + 1, 1, 0, 0, 0);
            let sim = Sim::from_config(140, &cfg);
            let scene = sim.scene();
            assert_eq!(
                (
                    scene.target,
                    scene.row_pay,
                    scene.funds,
                    scene.seconds,
                    scene.cost,
                    scene.charges
                ),
                (target, row, 220, 180, 20, [0; 2])
            );
            assert_eq!(cfg.target, target);
        }
    }

    #[test]
    fn seeded_deal_matches_cannon() {
        for (seed, bay, expected) in [
            (140, 1, "SJOLZITLTOIJZSSTJZOLILIZJTSO"),
            (140, 4, "ZSTIJLOIJLTSZOIOJLSZTLSTOJZI"),
            (1234, 3, "ZLOSITJISZJOTLJLTISZOLIJTOSZ"),
        ] {
            let mut bag = Bag::new(seed, bay);
            let actual: String = (0..28)
                .map(|_| b"IOTSZJL"[bag.draw() as usize] as char)
                .collect();
            assert_eq!(actual, expected);
        }
    }
}
