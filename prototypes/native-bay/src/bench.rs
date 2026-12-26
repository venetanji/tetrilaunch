use super::*;
use std::hash::{DefaultHasher, Hasher};

const WARM: usize = 60;
const COUNT: usize = 540;

pub struct Trial {
    sim: sim::Sim,
    fx: bool,
    n: usize,
    hash: DefaultHasher,
    reference: Option<u64>,
    samples: Vec<f64>,
    range: (usize, usize),
}
impl Trial {
    pub fn new(reference: Option<u64>) -> Self {
        Self {
            sim: sim::Sim::busy(SEED),
            fx: reference.is_some(),
            n: 0,
            hash: DefaultHasher::new(),
            reference,
            samples: Vec::with_capacity(COUNT),
            range: (usize::MAX, 0),
        }
    }
    pub fn frame(&mut self, d: &mut Display) -> bool {
        let start = Instant::now();
        let texture = d
            .surface
            .get_current_texture()
            .expect("Invalid benchmark frame");
        let mut events = vec![];
        if self.n > 0 && self.n.is_multiple_of(90) {
            events.extend(self.sim.fire());
        }
        events.extend(self.sim.step());
        let scene = self.sim.scene();
        let time = self.n as f32 / 120.;
        let beats = time * 140. / 60.;
        let beat = Beat {
            position: beats + 60.,
            bar: (beats / 4.).fract(),
            phase: beats * std::f32::consts::TAU / 16.,
            // Include the two-sky overlap at the first drop in the timing.
            weights: audio::fire_inside_sky(60. + beats as f64),
            energy: 0.5 + 0.5 * (time * 1.5).sin(),
            available: true,
            dynamics: crate::model::Dynamics {
                bass: 0.8,
                mid: 0.6,
                treble: 0.7,
                hit: 0.7,
                change: 0.5,
                build: 0.,
                peak: 1.,
                reveal: 1.,
            },
        };

        d.draw(
            texture,
            &scene,
            &View {
                // Warm up in Launch Bay, then measure each new location.
                practice_track: self.n / WARM,
                session: None,
                pointer: None,
                draft: None,
                hovered: None,
                beat,
                time,
                paused: false,
                muted: true,
                fx: self.fx,
            },
            &events,
        );
        let _ = d.device.poll(wgpu::Maintain::Wait);
        let ms = start.elapsed().as_secs_f64() * 1000.;
        if self.n >= WARM {
            self.samples.push(ms);
            self.range.0 = self.range.0.min(scene.blocks.len());
            self.range.1 = self.range.1.max(scene.blocks.len());
        }
        for b in scene.blocks {
            self.hash.write_u32(b.x.to_bits());
            self.hash.write_u32(b.y.to_bits());
            self.hash.write_u32(b.angle.to_bits());
            self.hash.write_u8(b.color);
        }
        self.hash.write_u32(scene.lines);
        self.hash.write_u32(scene.press_x.to_bits());
        self.n += 1;
        if self.n < WARM + COUNT {
            return false;
        }
        self.samples.sort_unstable_by(f64::total_cmp);
        let hash = self.hash.finish();
        let median = (self.samples[COUNT / 2 - 1] + self.samples[COUNT / 2]) * 0.5;
        let p95 = self.samples[COUNT * 95 / 100 - 1];
        println!("seed={SEED} fx={} n={COUNT} median={median:.3}ms p95={p95:.3}ms blocks={:?} lines={} checksum={hash:x}",self.fx,self.range,scene.lines);
        if let Some(expected) = self.reference {
            assert_eq!(hash, expected, "Unmatched trials");
            true
        } else {
            *self = Self::new(Some(hash));
            d.art.reset();
            false
        }
    }
}

// Measure normal play end to end, including event processing and waiting for
// the next surface image. The serialized --bench intentionally excludes both
// the event loop and real audio, so it cannot tell us the playback cadence.
#[derive(Default)]
pub struct Pacing {
    last: Option<Instant>,
    intervals: Vec<f64>,
}

impl Pacing {
    pub fn presented(&mut self, display: &Display) {
        let now = Instant::now();
        let Some(last) = self.last.replace(now) else {
            return;
        };
        self.intervals.push((now - last).as_secs_f64() * 1000.);
        const WINDOW: usize = 720;
        if self.intervals.len() == WINDOW {
            self.intervals.sort_unstable_by(f64::total_cmp);
            let fps = WINDOW as f64 * 1000. / self.intervals.iter().sum::<f64>();
            println!(
                "play {}x{} n={WINDOW} fps={fps:.2} median={:.3}ms p95={:.3}ms p99={:.3}ms",
                display.config.width,
                display.config.height,
                self.intervals[WINDOW / 2],
                self.intervals[WINDOW * 95 / 100 - 1],
                self.intervals[WINDOW * 99 / 100 - 1]
            );
            self.intervals.clear();
        }
    }

    pub fn reset(&mut self) {
        self.last = None;
        self.intervals.clear();
    }
}
