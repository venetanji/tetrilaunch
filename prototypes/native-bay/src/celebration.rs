use super::*;
use crate::{campaign::Hub, sim::CELL};

pub(super) const CLEAR_DURATION: f32 = 1.2;
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

// app.css tower-rise-land, tower-arrive and tower-window-surge. Values
// before the pass and after the fade contribute nothing to the resting UI.
fn pulse(ms: f32, peak: f32, duration: f32) -> f32 {
    if ms < peak {
        ease(ms / peak)
    } else {
        1. - ease((ms - peak) / (duration - peak))
    }
}

impl Batch {
    pub(super) fn unlock_ride(&mut self, h: &Hub, fx: bool) {
        if !fx {
            return;
        }
        let Some((ms, rise)) = h.unlock_phase() else {
            return;
        };
        if let Some(car) = h.unlock_car(true) {
            self.tower_lights(h.floor, car, ms, rise);
        }
    }

    fn tower_lights(&mut self, floor: u8, car: f32, ms: f32, rise: f32) {
        let y = 602. - 44. * car;
        let landed = ms - rise;
        let flare = pulse(landed, 180., 1500.);
        let charging = (ms / rise).clamp(0., 1.).powi(2);
        let lamp = charging * 0.40 * (1. - ease(landed / 1500.)) + flare * 0.60;
        self.light([276., y, 90., 96.], COOL, lamp);
        if lamp > 0. {
            self.shape([276., y, 14., 30.], WHITE, 0.).color[3] = (lamp * 205.) as u8;
        }

        // The three windows of each completed tier flare in succession.
        // New floors have no stamps. Only the border ignites on arrival.
        for n in 1..floor {
            let pass = (rise * f32::from(n - 1) / f32::from(floor - 1)).round();
            let row = 602. - 44. * f32::from(n);
            for k in 0..3 {
                let amount = pulse(ms - pass - k as f32 * 60., 168., 560.);
                if amount <= 0. {
                    continue;
                }
                let x = 361. + 11. * k as f32;
                let size = 7. * (1. + 0.75 * amount);
                self.light([x, row, 38., 34.], GOLD, amount * 0.88);
                self.rect(x, row, size, size, GOLD);
                self.shape([x, row, 6., 6.], WHITE, 0.).color[3] = (amount * 255.) as u8;
            }
        }

        let glow = pulse(landed, 150., 1500.);
        if glow > 0. {
            let y = 602. - 44. * f32::from(floor);
            let ink = if floor == 11 { GOLD } else { COOL };
            for side in [-1., 1.] {
                let edge = y + 20. * side;
                self.light([330., edge, 214., 38.], ink, 0.85 * glow);
                self.shape([330., edge, 140., 3.], WHITE, 0.).color[3] = (glow * 255.) as u8;
                self.shape([330. + 69. * side, y, 2., 42.], WHITE, 0.).color[3] =
                    (glow * 255.) as u8;
            }
        }
    }

    // The guide follows the middle of the silhouette. The texture uses the
    // physical centre of mass, which differs on the asymmetric pieces.
    pub(super) fn footprint(&mut self, s: &Scene, [x, y]: [f32; 2]) {
        let ink = if s.ready { COOL } else { GOLD };
        if s.active == 1 {
            self.circle(x, y, CELL * 0.45, 2., ink);
            return;
        }
        let mid = |axis: usize| {
            let (lo, hi) = s
                .loaded_cells
                .iter()
                .map(|p| p[axis])
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                    (lo.min(p), hi.max(p))
                });
            (lo + hi) * CELL * 0.5
        };
        let pivot = [x - mid(0), y - mid(1)];
        let first = self.0.len();
        if s.size == 4 {
            self.preview(s.next, s.finish, s.rotation, pivot, CELL);
        } else {
            for &[a, b] in &s.loaded_cells {
                self.special(
                    pivot[0] + a * CELL,
                    pivot[1] + b * CELL,
                    CELL,
                    0.,
                    s.finish,
                    false,
                );
            }
        }
        // Tint the same cutout as live cargo. The old 63/255 sprite and
        // 29/255 tint combined to 84/255 at lock, after the shared fade.
        let [_, r, g, b] = ink.to_be_bytes();
        for sprite in &mut self.0[first..] {
            sprite.style[0] = 11.;
            sprite.color = [r, g, b, 112];
        }
    }

    // Sweep light from the actual press face across the stack. This is
    // presentation only, with no extra physical crush or payout.
    pub(super) fn finish_sweep(&mut self, face: f32, top: f32, age: f32) {
        let travel = (age / 0.66).clamp(0., 1.);
        let x = face + (1280. - face) * travel * (2. - travel);
        let mid = (720. + top) * 0.5;
        let strength = 1. - ease((age - 0.53) / 0.5);
        if strength <= 0. {
            return;
        }
        self.light([x, mid, 138., 720. - top], COOL, 0.54 * strength);
        self.shape([x, mid, 4., 720. - top], WHITE, 0.).color[3] = (230. * strength) as u8;
        for row in 0..9 {
            let y = top + (720. - top) * (row as f32 + 0.5) / 9.;
            let t = (age - 0.048 * row as f32).max(0.);
            let ink = if row % 2 == 0 { GOLD } else { COOL };
            self.light([x, y, 62., 42.], ink, strength * 0.84);
            for j in 0..4 {
                let dx = t * (62. + 54. * j as f32);
                let dy = t * (310. * t - 45. * (j + 1) as f32);
                let a = [x - dx, y + dy];
                self.rod(a, [a[0] - 6. * strength, a[1] + 2.], 3. * strength, ink);
            }
        }
    }
    pub(super) fn row_clear(&mut self, y: f32, slots: usize, pay: i32, grade: &str, age: f32) {
        let ink = match grade {
            "EXCELLENT" => GOLD,
            "SWEPT" => HOT,
            _ => COOL,
        };
        let width = slots as f32 * CELL;
        let cx = 1280. - width / 2.;
        // Sweep from the backstop toward the press, then pinch each cell
        // into a seam and throw a short fan of metal chips off its edge.
        for col in 0..slots {
            let x = 1280. - CELL * (col as f32 + 0.5);
            let t = age - 0.24 * col as f32 / slots as f32;
            if t < 0. {
                self.shape([x, y, CELL - 2., CELL - 2.], ink, 0.).color[3] = 100;
                continue;
            }
            if t < 0.32 {
                let h = 2. + 34. * (1. - ease(t / 0.32));
                self.light([x, y, 120., 110.], ink, 0.7 * (1. - t / 0.32));
                self.rect(x, y, CELL - 2., h, ink);
                self.rect(x, y, CELL - 6., h * 0.65, WHITE);
            }
            if t < 0.69 {
                let fade = 1. - t / 0.69;
                for k in 0..5 {
                    let a = (col * 5 + k) as f32 * 2.4;
                    let px = x + t * a.cos() * 112.;
                    let py = y - t * (225. + a.sin() * 104.) + t * t * 410.;
                    let theta = a + t * 13.;
                    let r = fade * 7.;
                    let chip = [px + r * theta.cos(), py + r * theta.sin()];
                    self.rod([px, py], chip, 3. * fade, [ink, WHITE, GOLD][k % 3]);
                }
            }
        }
        if age < 0.1 {
            return;
        }
        let label = if grade.is_empty() {
            "LINE CLEAR"
        } else {
            grade
        };
        let text = if pay > 0 {
            format!("{label}  +${pay}")
        } else {
            label.into()
        };
        let w = text.len() as f32 * 13.;
        let x = cx.min(1260. - w / 2.);
        let y = y - 16. - 28. * ease((age - 0.1) / 0.3) - 22. * age;
        let first = self.0.len();
        self.rect(x, y, w + 28., 29., NAVY);
        for side in [-1., 1.] {
            self.rect(x + side * (w / 2. + 10.), y, 4., 21., ink);
        }
        self.condensed(x - w / 2., y - 8., 13., 16., ink, &text);
        let opacity = ((CLEAR_DURATION - age) / 0.24)
            .min((age - 0.1) * 12.)
            .min(1.);
        for s in &mut self.0[first..] {
            s.color[3] = (opacity * 255.) as u8;
        }
    }

    pub(super) fn wings(&mut self, flight: u8, age: f32) {
        let t = age.min(2.);
        let final_exam = flight == 10;
        let ink = if final_exam { GOLD } else { COOL };
        let (x, y) = (913., 232.);
        self.light([x, y, 430., 204.], ink, 0.18);
        let open = ease((t - 0.16) / 0.48);
        for side in [-1., 1.] {
            for i in 0..4 {
                let len = (147. - i as f32 * 25.) * open;
                let yy = y - 19. + i as f32 * 12.;
                let xx = x + side * (len / 2. + 24.);
                self.rect(xx, yy, len + 4., 14., NAVY);
                self.rect(xx, yy, len, 10., if i == 0 { WHITE } else { ink });
                self.rect(xx, yy + 4., len, 3., IRON);
                if open > 0.5 {
                    self.rect(xx + side * (len / 2. - 9.), yy, 4., 11., RECESS);
                }
            }
            for i in 0..24 {
                let dt = t - 0.22 - (i % 5) as f32 * 0.066;
                if !(0.0..1.22).contains(&dt) {
                    continue;
                }
                let a = i as f32 * 2.4;
                let px = x + side * (44. + dt * (140. + a.cos() * 78.));
                let py = y + 15. * a.sin() - dt * (118. + a.sin() * 60.) + dt * dt * 170.;
                if !(692.0..1134.).contains(&px) || !(187.0..303.).contains(&py) {
                    continue;
                }
                let theta = a + dt * 9.;
                self.rod(
                    [px, py],
                    [px + 6. * theta.cos(), py + 6. * theta.sin()],
                    3.,
                    [WHITE, GOLD, ink][i % 3],
                );
            }
        }
        let scale = ease(t / 0.24) + 0.16 * (1. - ((t - 0.24) / 0.14).abs()).max(0.);
        if scale > 0. {
            for (radius, c) in [(36., NAVY), (32., ink), (27., PANEL), (22., RECESS)] {
                self.circle(x, y, radius * scale, 0., c);
            }
            let glyph = if final_exam {
                [0x18, 0x18, 0xff, 0x7e, 0x3c, 0x7e, 0x66, 0x42]
            } else {
                [0, 0x80, 0xc0, 0x60, 0x31, 0x1b, 0x0e, 0x04]
            };
            self.glyph([x, y, 32. * scale, 32. * scale], ink, glyph);
        }
        let label = if final_exam {
            "PILOT LICENCE".into()
        } else {
            format!("FLIGHT  {flight:02} / 10")
        };
        self.text(x - label.len() as f32 * 7., 275., 14., WHITE, &label);
        for i in 0..10 {
            let xx = x + (i as f32 - 4.5) * 22.;
            self.rect(xx, 304., 21., 12., NAVY);
            if i < flight {
                let stage = ease((t - 0.28 - i as f32 * 0.056) / 0.18);
                self.rect(xx, 304., 17. * stage, 8., ink);
                self.light([xx, 304., 43., 34.], ink, stage * (1. - stage) * 3.);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn final_sweep_starts_on_the_press_face_and_expires_before_the_receipt() {
        let mut b = Batch::default();
        b.finish_sweep(860., 360., 0.);
        assert!(b.0.iter().any(|s| s.rect == [860., 540., 4., 360.]));
        b.0.clear();
        b.finish_sweep(860., 360., 1.05);
        assert!(b.0.is_empty());
    }

    #[test]
    fn unlock_flashes_only_stamped_windows_then_settles() {
        let mut b = Batch::default();
        b.tower_lights(2, 1., -10., 1090.);
        assert!(b.0.is_empty());
        b.tower_lights(2, 1.1, 168., 1090.);
        assert!(b.0.iter().any(|s| s.rect == [361., 558., 12.25, 12.25]));
        assert!(b.0.iter().all(|s| s.rect[1] == 558. || s.rect[0] == 276.));
        b.0.clear();
        b.tower_lights(2, 2., 1240., 1090.);
        assert!(b.0.iter().any(|s| s.rect == [330., 494., 140., 3.]));
        assert!(!b.0.iter().any(|s| s.rect[0] == 361.));
        b.0.clear();
        b.tower_lights(2, 2., 2590., 1090.);
        assert!(b.0.is_empty());
    }

    #[test]
    fn wings_settle_on_the_same_badge_with_effects_off() {
        for flight in 1..=10 {
            let frame = |t| {
                let mut b = Batch::default();
                b.wings(flight, t);
                bytemuck::cast_slice::<Shape, u8>(&b.0).to_vec()
            };
            assert_ne!(frame(0.32), frame(2.));
            assert_eq!(frame(2.), frame(f32::INFINITY));
        }
    }
    #[test]
    fn clear_chases_across_the_matching_lane_then_fades() {
        let mut b = Batch::default();
        b.row_clear(660., 8, 100, "GOOD", 0.);
        assert!(b.0.iter().any(|s| s.rect == [1260., 660., 38., 36.]));
        assert!(b.0.iter().any(|s| s.rect == [980., 660., 38., 38.]));
        b.0.clear();
        b.row_clear(660., 8, 100, "GOOD", CLEAR_DURATION);
        assert!(b.0.iter().all(|s| s.color[3] == 0));
    }
}
