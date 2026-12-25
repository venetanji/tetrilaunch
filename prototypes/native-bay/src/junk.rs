use super::{Batch, WHITE};
use crate::model::{Block, Item};
use crate::sim::{cells, centroid, CELL};
use std::f32::consts::FRAC_PI_2;
use wgpu::util::DeviceExt;

// A 40-unit cell covers 120 physical pixels on a 3840 x 2160 surface.
const TEXELS: u32 = 120;
const WIDTH: u32 = 21 * TEXELS;
const CARGO_HEIGHT: u32 = 32 * TEXELS;
const GEAR_Y: u32 = CARGO_HEIGHT + TEXELS;
const SKYLINE_Y: u32 = GEAR_Y + 384;
const THEMES_Y: u32 = SKYLINE_Y + 744;
const HEIGHT: u32 = THEMES_Y + 9 * 2 * TEXELS;
#[path = "cargo_art.rs"]
mod cargo_art;
const LEVELS: u32 = 3;

// Left edge in cells, indexed by the native I O T S Z J L order. Both
// halves use the same layout, intact above and exposed edges below.
const LEFT: [u32; 7] = [2, 0, 6, 15, 18, 9, 12];

fn read_sheet(bytes: &[u8], width: u32, height: u32, pixels: &mut [u8]) {
    assert_eq!(pixels.len(), (width * height * 4) as usize);
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let frame = reader.next_frame(pixels).unwrap();
    assert_eq!(
        (frame.width, frame.height, frame.color_type, frame.bit_depth),
        (width, height, png::ColorType::Rgba, png::BitDepth::Eight)
    );
}

const SCENERY_HEIGHT: u32 = 144 + 360 * 9;
const TYPE_HEIGHT: u32 = 640;

fn scenery() -> Vec<u8> {
    let mut rgba = vec![0; 640 * (SCENERY_HEIGHT + TYPE_HEIGHT) as usize * 4];
    let mut parts = vec![0; 576 * 144 * 4];
    read_sheet(include_bytes!("../assets/refit.png"), 576, 144, &mut parts);
    for (row, dst) in parts
        .as_chunks::<{ 576 * 4 }>()
        .0
        .iter()
        .zip(rgba.as_chunks_mut::<{ 640 * 4 }>().0)
    {
        dst[..row.len()].copy_from_slice(row);
    }
    let (background, lettering) = rgba.split_at_mut(640 * SCENERY_HEIGHT as usize * 4);
    read_sheet(
        include_bytes!("../assets/lettering.png"),
        640,
        TYPE_HEIGHT,
        lettering,
    );
    read_sheet(
        include_bytes!("../assets/locations.png"),
        640,
        3240,
        &mut background[640 * 144 * 4..],
    );
    rgba
}

fn foreground() -> Vec<u8> {
    let size = (WIDTH * HEIGHT * 4) as usize;
    let mut rgba = Vec::with_capacity(size + size * 5 / 16);
    rgba.resize(size, 0);
    let (cargo, yard) = rgba.split_at_mut((WIDTH * CARGO_HEIGHT * 4) as usize);
    read_sheet(
        include_bytes!("../assets/cargo.png"),
        WIDTH,
        CARGO_HEIGHT,
        cargo,
    );
    let (yard, themes) = yard.split_at_mut(((THEMES_Y - CARGO_HEIGHT) * WIDTH * 4) as usize);
    cargo_art::paint(themes);
    read_sheet(
        include_bytes!("../assets/scrapyard.png"),
        WIDTH,
        THEMES_Y - CARGO_HEIGHT,
        yard,
    );
    let mut luxury = vec![0; 480 * 120 * 4];
    read_sheet(
        include_bytes!("../assets/luxury.png"),
        480,
        120,
        &mut luxury,
    );
    for (row, dst) in luxury
        .as_chunks::<{ 480 * 4 }>()
        .0
        .iter()
        .zip(yard.as_chunks_mut::<{ WIDTH as usize * 4 }>().0)
    {
        dst[16 * 120 * 4..20 * 120 * 4].copy_from_slice(row);
    }
    rgba
}

// Build 60- and 30-texel faces once on upload. All tile boundaries divide
// by four. Weight the ink by coverage so transparent pixels add no dark halo.
fn with_mips(mut pixels: Vec<u8>) -> Vec<u8> {
    let mut offset = 0;

    for level in 1..LEVELS {
        let stride = (WIDTH as usize >> (level - 1)) * 4;
        let end = pixels.len();
        pixels.resize(end + (end - offset) / 4, 0);
        let (src, dst) = pixels.split_at_mut(end);
        for (rows, line) in src[offset..]
            .chunks_exact(2 * stride)
            .zip(dst.chunks_exact_mut(stride / 2))
        {
            let (a, b) = rows.split_at(stride);
            for ((u, v), out) in a
                .as_chunks::<8>()
                .0
                .iter()
                .zip(b.as_chunks::<8>().0.iter())
                .zip(line.as_chunks_mut::<4>().0)
            {
                let mut sum = [0u32; 3];
                let mut alpha = 0;
                for px in [&u[..4], &u[4..], &v[..4], &v[4..]] {
                    let weight = u32::from(px[3]);
                    alpha += weight;
                    for i in 0..3 {
                        sum[i] += u32::from(px[i]) * weight;
                    }
                }
                if let Some(weight) = std::num::NonZeroU32::new(alpha) {
                    for i in 0..3 {
                        out[i] = ((sum[i] + alpha / 2) / weight) as u8;
                    }
                    out[3] = ((alpha + 2) / 4) as u8;
                }
            }
        }
        offset = end;
    }
    pixels
}

fn item_origin(item: u8) -> [u32; 2] {
    [u32::from(item) * TEXELS, CARGO_HEIGHT]
}

pub(super) fn atlas(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &wgpu::RenderPipeline,
) -> wgpu::BindGroup {
    // Both sheets share one render pass and the sprite batch. The shader
    // handles the sRGB conversion, as it does for procedural shapes.
    let upload = |label, width, height, mip_level_count, data: &[u8]| {
        device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                data,
            )
            .create_view(&Default::default())
    };
    let background = upload(
        "Locations, refit and lettering",
        640,
        SCENERY_HEIGHT + TYPE_HEIGHT,
        1,
        &scenery(),
    );
    let yard = upload("Scrapyard", WIDTH, HEIGHT, LEVELS, &with_mips(foreground()));
    let linear = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Lettering"),
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Scrapyard"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&background),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&yard),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&linear),
            },
        ],
    })
}

impl Batch {
    // Keep the original material coordinates. The upper bits select a row
    // of alternate faces, leaving the four exposed-edge bits intact.
    pub(super) fn cargo_set(&mut self, first: usize, bay: usize) {
        if !(2..=10).contains(&bay) {
            return;
        }
        let row = THEMES_Y + (bay as u32 - 2) * 2 * TEXELS;
        for q in &mut self.0[first..] {
            if matches!(q.style[0], 5. | 11.) && q.glyph[0] >> 16 < CARGO_HEIGHT / 2 {
                q.style[3] += (row << 4) as f32;
            }
        }
    }

    pub(super) fn yard_skyline(&mut self) {
        self.sprite([640., 390., 1280., 520.], [0, SKYLINE_Y, 1792, 744], 0.);
    }
    // Gear uses the original 64/96-unit sockets on a six-times denser sheet.
    pub(super) fn machine(&mut self, rect: [f32; 4], [x, y, w, h]: [u32; 4], angle: f32) {
        self.sprite(rect, [x * 6, GEAR_Y + y * 6, w * 6, h * 6], angle);
    }
    pub(super) fn refit_sprite(&mut self, rect: [f32; 4], source: [u32; 4], angle: f32) {
        self.sprite(rect, source, angle);
        self.0.last_mut().unwrap().style[0] = 9.;
    }
    fn sprite(&mut self, rect: [f32; 4], [x, y, w, h]: [u32; 4], angle: f32) {
        let (s, c) = angle.sin_cos();
        let face = self.shape(rect, WHITE, 5.);
        face.style = [5., c, s, 0.];
        face.glyph = [x | (y << 16), w | (h << 16)];
    }
    pub(super) fn tile(&mut self, x: f32, y: f32, size: f32, item: u8, angle: f32) {
        let [u, v] = item_origin(item);
        self.sprite([x, y, size, size], [u, v, TEXELS, TEXELS], angle);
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
                2 * finish as u32 * TEXELS,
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
            (u32::from(finish) * 2 + 1) * TEXELS + CARGO_HEIGHT / 2,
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
                let v = (finish as u32 * 2 + y as u32) * TEXELS;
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

#[cfg(test)]
fn sheet() -> &'static [u8] {
    static SHEET: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    SHEET.get_or_init(foreground)
}

#[test]
fn all_salvage_tiles_remain_available_for_the_yard() {
    let pixels = sheet();
    for id in 0..20 {
        let [x, y] = item_origin(id);
        let opaque = (y..y + TEXELS)
            .flat_map(|j| (x..x + TEXELS).map(move |i| (j * WIDTH + i) as usize))
            .filter(|i| pixels[i * 4 + 3] == 255)
            .count();
        assert!(opaque > 5000, "empty salvage tile {id}: {opaque}");
    }
}

#[test]
fn reduced_sheets_keep_coverage_and_the_tv_rim() {
    let pixels = with_mips(sheet().to_vec());
    let mut offset = 0;
    for mip in 0..LEVELS {
        let stride = (WIDTH >> mip) as usize;
        let n = (TEXELS >> mip) as usize;
        // Scan into the lit edge along the left of the TV screen.
        let scan = &pixels[offset + 4 * n * stride..][..4 * n / 2];
        let mut opaque = scan.as_chunks::<4>().0.iter().filter(|p| p[3] >= 128);
        let dark = opaque.next().unwrap();
        let peak = opaque
            .take(10 >> mip)
            .map(|p| u16::from(p[1]) + u16::from(p[2]))
            .max()
            .unwrap();
        assert!(
            peak > u16::from(dark[1]) + u16::from(dark[2]) + 120,
            "rim lost at mip {mip}"
        );
        offset += 4 * stride * (HEIGHT >> mip) as usize;
    }
    assert_eq!(offset, pixels.len());
}

// Keep the dark contour on both sides of the crane wires and the machinery.
#[test]
fn cutouts_keep_dark_ink_along_transparency() {
    let rgba = sheet().as_chunks::<4>().0;
    let w = WIDTH as usize;
    for i in GEAR_Y as usize * w..THEMES_Y as usize * w {
        let [r, g, b, a] = rgba[i];
        assert!(matches!(a, 0 | 255));
        if a == 0 || r.min(g).min(b) < 100 {
            continue;
        }
        for j in [i - 1, i + 1, i - w, i + w] {
            assert!(
                rgba.get(j).is_some_and(|p| p[3] != 0),
                "pale fringe at {},{}",
                i % w,
                i / w
            );
        }
    }
}

#[test]
fn every_factory_pose_is_present_in_the_gameplay_texture() {
    let pixels = scenery();
    for row in 0..3 {
        for col in 0..12 {
            let mut ink = 0;
            for y in row * 48..(row + 1) * 48 {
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
    let pixels = sheet();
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
                            .flat_map(|y| (u..u + TEXELS).map(move |x| (WIDTH * y + x) as usize))
                            .filter(|p| pixels[p * 4 + 3] > 0)
                            .count();
                        assert!(ink > 2500, "shape {shape}, finish {finish}, cell {i}");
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
    let pixels = sheet();
    let at = |x: u32, y: u32| {
        let i = ((y * WIDTH + x) * 4) as usize;
        &pixels[i..i + 4]
    };
    // Centers in the new source sheet, including the asymmetric corners.
    let centers = [
        (177, 177),
        (672, 62),
        (1017, 62),
        (1362, 177),
        (1507, 182),
        (2097, 62),
        (2222, 57),
    ];
    let volatile = u32::from(crate::model::VOLATILE);
    let reference = |dx| at(177 + dx, 177 + 2 * TEXELS * volatile);
    assert_eq!(reference(35), [255, 48, 36, 255]);
    assert_eq!(reference(26), [255, 249, 230, 255]);
    for half in [0, CARGO_HEIGHT / 2] {
        for (x, y) in centers {
            for finish in 0..8 {
                let warning =
                    (0..=40).all(|dx| at(x + dx, y + half + finish * 2 * TEXELS) == reference(dx));
                assert_eq!(warning, finish == volatile, "at {x},{y}, row {finish}");
            }
        }
    }
}

#[test]
fn lettering_keeps_both_sides_of_the_contour_for_all_used_glyphs() {
    let pixels = scenery();
    let field = &pixels[640 * SCENERY_HEIGHT as usize * 4..];
    for code in 33u8..=126 {
        for channel in 0..3 {
            if (channel == 1 && !b"0123456789$/.+:-%".contains(&code))
                || (channel == 2 && !b"TETRILAUNCH".contains(&code))
            {
                continue;
            }
            let index = usize::from(code - 32);
            let start = 64 * (index % 10) + 640 * 64 * (index / 10);
            let mut inside = false;
            let mut outside = false;
            for row in 0..64 {
                for col in 0..64 {
                    let sample = field[4 * (start + 640 * row + col) + channel];
                    inside |= sample > 128;
                    outside |= sample < 128;
                }
            }
            assert!(
                inside && outside,
                "missing glyph {} in face {channel}",
                code as char
            );
        }
    }
}

#[test]
fn distinct_cargo_for_each_bay_stays_inside_the_physical_cells() {
    use std::collections::HashSet;
    use std::hash::{DefaultHasher, Hasher};
    let data = sheet();
    let mut seen = HashSet::new();
    for bay in 1..=10 {
        let y0 = if bay == 1 {
            0
        } else {
            THEMES_Y + (bay - 2) * 2 * TEXELS
        };
        for shape in 0..7 {
            let mut face = DefaultHasher::new();
            let points = cells(shape);
            let width = points.iter().map(|p| p[0] as u32 + 1).max().unwrap();
            for j in 0..2 {
                for i in 0..width {
                    let mut area = 0;
                    for y in 0..TEXELS {
                        let start = ((y0 + j * TEXELS + y) * WIDTH
                            + (LEFT[shape as usize] + i) * TEXELS)
                            as usize
                            * 4;
                        let row = &data[start..start + TEXELS as usize * 4];
                        face.write(row);
                        area += row.as_chunks::<4>().0.iter().filter(|p| p[3] > 127).count();
                    }
                    if points.contains(&[i as f32, j as f32]) {
                        assert!(
                            area > 6000,
                            "bay {bay} shape {shape} cell {i},{j} ink {area}"
                        );
                    } else if bay > 1 {
                        assert_eq!(area, 0, "bay {bay} shape {shape} cell {i},{j}");
                    }
                }
            }
            assert!(
                seen.insert(face.finish()),
                "duplicate bay {bay} shape {shape}"
            );
        }
    }
}

#[test]
fn the_belt_ghost_and_severed_objects_keep_one_set_and_material() {
    use crate::model::FINISHES;
    for bay in 1..=10 {
        let row = if bay == 1 {
            0
        } else {
            THEMES_Y + (bay as u32 - 2) * 2 * TEXELS
        };
        for shape in 0..7 {
            for finish in 0..FINISHES.len() as u8 {
                let mut b = Batch::default();
                b.machine([0.; 4], [0, 0, 64, 64], 0.);
                b.preview(shape, finish, 1, [0., 0.], 17.);
                b.preview(shape, finish, 1, [0., 0.], 40.);
                b.0[2].style[0] = 11.;
                let mut block = Block {
                    struck: false,
                    slow: false,
                    x: 0.,
                    y: 0.,
                    angle: 0.,
                    color: shape,
                    item: Item::Cargo {
                        cell: 0,
                        turn: 1,
                        finish,
                        linked: 0,
                        intact: true,
                    },
                };
                b.cargo(&block);
                for cell in 0..4 {
                    block.item = Item::Cargo {
                        cell,
                        turn: 1,
                        finish,
                        linked: 0,
                        intact: false,
                    };
                    b.cargo(&block);
                }
                b.cargo_set(0, bay);
                assert_eq!(b.0[0].style[3], 0.);
                assert_eq!(b.0[1].glyph, b.0[2].glyph);
                assert_eq!(b.0[1].glyph, b.0[3].glyph);
                for (i, q) in b.0.iter().enumerate().skip(1) {
                    assert_eq!(q.style[3] as u32 >> 4, row);
                    assert_eq!((q.glyph[0] >> 16) / (2 * TEXELS), u32::from(finish));
                    if i >= 4 {
                        assert_eq!(
                            q.style[3] as u32 & 15,
                            u32::from(exposed(shape, (i - 4) as u8, 0))
                        );
                    }
                }
            }
        }
    }
}
