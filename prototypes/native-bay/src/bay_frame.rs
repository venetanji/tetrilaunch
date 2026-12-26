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
            let angle = if side {
                -std::f32::consts::FRAC_PI_2
            } else {
                0.
            };
            // Bass catches the floor lamps, mids the side rail. Keep quick
            // transients out of the stroke so impacts stay easy to read.
            let band = if side {
                beat.dynamics.mid
            } else {
                beat.dynamics.bass
            };
            let drive = if fx && beat.available {
                (0.6 * band + 0.25 * beat.dynamics.hit + 0.15 * beat.energy).clamp(0., 1.)
            } else {
                0.
            };
            for n in 0..count {
                let along = if side { floor } else { wall } - 20. - 40. * n as f32;
                let at = |depth| {
                    if side {
                        [wall + depth, along]
                    } else {
                        [along, floor + depth]
                    }
                };
                let wave = if fx {
                    (TAU * (phase - n as f32 * 0.071)).cos() * 0.5 + 0.5
                } else {
                    0.
                };
                let [x, y] = at(20.);
                self.rect(x, y, 40., 40., 0x080a16);
                self.rect(x, y, 38., 36., 0x232338);
                self.rect(x, y, 32., 32., 0x101022);

                // Mix two independent sets of 15 parts. Advance the cap
                // selection on the second lap to keep all 26 pairs distinct.
                let id = n as u32 + if side { 17 } else { 0 };
                let tile = |k: u32, row| [320 + (k % 5) * 20, (k / 5) * 20 + row, 20, 10];
                let cap = (id * 7 + id / 15 * 4) % 15;
                let base = (id * 11 + 3) % 15;
                let [x, y] = at(10. + 1.8 * wave);
                self.machine([x, y, 40., 20.], tile(cap, 0), angle);
                let [x, y] = at(30.);
                self.machine([x, y, 40., 20.], tile(base, 10), angle);

                let lamp = if side || n < s.slots {
                    tint(
                        0x714122,
                        if s.overloaded { HOT } else { GOLD },
                        0.12 + drive * (0.23 + 0.18 * wave),
                    )
                } else {
                    STEEL
                };
                let [x, y] = at(28.);
                let [w, h] = if side { [2., 7.] } else { [7., 2.] };
                self.rect(x, y, w, h, lamp);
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
            let (w, h) = if shape.style[0] == 5. && shape.style[2].abs() > 0.99 {
                (h, w)
            } else {
                (w, h)
            };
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
fn piston_strokes_follow_the_bar_and_only_the_lamps_follow_transients() {
    let scene = Scene {
        slots: 8,
        ..Scene::default()
    };
    let sample = |beat, time, fx| {
        let mut b = Batch::default();
        b.bay_frame(&scene, beat, time, fx);
        b.0.into_iter()
            .map(|q| (q.style[0], q.rect, q.color))
            .collect::<Vec<_>>()
    };
    let mut beat = Beat {
        available: true,
        ..Beat::default()
    };
    let start = sample(beat, 0., true);
    assert_eq!(start, sample(beat, 10., true));
    let off = sample(beat, 0., false);
    for side in [false, true] {
        beat.dynamics.bass = if side { 0. } else { 1. };
        beat.dynamics.mid = 1. - beat.dynamics.bass;
        let accent = sample(beat, 0., true);
        assert_ne!(start, accent);
        for (a, b) in start.iter().zip(&accent) {
            assert_eq!(a.1, b.1);
            if a.2 != b.2 {
                assert_eq!(a.1[2..], if side { [2., 7.] } else { [7., 2.] });
                assert_eq!(a.1[0] > 1280. - crate::TRIM, side);
            }
        }
    }
    beat.bar = 0.5;
    assert_eq!(off, sample(beat, 10., false));
    let end = sample(beat, 10., true);
    let mut sprites = 0;
    for (a, b) in start.iter().zip(&end).filter(|(a, _)| a.0 == 5.) {
        if sprites % 2 == 0 {
            let [x, y, _, _] = a.1;
            let travel = (x - b.1[0]).hypot(y - b.1[1]);
            assert!(travel <= 1.81);
            if sprites == 0 {
                assert!(travel > 1.7);
            }
        } else {
            assert_eq!(a, b);
        }
        sprites += 1;
    }
    assert_eq!(sprites, 52);
}

#[test]
fn every_piston_has_a_distinct_stable_pair_of_parts() {
    let pairs = |t| {
        let mut b = Batch::default();
        b.bay_frame(&Scene::default(), Beat::default(), t, true);
        let parts =
            b.0.iter()
                .filter(|q| q.style[0] == 5.)
                .map(|q| q.glyph[0])
                .collect::<Vec<_>>();
        parts.as_chunks::<2>().0.to_vec()
    };
    let parts = pairs(0.);
    assert_eq!(parts, pairs(6.));
    assert_eq!(
        parts
            .into_iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        26
    );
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
