use crate::model::{Beat, Cue, Event};

// Measure the bed once, before moving it into the audio thread. A centered
// triangular window follows phrases without turning drum hits into flashes.
#[derive(Default)]
struct Clock {
    energy: Vec<f32>,
}

// Section entrances measured on Fire inside's 140 BPM grid (+147 ms).
// Bass enters at 32, the drums drop out for just eight beats at 336.
// Look up the current mix directly, so pause, stalls and looping cannot
// miss a transition or replay a queue of them.
pub(super) fn fire_inside_sky(beat: f64) -> [f32; 3] {
    const DUSK: [f32; 3] = [0.; 3];
    const MOON: [f32; 3] = [1., 0., 0.];
    const ECLIPSE: [f32; 3] = [0., 1., 0.];
    const TWINS: [f32; 3] = [0., 0., 1.];
    const CUES: [(f64, [f32; 3]); 9] = [
        (32., MOON),
        (64., ECLIPSE),
        (128., TWINS),
        (192., ECLIPSE),
        (256., MOON),
        (288., ECLIPSE),
        (336., MOON),
        (344., TWINS),
        (400., DUSK),
    ];
    let mut from = DUSK;
    for (entrance, to) in CUES {
        // Anticipate by two beats, then settle one beat after the downbeat.
        let t = ((beat - entrance + 2.) / 3.) as f32;
        if t <= 0. {
            break;
        }
        if t < 1. {
            let mix = t * t * (3. - 2. * t);
            return std::array::from_fn(|i| from[i] + (to[i] - from[i]) * mix);
        }
        from = to;
    }
    from
}

impl Clock {
    fn analyze(samples: &[[f32; 2]]) -> Self {
        const HOP: usize = 44100 / 20;
        const RADIUS: usize = 16; // 800 ms either side
        let power: Vec<f32> = samples
            .chunks(HOP)
            .map(|chunk| {
                chunk.iter().map(|[l, r]| l * l + r * r).sum::<f32>() / (2 * chunk.len()) as f32
            })
            .collect();
        let n = power.len();
        let mut energy: Vec<f32> = (0..n)
            .map(|i| {
                let mut sum = power[i] * RADIUS as f32;
                for d in 1..RADIUS {
                    let pair = power[(i + d) % n] + power[(i + n - d % n) % n];
                    sum += pair * (RADIUS - d) as f32;
                }
                (sum / (RADIUS * RADIUS) as f32).sqrt()
            })
            .collect();
        // Each recording sets its own quiet and intense colors. Leave flat
        // passages flat, including silence, instead of amplifying roundoff.
        let mut sorted = energy.clone();
        sorted.sort_unstable_by(f32::total_cmp);
        let low = sorted[n / 20];
        let range = (sorted[n * 95 / 100] - low).max(0.01);
        for e in &mut energy {
            *e = ((*e - low) / range).clamp(0., 1.);
        }
        Self { energy }
    }

    fn read(&self, frame: Option<u64>, rate: u32, length: u64) -> Beat {
        let Some(frame) = frame else {
            return Beat::default();
        };
        let progress = (frame % length) as f64 / length as f64;
        let x = progress * self.energy.len() as f64;
        let i = x as usize;
        let a = self.energy[i];
        let b = self.energy[(i + 1) % self.energy.len()];
        // Fire inside starts at +147 ms. Follow its 140 BPM grid, easing the
        // fractional final beat into a whole beat over the last four bars so
        // the next loop starts in phase with no jump in the sky.
        let bps = 140. / 60.;
        let beats = length as f64 / rate as f64 * bps;
        let t = (1. - (1. - progress) * beats / 16.).max(0.);
        let position = (frame / length) as f64 * beats.round()
            + progress * beats
            + (beats.round() - beats) * t * t * (3. - 2. * t)
            - 0.147 * bps;
        Beat {
            phase: (position.rem_euclid(16.) * std::f64::consts::TAU / 16.) as f32,
            energy: a + (b - a) * x.fract() as f32,
            weights: fire_inside_sky(progress * beats - 0.147 * bps),
            available: true,
        }
    }
}
fn advance(position: &mut u64, paused: bool, muted: bool) -> Option<u64> {
    if paused {
        return None;
    }
    let current = *position;
    *position += 1;
    (!muted).then_some(current)
}

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::io::{Cursor, ErrorKind};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
    Arc,
};
use symphonia::core::{
    audio::SampleBuffer, errors::Error, formats::FormatOptions, io::MediaSourceStream, probe::Hint,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BED: &[u8] = include_bytes!("../../../app/public/audio/music/bay-1.mp3");
// Decode the shipped MP3s once at startup (~66 MiB PCM for the bed).
// No file access, allocation, locks or MP3 work in the audio callback.
struct Clip(Vec<[f32; 2]>);
impl Clip {
    fn decode(bytes: &'static [u8]) -> Result<Self> {
        let input = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
        let opts = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let mut reader = symphonia::default::get_probe()
            .format(&Hint::new(), input, &opts, &Default::default())?
            .format;
        let params = &reader
            .default_track()
            .ok_or("missing audio track")?
            .codec_params;
        let mut decoder = symphonia::default::get_codecs().make(params, &Default::default())?;
        let mut frames = Vec::with_capacity(params.n_frames.unwrap_or(0) as usize);
        loop {
            let packet = match reader.next_packet() {
                Ok(p) => p,
                Err(Error::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
                Err(e) => return Err(e.into()),
            };
            let decoded = decoder.decode(&packet)?;
            let spec = *decoded.spec();
            if spec.rate != 44100 {
                return Err("expected 44.1 kHz assets".into());
            }
            let mut pcm = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            pcm.copy_interleaved_ref(decoded);
            frames.extend(
                pcm.samples()
                    .chunks_exact(spec.channels.count())
                    .map(|pair| [pair[0], pair[pair.len() - 1]]),
            );
        }
        if frames.is_empty() {
            return Err("empty clip".into());
        }
        Ok(Self(frames))
    }

    fn sample(&self, frame: u64, rate: u32) -> [f32; 2] {
        let x = frame as f64 * 44100. / rate as f64;
        let i = x as usize;
        let Some(a) = self.0.get(i) else {
            return [0.; 2];
        };
        let b = self.0.get(i + 1).unwrap_or(a);
        let t = x.fract() as f32;
        [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]
    }
}

impl Event {
    fn cue(self) -> Cue {
        match self {
            Self::Shot => Cue::Shoot,
            Self::Impact(..) => Cue::Impact,
            Self::Snap(..) => Cue::Snap,
            Self::Overload(_) => Cue::Overload,
            Self::Blast(..) => Cue::Explosion,
            Self::Clear { .. } => Cue::LineClear,
            Self::BondBreak(..) => Cue::BondBreak,
            Self::Sound(cue) => cue,
        }
    }
}

impl Cue {
    fn bit(self) -> u32 {
        1 << self as u32
    }
}

struct Voice {
    cue: Cue,
    samples: Vec<f32>,
    cursor: usize,
}

struct Effects {
    voices: Vec<Voice>,
    active: Vec<usize>,
}

impl Effects {
    fn load(rate: u32) -> Result<Self> {
        // Bake mono one-shots at device rate. Match app/src/lib/audio.ts
        // and main.ts trims, including the lowered disarm pitch.
        macro_rules! fx {
            ($name:literal) => {
                include_bytes!(concat!("../../../app/public/audio/fx/", $name, ".mp3"))
            };
        }
        let bank: &[(Cue, &[u8], f32, f64)] = &[
            (Cue::Shoot, fx!("shoot"), 1., 1.),
            (Cue::LineClear, fx!("lineClear"), 1., 1.),
            (Cue::Impact, fx!("impact"), 0.73, 1.),
            (Cue::Explosion, fx!("explosion"), 1., 1.),
            (Cue::BondBreak, fx!("bondBreak"), 1., 1.),
            (Cue::BombArm, fx!("bombArm"), 1., 1.),
            (Cue::BombDisarm, fx!("bombArm"), 1., 0.85),
            (Cue::ReloadReady, fx!("reloadReady"), 0.5, 1.),
            (Cue::PressStroke, fx!("compactorStroke"), 0.3, 1.),
            (Cue::PressHit, fx!("compactorImpact"), 0.5, 1.),
            (Cue::PieceLost, fx!("pieceLost"), 1., 1.),
            (Cue::TimeLow, fx!("timeLow"), 0.8, 1.),
            (Cue::TimeUp, fx!("timeUp"), 1., 1.),
            (Cue::Broke, fx!("broke"), 1., 1.),
            (Cue::Snap, fx!("bondBreak2"), 0.52, 0.88),
            (Cue::Pick, fx!("uiClick"), 0.55, 1.),
            (Cue::Accept, fx!("transactionConfirm"), 0.7, 1.),
            (Cue::Mount, fx!("systemMount"), 0.8, 1.),
            (Cue::Overload, fx!("incinerate"), 0.86, 0.72),
        ];
        let mut voices = Vec::with_capacity(bank.len());
        for &(cue, bytes, gain, pitch) in bank {
            let clip = Clip::decode(bytes)?;
            let adjusted_rate = (rate as f64 / pitch).round() as u32;
            let frames = (clip.0.len() as u64 * adjusted_rate as u64).div_ceil(44100);
            let samples = (0..frames)
                .map(|i| clip.sample(i, adjusted_rate)[0] * gain)
                .collect();
            voices.push(Voice {
                cue,
                samples,
                cursor: 0,
            });
        }
        Ok(Self {
            voices,
            active: Vec::with_capacity(bank.len()),
        })
    }

    // Each cue owns one voice. Different cues overlap, while a cluster of
    // lost cubes plays one complete sound instead of restarting every tick.
    fn trigger(&mut self, cues: u32) {
        for (i, voice) in self.voices.iter_mut().enumerate() {
            if cues & voice.cue.bit() == 0 {
                continue;
            }
            if !self.active.contains(&i) {
                self.active.push(i);
            } else if voice.cue == Cue::PieceLost {
                continue;
            }
            voice.cursor = 0;
        }
    }

    fn sample(&mut self) -> f32 {
        let mut sum = 0.;
        self.active.retain(|&i| {
            let voice = &mut self.voices[i];
            sum += voice.samples[voice.cursor];
            voice.cursor += 1;
            voice.cursor < voice.samples.len()
        });
        sum
    }
}

#[derive(Default)]
struct Transport {
    paused: AtomicBool,
    muted: AtomicBool,
    cues: AtomicU32,
    failed: AtomicBool,
    played: AtomicU64,
}

struct Mixer {
    bed: Clip,
    length: u64,
    cursor: u64,
    effects: Effects,
    transport: Arc<Transport>,
}
impl Mixer {
    fn stream<T: SizedSample + FromSample<f32>>(
        mut self,
        device: &cpal::Device,
        config: &StreamConfig,
    ) -> Result<Stream> {
        let channels = config.channels as usize;
        let rate = config.sample_rate.0;
        let errors = self.transport.clone();
        Ok(device.build_output_stream(
            config,
            move |output: &mut [T], info| {
                let shared = &self.transport;
                let paused = shared.paused.load(Relaxed);
                let muted = shared.muted.load(Relaxed);
                let stamp = info.timestamp();
                let queued = stamp
                    .playback
                    .duration_since(&stamp.callback)
                    .unwrap_or_default();
                let ahead = (queued.as_secs_f64() * rate as f64).round() as u64;
                // Publish the estimated audible buffer start. Clamp driver jitter
                // so changing latency cannot retrigger a cue or reverse a loop.
                if !paused {
                    shared
                        .played
                        .fetch_max(self.cursor.saturating_sub(ahead), Relaxed);
                }
                let cues = shared.cues.swap(0, Relaxed);
                if muted {
                    self.effects.active.clear();
                } else if !paused && cues != 0 {
                    self.effects.trigger(cues);
                }
                for frame in output.chunks_exact_mut(channels) {
                    frame.fill_with(|| T::from_sample(0.));
                    let Some(pos) = advance(&mut self.cursor, paused, muted) else {
                        continue;
                    };
                    let [left, right] = self.bed.sample(pos % self.length, rate);
                    let fx = self.effects.sample();
                    // Shipped music and effect buses, with a hard ceiling on overlaps.
                    let mix =
                        |value: f32| T::from_sample((value * 0.55 + fx * 0.45).clamp(-1., 1.));
                    if channels == 1 {
                        frame[0] = mix((left + right) * 0.5);
                    } else {
                        frame[0] = mix(left);
                        frame[1] = mix(right);
                    }
                }
            },
            move |_| errors.failed.store(true, Relaxed),
            None,
        )?)
    }
}

#[derive(Default)]
pub struct Audio {
    stream: Option<Stream>,
    rate: u32,
    length: u64,
    clock: Clock,
    transport: Arc<Transport>,
}
impl Audio {
    pub fn new() -> Self {
        Self::open().unwrap_or_else(|err| {
            eprintln!("Audio unavailable: {err}");
            Self::default()
        })
    }

    fn open() -> Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no output device")?;
        let output = device.default_output_config()?;
        let config = output.config();
        let rate = config.sample_rate.0;
        let bed = Clip::decode(BED)?;
        let clock = Clock::analyze(&bed.0);
        let length = (bed.0.len() as u64 * rate as u64).div_ceil(44100);
        let transport = Arc::new(Transport::default());
        let mixer = Mixer {
            bed,
            length,
            cursor: 0,
            effects: Effects::load(rate)?,
            transport: transport.clone(),
        };
        // A tight fixed ALSA buffer starved on a busy virtual sink. Use
        // device defaults and compensate the driver-reported queue above.
        let stream = match output.sample_format() {
            SampleFormat::F32 => mixer.stream::<f32>(&device, &config),
            SampleFormat::I16 => mixer.stream::<i16>(&device, &config),
            SampleFormat::U16 => mixer.stream::<u16>(&device, &config),
            SampleFormat::I32 => mixer.stream::<i32>(&device, &config),
            _ => return Err("unsupported device format".into()),
        }?;
        stream.play()?;
        eprintln!(
            "Audio: {} {:?}, {length} frames/loop",
            device.name().unwrap_or_default(),
            output
        );
        Ok(Self {
            stream: Some(stream),
            rate,
            length,
            transport,
            clock,
        })
    }

    pub fn update(&mut self, paused: bool, muted: bool, events: &[Event]) -> Beat {
        let shared = &self.transport;
        shared.paused.store(paused, Relaxed);
        shared.muted.store(muted, Relaxed);
        if !paused && !muted {
            let cues = events.iter().fold(0, |bits, e| bits | e.cue().bit());
            if cues != 0 {
                shared.cues.fetch_or(cues, Relaxed);
            }
        }
        let live = self.stream.is_some() && !shared.failed.load(Relaxed);
        self.clock.read(
            live.then(|| shared.played.load(Relaxed)),
            self.rate,
            self.length,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shipped_effects_decode_overlap_and_expire() {
        let mut effects = Effects::load(48000).unwrap();
        let bits = effects.voices.iter().fold(0, |bits, v| bits | v.cue.bit());
        assert_eq!(bits.count_ones(), 19);
        assert!(effects
            .voices
            .iter()
            .all(|v| v.samples.iter().any(|x| x.abs() > 0.1)));
        effects.trigger(bits);
        effects.trigger(bits);
        assert_eq!(effects.active.len(), effects.voices.len());
        let duration = effects
            .voices
            .iter()
            .map(|v| v.samples.len())
            .max()
            .unwrap();
        for i in 0..duration {
            let expected: f32 = effects.voices.iter().filter_map(|v| v.samples.get(i)).sum();
            assert_eq!(effects.sample(), expected);
        }
        assert!(effects.active.is_empty());
        assert_eq!(effects.sample(), 0.);
    }
    #[test]
    fn clear_blast_and_impact_have_distinct_overlapping_cues() {
        let mut audio = Audio::default();
        let events = [
            Event::Clear {
                y: 700.,
                slots: 8,
                pay: 100,
                grade: "SWEPT",
            },
            Event::Blast(990., 610.),
            Event::Impact(920., 500.),
        ];
        audio.update(true, false, &events);
        audio.update(false, true, &events);
        assert_eq!(audio.transport.cues.load(Relaxed), 0);
        audio.update(false, false, &events);
        assert_eq!(audio.transport.cues.load(Relaxed).count_ones(), 3);
    }
    #[test]
    fn song_sections_follow_playback_including_the_short_break() {
        let clock = Clock { energy: vec![0.5] };
        for rate in [44100, 48000] {
            let length = rate as u64 * 1936 / 10;
            let sky = |beat: f64| {
                let frame = ((beat * 60. / 140. + 0.147) * rate as f64).round() as u64;
                clock.read(Some(frame), rate, length).weights
            };
            assert_eq!(sky(0.), [0.; 3]);
            assert_eq!(sky(36.), [1., 0., 0.]);
            assert_eq!(sky(68.), [0., 1., 0.]);
            assert_eq!(sky(132.), [0., 0., 1.]);
            assert_eq!(sky(196.), [0., 1., 0.]);
            assert_eq!(sky(260.), [1., 0., 0.]);
            assert_eq!(sky(292.), [0., 1., 0.]);
            assert_eq!(sky(339.), [1., 0., 0.]);
            assert_eq!(sky(348.), [0., 0., 1.]);
            assert_eq!(sky(404.), [0.; 3]);
            assert_eq!(
                clock.read(Some(length - 1), rate, length).weights,
                clock.read(Some(length), rate, length).weights
            );
            let transition = sky(64.);
            assert!(transition[0] > 0. && transition[1] > 0.);
            assert!((transition.iter().sum::<f32>() - 1.).abs() < 0.001);
        }
    }

    #[test]
    fn sky_follows_passages_without_jumping_on_hits_or_looping() {
        let mut samples = vec![[0.025; 2]; 44100 * 8];
        samples[44100 * 3..44100 * 6].fill([0.25; 2]);
        samples[44100] = [1.; 2];
        let clock = Clock::analyze(&samples);
        let at = |ms| clock.read(Some(ms), 1000, 8000);
        assert!(at(1000).energy < 0.01);
        assert!(at(4500).energy > 0.99);
        assert!((at(7999).energy - at(8000).energy).abs() < 0.01);
        assert!(clock.energy.windows(2).all(|w| (w[1] - w[0]).abs() < 0.1));
        assert!(Clock::analyze(&[[0.; 2]; 100]).energy[0].is_finite());
    }

    #[test]
    fn sky_phase_tracks_output_without_restart_on_pause_or_loop() {
        let clock = Clock { energy: vec![0.4] };
        let at = |ms| clock.read(Some(ms), 1000, 193600).phase;
        assert!(at(147).cos() > 0.99999);
        assert!((at(147 + 3000) - 7. * std::f32::consts::TAU / 16.).abs() < 0.0001);
        let mut position = 3500;
        let held = at(position);
        advance(&mut position, true, false);
        assert_eq!(at(position), held);
        assert!((at(193599) - at(193600)).abs() < 0.002);
        assert!((at(193747) - std::f32::consts::FRAC_PI_2).abs() < 0.0001);
        assert!(!clock.read(None, 0, 0).available);
    }
    #[test]
    fn mute_advances_while_pause_holds() {
        let mut pos = 0;
        assert_eq!(advance(&mut pos, true, false), None);
        assert_eq!(advance(&mut pos, false, false), Some(0));
        assert_eq!(advance(&mut pos, false, true), None);
        assert_eq!(advance(&mut pos, false, false), Some(2));
    }
}
