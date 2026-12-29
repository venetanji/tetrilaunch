use crate::model::{Beat, Cue, Event};

// Measure the bed once, before moving it into the audio thread. A centered
// triangular window follows phrases without turning drum hits into flashes.
#[derive(Default)]
struct Clock {
    arrangement: arrangement::Arrangement,
    energy: Vec<f32>,
}

#[path = "arrangement.rs"]
mod arrangement;
#[path = "congestion.rs"]
mod congestion;
#[path = "music.rs"]
mod music;
#[path = "timing.rs"]
mod timing;
pub(crate) use music::TRACK_NAMES;
use music::{Library, Music, Score};

#[derive(Debug, PartialEq)]
struct Buses {
    music: [f32; 2],
    machinery: f32,
}

impl Buses {
    fn mix(self, music: bool, effects: bool) -> [f32; 2] {
        let bed = if music { self.music } else { [0.; 2] };
        let texture = if effects { self.machinery } else { 0. };
        bed.map(|sample| sample + texture)
    }
}

pub(super) fn fire_inside_sky(beat: f64) -> [f32; 3] {
    song_sky(0, beat)
}

fn song_sky(track: usize, beat: f64) -> [f32; 3] {
    const SKIES: [[f32; 3]; 4] = [[0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    let mut from = SKIES[0];
    for &(entrance, palette) in timing::grid(track).2 {
        let to = SKIES[palette];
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
    fn analyze(track: usize, samples: &[[f32; 2]]) -> Self {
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
        Self {
            energy,
            arrangement: arrangement::Arrangement::analyze(track, samples),
        }
    }

    fn read(&self, track: usize, frame: Option<u64>, rate: u32, length: u64) -> Beat {
        let Some(frame) = frame else {
            return Beat::default();
        };
        let progress = (frame % length) as f64 / length as f64;
        let x = progress * self.energy.len() as f64;
        let i = x as usize;
        let a = self.energy[i];
        let b = self.energy[(i + 1) % self.energy.len()];
        // Ease the fractional last beat into a whole beat at the loop seam.
        let duration = length as f64 / rate as f64;
        let beats = timing::beat(track, duration) - timing::beat(track, 0.);
        let local = timing::beat(track, progress * duration);
        let t = (1. - (1. - progress) * beats / 16.).max(0.);
        let position = (frame / length) as f64 * beats.round()
            + local
            + (beats.round() - beats) * t * t * (3. - 2. * t);
        let meter = if track == 4 { 5. } else { 4. };
        Beat {
            position: local as f32,
            dynamics: self
                .arrangement
                .read((progress * duration) as f32, local as f32),
            bar: (position / meter).rem_euclid(1.) as f32,
            phase: (position.rem_euclid(16.) * std::f64::consts::TAU / 16.) as f32,
            energy: a + (b - a) * x.fract() as f32,
            weights: song_sky(track, local),
            available: true,
        }
    }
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
// Assets stay compressed in the binary. Only the worker decodes long beds.
struct Clip(Vec<[f32; 2]>);
impl Clip {
    fn length(&self, rate: u32) -> u64 {
        (self.0.len() as u64 * rate as u64).div_ceil(44100)
    }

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
            Self::Thaw(..) => Cue::Thaw,
            Self::Overload(_) => Cue::Overload,
            Self::Blast(..) | Self::Volatile(..) => Cue::Explosion,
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
    rate: u32,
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
            (Cue::Excellent, fx!("excellentClear"), 0.55, 1.),
            (Cue::Settle, fx!("settleStart"), 1., 1.),
            (Cue::Impact, fx!("impact"), 0.29, 1.),
            (Cue::Explosion, fx!("explosion"), 1., 1.),
            (Cue::BondBreak, fx!("bondBreak"), 1., 1.),
            (Cue::BombArm, fx!("bombArm"), 1., 1.),
            (Cue::BombDisarm, fx!("bombArm"), 1., 0.85),
            (Cue::ReloadReady, fx!("reloadReady"), 0.33, 1.),
            (Cue::PressStroke, fx!("compactorStroke"), 0.3, 1.),
            (Cue::PressHit, fx!("compactorImpact"), 0.5, 1.),
            (Cue::PieceLost, fx!("pieceLost"), 1., 1.),
            (Cue::TimeLow, fx!("timeLow"), 0.8, 1.),
            (Cue::TimeUp, fx!("timeUp"), 1., 1.),
            (Cue::Broke, fx!("broke"), 1., 1.),
            (Cue::Snap, fx!("bondBreak2"), 0.52, 0.88),
            (Cue::Thaw, fx!("thawLance"), 1., 1.),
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
            let mut samples: Vec<f32> = (0..frames)
                .map(|i| clip.sample(i, adjusted_rate)[0] * gain)
                .collect();
            if cue == Cue::ReloadReady {
                // Hold just the chirp for 45 ms. A floor hit often follows
                // readiness by one physics tick and should get the attack.
                let lead = (rate * 45 / 1000) as usize;
                samples.resize(samples.len() + lead, 0.);
                samples.rotate_right(lead);
            }
            if cue == Cue::Impact {
                // The original is almost entirely sub-bass. Bake a short
                // wood/metal transient into the same voice at device rate.
                // Never decode or allocate in the playback callback.
                let body = Clip::decode(fx!("crate"))?;
                let edge = Clip::decode(fx!("compactorImpact"))?;
                let edge_rate = (rate as f64 * 1.31).round() as u32;
                let body_rate = (rate as f64 * 0.86).round() as u32;
                for (i, sample) in samples.iter_mut().enumerate() {
                    let t = i as f32 / rate as f32;
                    let knock = body.sample(i as u64, body_rate)[0];
                    let attack = edge.sample(i as u64, edge_rate)[0];
                    *sample = (*sample + 0.94 * knock + 0.66 * attack * (-25. * t).exp())
                        * (2. - 6. * t).clamp(0., 1.);
                }
            }
            voices.push(Voice {
                cue,
                samples,
                cursor: 0,
            });
        }
        Ok(Self {
            voices,
            active: Vec::with_capacity(bank.len()),
            rate,
        })
    }

    // Each cue owns one voice. Different cues overlap, while cubes
    // lost or thawed in a cluster share one complete hit.
    fn trigger(&mut self, mut cues: u32) {
        // A collision takes precedence over the readiness chirp. Keep
        // the original 60 ms impact debounce across audio callbacks.
        if self.active.iter().any(|&i| {
            self.voices[i].cue == Cue::Impact
                && self.voices[i].cursor < (self.rate * 60 / 1000) as usize
        }) {
            cues &= !(Cue::Impact.bit() | Cue::ReloadReady.bit());
        }
        if cues & Cue::Impact.bit() != 0 {
            cues &= !Cue::ReloadReady.bit();
            self.active.retain(|&i| {
                let voice = &self.voices[i];
                voice.cue != Cue::ReloadReady || voice.cursor >= (self.rate * 45 / 1000) as usize
            });
        }
        for (i, voice) in self.voices.iter_mut().enumerate() {
            if cues & voice.cue.bit() == 0 {
                continue;
            }
            if !self.active.contains(&i) {
                self.active.push(i);
            } else if matches!(voice.cue, Cue::PieceLost | Cue::Thaw) {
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
    silence_music: AtomicBool,
    silence_fx: AtomicBool,
    cues: AtomicU32,
    failed: AtomicBool,
    played: AtomicU64,
}

fn queued_frames(queued: std::time::Duration, rate: u32) -> u64 {
    // CPAL 0.15.3 Oboe compares time since callback creation with
    // CLOCK_MONOTONIC since boot. Subtracting that as latency pins the
    // entire song to frame zero. Keep plausible device queue estimates.
    if queued > std::time::Duration::from_secs(1) {
        return 0;
    }
    (queued.as_secs_f64() * rate as f64).round() as u64
}

struct Mixer {
    music: Music,
    audible: u64,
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
                self.music.begin_buffer();
                let stamp = info.timestamp();
                let queued = stamp
                    .playback
                    .duration_since(&stamp.callback)
                    .unwrap_or_default();
                let ahead = queued_frames(queued, rate);
                // Publish track and compensated position together. Reset the
                // monotonic clock at song changes and on a genuine restart.
                if !paused {
                    let cursor = self.music.cursor;
                    if let Some(id) = self.music.playing() {
                        let last = shared.played.load(Relaxed);
                        let tag = (u64::from(self.music.take()) << 8) | (id as u64 + 1);
                        if last & 0xffff != tag || self.audible > cursor {
                            self.audible = 0;
                        }
                        self.audible = self.audible.max(cursor.saturating_sub(ahead));
                        shared.played.store((self.audible << 16) | tag, Relaxed);
                    } else {
                        shared.played.store(0, Relaxed);
                    }
                }
                let cues = shared.cues.swap(0, Relaxed);
                let effects = !shared.silence_fx.load(Relaxed);
                if muted || !effects {
                    self.effects.active.clear();
                } else if !paused && cues != 0 {
                    self.effects.trigger(cues);
                }
                let music = !shared.silence_music.load(Relaxed);
                for frame in output.chunks_exact_mut(channels) {
                    frame.fill_with(|| T::from_sample(0.));
                    let Some(buses) = self.music.output(paused, muted) else {
                        continue;
                    };
                    let [left, right] = buses.mix(music, effects);
                    let fx = self.effects.sample();
                    let mix = |value: f32| T::from_sample((value + fx * 0.45).clamp(-1., 1.));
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
    library: Arc<Library>,
    loader: Option<std::sync::mpsc::Sender<usize>>,
    score: Option<Score>,
    take: u8,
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
        let library = Arc::new(Library::default());
        let loader = Some(library.loader(rate)?);
        let transport = Arc::new(Transport::default());
        let mixer = Mixer {
            music: Music::new(library.clone(), rate),
            audible: 0,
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
        eprintln!("Audio: {} {:?}", device.name().unwrap_or_default(), output);
        Ok(Self {
            stream: Some(stream),
            rate,
            library,
            loader,
            score: None,
            take: 0,
            transport,
        })
    }

    pub fn start_take(&mut self) {
        self.take = self.take.wrapping_add(1).max(1);
    }
    pub fn song_position(&self, track: usize) -> Option<f64> {
        if self.stream.is_none() || self.transport.failed.load(Relaxed) {
            return None;
        }
        let stamp = self.transport.played.load(Relaxed);
        let tag = (u64::from(self.take) << 8) | (track as u64 + 1);
        Some(if stamp & 0xffff == tag {
            (stamp >> 16) as f64 / f64::from(self.rate)
        } else {
            0.
        })
    }
    pub fn settings(&self, music: bool, sound: bool) {
        self.transport.silence_music.store(!music, Relaxed);
        self.transport.silence_fx.store(!sound, Relaxed);
    }
    pub fn route(&mut self, scene: &crate::model::Scene, view: &crate::model::View) {
        let mut score = Score::for_scene(scene, view);
        if scene.song_run {
            score.take = self.take;
        }
        if self.score == Some(score) {
            return;
        }
        self.library.scores.force_push(score);
        if self.score.is_none_or(|s| s.track != score.track) {
            if let Some(loader) = &self.loader {
                let _ = loader.send(score.track);
            }
        }
        self.score = Some(score);
    }

    pub fn update(&mut self, paused: bool, muted: bool, events: &[Event]) -> Beat {
        let shared = &self.transport;
        shared.paused.store(paused, Relaxed);
        shared.muted.store(muted, Relaxed);
        if !paused && !muted && !shared.silence_fx.load(Relaxed) {
            let cues = events.iter().fold(0, |bits, e| {
                let bits = bits | e.cue().bit();
                if matches!(
                    e,
                    Event::Clear {
                        grade: "EXCELLENT",
                        ..
                    }
                ) {
                    bits | Cue::Excellent.bit()
                } else {
                    bits
                }
            });
            if cues != 0 {
                shared.cues.fetch_or(cues, Relaxed);
            }
        }
        let live = self.stream.is_some() && !shared.failed.load(Relaxed);
        let stamp = shared.played.load(Relaxed);
        let Some(id) = ((stamp & 255) as usize).checked_sub(1).filter(|_| live) else {
            return Beat::default();
        };
        // The outgoing track can still be playing during a crossfade.
        // Never show its late-song cues at the start of the new bay.
        let take = (stamp >> 8) as u8;
        if self.score.is_some_and(|s| (s.track, s.take) != (id, take)) {
            return Beat::default();
        }
        self.library.clocks[id]
            .get()
            .map_or_else(Beat::default, |(clock, length)| {
                let frame = stamp >> 16;
                let frame = if take == 0 {
                    frame
                } else {
                    frame.min(*length - 1)
                };
                clock.read(id, Some(frame), self.rate, *length)
            })
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn android_uptime_must_not_freeze_the_song_at_frame_zero() {
        use std::time::Duration;
        let heard = |ms| 44100_u64.saturating_sub(queued_frames(Duration::from_millis(ms), 44100));
        assert_eq!(heard(20), 43218);
        assert_eq!(heard(86_400_000), 44100);
    }

    use super::*;
    #[test]
    fn shipped_effects_decode_overlap_and_expire() {
        let mut effects = Effects::load(48000).unwrap();
        let bits = effects.voices.iter().fold(0, |bits, v| bits | v.cue.bit());
        assert_eq!(bits.count_ones(), 22);
        assert!(effects
            .voices
            .iter()
            .all(|v| v.samples.iter().any(|x| x.abs() > 0.1)));
        effects.trigger(bits);
        effects.trigger(bits);
        assert_eq!(effects.active.len(), effects.voices.len() - 1);
        let duration = effects
            .voices
            .iter()
            .map(|v| v.samples.len())
            .max()
            .unwrap();
        for i in 0..duration {
            let expected: f32 = effects
                .voices
                .iter()
                .filter(|v| v.cue != Cue::ReloadReady)
                .filter_map(|v| v.samples.get(i))
                .sum();
            assert_eq!(effects.sample(), expected);
        }
        assert!(effects.active.is_empty());
        assert_eq!(effects.sample(), 0.);
    }
    #[test]
    fn thaw_cluster_plays_one_complete_tap_alongside_the_hit() {
        let mut audio = Audio::default();
        let events = [
            Event::Impact(900., 620.),
            Event::Thaw(900., 620.),
            Event::Thaw(940., 620.),
        ];
        audio.settings(true, false);
        audio.update(false, false, &events);
        assert_eq!(audio.transport.cues.swap(0, Relaxed), 0);
        audio.settings(false, true);
        audio.update(false, false, &events);
        let cues = audio.transport.cues.swap(0, Relaxed);
        assert_eq!(cues, Cue::Thaw.bit() | Cue::Impact.bit());
        let mut effects = Effects::load(48000).unwrap();
        effects.trigger(cues);
        assert_eq!(effects.active.len(), 2);
        let tap = effects
            .voices
            .iter()
            .position(|v| v.cue == Cue::Thaw)
            .unwrap();
        let length = effects.voices[tap].samples.len();
        assert!((130 * 48..=150 * 48).contains(&length));
        for _ in 0..400 {
            effects.sample();
        }
        // The next cell in the same load thaws one physics tick later.
        effects.trigger(Cue::Thaw.bit());
        assert_eq!(effects.voices[tap].cursor, 400);
        for _ in 400..length {
            effects.sample();
        }
        assert!(!effects.active.contains(&tap));
        effects.trigger(Cue::Thaw.bit());
        assert!(effects.active.contains(&tap));
    }
    #[test]
    fn floor_hit_one_tick_after_reload_is_a_clean_impact() {
        let mut effects = Effects::load(48000).unwrap();
        effects.trigger(Cue::ReloadReady.bit());
        for _ in 0..400 {
            assert_eq!(effects.sample(), 0.);
        }
        effects.trigger(Cue::Impact.bit());
        assert_eq!(effects.active.len(), 1);
        assert_eq!(effects.voices[effects.active[0]].cue, Cue::Impact);
        // A second contact within 60 ms should not restart the first.
        for _ in 0..800 {
            effects.sample();
        }
        effects.trigger(Cue::Impact.bit() | Cue::ReloadReady.bit());
        assert_eq!(effects.active.len(), 1);
        let voice = &effects.voices[effects.active[0]];
        assert_eq!(voice.cursor, 800);
        // Estimate the attack still audible on a bass-limited speaker.
        let high_pass = |samples: &[f32]| {
            let mut low = 0.;
            samples
                .iter()
                .take(4800)
                .map(|&v| {
                    low += 0.032 * (v - low);
                    (v - low).powi(2)
                })
                .sum::<f32>()
        };
        let old = Clip::decode(include_bytes!("../../../app/public/audio/fx/impact.mp3")).unwrap();
        let original: Vec<_> = (0..4800).map(|i| old.sample(i, 48000)[0] * 0.73).collect();
        let db = 10. * (high_pass(&voice.samples) / high_pass(&original)).log10();
        eprintln!(
            "Impact attack above 250 Hz (first-order filter): {db:.1} dB relative to old cue"
        );
        assert!(db > 6.);
        assert!(voice.samples.iter().all(|s| s.abs() < 1.));
        while !effects.active.is_empty() {
            effects.sample();
        }
        effects.trigger(Cue::ReloadReady.bit());
        assert!((0..10000).any(|_| effects.sample().abs() > 0.1));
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
    fn rails_and_sky_use_the_recorded_meter_across_sixteen_beats() {
        let clock = Clock {
            energy: vec![0.5],
            ..Default::default()
        };
        for (track, meter) in [(0, 4.), (4, 5.)] {
            let (bpm, offset, _) = timing::grid(track);
            for beat in [0.5, 4.5, 5.5, 16.5, 20.5] {
                let frame = ((beat * 60. / bpm + offset) * 48000.).round() as u64;
                let sample = clock.read(track, Some(frame), 48000, 48000 * 180);
                assert!((sample.bar - (beat / meter).fract() as f32).abs() < 0.0001);
            }
        }
    }

    #[test]
    fn song_sections_follow_playback_including_the_short_break() {
        let clock = Clock {
            energy: vec![0.5],
            ..Default::default()
        };
        for rate in [44100, 48000] {
            let length = rate as u64 * 1936 / 10;
            let sky = |beat: f64| {
                let frame = ((beat * 60. / 140. + 0.147) * rate as f64).round() as u64;
                clock.read(0, Some(frame), rate, length).weights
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
                clock.read(0, Some(length - 1), rate, length).weights,
                clock.read(0, Some(length), rate, length).weights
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
        let clock = Clock::analyze(0, &samples);
        let at = |ms| clock.read(0, Some(ms), 1000, 8000);
        assert!(at(1000).energy < 0.01);
        assert!(at(4500).energy > 0.99);
        assert!((at(7999).energy - at(8000).energy).abs() < 0.01);
        assert!(clock.energy.windows(2).all(|w| (w[1] - w[0]).abs() < 0.1));
        assert!(Clock::analyze(0, &[[0.; 2]; 100]).energy[0].is_finite());
    }

    #[test]
    fn sky_phase_tracks_output_without_restart_on_pause_or_loop() {
        let clock = Clock {
            energy: vec![0.4],
            ..Default::default()
        };
        let at = |ms| clock.read(0, Some(ms), 1000, 193600).phase;
        assert!(at(147).cos() > 0.99999);
        assert!((at(147 + 3000) - 7. * std::f32::consts::TAU / 16.).abs() < 0.0001);
        assert!((at(193599) - at(193600)).abs() < 0.002);
        assert!((at(193747) - std::f32::consts::FRAC_PI_2).abs() < 0.0001);
        assert!(!clock.read(0, None, 0, 0).available);
    }
}
