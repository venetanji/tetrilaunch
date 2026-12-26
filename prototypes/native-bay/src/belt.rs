use super::{Batch, Scene, COOL, EDGE, GOLD, HOT, IRON, LABEL, NAVY, RECESS, STEEL, WHITE};

// Separate setup, rotation, consumables and pause by one gutter.
const CENTERS: [f32; 6] = [72., 154., 222., 304., 372., 454.];
const RACK_Y: f32 = 586.;
pub fn control_at(x: f32, y: f32) -> Option<usize> {
    CENTERS
        .iter()
        .position(|cx| (x - cx).abs() < 31. && (y - RACK_Y).abs() < 26.)
}

const HINTS: [&str; 6] = [
    "TAB  BUILD",
    "Q  ROTATE RIGHT",
    "E  ROTATE LEFT",
    "B  BOND BREAKER",
    "X  DEMOLITION",
    "P  PAUSE",
];

const SETUP: [(&str, &str); 10] = [
    ("BAY EXTENSION", "+2 CELLS / +4 LOAD"),
    ("LAUNCHER COILS", "+6% SPEED / -20% WIND"),
    ("PRESS HYDRAULICS", "+8% SPEED / +60% ASSIST"),
    ("LOADER MAGAZINE", "15% FASTER RELOAD"),
    ("REACTOR OUTPUT", "+$60 START / +$15 ROW"),
    ("TARGET RISE", "+$300 TARGET"),
    ("FUEL LEVY", "+$1 PER SHOT"),
    ("SHIFT CUT", "-1 SECOND"),
    ("CROSSWIND", "RIGHTWARD DRIFT"),
    ("SWEEPER DETAIL", "+8% SPEED / -1 OPEN CELL"),
];
impl Batch {
    pub(super) fn belt(&mut self, scene: &Scene) {
        // A vertical intake leaves enough room for a full four-wide bar.
        // The shipment nearest the breech feeds it first.
        self.rod([52., 209.], [145., 288.], 40., NAVY);
        self.rod([52., 209.], [145., 288.], 32., STEEL);
        for i in 0..4 {
            let x = 62. + i as f32 * 16.;
            let y = 216. + i as f32 * 14.;
            self.rod([x - 8., y + 9.], [x + 8., y - 9.], 4., IRON);
        }
        self.casing(61., 143., 110., 170.);
        self.condensed(36., 74., 12., 14., GOLD, "NEXT");
        for (i, &shape) in scene.queue[..2].iter().enumerate() {
            let y = 185. - i as f32 * 60.;
            self.rect(61., y, 92., 54., NAVY);
            if scene.hud.is_none() {
                self.preview(shape, scene.finish, 0, [61., y], 21.);
            } else if i == 0 {
                if shape == 254 {
                    self.text(49., y - 12., 24., LABEL, "?");
                } else {
                    self.load(
                        shape,
                        scene.queue_finish[i],
                        scene.queue_rotation[i],
                        &scene.preview_cells,
                        [61., y],
                        17.,
                    );
                }
            } else {
                self.fit(20., y - 15., 82., 13., LABEL, "LOADED");
                let color = if scene.finish == 2 { HOT } else { COOL };
                let label = if scene.active == 1 {
                    "BOMB"
                } else if scene.pieces_left == 0 {
                    "EMPTY"
                } else {
                    crate::model::FINISHES[scene.finish as usize]
                };
                self.fit(20., y + 2., 82., 14., color, label);
            }
        }
        for x in [52., 61., 70.] {
            self.rect(x, 155., 6., 2., IRON);
        }
        self.machine([53., 334., 90., 90.], [256, 0, 64, 64], 0.);
    }

    pub(super) fn rack(&mut self, s: &Scene, campaign: bool, hovered: Option<usize>) {
        if !campaign {
            self.casing(61., 29., 110., 44.);
            self.condensed(23., 16., 11., 12., GOLD, "C CARGO");
            let label = crate::model::FINISHES[s.finish as usize];
            self.condensed(61. - label.len() as f32 * 5., 30., 10., 12., WHITE, label);
        }
        let y = RACK_Y;
        self.rect(300., y, 534., 54., NAVY);
        self.rect(300., y + 1., 530., 48., RECESS);
        for x in [113., 263., 413.] {
            self.rect(x, y, 2., 32., EDGE);
        }
        if campaign {
            // No consumables on a shift. Cover their two cutouts with a grille.
            for i in 0..10 {
                self.rect(284. + 12. * i as f32, y, 6., 24., NAVY);
            }
        }
        for (i, (&x, hint)) in CENTERS.iter().zip(HINTS).enumerate() {
            if campaign && (i == 3 || i == 4) {
                continue;
            }
            let hint = if campaign && i == 0 {
                "TAB  PRACTICE"
            } else {
                hint
            };
            let selected = hovered == Some(i);
            let armed = i == 4 && s.active == 1;
            let stock = match i {
                3 => Some(s.charges[0]),
                4 => Some(s.charges[1]),
                _ => None,
            };
            let color = match i {
                _ if stock == Some(0) => IRON,
                1 | 2 => COOL,
                3 => GOLD,
                4 => HOT,
                _ => WHITE,
            };
            let face = if armed {
                0x733422
            } else if selected {
                EDGE
            } else {
                NAVY
            };
            self.switch_plate(
                [x, y, 60., 46.],
                face,
                if armed || selected { color } else { EDGE },
            );
            let cy = y;
            match i {
                0 => self.glyph(
                    [x, y, 24., 24.],
                    color,
                    [0x20, 0xb0, 0xf0, 0x78, 0x1c, 0x0e, 0x07, 0x02],
                ),
                3 | 4 => {
                    let start = self.0.len();
                    self.system_art(i + 2, [x - 8., y], 31., 0., color);
                    if stock == Some(0) {
                        self.fade_from(start, 0.5);
                    }
                }
                _ => self.control_symbol([x, y], 28., i == 5, i == 2),
            }
            if let Some(n) = stock {
                self.condensed(x + 9., cy - 7., 12., 14., color, &n.to_string());
            }
            if selected {
                let w = hint.len() as f32 * 12.;
                let mid = x.clamp(46. + w / 2., 554. - w / 2.);
                self.rect(mid, y - 41., w + 22., 22., NAVY);
                self.condensed(mid - w / 2., y - 48., 12., 14., WHITE, hint);
            }
        }
    }

    pub(super) fn setup(&mut self, build: crate::model::Build) {
        let draft = build.mods;
        self.shape([640., 360., 1280., 720.], NAVY, 0.).color[3] = 198;
        self.casing(640., 360., 1020., 562.);
        self.text(178., 117., 28., WHITE, "PRACTICE");
        let economy = crate::sim::Economy::for_tier(build.tier);
        self.condensed(
            525.,
            122.,
            13.,
            17.,
            GOLD,
            &format!(
                "${} SHOT  ${} LOST",
                economy.cost + i32::from(draft[6]),
                economy.fine
            ),
        );
        for (x, glyph) in [(852., "<"), (1070., ">")] {
            self.switch_plate([x, 130., 52., 46.], RECESS, COOL);
            self.text(x - 10., 120., 20., COOL, glyph);
        }
        self.text(898., 121., 18., WHITE, &format!("TIER {:02}", build.tier));
        self.condensed(178., 191., 16., 20., COOL, "SYSTEMS");
        self.condensed(665., 191., 16., 20., HOT, "NOTCHES");
        for (i, (name, effect)) in SETUP.iter().enumerate() {
            let x = if i < 5 { 178. } else { 665. };
            let y = 242. + (i % 5) as f32 * 60.;
            let c = if draft[i] {
                if i < 5 {
                    COOL
                } else {
                    HOT
                }
            } else {
                LABEL
            };
            self.switch_plate([x + 216., y + 26., 445., 52.], RECESS, c);
            self.rect(x + 18., y + 26., 30., 30., c);
            self.text(x + 10., y + 18., 16., NAVY, &((i + 1) % 10).to_string());
            if i < 5 {
                self.system_art(i, [x + 67., y + 26.], 48., 0., c);
            } else {
                self.setup_part(i, x + 67., y + 26.);
            }
            self.condensed(x + 97., y + 8., 14., 16., c, name);
            self.condensed(x + 97., y + 30., 11., 13., WHITE, effect);
            self.text(
                x + 381.,
                y + 17.,
                15.,
                c,
                if draft[i] { "ON" } else { "OFF" },
            );
        }
        self.condensed(178., 578., 14., 16., LABEL, "ESC  CANCEL");
        self.condensed(477., 578., 14., 16., GOLD, "N  NEW SHIFT");
        self.condensed(830., 578., 14., 16., COOL, "ENTER  PRACTICE");
    }
}
