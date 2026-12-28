// All rectangles are in the same 1280x720 coordinate system as the cannon.
use super::*;
use crate::campaign::{Binding, Menu};

pub const PAGE: usize = if crate::MOBILE { 4 } else { 8 };
const ROW: f32 = 400. / PAGE as f32;
const FOOT: f32 = if crate::MOBILE { 66. } else { 40. };
const ROW_FACE: f32 = ROW - if crate::MOBILE { 16. } else { 6. };
pub enum Hit {
    Row(usize),
    Back,
    Page(isize),
    Beacon,
}
// The same bounds drive drawing, pointer focus and activation.
const DRAFT: [[f32; 4]; 3] = [
    [381., 318., 488., 288.],
    [899., 318., 488., 288.],
    [640., 593., 520., 62.],
];

pub fn hit(m: &Menu, focus: usize, x: f32, y: f32) -> Option<Hit> {
    if m.is_draft() {
        return DRAFT
            .iter()
            .position(|&[u, v, w, h]| (x - u).abs() <= w / 2. && (y - v).abs() <= h / 2.)
            .map(Hit::Row);
    }
    if matches!(m.layout, crate::campaign::Layout::Tower(_)) && (x - 276.).hypot(y - 75.) <= 17. {
        return Some(Hit::Beacon);
    }
    if !matches!(m.layout, crate::campaign::Layout::List) {
        return m
            .items
            .iter()
            .position(|c| {
                c.bounds.is_some_and(|[a, b, w, h]| {
                    (a - x).abs() <= w * 0.5 && (b - y).abs() <= h * 0.5
                })
            })
            .map(Hit::Row);
    }
    if (136.0..=650.).contains(&x) && (174.0..574.).contains(&y) {
        let i = focus / PAGE * PAGE + ((y - 174.) / ROW) as usize;
        if crate::MOBILE && ((y - 174.) % ROW - ROW * 0.5).abs() > ROW_FACE * 0.5 {
            return None;
        }
        return (i < m.items.len()).then_some(Hit::Row(i));
    }
    if (y - 613.).abs() <= if crate::MOBILE { FOOT * 0.5 } else { 27. } {
        return match x {
            130.0..=336.0 if !m.back.is_empty() => Some(Hit::Back),
            397.0..=502.0 if focus >= PAGE => Some(Hit::Page(-1)),
            548.0..=650.0 if (focus / PAGE + 1) * PAGE < m.items.len() => Some(Hit::Page(1)),
            _ => None,
        };
    }
    None
}

fn clean(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '·' | '•' => '/',
            '→' => '>',
            '←' => '<',
            '–' | '—' | '−' => '-',
            '×' => 'x',
            '’' | '‘' => '\'',
            '“' | '”' => '"',
            '°' => 'o',
            '✓' => '*',
            c if c.is_ascii() => c,
            _ => ' ',
        })
        .collect()
}
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let text = clean(text);
    let mut lines = vec![];
    for paragraph in text.lines() {
        let mut line = String::new();
        for mut word in paragraph.split_whitespace() {
            if !line.is_empty() && line.len() + word.len() + 1 > cols {
                lines.push(std::mem::take(&mut line));
            }
            while word.len() > cols {
                lines.push(word[..cols].to_owned());
                word = &word[cols..];
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

fn system_choice(action: &str) -> Option<usize> {
    let (verb, index) = action.rsplit_once(':')?;
    if !matches!(
        verb,
        "run:system" | "run:add" | "run:undo" | "run:buy" | "run:mount" | "run:drill"
    ) {
        return None;
    }
    index
        .parse()
        .ok()
        .filter(|i: &usize| *i < crate::progression::SYSTEMS.len())
}

impl Batch {
    pub(super) fn fit(&mut self, x: f32, y: f32, max: f32, h: f32, c: u32, s: &str) {
        let clean = clean(s);
        let advance = if h >= 21. { 0.85 } else { 0.7 };
        let w = (max / clean.len().max(1) as f32).min(h * advance);
        self.condensed(x, y, w, h, c, &clean);
    }
    pub(super) fn paragraph(&mut self, x: f32, y: f32, width: f32, height: f32, c: u32, s: &str) {
        let mut size = 16.;
        loop {
            let rows = wrap(s, (width / (size * 0.66)) as usize);
            if rows.len() as f32 * (size + 5.) <= height || size <= 9. {
                for (i, row) in rows.iter().enumerate() {
                    self.condensed(x, y + i as f32 * (size + 5.), size * 0.66, size, c, row);
                }
                return;
            }
            size -= 1.;
        }
    }
    pub(super) fn yard(&mut self, menu: &Menu, focus: usize, v: &View, award_age: f32) {
        let home = menu.title == "Tetrilaunch";
        if !crate::MOBILE {
            self.shape([640., 360., 1280., 720.], 0x07071a, 0.).color[3] =
                if home { 65 } else { 149 };
        }
        self.casing(640., 350., 1080., 624.);
        self.rect(640., 106., 1032., 96., NAVY);
        self.rect(640., 155., 1032., 3., EDGE);
        for i in 0..6 {
            let x = 956. + i as f32 * 16.;
            self.rod([x, 102.], [x + 16., 78.], 7., 0x7a5738);
        }
        self.circle(1099., 94., 25., 0., EDGE);
        self.circle(1099., 94., 19., 0., NAVY);
        self.circle(1099., 94., 13., 0., HOT);
        self.light(
            [1099., 94., 84., 84.],
            HOT,
            if v.fx {
                0.45 + 0.22 * (v.time * 3.).sin()
            } else {
                0.3
            },
        );
        self.circle(1095., 90., 4., 0., WHITE);
        self.fit(147., 74., 790., 30., GOLD, &menu.title.to_uppercase());
        self.fit(148., 119., 985., 16., COOL, &menu.subtitle);
        if menu.is_draft() {
            self.draft_choices(menu, focus, v);
            return;
        }
        let start = focus / PAGE * PAGE;
        for (i, ch) in menu.items.iter().enumerate().skip(start).take(PAGE) {
            let y = 174. + ROW * (0.5 + (i - start) as f32);
            let on = i == focus;
            self.switch_plate(
                [393., y, 514., ROW_FACE],
                if on { 0x3c3140 } else { NAVY },
                if on {
                    GOLD
                } else if ch.selected {
                    COOL
                } else {
                    STEEL
                },
            );
            let color = if ch.disabled {
                DIM
            } else if on {
                GOLD
            } else if ch.selected {
                COOL
            } else {
                WHITE
            };
            self.rect(
                146.,
                y,
                6.,
                ROW_FACE - 10.,
                if on {
                    GOLD
                } else if ch.selected {
                    COOL
                } else {
                    STEEL
                },
            );
            let shift = if on && v.fx {
                (v.time * 4.).sin() * 2.
            } else {
                0.
            };
            if on {
                self.light([215., y, 214., 39.], GOLD, 0.13);
            }
            let font = if crate::MOBILE { 22. } else { 18. };
            if let Some(binding) = &ch.binding {
                self.fit(165., y - font * 0.5, 311., font, color, &ch.label);
                self.prompt(546., y, 112., 28., binding);
            } else if let Some(n) = system_choice(&ch.action) {
                self.system_art(n, [176., y], 38., 0., color);
                self.fit(202., y - font * 0.5, 403., font, color, &ch.label);
            } else {
                self.fit(165., y - font * 0.5, 441., font, color, &ch.label);
            }
            if ch.disabled {
                self.glyph(
                    [625., y, 16., 16.],
                    DIM,
                    [0x3c, 0x66, 0x66, 0xff, 0xe7, 0xe7, 0xff, 0],
                );
                continue;
            }
            self.text(
                618. + shift,
                y - 8.,
                16.,
                color,
                if ch.selected {
                    "*"
                } else if on {
                    ">"
                } else {
                    " "
                },
            );
        }
        if !menu.back.is_empty() {
            self.switch_plate([230., 613., 190., FOOT], RECESS, EDGE);
            if !crate::MOBILE || menu.pad.is_some() {
                self.prompt(186., 613., 66., 25., &Binding::menu(menu.pad, false));
            }
            self.caption(
                if crate::MOBILE && menu.pad.is_none() {
                    230.
                } else {
                    263.
                },
                613.,
                94.,
                16.,
                WHITE,
                if home { "EXIT" } else { "BACK" },
            );
        }
        if menu.items.len() > PAGE {
            self.switch_plate([449., 613., 101., FOOT], RECESS, EDGE);
            self.switch_plate([599., 613., 101., FOOT], RECESS, EDGE);
            self.fit(
                411.,
                605.,
                77.,
                16.,
                if start > 0 { WHITE } else { DIM },
                "< PREV",
            );
            self.fit(
                563.,
                605.,
                77.,
                16.,
                if start + PAGE < menu.items.len() {
                    WHITE
                } else {
                    DIM
                },
                "NEXT >",
            );
            self.fit(
                508.,
                607.,
                36.,
                13.,
                LABEL,
                &format!("{}/{}", start / PAGE + 1, menu.items.len().div_ceil(PAGE)),
            );
        }
        self.rect(913., 403., 474., 458., NAVY);
        self.rect(913., 251., 466., 145., RECESS);
        let choice = menu.items.get(focus);
        if let Some(pay) = menu.payout {
            use super::instruments::Resource;
            for (x, icon, title, value, ink) in [
                (
                    761.,
                    Resource::Funds,
                    "CARRY",
                    format!("${}", pay.carry),
                    COOL,
                ),
                (
                    913.,
                    Resource::Scrap,
                    "EARNED",
                    format!("+{}", pay.earned),
                    GOLD,
                ),
                (
                    1065.,
                    Resource::Scrap,
                    "REFIT BANK",
                    pay.balance.to_string(),
                    GOLD,
                ),
            ] {
                self.light([x, 218., 104., 66.], ink, 0.17);
                self.resource_icon(icon, [x, 213.], 32., ink);
                self.caption(x, 250., 136., 15., LABEL, title);
                self.caption(x, 284., 136., 28., ink, &value);
            }
        } else if let Some(label) = menu.medal {
            self.award_badge(10, award_age, Some(label));
        } else if let Some(n) = menu.flight {
            self.wings(n, award_age);
        } else if let Some(i) = choice.and_then(|c| system_choice(&c.action)).or_else(|| {
            crate::progression::SYSTEMS
                .iter()
                .position(|&s| s == menu.title)
        }) {
            let age = if v.fx { v.time % 3. } else { 0. };
            self.light([913., 249., 345., 142.], COOL, 0.23);
            self.system_art(i, [913., 242.], 102., age, COOL);
            for side in [-1., 1.] {
                for n in 0..4 {
                    self.rect(
                        913. + side * (91. + n as f32 * 16.),
                        246.,
                        7.,
                        24. - n as f32 * 4.,
                        STEEL,
                    );
                }
            }
            let name = crate::progression::SYSTEMS[i].to_uppercase();
            self.lettering([913., 296.], [12., 14.], true, COOL, &name);
        } else {
            let art = choice.map_or("", |i| &i.action);
            // Expose the same markings on the belt selector, guide and draft
            // that the player will see in the launcher and on fractured cargo.
            let label = choice.map_or("", |ch| ch.label.as_str());
            let material = crate::model::FINISHES
                .iter()
                .position(|name| {
                    [menu.title.as_str(), label].iter().any(|s| {
                        s.split_whitespace()
                            .any(|word| word.eq_ignore_ascii_case(name))
                    })
                })
                .unwrap_or(0) as u8;
            let equipment = art.contains("workshop")
                || menu.title.contains("Workshop")
                || menu.title == "Refit yard";
            let poses = if equipment {
                [5, 2, 6]
            } else if art.contains("contract") {
                [3, 2, 4]
            } else {
                [1, 0, 6]
            };
            for (i, shape) in poses.into_iter().enumerate() {
                let x = [752., 914., 1070.][i];
                let lift = if v.fx {
                    2. * (v.time * 1.7 + i as f32).sin()
                } else {
                    0.
                };
                let finish = if label == "All materials" {
                    [1, 2, 3][i]
                } else {
                    material
                };
                let glow = if finish == crate::model::VOLATILE {
                    HOT
                } else if i == 1 {
                    GOLD
                } else {
                    COOL
                };
                self.light([x, 251., 151., 141.], glow, 0.09);
                if equipment {
                    self.rig_part([1, 2, 4][i], x, 251. + lift);
                    self.fit(
                        x - 40.,
                        289.,
                        84.,
                        13.,
                        LABEL,
                        ["LAUNCH", "PRESS", "POWER"][i],
                    );
                } else {
                    self.preview(
                        shape,
                        finish,
                        0,
                        [x, 250. + lift],
                        if i == 1 { 39. } else { 35. },
                    );
                }
            }
        }
        self.rect(913., 322., 466., 3., IRON);
        self.paragraph(696., 342., 436., 97., LABEL, &menu.info);
        if let Some(ch) = choice {
            self.fit(
                696.,
                448.,
                435.,
                17.,
                if ch.selected { COOL } else { GOLD },
                &ch.label.to_uppercase(),
            );
            if let Some(binding) = &ch.binding {
                self.prompt(781., 533., 164., 50., binding);
                self.fit(885., 522., 237., 21., WHITE, binding.name());
            } else {
                self.paragraph(696., 480., 435., 142., WHITE, &ch.detail);
            }
        }
        self.menu_footer(menu);
    }

    fn menu_footer(&mut self, menu: &Menu) {
        let touch = crate::MOBILE && menu.pad.is_none();
        if touch && !menu.is_draft() {
            return;
        }
        self.rect(640., 681., 1080., 38., NAVY);
        if touch {
            self.caption(640., 681., 500., 16., WHITE, "TAP A CARD TO CHOOSE");
            return;
        }
        let draft = menu.is_draft();
        let paged = menu.items.len() > PAGE;
        let x = if draft || paged { 640. } else { 755. };
        self.caption(
            x - 235.,
            681.,
            215.,
            16.,
            LABEL,
            if draft {
                "<  >  CHOOSE"
            } else {
                "UP / DOWN   SELECT"
            },
        );
        self.prompt(x - 45., 681., 76., 26., &Binding::menu(menu.pad, true));
        self.fit(
            x + 4.,
            673.,
            120.,
            16.,
            WHITE,
            if draft { "TOGGLE" } else { "CONFIRM" },
        );
        if draft || paged {
            self.caption(
                x + 259.,
                681.,
                225.,
                16.,
                LABEL,
                if draft {
                    "DOWN   GO TO LAUNCH"
                } else {
                    "<  >   PAGE"
                },
            );
        }
    }
}
#[test]
fn pages_keep_hit_targets_and_focus_aligned() {
    use crate::campaign::Choice;
    let menu = Menu {
        items: vec![Choice::default(); 19],
        ..Default::default()
    };
    for focus in 0..19 {
        let y = 174. + ROW * (0.5 + (focus % PAGE) as f32);
        assert!(matches!(hit(&menu,focus,214.,y),Some(Hit::Row(i)) if i==focus));
    }
    assert!(hit(&menu, 18, 214., 560.).is_none());
}

#[test]
fn draft_cards_and_launch_have_separate_hit_regions() {
    use crate::campaign::Choice;
    let menu = Menu::new("Hazard draft")
        .item(Choice::new("Fuel Levy", "run:pick:1"))
        .item(Choice::new("Crosswind", "run:pick:3"))
        .item(Choice::new("Launch bay 2", "run:launch").disabled(true));
    for (x, y, row) in [(390., 298., 0), (900., 298., 1), (640., 580., 2)] {
        assert!(matches!(hit(&menu,0,x,y),Some(Hit::Row(i)) if i==row));
    }
    assert!(hit(&menu, 0, 640., 298.).is_none());
}

impl Batch {
    fn draft_choices(&mut self, menu: &Menu, focus: usize, v: &View) {
        for (i, &[x, y, w, h]) in DRAFT[..2].iter().enumerate() {
            let ch = &menu.items[i];
            let on = i == focus;
            let ink = if ch.selected { COOL } else { GOLD };
            self.switch_plate(
                [x, y, w, h],
                NAVY,
                if on {
                    GOLD
                } else if ch.selected {
                    COOL
                } else {
                    EDGE
                },
            );
            self.rect(x, 245., w - 16., 122., if on { 0x39293a } else { RECESS });
            self.rect(x, 306., w - 16., 3., if ch.selected { COOL } else { STEEL });
            let left = x - w / 2. + 20.;
            self.fit(
                left,
                194.,
                114.,
                15.,
                if on { GOLD } else { LABEL },
                if i == 0 { "01" } else { "02" },
            );
            if ch.selected {
                self.fit(x + 118., 194., 114., 15., COOL, "SELECTED");
            }
            let age = if v.fx && on { v.time % 2. } else { 0. };
            self.light([x, 238., 293., 120.], ink, if on { 0.21 } else { 0.09 });
            let id = ch
                .action
                .rsplit(':')
                .next()
                .and_then(|n| n.parse::<usize>().ok())
                .unwrap_or_default();
            let inspection = menu.title == "Final Inspection";
            // Each clause shows its actual material or the machinery it changes.
            let material = if inspection {
                match id {
                    6 | 7 => 3,
                    8 | 9 | 19 => 1,
                    10 | 11 => 4,
                    12 | 13 => 2,
                    14 | 15 => 5,
                    _ => 0,
                }
            } else {
                [0, 0, 0, 0, 0, 3, 1, 4, 2, 5, 6]
                    .get(id)
                    .copied()
                    .unwrap_or(0)
            };
            if material != 0 {
                let lift = if on && v.fx {
                    (v.time * 3.).sin() * 3.
                } else {
                    0.
                };
                self.preview(1, material, 0, [x, 241. + lift], 49.);
            } else if inspection && id == 18 {
                for (j, m) in [1, 3, 2].into_iter().enumerate() {
                    self.preview(1, m, 0, [x - 81. + j as f32 * 81., 242.], 31.);
                }
            } else {
                let part = if inspection {
                    match id {
                        0 => 5,
                        1 => 4,
                        2 | 3 => 8,
                        4 | 16 => 2,
                        5 => 0,
                        _ => 6,
                    }
                } else {
                    id.min(4) + 5
                };
                self.equipment(part, x, 241., 108., age);
            }
            self.fit(
                left,
                323.,
                w - 40.,
                22.,
                if on { GOLD } else { WHITE },
                &ch.label.to_uppercase(),
            );
            self.paragraph(
                left,
                361.,
                w - 40.,
                89.,
                if on || ch.selected { WHITE } else { LABEL },
                &ch.detail,
            );
        }
        self.rect(640., 512., 1006., 72., NAVY);
        self.fit(155., 504., 118., 15., LABEL, "NEXT BAY");
        let preview = &menu.items[2].detail;
        if preview.len() <= 65 {
            self.fit(281., 504., 838., 16., WHITE, preview);
        } else {
            self.paragraph(281., 485., 838., 57., WHITE, preview);
        }
        let [x, y, w, h] = DRAFT[2];
        let go = &menu.items[2];
        let ink = if go.disabled { STEEL } else { COOL };
        self.switch_plate(
            [x, y, w, h],
            if focus == 2 && !go.disabled {
                COOL
            } else {
                NAVY
            },
            if focus == 2 { GOLD } else { ink },
        );
        let label = go.label.to_uppercase();
        self.lettering(
            [x, y - 11.],
            [18., 22.],
            true,
            if go.disabled {
                LABEL
            } else if focus == 2 {
                NAVY
            } else {
                COOL
            },
            &label,
        );
        self.menu_footer(menu);
    }
}
