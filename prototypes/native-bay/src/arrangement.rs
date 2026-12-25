// Analyze the actual recording on the loading thread. The measured tempo
// map gives us musical time, but the recording decides where the hits,
// changes of groove and biggest sustained lift occur.
use super::timing;
use crate::model::Dynamics;

const HZ: usize = 50;
const HOP: usize = 44100 / HZ;

#[derive(Default)]
pub(super) struct Arrangement {
    hits: Vec<f32>,
    voices: Vec<[f32; 3]>,
    changes: Vec<f32>,
    climax: Option<f32>,
    meter: f32,
}

fn scale(values: impl Iterator<Item = f32>) -> f32 {
    let mut sorted: Vec<_> = values.collect();
    sorted.sort_unstable_by(f32::total_cmp);
    sorted[sorted.len() * 97 / 100].max(0.002)
}

impl Arrangement {
    pub fn analyze(track: usize, pcm: &[[f32; 2]]) -> Self {
        // 150 Hz bass envelope and high-frequency transients. Normalize
        // separately so a loud bass line doesn't bury changes on the hats.
        let (mut bass, mut last) = (0., 0.);
        let (mut body, mut lower, mut upper, mut edge) = (0., 0., 0., 0.);
        let mut voices = Vec::with_capacity(pcm.len().div_ceil(HOP));
        let mut bands = Vec::with_capacity(pcm.len().div_ceil(HOP));
        for chunk in pcm.chunks(HOP) {
            let (mut low, mut high) = (0., 0.);
            let mut power = [0.; 3];
            for &[l, r] in chunk {
                let sample = (l + r) * 0.5;
                bass += 0.021 * (sample - bass);
                low += bass * bass;
                high += (sample - last).powi(2);
                // Cascaded low pass for bass, difference of two poles
                // for the melodic register, second difference for cymbals.
                // Keep the original flux above for the phrase detector.
                body += 0.021 * (bass - body);
                lower += 0.06 * (sample - lower);
                upper += 0.29 * (sample - upper);
                power[0] += body * body;
                power[1] += (upper - lower).powi(2);
                power[2] += (sample - last - edge).powi(2);
                edge = sample - last;
                last = sample;
            }
            voices.push(power.map(|v| (v / chunk.len() as f32).sqrt()));
            bands.push([
                (low / chunk.len() as f32).sqrt(),
                (high / chunk.len() as f32).sqrt(),
            ]);
        }
        let meter = if track == 4 { 5 } else { 4 };
        let mut result = Self {
            meter: meter as f32,
            ..Self::default()
        };
        if bands.len() < HZ {
            return result;
        }
        // Normalize independently. Transients release quickly on the
        // hats, while the lead retains the body of sustained notes.
        for (b, release) in [0.81_f32, 0.87, 0.72].into_iter().enumerate() {
            let norm = scale(voices.iter().map(|v| v[b]));
            let mut held = 0_f32;
            let mut last = 0.;
            for frame in &mut voices {
                let level = (frame[b] / norm).min(1.);
                let attack = (level - last).max(0.);
                let weight = [0.63, 0.88, 0.37][b];
                held = (held * release)
                    .max((weight * level * level + (1. - weight) * attack * 2.).min(1.));
                frame[b] = held;
                last = level;
            }
        }
        result.voices = voices;
        for b in 0..2 {
            let top = scale(bands.iter().map(|v| v[b]));
            for v in &mut bands {
                v[b] = (v[b] / top).min(1.);
            }
        }
        // Two levels plus the onset pattern on the four subdivisions of
        // each beat. This also catches a switch to offbeats at equal RMS.
        let beat = |i| timing::beat(track, i as f64 / HZ as f64) as f32;
        let mut beats = vec![[0_f32; 6]; beat(bands.len()).ceil() as usize + 1];
        let mut flux = vec![0.; bands.len()];
        for i in 2..bands.len() {
            let rise = |b: usize| (bands[i][b] - bands[i - 1][b].min(bands[i - 2][b])).max(0.);
            flux[i] = 0.6 * rise(0) + 0.4 * rise(1);
        }
        let norm = scale(flux.iter().copied()).max(0.08);
        let mut envelope = 0_f32;
        for (i, onset) in flux.into_iter().enumerate() {
            let strength = (onset / norm).min(1.).powi(2);
            envelope = (envelope * 0.83).max(strength);
            result.hits.push(envelope);
            let pos = beat(i) + 0.125;
            if pos < 0. {
                continue;
            }
            let row = &mut beats[pos as usize];
            for (j, level) in bands[i].iter().enumerate() {
                row[j] += level * (beat(i + 1) - beat(i));
            }
            let bin = 2 + (pos.fract() * 4.) as usize;
            row[bin] = row[bin].max(strength);
        }
        result.sections(&beats, meter);
        result
    }

    fn sections(&mut self, beats: &[[f32; 6]], meter: usize) {
        let span = 2 * meter;
        let average = |window: &[[f32; 6]]| -> [f32; 6] {
            std::array::from_fn(|i| window.iter().map(|b| b[i]).sum::<f32>() / window.len() as f32)
        };
        let intensity = |v: [f32; 6]| 0.38 * v[0] + 0.42 * v[1] + 0.05 * v[2..].iter().sum::<f32>();
        let mut changes = Vec::new();
        let mut best = 0.;
        for i in span..beats.len().saturating_sub(span) {
            let before = average(&beats[i - span..i]);
            let after = average(&beats[i..i + span]);
            let delta = |j: usize| (after[j] - before[j]).abs();
            let novelty = delta(0) + delta(1) + 0.25 * (2..6).map(delta).sum::<f32>();
            if novelty < 0.22 {
                continue;
            }
            changes.push((i, novelty));
            // Favor a strong entrance sustained over four bars, not the
            // tallest sample, and favor a reprise when choruses are similar.
            let loud = intensity(after);
            let sustain = intensity(average(&beats[i..(i + 2 * span).min(beats.len())]));
            let score = 0.55 * loud
                + 0.45 * sustain
                + 0.24 * (loud - intensity(before))
                + 0.075 * i as f32 / beats.len() as f32;
            if score > best && loud > 0.30 && loud > intensity(before) {
                best = score;
                self.climax = Some(i as f32);
            }
        }
        self.changes.extend(self.climax);
        changes.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
        for (i, _) in changes {
            if self
                .changes
                .iter()
                .all(|&at| (at - i as f32).abs() >= 3. * self.meter)
            {
                self.changes.push(i as f32);
            }
        }
        self.changes.sort_unstable_by(f32::total_cmp);
    }

    pub fn read(&self, seconds: f32, beat: f32) -> Dynamics {
        let tick = seconds * HZ as f32;
        let i = tick as usize;
        let a = self.hits.get(i).copied().unwrap_or_default();
        let b = self.hits.get(i + 1).copied().unwrap_or(a);
        let voice = |n: usize| {
            let a = self.voices.get(i).map_or(0., |v| v[n]);
            let b = self.voices.get(i + 1).map_or(a, |v| v[n]);
            a + (b - a) * tick.fract()
        };
        let mut d = Dynamics {
            bass: voice(0),
            mid: voice(1),
            treble: voice(2),
            hit: a + (b - a) * tick.fract(),
            ..Dynamics::default()
        };
        for &at in &self.changes {
            let bars = (beat - at) / self.meter;
            if bars >= 0. {
                d.change = d.change.max(1. - bars);
                // Unwind the anticipation over half a beat. Avoid teleporting
                // the sun and the spotlights on the attack.
                d.build = d.build.max(1. - 2. * bars * self.meter);
            } else {
                let ramp = if Some(at) == self.climax { 2. } else { 0.75 };
                d.build = d.build.max(1. + bars / ramp);
            }
        }
        if let Some(at) = self.climax {
            let bars = (beat - at) / self.meter;
            d.peak = (bars * 4.).min(4. - bars).clamp(0., 1.);
            // A full scene change needs a bar of lead-in. Land on the
            // first beat of the climax and fade back during the fourth bar.
            let x = (bars + 1.).min(4. - bars).clamp(0., 1.);
            d.reveal = x * x * (3. - 2. * x);
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groove_change_at_constant_volume_and_a_sustained_peak() {
        let mut pattern = [[0.2, 0.2, 0.9, 0., 0., 0.]; 96];
        pattern[24..].fill([0.2, 0.2, 0., 0., 0.9, 0.]);
        pattern[64..].fill([0.9, 0.8, 1., 0.3, 0.7, 0.3]);
        let mut song = Arrangement {
            meter: 4.,
            ..Default::default()
        };
        song.sections(&pattern, 4);
        assert_eq!(song.changes, [24., 64.]);
        assert_eq!(song.climax, Some(64.));
        assert_eq!(song.read(0., 60.).build, 0.5);
        assert_eq!(song.read(0., 64.).change, 1.);
        assert_eq!(song.read(0., 74.).peak, 1.);
        assert_eq!(song.read(0., 80.).peak, 0.);
        for (beat, value) in [
            (60., 0.),
            (62., 0.5),
            (64., 1.),
            (76., 1.),
            (78., 0.5),
            (80., 0.),
        ] {
            assert_eq!(song.read(0., beat).reveal, value);
        }
    }

    #[test]
    fn distinct_parts_of_one_mix_can_drive_three_different_actors() {
        let samples: Vec<_> = (0..44100 * 3)
            .map(|i| {
                let hz = [70., 1000., 9200.][i / 44100];
                let angle = std::f32::consts::TAU * hz * (i % 44100) as f32 / 44100.;
                [angle.sin() * 0.35; 2]
            })
            .collect();
        let song = Arrangement::analyze(0, &samples);
        for i in 0..3 {
            let d = song.read(i as f32 + 0.6, 0.);
            let mix = [d.bass, d.mid, d.treble];
            assert!(mix[i] > 0.3, "{mix:?}");
            for (j, &strength) in mix.iter().enumerate() {
                assert!(i == j || strength < mix[i] * 0.4, "{mix:?}");
            }
        }
    }

    #[test]
    fn silence_has_no_false_cues() {
        let song = Arrangement::analyze(0, &vec![[0.; 2]; 44100 * 12]);
        assert!(song.climax.is_none() && song.changes.is_empty());
        assert!(song.hits.iter().all(|&k| k == 0.));
    }
}
