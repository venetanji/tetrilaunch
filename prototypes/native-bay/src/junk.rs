#[path = "markings.rs"]
mod markings;
use super::{Batch, WHITE};
use crate::model::{Block, Item};
use crate::sim::{cells, centroid, CELL};
use std::f32::consts::FRAC_PI_2;
use wgpu::util::DeviceExt;

const CARGO_Y: u32 = 600 + 360 * 9;
const CARGO_HEIGHT: u32 = 768;
const TEXELS: u32 = 24;
// Left edge in cells, indexed by the native I O T S Z J L order. Both
// halves use the same layout, intact above and exposed edges below.
const LEFT: [u32; 7] = [2, 0, 6, 15, 18, 9, 12];

fn decode() -> Vec<u8> {
    let bytes = include_bytes!("../assets/scrapyard.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut rgba = vec![0; 640 * 456 * 4];
    let frame = reader.next_frame(&mut rgba).unwrap();
    assert_eq!(
        (frame.width, frame.height, frame.color_type),
        (640, 456, png::ColorType::Rgba)
    );
    // Nine four-pose UI strips share the gameplay texture and draw call.
    let bytes = include_bytes!("../assets/refit.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut parts = vec![0; 576 * 144 * 4];
    let frame = reader.next_frame(&mut parts).unwrap();
    assert_eq!(
        (frame.width, frame.height, frame.color_type),
        (576, 144, png::ColorType::Rgba)
    );
    for row in parts.as_chunks::<{ 576 * 4 }>().0 {
        rgba.extend_from_slice(row);
        rgba.extend_from_slice(&[0; 64 * 4]);
    }
    // The remaining columns beside the first factory strip hold the luxury load.
    let bytes = include_bytes!("../assets/luxury.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut luxury = [0; 48 * 48 * 4];
    let frame = reader.next_frame(&mut luxury).unwrap();
    assert_eq!(
        (frame.width, frame.height, frame.color_type),
        (48, 48, png::ColorType::Rgba)
    );
    for (i, row) in luxury.as_chunks::<{ 48 * 4 }>().0.iter().enumerate() {
        let start = ((456 + i) * 640 + 576) * 4;
        rgba[start..start + row.len()].copy_from_slice(row);
    }
    // Nine 640 x 360 scenes below the factory strips. Direct decoding into
    // the atlas avoids a second full-size copy during startup.
    let offset = rgba.len();
    rgba.resize(offset + 640 * 360 * 9 * 4, 0);
    let bytes = include_bytes!("../assets/locations.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let frame = reader.next_frame(&mut rgba[offset..]).unwrap();
    assert_eq!(
        (frame.width, frame.height, frame.color_type),
        (640, 3240, png::ColorType::Rgba)
    );
    let mut reader = png::Decoder::new(std::io::Cursor::new(include_bytes!("../assets/cargo.png")))
        .read_info()
        .unwrap();
    let mut cargo = vec![0; 504 * CARGO_HEIGHT as usize * 4];
    let frame = reader.next_frame(&mut cargo).unwrap();
    assert_eq!(
        (frame.width, frame.height, frame.color_type),
        (504, CARGO_HEIGHT, png::ColorType::Rgba)
    );
    markings::apply(&mut cargo);
    rgba.resize((640 * (CARGO_Y + CARGO_HEIGHT) * 4) as usize, 0);
    for (row, dst) in cargo.as_chunks::<{ 504 * 4 }>().0.iter().zip(
        rgba[640 * CARGO_Y as usize * 4..]
            .as_chunks_mut::<{ 640 * 4 }>()
            .0,
    ) {
        dst[..row.len()].copy_from_slice(row);
    }
    rgba
}

fn item_origin(item: u8) -> [u32; 2] {
    let id = u32::from(item);
    if id < 16 {
        [24 * (id % 4), 360 + 24 * (id / 4)]
    } else {
        [576 + 24 * (id % 2), 456 + 24 * ((id - 16) / 2)]
    }
}

pub(super) fn atlas(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &wgpu::RenderPipeline,
) -> wgpu::BindGroup {
    // As with the procedural art, the shader converts sRGB to linear once.
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("Scrapyard"),
            size: wgpu::Extent3d {
                width: 640,
                height: CARGO_Y + CARGO_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &decode(),
    );
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Scrapyard"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
        }],
    })
}

impl Batch {
    pub(super) fn sprite(&mut self, rect: [f32; 4], [x, y, w, h]: [u32; 4], angle: f32) {
        let (s, c) = angle.sin_cos();
        let face = self.shape(rect, WHITE, 5.);
        face.style = [5., c, s, 0.];
        face.glyph = [x | (y << 16), w | (h << 16)];
    }
    pub(super) fn tile(&mut self, x: f32, y: f32, size: f32, item: u8, angle: f32) {
        let [u, v] = item_origin(item);
        self.sprite([x, y, size, size], [u, v, 24, 24], angle);
    }

    pub(super) fn preview(
        &mut self,
        shape: u8,
        finish: u8,
        rotation: u8,
        pos: [f32; 2],
        size: f32,
    ) {
        self.whole(
            shape,
            finish,
            pos,
            size,
            rotation as f32 * FRAC_PI_2,
            centroid(shape),
        );
    }

    fn whole(
        &mut self,
        shape: u8,
        finish: u8,
        center: [f32; 2],
        size: f32,
        angle: f32,
        pivot: [f32; 2],
    ) {
        let cells = cells(shape);
        let [w, h] = cells.iter().fold([1u32, 1u32], |[w, h], p| {
            [w.max(p[0] as u32 + 1), h.max(p[1] as u32 + 1)]
        });
        // Pivot coordinates are cell centers. The preview follows the
        // launch centroid, but live cargo follows its first physical body.
        let dx = ((w - 1) as f32 * 0.5 - pivot[0]) * size;
        let dy = ((h - 1) as f32 * 0.5 - pivot[1]) * size;
        let (s, c) = angle.sin_cos();
        self.sprite(
            [
                center[0] + dx * c - dy * s,
                center[1] + dx * s + dy * c,
                size * w as f32,
                size * h as f32,
            ],
            [
                LEFT[shape as usize] * TEXELS,
                CARGO_Y + 2 * finish as u32 * TEXELS,
                w * TEXELS,
                h * TEXELS,
            ],
            angle,
        );
    }

    pub(super) fn special(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        angle: f32,
        finish: u8,
        struck: bool,
    ) {
        // Reuse a material-bearing corner for the tiny, bulk and standing-wall cells.
        let [u, v] = [
            TEXELS,
            CARGO_Y + (u32::from(finish) * 2 + 1) * TEXELS + CARGO_HEIGHT / 2,
        ];
        self.sprite([x, y, size, size], [u, v, TEXELS, TEXELS], angle);
        if struck && finish == 3 {
            self.circle(x, y, size * 0.3, 2., super::COOL);
        }
    }
    pub(super) fn load(
        &mut self,
        shape: u8,
        finish: u8,
        turn: u8,
        cells: &[[f32; 2]],
        pos: [f32; 2],
        size: f32,
    ) {
        if shape >= 7 {
            return;
        }
        if cells.is_empty() || cells.len() == 4 {
            self.preview(shape, finish, turn, pos, size);
        } else {
            let radius = cells
                .iter()
                .fold(0f32, |r, p| r.max(p[0].abs()).max(p[1].abs()))
                + 0.5;
            let size = size.min(32. / radius);
            for &[x, y] in cells {
                self.special(
                    pos[0] + x * size,
                    pos[1] + y * size,
                    size,
                    0.,
                    finish,
                    false,
                );
            }
        }
    }

    pub(super) fn cargo(&mut self, b: &Block) {
        match b.item {
            Item::Scrap(id) => self.tile(b.x, b.y, CELL, id, b.angle),
            Item::Special { finish } => self.special(b.x, b.y, CELL, b.angle, finish, b.struck),
            Item::Cargo {
                cell,
                turn,
                finish,
                linked,
                intact,
            } => {
                // Quarter turns move the launch offsets, not the Rapier body axes.
                let angle = b.angle + turn as f32 * FRAC_PI_2;
                if intact {
                    // One stamp until a real joint is lost. Anchor to the
                    // same interpolated corner even when the arena reuses slots.
                    if cell == 0 {
                        self.whole(b.color, finish, [b.x, b.y], CELL, angle, cells(b.color)[0]);
                    }
                    return;
                }
                let [x, y] = cells(b.color)[cell as usize];
                let u = (LEFT[b.color as usize] + x as u32) * TEXELS;
                let v = CARGO_Y + (finish as u32 * 2 + y as u32) * TEXELS;
                self.sprite([b.x, b.y, CELL, CELL], [u, v, TEXELS, TEXELS], angle);
                self.0.last_mut().unwrap().style[3] = exposed(b.color, cell, linked) as f32;
            }
        }
    }
}

// Bits in texture space, before either rotation. A missing neighbor after
// a row clear exposes exactly the same edge as a severed joint.
fn exposed(shape: u8, cell: u8, linked: u8) -> u8 {
    let cells = cells(shape);
    let [x, y] = cells[cell as usize];
    let mut mask = 0;
    for (i, [a, b]) in cells.into_iter().enumerate() {
        if linked & (1 << i) != 0 {
            continue;
        }
        mask |= match (a - x, b - y) {
            (-1., 0.) => 1,
            (1., 0.) => 2,
            (0., -1.) => 4,
            (0., 1.) => 8,
            _ => 0,
        };
    }
    mask
}

#[test]
fn all_salvage_tiles_remain_available_for_the_yard() {
    let pixels = decode();
    for id in 0..20 {
        let [x, y] = item_origin(id).map(|v| v as usize);
        let opaque = (y..y + 24)
            .map(|row| {
                pixels[4 * (row * 640 + x)..4 * (row * 640 + x + 24)]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[3] == 255)
                    .count()
            })
            .sum::<usize>();
        assert!(opaque > 240, "empty salvage tile {id}");
    }
}

// The source sheets had white backdrops. Downsampling can leave pale opaque
// texels along transparent edges, especially on cables against the night sky.
#[test]
fn cutouts_keep_dark_ink_along_transparency() {
    let pixels = decode();
    let rgba = pixels[..640 * 456 * 4].as_chunks::<4>().0;
    for (i, &[r, g, b, a]) in rgba.iter().enumerate() {
        assert!(matches!(a, 0 | 255));
        if a == 0 || r.min(g).min(b) < 100 {
            continue;
        }
        let x = i % 640;
        let y = i / 640;
        for v in y.saturating_sub(1)..=(y + 1).min(455) {
            for u in x.saturating_sub(1)..=(x + 1).min(639) {
                assert_ne!(rgba[v * 640 + u][3], 0, "pale fringe at {x},{y}");
            }
        }
    }
}

#[test]
fn every_factory_pose_is_present_in_the_gameplay_texture() {
    let pixels = decode();
    assert_eq!(pixels.len(), 640 * (CARGO_Y + CARGO_HEIGHT) as usize * 4);
    for row in 0..3 {
        for col in 0..12 {
            let mut ink = 0;
            for y in 456 + row * 48..456 + (row + 1) * 48 {
                for x in col * 48..(col + 1) * 48 {
                    ink += usize::from(pixels[(640 * y + x) * 4 + 3] == 255);
                }
            }
            assert!(ink > 100, "empty factory pose {col}, {row}");
        }
    }
}

#[test]
fn preview_is_one_continuous_object_at_every_turn() {
    let pixels = decode();
    for shape in 0..7 {
        for finish in 0..crate::model::FINISHES.len() as u8 {
            for turn in 0..4 {
                let mut batch = Batch::default();
                batch.preview(shape, finish, turn, [150., 288.], CELL);
                assert_eq!(batch.0.len(), 1);
                let preview = batch.0[0];
                let [x, y, w, h] = preview.rect;
                let [_, c, s, _] = preview.style;
                let mut live = Batch::default();
                for (i, [dx, dy]) in crate::sim::offsets(shape, turn).into_iter().enumerate() {
                    let [a, b] = cells(shape)[i];
                    let rx = (a + 0.5) * CELL - w * 0.5;
                    let ry = (b + 0.5) * CELL - h * 0.5;
                    assert!((x + rx * c - ry * s - (150. + dx)).abs() < 0.001);
                    assert!((y + rx * s + ry * c - (288. + dy)).abs() < 0.001);
                    let mut block = Block {
                        struck: true,
                        slow: false,
                        x: 150. + dx,
                        y: 288. + dy,
                        angle: 0.,
                        color: shape,
                        item: Item::Cargo {
                            cell: i as u8,
                            turn,
                            finish,
                            linked: 0,
                            intact: true,
                        },
                    };
                    live.cargo(&block);
                    if let Item::Cargo { intact, .. } = &mut block.item {
                        *intact = false;
                    }
                    let mut fragment = Batch::default();
                    fragment.cargo(&block);
                    let u = (preview.glyph[0] & 65535) + a as u32 * TEXELS;
                    let v = (preview.glyph[0] >> 16) + b as u32 * TEXELS;
                    assert_eq!(fragment.0[0].glyph[0], u | (v << 16));
                    for row in [v, v + CARGO_HEIGHT / 2] {
                        let ink = (row..row + TEXELS)
                            .flat_map(|y| (u..u + TEXELS).map(move |x| (640 * y + x) as usize))
                            .filter(|p| pixels[p * 4 + 3] > 0)
                            .count();
                        assert!(ink > 100, "shape {shape}, finish {finish}, cell {i}");
                    }
                }
                assert_eq!(live.0.len(), 1);
                assert_eq!(live.0[0].glyph, preview.glyph);
                for (a, b) in live.0[0].rect.into_iter().zip(preview.rect) {
                    assert!((a - b).abs() < 0.001);
                }
            }
        }
    }
}

#[test]
fn one_torn_tv_seam_damages_only_the_two_facing_edges() {
    // Top left and right lose their shared edge. The other three remain.
    assert_eq!(
        [4, 8, 9, 6]
            .into_iter()
            .enumerate()
            .map(|(i, linked)| exposed(1, i as u8, linked))
            .collect::<Vec<_>>(),
        [2, 1, 0, 0]
    );
}

#[test]
fn only_volatile_displays_the_flame_on_every_shape_and_fragment() {
    let rgba = decode();
    let at = |x: usize, y: usize| {
        let i = 4 * ((CARGO_Y as usize + y) * 640 + x);
        &rgba[i..i + 4]
    };
    for half in [0, 384] {
        for (x, y) in markings::CENTERS {
            for finish in 0..8 {
                // Pin the warning's red border, white fill and dark flame.
                let marker = (0..=7)
                    .map(|dx| at(x + dx, y + half + finish * 48))
                    .collect::<Vec<_>>();
                let reference = (0..=7).map(|dx| at(35 + dx, 35 + 96)).collect::<Vec<_>>();
                assert_eq!(marker == reference, finish == 2, "at {x} {y}, row {finish}");
            }
        }
    }
}
