use super::{Batch, Scene, COOL, EDGE, GOLD, HOT, IRON, LABEL, NAVY, RECESS, STEEL, WHITE};

pub fn key_x(i: usize) -> f32 {
    76. + i as f32 * 90.
}

const SETUP: [(&str, &str); 10] = [
    ("BAY EXTENSION", "+2 OPEN CELLS"),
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
            self.preview(shape, scene.serial + i as u32 + 1, 0, [61., y], 21.);
        }
        for x in [52., 61., 70.] {
            self.rect(x, 155., 6., 2., IRON);
        }
        self.sprite([53., 334., 90., 90.], [352, 360, 64, 64], 0.);
    }

    pub(super) fn rack(&mut self, s: &Scene) {
        self.rect(301., 584., 534., 52., RECESS);
        self.rect(301., 559., 534., 2., EDGE);
        self.rect(70., 585., 52., 28., GOLD);
        self.condensed(52., 578., 12., 16., NAVY, "TAB");
        self.condensed(110., 578., 12., 16., WHITE, "BUILD");
        for (i, tag) in [
            "BAY", "COIL", "RAM", "LOAD", "PWR", "GOAL", "LEVY", "TIME", "WIND", "SWEEP",
        ]
        .iter()
        .enumerate()
        {
            let x = 195. + (i % 5) as f32 * 74.;
            let y = 566. + (i / 5) as f32 * 21.;
            let c = if i < 5 { COOL } else { HOT };
            self.rect(x, y + 6., 8., 8., if s.mods[i] { c } else { EDGE });
            self.condensed(x + 10., y, 10., 12., if s.mods[i] { c } else { LABEL }, tag);
        }

        for (i, (key, label)) in [
            ("Q", "ROT R"),
            ("E", "ROT L"),
            ("B", "BREAK"),
            ("X", "BLAST"),
            ("P", "PAUSE"),
            ("F11", "SCREEN"),
        ]
        .iter()
        .enumerate()
        {
            let x = key_x(i);
            let armed = i == 3 && s.active == 1;
            let color = match i {
                2 => GOLD,
                3 => HOT,
                0 | 1 => COOL,
                _ => WHITE,
            };
            self.rect(x, 651., 84., 62., NAVY);
            self.rect(x, 650., 78., 56., if armed { 0x733422 } else { STEEL });
            self.rect(x, 623., 76., 4., if armed { HOT } else { IRON });
            self.rect(x, 676., 76., 4., EDGE);
            let mut kx = x;
            if i == 2 || i == 3 {
                kx -= 15.;
                self.condensed(
                    x + 3.,
                    634.,
                    12.,
                    14.,
                    color,
                    &format!("x{}", s.charges[i - 2]),
                );
            }
            self.text(kx - key.len() as f32 * 9., 632., 18., color, key);
            let title = if armed {
                "ARMED"
            } else if (i == 2 || i == 3) && s.charges[i - 2] == 0 {
                "EMPTY"
            } else {
                *label
            };
            self.condensed(x - title.len() as f32 * 5.5, 657., 11., 12., WHITE, title);
        }
    }

    pub(super) fn setup(&mut self, draft: [bool; 10]) {
        self.shape([640., 360., 1280., 720.], NAVY, 0.).color[3] = 198;
        self.casing(640., 360., 1020., 562.);
        self.text(178., 117., 28., WHITE, "RUN BUILD");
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
            self.rect(x + 216., y + 26., 445., 52., RECESS);
            self.rect(x + 18., y + 26., 30., 30., c);
            self.text(x + 10., y + 18., 16., NAVY, &((i + 1) % 10).to_string());
            self.condensed(x + 47., y + 8., 14., 16., c, name);
            self.condensed(x + 47., y + 30., 11., 13., WHITE, effect);
            self.text(
                x + 381.,
                y + 17.,
                15.,
                c,
                if draft[i] { "ON" } else { "OFF" },
            );
        }
        self.condensed(178., 578., 14., 16., LABEL, "ESC  CANCEL");
        self.condensed(827., 578., 14., 16., COOL, "ENTER  RESTART BAY");
    }
}
