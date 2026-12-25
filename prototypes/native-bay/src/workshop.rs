// The desktop Workshop keeps the rig and its selected upgrade visible together.
// Hit testing, keyboard navigation and rendering all use the same plate bounds.
use super::{instruments::Resource, *};
use crate::{campaign::Menu, progression::Workshop};

fn benefit(id: usize, t: u8) -> String {
    let n = u16::from(t);
    match id {
        0 => format!("+{} columns  +{} pile", 2 * n, 4 * n),
        1 => format!("+{}% speed   -{}% wind", 6 * n, 20 * n),
        2 => format!("+{}% press  +{}% assist", 8 * n, 60 * n),
        3 => format!("-{}% reload time", 15 * n),
        4 => format!("+${} start   +${} per row", 60 * n, 15 * n),
        5 => match t {
            1 => "1 Bond Breaker".into(),
            2 => "2 charges   30% weaker S / Z".into(),
            _ => "3 charges   50% weaker S / Z".into(),
        },
        6 if t == 3 => "6 shots  +35% blast  refill".into(),
        6 => format!("{} charges per bay", 2 * n),
        7 => format!("{} thaw charges", 3 * n),
        8 => format!(
            "{} columns   +{}% tolerance",
            2 + 2 * n,
            [15, 30, 40][(t - 1) as usize]
        ),
        9 => format!("Recover {}% of flue losses", 25 * n),
        _ => unreachable!(),
    }
}

impl Batch {
    fn merchandise_icon(&mut self, id: usize, x: f32, y: f32, size: f32, age: f32, ink: u32) {
        match id {
            0..=9 => self.system_art(id, [x, y], size, age, ink),
            10 => self.glyph(
                [x, y, size * 0.72, size * 0.72],
                ink,
                [0, 24, 24, 126, 126, 24, 24, 0],
            ),
            11 => self.equipment(8, x, y, size, age),
            _ => self.tile(x, y, size * 0.86, 13, 0.),
        }
    }
    pub(super) fn workshop(&mut self, m: &Menu, shop: &Workshop, focus: usize, v: &View) {
        let t = if v.fx { v.time } else { 0. };
        self.fit(61., 34., 350., 15., COOL, "BETWEEN RUNS");
        self.condensed(59., 58., 39., 48., WHITE, "WORKSHOP");
        self.fit(417., 71., 367., 17., LABEL, &m.subtitle);
        self.rect(919., 78., 223., 54., EDGE);
        self.rect(919., 78., 219., 50., NAVY);
        self.resource_icon(Resource::Salvage, [831., 78.], 24., COOL);
        self.fit(851., 69., 79., 17., LABEL, "SALVAGE");
        self.caption(976., 77., 86., 24., COOL, &shop.funds.to_string());
        self.casing(306., 395., 526., 528.);
        self.casing(908., 395., 656., 528.);
        self.fit(72., 160., 105., 18., WHITE, "SYSTEMS");
        self.fit(214., 161., 322., 17., LABEL, &shop.rack);
        self.fit(72., 192., 352., 16., GOLD, &shop.budget);
        self.rect(306., 222., 466., 2., EDGE);
        for &[x, y] in &shop.spaces {
            self.rect(x, y, 60., 60., STEEL);
            self.rect(x, y, 56., 56., NAVY);
            self.rect(x, y, 21., 21., RECESS);
            self.rect(x, y, 15., 15., NAVY);
        }
        if !shop.spaces.is_empty() && !shop.plates.iter().any(|p| p.group == "RACK") {
            self.fit(72., shop.spaces[0][1] - 8., 77., 15., LABEL, "RACK");
        }
        let mut group = "";
        for (i, p) in shop.plates.iter().enumerate() {
            let [x, y, w, h] = m.items[i].bounds.unwrap();
            if group != p.group {
                group = p.group;
                self.fit(72., y - 8., 77., 15., LABEL, group);
            }
            let selected = i == shop.selected;
            let rim = if i == focus {
                GOLD
            } else if selected {
                COOL
            } else {
                EDGE
            };
            self.rect(x, y, w, h, rim);
            self.rect(
                x,
                y,
                w - if selected { 6. } else { 4. },
                h - if selected { 6. } else { 4. },
                if selected { 0x253846 } else { NAVY },
            );
            let color = if p.opens.is_some() {
                DIM
            } else if p.rung > 0 {
                COOL
            } else {
                GOLD
            };
            self.merchandise_icon(p.id, x, y - 8., 34., if selected { t } else { 0. }, color);
            let label = if let Some(open) = p.opens {
                format!("TIER {open}")
            } else if p.rung > 0 {
                if p.id < 10 {
                    format!("T{}", p.rung)
                } else {
                    "OWNED".into()
                }
            } else {
                p.price.unwrap_or_default().to_string()
            };
            self.caption(x, y + 17., 53., 13., color, &label);
        }
        let plate = &shop.plates[shop.selected];
        let selected = &m.items[shop.selected];
        let state = if plate.opens.is_some() {
            "LOCKED"
        } else if plate.id >= 10 && plate.rung > 0 {
            "OWNED"
        } else {
            match plate.group {
                "RACK" if plate.id != 10 => "ABOARD",
                "SHED" => "STOWED",
                "SCHOOL" => "SCHOOL",
                _ => "FOR SALE",
            }
        };
        self.light(
            [666., 197., 125., 125.],
            COOL,
            0.15 + if v.fx { v.beat.energy * 0.12 } else { 0. },
        );
        self.merchandise_icon(plate.id, 663., 199., 79., t, COOL);
        self.fit(722., 166., 458., 26., WHITE, &selected.label.to_uppercase());
        self.fit(722., 207., 300., 16., COOL, state);
        self.rect(908., 252., 583., 2., EDGE);
        self.paragraph(622., 268., 563., 61., LABEL, &selected.detail);
        if plate.id < 10 {
            for rung in 1..=3 {
                let y = 350. + (rung - 1) as f32 * 42.;
                let owned = rung <= plate.rung;
                let next = rung == plate.rung + 1 && rung != 3;
                let ink = if next {
                    COOL
                } else if owned {
                    WHITE
                } else {
                    LABEL
                };
                self.rect(908., y, 584., 38., if next { 0x203d43 } else { NAVY });
                if next {
                    self.rect(618., y, 4., 38., COOL);
                }
                self.fit(633., y - 9., 38., 17., ink, &format!("T{rung}"));
                self.fit(684., y - 9., 337., 17., ink, &benefit(plate.id, rung));
                let tag = if owned {
                    "OWNED".into()
                } else if rung == 3 {
                    "REFIT / 55 SCRAP".into()
                } else {
                    format!("{} SALVAGE", plate.price.unwrap_or_default())
                };
                if !owned {
                    let (icon, color) = if rung == 3 {
                        (Resource::Scrap, GOLD)
                    } else {
                        (Resource::Salvage, COOL)
                    };
                    self.resource_icon(icon, [1041., y], 16., color);
                }
                self.caption(
                    1120.,
                    y,
                    134.,
                    14.,
                    if rung == 3 { GOLD } else { ink },
                    &tag,
                );
            }
        } else {
            self.rect(908., 378., 584., 78., NAVY);
            self.fit(637., 357., 475., 15., COOL, "PERMANENT UPGRADE");
            self.fit(
                637.,
                382.,
                520.,
                18.,
                WHITE,
                &plate
                    .price
                    .map_or("Owned".into(), |p| format!("One purchase    {p} salvage")),
            );
        }
        let start = shop.plates.len();
        let action = m
            .items
            .get(focus)
            .filter(|_| focus >= start && focus + 1 < m.items.len());
        let note = action
            .filter(|c| !c.detail.is_empty())
            .map_or(&shop.note, |c| &c.detail);
        self.paragraph(622., 475., 569., 48., GOLD, note);
        for (i, ch) in m.items.iter().enumerate().skip(start) {
            let rect = ch.bounds.unwrap();
            let primary = rect[0] > 950. && rect[1] > 500. && !ch.action.starts_with("run:short");
            self.lobby_button(rect, &ch.label, i == focus, primary, ch.disabled);
        }
    }

    pub(super) fn refit_yard(
        &mut self,
        m: &Menu,
        focus: usize,
        cards: &[crate::progression::RefitCard],
        left: i32,
        cost: i32,
    ) {
        self.fit(63., 30., 500., 15., COOL, &m.subtitle);
        self.fit(60., 56., 560., 37., WHITE, "YARD & DRY DOCK");
        self.fit(
            63.,
            104.,
            712.,
            16.,
            LABEL,
            "Stage upgrades for this run. Undock to install them.",
        );
        // Refit orders are quotes until undocking. Show the whole calculation
        // so staging and undoing a part never look like permanent spending.
        self.casing(994., 77., 444., 88.);
        self.resource_icon(Resource::Scrap, [806., 58.], 20., GOLD);
        for (x, title, amount, ink) in [
            (852., "SCRAP", left + cost, GOLD),
            (993., "STAGED", -cost, if cost > 0 { HOT } else { LABEL }),
            (1134., "LEFT", left, COOL),
        ] {
            self.caption(x, 58., 112., 16., LABEL, title);
            self.caption(x, 91., 122., 28., ink, &amount.to_string());
        }
        for x in [922., 1064.] {
            self.rect(x, 77., 2., 54., EDGE);
        }
        for card in cards {
            let [bx, y, _, _] = m.items[card.buy].bounds.unwrap();
            let x = bx - 195.;
            let staged = card.tier > card.owned;
            let ink = if staged { GOLD } else { COOL };
            self.rect(x, y, 568., 78., if staged { GOLD } else { EDGE });
            self.rect(x, y, 564., 74., PANEL);
            self.merchandise_icon(card.id, x - 250., y - 6., 40., 0., ink);
            self.fit(
                x - 218.,
                y - 22.,
                216.,
                17.,
                WHITE,
                crate::progression::SYSTEMS[card.id],
            );
            for tier in 1..=3 {
                self.rect(
                    x - 274. + tier as f32 * 12.,
                    y + 26.,
                    9.,
                    6.,
                    if tier <= card.owned {
                        COOL
                    } else if tier <= card.tier {
                        GOLD
                    } else {
                        EDGE
                    },
                );
            }
            self.fit(
                x - 218.,
                y + 8.,
                if staged { 210. } else { 318. },
                15.,
                ink,
                &benefit(card.id, card.tier),
            );
        }
        self.rect(640., 565., 1152., 2., EDGE);
        self.rect(427., 623., 732., 94., NAVY);
        self.paragraph(78., 585., 700., 85., COOL, &m.info);
        for (i, ch) in m.items.iter().enumerate() {
            self.lobby_button(
                ch.bounds.unwrap(),
                &ch.label,
                i == focus,
                i == 0,
                ch.disabled,
            );
        }
    }
}
