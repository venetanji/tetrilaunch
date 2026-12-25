// Source sheet offsets include asymmetric placement on narrow corners.
// Material markers belong to the same texel on the intact and torn faces.
pub const CENTERS: [(usize, usize); 7] = [
    (35, 35),
    (134, 12),
    (203, 12),
    (272, 35),
    (301, 36),
    (419, 12),
    (444, 11),
];
pub const INK: [u32; 8] = [
    0x718096, 0xffbe72, 0xd4ff3a, 0x91edff, 0xff9a32, 0xde9bff, 0xff8dd4, 0xffd950,
];
const GLYPHS: [[u8; 7]; 8] = [
    [0, 0, 0, 0, 0, 0, 0],
    [0, 0b1010, 0b1010, 0b11111, 0b1010, 0b1010, 0],
    [0; 7],
    [8, 42, 28, 127, 28, 42, 8],
    [0, 8, 28, 62, 34, 62, 0],
    [8, 8, 28, 62, 46, 62, 28],
    [0, 34, 34, 34, 34, 62, 28],
    [8, 8, 28, 127, 28, 8, 8],
];

// The imported source bakes a flame on every material. Retain the original
// warning only on volatile cargo. A standard appliance gets a dark vent.
pub fn apply(sheet: &mut [u8]) {
    for half in [0, 384] {
        for material in 0..8 {
            if material == crate::model::VOLATILE as usize {
                // The torn crawler's edge masks the right tip of the diamond.
                // Copy only the warning from each object's undamaged face.
                if half != 0 {
                    for (cx, cy) in CENTERS {
                        for y in -7i32..=7 {
                            let radius = 7 - y.unsigned_abs() as usize;
                            let row = material * 48 + cy.wrapping_add_signed(y as isize);
                            let start = 4 * (504 * row + cx - radius);
                            sheet.copy_within(
                                start..start + 4 * (2 * radius + 1),
                                start + 4 * 504 * half,
                            );
                        }
                    }
                }
                continue;
            }
            for (cx, cy) in CENTERS {
                for y in -7i32..=7 {
                    for x in -7i32..=7 {
                        let d = x.abs() + y.abs();
                        if d > 7 {
                            continue;
                        }
                        let symbol = x.abs() <= 3
                            && y.abs() <= 3
                            && GLYPHS[material][(3 + y) as usize] & (1 << (3 - x)) != 0;
                        let color = if material == 0 {
                            if y.abs() <= 3 && x.abs() <= 3 && y % 2 == 0 {
                                0x12111b
                            } else if d == 7 {
                                0x11111d
                            } else if y < 0 {
                                0x354153
                            } else {
                                0x253045
                            }
                        } else if symbol {
                            INK[material]
                        } else if d == 6 {
                            0x555064
                        } else {
                            0x171521
                        };
                        let col = cx.wrapping_add_signed(x as isize);
                        let row = half + material * 48 + cy.wrapping_add_signed(y as isize);
                        let off = 4 * (504 * row + col);
                        sheet[off..off + 4].copy_from_slice(&((color << 8) | 255).to_be_bytes());
                    }
                }
            }
        }
    }
}
