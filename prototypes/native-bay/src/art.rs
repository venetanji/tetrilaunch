#[path = "belt.rs"]
mod belt;

use crate::{
    model::{Beat, Event, Scene, View},
    GpuFrame,
};
use bytemuck::{Pod, Zeroable};
use font8x8::{UnicodeFonts, BASIC_FONTS};
use std::f32::consts::TAU;

const NAVY: u32 = 0x080d20;
const STEEL: u32 = 0x273452;
const COOL: u32 = 0x4af5ee;
const GOLD: u32 = 0xffe000;
const CYAN: u32 = 0x00f5ff;
const LABEL: u32 = 0x8e8db7;
const PANEL: u32 = 0x101020;
const RECESS: u32 = 0x232339;
const EDGE: u32 = 0x403f60;
const IRON: u32 = 0x526387;
const HOT: u32 = 0xff8054;
const WHITE: u32 = 0xeaf9ff;
const DIM: u32 = 0x9caecc;
const COLORS: [u32; 7] = [
    0x25dffd, 0xffd552, 0xbc8aff, 0x4eedad, 0xff5078, 0x668dff, HOT,
];

// Compact versions of drawPattern in app/src/game/render.ts, ordered like
// sim::offsets. A tile shares its two glyph words with the bitmap text path.
const PATTERNS: [[u8; 8]; 7] = [
    [0, 255, 0, 0, 255, 0, 0, 255],           // I, stripes
    [255, 129, 129, 153, 153, 129, 129, 255], // O, nested squares
    [17, 34, 68, 136, 17, 34, 68, 136],       // T, diagonal
    [0, 102, 102, 0, 0, 102, 102, 0],         // S, studs
    [36, 36, 255, 36, 36, 255, 36, 36],       // Z, grille
    [136, 68, 34, 17, 136, 68, 34, 17],       // J, reverse diagonal
    [73; 8],                                  // L, ribs
];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Shape {
    rect: [f32; 4],
    color: [u8; 4],
    style: [f32; 4],
    glyph: [u32; 2],
}

#[derive(Default)]
struct Batch(Vec<Shape>);

impl Batch {
    fn shape(&mut self, rect: [f32; 4], hex: u32, kind: f32) -> &mut Shape {
        let [_, r, g, b] = hex.to_be_bytes();
        self.0.push(Shape {
            rect,
            color: [r, g, b, 255],
            style: [kind, 1., 0., 0.],
            glyph: [0, 0],
        });
        self.0.last_mut().unwrap()
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.shape([x, y, w, h], c, 0.);
    }
    fn rod(&mut self, start: [f32; 2], end: [f32; 2], width: f32, c: u32) {
        let ([x, y], [u, v]) = (start, end);
        let len = (u - x).hypot(v - y).max(0.01);
        // Pad machinery by one texel for the stair steps at a rotated edge.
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
    fn text(&mut self, x: f32, y: f32, size: f32, c: u32, s: &str) {
        self.condensed(x, y, size, size, c, s);
    }
    fn condensed(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32, s: &str) {
        for (i, ch) in s.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            if let Some(bits) = BASIC_FONTS.get(ch) {
                self.shape([x + w * (i as f32 + 0.5), y + h / 2., w, h], c, 4.)
                    .glyph = [
                    u32::from_le_bytes(bits[..4].try_into().unwrap()),
                    u32::from_le_bytes(bits[4..].try_into().unwrap()),
                ];
            }
        }
    }
    fn tile(&mut self, x: f32, y: f32, size: f32, id: u8, angle: f32) {
        let (s, k) = angle.sin_cos();
        let stamp = PATTERNS[id as usize];
        let tile = self.shape([x, y, size, size], COLORS[id as usize], 5.);
        tile.style = [5., k, s, 0.];
        tile.glyph = [
            u32::from_le_bytes(stamp[..4].try_into().unwrap()),
            u32::from_le_bytes(stamp[4..].try_into().unwrap()),
        ];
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
    Beat {
        phase: (previous.phase + arc * blend).rem_euclid(TAU),
        energy: previous.energy + (target.energy - previous.energy) * blend,
        weights: std::array::from_fn(|i| {
            previous.weights[i] + (target.weights[i] - previous.weights[i]) * blend
        }),
        available: true,
    }
}

pub struct Art {
    sky: Beat,
    pipeline: wgpu::RenderPipeline,
    buffer: wgpu::Buffer,
    batch: Batch,
    skyline_len: usize,
    uploaded: bool,
    bursts: Vec<(f32, Event, f32)>,
    last_time: f32,
}

impl Art {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("art.wgsl"));
        let attrs = wgpu::vertex_attr_array![
            0 => Float32x4,
            1 => Unorm8x4,
            2 => Float32x4,
            3 => Uint32x2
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
        // The skyline is in world coordinates, so a resize only changes the
        // viewport. Keep its instances resident at the front of both buffers.
        let mut batch = Batch::default();
        batch.skyline();
        let skyline_len = batch.0.len();
        Self {
            sky: Beat::default(),
            pipeline,
            buffer: Self::buffer(device, 2048),
            batch,
            skyline_len,
            uploaded: false,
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
        self.last_time = 0.;
        self.bursts.clear();
    }

    pub fn draw(&mut self, gpu: GpuFrame<'_>, scene: &Scene, view: &View, events: &[Event]) {
        if !view.fx || view.time < self.last_time {
            self.bursts.clear();
        }
        self.sky = follow_music(self.sky, view.beat, view.time - self.last_time);
        self.last_time = view.time;
        self.bursts.retain(|(start, _, _)| view.time - *start < 0.6);
        if view.fx {
            self.bursts.extend(
                events
                    .iter()
                    .filter(|e| !matches!(e, Event::Sound(_)))
                    .take(12)
                    .map(|&e| (view.time, e, scene.angle)),
            );
            self.bursts.drain(..self.bursts.len().saturating_sub(32));
        }
        let b = &mut self.batch;
        b.0.truncate(self.skyline_len);
        let sky = &mut b.0[0];
        sky.style[3] = self.sky.phase;
        // The fullscreen quad does not rotate. Its two rotation channels
        // and spare glyph word carry full-precision moon, eclipse, twin weights.
        let [moon, eclipse, twins] = if view.fx { self.sky.weights } else { [0.; 3] };
        sky.style[1] = moon;
        sky.style[2] = eclipse;
        sky.glyph[1] = twins.to_bits();
        sky.glyph[0] = if view.fx && self.sky.available {
            self.sky.energy
        } else {
            -1.0
        }
        .to_bits();
        b.rails();
        b.compactor(scene, view.fx);
        b.guide(scene);
        b.belt(scene);
        b.cannon(scene);
        b.banner();
        for block in &scene.blocks {
            b.tile(block.x, block.y, 40., block.color, block.angle);
        }
        if let Some([x, y]) = scene.bomb {
            b.bomb(x, y);
        }
        for &(start, event, angle) in &self.bursts {
            b.burst(event, view.time - start, angle);
        }
        b.plant(scene);
        b.rack(scene);
        if let Some(draft) = view.draft {
            b.setup(draft);
        } else if view.paused || scene.over {
            b.overlay(scene, view);
        }
        let bytes = bytemuck::cast_slice(&b.0);
        if bytes.len() as u64 > self.buffer.size() {
            self.buffer = Self::buffer(gpu.device, b.0.len().next_power_of_two());
            self.uploaded = false;
        }
        if self.uploaded {
            // Only the sky's beat value and the dynamic suffix can change.
            let offset = self.skyline_len * size_of::<Shape>();
            gpu.queue
                .write_buffer(&self.buffer, 0, &bytes[..size_of::<Shape>()]);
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
        let [x, y, w, h] = crate::viewport(gpu.width, gpu.height);
        pass.set_viewport(x, y, w, h, 0., 1.);
        pass.set_pipeline(&self.pipeline);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, 0..b.0.len() as u32);
    }
}

impl Batch {
    fn skyline(&mut self) {
        self.shape([640., 360., 1280., 720.], 0, 1.);
        // Three silhouettes recede into the haze. Keep the highest structures at the edges.
        for (layer, shade) in [0x392952, 0x201c39, 0x0e1329].into_iter().enumerate() {
            let width = 24. + layer as f32 * 20.;
            for i in 0..=(1280. / width) as usize + 1 {
                let x = i as f32 * width;
                let y = 451. + layer as f32 * 62.
                    - ((i * 73 + layer * 11) % 83) as f32
                    - (x - 688.).abs() * 0.13;
                let y = (y / 2.).round() * 2.;
                self.rect(x, y + 200., width, 400., shade);
                let edge = x - width * 0.5;
                self.rect(
                    edge + 3.,
                    y + 40.,
                    6.,
                    80.,
                    [0x49305f, 0x30244d, 0x1c2144][layer],
                );
                if i % 4 == 1 {
                    self.rect(x, y - 3., width - 8., 6., shade);
                    self.rect(x, y - 9., width - 16., 6., shade);
                }
                if i % 3 == 0 {
                    self.rect(x, y - 7., width * 0.52, 16., shade);
                    self.rect(x, y - 21., 2., 32., shade);
                    self.rect(x, y - 37., 3., 2., 0xbd5972);
                }
                // Stagger warm and cool window banks across the three rows
                // of factories. All of these sprites live in the cached batch.
                for j in 0..5 {
                    let code = i * 43 + j * 23 + layer * 7;
                    if code % 5 < 2 {
                        continue;
                    }
                    let wx = edge + 11. + (code % (layer + 1)) as f32 * 12.;
                    let wy = y + 9. + j as f32 * 8.;
                    let lit =
                        [0x925378, 0x496497, 0xdea076, 0x593760, 0x6c4870][(i + j * 2 + layer) % 5];
                    self.rect(wx, wy, 6., 2., lit);
                    if layer > 0 {
                        self.rect(wx + 8., wy, 4., 2., lit);
                    }
                }
            }
        }
        self.rect(640., 640., 1280., 160., NAVY);
        for i in 0..19 {
            let x = i as f32 * 80. - 80.;
            self.rod([640. + (x - 640.) * 0.38, 560.], [x, 720.], 1., 0x192039);
        }
        for y in [560., 573., 596., 635., 700.] {
            self.rect(640., y, 1280., 1., 0x202542);
        }
    }

    fn rails(&mut self) {
        self.shape([1120., 536., 320., 368.], NAVY, 0.).color[3] = 177;
        for i in 0..9 {
            self.rect(960. + 40. * i as f32, 540., 1., 360., 0x243450);
            self.rect(1120., 360. + 40. * i as f32, 320., 1., 0x243450);
        }
        for i in 0..8 {
            let x = 980. + 40. * i as f32;
            self.rect(x, 717., 34., 5., COOL);
            for dir in [-1., 1.] {
                self.rod([x + dir * 6., 687.], [x, 693.], 2., 0x377588);
            }
        }
        for i in 0..18 {
            self.rect(959., 370. + i as f32 * 20., 2., 10., 0x5ca7b4);
        }
        // Keep the frame still. Motion belongs behind the aiming guide.
        for i in 0..32 {
            self.rect(
                i as f32 * 40. + 20.,
                5.,
                34.,
                2.,
                if i < 16 { 0x28566b } else { 0x703948 },
            );
        }
        for (x, color) in [(4., 0x28566b), (1276., 0x703948)] {
            for i in 0..15 {
                let y = i as f32 * 40. + 36.;
                self.rect(x, y, 2., 28., if i % 4 == 0 { color } else { STEEL });
            }
        }
    }
    fn compactor(&mut self, scene: &Scene, fx: bool) {
        use crate::sim::{PRESS_TOP, PRESS_WIDTH};
        let x = scene.press_x;
        let left = x - PRESS_WIDTH;
        let mid = (x + left) * 0.5;
        let height = 720. - PRESS_TOP;
        let y = PRESS_TOP + height * 0.5;
        let amber = 0xffc257;
        let signal = if scene.warning {
            WHITE
        } else if scene.pressing {
            amber
        } else {
            COOL
        };
        // Telescoping hydraulic rods behind the face. Keep its leading edge
        // exactly coincident with the moving Rapier collider.
        for dy in [-86., 86.] {
            let py = y + dy;
            let housing = 655.;
            for (thickness, color) in [(23., NAVY), (13., 0x596887), (4., DIM)] {
                self.rod([housing, py], [left, py], thickness, color);
            }
            self.rect(624., py, 104., 38., NAVY);
            self.rect(625., py, 102., 26., IRON);
            self.rect(625., py - 7., 102., 5., DIM);
            for x in [593., 608., 623., 638., 653.] {
                self.rect(x, py, 5., 34., STEEL);
            }
            self.rect(housing, py + 10., 44., 4., 0x293259);
            self.rect(674., py, 38., 42., NAVY);
            self.rect(674., py, 33., 33., STEEL);
            self.rect(674., py - 11., 33., 3., 0x56628b);
            self.rect(686., py, 6., 32., signal);
            for i in 0..4 {
                self.rect(678. + 10. * i as f32, py, 5., 18., NAVY);
            }
            self.rect(left - 4., py, 10., 32., STEEL);
        }
        self.rect(mid, y, PRESS_WIDTH, height, NAVY);
        self.rect(mid, y, PRESS_WIDTH - 6., height - 8., STEEL);
        self.rect(left + 4., y, 4., height - 12., IRON);
        for i in 0..14 {
            let py = PRESS_TOP + 20. + i as f32 * 24.;
            self.rod([left + 5., py + 5.], [x - 6., py - 5.], 8., amber);
        }
        self.rect(x - 2., y, 4., height, signal);
        self.rect(mid, PRESS_TOP + 3., PRESS_WIDTH, 6., signal);
        if fx {
            self.light(
                [x, PRESS_TOP, 76., 55.],
                signal,
                if scene.warning { 0.7 } else { 0.23 },
            );
        }
        // A hydraulic warning lamp remains a gameplay cue even with FX disabled.
        for i in 0..3 {
            let px = 607. + i as f32 * 16.;
            self.rect(
                px,
                y - 86.,
                12.,
                6.,
                if scene.warning { signal } else { EDGE },
            );
        }
    }

    fn guide(&mut self, s: &Scene) {
        for &[x, y] in s.guide.iter().skip(1) {
            self.circle(x, y, 5., 0., NAVY);
            self.circle(x, y, 3.8, 0., if s.ready { WHITE } else { DIM });
        }
        if let Some(&[x, y]) = s.guide.last() {
            self.circle(x, y, 13., 3., NAVY);
            self.circle(x, y, 11., 2.5, WHITE);
        }
    }

    fn cannon(&mut self, s: &Scene) {
        let color = if s.active == 1 {
            0xff2454
        } else {
            COLORS[s.next as usize]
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
        self.light([150., 288., 184., 184.], color, 0.12);
        for (width, paint) in [(34., NAVY), (28., IRON), (20., RECESS)] {
            self.rod(dir(0.), dir(88.), width, paint);
        }
        let side = |r: f32, h: f32| {
            let [x, y] = dir(r);
            [x - s.angle.sin() * h, y + s.angle.cos() * h]
        };
        self.rod(side(36., -11.), side(76., -11.), 4., DIM);
        self.rod(side(36., 11.), side(76., 11.), 4., STEEL);
        self.rod(dir(40.), dir(40. + 43. * s.reload), 5., color);
        for r in [50., 60., 70.] {
            self.rod(side(r, -13.), side(r, 13.), 4., IRON);
        }
        self.rod(dir(73.), dir(92.), 41., NAVY);
        self.rod(dir(76.), dir(89.), 35., if s.ready { color } else { IRON });
        self.rod(dir(84.), dir(89.), 26., WHITE);
        for (r, c) in [(49., NAVY), (45., EDGE), (37., IRON), (34., NAVY)] {
            self.circle(150., 288., r, 0., c);
        }
        for dx in [-1., 1.] {
            for dy in [-1., 1.] {
                let (x, y) = (150. + dx * 25., 288. + dy * 25.);
                self.rect(x, y, 6., 6., NAVY);
                self.rect(x, y, 4., 4., DIM);
            }
        }
        for i in 0..36 {
            let a = -TAU * 0.25 + i as f32 * TAU / 36.;
            self.rod(
                at(a, 39.),
                at(a, 44.),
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
            for [x, y] in crate::sim::offsets(s.next, s.rotation) {
                self.tile(150. + x * 0.375, 288. + y * 0.375, 15., s.next, 0.);
            }
        }
    }

    fn bomb(&mut self, x: f32, y: f32) {
        self.circle(x, y, 21., 0., NAVY);
        self.circle(x, y, 18., 0., 0xff2454);
        self.circle(x, y, 14., 0., 0x68102a);
        for d in [-1., 1.] {
            self.rod([x - 7., y - d * 7.], [x + 7., y + d * 7.], 4., WHITE);
        }
    }

    fn banner(&mut self) {
        self.rect(598., 23., 296., 34., EDGE);
        self.rect(598., 23., 292., 30., 0x090916);
        self.rect(496., 23., 62., 17., EDGE);
        self.rect(496., 23., 60., 15., 0x070714);
        self.condensed(473., 19., 7., 8., LABEL, "TIER");
        self.condensed(510., 18., 8., 11., CYAN, "1");
        self.condensed(536., 19., 8., 9., LABEL, "BAY");
        self.condensed(570., 15., 14., 16., CYAN, "1");
        self.condensed(584., 20., 9., 11., DIM, "/10");
        for i in 0..10 {
            self.rect(
                626. + i as f32 * 11.,
                23.,
                8.,
                4.,
                if i == 0 { 0xffb400 } else { RECESS },
            );
        }
        self.light([626., 23., 29., 21.], 0xffb400, 0.2);
    }

    fn overlay(&mut self, s: &Scene, v: &View) {
        self.shape([640., 360., 1280., 720.], NAVY, 0.).color[3] = 190;
        let title = if s.won {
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
        self.rect(640., 360., 620., 348., STEEL);
        self.rect(640., 360., 614., 342., NAVY);
        self.rect(640., 186., 620., 5., accent);
        self.text(640. - 20. * title.len() as f32, 218., 40., accent, title);
        let rows = if s.over {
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
                "Q / E ROTATE     B BOND     X DEMO".into(),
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
        let action = if s.over { "R RESTART" } else { "P RESUME" };
        self.text(640. - 11. * action.len() as f32, 477., 22., accent, action);
    }

    fn plant(&mut self, s: &Scene) {
        // Stepped crest. Use the same casing around the raised power strip and
        // main readouts; the two rows below the ladder belong to the run rack.
        self.rect(301., 542., 578., 326., 0x19192c);
        self.rect(386., 376., 404., 26., 0x19192c);
        for (start, end, y) in [(20., 186., 382.), (191., 582., 364.), (20., 582., 703.)] {
            for i in 0..((end - start) / 9.) as usize {
                let x = start + 4. + i as f32 * 9.;
                let c = if i % 17 == 5 {
                    0x344058
                } else if i % 7 < 3 {
                    0x2d2e49
                } else {
                    0x1e1f35
                };
                self.rect(x, y, 9., 5. + (i * 7 % 5) as f32, c);
            }
        }
        for x in [17., 585.] {
            for i in 0..31 {
                let y = 393. + i as f32 * 10.;
                let c = if i % 14 == 4 {
                    0x39435e
                } else if i % 5 < 2 {
                    0x2d2e49
                } else {
                    0x1e1f35
                };
                self.rect(x, y, 6. + (i * 7 % 5) as f32, 10., c);
            }
        }
        self.rect(301., 543., 564., 314., EDGE);
        self.rect(385., 380., 396., 26., EDGE);
        self.rect(385., 381., 392., 24., 0x17172b);
        self.rect(301., 543., 560., 310., PANEL);
        for i in 0..31 {
            let k = 15 - i / 4;
            let c = k * 0x010101 + 0x00000a;
            self.rect(301., 393. + i as f32 * 10., 558., 10., c);
        }
        self.rect(300., 393., 556., 2., 0x414261);
        for x in [28., 574.] {
            for y in [398., 690.] {
                self.rect(x, y, 8., 8., EDGE);
                self.rect(x, y - 2., 4., 2., DIM);
                self.rect(x, y + 1., 4., 2., NAVY);
            }
        }
        self.condensed(205., 375., 9., 9., LABEL, "PWR");
        self.rect(393., 379., 296., 7., RECESS);
        let power = 296. * s.power;
        self.rect(245. + power / 2., 379., power, 7., 0xffb400);
        for i in 1..24 {
            self.rect(245. + i as f32 * 296. / 24., 379., 2., 8., PANEL);
        }
        self.rect(334., 379., 2., 8., DIM);
        self.condensed(
            544.,
            374.,
            8.,
            12.,
            0xffbc00,
            &format!("{:>3}%", (s.power * 100.).round()),
        );
        // Funds and the clock are peers. Preserve fixed columns as values change.
        self.condensed(40., 402., 10., 12., LABEL, "FUNDS / TARGET");
        let cash = if s.funds < s.cost { 0xff2554 } else { CYAN };
        self.rect(117., 439., 166., 38., 0x0b1325);
        self.rect(117., 419., 166., 2., STEEL);
        self.condensed(40., 424., 22., 32., cash, &format!("${}", s.funds));
        self.condensed(40., 460., 14., 20., GOLD, &format!("/ {}", s.target));
        let time = if s.seconds <= 10 { 0xff2554 } else { CYAN };
        self.rect(394., 454., 84., 34., 0x0b1325);
        self.rect(394., 436., 84., 2., STEEL);
        self.condensed(
            356.,
            441.,
            19.,
            28.,
            time,
            &format!("{}:{:02}", s.seconds / 60, s.seconds % 60),
        );
        for d in [-1., 1.] {
            self.rect(339. + d * 6., 443., 5., 2., LABEL);
            self.rect(339. + d * 4., 450., 7., 2., LABEL);
        }
        self.rect(339., 451., 2., 14., LABEL);
        self.rect(236., 502., 392., 13., EDGE);
        self.rect(236., 502., 390., 11., RECESS);
        let paid = 390. * (s.funds as f32 / s.target.max(1) as f32).clamp(0., 1.);
        self.rect(41. + paid / 2., 502., paid, 11., CYAN);
        self.rect(41. + paid / 2., 499., paid, 2., 0x99ffff);
        for i in 1..30 {
            self.rect(41. + 13. * i as f32, 502., 2., 11., PANEL);
        }
        self.rect(443., 459., 1., 99., 0x303049);

        // Affordable launches, live shot price and scrap use the crosshair,
        // price tag and stacked ingots from the shipping readout.
        self.rect(465., 424., 16., 2., LABEL);
        self.rect(465., 424., 2., 16., LABEL);
        self.rect(465., 424., 9., 9., LABEL);
        self.rect(465., 424., 5., 5., PANEL);
        let launches = s.funds.max(0) / s.cost.max(1);
        self.condensed(
            480.,
            413.,
            16.,
            26.,
            if launches == 0 { HOT } else { WHITE },
            &launches.to_string(),
        );
        let points = [
            [458., 453.],
            [465., 453.],
            [471., 459.],
            [465., 465.],
            [458., 458.],
            [458., 453.],
        ];
        for edge in points.windows(2) {
            self.rod(edge[0], edge[1], 2., LABEL);
        }
        self.rect(462., 457., 2., 2., LABEL);
        self.condensed(480., 448., 16., 26., WHITE, &format!("${}", s.cost));
        self.rect(465., 491., 9., 4., LABEL);
        self.rect(463., 498., 10., 5., LABEL);
        self.condensed(480., 484., 16., 26., GOLD, &s.scrap.to_string());

        for y in [516., 551.] {
            self.rect(301., y, 522., 1., 0x303049);
        }
        for x in [42., 55.] {
            self.rect(x, 535., 2., 11., LABEL);
            self.rect(x, 535., 3., 3., LABEL);
        }
        for x in [46., 49., 52.] {
            self.rect(x, 535., 2., 4., LABEL);
        }
        let payout = 100 + 15 * i32::from(s.mods[4]) + 10 * s.chain.min(12) as i32;
        self.condensed(63., 525., 14., 22., CYAN, &format!("${payout}"));
        for i in 0..12 {
            let x = 157. + 32.5 * i as f32;
            self.rect(
                x,
                534.,
                29.,
                10.,
                if i <= s.chain { 0xffb400 } else { EDGE },
            );
            self.rect(x, 534., 27., 8., if i < s.chain { GOLD } else { RECESS });
        }
        for i in 0..5 {
            let angle = i as f32 * TAU / 5. - TAU * 0.25;
            let point = |a: f32| [552. + a.cos() * 8., 534. + a.sin() * 8.];
            self.rod(
                point(angle),
                point(angle + TAU * 0.4),
                2.,
                if s.chain >= 12 { GOLD } else { IRON },
            );
        }
    }

    fn burst(&mut self, event: Event, age: f32, angle: f32) {
        let (x, y, color, n) = match event {
            Event::Shot => (150. + angle.cos() * 90., 288. + angle.sin() * 90., HOT, 10),
            Event::Impact(x, y) | Event::BondBreak(x, y) => (x, y, WHITE, 9),
            Event::Sound(_) => return,
            Event::Blast(x, y) => {
                self.circle(x, y, 24. + 170. * age, 6. * (1. - age / 0.6), HOT);
                self.light([x, y, 310., 310.], HOT, (1. - age / 0.6) * 0.44);
                (x, y, HOT, 24)
            }
            Event::Clear(y) => {
                let flash = (1. - age * 4.).max(0.);
                self.light([1120., y, 750., 230.], COOL, flash * 0.35);
                self.rect(1120., y, 320., 10. * flash, COOL);
                self.rect(1120., y - age * 130., 320., 4. * flash, COOL);
                self.text(1056., y - 46. - age * 85., 20., WHITE, "+1 ROW");
                (1120., y, COOL, 36)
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
            let (origin, vy) = if matches!(event, Event::Clear(_)) {
                (960. + (i * 53 % 320) as f32, -(i % 9 + 3) as f32 * 39.)
            } else {
                (x, a.sin() * 190.)
            };
            let px = origin + age * a.cos() * 130.;
            let py = y + age * vy + age * age * 300.;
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
fn sky_eases_across_phase_wrap_and_stops_on_pause() {
    let prev = Beat {
        phase: TAU - 0.1,
        energy: 0.,
        weights: [0.; 3],
        available: true,
    };
    let next = Beat {
        phase: 0.1,
        energy: 1.,
        weights: [1., 0., 0.],
        available: true,
    };
    let sky = follow_music(prev, next, 1. / 144.);
    assert!(sky.phase > prev.phase && sky.phase < TAU);
    assert!(sky.energy > 0. && sky.energy < 0.1);
    assert_eq!(sky.weights[0], sky.energy);
    assert_eq!(follow_music(sky, next, 0.).weights, sky.weights);
    assert_eq!(follow_music(sky, next, 0.).phase, sky.phase);
    assert!(!follow_music(sky, Beat::default(), 0.1).available);
}

#[test]
fn every_shipment_keeps_its_pattern_on_belt_cannon_and_pile() {
    let mut marks = std::collections::HashSet::new();
    for i in 0..7 {
        let mut b = Batch::default();
        let scene = Scene {
            next: i,
            queue: [i; 3],
            ..Scene::default()
        };
        b.belt(&scene);
        b.cannon(&scene);
        b.tile(1200., 700., 40., i, 0.8);
        let tiles: Vec<_> = b.0.iter().filter(|s| s.style[0] == 5.).collect();
        assert_eq!(tiles.len(), 13);
        assert_ne!(tiles[0].glyph, [0; 2]);
        assert!(tiles
            .iter()
            .all(|t| t.color == tiles[0].color && t.glyph == tiles[0].glyph));
        assert!(marks.insert(tiles[0].glyph));
    }
}
