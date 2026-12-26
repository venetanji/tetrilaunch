// Skydeck and Tier S use the actual run constructor. Tier S carries its own
// rack, seed, material mix and hazard state and never writes to the profile.
use super::{
    contracts::{ticket, Ticket},
    day, launch_ticket, leave,
    patterns::{choose, VARIANTS},
};
use crate::{
    campaign::{Career, Choice, Level, Menu},
    progression::{hazard_axes, level_for_run, play_run, Run, FINALS, HAZARDS, SYSTEMS},
    rules::Random,
};

fn daily_run(c: &Career) -> Run {
    let seed = day(c) ^ 0x5b7d_ec00;
    let mut rng = Random(seed);
    let pools: [&[usize]; 3] = [&[2, 3, 4, 5], &[6, 7, 8, 9, 13, 14, 15, 16, 17], &[18, 19]];
    let mut run = Run::new(seed, 10, c.profile.mounted(), 0);
    run.skydeck = Some(pools.map(|pool| pool[choose(&mut rng, pool.len())]));
    run
}

fn skydeck(c: &mut Career) {
    leave(c);
    let run = daily_run(c);
    let [a, b, d] = run.skydeck.unwrap();
    let schedule = format!(
        "Bay 4    {}     Bay 7    {}     Bay 10    {}",
        FINALS[a], FINALS[b], FINALS[d]
    );
    c.show(Menu::new("Skydeck").back("home").subtitle(format!("{}    Tier 10    Daily inspection",c.day))
        .info("One attempt per run. Standing clauses stay in effect. Thaw charges carry across bays.")
        .item(Choice::new("Start daily run","mission:daily").detail(schedule))
        );
}

const BELT: [(Option<u8>, &str); 9] = [
    (None, "As dealt"),
    (Some(0), "Standard"),
    (Some(1), "Rebar"),
    (Some(2), "Volatile"),
    (Some(3), "Cryo"),
    (Some(4), "Slag"),
    (Some(5), "Tar"),
    (Some(6), "Magnetic"),
    (Some(8), "All materials"),
];

pub fn apply_sandbox(l: &mut Level, material: Option<u8>) {
    let Some(id) = material else { return };
    l.material_mix = [0.; 8];
    // Roll probabilities are normalized per cube. The override is per piece.
    let denorm = f64::from(l.piece_size) / 4.;
    match id {
        8 => l.material_mix[1..=6].fill(0.94 / 6. * denorm),
        1..=6 => l.material_mix[id as usize] = denorm,
        _ => {}
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Pattern,
    Lines,
    Timing,
    Bay,
}
const TARGETS: [(Target, &str); 4] = [
    (Target::Pattern, "Pattern"),
    (Target::Lines, "Lines"),
    (Target::Timing, "Set piece"),
    (Target::Bay, "Deep Run"),
];
#[derive(Clone, Copy)]
pub(super) struct Setup {
    target: Target,
    tier: u8,
    seed: u32,
    bay: u8,
    rig: [u8; 10],
    hazards: [u8; 11],
    material: usize,
    inspection: Option<usize>,
    variant: usize,
}
impl Default for Setup {
    fn default() -> Self {
        Self {
            target: Target::Pattern,
            tier: 1,
            seed: 20260101,
            bay: 1,
            rig: [0; 10],
            hazards: [0; 11],
            material: 0,
            inspection: None,
            variant: 0,
        }
    }
}

impl Setup {
    fn finals(self) -> std::ops::Range<usize> {
        let start = usize::from(self.tier - 1) * 2;
        start..start + 2
    }
    fn set_tier(&mut self, tier: u8) {
        self.tier = tier;
        if self.inspection.is_some_and(|f| !self.finals().contains(&f)) {
            self.inspection = None
        }
        if VARIANTS[self.variant].1 > tier {
            self.variant = 0
        }
        let previous = self.hazards;
        self.hazards = [0; 11];
        for id in hazard_axes(tier) {
            self.hazards[id] = previous[id];
        }
    }
    fn run(self, song_run: bool) -> Run {
        let mut r = Run::new(self.seed, self.tier, self.rig, 0);
        r.song_run = song_run;
        r.bay = self.bay;
        r.sandbox = true;
        r.material = BELT[self.material].0;
        r.hazards = self.hazards;
        r.inspection = self.inspection;
        r
    }
    fn contract(self) -> Ticket {
        let mut t = match self.target {
            Target::Pattern => ticket(self.seed, self.tier, 2, Some(self.variant), false),
            Target::Timing => ticket(self.seed, self.tier, 1, None, true),
            _ => ticket(self.seed, self.tier, 0, None, false),
        };
        t.bay.mode = "sandbox-contract".into();
        apply_sandbox(&mut t.bay.level, BELT[self.material].0);
        t
    }
}

fn sandbox(c: &mut Career) {
    leave(c);
    let s = c.missions.setup;
    let target = TARGETS.iter().find(|v| v.0 == s.target).unwrap().1;
    let detail = if s.target == Target::Bay {
        let l = level_for_run(&s.run(c.song_run));
        format!(
            "{}    ${} start    ${} per shot    ${} target    {} s    {} cells per row",
            l.name,
            l.starting_funds,
            l.launch_cost,
            l.target_score,
            l.time_limit_sec,
            l.compactor_min_line_cells
        )
    } else {
        s.contract().detail
    };
    let mut m=Menu::new(if c.practice{"Practice"}else{"Tier S   Sandbox"})
        .subtitle(format!("Tier {}    {target}    Seed {}",s.tier,s.seed))
        .info("Free practice. No progress or salvage. Choose a belt to practice with one material or leave it as dealt.")
        .back(if c.practice{"exit"}else{"home"})
        .item(Choice::new("Launch","mission:launch").detail(detail))
        .item(Choice::new(format!("Belt    {}",BELT[s.material].1),"mission:belt")
            .detail("Only volatile cargo carries a flame mark. A hard landing can detonate it."))
        .item(Choice::new(format!("Mode    {target}"),"mission:target"))
        .item(Choice::new(format!("Tier    {}",s.tier),"mission:tier"));
    if s.target == Target::Bay {
        let n: u8 = s.hazards.iter().sum();
        m.items.push(Choice::new(
            format!("Start at bay    {}", s.bay),
            "mission:bay",
        ));
        m.items.push(
            Choice::new("Rig", "mission:rig")
                .detail("Set any system from stock to tier 3. No slot or budget limits."),
        );
        m.items.push(Choice::new(
            format!("Hazards    {n} notches"),
            "mission:axes",
        ));
        m.items.push(
            Choice::new(
                format!("Final    {}", s.inspection.map_or("None", |i| FINALS[i])),
                "mission:final",
            )
            .detail("Choose a clause to jump to bay 10."),
        );
    } else if s.target == Target::Pattern {
        m.items.push(Choice::new(
            format!("Variant    {}", VARIANTS[s.variant].0),
            "mission:variant",
        ));
    }
    m.items.push(
        Choice::new("Next seed", "mission:seed")
            .detail("Advance the seed by one to try the next layout."),
    );
    m.items.push(Choice::new("Reset setup", "mission:reset"));
    c.show(m);
}

fn options(c: &mut Career, key: &str) {
    let s = c.missions.setup;
    let (name, choices) = match key {
        "target" => (
            "Mode",
            TARGETS
                .iter()
                .enumerate()
                .map(|(i, &(t, name))| {
                    Choice::new(name, format!("mission:set-target:{i}")).selected(t == s.target)
                })
                .collect(),
        ),
        "belt" => (
            "Belt",
            BELT.iter()
                .enumerate()
                .map(|(i, &(_, name))| {
                    Choice::new(name, format!("mission:set-belt:{i}")).selected(i == s.material).detail([
                    "Use the shipments dealt for this bay.",
                    "Normal joints. A landing can stretch the bonds. The press tears those it reaches.",
                    "Reinforced joints resist stretching and the press. Use a Bond Breaker to split the load.",
                    "Only volatile cargo bears a flame. A hard collision can detonate it and damage nearby cargo.",
                    "Strike cold cargo with another load or thaw it before the press shatters it.",
                    "Slag blocks a slot and cannot sell. Clear it with Demolition for a bounty.",
                    "Tar welds to the pile on contact. Plan the landing before it sticks.",
                    "Magnetic cargo squares itself with the grid as it settles.",
                    "Mix the six special materials on one belt.",
                ][i])
                })
                .collect(),
        ),
        "tier" | "bay" => {
            let (title, value) = if key == "tier" {
                ("Tier", s.tier)
            } else {
                ("Bay", s.bay)
            };
            (
                title,
                (1..=10)
                    .map(|i| {
                        Choice::new(format!("{title} {i}"), format!("mission:set-{key}:{i}"))
                            .selected(i == value)
                    })
                    .collect(),
            )
        }
        "variant" => (
            "Pattern",
            VARIANTS
                .iter()
                .enumerate()
                .map(|(i, &(name, tier))| {
                    Choice::new(name, format!("mission:set-variant:{i}"))
                        .detail(format!("Available from Tier {tier}."))
                        .selected(i == s.variant)
                        .disabled(s.tier < tier)
                })
                .collect(),
        ),
        "rig" => {
            let mut items: Vec<_> = SYSTEMS
                .iter()
                .enumerate()
                .map(|(i, name)| {
                    Choice::new(
                        format!("{name}    {}", s.rig[i]),
                        format!("mission:system:{i}"),
                    )
                    .detail("Select to cycle the system from 0 to 3.")
                })
                .collect();
            items.push(Choice::new("Max all systems", "mission:max"));
            items.push(Choice::new("Remove all systems", "mission:empty"));
            ("Rig", items)
        }
        "axes" => (
            "Hazards",
            hazard_axes(s.tier)
                .map(|i| {
                    Choice::new(
                        format!("{}    {}", HAZARDS[i], s.hazards[i]),
                        format!("mission:axis:{i}"),
                    )
                    .detail(if c.song_run && i == 2 {
                        "Raise the quota while keeping the full song. Select to cycle from 0 to 3 notches."
                    } else {
                        "Select to cycle this hazard from 0 to 3 notches."
                    })
                })
                .collect(),
        ),
        _ => {
            let mut items =
                vec![Choice::new("No clause", "mission:no-final").selected(s.inspection.is_none())];
            items.extend(s.finals().map(|i| {
                let choice = Choice::new(FINALS[i], format!("mission:set-final:{i}"))
                    .selected(s.inspection == Some(i));
                if c.song_run {
                    let mut run = s.run(true);
                    run.bay = 10;
                    run.inspection = Some(i);
                    let l = level_for_run(&run);
                    choice.detail(format!("Bay 10    ${} target    {} s", l.target_score, l.time_limit_sec))
                } else {
                    choice
                }
            }));
            ("Final", items)
        }
    };
    let mut m = Menu::new(name).back("mission:sandbox");
    m.items = choices;
    c.show(m);
}

pub(super) fn action(c: &mut Career, key: &str, arg: &str) -> bool {
    if matches!(key, "skydeck" | "daily") {
        if !c.profile.skydeck_open() {
            return false;
        }
        if key == "skydeck" {
            skydeck(c)
        } else {
            play_run(c, daily_run(c))
        }
        return true;
    }
    if !c.practice && !c.tier_s {
        return false;
    }
    let i = arg.parse::<usize>().unwrap_or(usize::MAX);
    if (key == "set-tier" && i > usize::from(c.ceiling()))
        || (key == "launch" && c.missions.setup.tier > c.ceiling())
    {
        c.offer_game("home");
        return true;
    }
    let ceiling = c.ceiling();
    let s = &mut c.missions.setup;
    let mut submenu = None;
    match key {
        "practice" if c.practice => {
            *s = Setup {
                tier: 5.min(ceiling),
                seed: c.seed_word,
                target: Target::Bay,
                ..Setup::default()
            }
        }
        "sandbox" => {}
        "launch" => {
            let setup = *s;
            if setup.target == Target::Bay {
                play_run(c, setup.run(c.song_run))
            } else {
                launch_ticket(c, setup.contract())
            }
            return true;
        }
        "target" | "tier" | "belt" | "variant" | "bay" | "rig" | "axes" | "final" => {
            submenu = Some(key)
        }
        "set-target" if i < TARGETS.len() => s.target = TARGETS[i].0,
        "set-tier" if (1..=10).contains(&i) => s.set_tier(i as u8),
        "set-bay" if (1..=10).contains(&i) => s.bay = i as u8,
        "set-belt" if i < BELT.len() => s.material = i,
        "set-variant" if i < VARIANTS.len() && VARIANTS[i].1 <= s.tier => s.variant = i,
        "set-final" if s.finals().contains(&i) => {
            s.inspection = Some(i);
            s.bay = 10
        }
        "no-final" => s.inspection = None,
        "system" if i < 10 => {
            s.rig[i] = (s.rig[i] + 1) % 4;
            submenu = Some("rig")
        }
        "max" | "empty" => {
            s.rig = [if key == "max" { 3 } else { 0 }; 10];
            submenu = Some("rig")
        }
        "axis" if hazard_axes(s.tier).any(|id| id == i) => {
            s.hazards[i] = (s.hazards[i] + 1) % 4;
            submenu = Some("axes")
        }
        "seed" => s.seed = s.seed.wrapping_add(1) % 1_000_000_007,
        "reset" => *s = Setup::default(),
        _ => return false,
    }
    if let Some(k) = submenu {
        options(c, k)
    } else {
        sandbox(c)
    }
    true
}
