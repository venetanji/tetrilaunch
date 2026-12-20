use super::{Batch, Scene, View, COOL, EDGE, GOLD, HOT, LABEL, NAVY, RECESS, STEEL, WHITE};
use crate::{
    draft::Hazard,
    run::{Run, LAST, PER_LINE},
    session::{Action, Phase, Session},
    Key,
};

#[derive(Clone, Copy)]
struct Area(f32, f32, f32, f32);
impl Area {
    fn contains(self, x: f32, y: f32) -> bool {
        (self.0 - x).abs() <= self.2 / 2. && (self.1 - y).abs() <= self.3 / 2.
    }
    fn hovered(self, v: &View) -> bool {
        v.pointer.is_some_and(|[x, y]| self.contains(x, y))
    }
}
const FUEL: Area = Area(642., 333., 248., 200.);
const CLOCK: Area = Area(924., 333., 248., 200.);
const PLUS: Area = Area(1007., 326., 74., 66.);
const MINUS: Area = Area(1007., 402., 74., 66.);
const GO: Area = Area(783., 553., 528., 62.);
const AGAIN: Area = Area(640., 482., 434., 62.);

pub fn menu_click(phase: Phase, x: f32, y: f32) -> Option<Action> {
    match phase {
        Phase::Draft(_) if FUEL.contains(x, y) => Some(Action::Select(Hazard::Fuel)),
        Phase::Draft(_) if CLOCK.contains(x, y) => Some(Action::Select(Hazard::Time)),
        Phase::Refit(_) if PLUS.contains(x, y) => Some(Action::Add),
        Phase::Refit(_) if MINUS.contains(x, y) => Some(Action::Undo),
        Phase::Refit(_) | Phase::Draft(Some(_)) if GO.contains(x, y) => Some(Action::Confirm),
        Phase::Complete if AGAIN.contains(x, y) => Some(Action::New),
        Phase::Lost if AGAIN.contains(x, y) => Some(Action::Retry),
        _ => None,
    }
}

pub fn menu_key(phase: Phase, k: Key) -> Option<Action> {
    use Key::*;
    match (phase, k) {
        (Phase::Draft(_), ArrowLeft | Digit1) => Some(Action::Select(Hazard::Fuel)),
        (Phase::Draft(_), ArrowRight | Digit2) => Some(Action::Select(Hazard::Time)),
        (Phase::Refit(_), ArrowRight | ArrowUp | Equal | NumpadAdd) => Some(Action::Add),
        (Phase::Refit(_), ArrowLeft | ArrowDown | Minus | NumpadSubtract | Backspace) => {
            Some(Action::Undo)
        }
        (Phase::Refit(_) | Phase::Draft(Some(_)), Enter) => Some(Action::Confirm),
        (Phase::Lost, KeyR | Enter) => Some(Action::Retry),
        (Phase::Complete, KeyR | Enter) | (Phase::Lost, KeyN) => Some(Action::New),
        _ => None,
    }
}

fn rank(n: u8) -> &'static str {
    ["-", "I", "II", "III"][n as usize]
}
fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

#[derive(Clone, Copy)]
enum Part {
    Reactor,
    Fuel,
    Watch,
}
impl Batch {
    fn part(&mut self, p: Part, x: f32, y: f32, size: f32, age: f32) {
        let (strip, edges, frames) = match p {
            Part::Reactor => (0, [500, 720, 900, 1180], [0, 1, 2, 3]),
            Part::Fuel => (1, [460, 630, 790, 1030], [0, 1, 2, 3]),
            Part::Watch => (2, [410, 590, 800, 990], [0, 3, 2, 1]),
        };
        let frame = edges
            .iter()
            .position(|&ms| age * 1000. < ms as f32)
            .map_or(0, |i| frames[i]);
        self.sprite(
            [x, y, size, size],
            [192 * strip + 48 * frame, 456, 48, 48],
            0.,
        );
    }
    fn center(&mut self, x: f32, y: f32, size: f32, c: u32, label: &str) {
        self.text(x - label.len() as f32 * size / 2., y, size, c, label)
    }
    fn keycap(&mut self, r: Area, label: &str, on: bool, v: &View) {
        let (ink, paint) = if !on {
            (LABEL, STEEL)
        } else if r.hovered(v) {
            (NAVY, WHITE)
        } else {
            (NAVY, COOL)
        };
        self.rect(r.0, r.1 + 4., r.2, r.3, NAVY);
        self.rect(r.0, r.1, r.2, r.3, paint);
        self.center(r.0, r.1 - 9., 18., ink, label);
    }
    pub(super) fn run_plate(&mut self, s: &Scene, run: Run, v: &View) {
        self.casing(300., 667., 534., 66.);
        self.condensed(
            52.,
            659.,
            14.,
            17.,
            COOL,
            &format!("BAY {}/{}", run.bay, LAST),
        );
        self.condensed(165., 659., 13., 17., WHITE, run.name());
        self.condensed(
            427.,
            659.,
            12.,
            17.,
            GOLD,
            &format!("SCRAP {:03}", run.scrap + s.lines * PER_LINE),
        );
        self.part(
            Part::Reactor,
            305.,
            586.,
            44.,
            if v.fx { v.time } else { 0. },
        );
        for i in 0..3 {
            self.rect(
                344. + i as f32 * 18.,
                586.,
                12.,
                18.,
                if i < run.reactor { GOLD } else { EDGE },
            );
        }
    }
    pub(super) fn station(&mut self, session: Session, scene: &Scene, v: &View) {
        self.shape([640., 360., 1280., 720.], NAVY, 0.).color[3] = 188;
        let run = session.run;
        let age = if v.fx { v.time - session.opened } else { 0. };
        if matches!(session.phase, Phase::Complete | Phase::Lost) {
            let won = session.phase == Phase::Complete;
            let (title, c) = if won {
                ("SHIFT COMPLETE", COOL)
            } else if scene.seconds == 0 {
                ("TIME UP", HOT)
            } else if scene.funds < scene.cost {
                ("OUT OF FUNDS", HOT)
            } else {
                ("BAY FULL", HOT)
            };
            self.casing(640., 360., 740., 432.);
            self.center(
                640.,
                190.,
                16.,
                GOLD,
                &format!("BAY {:02}  /  {}", run.bay, run.name()),
            );
            self.center(640., 238., 34., c, title);
            self.center(
                640.,
                306.,
                19.,
                WHITE,
                &format!("${}  /  ${}", scene.funds, scene.target),
            );
            let lines = if won { run.lines } else { scene.lines };
            let stats = if won {
                format!("{lines} ROWS   {} SCRAP LEFT", run.scrap)
            } else {
                format!("{lines} ROWS   {} LOST", scene.lost)
            };
            self.center(640., 350., 16., LABEL, &stats);
            self.center(
                640.,
                391.,
                14.,
                GOLD,
                &format!(
                    "REACTOR {}    LEVY {}    CUT {}",
                    rank(run.reactor),
                    run.levy,
                    run.cut
                ),
            );
            self.keycap(
                AGAIN,
                if won {
                    "ENTER  NEW SHIFT"
                } else {
                    "ENTER  RETRY BAY"
                },
                true,
                v,
            );
            if !won {
                self.center(640., 533., 13., LABEL, "N  NEW SHIFT");
            }
            return;
        }
        let Some(receipt) = session.receipt else {
            return;
        };
        self.casing(640., 360., 938., 532.);
        self.rect(341., 360., 246., 448., NAVY);
        self.rect(341., 139., 246., 6., GOLD);
        self.center(
            341.,
            176.,
            17.,
            COOL,
            &format!("BAY {:02} SOLD", receipt.bay),
        );
        self.center(341., 214., 24., WHITE, &format!("${}", receipt.funds));
        self.center(
            341.,
            253.,
            13.,
            LABEL,
            &format!("QUOTA  ${}", receipt.target),
        );
        for (y, name, val) in [
            (305., "CARRY", format!("+${}", run.carry)),
            (350., "ROWS", receipt.lines.to_string()),
            (395., "EARNED", format!("+{}", receipt.earned)),
        ] {
            self.text(235., y, 14., LABEL, name);
            self.condensed(442. - val.len() as f32 * 16., y - 1., 16., 18., WHITE, &val);
        }
        for i in 0..15 {
            self.rect(237. + i as f32 * 15., 451., 9., 3., EDGE);
        }
        self.center(341., 481., 14., GOLD, "SCRAP BANK");
        self.center(341., 515., 29., GOLD, &run.scrap.to_string());
        self.condensed(
            520.,
            148.,
            14.,
            16.,
            COOL,
            &format!("NEXT   {:02} / {:02}    {}", run.bay, LAST, run.name()),
        );
        let base = run.config();
        match session.phase {
            Phase::Draft(selected) => {
                self.text(520., 185., 26., WHITE, "CHOOSE A HAZARD");
                let mut card = |area: Area, h: Hazard, p: Part, name: &str, delta: String| {
                    let picked = selected == Some(h);
                    let line = if picked {
                        GOLD
                    } else if area.hovered(v) {
                        WHITE
                    } else {
                        EDGE
                    };
                    self.rect(area.0, area.1, area.2, area.3, line);
                    self.rect(
                        area.0,
                        area.1,
                        area.2 - 8.,
                        area.3 - 8.,
                        if picked { RECESS } else { NAVY },
                    );
                    self.part(p, area.0, 296., 94., if picked { age } else { 0. });
                    self.center(area.0, 352., 16., if picked { GOLD } else { WHITE }, name);
                    self.center(area.0, 390., 15., HOT, &delta);
                };
                let fuel = Hazard::Fuel.apply(run).config();
                let time = Hazard::Time.apply(run).config();
                card(
                    FUEL,
                    Hazard::Fuel,
                    Part::Fuel,
                    "1  FUEL LEVY",
                    format!("+${} PER SHOT", fuel.cost - base.cost),
                );
                card(
                    CLOCK,
                    Hazard::Time,
                    Part::Watch,
                    "2  SHIFT CUT",
                    format!("-{} SEC", base.seconds - time.seconds),
                );
                if let Some(quote) = session.preview() {
                    let next = quote.config();
                    self.center(
                        783.,
                        467.,
                        15.,
                        WHITE,
                        &format!(
                            "SHOT  ${}    TIME  {}    ROW  ${}",
                            next.cost,
                            clock(next.seconds),
                            next.row
                        ),
                    );
                } else {
                    self.center(783., 467., 14., LABEL, "YOUR PICK LASTS ALL SHIFT");
                }
                self.keycap(GO, "ENTER   LAUNCH BAY", selected.is_some(), v);
            }
            Phase::Refit(add) => {
                let staged = session.preview().unwrap();
                let next = staged.config();
                self.text(520., 185., 26., WHITE, "YARD REFIT");
                self.rect(732., 334., 426., 202., NAVY);
                self.part(Part::Reactor, 596., 334., 128., age);
                self.text(676., 268., 15., GOLD, "REACTOR OUTPUT");
                self.text(
                    676.,
                    308.,
                    19.,
                    WHITE,
                    &if add == 0 {
                        format!("MOUNTED {}", rank(run.reactor))
                    } else {
                        format!("{} > {}", rank(run.reactor), rank(staged.reactor))
                    },
                );
                self.condensed(
                    676.,
                    352.,
                    13.,
                    16.,
                    COOL,
                    &format!("FUNDS ${} > ${}", base.funds, next.funds),
                );
                self.condensed(
                    676.,
                    384.,
                    13.,
                    16.,
                    COOL,
                    &format!("ROW   ${} > ${}", base.row, next.row),
                );
                let price = crate::refit::next_price(staged.reactor);
                let affordable = price.is_some_and(|n| n <= staged.scrap);
                self.center(
                    1007.,
                    251.,
                    14.,
                    if price.is_some() && !affordable {
                        HOT
                    } else {
                        GOLD
                    },
                    &price.map_or_else(|| "MAX".into(), |n| format!("{n} SCR")),
                );
                self.keycap(PLUS, "+", affordable, v);
                self.keycap(MINUS, "-", add > 0, v);
                self.center(
                    783.,
                    467.,
                    16.,
                    WHITE,
                    &format!(
                        "SPEND {}    SCRAP LEFT {}",
                        run.scrap - staged.scrap,
                        staged.scrap
                    ),
                );
                self.keycap(
                    GO,
                    if add == 0 {
                        "ENTER   SKIP REFIT"
                    } else {
                        "ENTER   INSTALL"
                    },
                    true,
                    v,
                );
            }
            _ => {}
        }
    }
}

#[test]
fn receipt_hit_boxes_and_keys_agree() {
    for (phase, x, y, key) in [
        (Phase::Draft(None), 642., 333., Key::Digit1),
        (Phase::Draft(None), 924., 333., Key::Digit2),
        (Phase::Refit(0), 1007., 326., Key::ArrowRight),
        (Phase::Refit(1), 1007., 402., Key::ArrowLeft),
        (Phase::Refit(1), 783., 553., Key::Enter),
        (Phase::Lost, 640., 482., Key::Enter),
    ] {
        assert_eq!(menu_click(phase, x, y), menu_key(phase, key));
        assert!(menu_click(phase, x, y).is_some());
    }
    assert_eq!(menu_click(Phase::Draft(None), 783., 553.), None);
    assert_eq!(menu_key(Phase::Draft(None), Key::Space), None);
}

#[test]
fn receipt_clicks_stay_with_the_button_until_the_player_aims() {
    use crate::{accept_pointer, LaunchClick, LaunchControl};
    for (phase, area, action) in [
        (Phase::Draft(Some(Hazard::Time)), GO, Action::Confirm),
        (Phase::Lost, AGAIN, Action::Retry),
        (Phase::Complete, AGAIN, Action::New),
    ] {
        let point = [area.0, area.1];
        let guard = Some(LaunchClick {
            control: LaunchControl::Campaign(phase, action),
            point,
        });
        let mut delayed = guard;
        // No deadline can re-arm an unmoved pointer, even with minor jitter.
        assert!(!accept_pointer(&mut delayed, point));
        assert!(!accept_pointer(&mut delayed, [point[0] + 1., point[1]]));
        assert!(!accept_pointer(&mut delayed, point));

        let mut immediate = guard;
        assert!(accept_pointer(&mut immediate, [1180., 560.]));
        assert!(accept_pointer(&mut immediate, point));
        let mut aimed_inside = guard;
        assert!(accept_pointer(
            &mut aimed_inside,
            [point[0] + 20., point[1]]
        ));

        // Keyboard confirmation did not use the pointer.
        assert!(accept_pointer(&mut None, point));
    }
}
