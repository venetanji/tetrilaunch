use super::{Batch, Scene, GOLD, HOT, WHITE};

// Fourteen columns cover the widest configured bay. Only count slow
// cargo supported from the floor, including an overhang one cell across.
const COLS: usize = 14;
#[derive(Default)]
pub(super) struct Furnace {
    height: [f32; COLS],
    heat: f32,
}
impl Furnace {
    pub(super) fn update(&mut self, scene: &Scene, dt: f32) {
        let mut rows = [0u16; 9];
        for b in &scene.blocks {
            if b.slow
                && b.x >= scene.press_x.max(720.)
                && b.x < 1280.
                && (360.0..720.).contains(&b.y)
            {
                rows[((b.y - 360.) / 40.) as usize] |= 1 << ((b.x - 720.) / 40.) as usize;
            }
        }
        let mut supported = u16::MAX;
        let mut target = [0.; COLS];
        for (row, mask) in rows.into_iter().rev().enumerate() {
            supported = mask & (supported | supported << 1 | supported >> 1);
            if supported == 0 {
                break;
            }
            for (col, h) in target.iter_mut().enumerate() {
                if supported & (1 << col) != 0 && row > 0 {
                    *h = 40. * (row + 1) as f32;
                }
            }
        }
        let ease = 1. - (-dt.max(0.) / 0.18).exp();
        for (h, goal) in self.height.iter_mut().zip(target) {
            *h += (goal - *h) * ease;
        }
        // Ramp up on congestion, but extinguish the warning immediately
        // when the penalty ends, even if the pile is still tall.
        if scene.pile_heat > 0. {
            self.heat += (scene.pile_heat - self.heat) * ease;
        } else {
            self.heat = 0.;
        }
    }

    pub(super) fn draw(&self, b: &mut Batch, time: f32) {
        // Normal pressure has a broad, dim halo behind each supported stack.
        // Let the existing heat ramp bring both the flames and sparks up
        // to full opacity at the first congestion level.
        let t = (self.heat * 2.).min(1.);
        let ignition = t * t * (3. - 2. * t);
        if ignition < 1. {
            for (i, &h) in self.height.iter().enumerate() {
                let alpha = (13. * (h / 100.).min(1.) * (1. - ignition)).round() as u8;
                if alpha > 0 {
                    let x = 740. + 40. * i as f32;
                    b.shape([x, 720. - h + 14., 160., 184.], 0xd57b5c, 30.)
                        .color[3] = alpha;
                }
            }
        }
        if ignition == 0. {
            return;
        }

        // Edge heights are shared by adjacent strips. Keep the texture
        // anchored in world space while a clear lowers the entire crest.
        let mut left = 0.;
        for (i, &h) in self.height.iter().enumerate() {
            let x = 720. + 40. * i as f32;
            let right = if i + 1 == COLS {
                h
            } else {
                (h + self.height[i + 1]) * 0.5
            };
            let high = f32::max(left, right);
            if high > 2. {
                // Include the tallest tongue and its halo (shader case 8).
                let span = (high + 36. + 72. * self.heat).ceil();
                let strip = b.shape([x + 20., 720. - span * 0.5, 40., span], HOT, 8.);
                strip.style[3] = time;
                strip.glyph = [left.to_bits(), right.to_bits()];
                // The shader reads normalized heat and the world column index.
                strip.color = [
                    (self.heat * 255.).round() as u8,
                    i as u8,
                    0,
                    (255. * ignition).round() as u8,
                ];
                // Keep existing embers in phase when more sparks fade in.
                for j in 0..6 {
                    let strength = (2. + 4. * self.heat - j as f32).min(1.);
                    if strength <= 0. {
                        break;
                    }
                    let seed = (6 * i + j) as f32;
                    let t = (time * (0.67 + 0.12 * (seed * 2.3).sin()) + seed * 0.618).fract();
                    let u = 0.5 + 0.35 * (seed * 4.1).sin();
                    let height = left + (right - left) * u;
                    let y = 720. - height + 6. - t * (42. + self.heat * 72.);
                    let px = x + u * 40. + (seed + t * 5.).sin() * 8.;
                    let a = strength * (height / 120.).min(1.) * (1. - t * t);
                    let ink = if t < self.heat * 0.66 {
                        WHITE
                    } else if t < 0.55 + self.heat * 0.35 {
                        GOLD
                    } else {
                        HOT
                    };
                    b.shape(
                        [px.round(), y.round(), 3., if j % 2 == 1 { 6. } else { 3. }],
                        ink,
                        0.,
                    )
                    .color[3] = (a * 235. * ignition) as u8;
                }
            }
            left = right;
        }
    }
}

#[test]
fn furnace_follows_supported_stacks_and_cools_after_a_clear() {
    let mut f = Furnace::default();
    let mut scene = Scene {
        press_x: 800.,
        ..Scene::default()
    };
    let block = |x, y, slow| crate::model::Block {
        struck: true,
        x,
        y,
        slow,
        angle: 0.,
        item: crate::model::Item::Scrap(0),
        color: 0,
    };
    scene.blocks = vec![
        block(1260., 700., true),
        block(1260., 660., false), // falling onto the floor
        block(1260., 620., true),  // no slow support yet
        block(780., 700., true),   // behind the plate
        block(780., 660., true),
    ];
    f.update(&scene, 1.);
    assert_eq!(f.height, [0.; COLS]);
    scene.blocks[1].slow = true;
    scene.overloaded = true;
    f.update(&scene, 1.);
    assert_eq!(
        f.heat, 0.,
        "a shot crossing the threshold is still airborne"
    );
    scene.pile_heat = 0.5;
    f.update(&scene, 1.);
    assert!(f.height[13] > 119. && (f.heat - 0.5).abs() < 0.01);
    assert_eq!(f.height[1], 0.);
    let before = f.height;
    scene.blocks.clear();
    scene.pile_heat = 0.;
    f.update(&scene, 0.);
    assert_eq!(f.height, before);
    f.update(&scene, 0.1);
    assert!(f.height[13] > 0. && f.height[13] < before[13]);
    f.update(&scene, 1.);
    let mut batch = Batch::default();
    f.draw(&mut batch, 1.);
    assert!(batch.0.is_empty());
}

#[test]
fn furnace_pressure_lifts_the_crest_and_adds_sparks_without_moving_the_pile() {
    let mut f = Furnace::default();
    let mut scene = Scene {
        press_x: 800.,
        ..Scene::default()
    };
    for y in [700., 660., 620.] {
        scene.blocks.push(crate::model::Block {
            x: 1260.,
            y,
            slow: true,
            struck: true,
            angle: 0.,
            item: crate::model::Item::Scrap(0),
            color: 0,
        });
    }
    for (stage, heat, sparks) in [(0, 0, 0), (1, 128, 4), (2, 255, 6), (0, 0, 0)] {
        scene.pile_heat = stage as f32 * 0.5;
        let before = f.heat;
        f.update(&scene, 1. / 60.);
        if stage == 0 {
            // No lingering burn on the first frame after pressure drops.
            assert_eq!(f.heat, 0.);
        } else {
            assert!((before - f.heat).abs() < 0.1);
        }
        f.update(&scene, 4.);
        let mut batch = Batch::default();
        f.draw(&mut batch, 0.3);
        if stage == 0 {
            assert_eq!(batch.0.len(), 1);
            let glow = batch.0[0];
            assert_eq!(glow.style[0], 30.);
            assert_eq!(glow.rect, [1260., 614., 160., 184.]);
            assert_eq!(glow.color[3], 13);
            continue;
        }
        let strip = batch
            .0
            .iter()
            .find(|q| q.style[0] == 8. && q.color[1] == 13)
            .unwrap();
        assert_eq!(strip.color[0], heat);
        assert_eq!(strip.color[3], 255);
        assert_eq!(f32::from_bits(strip.glyph[1]), 120.);
        assert_eq!(strip.rect[3], 120. + 36. + 36. * stage as f32);
        // Two strips share the slope leading up to the right wall.
        assert_eq!(batch.0.len(), 2 * (1 + sparks));
    }
}

#[test]
fn furnace_crossfades_the_glow_into_fire_and_sparks_only_during_congestion() {
    let mut f = Furnace::default();
    f.height[13] = 120.;
    for (heat, opacity) in [(0., 0), (0.125, 40), (0.25, 128), (0.5, 255)] {
        f.heat = heat;
        let mut batch = Batch::default();
        f.draw(&mut batch, 0.);
        let glow = batch.0.iter().find(|q| q.style[0] == 30.);
        let fire = batch.0.iter().find(|q| q.style[0] == 8.);
        let spark = batch
            .0
            .iter()
            .filter(|q| q.style[0] == 0.)
            .map(|q| q.color[3])
            .max();
        assert_eq!(glow.is_some(), opacity < 255);
        assert_eq!(fire.map_or(0, |q| q.color[3]), opacity);
        assert_eq!(spark.is_some(), heat > 0.);
        assert!(spark.unwrap_or(0) <= opacity);
    }
}
