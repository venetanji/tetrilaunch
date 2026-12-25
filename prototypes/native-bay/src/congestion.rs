use super::{Buses, Clip};
use std::time::SystemTime;

const OPEN: f64 = 20000.;
const MUFFLED: f64 = 900.;
const RISE: f64 = 0.08;
const FALL: f64 = 0.35;
const STATIC_GAIN: f32 = 0.45 * 0.5011872; // FX bus and -6 dB sample trim

pub(super) struct Congestion {
    rate: f64,
    takes: Vec<Vec<f32>>,
    index: usize,
    seed: u64,
    position: f64,
    quiet: u64,
    target: f64,
    level: f64,
    pitch: f64,
    step: f64,
    cutoff: f64,
    target_hz: f64,
    history: [[f64; 4]; 2],
}

impl Congestion {
    pub(super) fn new(rate: u32) -> Self {
        let files: [&[u8]; 3] = [
            include_bytes!("../../../app/public/audio/fx/congestionLoop.mp3"),
            include_bytes!("../../../app/public/audio/fx/congestionLoop2.mp3"),
            include_bytes!("../../../app/public/audio/fx/congestionLoop3.mp3"),
        ];
        let takes: Vec<_> = files
            .into_iter()
            .filter_map(|file| {
                let clip = Clip::decode(file).ok()?;
                // Keep the seam clear of encoder padding and the 30 ms fade.
                let n = clip.0.len();
                let pad = (44100 * 60 / 1000).min(n / 8);
                Some(clip.0[pad..n - pad].iter().map(|s| s[0]).collect())
            })
            .collect();
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        Self {
            rate: rate as f64,
            index: seed as usize % takes.len().max(1),
            takes,
            seed,
            position: 0.,
            quiet: u64::MAX,
            target: 0.,
            level: 0.,
            pitch: 1.,
            step: 0.,
            cutoff: OPEN,
            target_hz: OPEN,
            history: [[0.; 4]; 2],
        }
    }

    pub(super) fn reset(&mut self) {
        self.set(0.);
        self.level = 0.;
        self.pitch = 1.;
        self.quiet = u64::MAX;
        self.cutoff = OPEN;
        self.history = [[0.; 4]; 2];
    }

    pub(super) fn set(&mut self, level: f32) {
        let next = level.clamp(0., 1.) as f64;
        if next == self.target {
            return;
        }
        // Respect a still-audible release. Tier flicker keeps the same loop.
        if next > 0.
            && self.target == 0.
            && self.quiet as f64 / self.rate > 4. * FALL
            && !self.takes.is_empty()
        {
            self.index = (self.index + 1) % self.takes.len();
            // Same generator as Sim::take, independent of gameplay.
            self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            self.position = ((self.seed >> 32) as usize % self.takes[self.index].len()) as f64;
            self.pitch = 1.;
        }
        self.quiet = 0;
        let tau = if next > self.target { RISE } else { FALL };
        self.step = 1. - (-1. / (self.rate * tau)).exp();
        self.target = next;
        self.target_hz = OPEN * (MUFFLED / OPEN).powf(next);
    }

    pub(super) fn process(&mut self, bed: [f32; 2]) -> Buses {
        if self.target == 0. {
            self.quiet = self.quiet.saturating_add(1);
        }
        self.level += self.step * (self.target - self.level);
        self.pitch += self.step * (1. + 0.12 * self.target - self.pitch);
        self.cutoff += self.step * (self.target_hz - self.cutoff);

        let mut texture = 0.;
        if let Some(take) = self.takes.get(self.index).filter(|_| self.level > 1e-8) {
            let i = self.position as usize;
            let b = take.get(i + 1).unwrap_or(&take[0]);
            let sample = take[i] + (b - take[i]) * self.position.fract() as f32;
            texture = sample * self.level as f32 * STATIC_GAIN;
            self.position += self.pitch * 44100. / self.rate;
            if self.position >= take.len() as f64 {
                self.position %= take.len() as f64;
            }
        }

        // Web Audio lowpass biquad, default Q = 1 dB. Only the music passes
        // through it. The texture joins the output at its own effects level.
        let (sin, cos) = (std::f64::consts::TAU * (self.cutoff / self.rate).min(0.5)).sin_cos();
        let alpha = sin / (2. * 1.122018454);
        let b = (1. - cos) * 0.5;
        let music = std::array::from_fn(|ch| {
            let x = bed[ch] as f64;
            let [x1, x2, y1, y2] = self.history[ch];
            let y = if self.cutoff >= self.rate * 0.5 {
                x
            } else {
                (b * (x + 2. * x1 + x2) + 2. * cos * y1 - (1. - alpha) * y2) / (1. + alpha)
            };
            self.history[ch] = [x, x1, y, y1];
            y as f32
        });
        Buses {
            music,
            machinery: texture,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_takes_rotate_only_after_four_fall_times() {
        let mut cue = Congestion::new(48000);
        assert_eq!(cue.takes.len(), 3);
        assert!(cue
            .takes
            .iter()
            .all(|take| take.iter().any(|s| s.abs() > 0.1)));
        cue.set(0.5);
        let first = cue.index;
        cue.set(1.);
        cue.set(0.);
        for _ in 0..67200 {
            cue.process([0.; 2]);
        }
        cue.set(1.);
        assert_eq!(cue.index, first);
        cue.set(0.);
        for _ in 0..67201 {
            cue.process([0.; 2]);
        }
        cue.set(0.5);
        assert_eq!(cue.index, (first + 1) % 3);
        cue.reset();
        assert_eq!(cue.process([0.; 2]).mix(true, true), [0.; 2]);
        cue.set(1.);
        assert_eq!(cue.index, (first + 2) % 3);
    }

    #[test]
    fn static_bypasses_music_filter_and_follows_effects_gain_and_pitch() {
        let mut cue = Congestion::new(44100);
        cue.takes = vec![vec![1.; 44100]];
        cue.set(1.);
        cue.position = 0.;
        for _ in 0..3528 {
            cue.process([0.; 2]);
        }
        let peak = 0.45 * 0.501187;
        let attack = peak * (1. - (-1.0_f32).exp());
        assert!((cue.process([0.; 2]).machinery - attack).abs() < 0.0001);
        assert!((cue.position - (3529. + 0.12 * 3528. / std::f64::consts::E)).abs() < 1.);
        // Straddle the seam, then jump straight back to a full positive sample.
        cue.takes[0][44099] = -1.;
        cue.position = 44099.5;
        assert_eq!(cue.process([0.; 2]).mix(true, true), [0.; 2]);
        assert!((cue.process([0.; 2]).machinery - attack).abs() < 0.0001);
        cue.set(0.);
        for _ in 0..15435 {
            cue.process([0.; 2]);
        }
        assert!((cue.process([0.; 2]).machinery - attack / std::f32::consts::E).abs() < 0.0001);
    }

    #[test]
    fn congestion_respects_both_audio_switches_independently() {
        let mut cue = Congestion::new(44100);
        cue.takes = vec![vec![1.; 44100]];
        cue.set(1.);
        for _ in 0..44100 {
            cue.process([0.5, -0.5]);
        }
        for (music, effects, expected) in [
            (true, true, [0.5 + STATIC_GAIN, -0.5 + STATIC_GAIN]),
            (true, false, [0.5, -0.5]),
            (false, true, [STATIC_GAIN; 2]),
            (false, false, [0.; 2]),
        ] {
            let actual = cue.process([0.5, -0.5]).mix(music, effects);
            for (value, target) in actual.into_iter().zip(expected) {
                assert!((value - target).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn missing_takes_still_muffle_the_bed() {
        let mut cue = Congestion::new(48000);
        cue.takes.clear();
        for (level, hz) in [(0., 20000.), (0.5, 4242.64), (1., 900.)] {
            cue.set(level);
            for i in 0..48000 {
                let [low, high] = cue.process([0.5, [0.5, 0., -0.5, 0.][i % 4]]).music;
                if i >= 47990 {
                    assert!((low - 0.5).abs() < 0.001);
                    if level == 1. {
                        assert!(high.abs() < 0.003);
                    }
                }
            }
            assert!((cue.cutoff - hz).abs() < 0.1);
        }
    }
}
