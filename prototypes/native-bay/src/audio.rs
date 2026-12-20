use crate::model::Beat;

#[derive(Default)]
struct Clock {
    last: Option<(u64, u64)>,
}

impl Clock {
    // Gapless Fire inside: 140 BPM, first cue 147 ms. Use integer arithmetic
    // through the boundary so neither fractional rates nor drift double-fire.
    fn read(&mut self, frame: Option<u64>, rate: u32, length: u64, paused: bool) -> Beat {
        let Some(frame) = frame else {
            return Beat::default();
        };
        let elapsed = (frame % length) as i64 * 1000 - 147 * rate as i64;
        let ticks = elapsed * 140;
        let period = 60_000 * rate as i64;
        let index = ticks.div_euclid(period).max(0) as u64;
        let hit = (frame / length, index);
        let accent = elapsed >= 0 && self.last != Some(hit) && !paused;
        if elapsed >= 0 {
            self.last = Some(hit);
        }
        Beat {
            phase: ticks.rem_euclid(period) as f32 / period as f32,
            index,
            accent,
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

use crate::model::Event;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::io::{Cursor, ErrorKind};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed},
    Arc,
};
use symphonia::core::{
    audio::SampleBuffer, errors::Error, formats::FormatOptions, io::MediaSourceStream, probe::Hint,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const BED: &[u8] = include_bytes!("../../../app/public/audio/music/bay-1.mp3");
const SHOT: &[u8] = include_bytes!("../../../app/public/audio/fx/shoot.mp3");
const CLEAR: &[u8] = include_bytes!("../../../app/public/audio/fx/lineClear.mp3");

// Decode the three shipped MP3s once at startup (~66 MiB PCM for the bed).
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

#[derive(Default)]
struct Transport {
    paused: AtomicBool,
    muted: AtomicBool,
    cues: AtomicU8,
    failed: AtomicBool,
    played: AtomicU64,
}

struct Mixer {
    bed: Clip,
    length: u64,
    cursor: u64,
    effects: [Clip; 2],
    starts: [Option<u64>; 2],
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
                    self.starts = [None; 2];
                }
                for (i, start) in self.starts.iter_mut().enumerate() {
                    if cues & (1 << i) != 0 && !paused && !muted {
                        *start = Some(self.cursor);
                    }
                }
                for frame in output.chunks_exact_mut(channels) {
                    frame.fill_with(|| T::from_sample(0.));
                    let Some(pos) = advance(&mut self.cursor, paused, muted) else {
                        continue;
                    };
                    let [left, right] = self.bed.sample(pos % self.length, rate);
                    let mut fx = 0.;
                    for (clip, start) in self.effects.iter().zip(self.starts) {
                        if let Some(first) = start {
                            fx += clip.sample(pos - first, rate)[0];
                        }
                    }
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
        let length = (bed.0.len() as u64 * rate as u64).div_ceil(44100);
        let transport = Arc::new(Transport::default());
        let mixer = Mixer {
            bed,
            length,
            cursor: 0,
            effects: [Clip::decode(SHOT)?, Clip::decode(CLEAR)?],
            starts: [None; 2],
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
            clock: Clock::default(),
        })
    }

    pub fn update(&mut self, paused: bool, muted: bool, events: &[Event]) -> Beat {
        let shared = &self.transport;
        shared.paused.store(paused, Relaxed);
        shared.muted.store(muted, Relaxed);
        if !paused && !muted {
            let cues = events.iter().fold(0, |bits, e| {
                bits | match e {
                    Event::Shot => 1,
                    Event::Clear(_) | Event::Blast(..) => 2,
                    Event::Impact(..) => 0,
                }
            });
            if cues != 0 {
                shared.cues.fetch_or(cues, Relaxed);
            }
        }
        let live = self.stream.is_some() && !shared.failed.load(Relaxed);
        self.clock.read(
            live.then(|| shared.played.load(Relaxed)),
            self.rate,
            self.length,
            paused,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_accent_at_crossing_even_after_a_stall() {
        let mut clock = Clock::default();
        assert!(!clock.read(Some(7055), 48000, 480000, false).accent);
        let hit = clock.read(Some(7056), 48000, 480000, false);
        assert!(hit.available && hit.accent && hit.phase == 0. && hit.index == 0);
        assert!(!clock.read(Some(7056), 48000, 480000, false).accent);
        let late = clock.read(Some(55056), 48000, 480000, false);
        assert!(late.accent && late.index == 2);
        assert!((late.phase - 1. / 3.).abs() < 0.0001);
        assert!(!clock.read(Some(55057), 48000, 480000, false).accent);
    }
    #[test]
    fn loop_rearms_without_firing_at_seam() {
        let mut clock = Clock::default();
        assert!(clock.read(Some(147), 1000, 193600, false).accent);
        assert!(!clock.read(Some(193600), 1000, 193600, false).accent);
        assert!(clock.read(Some(193747), 1000, 193600, false).accent);
    }
    #[test]
    fn no_replay_on_resume_or_device_loss() {
        let mut clock = Clock::default();
        assert!(!clock.read(Some(147), 1000, 2000, true).accent);
        assert!(!clock.read(Some(147), 1000, 2000, false).accent);
        let silent = clock.read(None, 0, 0, false);
        assert!(!silent.accent && !silent.available);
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
