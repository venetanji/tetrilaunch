use super::{Batch, Beat};

// The train in the Bay 3 painting passes every eight bars, then six
// during the bridge and four from the run-up to the final chorus.
// Keep the continuous trip count in sync with express() in art.wgsl.
fn trips(position: f32) -> f32 {
    0.42 + position.min(128.) / 32.
        + (position - 128.).clamp(0., 48.) / 24.
        + (position - 176.).max(0.) / 16.
}

// Project a point on the original 640x360 train into world pixels. The
// inverse in the shader uses the same vanishing point and depth travel.
fn project(u: f32, x: f32, y: f32) -> Option<[f32; 3]> {
    let q = u - 0.56;
    let travel = q * (0.004 + 0.032 * q * q);
    let depth = 1. - travel * (x - 15.);
    if depth <= 0. {
        return None;
    }
    let scale = depth.recip();
    let px = 30. + 2. * (x - 15.) * scale;
    (px <= 1340.).then_some([px, 198. + 2. * (y - 249.) * scale, scale])
}

impl Batch {
    pub(super) fn railway(&mut self, beat: Beat) {
        if !beat.available {
            return;
        }
        let t = beat.position;
        let u = trips(t).rem_euclid(1.);
        let bands = beat.dynamics;
        let enter = (u / 0.08).min(1.);
        let finale = ((t - 160.) / 32.).clamp(0., 1.);

        // Brass signal boxes follow the lower edge of the bridge.
        // The low end lights groups in succession, the upper register
        // answers with the smaller lights on the cross ties.
        for i in 0..18 {
            let k = i as f32;
            let depth = 146. * (k * 0.123).exp();
            let x = 30. + depth;
            let scale = 1.10 + depth * 0.0025;
            let y = 198. + depth * 0.094 + scale * 15.;
            let offset = (k * 0.25 - t).rem_euclid(4.);
            let envelope = (1. - (offset - 2.).abs()).max(0.);
            let gain = envelope * (0.36 + 0.64 * bands.bass);
            let lamp = if t < 128. { 0xffbf61 } else { 0x7decff };
            self.rect(x, y, scale * 6., scale * 3., 0x21192c);
            self.shape([x, y, scale * 4., scale * 1.4], lamp, 0.).color[3] =
                (45. + gain * 210.) as u8;
            self.light([x, y, scale * 21., scale * 14.], lamp, gain * 0.83);
        }

        // Paint a short plume from each previous emission point, so smoke
        // stays in the air when the leading carriage accelerates past it.
        for i in 0..22 {
            let age = (t * 0.31 + i as f32 / 22.).fract();
            let past = trips(t - age * 3.2).rem_euclid(1.);
            if let Some([x, y, scale]) = project(past, 431., 243.) {
                let drift = (age * 5. + i as f32 * 3.7).sin();
                let x = x - age * (50. + 21. * drift);
                let y = y - age * (69. + 34. * finale + 11. * drift);
                let w = (12. + age * 62.) * scale;
                let opacity = (1. - age) * (past / 0.08).min(1.) * (0.21 + 0.22 * bands.mid);
                self.light([x, y, w * 1.6, w], 0xf8c797, opacity);
                self.light([x, y + 4., w, w * 0.82], 0x43354e, opacity * 1.2);
            }
        }

        // Headlamps and the trailing red marker ride above the truss.
        for (sx, sy, color) in [
            (529., 282., 0xffd278),
            (556., 282., 0xffedb7),
            (209., 261., 0xff4d24),
        ] {
            if let Some([x, y, scale]) = project(u, sx, sy) {
                let gain = enter * (0.72 + 0.28 * bands.bass);
                let r = scale * (47. + 7. * finale);
                self.light([x, y, r * 1.6, r], color, gain * 0.72);
                self.light([x, y, r * 2., 6.], color, gain * 0.56);
                self.shape([x, y, 7. * scale, 4. * scale], color, 0.).color[3] =
                    (gain * 240.) as u8;
            }
        }
        // The treble also catches the wheels. Sample their past positions
        // so the sparks trail along the rail instead of following the nose.
        for wheel in [222., 301., 388., 482.] {
            for i in 0..7 {
                let age = (t * 1.52 + wheel * 0.032 + i as f32 / 7.).fract();
                let past = trips(t - age * 0.66).rem_euclid(1.);
                let sy = 249. + (wheel - 15.) * 0.093;
                if let Some([x, y, scale]) = project(past, wheel, sy) {
                    let lift = (11. + (i * 13 % 7) as f32 * 4.) * scale;
                    let x = x - scale * age * 28.;
                    let y = y - lift * age * (1. - age) * 3.;
                    let gain = (1. - age)
                        * (past / 0.08).min(1.)
                        * (0.15 + 0.22 * finale + 0.7 * bands.treble);
                    let ink = if i % 3 == 0 { 0xffedbf } else { 0xff952f };
                    self.shape([x.round(), y.round(), 6. * scale, 2.], ink, 0.)
                        .color[3] = (245. * gain) as u8;
                }
            }
        }
    }
}

#[test]
fn railway_passes_accelerate_without_jumps_and_remain_on_the_rail() {
    for (start, period) in [(0., 32.), (128., 24.), (176., 16.), (192., 16.)] {
        assert!((trips(start + period) - trips(start) - 1.).abs() < 0.00001);
    }
    let mut last = 0.;
    for step in 0..100 {
        let u = step as f32 / 100.;
        if let Some([x, y, _]) = project(u, 482., 249. + 467. * 0.093) {
            assert!(x > last);
            assert!((y - 198. - (x - 30.) * 0.093).abs() < 0.001);
            last = x;
        }
    }
    assert!(project(0.99, 202., 260.).is_none());
    let [x, y, _] = project(0.56, 529., 282.).unwrap();
    assert_eq!([x, y], [1058., 264.]);
}
