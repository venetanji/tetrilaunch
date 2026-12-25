// All rectangles are in the same 1280x720 coordinate system as the cannon.
use super::*;
use crate::campaign::Menu;

pub const PAGE: usize = 8;
pub enum Hit {
    Row(usize),
    Back,
    Page(isize),
    Beacon,
}
pub fn hit(m: &Menu, focus: usize, x: f32, y: f32) -> Option<Hit> {
    if m.title == "Tetrilaunch" && (x - 1099.).hypot(y - 94.) <= 26. {
        return Some(Hit::Beacon);
    }
    if (136.0..=650.).contains(&x) && (174.0..574.).contains(&y) {
        let i = focus / PAGE * PAGE + ((y - 174.) / 50.) as usize;
        return (i < m.items.len()).then_some(Hit::Row(i));
    }
    if (587.0..=640.).contains(&y) {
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

impl Batch {
    pub(super) fn fit(&mut self, x: f32, y: f32, max: f32, h: f32, c: u32, s: &str) {
        let clean = clean(s);
        let w = (max / clean.len().max(1) as f32).min(h * 0.85);
        self.condensed(x, y, w, h, c, &clean);
    }
    fn paragraph(&mut self, x: f32, y: f32, width: f32, height: f32, c: u32, s: &str) {
        let mut size = 16.;
        loop {
            let rows = wrap(s, (width / (size * 0.8)) as usize);
            if rows.len() as f32 * (size + 5.) <= height || size <= 9. {
                for (i, row) in rows.iter().enumerate() {
                    self.condensed(x, y + i as f32 * (size + 5.), size * 0.8, size, c, row);
                }
                return;
            }
            size -= 1.;
        }
    }
    pub(super) fn yard(&mut self, menu: &Menu, focus: usize, v: &View, award_age: f32) {
        let home = menu.title == "Tetrilaunch";
        self.shape([640., 360., 1280., 720.], 0x07071a, 0.).color[3] = if home { 65 } else { 149 };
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
        let start = focus / PAGE * PAGE;
        for (i, ch) in menu.items.iter().enumerate().skip(start).take(PAGE) {
            let y = 199. + 50. * (i - start) as f32;
            let on = i == focus;
            self.rect(393., y, 514., 44., if on { GOLD } else { EDGE });
            self.rect(393., y, 510., 40., if on { 0x3c3140 } else { NAVY });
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
                34.,
                if on {
                    GOLD
                } else if ch.selected {
                    COOL
                } else {
                    STEEL
                },
            );
            self.fit(163., y - 9., 444., 18., color, &ch.label);
            self.text(
                618.,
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
            self.rect(230., 613., 190., 40., STEEL);
            self.fit(
                157.,
                605.,
                159.,
                16.,
                WHITE,
                if home { "ESC  EXIT" } else { "ESC  BACK" },
            );
        }
        if menu.items.len() > PAGE {
            self.rect(449., 613., 101., 40., STEEL);
            self.rect(599., 613., 101., 40., STEEL);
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
        if let Some(n) = menu.flight {
            self.wings(n, award_age);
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
            self.paragraph(696., 480., 435., 142., WHITE, &ch.detail);
        }
        self.condensed(
            148.,
            675.,
            12.,
            14.,
            WHITE,
            "UP / DOWN   SELECT      ENTER   CONFIRM      LEFT / RIGHT   PAGE",
        );
    }
    pub(super) fn instruments(&mut self, s: &Scene, h: &crate::campaign::Hud, v: &View) {
        self.rect(300., 649., 532., 56., NAVY);
        for i in 0..10 {
            let x = 55. + i as f32 * 29.;
            let tier = h.rig[i];
            let color = if tier > 0 { COOL } else { STEEL };
            if tier > 0 && i < 5 {
                self.rig_part(i, x, 641.);
            } else {
                self.text(
                    x - 6.,
                    635.,
                    12.,
                    color,
                    ["B", "L", "H", "M", "R", "B", "D", "T", "C", "I"][i],
                );
            }
            for j in 0..3 {
                self.rect(
                    x - 7. + j as f32 * 7.,
                    661.,
                    5.,
                    5.,
                    if j < tier { GOLD } else { STEEL },
                );
            }
        }
        self.rect(344., 649., 2., 36., EDGE);
        let hazards = h
            .hazards
            .iter()
            .zip(["Q", "$", "T", "W", "P", "C", "R", "S", "V", "T", "M"])
            .filter(|(n, _)| **n > 0)
            .map(|(n, id)| format!("{id}{n}"))
            .collect::<Vec<_>>()
            .join(" ");
        self.fit(
            358.,
            631.,
            196.,
            15.,
            HOT,
            if hazards.is_empty() {
                "NO HAZARDS"
            } else {
                &hazards
            },
        );
        self.fit(
            358.,
            653.,
            196.,
            14.,
            GOLD,
            &format!("SCRAP {}", h.reserve + s.scrap as i32),
        );
        self.rect(300., 693., 532., 24., NAVY);
        self.fit(45., 685., 365., 16., WHITE, &h.title);
        self.fit(
            431.,
            686.,
            126.,
            14.,
            if s.wind < 0. { HOT } else { COOL },
            &s.survey.map_or_else(
                || format!("WIND {:+.2}", s.wind),
                |w| format!("WIND {:+.2} AVG {:+.2}", s.wind, w),
            ),
        );
        if !h.objective.is_empty() && s.menu.is_none() {
            self.casing(402., 41., 526., 66.);
            self.paragraph(155., 23., 493., 40., WHITE, &h.objective);
        }
        if s.objective_goal > 0 && s.target > 0 && s.target != i32::MAX && v.hovered.is_none() {
            self.rect(301., 543., 525., 21., NAVY);
            self.fit(
                47.,
                537.,
                490.,
                14.,
                if s.objective_current >= s.objective_goal {
                    COOL
                } else {
                    GOLD
                },
                &format!(
                    "GOAL {}/{}    {}",
                    s.objective_current, s.objective_goal, s.hint
                ),
            );
        } else if !s.hint.is_empty() && v.hovered.is_none() {
            self.rect(301., 543., 525., 21., NAVY);
            self.fit(47., 537., 490., 14., GOLD, &s.hint);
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
        let y = 199. + 50. * (focus % 8) as f32;
        assert!(matches!(hit(&menu,focus,214.,y),Some(Hit::Row(i)) if i==focus));
    }
    assert!(hit(&menu, 18, 214., 370.).is_none());
}
