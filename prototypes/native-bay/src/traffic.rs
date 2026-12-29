// Distant traffic shares the yard's two-unit pixels. Travel follows elapsed
// play time so a new song can change the lights without moving a load.
use super::{Batch, Beat, EDGE, NAVY, PANEL, STEEL};
use std::f32::consts::TAU;

const BRASS: u32 = 0x9d633e;
const AMBER: u32 = 0xe99d50;
const ICE: u32 = 0x69a9bd;
const AURORA: [u32; 3] = [0x49f5b2, 0xffcc58, 0xff7762];

fn pixel(v: f32) -> f32 {
    (v * 0.5).round() * 2.
}

impl Batch {
    pub(super) fn traffic(&mut self, bay: usize, seconds: f32, beat: Beat) {
        let pulse = if !beat.available {
            0.
        } else if bay == 6 {
            (beat.bar * TAU).sin().powi(2) * (0.48 + 0.52 * beat.energy)
        } else {
            (16. * beat.phase).cos().max(0.).powi(4) * beat.energy
        };
        match bay {
            2 => self.barge(seconds, pulse),
            3 => self.cable_train(seconds, pulse),
            4 => self.gantry(seconds, pulse),
            5 if beat.available => {
                // Four bars of travel. The bucket tips on the answering hit
                // of every other 5/4 bar and holds its pose through pauses.
                let t = (beat.position - 3.95) * TAU / 20.;
                self.ladle(t, (beat.position * TAU).cos().max(0.).powi(4) * beat.energy);
            }
            5 => self.ladle(seconds * 0.34, pulse),
            6 => self.cryo(seconds, pulse),
            7 => self.drone(seconds, pulse),
            8 => self.shuttle(seconds, pulse),
            9 => self.wreckage(seconds, pulse),
            10 => self.crusher(seconds, pulse),
            _ => {}
        }
    }

    // The audio clock wraps every 16 beats. Keep motion local to the
    // skyline so a downbeat never washes over the aiming dots or cargo.
    pub(super) fn song_lights(&mut self, bay: usize, beat: Beat) {
        if !beat.available {
            return;
        }
        let bars = beat.phase * (4. / TAU);
        let beat_n = bars * 4.;
        let ink = match bay {
            2 | 6 | 9 => 0x85d5ef,
            3 | 5 | 10 => AMBER,
            7 => 0x9bdca4,
            _ => 0xf3adbc,
        };
        // One small glint per beat with a staggered trail. Their positions
        // stay fixed, even when the mix fades or the tempo drifts.
        for i in 0..16 {
            let age = (beat_n - i as f32).rem_euclid(16.);
            if age >= 1.5 {
                continue;
            }
            let x = 128. + ((i * 263 + bay * 83) % 1064) as f32;
            let y = 32. + ((i * 61 + bay * 27) % 154) as f32;
            let a = (1. - age / 1.5).powi(2) * (0.28 + 0.72 * beat.energy);
            let r = pixel(4. + 12. * a);
            self.light([x, y, 32., 32.], ink, a * 0.42);
            for (w, h) in [(r, 2.), (2., r)] {
                self.shape([x, y, w, h], ink, 0.).color[3] = (a * 205.) as u8;
            }
        }
        match bay {
            6 => return self.palace_lights(beat),
            9 => return self.polar_jet(beat),
            10 => return self.crown_lights(beat),
            1 => (),
            _ => return,
        }

        // The crane's four bulbs chase up the girder. The stack behind
        // the press vents once per bar, with the kick lighting its rim.
        let crane = [(187., 346.), (239., 288.), (291., 228.), (343., 175.)];
        for (n, (x, y)) in crane.into_iter().enumerate() {
            let t = (beat_n - n as f32).rem_euclid(4.);
            let a =
                (1. - t).max(0.).powi(2) * (0.55 + 0.30 * beat.energy + 0.15 * beat.dynamics.mid);
            self.light([x, y, 44., 38.], AMBER, a * 0.78);
            self.shape([x, y, 6., 4.], AMBER, 0.).color[3] = (60. + 195. * a) as u8;
        }
        let kick = ((1. - bars.fract()).powi(6) * (0.3 + beat.energy * 0.7))
            .max(beat.dynamics.bass * 0.86);
        let (rim_x, rim_y) = (1191., 272.);
        self.light([rim_x, rim_y, 75., 44.], AMBER, kick * 0.65);
        for i in 0..10 {
            let t = (bars - i as f32 * 0.034).rem_euclid(1.);
            let x = pixel(rim_x + t * 50. + (i as f32 * 2.4).sin() * (4. + t * 18.));
            let y = pixel(rim_y - 5. - t * 95.);
            let r = pixel(5. + t * 14.);
            self.shape([x, y, r, r * 0.63], ink, 0.).color[3] =
                ((1. - t).powi(2) * (25. + beat.energy * 38. + beat.dynamics.treble * 19.)) as u8;
        }
    }

    // Raggae Circuit's grid is double time. At the two offbeats of the
    // slower groove the left and right spires catch the aurora in turn.
    // Beat.bar follows the device cursor, even if the display misses a frame.
    fn palace_lights(&mut self, beat: Beat) {
        let [blue, flare, peak] = beat.weights;
        let swing = (beat.bar * TAU).sin();
        let reach = 52. + 16. * blue + 24. * flare + 42. * peak;
        for side in [-1., 1.] {
            let lift = (0.5 - side * 0.5 * swing).powi(2);
            let light = lift * (0.42 + 0.32 * beat.energy);
            let ink = if side < 0. { AURORA[0] } else { AURORA[2] };
            // Fixed tips in locations.png, measured in world pixels.
            for (dx, y, color) in [(116., 176., AURORA[1]), (178., 246., ink)] {
                let x = 640. + side * dx;
                self.light([x, y, reach * 1.25, reach * 2.], color, light);
                self.light([x, y + 28., 20., 90.], color, light * 0.76);
            }
        }
        // A held note on the central spire fills the space between answers.
        self.light(
            [640., 50., 124., 138.],
            0x92faff,
            0.12 + 0.22 * blue + 0.15 * peak,
        );
    }

    // Small knots of plasma follow the north jet. Fade at both ends so
    // wrapping a bar never cuts a moving light in half.
    fn polar_jet(&mut self, beat: Beat) {
        let [cool, hot, peak] = beat.weights;
        for i in 0..4 {
            let t = (beat.bar + i as f32 * 0.25).fract();
            let y = pixel(244. - 220. * t);
            let x = pixel(640. - 0.09 * (344. - y));
            let size = 20. + 36. * (1. - t) + 24. * peak;
            let alpha = (4. * t * (1. - t)).powi(2) * (0.26 + 0.33 * beat.energy);
            self.light(
                [x, y, size, size * 1.7],
                0x91a6ff,
                alpha * (0.42 + 0.45 * cool),
            );
            self.light(
                [x, y, size * 0.6, size],
                0xffbb61,
                alpha * (0.32 + 0.56 * hot),
            );
        }
    }

    // Heat travels over the arch above the teeth. Move the bright patch
    // between the flanges without lighting the whole screen on each hit.
    fn crown_lights(&mut self, beat: Beat) {
        let [cool, hot, peak] = beat.weights;
        let chase = (beat.phase * 4.).sin();
        for i in -4..=4 {
            let d = i as f32 * 0.25;
            let x = 640. + 230. * d;
            let y = pixel(182. + 116. * d * d);
            let rim = (1. - (d - chase).abs() * 1.4).max(0.);
            let reach = 50. + peak * 52. + hot * 22.;
            self.light(
                [x, y, reach, reach],
                0xff8738,
                (0.1 + 0.5 * rim) * (0.64 + 0.36 * beat.energy),
            );
            self.light([x, y - 14., 22., 94.], 0x89ccff, cool * (0.14 + 0.45 * rim));
        }
    }

    fn beacon(&mut self, x: f32, y: f32, ink: u32, pulse: f32) {
        self.rect(x, y, 4., 4., ink);
        self.light([x, y, 28., 24.], ink, 0.23 + pulse * 0.65);
    }

    fn salvage(&mut self, x: f32, y: f32, size: f32, item: u8, angle: f32) {
        self.tile(x, y, size, item, angle);
        self.0.last_mut().unwrap().color[3] = 158;
    }

    fn coupe(&mut self, x: f32, y: f32) {
        self.rect(x - 6., y - 10., 26., 8., NAVY);
        self.rect(x - 6., y - 14., 20., 2., BRASS);
        self.rect(x - 12., y - 10., 8., 4., EDGE);
        self.rect(x, y - 10., 10., 4., EDGE);
        self.rect(x, y, 62., 14., NAVY);
        self.rect(x, y - 4., 58., 6., 0x743447);
        self.rect(x, y, 58., 2., BRASS);
        self.rect(x + 28., y - 4., 6., 2., AMBER);
        for dx in [-20., 20.] {
            self.circle(x + dx, y + 6., 6., 0., NAVY);
            self.circle(x + dx, y + 6., 3., 0., EDGE);
        }
    }

    fn barge(&mut self, t: f32, pulse: f32) {
        let x = pixel((888. + t * 48.) % 1536. - 128.);
        let y = pixel(230. + 8. * (t * 0.85).sin());
        // A bridge with a stepped brass prow and twin lift jets.
        self.rect(x - 58., y - 34., 4., 36., NAVY);
        self.beacon(x - 58., y - 52., AMBER, pulse);
        self.rect(x - 54., y - 22., 32., 28., PANEL);
        self.rect(x - 54., y - 36., 40., 4., BRASS);
        self.rect(x - 50., y - 30., 24., 4., ICE);
        self.salvage(x + 42., y - 26., 26., 6, 0.4);
        self.salvage(x - 24., y - 18., 28., 0, -0.3);
        self.coupe(x + 12., y - 16.);
        for dx in [-46., 46.] {
            let jet = x + dx;
            self.rect(jet, y + 16., 22., 10., PANEL);
            self.light([jet, y + 24., 34., 42.], ICE, 0.54 + pulse * 0.4);
            self.rect(jet, y + 22., 14., 4., ICE);
        }
        self.rect(x, y, 162., 18., NAVY);
        self.rect(x - 4., y + 10., 134., 8., PANEL);
        self.rect(x + 4., y - 8., 176., 4., BRASS);
        self.rect(x, y + 4., 150., 2., BRASS);
        for dx in [-64., -54., -44., 48., 58., 68.] {
            self.rect(x + dx, y - 2., 4., 2., AMBER);
        }
    }

    fn cable_train(&mut self, t: f32, pulse: f32) {
        let x = pixel(1480. - (704. + t * 102.) % 1776.);
        let y = 202.;
        for dy in [-38., -32.] {
            self.rect(640., y + dy, 1280., 2., PANEL);
        }
        // Three underslung skips and a left-facing electric cab.
        self.rect(x + 108., y + 6., 220., 4., NAVY);
        for i in 0..4 {
            let u = x + i as f32 * 72.;
            self.rect(u, y - 34., 28., 8., NAVY);
            self.rect(u, y - 18., 6., 30., NAVY);
            if i == 0 {
                self.rect(u - 6., y - 4., 48., 28., NAVY);
                self.rect(u - 14., y - 12., 24., 4., BRASS);
                self.beacon(u - 32., y + 2., AMBER, pulse);
            } else {
                self.salvage(u - 12., y - 8., 22., i, 0.3);
                self.salvage(u + 12., y - 12., 24., i + 6, -0.45);
            }
            self.rect(u, y + 6., 62., 18., PANEL);
            self.rect(u, y - 2., 66., 4., NAVY);
            self.rect(u, y + 4., 56., 2., BRASS);
            self.rect(u, y + 16., 54., 4., NAVY);
        }
    }

    fn gantry(&mut self, t: f32, pulse: f32) {
        // The hoist only pays out at the ends of the trolley's travel.
        let phase = t * 0.36;
        let x = pixel(1030. + 96. * (phase.sin() * 1.25).clamp(-1., 1.));
        let y = pixel(206. + 94. * phase.sin().powi(16));
        self.rect(640., 132., 1280., 6., PANEL);
        self.rect(640., 124., 1280., 2., STEEL);
        for d in [-1., 1.] {
            let u = x + d * 12.;
            self.rect(u, (y + 114.) / 2., 2., y - 162., NAVY);
            self.circle(u, 126., 6., 0., NAVY);
        }
        self.rect(x, 140., 50., 16., NAVY);
        self.rect(x, 136., 42., 4., BRASS);
        self.beacon(x, 144., AMBER, pulse);
        self.coupe(x, y);
        self.rect(x, y - 24., 36., 10., PANEL);
        for d in [-1., 1.] {
            let elbow = [x + d * 40., y - 8.];
            self.rod([x + d * 14., y - 24.], elbow, 8., NAVY);
            self.rod(elbow, [x + d * 26., y + 10.], 6., NAVY);
            self.circle(elbow[0], elbow[1], 4., 0., BRASS);
        }
    }

    fn ladle(&mut self, t: f32, pulse: f32) {
        let x = pixel(936. + 90. * t.cos());
        let y = 224.;
        let tip = (t * 2.).cos().max(0.).powi(3);
        let (s, c) = (tip * 1.38).sin_cos();
        let at = |u: f32, v: f32| [x + u * c - v * s, y + u * s + v * c];
        self.rect(x, y / 2., 6., y, NAVY);
        for i in 0..14 {
            self.rect(x, 8. + i as f32 * 14., 10., 6., PANEL);
        }
        self.rod(at(-26., 0.), at(26., 0.), 52., NAVY);
        self.rod(at(-22., 26.), at(22., 26.), 10., PANEL);
        self.rod(at(-34., -25.), at(34., -25.), 10., BRASS);
        self.rod(at(-30., -28.), at(34., -28.), 4., AMBER);
        self.rod(at(-26., 12.), at(26., 12.), 6., STEEL);
        self.circle(x, y, 10., 0., EDGE);
        self.circle(x, y, 6., 0., PANEL);
        let [u, v] = at(34., -28.);
        self.light([u, v, 88., 88.], AMBER, 0.25 + tip * 0.42 + pulse * 0.18);
        if tip > 0.6 {
            for i in 0..6 {
                let fall = (t * 1.65 + i as f32 / 6.).fract();
                self.rect(
                    pixel(u + fall * 24.),
                    pixel(v + fall * fall * 84.),
                    4.,
                    8.,
                    AMBER,
                );
            }
        }
    }

    fn cryo(&mut self, t: f32, pulse: f32) {
        let x = pixel(1400. - (662. + t * 72.) % 1520.);
        let y = pixel(246. + 14. * (0.53 * t).sin());
        // Insulated glass pods on a low glider. Vapor trails the exhaust.
        for i in 0..5 {
            let age = (t * 0.8 + i as f32 / 5.).fract();
            let r = 16. + 22. * age;
            self.light(
                [x + 64. + 96. * age, y + 12. * age, r * 2., r],
                ICE,
                0.55 * (1. - age),
            );
        }
        for (dx, color) in [-24., 12., 48.].into_iter().zip(AURORA) {
            self.rect(x + dx, y - 12., 28., 36., PANEL);
            self.rect(x + dx, y - 12., 22., 28., 0x346075);
            self.salvage(x + dx, y - 10., 20., 1, 0.);
            self.rect(x + dx - 8., y - 16., 2., 16., ICE);
            self.rect(x + dx, y - 30., 16., 4., ICE);
            self.light([x + dx, y - 30., 44., 52.], color, pulse * 0.82);
        }
        self.rect(x - 56., y - 6., 26., 18., NAVY);
        self.rect(x - 58., y - 10., 20., 4., ICE);
        self.rect(x, y + 4., 156., 12., NAVY);
        self.rect(x, y + 12., 122., 6., STEEL);
        self.beacon(x + 72., y + 4., ICE, pulse);
    }

    fn drone(&mut self, t: f32, pulse: f32) {
        let x = pixel(988. + 162. * (0.42 * t).sin());
        let y = pixel(198. + 22. * (1.28 * t).sin());
        let swing = pixel(10. * (t * 0.42 - 0.32).sin());
        for d in [-1., 1.] {
            let u = x + d * 42.;
            self.rod([x, y], [u, y - 12.], 8., PANEL);
            self.rect(u, y - 14., 16., 14., NAVY);
            self.rect(
                u,
                y - 22.,
                18. + pixel(30. * (t * 21.).sin().abs()),
                4.,
                STEEL,
            );
            self.rect(u, y - 10., 10., 2., BRASS);
            self.rod([x + d * 10., y], [x + swing + d * 10., y + 30.], 2., NAVY);
        }
        self.rect(x, y, 38., 16., NAVY);
        self.rect(x, y - 8., 26., 8., PANEL);
        self.beacon(x, y, AMBER, pulse);
        self.salvage(x + swing, y + 44., 34., 2, 0.);
        self.rect(x + swing, y + 30., 32., 4., NAVY);
        self.rect(x + swing, y + 58., 32., 4., NAVY);
    }

    fn shuttle(&mut self, t: f32, pulse: f32) {
        // Lift clear of the right-hand tower, then bank away from the deck.
        let age = ((t + 3.) / 13.).fract();
        let x = pixel(874. + 380. * age * age);
        let y = pixel(304. - 208. * age);
        let scale = 1. - 0.92 * age;
        let (s, c) = (1.07 * age).sin_cos();
        let at = |u: f32, v: f32| [x + scale * (u * c + v * s), y + scale * (u * s - v * c)];
        let first = self.0.len();
        let jet = at(0., -36.);
        self.light([jet[0], jet[1], 42. * scale, 46. * scale], ICE, 0.66);
        self.rod(at(0., -24.), at(0., -44. - 8. * pulse), 6. * scale, ICE);
        for d in [-1., 1.] {
            self.rod(at(0., 8.), at(d * 24., -14.), 12. * scale, PANEL);
            self.rod(at(d * 18., -6.), at(d * 18., -22.), 6. * scale, EDGE);
        }
        self.rod(at(0., -24.), at(0., 24.), 16. * scale, NAVY);
        self.rod(at(0., 20.), at(0., 32.), 8. * scale, STEEL);
        self.rod(at(0., -8.), at(0., 14.), 6. * scale, EDGE);
        self.rod(at(-6., 14.), at(6., 14.), 3. * scale, ICE);
        // Leave a brief gap between launches rather than popping into view.
        let fade = (age * 14.).min((1. - age) * 6.).min(1.);
        for shape in &mut self.0[first..] {
            shape.color[3] = (shape.color[3] as f32 * fade) as u8;
        }
    }

    fn wreckage(&mut self, t: f32, pulse: f32) {
        let (s, c) = (t * 0.32).sin_cos();
        let x = pixel(640. + 428. * c);
        let y = pixel(224. + 76. * s - 48. * c);
        let size = 1. + 0.25 * s;
        let (sin, cos) = (0.54 * t).sin_cos();
        let at = |u: f32, v: f32| {
            [
                x + size * (u * cos - v * sin),
                y + size * (u * sin + v * cos),
            ]
        };
        // A tumbling satellite, one broken solar wing and a trail of debris.
        self.rod(at(-44., 0.), at(24., 0.), 4., EDGE);
        self.rod(at(-46., 0.), at(-16., 0.), 20. * size, STEEL);
        for offset in [-40., -32., -24.] {
            self.rod(at(offset, -8.), at(offset, 8.), 4., PANEL);
        }
        self.rod(at(0., -16.), at(0., 16.), 18. * size, EDGE);
        self.rod(at(0., -12.), at(0., 12.), 14. * size, PANEL);
        let [u, v] = at(0., 16.);
        self.beacon(u, v, AMBER, pulse);
        for i in 1..=3 {
            let lag = i as f32 * 0.15;
            let (a, b) = (t * 0.32 - lag).sin_cos();
            self.salvage(
                640. + 426. * b,
                224. + 76. * a - 48. * b,
                20. - lag * 22.,
                7 + i,
                t * lag,
            );
        }
    }

    fn crusher(&mut self, t: f32, pulse: f32) {
        // Hydraulic jaws meet halfway along the guide rails. Delay the
        // release and draw the flattened load out on the return stroke.
        let phase = (t * 0.21).fract();
        let stroke = (phase * 3.5).min((0.82 - phase) * 3.5).clamp(0., 1.);
        let x = 998.;
        let y = 244.;
        let gap = pixel(42. - 36. * stroke);
        for dx in [-58., 58.] {
            self.rect(x + dx, y, 10., 182., NAVY);
            self.rect(x + dx - 2., y, 2., 178., EDGE);
        }
        for d in [-1., 1.] {
            let head = y + d * (gap + 8.);
            self.rect(x, y + d * 84., 140., 20., NAVY);
            self.rect(x, y + d * 78., 126., 4., BRASS);
            self.rect(x, (head + y + d * 78.) / 2., 22., 70. - gap, EDGE);
            self.rect(x, y + d * 66., 36., 20., PANEL);
            self.rect(x, head, 128., 16., NAVY);
            self.rect(x, head - d * 4., 104., 4., BRASS);
            for offset in [-38., 0., 38.] {
                self.rect(x + offset, head, 8., 12., STEEL);
            }
        }
        // The conveyor takes the bale away to the right, then feeds
        // a fresh pallet in from the left. Fade at the ends of the belt.
        let feed = ((phase - 0.82) / 0.18).max(0.);
        let travel = if feed > 0. {
            feed - 1.
        } else {
            ((phase - 0.54) / 0.28).max(0.)
        };
        let load = x + pixel(90. * travel);
        self.rect(x, y + 7., 252., 4., PANEL);
        let first = self.0.len();
        self.rect(load, y, 74., 10., PANEL);
        self.rect(load, y - 2., 72., 2., BRASS);
        if feed > 0. || phase < 0.54 {
            let size = pixel(26. * (1. - stroke));
            if size >= 4. {
                for (dx, item) in [(-26., 6), (0., 0), (24., 9)] {
                    self.salvage(load + dx, y - size / 2., size, item, dx / 80.);
                }
            }
        }
        let opacity = ((1. - travel.abs()) * 3.).min(1.);
        for shape in &mut self.0[first..] {
            shape.color[3] = (shape.color[3] as f32 * opacity) as u8;
        }
        self.beacon(x + 54., y - 86., AMBER, pulse.max(stroke * 0.6));
    }
}

#[test]
fn traffic_stays_bounded_and_off_the_launch_bay() {
    let mut batch = Batch::default();
    for bay in 1..=10 {
        for tick in 0..400 {
            batch.0.clear();
            let time = tick as f32 * 0.1;
            batch.traffic(
                bay,
                time,
                Beat {
                    available: true,
                    phase: time,
                    energy: 1.,
                    ..Default::default()
                },
            );
            assert_eq!(batch.0.is_empty(), bay == 1);
            assert!(batch.0.len() <= 48, "bay {bay}");
            for shape in &batch.0 {
                let [x, y, w, h] = shape.rect;
                assert!(x.is_finite() && (0.0..360.).contains(&y), "bay {bay} {y}");
                assert!(w > 0. && h > 0.);
            }
        }
    }
}

#[test]
fn launch_yard_lights_follow_song_position_without_a_free_running_timer() {
    let lights = |phase, available| {
        let mut b = Batch::default();
        b.song_lights(
            1,
            Beat {
                phase,
                energy: 0.8,
                available,
                ..Default::default()
            },
        );
        b.0.into_iter()
            .map(|s| (s.rect, s.color))
            .collect::<Vec<_>>()
    };
    assert!(lights(0., false).is_empty());
    let first = lights(0., true);
    assert!(first.len() <= 26 && !first.is_empty());
    assert_eq!(first, lights(0., true));
    assert_ne!(first, lights(std::f32::consts::TAU / 16., true));
    assert_eq!(first, lights(std::f32::consts::TAU, true));
}

#[test]
fn palace_sides_answer_on_alternate_offbeats() {
    let light = |bar: f32| {
        let mut batch = Batch::default();
        batch.song_lights(
            6,
            Beat {
                available: true,
                bar,
                energy: 1.,
                ..Default::default()
            },
        );
        let mut sides = [0u32; 2];
        for s in batch.0 {
            if s.rect[1] >= 160. && s.style[0] == 3. {
                sides[usize::from(s.rect[0] > 640.)] += u32::from(s.color[3]);
            }
        }
        sides
    };
    let first = light(0.25);
    let second = light(0.75);
    assert!(first[0] > first[1] && second[1] > second[0]);
    assert!(first[0] > light(0.)[0] && second[1] > light(0.5)[1]);
    assert_eq!(light(0.), light(1.));
}

#[test]
fn later_bays_change_lighting_with_each_section_without_moving_traffic() {
    for bay in [6, 9, 10] {
        let lamps = |weights, available| {
            let mut b = Batch::default();
            b.song_lights(
                bay,
                Beat {
                    available,
                    weights,
                    bar: 0.25,
                    phase: 0.9,
                    energy: 0.8,
                    ..Default::default()
                },
            );
            assert!(b.0.len() <= 32);
            assert!(b
                .0
                .iter()
                .all(|s| s.rect[1] < 360. && s.rect[2] > 0. && s.rect[3] > 0.));
            b.0.into_iter()
                .map(|s| (s.rect, s.color))
                .collect::<Vec<_>>()
        };
        let silhouettes = |bar| {
            let mut b = Batch::default();
            b.traffic(
                bay,
                7.,
                Beat {
                    available: true,
                    bar,
                    phase: TAU * bar / 4.,
                    energy: 0.8,
                    ..Default::default()
                },
            );
            b.0.into_iter()
                .filter(|s| s.style[0] != 3.)
                .map(|s| s.rect)
                .collect::<Vec<_>>()
        };
        assert_eq!(silhouettes(0.), silhouettes(0.25));
        assert!(lamps([0., 0., 1.], false).is_empty());
        let mut seen = vec![];
        for weights in [[0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] {
            let cues = lamps(weights, true);
            assert!(!seen.contains(&cues), "bay {bay} section {weights:?}");
            seen.push(cues);
        }
    }
}
