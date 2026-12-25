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
    if c.profile.ready() {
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

pub fn tiers(c: &mut Career) {
    let p = &c.profile;
    let run = if p.tier_run_done { "won" } else { "open" };
    let info = if p.skydeck_open() {
        "Skydeck is open. A new set of clauses arrives daily."
    } else {
        "Three different Contracts and one Deep Run win complete a tier. Earn all ten seals and finish Tier 10 to open Skydeck."
    };
    let mut menu = Menu::new("Tier lift")
        .back("home")
        .subtitle(format!(
            "Tier {}   Contracts {}/3   Deep Run {run}   Seals {}/10",
            p.tier(),
            p.tier_contracts,
            p.sealed_marks.len()
        ))
        .info(info);
    if p.ready() {
        menu.items.push(result_link(c));
    }
    for mark in 1..=10 {
        let open = mark <= p.tier() && p.licence >= 10;
        let sealed = p.sealed_marks.contains(&mark);
        let status = if !open {
            "Locked"
        } else if sealed {
            "Sealed"
        } else if mark <= p.mark {
            "Cleared"
        } else {
            "Open"
        };
        let info = if p.licence < 10 {
            "Complete Flight School to open the ladder."
        } else if !open {
            "Complete both milestones on the active floor. Claim the next tier here."
        } else if sealed {
            "Your seal is permanent. Replay this tier with your current rig."
        } else {
            "Win all ten bays without a bay retry to seal this floor. Replaying a lower tier still earns its seal."
        };
        menu.items.push(
            Choice::new(
                format!("Tier {mark}   {status}"),
                format!("run:tier:{mark}"),
            )
            .disabled(!open)
            .selected(c.tier == mark)
            .detail(info),
        );
    }
    c.show(menu);
}
fn inventory(p: &Profile) -> String {
    format!(
        "Salvage {}   Rack {}/{}   Budget {}/{}",
        p.salvage,
        p.count(),
        p.slots,
        p.cost(),
        p.budget()
    )
}
pub fn workshop(c: &mut Career) {
    let p = &c.profile;
    let school = p.licence < 10;
    if p.licence < 4 {
        c.home();
        return;
    }
    let back = if school { "mission:school" } else { "home" };
    let recommendation = recommended(p);
    let info = if school {
        "Spend the school Contract's salvage to uprate the Reactor. Return to Flight School for the remaining lessons.".to_owned()
    } else if let Some(i) = recommendation {
        let name = SYSTEMS.get(i).unwrap_or(&"another rack slot");
        format!("Recommended purchase - {name}. Buy up to rung II here. Reach III at refit stops during a run.")
    } else {
        "Select a system to install, uprate or stow it. Purchases are permanent. Reach rung III at refit stops during a run.".to_owned()
    };
    let mut menu = Menu::new("Workshop")
        .back(back)
        .subtitle(inventory(p))
        .info(info);
    let mut ordered = SHELF;
    // workshopPlateOrder draws owned systems in rack order, then sale rank.
    ordered.sort_by_key(|&i| {
        if p.loadout[i] == 0 {
            (2, 0)
        } else {
            (u8::from(p.stowed[i]), i)
        }
    });
    for i in ordered {
        if school && i != REACTOR {
            continue;
        }
        let name = SYSTEMS[i];
        let count = p.loadout[i];
        let state = if count == 0 {
            format!("{} salvage", PRICES[i])
        } else if p.stowed[i] {
            format!("{count} shed")
        } else {
            format!("{count} on")
        };
        menu.items.push(
            Choice::new(format!("{name}   {state}"), format!("run:system:{i}"))
                .selected(recommendation == Some(i))
                .detail(SYSTEM_DETAIL[i]),
        );
    }
    if !school {
        if let Some(price) = p.slot_price() {
            let slot=Choice::new(format!("Rack slot +1   {price} salvage"),"run:slot")
                .selected(recommendation==Some(SYSTEMS.len()))
                .disabled(p.salvage<price)
                .detail("Mount one more owned system. Items in the shed still count against the build budget.");
            menu.items.push(slot);
        }
        let mut options = [0, 1];
        options.sort_by_key(|&i| !p.has(EXTRAS[i].0));
        for i in options {
            let (id, name, price, detail) = &EXTRAS[i];
            let owned = p.has(id);
            let tag = if owned {
                "Owned".into()
            } else {
                format!("{price} salvage")
            };
            menu.items.push(
                Choice::new(format!("{name}   {tag}"), format!("run:extra:{i}"))
                    .detail(*detail)
                    .disabled(owned || p.salvage < *price),
            );
        }
    }
    menu.items.push(Choice::new(
        if school { "Flight School" } else { "Back" },
        back,
    ));
    c.show(menu);
}
fn system(c: &mut Career, i: usize) {
    let p = &c.profile;
    let tier = p.loadout[i];
    let school = p.licence < 10;
    let location = if tier == 0 {
        "For sale"
    } else if p.stowed[i] {
        "In the shed"
    } else {
        "Mounted"
    };
    let mut menu = Menu::new(SYSTEMS[i])
        .subtitle(inventory(p))
        .back("run:workshop")
        .info(format!(
            "{location}   Rung {tier} / 2. {}",
            SYSTEM_DETAIL[i]
        ));
    if tier < 2 {
        let gate = p.gate(i);
        let verb = if tier == 0 { "Install" } else { "Uprate" };
        let price = PRICES[i];
        menu.items.push(
            Choice::new(format!("{verb}   {price} salvage"), format!("run:buy:{i}"))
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
    if tier < 2 && p.salvage < PRICES[i] {
        let missing = PRICES[i] - p.salvage;
        if school || p.tier_contracts < 3 {
            menu.items.push(Choice::new("Earn salvage in Contracts","mission:contracts")
                .detail(format!("You need {missing} more salvage. Clear a new Contract on Tier {} for {MILESTONE}.",p.tier())));
        }
        if !school && !p.tier_run_done && c.tier == p.tier() {
            menu.items.push(
                Choice::new("Start Deep Run", "run:deep")
                    .detail(format!("Clear Tier {} for {MILESTONE} salvage.", p.tier())),
            );
        }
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
        menu.items.push(
            Choice::new(label, format!("run:mount:{i}"))
                .disabled(full)
                .detail(detail),
        );
        menu.items
            .push(Choice::new("Practice drill", format!("run:drill:{i}")));
    }
    menu.items
        .push(Choice::new("Back to Workshop", "run:workshop"));
    c.show(menu);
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
            system(c, i)
        }
    }
}

pub(super) fn action(c: &mut Career, verb: &str, i: usize) -> bool {
    match verb {
        "workshop" => workshop(c),
        "tiers" => tiers(c),
        "claim" => {
            if c.profile.claim() {
                c.tier = c.profile.tier();
                c.save();
                c.home()
            }
        }
        "tier" if c.profile.licence >= 10 && (1..=usize::from(c.profile.tier())).contains(&i) => {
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
                workshop(c);
            }
        }
        "system" if i < 10 && (c.profile.licence >= 10 || i == REACTOR) => system(c, i),
        "buy" if i < 10 => buy(c, i),
        "drill" if i < 10 && c.profile.licence >= 10 && c.profile.loadout[i] > 0 => c.drill(IDS[i]),
        "mount" if i < 10 => {
            if c.profile.mount(i) {
                c.save();
                system(c, i)
            }
        }
        _ => return false,
    }
    true
}
