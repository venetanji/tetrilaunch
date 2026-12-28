#[path = "lobby.rs"]
mod lobby;
pub use lobby::{Hub, Layout};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LessonGoal {
    AtOnce { lines: u32 },
    Grade { grade: String, count: u32 },
    Combo { to: u32 },
    TimedStreak { to: u32 },
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LandingCell {
    pub col: i32,
    pub row: i32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PileTier {
    pub cubes: usize,
    pub cost_mult: f32,
    pub clock_sec: u32,
    pub reload_mult: f32,
    pub pay_mult: f32,
}

// Corresponds to level.ts. Piece IDs use the native I O T S Z J L indices.
// Materials align with model::FINISHES. Size is the physical cell count.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Level {
    pub id: u8,
    pub name: String,
    pub mark: u8,
    pub gravity: f32,
    pub compactor_speed: f32,
    pub compactor_open_cells: u8,
    pub compactor_min_line_cells: u8,
    pub compactor_width: f32,
    pub compactor_height_frac: f32,
    pub joint_break_stretch: f32,
    pub joint_stiffness: f32,
    pub score_per_line: i32,
    pub penalty_per_lost_piece: i32,
    pub target_score: i32,
    pub starting_funds: i32,
    pub launch_cost: i32,
    pub piece_sequence: Option<Vec<u8>>,
    pub piece_queue: Option<Vec<u8>>,
    pub standing_wall: Vec<u8>,
    pub standing_wall_material: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fit_room: Option<usize>,
    pub hide_next_preview: bool,
    pub cooldown_ms: u32,
    pub time_limit_sec: u32,
    #[serde(skip)]
    pub song_ticks: u32,
    pub piece_size: u8,
    pub material_mix: [f64; 8],
    pub bomb_charges: u8,
    pub salvage_per_cube: i32,
    pub bomb_blast_mult: f32,
    pub volatile_trigger_mult: f32,
    pub cushion_cells: u8,
    pub cushion_mult: f32,
    pub incinerator_relief: f32,
    pub slag_bounty: i32,
    pub volatile_loss: i32,
    pub bomb_resupply_lines: u32,
    pub wind_max: f32,
    pub wind_gust: f32,
    pub wind_lock: Option<f32>,
    pub launch_power: f32,
    pub wind_assist: f32,
    pub settle_assist: f32,
    pub scrap_per_line: u32,
    pub scrap_per_bay: u32,
    pub auto_launch_ms: u32,
    pub launch_budget: u32,
    pub objective_lines: u32,
    pub lesson_goal: Option<LessonGoal>,
    pub landing_target: Option<Vec<LandingCell>>,
    pub board_resets: bool,
    pub board_reset_attempts: u32,
    pub board_reset_strokes: u32,
    pub grade_callout: bool,
    pub thaw_charges: u8,
    pub bond_breaker_charges: u8,
    pub pile_tiers: Vec<PileTier>,
    pub pile_allowance: i32,
    pub weak_bond_types: Vec<u8>,
    pub weak_bond_mult: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Bay {
    // The first lessons use stock machinery. Drills loan a
    // specific build, even when the pilot owns different equipment.
    pub rig: [u8; 10],
    pub level: Level,
    pub seed: u32,
    pub title: String,
    pub objective: String,
    pub track: usize,
    pub mode: String,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Report {
    pub won: bool,
    pub funds: i32,
    pub lines: u32,
    pub bonus_lines: u32,
    pub scrap: u32,
    pub charges: [u8; 3],
    pub grades: [u32; 4],
    pub salvaged: i32,
    pub volatile_loss: i32,
    pub incinerated: i32,
    pub full_chain: bool,
    pub congested: bool,
    pub shots: u32,
    pub lost: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct Payout {
    pub carry: i32,
    pub earned: u32,
    pub balance: i32,
}

#[derive(Default, Clone, Debug)]
pub struct Menu {
    pub payout: Option<Payout>,
    pub layout: Layout,
    pub pad: Option<PadStyle>,
    pub flight: Option<u8>,
    pub medal: Option<&'static str>,
    pub title: String,
    pub subtitle: String,
    pub info: String,
    pub back: String,
    pub items: Vec<Choice>,
}
#[derive(Default, Clone, Debug)]
pub struct Choice {
    pub binding: Option<Binding>,
    pub bounds: Option<[f32; 4]>,
    pub label: String,
    pub detail: String,
    pub disabled: bool,
    pub selected: bool,
    pub action: String,
}
impl Menu {
    pub fn is_draft(&self) -> bool {
        matches!(self.items.as_slice(), [a,b,go] if a.action.starts_with("run:pick:") && b.action.starts_with("run:pick:") && go.action == "run:launch")
    }
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Default::default()
        }
    }
    pub fn payout(mut self, carry: i32, earned: u32, balance: i32) -> Self {
        self.payout = Some(Payout {
            carry,
            earned,
            balance,
        });
        self
    }
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = text.into();
        self
    }
    pub fn info(mut self, text: impl Into<String>) -> Self {
        self.info = text.into();
        self
    }
    pub fn back(mut self, action: impl Into<String>) -> Self {
        self.back = action.into();
        self
    }
    pub fn item(mut self, item: Choice) -> Self {
        self.items.push(item);
        self
    }
}
impl Choice {
    pub fn new(label: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            action: action.into(),
            ..Default::default()
        }
    }
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = text.into();
        self
    }
    pub fn disabled(mut self, b: bool) -> Self {
        self.disabled = b;
        self
    }
    pub fn selected(mut self, b: bool) -> Self {
        self.selected = b;
        self
    }
}

impl Default for Level {
    fn default() -> Self {
        Self {
            id: 1,
            mark: 1,
            name: "Launch Bay".into(),
            gravity: 1.,
            compactor_speed: 1.2,
            compactor_open_cells: 12,
            compactor_min_line_cells: 8,
            compactor_width: 26.,
            compactor_height_frac: 0.5,
            joint_break_stretch: 2.2,
            joint_stiffness: 0.9,
            score_per_line: 100,
            penalty_per_lost_piece: 1,
            target_score: 1080,
            starting_funds: 160,
            launch_cost: 20,
            piece_sequence: None,
            piece_queue: None,
            standing_wall: vec![],
            standing_wall_material: 0,
            fit_room: None,
            hide_next_preview: false,
            cooldown_ms: 1350,
            time_limit_sec: 180,
            song_ticks: 0,
            piece_size: 4,
            material_mix: [0.; 8],
            bomb_charges: 0,
            salvage_per_cube: 8,
            bomb_blast_mult: 1.,
            volatile_trigger_mult: 1.,
            cushion_cells: 0,
            cushion_mult: 1.,
            incinerator_relief: 0.,
            slag_bounty: 20,
            volatile_loss: 0,
            bomb_resupply_lines: 0,
            wind_max: 0.,
            wind_gust: 0.,
            wind_lock: None,
            launch_power: 1.,
            wind_assist: 0.,
            settle_assist: 1.,
            scrap_per_line: 2,
            scrap_per_bay: 10,
            auto_launch_ms: 0,
            launch_budget: 0,
            objective_lines: 0,
            lesson_goal: None,
            landing_target: None,
            board_resets: false,
            board_reset_attempts: 1,
            board_reset_strokes: 1,
            grade_callout: true,
            thaw_charges: 0,
            bond_breaker_charges: 0,
            pile_tiers: vec![
                PileTier {
                    cubes: 32,
                    cost_mult: 1.25,
                    clock_sec: 0,
                    reload_mult: 1.5,
                    pay_mult: 0.75,
                },
                PileTier {
                    cubes: 48,
                    cost_mult: 2.,
                    clock_sec: 0,
                    reload_mult: 2.,
                    pay_mult: 0.5,
                },
            ],
            pile_allowance: 0,
            weak_bond_types: vec![],
            weak_bond_mult: 1.,
        }
    }
}

use crate::{
    missions,
    progression::{self, Profile, Run},
};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct Hud {
    pub fit_room: Option<usize>,
    pub left_rail: bool,
    pub banner: String,
    pub bay: Option<u8>,
    pub wind_max: f32,
    pub stabilized: bool,
    pub goal_label: &'static str,
    pub title: String,
    pub objective: String,
    pub rig: [u8; 10],
    pub hazards: [u8; 11],
    pub reserve: i32,
    pub limit: usize,
    pub complete: bool,
    pub refit: bool,
    pub bindings: [Binding; 12],
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Record {
    mode: String,
    value: i32,
    details: String,
    day: String,
}

const BOARDS: [(&str, bool); 4] = [
    ("Deep Run", false),
    ("Tier S", false),
    ("Skydeck", true),
    ("Skydeck", false),
];
pub const LABELS: [&str; 12] = [
    "Fire",
    "Rotate left",
    "Rotate right",
    "Aim up",
    "Aim down",
    "More power",
    "Less power",
    "Bond Breaker",
    "Demolition",
    "Thaw Lance",
    "Autoloader",
    "Pause",
];
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub haptics: bool,
    pub sound: bool,
    pub music: bool,
    pub fx: bool,
    pub left_rail: bool,
    pub wheel_rotates: bool,
    pub stick_assist: bool,
    pub stick_sling: bool,
    pub keys: [String; 12],
    pub pads: [u8; 12],
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            haptics: true,
            sound: true,
            music: true,
            fx: true,
            left_rail: false,
            wheel_rotates: false,
            stick_assist: true,
            stick_sling: false,
            keys: [
                "Space", "KeyQ", "KeyE", "KeyW", "KeyS", "KeyD", "KeyA", "KeyB", "KeyX", "KeyC",
                "KeyF", "KeyP",
            ]
            .map(String::from),
            pads: [0, 4, 5, 12, 13, 15, 14, 2, 3, 6, 7, 9],
        }
    }
}
pub fn key_label(s: &str) -> &str {
    s.strip_prefix("Key")
        .or_else(|| s.strip_prefix("Digit"))
        .unwrap_or(s)
}

#[derive(Default)]
pub struct Career {
    pub(crate) store: crate::store::Store,
    pub profile: Profile,
    pub run: Option<Run>,
    pub tier: u8,
    pub day: String,
    pub progress: progression::Progress,
    pub(crate) checkpoint: Option<progression::Checkpoint>,
    pub missions: missions::Missions,
    pub menu: Option<Menu>,
    pub focus: usize,
    pub bay: Option<Bay>,
    pub report: Option<Report>,
    pub practice: bool,
    pub song_run: bool,
    pub start_pending: bool,
    pub dirty: bool,
    pub quit: bool,
    pub paused: bool,
    pub settings: Settings,
    pub feedback: Option<crate::haptics::Pulse>,
    // A connected pad still has bindings and haptics when the mouse is in use.
    pub pad_style: Option<PadStyle>,
    pub keyboard_hints: bool,
    pub capture: Option<(bool, usize)>,
    pub slot: usize,
    pub switch: Option<usize>,
    pub records: Vec<Record>,
    pub awards: Vec<String>,
    pub tier_s: bool,
    pub serial: u64,
    pub seed_word: u32,
    beacon: Option<(Instant, u8)>,
}

pub fn day_at(seconds: u64) -> String {
    // Gregorian civil date from UTC epoch days, with March as month zero.
    let z = seconds / 86400 + 719468;
    let era = z / 146097;
    let day = z % 146097;
    let y = (day - day / 1460 + day / 36524 - day / 146096) / 365;
    let d = day - (365 * y + y / 4 - y / 100);
    let m = (5 * d + 2) / 153;
    let dom = d - (153 * m + 2) / 5 + 1;
    let month = (m + 2) % 12 + 1;
    let year = era * 400 + y + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{dom:02}")
}
pub fn today() -> String {
    day_at(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    )
}

impl Career {
    pub fn seed(&mut self) -> u32 {
        let s = self.seed_word;
        self.seed_word = s.wrapping_add(0x9e3779b9);
        s
    }
    pub fn show(&mut self, menu: Menu) {
        let old = self
            .menu
            .as_ref()
            .filter(|m| m.title == menu.title)
            .and_then(|m| m.items.get(self.focus));
        self.focus = old
            .and_then(|o| {
                menu.items
                    .iter()
                    .position(|i| i.action == o.action && i.label == o.label)
                    .or_else(|| menu.items.iter().position(|i| i.action == o.action))
            })
            .or_else(|| menu.items.iter().position(|i| !i.disabled))
            .unwrap_or(0);
        self.menu = Some(menu);
        self.serial += 1;
    }
    pub fn award(&mut self, id: &str) {
        if !self.awards.iter().any(|a| a == id) {
            self.awards.push(id.to_owned());
            self.dirty = true;
        }
    }
    pub fn save(&mut self) {
        self.dirty = true;
        for tier in 1..=self.profile.tier() {
            self.award(&format!("TIER_{tier}_UNLOCKED"));
        }
        let owned = self.profile.loadout.iter().filter(|&&t| t > 0).count();
        if owned >= 5 {
            self.award("SYSTEMS_HALF");
        }
        if owned == 10 {
            self.award("SYSTEMS_ALL");
        }
        if self.profile.skydeck_open() {
            self.award("SKYDECK_OPEN");
        }
    }
    pub fn score(&mut self, mode: &str, value: i32, details: &str) {
        self.records.push(Record {
            mode: mode.into(),
            value,
            details: details.into(),
            day: self.day.clone(),
        });
        self.records.sort_by_key(|e| std::cmp::Reverse(e.value));
        // A high Tier S score cannot evict the best ladder or daily run.
        let mut rank = 0;
        self.records.retain(|r| {
            if r.mode == mode && (mode != "Skydeck" || r.day == self.day) {
                rank += 1;
                rank <= 100
            } else {
                true
            }
        });
        self.save();
    }
    pub fn start(&mut self, bay: Bay) {
        self.bay = Some(bay);
        self.report = None;
        self.start_pending = true;
        self.resume();
    }
    pub fn resume(&mut self) {
        self.paused = false;
        self.menu = None;
        self.serial += 1;
    }
    pub fn pause(&mut self) {
        let Some(bay) = &self.bay else { return };
        if self.report.is_some() {
            return;
        }
        self.paused = true;
        let run = bay.mode == "run";
        let single = self
            .run
            .as_ref()
            .is_some_and(|r| !r.sandbox && r.skydeck.is_none() && r.bay == 1);
        let blocked = self.run.as_ref().is_some_and(|r| r.skydeck.is_some());
        // Keep the full equipment and risk names available without crowding
        // the live rack, including for players without a hover cursor.
        let describe = |names: &[&str], levels: &[u8]| {
            names
                .iter()
                .zip(levels)
                .filter(|(_, n)| **n != 0)
                .map(|(name, n)| format!("{name} {n}"))
                .collect::<Vec<_>>()
                .join(" / ")
        };
        let mut detail = describe(&progression::SYSTEMS, &bay.rig);
        if let Some(r) = &self.run {
            let risks = describe(&progression::HAZARDS, &r.hazards);
            if !risks.is_empty() {
                if !detail.is_empty() {
                    detail.push('\n');
                }
                detail.push_str(&risks);
            }
        }
        let menu = Menu::new("Paused")
            .subtitle(&bay.title)
            .info(&bay.objective)
            .back("resume")
            .item(Choice::new("Resume", "resume").detail(detail))
            .item(
                Choice::new(
                    if single { "Restart run" } else { "Retry bay" },
                    if run { "run:retry" } else { "mission:retry" },
                )
                .disabled(blocked)
                .detail(if blocked {
                    "Skydeck allows one attempt."
                } else if run {
                    "Restarting a later bay breaks the seal."
                } else {
                    "Try this job again."
                }),
            )
            .item(Choice::new("Field guide", "mission:pause-guide"))
            .item(Choice::new("Settings and controls", "controls"))
            .item(Choice::new(
                if run { "Leave run" } else { "Leave bay" },
                if run { "run:quit" } else { "mission:quit" },
            ));
        self.show(menu);
    }
    pub fn finish(&mut self, r: Report) {
        if self.report.is_some() || self.bay.is_none() {
            return;
        }
        self.report = Some(r);
        self.paused = false;
        if self.bay.as_ref().is_some_and(|b| b.mode == "run") {
            progression::finish(self, r);
            self.checkpoint_run();
        } else {
            missions::finish(self, r);
        }
    }
    pub fn setup(&mut self) {
        missions::action(self, "mission:practice");
    }
    pub fn drill(&mut self, id: &str) {
        missions::action(self, &format!("mission:drill:{id}"));
    }
    // Only explicit menu activations get a tap. Automatic page refreshes
    // and restoring a career also call action(), but must stay silent.
    pub fn activate(&mut self, id: &str) {
        use crate::haptics::Pulse;
        let salvage = self.profile.salvage;
        let secret = self.tier_s;
        self.feedback = Some(Pulse::Tap);
        self.action(id);
        if self.profile.salvage < salvage || secret != self.tier_s {
            self.feedback = Some(Pulse::Success);
        }
    }

    pub fn action(&mut self, id: &str) {
        if id.starts_with("store:") {
            if crate::MOBILE || !self.store.full {
                self.store_action(id);
            }
            return;
        }
        if !self.store.full
            && ((id == "run:claim" && self.profile.tier() >= crate::store::TRIAL)
                || (matches!(id, "run:deep" | "run:fresh") && self.tier > crate::store::TRIAL)
                || (id == "run:recover"
                    && self
                        .checkpoint
                        .as_ref()
                        .is_some_and(|s| s.tier() > crate::store::TRIAL))
                || matches!(id, "mission:daily" | "mission:skydeck")
                || (matches!(
                    id,
                    "run:launch" | "run:restart" | "run:retry" | "run:accept"
                ) && self.run.is_some_and(|r| r.mark > crate::store::TRIAL)))
        {
            self.offer_game("home");
            return;
        }
        if id.starts_with("run:") {
            if self.checkpoint_action(id) || progression::action(self, id) {
                self.checkpoint_run();
            }
            return;
        }
        if id.starts_with("mission:") {
            missions::action(self, id);
            return;
        }
        if let Some(t) = id.strip_prefix("floor:").and_then(|n| n.parse().ok()) {
            return self.hub(t);
        }
        match id {
            "front" => self.front(),
            "play" => self.play(),
            "home" => self.home(),
            "skip" => {
                if self.profile.licence == 0 {
                    self.profile.licence = 10;
                    self.save();
                }
                self.home();
            }
            "pause" => self.pause(),
            "resume" => self.resume(),
            "exit" => self.show(
                Menu::new("End shift?")
                    .back("front")
                    .item(Choice::new("Return to menu", "front"))
                    .item(Choice::new("Quit game", "quit")),
            ),
            "quit" => self.quit = true,
            "profiles" => {
                let mut m = Menu::new("Pilot profiles")
                    .back("controls")
                    .info("Choose a local pilot. Switching saves the current career.");
                for i in 0..3 {
                    m = m.item(
                        Choice::new(format!("Pilot {}", i + 1), format!("load:{i}"))
                            .selected(i == self.slot),
                    );
                }
                self.show(m);
            }
            "records" => {
                let mut m = Menu::new("Local records")
                    .back("home")
                    .subtitle(format!(
                        "{} runs    {} achievements",
                        self.profile.runs,
                        self.awards.len()
                    ))
                    .item(Choice::new("Achievements", "awards"));
                for (idx, (mode, daily)) in BOARDS.iter().enumerate() {
                    let best = self
                        .records
                        .iter()
                        .find(|r| &r.mode == mode && (!daily || r.day == self.day));
                    let title = if *daily {
                        format!("{mode}   {}", self.day)
                    } else {
                        mode.to_string()
                    };
                    m = m.item(
                        Choice::new(title, format!("board:{idx}"))
                            .detail(best.map_or_else(
                                || "No runs recorded yet.".into(),
                                |r| format!("Best {}    {}    {}", r.value, r.day, r.details),
                            ))
                            .disabled(best.is_none()),
                    );
                }
                self.show(m);
            }
            _ if id.starts_with("board:") => {
                let Some(&(mode, daily)) =
                    id[6..].parse::<usize>().ok().and_then(|i| BOARDS.get(i))
                else {
                    return;
                };
                let mut m = Menu::new(mode).back("records").subtitle(if daily {
                    self.day.as_str()
                } else {
                    "All time"
                });
                for (index, r) in self
                    .records
                    .iter()
                    .filter(|r| r.mode == mode && (!daily || r.day == self.day))
                    .enumerate()
                {
                    m = m.item(
                        Choice::new(format!("{}    {}    {}", index + 1, r.value, r.day), id)
                            .detail(&r.details),
                    );
                }
                self.show(m);
            }
            "awards" => {
                let catalog: Vec<serde_json::Value> = serde_json::from_str(include_str!(
                    "../../../store/steam/achievements/catalog.json"
                ))
                .unwrap();
                let mut m = Menu::new("Achievements").back("records");
                for a in catalog {
                    let earned = self
                        .awards
                        .iter()
                        .any(|i| i == a["apiName"].as_str().unwrap());
                    let hidden = !earned && a["hidden"] == true;
                    m = m.item(
                        Choice::new(
                            if hidden {
                                "Secret"
                            } else {
                                a["name"].as_str().unwrap()
                            },
                            "awards",
                        )
                        .selected(earned)
                        .detail(if hidden {
                            "Keep exploring the yard."
                        } else {
                            a["description"].as_str().unwrap()
                        }),
                    );
                }
                self.show(m);
            }
            "beacon"
                if self
                    .menu
                    .as_ref()
                    .is_some_and(|m| matches!(m.layout, Layout::Tower(_))) =>
            {
                let n = self
                    .beacon
                    .filter(|(t, _)| t.elapsed().as_millis() <= 1400)
                    .map_or(1, |(_, n)| n + 1);
                self.beacon = Some((Instant::now(), n));
                if n == 9 {
                    self.beacon = None;
                    self.tier_s = !self.tier_s;
                    self.award("SECRET_TIER_S");
                    self.save();
                    if self.tier_s {
                        self.hub(12);
                    } else {
                        self.home();
                    }
                }
            }
            "controls" => self.controls(),
            "keys" | "pads" => self.bindings(id == "pads"),
            "reset-keys" => {
                self.settings.keys = Settings::default().keys;
                self.save();
                self.bindings(false);
            }
            "reset-pads" => {
                self.settings.pads = Settings::default().pads;
                self.save();
                self.bindings(true);
            }
            _ if id.starts_with("load:") => {
                self.switch = id[5..].parse::<usize>().ok().filter(|i| *i < 3)
            }
            _ if id.starts_with("bind:") => {
                let index = id[7..].parse::<usize>().unwrap();
                self.capture = Some((id.as_bytes()[5] == b'p', index));
                if let Some(m) = &mut self.menu {
                    m.info = format!(
                        "Press the new control for {}. {} cancels.",
                        LABELS[index],
                        if crate::MOBILE { "A tap" } else { "Escape" }
                    );
                }
            }
            _ if id.starts_with("toggle:") => {
                let s = &mut self.settings;
                let option = match &id[7..] {
                    "haptics" => &mut s.haptics,
                    "sound" => &mut s.sound,
                    "music" => &mut s.music,
                    "fx" => &mut s.fx,
                    "left-rail" => &mut s.left_rail,
                    "wheel" => &mut s.wheel_rotates,
                    "assist" => &mut s.stick_assist,
                    "sling" => &mut s.stick_sling,
                    _ => return,
                };
                *option = !*option;
                self.save();
                self.controls();
            }
            _ => {}
        }
    }
    fn controls(&mut self) {
        let s = &self.settings;
        let mut m=Menu::new("Settings and controls").back(if self.paused{"pause"}else{"front"})
            .info("Move the target with the left stick. Release to hold. Use the D-pad to trim angle and power. Stick pull switches to slingshot aim.")
            .item(Choice::new("Keyboard bindings","keys")).item(Choice::new("Controller bindings","pads"));
        for (title, key, value) in [
            ("Music", "music", s.music),
            ("Sound effects", "sound", s.sound),
            ("Haptics", "haptics", s.haptics),
            ("Visual effects", "fx", s.fx),
            ("Left-handed buttons", "left-rail", s.left_rail),
            ("Wheel rotates", "wheel", s.wheel_rotates),
            ("Pull smoothing", "assist", s.stick_assist),
            ("Stick pull", "sling", s.stick_sling),
        ] {
            if (key == "left-rail" && !crate::MOBILE) || (key == "wheel" && crate::MOBILE) {
                continue;
            }
            if key == "haptics" && !crate::MOBILE && self.pad_style.is_none() {
                continue;
            }
            m = m.item(
                Choice::new(
                    format!("{title}   {}", if value { "On" } else { "Off" }),
                    format!("toggle:{key}"),
                )
                .selected(value),
            );
        }
        if !self.paused {
            if crate::MOBILE {
                m.items.insert(
                    0,
                    Choice::new(
                        if self.store.full {
                            "Full game   Owned"
                        } else {
                            "Full game / Restore purchases"
                        },
                        "store:settings",
                    ),
                );
            }
            m.items.push(Choice::new(
                format!("Pilot profiles   Pilot {}", self.slot + 1),
                "profiles",
            ));
            m.items.push(Choice::new("Quit game", "exit"));
        }
        self.show(m);
    }
    pub fn bindings(&mut self, pad: bool) {
        let mut m = Menu::new(if pad { "Controller" } else { "Keyboard" })
            .back("controls")
            .info("Choose an action and press a new control. Assigned controls swap places.");
        let style = pad.then(|| self.pad_style.unwrap_or_default());
        for (i, name) in LABELS.iter().enumerate() {
            let binding = self.settings.binding(i, style);
            let mut choice =
                Choice::new(*name, format!("bind:{}:{i}", if pad { "p" } else { "k" }));
            choice.binding = Some(binding);
            m.items.push(choice);
        }
        self.show(m.item(Choice::new(
            "Reset bindings",
            if pad { "reset-pads" } else { "reset-keys" },
        )));
    }
    pub fn prompt_style(&self) -> Option<PadStyle> {
        self.pad_style.filter(|_| !self.keyboard_hints)
    }
    pub fn hud(&self) -> Hud {
        let b = self.bay.as_ref().unwrap();
        let r = self.run.as_ref();
        Hud {
            fit_room: b.level.fit_room,
            left_rail: self.settings.left_rail,
            banner: r.map_or_else(
                || {
                    match b.mode.as_str() {
                        "lesson" => "FLIGHT SCHOOL",
                        "exam" => "SCHOOL / TIER 1",
                        "drill" => "DRILL",
                        "contract" => "PUZZLE",
                        _ => "CONTRACT",
                    }
                    .into()
                },
                |run| run.mode().to_uppercase(),
            ),
            // The run advances before the final sweep leaves the old bay.
            bay: r.map(|_| b.level.id),
            wind_max: b.level.wind_max,
            stabilized: b.level.wind_assist > 0.,
            title: if r.is_some() {
                b.level.name.clone()
            } else {
                b.title.clone()
            },
            objective: if b.level.song_ticks > 0 {
                format!("FINISH WITH ${}", b.level.target_score)
            } else if r.is_some() {
                format!("EARN ${}", b.level.target_score)
            } else {
                b.objective.clone()
            },
            rig: b.rig,
            goal_label: match &b.level.lesson_goal {
                Some(LessonGoal::AtOnce { .. }) => "AT ONCE",
                Some(LessonGoal::Combo { .. }) => "CHAIN",
                Some(LessonGoal::TimedStreak { .. }) => "STREAK",
                Some(LessonGoal::Grade { .. }) => "GRADE",
                None if b.level.fit_room.is_some() => "FILLED",
                None => "LINES",
            },
            hazards: r.map_or([0; 11], |r| r.hazards),
            // The HUD adds live row earnings. Don't count them twice while
            // the final sweep is still on screen after settlement.
            reserve: r.map_or(0, |r| {
                let credited = self
                    .menu
                    .as_ref()
                    .and_then(|m| m.payout)
                    .and(self.report)
                    .map_or(0, |report| report.scrap as i32);
                r.scrap - credited
            }),
            limit: (32 + b.level.pile_allowance).max(1) as usize,
            complete: r.is_some() && b.level.id == 10,
            refit: r.is_some() && b.level.id.is_multiple_of(3),
            bindings: std::array::from_fn(|i| self.settings.binding(i, self.prompt_style())),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Binding {
    Key(String),
    Pad(PadStyle, u8),
}
impl Default for Binding {
    fn default() -> Self {
        Self::Key(String::new())
    }
}
impl Binding {
    pub fn name(&self) -> &str {
        match self {
            Self::Key(key) => key_label(key),
            Self::Pad(style, id) => style.name(*id),
        }
    }
}
impl Settings {
    fn binding(&self, action: usize, style: Option<PadStyle>) -> Binding {
        match style {
            Some(pad) => Binding::Pad(pad, self.pads[action]),
            None => Binding::Key(self.keys[action].clone()),
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum PadStyle {
    #[default]
    Standard,
    PlayStation,
}
impl PadStyle {
    fn name(self, b: u8) -> &'static str {
        match self {
            Self::PlayStation => [
                "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Create",
                "Options", "L3", "R3", "Up", "Down", "Left", "Right",
            ],
            Self::Standard => [
                "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Select", "Start", "L3", "R3", "Up",
                "Down", "Left", "Right",
            ],
        }
        .get(b as usize)
        .copied()
        .unwrap_or("?")
    }
}

#[test]
fn records_and_dailies_keep_independent_bests() {
    let mut c = Career {
        day: day_at(0),
        ..Default::default()
    };
    c.score("Skydeck", 50, "opening day");
    c.score("Deep Run", 70, "ladder");
    c.day = day_at(86400);
    c.score("Skydeck", 30, "next day");
    for i in 0..110 {
        c.score("Tier S", 1000 + i, "sandbox");
    }
    for (i, n, best) in [
        (0, 1, "ladder"),
        (1, 100, "sandbox"),
        (2, 1, "next day"),
        (3, 2, "opening day"),
    ] {
        c.action(&format!("board:{i}"));
        let rows = &c.menu.as_ref().unwrap().items;
        assert_eq!(rows.len(), n);
        assert_eq!(rows[0].detail, best);
    }
}
