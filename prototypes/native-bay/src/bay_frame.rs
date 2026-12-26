use super::*;

// The trim is rendered in a separate viewport shifted down and right by a
// cell. Only the machinery moves. The grid and the collision planes stay put.
impl Batch {
    pub(super) fn bay_frame(&mut self, s: &Scene, beat: Beat, time: f32, fx: bool) {
        let d = crate::TRIM;
        let floor = 720. - d;
        let wall = 1280. - d;
        let phase = if beat.available {
            beat.bar
        } else {
            time * 0.26
        };
        // A continuous bed under the console, with the exposed drive train
        // directly below the press. The right-hand returns face the rows.
        self.rect(wall * 0.5, floor + 18., wall, 36., 0x0c0d1b);
        for y in [floor + 3., floor + 34.] {
            self.rect(wall * 0.5, y, wall, 3., STEEL);
        }
        for n in 0..9 {
            let x = 27. + n as f32 * 60.;
            self.rect(x, floor + 18., 55., 25., PANEL);
            for j in 0..3 {
                let y = floor + 11. + 7. * j as f32;
                self.rect(x, y, 37., 4., 0x080a16);
                self.rect(x, y + 2., 37., 1., STEEL);
            }
        }
        for side in [false, true] {
            let count = if side { 9 } else { 17 };
            for n in 0..count {
                let along = if side { floor } else { wall } - 20. - 40. * n as f32;
                let progress = (phase - n as f32 * 0.071).rem_euclid(1.);
                let pulse = if fx {
                    (TAU * progress).cos() * 0.5 + 0.5
                } else {
                    0.
                };
                let travel = (pulse * 5.).round();
                let active = side || n < s.slots;
                let base = if s.overloaded { HOT } else { GOLD };
                let lamp = if active {
                    tint(0x754632, base, 0.25 + pulse * 0.55)
                } else {
                    STEEL
                };
                let mut part = |dx: f32, y: f32, w: f32, h: f32, c: u32| {
                    if side {
                        self.rect(wall + y, along + dx, h, w, c);
                    } else {
                        self.rect(along + dx, floor + y, w, h, c);
                    }
                };
                part(0., 20., 40., 40., 0x080a16);
                part(0., 19., 38., 36., 0x232338);
                part(0., 18., 32., 32., 0x101022);
                for sign in [-1., 1.] {
                    part(sign * 16., 19., 2., 32., STEEL);
                    part(sign * 16., 6., 3., 3., IRON);
                }
                // Chromed shaft, sliding collar, fixed cylinder and foot.
                part(0., 13., 12., 24., 0x4e4d63);
                part(-2., 12., 3., 21., 0xa69789);
                part(4., 12., 2., 22., STEEL);
                part(0., 4., 28., 6., EDGE);
                part(0., 2., 28., 2., IRON);
                part(0., 14. + travel, 22., 6., 0x101121);
                part(0., 13. + travel, 20., 3., 0x766674);
                part(0., 26., 24., 12., 0x393449);
                part(-8., 26., 3., 9., 0x635564);
                part(0., 21., 26., 2., 0x77606a);
                part(0., 26., 10., 5., NAVY);
                part(0., 26., 8., 3., lamp);
                part(0., 34., 32., 4., STEEL);
            }
        }
        self.rect(wall + 20., floor + 20., 40., 40., NAVY);
        self.rect(wall + 20., floor + 20., 36., 36., STEEL);
        self.circle(wall + 20., floor + 20., 12., 4., EDGE);
        self.circle(wall + 20., floor + 20., 7., 0., PANEL);
        self.rod(
            [wall + 16., floor + 24.],
            [wall + 24., floor + 16.],
            3.,
            IRON,
        );
    }

    pub(super) fn puzzle_stencil(&mut self, s: &Scene, rim: bool) {
        // Store the four open sides in clockwise order. The shader bevels
        // outside corners only and draws one continuous inset contour.
        for &[x, y] in &s.target_cells {
            let mut mask = 0;
            for (i, [dx, dy]) in [[0., -40.], [40., 0.], [0., 40.], [-40., 0.]]
                .iter()
                .enumerate()
            {
                if !s.target_cells.contains(&[x + dx, y + dy]) {
                    mask |= 1 << i;
                }
            }
            if rim && mask == 0 {
                continue;
            }
            let covered = s.fit_covered.contains(&[x, y]);
            let q = self.shape([x, y, 40., 40.], if covered { GOLD } else { COOL }, 15.);
            q.glyph = [mask, u32::from(rim)];
        }
    }
}

#[test]
fn trim_moves_only_outside_the_field_and_stops_with_effects_off() {
    let scene = Scene {
        slots: 8,
        ..Scene::default()
    };
    let sample = |fx, t| {
        let mut b = Batch::default();
        b.bay_frame(&scene, Beat::default(), t, fx);
        for shape in &b.0 {
            let [x, y, w, h] = shape.rect;
            assert!(x - w * 0.5 >= 1280. - crate::TRIM || y - h * 0.5 >= 720. - crate::TRIM);
        }
        b.0.into_iter()
            .map(|q| (q.rect, q.color))
            .collect::<Vec<_>>()
    };
    assert_eq!(sample(false, 0.), sample(false, 1.));
    assert_ne!(sample(true, 0.), sample(true, 1.));
}

#[test]
fn outline_shares_edges_and_changes_ink_only_for_settled_cells() {
    let s = Scene {
        target_cells: vec![[1220., 700.], [1260., 700.]],
        fit_covered: vec![[1220., 700.]],
        ..Scene::default()
    };
    let mut b = Batch::default();
    b.puzzle_stencil(&s, true);
    assert_eq!(b.0[0].glyph, [0b1101, 1]);
    assert_eq!(b.0[1].glyph, [0b0111, 1]);
    assert_ne!(b.0[0].color, b.0[1].color);
}
