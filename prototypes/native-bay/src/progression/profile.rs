// app/src/game/meta.ts and upgrades.ts. Marks count floors already claimed.
// Inventory ownership and the rack are distinct. Stowing never refunds budget.
use serde::{Deserialize, Serialize};

pub const SYSTEMS: [&str; 10] = [
    "Bay Extension",
    "Launcher Coils",
    "Press Hydraulics",
    "Loader Magazine",
    "Reactor Output",
    "Bond Emitter",
    "Demolition Rack",
    "Thaw Lance",
    "Impact Cushion",
    "Incinerator",
];
pub const IDS: [&str; 10] = [
    "bay",
    "launcher",
    "hydraulics",
    "magazine",
    "reactor",
    "bonds",
    "demolition",
    "thaw",
    "cushion",
    "incinerator",
];
pub const STOCK: [u8; 10] = [0, 0, 0, 0, 1, 0, 0, 0, 0, 0];
pub const PRICES: [i32; 10] = [50, 15, 50, 30, 15, 70, 70, 50, 50, 30];
pub const OPEN_AT: [u8; 10] = [2, 1, 2, 1, 1, 3, 2, 4, 7, 5];
pub const SLOT_COSTS: [i32; 6] = [50, 70, 100, 140, 180, 240];
pub const REACTOR: usize = 4;
pub const BONDS: usize = 5;
pub const THAW: usize = 7;
pub const MILESTONE: i32 = 15;
pub const SYSTEM_DETAIL: [&str; 10] = [
    "Add two open columns and raise both congestion thresholds by four cells per rung.",
    "Each rung adds 6% launch speed and cancels 20% of the wind.",
    "Each rung speeds up the press by 8% and adds 60% settling assistance.",
    "Shorten reloads by 15% per rung before congestion.",
    "Each rung adds $60 starting funds and $15 per row.",
    "One Bond Breaker per rung for the run. Rungs II and III weaken S and Z seams by 30% and 50%.",
    "Two charges per rung per bay. Rung III adds a larger blast, more salvage and a charge every four lines.",
    "Three Thaw Lance charges per rung. The magazine lasts the entire run on Skydeck.",
    "Cushion volatile impacts in the last 4, 6 or 8 columns by raising the trigger speed 15%, 30% or 40%.",
    "Return 25%, 50% or 75% of eligible losses in the flue.",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Profile {
    pub mark: u8,
    pub licence: u8,
    // Previously paid stamps count toward the first three permanent rewards.
    #[serde(alias = "tier_contracts")]
    pub milestones: u8,
    pub tier_run_done: bool,
    pub salvage: i32,
    pub claimed_contracts: Vec<String>,
    pub sealed_marks: Vec<u8>,
    pub unlocks: Vec<String>,
    pub loadout: [u8; 10],
    pub stowed: [bool; 10],
    pub slots: u8,
    pub runs: u32,
    pub best_bay: u8,
    pub drill_seen: [bool; 10],
    pub seal_break_seen: bool,
    // store.ts migrates old profiles to the current mark. A missing mark
    // therefore means no outstanding ladder ride, even for a veteran pilot.
    pub celebrated_mark: Option<u8>,
    pub skydeck_celebrated: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            mark: 0,
            licence: 0,
            milestones: 0,
            tier_run_done: false,
            salvage: 0,
            claimed_contracts: vec![],
            sealed_marks: vec![],
            unlocks: vec![],
            loadout: STOCK,
            stowed: [false; 10],
            slots: 4,
            runs: 0,
            best_bay: 0,
            drill_seen: [false; 10],
            seal_break_seen: false,
            celebrated_mark: None,
            skydeck_celebrated: false,
        }
    }
}
impl Profile {
    pub fn valid(&self) -> bool {
        self.mark <= 10
            && self.licence <= 10
            && self.best_bay <= 10
            && self.milestones <= 3
            && (4..=10).contains(&self.slots)
            && self.salvage >= 0
            && self.loadout[REACTOR] >= 1
            && self
                .sealed_marks
                .iter()
                .enumerate()
                .all(|(i, m)| (1..=self.tier()).contains(m) && !self.sealed_marks[..i].contains(m))
            && self
                .loadout
                .iter()
                .enumerate()
                .all(|(i, &t)| t <= 2 && (t > 0 || !self.stowed[i]))
            && self.count() <= self.slots
            && self.cost() <= self.budget()
    }
    pub fn tier(&self) -> u8 {
        self.mark.saturating_add(1).min(10)
    }
    pub fn ready(&self) -> bool {
        self.mark < 10 && self.tier_run_done
    }
    pub fn skydeck_open(&self) -> bool {
        self.mark >= 10 && (1..=10).all(|t| self.sealed_marks.contains(&t))
    }
    pub fn rig_started(&self) -> bool {
        self.loadout.iter().zip(STOCK).any(|(&t, s)| t > s)
    }
    pub fn has(&self, id: &str) -> bool {
        self.unlocks.iter().any(|x| x == id)
    }
    pub fn mounted(&self) -> [u8; 10] {
        if !self.valid() {
            return STOCK;
        }
        std::array::from_fn(|i| if self.stowed[i] { 0 } else { self.loadout[i] })
    }
    pub fn count(&self) -> u8 {
        self.loadout
            .iter()
            .zip(self.stowed)
            .filter(|(t, s)| **t > 0 && !s)
            .count() as u8
    }
    pub fn budget(&self) -> i32 {
        i32::from(self.tier()) * 110
    }
    pub fn cost(&self) -> i32 {
        self.loadout
            .iter()
            .map(|t| [0, 20, 55, 110][usize::from((*t).min(3))])
            .sum()
    }
    pub(super) fn install_gate(&self, i: usize) -> Option<String> {
        if i >= 10 || (self.licence < 10 && (self.licence < 4 || i != REACTOR)) {
            return Some("Finish the school basics".into());
        }
        if self.tier() < OPEN_AT[i] {
            return Some(format!("Opens at Tier {}", OPEN_AT[i]));
        }
        if self.loadout[i] >= 2 {
            return Some("Rung III is available only at refit stops.".into());
        }
        if self.cost() + [20, 35][self.loadout[i] as usize] > self.budget() {
            return Some("Exceeds this tier's build budget.".into());
        }
        None
    }
    pub fn gate(&self, i: usize) -> Option<String> {
        if let Some(reason) = self.install_gate(i) {
            return Some(reason);
        }
        if self.salvage < PRICES[i] {
            return Some(format!("Earn {} more salvage.", PRICES[i] - self.salvage));
        }
        None
    }
    pub fn buy(&mut self, i: usize) -> bool {
        if self.gate(i).is_some() {
            return false;
        }
        if self.loadout[i] == 0 {
            self.stowed[i] = self.count() >= self.slots;
        }
        self.salvage -= PRICES[i];
        self.loadout[i] += 1;
        true
    }
    pub fn mount(&mut self, i: usize) -> bool {
        if self.licence < 10
            || i >= 10
            || self.loadout[i] == 0
            || (self.stowed[i] && self.count() >= self.slots)
        {
            return false;
        }
        self.stowed[i] = !self.stowed[i];
        true
    }
    pub fn slot_price(&self) -> Option<i32> {
        SLOT_COSTS.get(self.slots.checked_sub(4)? as usize).copied()
    }
    pub fn buy_slot(&mut self) -> bool {
        let Some(price) = self.slot_price() else {
            return false;
        };
        if self.licence < 10 || self.salvage < price {
            return false;
        }
        self.salvage -= price;
        self.slots += 1;
        true
    }
    pub fn claim(&mut self) -> bool {
        if !self.ready() {
            return false;
        }
        // Old saves may have won the run before completing their contracts.
        self.milestone(self.tier(), 9);
        self.celebrated_mark = Some(self.mark);
        self.mark += 1;
        self.tier_run_done = false;
        self.milestones = 0;
        true
    }
    pub fn milestone(&mut self, tier: u8, bay: u8) -> i32 {
        if tier != self.tier() || !matches!(bay, 3 | 6 | 9) {
            return 0;
        }
        let due = (bay / 3).saturating_sub(self.milestones);
        self.milestones += due;
        let earned = i32::from(due) * MILESTONE;
        self.salvage = self.salvage.saturating_add(earned);
        earned
    }
    // Lesson four advances Tier 1's first installment. A legacy pupil
    // midway through school can still afford the mandatory Reactor.
    pub fn school_grant(&mut self) -> i32 {
        if !(4..10).contains(&self.licence) || self.rig_started() {
            return 0;
        }
        let grant = self.milestone(1, 3);
        let shortfall = (PRICES[REACTOR] - self.salvage).max(0);
        self.salvage += shortfall;
        grant + shortfall
    }
    pub fn record_puzzle(&mut self, id: &str) {
        if !self.claimed_contracts.iter().any(|a| a == id) {
            self.claimed_contracts.push(id.to_owned());
        }
    }
    pub fn record_run(&mut self, mark: u8, bay: u8, won: bool, restarts: u32, filed: bool) -> i32 {
        if !filed {
            self.runs = self.runs.saturating_add(1);
        }
        self.best_bay = self.best_bay.max(bay);
        if won && restarts == 0 && !self.sealed_marks.contains(&mark) {
            self.sealed_marks.push(mark);
        }
        let qualifies = won && mark == self.tier() && !self.tier_run_done;
        if !qualifies {
            return 0;
        }
        let paid = self.milestone(mark, 9) + MILESTONE;
        self.salvage = self.salvage.saturating_add(MILESTONE);
        if self.mark == 10 {
            self.milestones = 0;
        } else {
            self.tier_run_done = true;
        }
        paid
    }
}
