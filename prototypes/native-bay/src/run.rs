use crate::rules::{self, BayConfig};

pub const BAYS: [&str; 4] = ["LAUNCH BAY", "CARGO DOCK", "FREIGHT YARD", "ASSEMBLY LINE"];
pub const LAST: u8 = BAYS.len() as u8;
pub const PER_LINE: u32 = 2;
const BAY_BONUS: u32 = 10;
const CARRY_CAP: i32 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub seed: u32,
    pub bay: u8,
    pub reactor: u8,
    pub levy: u8,
    pub cut: u8,
    pub carry: i32,
    pub scrap: u32,
    pub lines: u32,
}
impl Run {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            bay: 1,
            reactor: 1,
            levy: 0,
            cut: 0,
            carry: 0,
            scrap: 0,
            lines: 0,
        }
    }
    pub fn config(self) -> BayConfig {
        rules::derive(self.bay, self.reactor, self.carry, self.levy, self.cut)
    }
    pub fn name(self) -> &'static str {
        BAYS[self.bay as usize - 1]
    }

    pub fn settle(&mut self, funds: i32, lines: u32) -> Receipt {
        let target = self.config().target;
        let earned = lines * PER_LINE + BAY_BONUS;
        let receipt = Receipt {
            bay: self.bay,
            lines,
            earned,
            funds,
            target,
        };
        self.lines += lines;
        self.carry = (funds - target).clamp(0, CARRY_CAP);
        self.scrap += earned;
        self.bay = (self.bay + 1).min(LAST);
        receipt
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub bay: u8,
    pub lines: u32,
    pub earned: u32,
    pub funds: i32,
    pub target: i32,
}
