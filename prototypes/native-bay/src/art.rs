#[path = "bay_frame.rs"]
mod bay_frame;
#[path = "celebration.rs"]
mod celebration;
#[path = "front.rs"]
mod front;
#[path = "mobile_menu.rs"]
mod mobile_menu;
#[path = "prompts.rs"]
mod prompts;
pub use mobile_menu::menu_field;
#[path = "instruments.rs"]
mod instruments;
#[path = "workshop.rs"]
mod workshop;
#[path = "yard.rs"]
mod yard;
pub use instruments::{touch_command, undo_at, SystemRack};
pub use yard::{hit as yard_hit, Hit, PAGE};
#[path = "belt.rs"]
mod belt;
#[path = "furnace.rs"]
mod furnace;
use furnace::Furnace;
#[path = "harbor.rs"]
mod harbor;
#[path = "junk.rs"]
mod junk;
#[path = "orbit.rs"]
mod orbit;
#[path = "railway.rs"]
mod railway;
#[path = "traffic.rs"]
mod traffic;
#[path = "works.rs"]
mod works;
pub use belt::control_at;
#[path = "ui.rs"]
mod ui;
pub use ui::{menu_click, menu_key};

use crate::{
    model::{Beat, Block, Event, Item, Scene, View, CRYO},
    GpuFrame,
};
use bytemuck::{Pod, Zeroable};
use std::f32::consts::TAU;

const NAVY: u32 = 0x100f20;
const STEEL: u32 = 0x313145;
const COOL: u32 = 0x77dfbe;
const GOLD: u32 = 0xffbd48;
const LABEL: u32 = 0xb6b9cc;
const PANEL: u32 = 0x1a1929;
const RECESS: u32 = 0x29283c;
const EDGE: u32 = 0x50495a;
const IRON: u32 = 0x776c72;
const HOT: u32 = 0xff7650;
const WHITE: u32 = 0xffefd1;
const DIM: u32 = 0xada6b0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Shape {
    rect: [f32; 4],
    color: [u8; 4],
    style: [f32; 4],
    glyph: [u32; 2],
    aspect: f32,
}

struct Landing {
    point: [f32; 2],
    clarity: f32,
}

// Same 32-bit wrapping arithmetic as render.ts arcJitter. Pausing freezes
// the sample, and rendering never consumes any of the gameplay RNG.
fn arc_jitter(index: u32, step: u32, axis: u32) -> f32 {
    let h = index
        .wrapping_mul(374_761_393)
        .wrapping_add(step.wrapping_mul(668_265_263))
        .wrapping_add(axis.wrapping_mul(2_246_822_519));
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    (h >> 8) as f32 / 8_388_608. - 1.
}

#[derive(Default)]
struct Batch(Vec<Shape>);

// Fast attacks tint local details. Silhouettes follow the slower choreography.
fn tint(from: u32, to: u32, amount: f32) -> u32 {
    let a = from.to_be_bytes();
    let b = to.to_be_bytes();
    u32::from_be_bytes(std::array::from_fn(|i| {
        let start = a[i] as f32;
        (start + (b[i] as f32 - start) * amount).round() as u8
    }))
}

impl Batch {
    fn background_actors(&mut self, bay: usize, beat: Beat) {
        match bay {
            2 => self.harbor(beat),
            3 => self.railway(beat),
            4..=6 => self.works(bay, beat),
            7..=10 => self.orbit(bay, beat),
            _ => {}
        }
    }

    fn shape(&mut self, rect: [f32; 4], hex: u32, kind: f32) -> &mut Shape {
        let [_, r, g, b] = hex.to_be_bytes();
        self.0.push(Shape {
            rect,
            color: [r, g, b, 255],
            style: [kind, 1., 0., 0.],
            glyph: [0, 0],
            aspect: 1.,
        });
        self.0.last_mut().unwrap()
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.shape([x, y, w, h], c, 0.);
    }
    fn rod(&mut self, start: [f32; 2], end: [f32; 2], width: f32, c: u32) {
        let ([x, y], [u, v]) = (start, end);
        let len = (u - x).hypot(v - y).max(0.01);
        // Pad machinery for screen-space edge smoothing on rotated rods.
        // Small icon strokes keep their exact width.
        let (style, pad) = if width >= 4. { (6., 4.) } else { (0., 0.) };
        self.shape(
            [(x + u) * 0.5, (y + v) * 0.5, len + pad, width + pad],
            c,
            style,
        )
        .style = [style, (u - x) / len, (v - y) / len, 0.];
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, width: f32, c: u32) {
        self.shape([x, y, r * 2., r * 2.], c, 2.).style[3] = width;
    }
    fn light(&mut self, rect: [f32; 4], c: u32, a: f32) {
        if a > 0.01 {
            self.shape(rect, c, 3.).color[3] = (a * 255.) as u8;
        }
    }
    fn glyph(&mut self, rect: [f32; 4], color: u32, bits: [u8; 8]) {
        self.shape(rect, color, 4.).glyph = [
            u32::from_le_bytes(bits[..4].try_into().unwrap()),
            u32::from_le_bytes(bits[4..].try_into().unwrap()),
        ];
    }
    fn text(&mut self, x: f32, y: f32, size: f32, c: u32, s: &str) {
        self.condensed(x, y, size, size, c, s);
    }
    fn condensed(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32, s: &str) {
        self.lettering([x, y], [w, h], false, c, s);
    }
    fn lettering(&mut self, [x, y]: [f32; 2], [w, h]: [f32; 2], centered: bool, c: u32, s: &str) {
        // Keep tabular advances for animated values. The three distance
        // fields share one tile: JetBrains Mono, Orbitron, Press Start 2P.
        let (face, advance, line) = if h >= 50. {
            (2, 40., 44.)
        } else if h >= 21.
            && s.bytes()
                .all(|ch| ch.is_ascii_digit() || b"$/ .:+-%".contains(&ch))
        {
            (1, 33., 35.)
        } else {
            (0, 28., 43.)
        };
        // Crop the empty border from each tile. Its 48 x 56 inner
        // rectangle contains every printable contour and its smoothing.
        let gw = 48. * w / advance;
        let gh = 56. * h / line;
        let start = if centered {
            -0.5 * w * s.chars().count() as f32
        } else {
            0.
        };
        for (i, ch) in s.chars().enumerate() {
            if ch.is_ascii_graphic() {
                let code = ch as u32 - 32;
                let pen = start + w * (i as f32 + 0.5);
                let rect = [x + pen, y + h * 0.5 + gh / 28., gw, gh];
                let letter = self.shape(rect, c, 10.);
                letter.glyph = [code, face];
                // Keep the signed distance to the line anchor until menu layout.
                letter.style[3] = pen;
            }
        }
    }
}

// The audio device reports whole buffers. Smooth the motion between those
// updates, following the shortest path when the 16-beat phase wraps.
fn follow_music(previous: Beat, target: Beat, dt: f32) -> Beat {
    if !previous.available || !target.available {
        return target;
    }
    let blend = 1. - (-dt.max(0.) / 0.085).exp();
    let delta = target.phase - previous.phase;
    let arc = delta - TAU * (delta / TAU).round();
    // Keep individual steps on the audio clock and never interpolate
    // across a song restart. The 16-beat phase alone can't stage a scene.
    let position = if dt <= 0. {
        previous.position
    } else if (target.position - previous.position).abs() > 0.5 {
        target.position
    } else {
        previous.position + (target.position - previous.position) * (1. - (-dt / 0.017).exp())
    };
    Beat {
        position,
        dynamics: if dt > 0. {
            target.dynamics
        } else {
            previous.dynamics
        },
        bar: if dt > 0. { target.bar } else { previous.bar },
        phase: (previous.phase + arc * blend).rem_euclid(TAU),
        energy: previous.energy + (target.energy - previous.energy) * blend,
        weights: std::array::from_fn(|i| {
            previous.weights[i] + (target.weights[i] - previous.weights[i]) * blend
        }),
        available: true,
    }
}

fn location(scene: &Scene, view: &View) -> usize {
    if let Some(session) = view.session {
        // Settlement advances the run before the player leaves the old bay.
        if scene.over && scene.won {
            if let Some(receipt) = session.receipt {
                return usize::from(receipt.bay);
            }
        }
        return usize::from(session.run.bay);
    }
    match view.practice_track {
        n @ 0..=9 => n + 1,
        n @ 10..=12 => n - 8,
        _ => 1,
    }
}

// The stinger replaces the recording and its clock. Keep both the last
// visible beat (including the smoothed phase) and the scenery timer while
// the sweep, receipt or loss is showing. The HUD and particles keep ticking.
#[derive(Default)]
struct Backdrop {
    beat: Beat,
    time: f32,
}

impl Backdrop {
    fn update(&mut self, scene: &Scene, beat: Beat, time: f32) {
        if scene.finish_age.is_some() || scene.over || scene.overtime {
            return;
        }
        self.beat = follow_music(self.beat, beat, time - self.time);
        self.time = time;
    }
}

pub struct Art {
    backdrop: Backdrop,
    pistons: bay_frame::Pistons,
    lobby: front::Lobby,
    counters: instruments::Counters,
    furnace: Furnace,
    pipeline: wgpu::RenderPipeline,
    atlas: wgpu::BindGroup,
    stage: junk::PuzzleArt,
    buffer: wgpu::Buffer,
    batch: Batch,
    skyline_len: usize,
    uploaded: bool,
    award_at: Option<f32>,
    bursts: Vec<(f32, Event, f32)>,
    last_time: f32,
}

impl Art {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("art.wgsl"));
        let attrs = wgpu::vertex_attr_array![
            0 => Float32x4,
            1 => Unorm8x4,
            2 => Float32x4,
            3 => Uint32x2,
            4 => Float32
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Bay / instanced quads"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: size_of::<Shape>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attrs,
                }],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        // Keep the static yard at the front of both buffers. Only its
        // projection changes when the drawable aspect ratio changes.
        let mut batch = Batch::default();
        batch.skyline();
        let skyline_len = batch.0.len();
        let stage = junk::PuzzleArt::new(device);
        Self {
            backdrop: Backdrop::default(),
            pistons: Default::default(),
            lobby: Default::default(),
            counters: Default::default(),
            furnace: Furnace::default(),
            atlas: junk::atlas(device, queue, &pipeline, &stage),
            stage,
            pipeline,
            buffer: Self::buffer(device, 2048),
            batch,
            skyline_len,
            uploaded: false,
            award_at: None,
            bursts: vec![],
            last_time: 0.,
        }
    }

    fn buffer(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Bay / shapes"),
            size: (count * size_of::<Shape>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub fn reset(&mut self) {
        self.backdrop = Backdrop::default();
        self.award_at = None;
        self.counters = Default::default();
        self.last_time = 0.;
        self.pistons = Default::default();
        self.furnace = Furnace::default();
        self.bursts.clear();
    }

    pub fn draw(&mut self, gpu: GpuFrame<'_>, scene: &Scene, view: &View, events: &[Event]) {
        if !view.fx || view.time < self.last_time {
            self.bursts.clear();
        }
        self.furnace.update(scene, view.time - self.last_time);
        self.backdrop.update(scene, view.beat, view.time);
        let elapsed = (view.time - self.last_time).clamp(0., 0.1);
        self.last_time = view.time;
        self.bursts.retain(|(start, e, _)| {
            view.time - *start
                < if matches!(e, Event::Clear { .. }) {
                    celebration::CLEAR_DURATION
                } else {
                    0.6
                }
        });
        if view.fx {
            self.bursts.extend(
                events
                    .iter()
                    .filter(|e| {
                        !matches!(e, Event::Sound(_) | Event::Clear { .. } | Event::Thaw(..))
                    })
                    .take(12)
                    .chain(
                        events
                            .iter()
                            .filter(|e| matches!(e, Event::Clear { .. } | Event::Thaw(..))),
                    )
                    .map(|&e| (view.time, e, scene.angle)),
            );
            self.bursts.drain(..self.bursts.len().saturating_sub(32));
        }
        let b = &mut self.batch;
        b.0.truncate(self.skyline_len);
        let bay = location(scene, view);
        let puzzle = scene.hud.as_ref().is_some_and(|h| h.fit_room.is_some());
        if puzzle {
            self.stage.load(gpu.queue, bay as u8)
        }
        if let Some(crate::campaign::Layout::Tower(h)) = scene.menu.as_ref().map(|m| &m.layout) {
            self.stage.load(gpu.queue, h.floor);
        }
        if let Some(crate::campaign::Layout::Puzzles(bays)) = scene.menu.as_ref().map(|m| &m.layout)
        {
            self.stage.load(gpu.queue, bays[0].level.id);
        }
        // Only Launch Bay uses the original transparent yard silhouette.
        b.0[1].color[3] = if bay == 1 && !puzzle { 255 } else { 0 };
        let Backdrop { beat, time } = self.backdrop;
        let sky = &mut b.0[0];
        sky.style[3] = beat.phase;
        // The sky is opaque. Reserve zero alpha for disabled effects and
        // use the remaining values for the pre-transition buildup.
        let [moon, eclipse, twins] = if view.fx { beat.weights } else { [0.; 3] };
        let playing = view.fx && beat.available;
        sky.style[1] = if playing { beat.position } else { 0. };
        // The Foundry uses the music cursor for lava flow. Its free time
        // component carries the side-vent envelope to the painted plumes.
        sky.style[2] = if bay == 5 && !puzzle {
            works::foundry_sides(beat.position)
        } else {
            time
        };
        let d = beat.dynamics;
        let byte = |v: f32| (255. * v).round() as u8;
        sky.color = [
            bay as u8 + if puzzle { 20 } else { 0 },
            byte(eclipse),
            byte(twins),
            if playing {
                1 + (254. * d.build).round() as u8
            } else {
                0
            },
        ];
        let peak = if matches!(bay, 3 | 6 | 8) {
            d.reveal
        } else {
            d.peak
        };
        sky.glyph = [
            u32::from_le_bytes([beat.energy, d.hit, d.change, peak].map(byte)),
            u32::from_le_bytes([moon, d.bass, d.mid, d.treble].map(byte)),
        ];
        if view.fx {
            b.weather(bay, time, beat.energy);
            if !puzzle {
                b.song_lights(bay, beat);
                if playing {
                    b.background_actors(bay, beat);
                }
                // The hotel and express take the place of their old traffic
                // loops. Retain those loops when playback isn't available.
                if !playing || bay > 3 {
                    let start = b.0.len();
                    b.traffic(bay, time, beat);
                    if playing {
                        b.fade_from(start, if matches!(bay, 6 | 8 | 9) { 0.47 } else { 0.84 });
                    }
                }
            }
        }
        let backdrop_end = b.0.len() as u32;
        let framed = scene.hud.is_some() && (scene.menu.is_none() || view.paused);
        let rail = crate::MOBILE && scene.menu.is_none() && scene.hud.is_some();
        let left = rail && scene.hud.as_ref().is_some_and(|h| h.left_rail);
        let safe_menu = crate::game_field(gpu.content, false, false);
        let field = if framed {
            crate::play_field(gpu.content, gpu.surface[1], rail, left)
        } else {
            safe_menu
        };
        let show_world = scene.menu.is_none() || (scene.hud.is_some() && view.paused);
        if show_world {
            b.pile_shade(field, gpu.surface);
        }
        let world_start = b.0.len() as u32;
        if show_world {
            if view.fx && !scene.over {
                b.crosswind(scene, view.time);
            }
            b.rails(scene, view.fx, view.beat);
            if puzzle {
                b.puzzle_stencil(scene, false);
            } else {
                for &[x, y] in &scene.target_cells {
                    b.shape([x, y, 38., 38.], COOL, 0.).color[3] = 70;
                    b.circle(x, y, 16., 2., COOL);
                }
            }
            if view.fx {
                self.furnace.draw(b, view.time);
            }
            b.compactor(scene, view.fx, view.beat);
            if scene.pile_heat > 0. && view.fx {
                b.vent(scene.press_x, view.time);
            }
            let landing = b.guide(scene, view.time, view.fx);
            let cargo_start = b.0.len();
            b.belt(scene);
            b.cannon(scene);
            for block in &scene.blocks {
                b.cargo(block);
            }
            for &[x, y] in &scene.bombs {
                b.bomb(x, y);
            }
            if let Some([x, y]) = scene.bomb.filter(|_| scene.bombs.is_empty()) {
                b.bomb(x, y);
            }
            // Keep the silhouette readable when aiming through settled cargo.
            b.landing_preview(scene, landing);
            b.cargo_set(cargo_start, bay);
            if puzzle {
                b.puzzle_stencil(scene, true);
            }
            for &(start, event, angle) in &self.bursts {
                b.burst(event, view.time - start, angle);
            }
            if let Some(age) = scene.finish_age.filter(|_| view.fx && scene.song_run) {
                b.finish_sweep(scene.press_x, scene.press_top, age);
            }
            b.thaw_marks(&scene.blocks);
            b.plant(scene, view.fx, view.beat);
            if let Some(h) = &scene.hud {
                b.instruments(scene, h, view, &mut self.counters);
            } else {
                b.factory(scene, view);
                b.rack(
                    scene,
                    view.session.is_some(),
                    if view.paused || scene.over {
                        None
                    } else {
                        view.hovered
                    },
                );
            }
        }
        let trim_start = b.0.len() as u32;
        if framed {
            self.pistons
                .follow(bay_frame::Pistons::target(view.beat, view.time), elapsed);
            b.bay_frame(scene, self.pistons, view.fx);
        }
        let menu_start = b.0.len() as u32;
        if !scene
            .menu
            .as_ref()
            .is_some_and(|m| m.flight.is_some() || m.medal.is_some())
        {
            self.award_at = None;
        }
        if let Some(menu) = &scene.menu {
            let age = if (menu.flight.is_some() || menu.medal.is_some()) && view.fx {
                view.time - *self.award_at.get_or_insert(view.time)
            } else {
                f32::INFINITY
            };
            if !self.lobby.draw(b, menu, scene.focus, view, elapsed) {
                b.yard(menu, scene.focus, view, age);
            }
        } else if let Some(draft) = view.draft {
            b.setup(draft);
        } else if let Some(s) = view.session.filter(|_| scene.over && !view.paused) {
            b.station(s, scene, view);
        } else if view.paused || scene.over {
            b.overlay(scene, view);
        }

        let menu = if let Some(m) = scene.menu.as_ref().filter(|_| crate::MOBILE) {
            mobile_menu::place(&mut b.0[menu_start as usize..], gpu.content, m)
        } else {
            safe_menu
        };
        let board_end = b.0.len() as u32;
        let mut controls = board_end;
        if rail {
            controls = b.touch_rail();
            if left {
                for q in &mut b.0[board_end as usize..] {
                    q.rect[0] -= 1280. - crate::RAIL;
                }
            }
        }
        let [sw, sh] = gpu.surface.map(|n| n as f32);
        let aspect = sw * 9. / (sh * 16.);
        if b.0[0].aspect != aspect {
            self.uploaded = false;
        }
        for shape in &mut b.0[..backdrop_end as usize] {
            shape.aspect = aspect;
        }
        let bytes = bytemuck::cast_slice(&b.0);
        if bytes.len() as u64 > self.buffer.size() {
            self.buffer = Self::buffer(gpu.device, b.0.len().next_power_of_two());
            self.uploaded = false;
        }
        if self.uploaded {
            // Only the sky, silhouette and the dynamic suffix can change.
            let offset = self.skyline_len * size_of::<Shape>();
            gpu.queue
                .write_buffer(&self.buffer, 0, &bytes[..2 * size_of::<Shape>()]);
            gpu.queue
                .write_buffer(&self.buffer, offset as u64, &bytes[offset..]);
        } else {
            gpu.queue.write_buffer(&self.buffer, 0, bytes);
            self.uploaded = true;
        }
        let mut pass = gpu.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Bay"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: gpu.target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let [x, y, w, h] = field;
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.atlas, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        // The backdrop covers the drawable, including the gesture inset.
        // Menus keep their own safe-area mapping even while paused.
        pass.draw(0..4, 0..world_start);
        pass.set_viewport(x, y, w, h, 0., 1.);
        pass.draw(0..4, world_start..trim_start);
        if framed {
            let offset = crate::TRIM * w / 1280.;
            pass.set_viewport(
                (x + offset).min(sw - w),
                (y + offset).min(sh - h),
                w,
                h,
                0.,
                1.,
            );
            pass.draw(0..4, trim_start..menu_start);
        }
        if menu_start < board_end {
            let [mx, my, mw, mh] = menu;
            pass.set_viewport(mx, my, mw, mh, 0., 1.);
            pass.draw(0..4, menu_start..board_end);
        }
        if rail {
            let shift = (crate::RAIL + if left { 0. } else { crate::TRIM }) * w / 1280.;
            let origin = if left {
                (x - shift).max(gpu.content[0] as f32)
            } else {
                (x + shift).min((gpu.content[0] + gpu.content[2]) as f32 - w)
            };
            // The casing continues behind the home indicator. The controls
            // still share the safe world viewport and its inverse touch map.
            pass.set_viewport(origin, 0., w, sh, 0., 1.);
            pass.draw(0..4, board_end..controls);
            pass.set_viewport(origin, y, w, h, 0., 1.);
            pass.draw(0..4, controls..b.0.len() as u32);
        }
    }
}

impl Batch {
    fn skyline(&mut self) {
        self.shape([640., 360., 1280., 720.], 0, 1.);
        // Keep the horizon open for the live sun and eclipse.
        self.yard_skyline();
        self.rect(640., 685., 1280., 70., NAVY);
        for i in 0..20 {
            let x = i as f32 * 64. + 32.;
            self.rect(x, 688., 58., 48., PANEL);
            for j in 0..3 {
                self.rect(x, 674. + 12. * j as f32, 42., 6., NAVY);
            }
            self.rect(x, 654., 62., 8., STEEL);
            self.rect(x, 651., 60., 2., EDGE);
        }
    }

    fn weather(&mut self, bay: usize, time: f32, energy: f32) {
        let (dx, dy, w, h, color) = match bay {
            2 => (-58., 230., 2., 12., 0x7fcbd9),
            3 => (73., -6., 6., 2., 0xf9c287),
            5 | 10 => (8., -72., 2., 5., 0xff8843),
            6 => (-14., 29., 4., 4., 0xc3f1ff),
            7 => (-4., -28., 3., 3., 0xadff41),
            8 => (-106., 47., 14., 2., 0xffdec2),
            _ => return,
        };
        let n = if bay == 8 { 8 } else { 70 };
        for i in 0..n {
            let r = i as f32;
            let speed = 0.55 + (r * 0.618).fract();
            let y = (r * 197.3 + dy * time * speed).rem_euclid(620.);
            let x = (r * 317.4 + dx * time * speed + (y * 0.02 + r).sin() * 13.).rem_euclid(1280.);
            let alpha = (0.48 + energy * 0.4) * (y * 0.005067).sin() * speed;
            let shape = self.shape([x.round(), y.round(), w, h], color, 0.);
            shape.color[3] = (alpha * 155.) as u8;
            let angle: f32 = match bay {
                2 => 0.23,
                8 => -0.42,
                _ => 0.,
            };
            shape.style[1] = angle.cos();
            shape.style[2] = angle.sin();
        }
    }

    fn crosswind(&mut self, scene: &Scene, time: f32) {
        // Use the wind the shot actually feels (after launcher stabilization).
        // A nearly full gauge or a large absolute force can signal a gust.
        let Some(h) = &scene.hud else { return };
        if h.wind_max <= 0. {
            return;
        }
        let strength = scene.wind.abs() / h.wind_max.min(0.13);
        let t = ((strength - 0.68) / 0.32).clamp(0., 1.);
        if t <= 0. {
            return;
        }
        let gust = t * t * (3. - 2. * t);
        let dir = scene.wind.signum();
        // Keep paths independent of gust amplitude. Changing speed by
        // multiplying the entire clock would jump the trails between frames.
        for i in 0..13 {
            let r = i as f32;
            let depth = 0.5 + 0.5 * arc_jitter(i, 0, 0);
            let phase = (time * (0.31 + depth * 0.23) + r * 0.382).fract();
            let x = 640. + dir * (phase - 0.5) * 1640.;
            let y = 105.
                + (i * 7 % 13) as f32 * 23.
                + 8. * arc_jitter(i, 0, 1)
                + 10. * (time * 2.1 + r).sin();
            let length = 72. + depth * 96.;
            let a = gust * (0.55 + 0.45 * depth) * (phase * std::f32::consts::PI).sin();
            let trail = self.shape([x, y, length, 24.], 0xa4e5ed, 32.);
            trail.style[3] = dir;
            trail.color[3] = (a * 132.).round() as u8;
            if i % 2 == 0 {
                // A tumbling fleck ahead of the taper makes the direction
                // readable even at the instant a strong wind sets in.
                let (s, c) = (time * 5. + r).sin_cos();
                let chip = self.shape(
                    [x + dir * (length * 0.5 + 4.), y + 3. * s, 6., 2.5],
                    GOLD,
                    0.,
                );
                chip.style = [0., c, s, 0.];
                chip.color[3] = (a * 184.).round() as u8;
            }
        }
    }

    // Draw with the full surface, before the board viewport clips at the
    // last slot. Keep the fade anchored to the original 680 x 600 bay mask.
    fn pile_shade(&mut self, [x, y, w, h]: [f32; 4], surface: [u32; 2]) {
        let [sw, sh] = surface.map(|n| n as f32);
        let left = (x * 1280. + w * 600.) / sw;
        let top = (y * 720. + h * 120.) / sh;
        let rect = [
            (1280. + left) * 0.5,
            (720. + top) * 0.5,
            1280. - left,
            720. - top,
        ];
        self.shape(rect, 0x090b1d, 7.).glyph =
            [680. * 0.40 * w / sw, 600. * 0.45 * h / sh].map(f32::to_bits);
    }
    fn rails(&mut self, s: &Scene, fx: bool, beat: Beat) {
        let overloaded = s.overloaded;
        for i in 0..9 {
            self.rect(960. + 40. * i as f32, 540., 1., 360., 0x243450);
            self.rect(1120., 360. + 40. * i as f32, 320., 1., 0x243450);
        }
        for i in 0..s.slots {
            let x = 1260. - 40. * i as f32;
            self.rect(x, 717., 34., 5., if overloaded { HOT } else { COOL });
            for dir in [-1., 1.] {
                self.rod([x + dir * 6., 687.], [x, 693.], 2., 0x377588);
            }
        }
        // One registration mark per row, always aligned with the slot
        // boundary. Let a glint pass the marks without moving the ruler.
        let edge = 1280. - s.slots as f32 * 40.;
        let ink = if overloaded { HOT } else { 0x68b6c5 };
        for row in 0..9 {
            let y = 360. + row as f32 * 40.;
            let z = (beat.bar + row as f32 / 9.).fract();
            let gleam = if fx && beat.available && !overloaded {
                (1. - z * 4.).max(0.).powi(2) * beat.energy
            } else {
                0.
            };
            let width = if row % 3 == 0 { 9. } else { 5. };
            self.shape([edge + width * 0.5, y, width, 2.], ink, 0.)
                .color[3] = 205;
            self.shape([edge - 1., y + 11., 2., 22.], ink, 0.).color[3] = if overloaded {
                255
            } else {
                (132. + gleam * 115.) as u8
            };
            self.shape([edge - 1., y + 30., 2., 4.], ink, 0.).color[3] = 198;
        }
    }
    fn piston(&mut self, plate: f32, axis: f32) {
        // Slice the 96×48 piston at the socket and the end cap. The shaft
        // runs through row 27. Stretch only its opaque chrome cross-section
        // and tuck both ends under the rigid parts, even at fractional x.
        const SCALE: f32 = 1.5;
        let socket = 664.; // Leaves 6 px of exposed shaft with Bay Extension.
        let joint = plate - 24.;
        let span = joint - socket + 6.;
        self.machine(
            [(socket + joint) * 0.5, axis, span, 10. * SCALE],
            [239, 22, 1, 10],
            0.,
        );
        let barrel = 74. * SCALE;
        self.machine(
            [
                socket - barrel * 0.5,
                axis - 3. * SCALE,
                barrel,
                48. * SCALE,
            ],
            [160, 0, 74, 48],
            0.,
        );
        self.machine(
            [joint + 6. * SCALE, axis, 12. * SCALE, 14. * SCALE],
            [244, 20, 12, 14],
            0.,
        );

        // Bolt the moving cap to the back of the press.
        self.rect(plate - 4., axis, 14., 44., NAVY);
        self.rect(plate - 4., axis, 10., 40., IRON);
        self.rect(plate - 3., axis + 1., 8., 38., STEEL);
        for y in [axis - 15., axis + 15.] {
            self.rect(plate - 5., y, 6., 6., NAVY);
            self.rect(plate - 5., y - 1., 4., 3., GOLD);
        }
    }
    // The rail's chipped paint lives in part coordinates. Only its recessed
    // lamps and reflections move. The side number selects a distinct casting.
    fn safety_rail(&mut self, rect: [f32; 4], side: f32, color: u32, fx: bool, beat: Beat) {
        let plate = self.shape(rect, color, 12.);
        plate.style[3] = side;
        if fx && beat.available {
            let pulse = (beat.phase * 16.).cos().max(0.).powi(3);
            plate.glyph = [
                beat.bar.to_bits(),
                (0.15 + 0.55 * beat.energy + 0.3 * pulse).to_bits(),
            ];
        }
    }

    fn compactor(&mut self, scene: &Scene, fx: bool, beat: Beat) {
        let press_top = if scene.press_top > 0. {
            scene.press_top
        } else {
            crate::sim::PRESS_TOP
        };
        let press_width = if scene.press_width > 0. {
            scene.press_width
        } else {
            crate::sim::PRESS_WIDTH
        };
        let x = scene.press_x;
        let left = x - press_width;
        let mid = (x + left) * 0.5;
        let height = 720. - press_top;
        let y = press_top + height * 0.5;
        let amber = GOLD;
        let signal = if scene.warning {
            WHITE
        } else if scene.pressing {
            amber
        } else {
            COOL
        };
        // Drive both joints from the same interpolated face as the plate.
        for dy in [-86., 86.] {
            self.piston(left, y + dy);
        }
        self.safety_rail(
            [mid, y, press_width, height],
            0.,
            signal,
            fx && !scene.warning,
            beat,
        );
        // Always show the exact collision plane and warning, even in reduced motion.
        self.rect(x - 1.5, y, 3., height, signal);
        self.rect(mid, press_top + 2., press_width, 4., signal);
        if fx {
            self.light(
                [x, press_top, 76., 55.],
                signal,
                if scene.warning { 0.7 } else { 0.23 },
            );
        }
        // Keep the warning lights off the moving rod and visible with FX off.
        for x in [610., 636.] {
            self.rect(x, y - 118., 8., 12., NAVY);
            self.rect(x, y - 118., 4., 10., STEEL);
        }
        self.rect(623., y - 127., 58., 16., NAVY);
        self.rect(623., y - 128., 54., 12., STEEL);
        // The sky eases across callbacks. The lamp needs the audible beat.
        let lamp = if fx && beat.available && (beat.phase * 16.).cos() > 0.72 {
            if scene.overloaded {
                HOT
            } else {
                GOLD
            }
        } else {
            EDGE
        };
        let side = if scene.warning { WHITE } else { lamp };
        for (x, color) in [(607., side), (623., lamp), (639., side)] {
            self.rect(x, y - 128., 12., 6., color);
        }
    }

    fn vent(&mut self, face: f32, time: f32) {
        // Confine exhaust and embers to the hot press. These short plumes
        // never wash out the cargo or pulse the whole screen.
        let x = face - crate::sim::PRESS_WIDTH * 0.5;
        let y = crate::sim::PRESS_TOP;
        self.light([x, y, 110., 98.], HOT, 0.55);
        for i in 0..12 {
            let t = (time * 1.3 + i as f32 / 12.).fract();
            let drift = (t * 6. + i as f32 * 2.4).sin();
            let px = x - 32. * t + drift * t * 20.;
            let py = y - 6. - t * 84.;
            if i % 3 == 0 {
                let w = 8. + (t * 6.).floor() * 4.;
                self.shape([px, py, w, w * 0.75], IRON, 0.).color[3] = (170. * (1. - t)) as u8;
            } else {
                self.rect(px, py, 3., 5., if t < 0.4 { GOLD } else { HOT });
            }
        }
    }

    // Port of render.ts drawTrajectory. Use the same reload ratio as the
    // cannon ring so magazine upgrades and pile congestion shift both cues.
    fn guide(&mut self, s: &Scene, seconds: f32, fx: bool) -> Option<Landing> {
        let last = s.guide.len().checked_sub(1)?;
        if last == 0 {
            return None;
        }
        let reload = s.reload.clamp(0., 1.);
        let ramp = |k: f32| (k * reload).exp_m1() / k.exp_m1();
        let moving = fx && reload < 1.;
        let clarity = if reload >= 1. { 1. } else { ramp(1.6) };
        // expm1(.85*k) / expm1(k) = .5. The footprint has a much
        // larger lit area than a dot, so let it form later than the arc.
        let preview = if reload >= 1. { 1. } else { ramp(4.550_970_6) };
        let cue = if moving {
            // Three blinks per reload, accelerating towards lock.
            let beat = (TAU * 3. * ramp(2.5)).cos();
            clarity * (1. - 0.45 * 0.5 * (1. - beat))
        } else {
            clarity
        };
        if cue < 0.004 {
            return None;
        }

        let scatter = if moving { 26. * (1. - clarity) } else { 0. };
        let step = (seconds * 18.).floor() as u32;
        for (i, &[x, y]) in s.guide.iter().enumerate().skip(1) {
            let t = i as f32 / last as f32;
            let spread = scatter * (0.3 + 0.7 * t);
            let [x, y] = if spread > 0. {
                // The simulation already samples one dot per three frames.
                let index = i as u32 * 3;
                [
                    x + arc_jitter(index, step, 0) * spread,
                    y + arc_jitter(index, step, 1) * spread,
                ]
            } else {
                [x, y]
            };
            if i == last {
                // Pass this exact sample through the cargo draw. The ring
                // and whole piece converge together without blinking out.
                return Some(Landing {
                    point: [x, y],
                    clarity: preview,
                });
            }
            let opacity = ((0.9 * (1. - t) + 0.15) * cue).min(1.);
            let radius = 4. * (1. - t) + 2.;
            let ink = if s.ready { WHITE } else { DIM };
            if fx {
                self.light([x, y, 8. * radius, 8. * radius], ink, opacity * 0.35);
            }
            let first = self.0.len();
            self.circle(x, y, radius + 1.2, 0., NAVY);
            self.circle(x, y, radius, 0., ink);
            self.fade_from(first, opacity);
        }
        None
    }

    fn landing_preview(&mut self, s: &Scene, landing: Option<Landing>) {
        let Some(Landing {
            point: [x, y],
            clarity,
        }) = landing
        else {
            return;
        };
        let first = self.0.len();
        if s.hud.is_some()
            && s.menu.is_none()
            && !s.over
            && !s.settling
            && (!s.loaded_cells.is_empty() || s.active == 1)
        {
            self.footprint(s, [x, y]);
        }
        self.circle(x, y, 13., 3., NAVY);
        self.circle(x, y, 11., 2.5, WHITE);
        self.circle(x, y, 5., 0., NAVY);
        self.circle(x, y, 3.8, 0., if s.ready { WHITE } else { DIM });
        // Preserve the final 15% of the exponential lock animation, but
        // let the existing pile show through the entire landing indicator.
        self.fade_from(first, 0.75 * clarity);
    }
    fn fade_from(&mut self, first: usize, opacity: f32) {
        if opacity < 1. {
            for shape in &mut self.0[first..] {
                shape.color[3] = (shape.color[3] as f32 * opacity).round() as u8;
            }
        }
    }

    fn cannon(&mut self, s: &Scene) {
        let color = if s.active == 1 || (s.overloaded && !s.ready) {
            HOT
        } else if s.ready {
            COOL
        } else {
            GOLD
        };
        // The leg rests on the lower shoulder, leaving the raised feed clear.
        self.rect(141., 353., 53., 61., NAVY);
        self.rect(141., 353., 43., 61., IRON);
        self.rect(141., 353., 29., 61., RECESS);
        for y in [343., 352., 361.] {
            self.rect(141., y, 19., 4., color);
        }
        for (w, c) in [(16., NAVY), (9., IRON)] {
            self.rod([128., 317.], [87., 380.], w, c);
        }
        self.rect(125., 377., 122., 13., NAVY);
        self.rect(125., 377., 115., 8., IRON);
        for x in [79., 174.] {
            self.circle(x, 377., 3., 0., NAVY);
        }

        let at = |a: f32, r: f32| [150. + a.cos() * r, 288. + a.sin() * r];
        let dir = |r| at(s.angle, r);
        let [bx, by] = dir(68.);
        self.machine([bx, by, 96., 48.], [64, 0, 96, 48], s.angle);
        self.circle(150., 288., 55., 0., NAVY);
        self.machine([150., 288., 116., 116.], [0, 0, 64, 64], 0.);
        self.circle(150., 288., 40., 0., NAVY);
        for i in 0..36 {
            let a = -TAU * 0.25 + i as f32 * TAU / 36.;
            self.rod(
                at(a, 36.),
                at(a, 39.),
                5.,
                if (i as f32) < s.reload * 36. {
                    color
                } else {
                    STEEL
                },
            );
        }
        if s.active == 1 {
            self.bomb(150., 288.);
        } else {
            let size = if s.next == 0 {
                16.
            } else if s.next == 1 {
                24.
            } else {
                20.
            };
            if s.pieces_left != 0 || s.hud.is_none() {
                self.load(
                    s.next,
                    s.finish,
                    s.rotation,
                    &s.loaded_cells,
                    [150., 288.],
                    size,
                );
            }
        }
    }

    fn bomb(&mut self, x: f32, y: f32) {
        self.circle(x, y, 21., 0., NAVY);
        self.circle(x, y, 18., 0., HOT);
        self.circle(x, y, 14., 0., 0x733422);
        for d in [-1., 1.] {
            self.rod([x - 7., y - d * 7.], [x + 7., y + d * 7.], 4., WHITE);
        }
    }

    fn casing(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.rect(x, y, w, h, NAVY);
        self.rect(x, y, w - 6., h - 6., EDGE);
        self.rect(x, y - h * 0.5 + 5., w - 10., 4., IRON);
        self.rect(x, y + 2., w - 14., h - 16., PANEL);
        for dx in [-1., 1.] {
            for dy in [-1., 1.] {
                let (u, v) = (x + dx * (w * 0.5 - 9.), y + dy * (h * 0.5 - 9.));
                self.rect(u, v, 8., 8., NAVY);
                self.rect(u, v - 1., 4., 4., DIM);
                self.rect(u, v, 4., 2., IRON);
            }
        }
    }
    fn overlay(&mut self, s: &Scene, v: &View) {
        self.shape([640., 360., 1280., 720.], NAVY, 0.).color[3] = 190;
        let title = if v.paused && v.session.is_some() {
            "PAUSED"
        } else if s.won {
            "TARGET MET"
        } else if s.over {
            if s.seconds == 0 {
                "TIME UP"
            } else if s.funds < s.cost {
                "OUT OF FUNDS"
            } else {
                "BAY FULL"
            }
        } else {
            "PAUSED"
        };
        let accent = if s.over && !s.won { HOT } else { COOL };
        self.casing(640., 360., 620., 348.);
        self.text(640. - 20. * title.len() as f32, 218., 40., accent, title);
        let rows = if v.session.is_some() {
            [
                "MOUSE AIM        CLICK / SPACE FIRE".into(),
                "Q / E ROTATE     R RETRY BAY".into(),
                "TAB PRACTICE     ESC EXIT".into(),
                "M MUSIC          F FX".into(),
                "LEFT / RIGHT     CHOOSE OR REFIT".into(),
            ]
        } else if s.over {
            [
                format!("FUNDS   ${} / ${}", s.funds, s.target),
                format!("LINES   {}     SCRAP   {}", s.lines, s.scrap),
                format!("CHAIN   {}     FIRED   {}", s.chain, s.launches),
                format!("LOST    {}", s.lost),
                "ESC     EXIT".into(),
            ]
        } else {
            [
                "MOUSE AIM        CLICK / SPACE FIRE".into(),
                "UP/DOWN AIM      LEFT/RIGHT POWER".into(),
                "Q / E ROTATE     B BREAK    X BLAST".into(),
                "TAB BUILD        R RESET    ESC EXIT".into(),
                format!(
                    "M MUSIC {}      F FX {}",
                    if !v.beat.available {
                        "N/A"
                    } else if v.muted {
                        "OFF"
                    } else {
                        "ON "
                    },
                    if v.fx { "ON" } else { "OFF" }
                ),
            ]
        };
        for (i, row) in rows.iter().enumerate() {
            self.condensed(380., 286. + i as f32 * 31., 14., 16., WHITE, row);
        }
        self.rect(640., 452., 524., 2., STEEL);
        let action = if s.over && v.session.is_none() {
            "R RESTART"
        } else {
            "P RESUME"
        };
        self.text(640. - 11. * action.len() as f32, 477., 22., accent, action);
    }

    fn gauge(&mut self, x: f32, y: f32, n: usize, step: f32, fraction: f32, ink: u32) {
        for i in 0..n {
            let lit = (fraction * n as f32 - i as f32).clamp(0., 1.);
            let left = x + i as f32 * step;
            self.rect(left + step * 0.5, y, step - 2., 10., STEEL);
            if lit > 0. {
                let width = (step - 2.) * lit;
                self.rect(left + 1. + width * 0.5, y, width, 10., ink);
                self.rect(left + 1. + width * 0.5, y - 4., width, 2., WHITE);
            }
        }
    }

    fn plant(&mut self, s: &Scene, fx: bool, beat: Beat) {
        self.casing(301., 546., 578., 340.);
        for (side, x) in [(1., 21.), (2., 581.)] {
            self.safety_rail([x, 550., 12., 302.], side, COOL, fx, beat);
        }
        self.casing(390., 373., 394., 44.);
        self.condensed(212., 367., 12., 14., WHITE, "POWER");
        self.gauge(285., 373., 18, 12., s.power, GOLD);
        self.condensed(
            514.,
            366.,
            12.,
            16.,
            GOLD,
            &format!("{:>3}%", (s.power * 100.).round()),
        );

        if s.hud.is_some() {
            return;
        }
        self.rect(300., 447., 536., 98., NAVY);
        for (x, label) in [
            (46., "FUNDS"),
            (211., "TARGET"),
            (371., "TIME"),
            (493., "SHOTS"),
        ] {
            self.condensed(x, 410., 12., 14., LABEL, label);
        }
        let cash = if s.funds < s.cost { HOT } else { COOL };
        let time = if s.seconds <= 10 { HOT } else { WHITE };
        self.condensed(46., 433., 24., 30., cash, &format!("${}", s.funds));
        self.condensed(211., 433., 24., 30., WHITE, &format!("${}", s.target));
        self.condensed(
            371.,
            433.,
            24.,
            30.,
            time,
            &format!("{}:{:02}", s.seconds / 60, s.seconds % 60),
        );
        let shots = if s.settling {
            0
        } else if s.cost == 0 {
            -1
        } else {
            s.funds.max(0) / s.cost.max(1)
        };
        self.fit(
            493.,
            433.,
            65.,
            30.,
            cash,
            &if shots < 0 {
                "--".to_owned()
            } else {
                shots.to_string()
            },
        );
        self.gauge(
            46.,
            479.,
            25,
            12.,
            s.funds as f32 / s.target.max(1) as f32,
            cash,
        );
        if s.settling {
            self.condensed(371., 472., 14., 16., GOLD, "SETTLING");
        } else {
            self.condensed(371., 472., 12., 14., LABEL, "COST");
            self.condensed(493., 472., 14., 16., GOLD, &format!("${}", s.cost));
        }

        let payout = s.row_pay;
        self.condensed(46., 513., 12., 14., LABEL, "BASE");
        self.condensed(102., 511., 14., 18., GOLD, &format!("${payout}"));
        self.condensed(180., 513., 12., 14., LABEL, "CHAIN");
        self.condensed(250., 511., 14., 18., GOLD, &s.chain.to_string());
        let load = s.blocks.len();
        let limit = s
            .hud
            .as_ref()
            .map_or_else(|| crate::sim::load_limit(s.mods[0]), |h| h.limit);
        let ink = if s.overloaded {
            HOT
        } else if load >= limit.saturating_sub(8) {
            GOLD
        } else {
            COOL
        };
        self.condensed(
            308.,
            513.,
            12.,
            14.,
            ink,
            if s.severe {
                "JAM 2X"
            } else if s.overloaded {
                "JAM 1.5X"
            } else {
                "BAY LOAD"
            },
        );
        self.gauge(415., 520., 8, 11., load as f32 / limit as f32, ink);
        self.condensed(513., 513., 12., 14., ink, &format!("{load:02}"));
    }

    // The status belongs to the cell, even when a single sprite spans the
    // shipment. Stamp it upright after previews and effects, also with FX off.
    fn thaw_marks(&mut self, blocks: &[Block]) {
        for b in blocks {
            if b.struck
                && matches!(
                    b.item,
                    Item::Cargo { finish: CRYO, .. } | Item::Special { finish: CRYO, .. }
                )
            {
                self.glyph(
                    [b.x, b.y, 20., 20.],
                    NAVY,
                    [60, 126, 255, 255, 255, 255, 126, 60],
                );
                self.glyph(
                    [b.x, b.y, 16., 16.],
                    0x90ffcc,
                    [0, 64, 96, 51, 30, 12, 0, 0],
                );
            }
        }
    }

    fn thaw_burst(&mut self, x: f32, y: f32, age: f32) {
        let first = self.0.len();
        self.light([x, y, 76., 76.], 0x90ffec, (1. - age / 0.25) * 0.72);
        // Chips peel away from the ice and tumble back down.
        for i in 0..8 {
            let a = i as f32 * TAU / 8. + 0.32 + 0.22 * arc_jitter(i, 0, 1);
            let (dy, dx) = a.sin_cos();
            let r = 13. + age * (58. + 14. * (i % 3) as f32);
            let px = x + dx * r;
            let py = y + dy * r - age * (90. - age * 195.);
            let (u, v) = (a + age * 11.).sin_cos();
            self.rod(
                [px - 3. * u, py - 3. * v],
                [px + 3. * u, py + 3. * v],
                3.,
                0x63dafa,
            );
            self.rect(px + 2. * u, py + 2. * v, 2., 2., 0xeeffff);
        }
        self.fade_from(first, ((0.6 - age) / 0.4).clamp(0., 1.));
    }

    fn burst(&mut self, event: Event, age: f32, angle: f32) {
        let (x, y, color, n) = match event {
            Event::Shot => (
                150. + angle.cos() * 115.,
                288. + angle.sin() * 115.,
                HOT,
                10,
            ),
            Event::Thaw(x, y) => return self.thaw_burst(x, y, age),
            Event::Impact(x, y) => (x, y, DIM, 4),
            Event::Overload(face) => (face, crate::sim::PRESS_TOP, HOT, 20),
            Event::Snap(x, y) | Event::BondBreak(x, y) => {
                // Keep the flash on the joint, even when other corners stay linked.
                let fade = (1. - age / 0.24).max(0.);
                if fade > 0. {
                    self.light([x, y, 104., 104.], GOLD, fade * 0.6);
                    self.circle(x, y, 8. + (1. - fade) * 24., 3. * fade, WHITE);
                }
                // Individual seams shed fewer fragments than a whole pile.
                let count = if matches!(event, Event::Snap(..)) {
                    3
                } else {
                    7
                };
                for i in 0..count {
                    let a = i as f32 * 2.4;
                    let px = x + a.cos() * age * 152.;
                    let py = y - (200. + a.sin() * 130.) * age + 470. * age * age;
                    let r = a + age * 17.;
                    let span = (1. - age / 0.6) * 7.;
                    let u = [px - r.cos() * span, py - r.sin() * span];
                    let v = [px + r.cos() * span, py + r.sin() * span];
                    self.rod(u, v, 4., NAVY);
                    self.rod(u, v, 2., if i % 2 == 0 { GOLD } else { DIM });
                }
                return;
            }
            Event::Sound(_) => return,
            Event::Volatile(x, y) => {
                let color = 0xd4ff3a;
                let fade = (1. - age / 0.6).max(0.);
                self.circle(x, y, 12. + 78. * (1. - fade), 5. * fade, color);
                self.light([x, y, 192., 192.], color, fade * 0.5);
                (x, y, color, 16)
            }
            Event::Blast(x, y) => {
                self.circle(x, y, 24. + 170. * age, 6. * (1. - age / 0.6), HOT);
                self.light([x, y, 310., 310.], HOT, (1. - age / 0.6) * 0.44);
                (x, y, HOT, 24)
            }
            Event::Clear {
                y,
                slots,
                pay,
                grade,
            } => {
                self.row_clear(y, slots, pay, grade, age);
                return;
            }
        };
        let duration = if n > 10 { 0.6 } else { 0.28 };
        let t = age / duration;
        if t >= 1. {
            return;
        }
        self.circle(x, y, 17. + t * 57., 4. * (1. - t), color);
        self.light([x, y, 150., 150.], color, (1. - t) * 0.44);
        for i in 0..n {
            let a = i as f32 * TAU * 0.382;
            let px = x + age * a.cos() * 130.;
            let py = y + age * a.sin() * 190. + age * age * 300.;
            let size = 2. * (3. * (1. - t)).ceil();
            let ink = if i % 3 == 0 { WHITE } else { color };
            self.rect(px, py, size, size, ink);
            if i % 4 == 0 {
                self.rect(px, py, size * 2., 2., ink);
                self.rect(px, py, 2., size * 2., ink);
            }
        }
    }
}

#[test]
fn pile_shade_covers_the_frame_and_keeps_the_fade_aligned() {
    for (surface, content, rail, left) in [
        ([2376, 1080], [120, 0, 2256, 1032], true, false),
        ([2376, 1080], [0, 0, 2256, 1032], true, true),
        ([3840, 2160], [0, 0, 3840, 2160], false, false),
        ([1024, 768], [0, 15, 1024, 732], true, false),
    ] {
        let field = crate::play_field(content, surface[1], rail, left);
        let [x, y, w, h] = field;
        let mut batch = Batch::default();
        batch.pile_shade(field, surface);
        let shade = &batch.0[0];
        let [cx, cy, a, b] = shade.rect;
        let [dx, dy] = shade.glyph.map(f32::from_bits);
        let [sw, sh] = surface.map(|n| n as f32);
        assert!((cx + a * 0.5 - 1280.).abs() < 0.001 && (cy + b * 0.5 - 720.).abs() < 0.001);
        for t in [0., 0.5, 1.] {
            let u = (cx - a * 0.5 + dx * t) * sw / 1280.;
            let v = (cy - b * 0.5 + dy * t) * sh / 720.;
            assert!((u - x - (600. + 272. * t) * w / 1280.).abs() < 0.01);
            assert!((v - y - (120. + 270. * t) * h / 720.).abs() < 0.01);
        }
    }
}

#[test]
fn sweep_and_results_hold_the_last_backdrop_until_a_new_run() {
    let beat = Beat {
        position: 237.,
        phase: 2.,
        energy: 0.8,
        weights: [0., 0., 1.],
        available: true,
        ..Default::default()
    };
    let mut backdrop = Backdrop::default();
    backdrop.update(&Scene::default(), beat, 153.);
    for mut ending in [
        Scene {
            finish_age: Some(0.),
            ..Default::default()
        },
        Scene {
            overtime: true,
            ..Default::default()
        },
        Scene {
            over: true,
            ..Default::default()
        },
    ] {
        // The bed can briefly fade before the mixer clears its timestamp.
        backdrop.update(
            &ending,
            Beat {
                position: 0.,
                ..beat
            },
            153.1,
        );
        backdrop.update(&ending, Beat::default(), 155.);
        assert_eq!(backdrop.time, 153.);
        assert!(backdrop.beat.available);
        assert_eq!(backdrop.beat.position, beat.position);
        assert_eq!(backdrop.beat.weights, beat.weights);
        ending.over = true;
        ending.won = true;
        backdrop.update(&ending, Beat::default(), 160.);
        assert_eq!(backdrop.beat.position, beat.position);
    }
    backdrop.update(
        &Scene::default(),
        Beat {
            position: 0.,
            ..beat
        },
        165.,
    );
    assert_eq!(backdrop.beat.position, 0.);
    assert_eq!(backdrop.time, 165.);
}

#[test]
fn sky_eases_across_phase_wrap_and_stops_on_pause() {
    let prev = Beat {
        position: 47.96,
        bar: 0.95,
        phase: TAU - 0.1,
        energy: 0.,
        weights: [0.; 3],
        available: true,
        ..Default::default()
    };
    let next = Beat {
        position: 48.04,
        bar: 0.05,
        phase: 0.1,
        energy: 1.,
        weights: [1., 0., 0.],
        available: true,
        ..Default::default()
    };
    let sky = follow_music(prev, next, 1. / 144.);
    assert!(sky.phase > prev.phase && sky.phase < TAU);
    assert!(sky.energy > 0. && sky.energy < 0.1);
    assert_eq!(sky.weights[0], sky.energy);
    assert!((prev.position..next.position).contains(&sky.position));
    assert_eq!(follow_music(sky, next, 0.).position, sky.position);
    let restart = Beat {
        position: -0.2,
        ..next
    };
    assert_eq!(follow_music(sky, restart, 0.01).position, restart.position);
    assert_eq!(follow_music(sky, next, 0.).weights, sky.weights);
    assert_eq!(follow_music(sky, next, 0.).phase, sky.phase);
    assert!(!follow_music(sky, Beat::default(), 0.1).available);
}

#[test]
fn hydraulic_joints_stay_seated_through_the_entire_stroke() {
    // Bay Extension has the least clearance. Include a subpixel position
    // between ticks, where an independently rounded end cap would drift.
    for press_x in [720., 800., 891.25, 960.] {
        let mut batch = Batch::default();
        batch.compactor(
            &Scene {
                press_x,
                ..Scene::default()
            },
            false,
            Beat::default(),
        );
        for axis in [454., 626.] {
            let mut parts: Vec<_> = batch
                .0
                .iter()
                .filter(|s| s.style[0] == 5. && (s.rect[1] - axis).abs() < 10.)
                .map(|s| s.rect)
                .collect();
            parts.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let [barrel, rod, cap] = parts[..] else {
                panic!("expected three piston sections")
            };
            // The barrel's socket sits three source pixels below its centre.
            assert_eq!(barrel[1] + barrel[3] * 3. / 48., axis);
            assert_eq!((rod[1], cap[1]), (axis, axis));
            let socket = barrel[0] + barrel[2] / 2.;
            let joint = cap[0] - cap[2] / 2.;
            assert_eq!(socket, 664.);
            assert_eq!(joint, press_x - crate::sim::PRESS_WIDTH - 24.);
            assert!(socket < joint);
            assert!(rod[0] - rod[2] / 2. < socket);
            assert!(rod[0] + rod[2] / 2. > joint);
        }
    }
}

#[test]
fn lamp_tracks_the_beat_without_hiding_the_stroke_warning() {
    let lights = |phase, fx, available, warning| {
        let mut batch = Batch::default();
        batch.compactor(
            &Scene {
                press_x: 800.,
                warning,
                ..Scene::default()
            },
            fx,
            Beat {
                phase,
                available,
                ..Beat::default()
            },
        );
        [607., 623., 639.].map(|x| {
            let s = batch
                .0
                .iter()
                .find(|s| s.rect == [x, 412., 12., 6.])
                .unwrap();
            u32::from_be_bytes([0, s.color[0], s.color[1], s.color[2]])
        })
    };
    for beat in 0..16 {
        let phase = beat as f32 * TAU / 16.;
        assert_eq!(lights(phase, true, true, false), [GOLD; 3]);
        assert_eq!(lights(phase + TAU / 32., true, true, false), [EDGE; 3]);
    }
    assert_eq!(lights(0., true, true, true), [WHITE, GOLD, WHITE]);
    assert_eq!(lights(0., false, true, true), [WHITE, EDGE, WHITE]);
    assert_eq!(lights(0., true, false, false), [EDGE; 3]);
}

#[test]
fn manual_aim_draws_a_rotated_ghost_without_a_pointer() {
    let mut sim = crate::sim::Sim::for_bay(&crate::campaign::Bay::default());
    sim.trim(-0.28, 0.9);
    for _ in 0..4 {
        let mut scene = sim.scene();
        scene.hud = Some(Default::default());
        let &[x, y] = scene.guide.last().unwrap();
        let mut batch = Batch::default();
        let landing = batch.guide(&scene, 0., true);
        batch.landing_preview(&scene, landing);
        let ghost = batch
            .0
            .iter()
            .find(|s| s.style[0] == 11.)
            .expect("controller silhouette");
        assert_eq!(ghost.color[3], 84);
        assert!((ghost.rect[0] - x).hypot(ghost.rect[1] - y) < 0.01);
        sim.rotate();
    }
}

#[test]
fn landing_uses_only_the_live_cutout_and_reticle() {
    let mut s = crate::sim::Sim::for_bay(&crate::campaign::Bay::default()).scene();
    s.hud = Some(Default::default());
    let point = [940., 450.];
    for shape in 0..7 {
        for turn in 0..4 {
            s.next = shape;
            s.rotation = turn;
            s.loaded_cells = crate::sim::offsets(shape, turn)
                .map(|[x, y]| [x / crate::sim::CELL, y / crate::sim::CELL])
                .to_vec();
            let mut live = Batch::default();
            live.preview(shape, s.finish, turn, point, crate::sim::CELL);
            let mut b = Batch::default();
            b.landing_preview(&s, Some(Landing { point, clarity: 1. }));
            let ghost = b.0[0];
            assert_eq!(ghost.glyph, live.0[0].glyph);
            assert_eq!(ghost.style[1..], live.0[0].style[1..]);
            assert_eq!(ghost.style[0], 11.);
            assert_eq!(ghost.color[3], 84);
            assert!((ghost.rect[0] - point[0]).hypot(ghost.rect[1] - point[1]) < 0.01);
            assert_eq!(b.0.len(), 5);
            assert!(b.0[1..].iter().all(|s| s.style[0] == 2.));
        }
    }
}

#[test]
fn launch_hides_the_arc_and_next_target_together() {
    let mut sim = crate::sim::Sim::for_bay(&crate::campaign::Bay::default());
    sim.fire().unwrap();
    let mut scene = sim.scene();
    scene.hud = Some(Default::default());
    assert_eq!(scene.reload, 0.);
    assert!(!scene.guide.is_empty());
    let mut batch = Batch::default();
    let landing = batch.guide(&scene, 0., true);
    batch.landing_preview(&scene, landing);
    assert!(batch.0.is_empty(), "old aim still visible on launch");
}

#[test]
fn reload_scatter_matches_the_original_and_moves_the_entire_landing_preview() {
    let sim = crate::sim::Sim::for_bay(&crate::campaign::Bay::default());
    let mut s = sim.scene();
    s.hud = Some(Default::default());
    s.guide = vec![[220., 180.], [510., 80.], [810., 160.], [1090., 600.]];
    s.reload = 0.5;
    s.ready = false;
    let mut b = Batch::default();
    let landing = b.guide(&s, 1., true).unwrap();
    // render.ts arcJitter(9, 18, axis), scaled by the half-reload spread.
    let [x, y] = landing.point;
    assert!((x - 1079.0985).hypot(y - 603.7753) < 0.001);
    assert!((landing.clarity - 0.09317372).abs() < 1e-6);
    // First dot at 1/3 of the arc, including the original blink envelope.
    assert_eq!(b.0.iter().find(|s| s.style[0] == 2.).unwrap().color[3], 39);
    let first = b.0.len();
    b.landing_preview(&s, Some(landing));
    let ghost = &b.0[first];
    let reticle = b.0.last().unwrap();
    assert_eq!(ghost.color[3], 8);
    assert_eq!(reticle.color[3], 18);
    for shape in [ghost, reticle] {
        assert!((shape.rect[0] - x).hypot(shape.rect[1] - y) < 0.001);
    }
    assert_eq!(b.guide(&s, 1.04, true).unwrap().point, [x, y]);
    assert_ne!(b.guide(&s, 1.06, true).unwrap().point, [x, y]);
    assert_eq!(s.guide.last(), Some(&[1090., 600.]));
}

#[test]
fn landing_opacity_rises_until_lock_and_motion_is_optional() {
    let mut s = crate::sim::Sim::for_bay(&crate::campaign::Bay::default()).scene();
    s.hud = Some(Default::default());
    let target = *s.guide.last().unwrap();
    for fx in [true, false] {
        s.reload = 0.85;
        s.ready = false;
        let halfway = Batch::default().guide(&s, 0., fx).unwrap();
        assert!((halfway.clarity - 0.5).abs() < 1e-6);
        let mut prior = 0;
        let mut previous = 0.;
        for i in 1..=10 {
            s.reload = i as f32 / 10.;
            s.ready = i == 10;
            let mut b = Batch::default();
            let landing = b.guide(&s, i as f32 * 0.17, fx).unwrap();
            if !fx || s.ready {
                assert_eq!(landing.point, target);
            }
            let first = b.0.len();
            assert!(landing.clarity > previous);
            previous = landing.clarity;
            b.landing_preview(&s, Some(landing));
            let opacity = b.0[first].color[3];
            if s.ready {
                assert_eq!(b.0.last().unwrap().color[3], 191);
                assert!(b.0[first..].iter().all(|shape| shape.color[3] <= 191));
            }
            // The first few samples can round to the same 8-bit texture alpha.
            assert!(opacity >= prior);
            prior = opacity;
        }
        assert_eq!(prior, 84);
    }
}

#[test]
fn safety_rails_share_the_song_but_keep_their_paint_and_warning_still() {
    let render = |fx, available, warning, bar: f32| {
        let mut b = Batch::default();
        let s = Scene {
            press_x: 900.,
            warning,
            ..Default::default()
        };
        let beat = Beat {
            bar,
            phase: bar * TAU / 4.,
            energy: 0.6,
            available,
            ..Default::default()
        };
        b.compactor(&s, fx, beat);
        b.plant(&s, fx, beat);
        b.0.into_iter()
            .filter(|s| s.style[0] == 12.)
            .collect::<Vec<_>>()
    };
    let rails = render(true, true, false, 0.1);
    let shifted = render(true, true, false, 0.6);
    assert_eq!(rails.len(), 3);
    for (i, (a, b)) in rails.iter().zip(shifted).enumerate() {
        assert_eq!(a.style[3], i as f32);
        assert_eq!((a.rect, a.color, a.style), (b.rect, b.color, b.style));
        assert_ne!(a.glyph, b.glyph);
    }
    for (fx, available) in [(false, true), (true, false)] {
        assert!(render(fx, available, false, 0.3)
            .iter()
            .all(|s| s.glyph == [0; 2]));
    }
    let warning = render(true, true, true, 0.3);
    assert_eq!(warning[0].glyph, [0; 2]);
    assert_eq!(warning[0].color[0], 255);
}

#[test]
fn fast_music_accents_recolor_scenery_without_resizing_it() {
    for bay in 2..=10 {
        let mut responds = false;
        for position in [3.25, 66.75, 114.15, 152., 168.5, 202.25, 304.5, 328.] {
            let draw = |level| {
                let mut batch = Batch::default();
                let mut b = Beat {
                    available: true,
                    position,
                    ..Beat::default()
                };
                b.dynamics.bass = level;
                b.dynamics.mid = level;
                b.dynamics.treble = level;
                b.dynamics.hit = level;
                batch.background_actors(bay, b);
                batch
            };
            let quiet = draw(0.);
            let loud = draw(1.);
            // Faint glow quads are culled when fully dimmed.
            let geometry = |batch: &Batch| {
                batch
                    .0
                    .iter()
                    .filter(|q| q.style[0] != 3.)
                    .map(|q| (q.rect, q.style))
                    .collect::<Vec<_>>()
            };
            assert!(
                geometry(&quiet) == geometry(&loud),
                "bay {bay}, beat {position}"
            );
            responds |= quiet
                .0
                .iter()
                .map(|q| q.color)
                .ne(loud.0.iter().map(|q| q.color));
        }
        assert!(responds, "bay {bay} lost its musical accents");
    }
}

#[test]
fn gusts_follow_effective_wind_and_leave_calm_skies_clear() {
    let draw = |wind, time| {
        let scene = Scene {
            wind,
            hud: Some(crate::campaign::Hud {
                wind_max: 0.08,
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut b = Batch::default();
        b.crosswind(&scene, time);
        b.0
    };
    assert!(draw(0., 0.).is_empty());
    assert!(draw(-0.05, 1.).is_empty());
    let left = draw(-0.08, 1.);
    let right = draw(0.08, 1.);
    let later = draw(0.08, 1.01);
    assert_eq!(right.len(), 20);
    assert!(right[0].rect[0] < later[0].rect[0]);
    assert!(right[0].color[3] > draw(0.06, 1.)[0].color[3]);
    for (l, r) in left.iter().zip(&right) {
        assert!((l.rect[0] + r.rect[0] - 1280.).abs() < 0.001);
        assert_eq!(l.rect[1], r.rect[1]);
        assert_eq!(l.style[3], -r.style[3]);
    }
}

#[test]
fn thaw_mark_survives_without_particles_on_whole_and_broken_ice() {
    let tile = |item, struck| Block {
        item,
        struck,
        slow: true,
        x: 912.,
        y: 604.,
        color: 1,
        angle: 1.,
    };
    let ice = |intact| Item::Cargo {
        cell: 3,
        turn: 2,
        linked: 0,
        finish: CRYO,
        intact,
    };
    for item in [
        ice(true),
        ice(false),
        Item::Special {
            finish: CRYO,
            cuts: 6,
        },
    ] {
        let mut b = Batch::default();
        b.thaw_marks(&[
            tile(item, false),
            tile(Item::Special { finish: 0, cuts: 0 }, true),
        ]);
        assert!(b.0.is_empty());
        b.thaw_marks(&[tile(item, true)]);
        assert_eq!(b.0.len(), 2);
        for stamp in b.0 {
            assert_eq!(&stamp.rect[..2], &[912., 604.]);
            assert_eq!(stamp.color[3], 255);
        }
    }
    let mut b = Batch::default();
    b.burst(Event::Thaw(912., 604.), 0.12, 0.);
    assert!(b.0.iter().any(|q| q.color[3] > 0));
    b.0.clear();
    b.burst(Event::Thaw(912., 604.), 0.6, 0.);
    assert!(b.0.iter().all(|q| q.color[3] == 0));
}
