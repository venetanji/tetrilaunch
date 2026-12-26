// Gapless, decoded 44.1 kHz frames in the native soundtrack order.
// The mixer test compares each entry with the actual embedded track.
// This also supplies the same deadline when no audio device is available.
pub(crate) const FRAMES: [u32; 10] = [
    8_537_760, 6_823_152, 7_160_076, 7_252_400, 7_315_904, 7_146_560, 7_277_096, 7_247_108,
    4_618_748, 7_926_248,
];

pub(crate) fn ticks(bay: u8) -> u32 {
    (FRAMES[usize::from(bay - 1)] * 120).div_ceil(44100)
}

// The mixer can take a few hundred milliseconds to decode a song and
// crossfade from the previous screen. Start on its first audible buffer.
// Smooth callback-sized jumps without changing the 120 Hz physics step.
#[derive(Default)]
pub(crate) struct Playhead {
    position: f64,
    last_sample: f64,
    stalled: f64,
    fallback: bool,
}

impl Playhead {
    pub fn advance(&mut self, dt: f64, audible: Option<f64>, duration: f64) -> f64 {
        let Some(sample) = audible.filter(|_| !self.fallback) else {
            return dt;
        };
        if sample <= self.last_sample {
            self.stalled += dt;
            if self.stalled >= 1.5 {
                // Missing decoder or stalled stream must never strand a run.
                self.fallback = true;
                return dt;
            }
            if sample == 0. {
                return 0.;
            }
        } else {
            self.stalled = 0.;
            self.last_sample = sample;
        }
        let previous = self.position;
        let target = sample + self.stalled;
        let correction = (target - previous - dt).clamp(-dt * 0.2, 0.025);
        // Keep the final tick for the actual end of the audible track.
        self.position = if sample >= duration {
            (duration + 0.000001).min(previous + 0.1)
        } else {
            (previous + (dt + correction).min(0.1)).min(duration - 0.000001)
        };
        self.position - previous
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decode_wait_and_audio_jitter_never_cut_off_the_last_beat() {
        for fps in [30, 60, 144] {
            let mut p = Playhead::default();
            let dt = 1. / f64::from(fps);
            for _ in 0..fps {
                assert_eq!(p.advance(dt, Some(0.), 3.), 0.);
            }
            let mut elapsed = 0.;
            for i in 1..3 * fps {
                let t = f64::from(i) / f64::from(fps);
                elapsed += p.advance(dt, Some((t * 40.).floor() / 40.), 3.);
                assert!(elapsed < 3.);
                assert!((elapsed - t).abs() < 0.06);
            }
            elapsed += p.advance(dt, Some(3.), 3.);
            assert_eq!((elapsed * 120.).floor() as u32, 360);
        }
    }

    #[test]
    fn no_device_or_stalled_audio_still_allows_play() {
        let mut p = Playhead::default();
        assert_eq!(p.advance(0.01, None, 3.), 0.01);
        for _ in 0..200 {
            p.advance(0.01, Some(0.), 3.);
        }
        assert_eq!(p.advance(0.01, Some(0.), 3.), 0.01);
    }
}
