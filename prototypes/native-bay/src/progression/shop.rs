use super::{profile::*, Career, Choice, Menu};

const EXTRAS: [(&str, &str, i32, &str); 2] = [
    (
        "survey",
        "Weather Survey",
        60,
        "Show the prevailing wind as well as the current gust.",
    ),
    (
        "scrap-cache",
        "Scrap Cache",
        85,
        "Start each regular Deep Run with 30 scrap for the first refit.",
    ),
];
const SHELF: [usize; 10] = [4, 1, 6, 3, 2, 0, 5, 7, 8, 9];

// meta.ts recommendedPurchase. Leave room in the rack for an install
// before raising a rung and offer a slot before buying into a full shed.
fn recommended(p: &Profile) -> Option<usize> {
    let fresh = SHELF
        .into_iter()
        .find(|&i| p.loadout[i] == 0 && p.gate(i).is_none());
    if p.count() < p.slots && fresh.is_some() {
        return fresh;
    }
    if let Some(i) = SHELF
        .into_iter()
        .find(|&i| p.loadout[i] > 0 && p.gate(i).is_none())
    {
        return Some(i);
    }
    if p.licence >= 10 && p.slot_price().is_some_and(|price| p.salvage >= price) {
        return Some(SYSTEMS.len());
    }
    fresh
}

pub(super) fn result_link(c: &Career) -> Choice {
    if c.profile.ready() && !c.store.full && c.profile.tier() >= crate::store::TRIAL {
        Choice::new("Unlock full game", "run:claim")
            .detail("Keep your progress and continue to Tier 4.")
    } else if c.profile.ready() {
        let label = if c.profile.tier() == 10 {
            "Claim Tier 10 completion".into()
        } else {
            format!("Claim Tier {}", c.profile.tier() + 1)
        };
        Choice::new(label, "run:claim")
            .detail("Bank this tier. The next four milestones can pay out again.")
    } else {
        Choice::new("Workshop", "run:workshop").detail(format!(
            "{} salvage available. Buy or fit systems.",
            c.profile.salvage
        ))
    }
}

pub(super) fn recommend_workshop(p: &Profile) -> bool {
    recommended(p).is_some()
}

// Like workshopPlateOrder and workshopRack, only the rack is browsable.
// The second pane is a quote. Selecting merchandise never spends salvage.
const SLOT: usize = 10;
const OPTION: usize = 11;
#[derive(Debug, Clone)]
pub struct Plate {
    pub id: usize,
    pub rung: u8,
    pub price: Option<i32>,
    pub opens: Option<u8>,
    pub group: &'static str,
}

#[derive(Debug, Clone)]
pub struct Workshop {
    pub plates: Vec<Plate>,
    pub selected: usize,
    pub rack: String,
    pub budget: String,
    pub funds: i32,
    pub note: String,
    pub spaces: Vec<[f32; 2]>,
}

impl Workshop {
    pub fn neighbour(&self, menu: &Menu, focus: usize, dx: f32, dy: f32) -> usize {
        let end = menu.items.len() - 1;
        let n = self.plates.len();
        if focus == end {
            return self.selected;
        }
        let [x, y, _, _] = menu.items[focus].bounds.unwrap();
        let candidate = menu.items[..end]
            .iter()
            .enumerate()
            .filter(|(i, c)| (*i < n) == (focus < n) && !c.disabled)
            .filter_map(|(i, c)| {
                let [a, b, _, _] = c.bounds?;
                let forward = (a - x) * dx + (b - y) * dy;
                let side = ((a - x) * dy - (b - y) * dx).abs();
                (forward > 0. && (dx == 0. || side < 1.)).then_some((i, forward + side * 0.18))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = candidate {
            return i;
        }
        if focus < n && dx > 0. {
            return self.primary(menu);
        }
        if focus >= n && dx < 0. {
            return self.selected;
        }
        if dy < 0. {
            end
        } else {
            focus
        }
    }
    fn primary(&self, m: &Menu) -> usize {
        (self.plates.len()..m.items.len() - 1)
            .find(|&i| !m.items[i].disabled)
            .unwrap_or(self.selected)
    }
}

fn inventory(p: &Profile) -> String {
    format!(
        "Tier {}   {} runs   Best bay {}",
        p.tier(),
        p.runs,
        p.best_bay
    )
}
pub fn workshop(c: &mut Career) {
    let p = &c.profile;
    let id = if p.licence < 10 {
        REACTOR
    } else {
        recommended(p).unwrap_or(REACTOR)
    };
    browse(c, id, false)
}

fn merchandise(p: &Profile, id: usize, group: &'static str) -> (Plate, Choice) {
    let (name, detail, rung, price, opens) = match id {
        SLOT => (
            "Rack slot",
            "Mount one more system at a time. Stowing frees a slot but keeps its build points committed.",
            0,
            p.slot_price(),
            None,
        ),
        OPTION.. =>{
            let (key,name,price,detail)=EXTRAS[id-OPTION];
            let owned=p.has(key);
            (name,detail,u8::from(owned),(!owned).then_some(price),None)
        }
        _ => (
            SYSTEMS[id], SYSTEM_DETAIL[id], p.loadout[id],
            (p.loadout[id] < 2).then_some(PRICES[id]),
            (p.tier() < OPEN_AT[id]).then_some(OPEN_AT[id]),
        ),
    };
    let verb = if id < SLOT { "system" } else { "inspect" };
    (
        Plate {
            id,
            rung,
            price,
            opens,
            group,
        },
        Choice::new(name, format!("run:{verb}:{id}")).detail(detail),
    )
}

fn browse(c: &mut Career, id: usize, actions: bool) {
    use crate::campaign::Layout;
    let p = &c.profile;
    let school = p.licence < 10;
    if p.licence < 4 {
        c.home();
        return;
    }
    let back = if school { "mission:school" } else { "home" };
    let mut m = Menu::new("Workshop").subtitle(inventory(p)).back(back);
    let aboard: i32 = p.mounted().iter().map(|&r| [0, 20, 55][r as usize]).sum();
    let mut shop = Workshop {
        plates: vec![],
        selected: 0,
        rack: format!("{} / {} slots    {aboard} pts aboard", p.count(), p.slots),
        budget: format!("Build budget   {} / {}", p.cost(), p.budget()),
        funds: p.salvage,
        note: String::new(),
        spaces: vec![],
    };
    let mut rack: Vec<_> = (0..10)
        .filter(|&i| p.loadout[i] > 0 && !p.stowed[i])
        .map(Some)
        .collect();
    rack.resize(p.slots as usize, None);
    if p.slot_price().is_some() {
        rack.push(Some(SLOT));
    }
    let shed = (0..10).filter(|&i| p.stowed[i]).map(Some).collect();
    let shelf = SHELF
        .into_iter()
        .filter(|&i| p.loadout[i] == 0)
        .map(Some)
        .collect();
    let mut options = [0, 1];
    options.sort_by_key(|&i| !p.has(EXTRAS[i].0));
    let groups = if school {
        vec![("SCHOOL", vec![Some(REACTOR)])]
    } else {
        vec![
            ("RACK", rack),
            ("SHED", shed),
            ("SHELF", shelf),
            ("OPTIONS", options.map(|i| Some(i + OPTION)).to_vec()),
        ]
    };
    // The rack always includes empty sockets. Fit up to six rows without
    // scrolling, even with ten slots and all systems in the shed.
    let rows: usize = groups
        .iter()
        .map(|(_, cells)| cells.len().div_ceil(6))
        .sum();
    let stride = (414. / rows as f32).min(91.);
    let mut y = 269.;
    for (group, cells) in groups {
        for (k, cell) in cells.iter().enumerate() {
            let x = 183. + (k % 6) as f32 * 68.;
            let cy = y + (k / 6) as f32 * stride;
            let Some(item) = *cell else {
                shop.spaces.push([x, cy]);
                continue;
            };
            let (plate, mut choice) = merchandise(p, item, group);
            choice.bounds = Some([
                x,
                cy,
                61.,
                if crate::MOBILE {
                    (stride - 12.).min(65.)
                } else {
                    61.
                },
            ]);
            if item == id {
                shop.selected = m.items.len();
            }
            m.items.push(choice);
            shop.plates.push(plate);
        }
        y += cells.len().div_ceil(6) as f32 * stride;
    }
    let plate = &shop.plates[shop.selected];
    let mut buttons = if plate.id < SLOT {
        let mut buttons = system_actions(c, plate.id);
        if let Some(b) = buttons.first().filter(|b| b.action.starts_with("run:buy:")) {
            shop.note = b.detail.clone();
        } else {
            shop.note = "Permanent upgrades complete. Fit T3 with scrap at a refit stop.".into();
        }
        if school && plate.rung == 2 {
            buttons.clear();
        }
        buttons
    } else if let Some(price) = plate.price {
        let action = if plate.id == SLOT {
            "run:slot".to_owned()
        } else {
            format!("run:extra:{}", plate.id - OPTION)
        };
        shop.note = if p.salvage < price {
            format!("Earn {} more salvage.", price - p.salvage)
        } else {
            format!(
                "One-time purchase. {} salvage will remain.",
                p.salvage - price
            )
        };
        vec![Choice::new(format!("Buy   {price} salvage"), action).disabled(p.salvage < price)]
    } else {
        shop.note = "Owned. Applies automatically to future runs.".into();
        vec![]
    };
    // The original shortfall card is separate from the buy action. A
    // locked tier or full build budget must never look like a cash shortfall.
    let cash_only = plate.id >= SLOT || p.install_gate(plate.id).is_none();
    if let (Some(cost), Some(b)) = (
        plate.price.filter(|&price| cash_only && price > p.salvage),
        buttons.first_mut(),
    ) {
        b.action = format!("run:short:{}", plate.id);
        b.label = format!("Need {} more salvage", cost - p.salvage);
        b.disabled = false;
    }
    // Left column for mounting/drills, right for buying.
    // Keep a dedicated, predictable activation target on the right.
    let mut row = 0;
    for button in &mut buttons {
        let buy = button.action.starts_with("run:short:")
            || button.action.starts_with("run:buy:")
            || button.action.starts_with("run:extra:")
            || button.action == "run:slot";
        button.bounds = Some(if buy {
            [1060., 609., 272., if crate::MOBILE { 88. } else { 54. }]
        } else {
            let pos = if crate::MOBILE {
                [764., 622. - row as f32 * 72., 280., 59.]
            } else {
                [764., 609. - row as f32 * 51., 280., 44.]
            };
            row += 1;
            pos
        });
    }
    m.items.extend(buttons);
    let mut exit = Choice::new(if school { "Flight School" } else { "Back" }, back);
    exit.bounds = Some([1140., 78., 164., if crate::MOBILE { 80. } else { 50. }]);
    m.items.push(exit);
    let focus = if actions {
        shop.primary(&m)
    } else {
        shop.selected
    };
    m.layout = Layout::Workshop(Box::new(shop));
    c.show(m);
    c.focus = focus;
}

pub fn workshop_focus(c: &mut Career, index: usize) {
    let Some(m) = &c.menu else { return };
    if let crate::campaign::Layout::Workshop(s) = &m.layout {
        if let Some(p) = s.plates.get(index).filter(|_| index != s.selected) {
            return browse(c, p.id, false);
        }
    }
    c.focus = index;
}
fn system_actions(c: &Career, i: usize) -> Vec<Choice> {
    let p = &c.profile;
    let tier = p.loadout[i];
    let school = p.licence < 10;
    let mut buttons = Vec::new();
    if tier < 2 {
        let gate = p.gate(i);
        let verb = if tier == 0 { "Install" } else { "Uprate" };
        let price = PRICES[i];
        buttons.push(
            Choice::new(
                format!("{verb} T{}   {price} salvage", tier + 1),
                format!("run:buy:{i}"),
            )
            .disabled(gate.is_some())
            .detail(gate.unwrap_or_else(|| {
                if tier == 0 && p.count() >= p.slots {
                    "Rack full. This purchase goes into the shed.".into()
                } else {
                    format!(
                        "Spend {price} salvage. You will have {} left.",
                        p.salvage - price
                    )
                }
            })),
        );
    }
    if tier > 0 && !school {
        let full = p.stowed[i] && p.count() >= p.slots;
        let label = if p.stowed[i] { "Mount" } else { "Stow" };
        let detail = if full {
            "Stow a system or buy another slot first."
        } else if p.stowed[i] {
            "Use in future bays."
        } else {
            "Keep ownership and free a rack slot."
        };
        buttons.push(
            Choice::new(label, format!("run:mount:{i}"))
                .disabled(full)
                .detail(detail),
        );
        buttons.push(Choice::new("Practice drill", format!("run:drill:{i}")));
    }
    buttons
}
// Only offer routes that can still pay this tier's milestones.
fn shortfall(c: &mut Career, id: usize) {
    let p = &c.profile;
    let (plate, choice) = merchandise(p, id, "");
    let Some(price) = plate.price.filter(|&n| n > p.salvage) else {
        return;
    };
    let mut m = Menu::new("Salvage needed")
        .back(format!("run:return:{id}"))
        .subtitle(format!(
            "{}    {} / {price} salvage",
            choice.label, p.salvage
        ))
        .info(format!(
            "Earn {} more salvage. Bays 3, 6, 9 and 10 pay {MILESTONE} each on Tier {}.",
            price - p.salvage,
            p.tier()
        ))
        .item(Choice::new("Back to Workshop", format!("run:return:{id}")));
    if p.licence >= 10 && !p.tier_run_done && c.tier == p.tier() {
        m.items.push(Choice::new(
            if c.saved_bay(c.tier).is_some() {
                "Resume run"
            } else {
                "Start Deep Run"
            },
            "run:deep",
        ));
    } else if p.ready() {
        m.items.push(result_link(c));
    }
    c.show(m);
}
fn buy(c: &mut Career, i: usize) {
    let first = c.profile.loadout[i] == 0;
    if !c.profile.buy(i) {
        return;
    }
    if first && c.profile.licence >= 10 && !c.profile.drill_seen[i] {
        c.profile.drill_seen[i] = true;
        c.save();
        let where_to = if c.profile.stowed[i] {
            "Stored in the shed. Stow a system to make room."
        } else {
            "Installed on your rig."
        };
        c.show(
            Menu::new(SYSTEMS[i])
                .subtitle(where_to)
                .back("run:workshop")
                .info("Try the system in a practice bay without spending any run resources.")
                .item(Choice::new("Try system", format!("run:drill:{i}")))
                .item(Choice::new("Back to Workshop", "run:workshop")),
        );
    } else {
        c.save();
        if c.profile.licence < 10 {
            c.show(
                Menu::new("Reactor II")
                    .subtitle("Rung II installed. The next lesson is ready.")
                    .info("Start Launch Bay with $280 and sell a basic row for $130.")
                    .back("mission:school")
                    .item(Choice::new("Return to Flight School", "mission:school")),
            );
        } else {
            browse(c, i, false)
        }
    }
}

pub(super) fn action(c: &mut Career, verb: &str, i: usize) -> bool {
    match verb {
        "workshop" => workshop(c),
        "short" if i < OPTION + EXTRAS.len() => shortfall(c, i),
        "return" if i < OPTION + EXTRAS.len() => browse(c, i, false),
        "tiers" => c.home(),
        "claim" => {
            if c.profile.claim() {
                c.tier = c.profile.tier();
                c.save();
                c.home()
            }
        }
        "tier" if c.profile.licence >= 10 && (1..=usize::from(c.open_tier())).contains(&i) => {
            c.tier = i as u8;
            c.save();
            c.home();
        }
        "slot" => {
            if c.profile.buy_slot() {
                c.save();
                workshop(c)
            }
        }
        "extra" if i < EXTRAS.len() && c.profile.licence >= 10 => {
            let (id, _, price, _) = EXTRAS[i];
            if !c.profile.has(id) && c.profile.salvage >= price {
                c.profile.salvage -= price;
                c.profile.unlocks.push(id.into());
                c.save();
                browse(c, OPTION + i, false);
            }
        }
        "system" if i < 10 && (c.profile.licence >= 10 || i == REACTOR) => browse(c, i, true),
        "inspect" if (SLOT..OPTION + EXTRAS.len()).contains(&i) && c.profile.licence >= 10 => {
            browse(c, i, true)
        }
        "buy" if i < 10 => buy(c, i),
        "drill" if i < 10 && c.profile.licence >= 10 && c.profile.loadout[i] > 0 => c.drill(IDS[i]),
        "mount" if i < 10 => {
            if c.profile.mount(i) {
                c.save();
                browse(c, i, false)
            }
        }
        _ => return false,
    }
    true
}
