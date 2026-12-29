// Physical prompts share the original padChip vocabulary. Gameplay uses
// rebound actions, while menus always accept South and cancel with East.
use super::*;
use crate::campaign::{Binding, PadStyle};

impl Binding {
    pub(super) fn menu(style: Option<PadStyle>, confirm: bool) -> Self {
        match style {
            Some(pad) => Self::Pad(pad, u8::from(!confirm)),
            None => Self::Key(if confirm { "Enter" } else { "Esc" }.into()),
        }
    }
}

impl Batch {
    // Center a cap in its own slot. The different outlines distinguish
    // keyboard letters from controller buttons even without colour.
    pub(super) fn prompt(&mut self, x: f32, y: f32, width: f32, h: f32, input: &Binding) {
        let r = h * 0.5;
        let name = input.name();
        if name.is_empty() {
            return;
        }
        match *input {
            Binding::Pad(family, id @ 0..=3) => {
                self.circle(x, y + 1., r + 1., 0., NAVY);
                if family == PadStyle::Standard {
                    let ink = [0x82e693, 0xff866e, 0x81caff, 0xffd765][id as usize];
                    self.circle(x, y, r, 0., ink);
                    self.caption(x, y - 0.5, h * 0.7, h * 0.77, NAVY, name);
                } else {
                    self.circle(x, y, r, 1.25, 0x888ba5);
                    let ink = [0x88caff, 0xff807c, 0xffa1dd, 0x73edc7][id as usize];
                    let d = r * 0.47;
                    let w = (h * 0.095).max(1.8);
                    match id {
                        0 => {
                            for sign in [-1., 1.] {
                                self.rod([x - d, y - sign * d], [x + d, y + sign * d], w, ink);
                            }
                        }
                        1 => self.circle(x, y, d + w * 0.7, w, ink),
                        2 => {
                            for sign in [-1., 1.] {
                                self.rect(x + sign * d, y, w, 2. * d + w, ink);
                                self.rect(x, y + sign * d, 2. * d, w, ink);
                            }
                        }
                        _ => {
                            for sign in [-1., 1.] {
                                self.rod(
                                    [x, y - 1.21 * d],
                                    [x + sign * d * 1.16, y + 0.85 * d],
                                    w,
                                    ink,
                                );
                            }
                            self.rect(x, y + d * 0.81, 2.45 * d, w, ink);
                        }
                    }
                }
            }
            Binding::Pad(_, 9) => {
                self.circle(x, y, r, 0., WHITE);
                for offset in [-1., 0., 1.] {
                    self.rect(x, y + offset * h * 0.18, h * 0.54, h * 0.092, NAVY);
                }
            }
            _ => {
                let text = match name {
                    "ShiftLeft" => "LShift",
                    "ShiftRight" => "RShift",
                    "ControlLeft" => "LCtrl",
                    "ControlRight" => "RCtrl",
                    "AltLeft" => "LAlt",
                    "AltRight" => "RAlt",
                    "BracketLeft" => "[",
                    "BracketRight" => "]",
                    "Backquote" => "`",
                    "Minus" => "-",
                    "Equal" => "=",
                    "Semicolon" => ";",
                    "Quote" => "'",
                    "Comma" => ",",
                    "Period" => ".",
                    "Slash" => "/",
                    "Backslash" => "\\",
                    "Backspace" => "Bksp",
                    "NumpadEnter" => "NumEnt",
                    _ => name.strip_prefix("Arrow").unwrap_or(name),
                };
                let w = (text.len() as f32 * h * 0.45 + 10.).clamp(h, width.max(h));
                let pad = matches!(input, Binding::Pad(..));
                let face = if pad { 0xc4deee } else { WHITE };
                self.rect(x, y + 1., w, h, NAVY);
                self.rect(
                    x,
                    y + 1.,
                    w - 2.,
                    h - 2.,
                    if pad { 0x6b94ae } else { 0xb09b81 },
                );
                self.rect(x, y - 1., w - 2., h - 3., face);
                self.caption(x, y - 1., w - 6., h * 0.68, NAVY, text);
            }
        }
    }
}

#[test]
fn faces_use_physical_shapes_and_keep_keyboard_letters_distinct() {
    for id in 0..4 {
        let mut b = Batch::default();
        b.prompt(40., 20., 64., 24., &Binding::Pad(PadStyle::PlayStation, id));
        assert!(b.0.len() >= 3 && b.0.iter().all(|q| q.style[0] != 10.));
        b.0.clear();
        b.prompt(40., 20., 64., 24., &Binding::Pad(PadStyle::Standard, id));
        assert_eq!(
            b.0.last().unwrap().glyph[0] + 32,
            b"ABXY"[id as usize] as u32
        );
        assert_eq!(b.0[0].style[0], 2.);
    }
    let mut b = Batch::default();
    b.prompt(40., 20., 64., 24., &Binding::Key("KeyX".into()));
    assert_eq!(b.0[0].style[0], 0.);
    assert_eq!(b.0.last().unwrap().glyph[0] + 32, b'X' as u32);
}
