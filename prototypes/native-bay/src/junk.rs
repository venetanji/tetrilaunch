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
const THEMES_Y: u32 = GEAR_Y + 384;
const FLIGHT_Y: u32 = THEMES_Y + 9 * 2 * TEXELS;
// Two 20-texel strips at the foot of the atlas, mirrored in tear().
const TEAR_DEPTH: u32 = TEXELS / 6;
const TEARS_Y: u32 = FLIGHT_Y + 4 * plumes::H;
const HEIGHT: u32 = TEARS_Y + 2 * TEAR_DEPTH;
const _: () = assert!(HEIGHT <= 8192);
#[path = "cargo_art.rs"]
mod cargo_art;
#[path = "plumes.rs"]
mod plumes;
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

pub(super) const CONTROL_Y: u32 = 144 + 360 * 9;
pub(super) const UNLOCK_Y: u32 = CONTROL_Y + 512;
const SCENERY_HEIGHT: u32 = UNLOCK_Y + if crate::MOBILE { 512 } else { 0 };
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
    let (background, tools) = background.split_at_mut(640 * CONTROL_Y as usize * 4);
    let (tools, offer) = tools.split_at_mut(640 * 512 * 4);
    read_sheet(include_bytes!("../assets/controls.png"), 640, 512, tools);
    if crate::MOBILE {
        unlock_art(offer);
    }
    read_sheet(
        include_bytes!("../assets/locations.png"),
        640,
        3240,
        &mut background[640 * 144 * 4..],
    );
    rgba
}

// The phone listing and the unlock screen share the same square artwork.
// This RGB export occupies its own rows before the font in the mobile atlas.
fn unlock_art(rows: &mut [u8]) {
    let bytes = include_bytes!("../../../store/play/iap-full-game-512.png");
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut rgb = vec![0; 512 * 512 * 3];
    let frame = reader.next_frame(&mut rgb).unwrap();
    assert_eq!(
        (frame.width, frame.height, frame.color_type),
        (512, 512, png::ColorType::Rgb)
    );
    for (source, dest) in rgb
        .as_chunks::<{ 512 * 3 }>()
        .0
        .iter()
        .zip(rows.as_chunks_mut::<{ 640 * 4 }>().0)
    {
        for (pixel, out) in source
            .as_chunks::<3>()
            .0
            .iter()
            .zip(dest.as_chunks_mut::<4>().0)
        {
            out.copy_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
    }
}

#[test]
fn unlock_picture_keeps_the_atlas_gutter_empty() {
    let mut image = vec![0; 640 * 512 * 4];
    unlock_art(&mut image);
    for row in image.as_chunks::<{ 640 * 4 }>().0 {
        assert_eq!(row[512 * 4 - 1], 255);
        assert!(row[512 * 4..].iter().all(|p| *p == 0));
    }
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
    widen_cargo_rims(cargo);
    let (yard, themes) = yard.split_at_mut(((THEMES_Y - CARGO_HEIGHT) * WIDTH * 4) as usize);
    let (themes, flight) = themes.split_at_mut(((FLIGHT_Y - THEMES_Y) * WIDTH * 4) as usize);
    cargo_art::paint(themes);
    let (flight, profiles) = flight.split_at_mut(((TEARS_Y - FLIGHT_Y) * WIDTH * 4) as usize);
    plumes::paint(flight);
    tear_profiles(profiles);
    read_sheet(
        include_bytes!("../assets/scrapyard.png"),
        WIDTH,
        THEMES_Y - CARGO_HEIGHT,
        yard,
    );
    cargo_art::paint_pistons(&mut yard[(TEXELS * WIDTH * 4) as usize..]);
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

// The source has a three-texel ink keyline and a four-texel reflection.
// Carry each finish's own reflection one texel further inward before
// downsampling. Leave the silhouette and the joints between cells intact.
fn widen_cargo_rims(sheet: &mut [u8]) {
    const INK: [u8; 4] = [9, 9, 28, 255];
    let pixels = sheet.as_chunks_mut::<4>().0;
    // Never sample an adjacent atlas entry when probing an outward edge.
    let cell = |i: usize| {
        (
            i / (WIDTH * TEXELS) as usize,
            i % WIDTH as usize / TEXELS as usize,
        )
    };
    for i in 0..pixels.len() {
        if pixels[i] != INK {
            continue;
        }
        for step in [1, -1, WIDTH as isize, -(WIDTH as isize)] {
            let at = |n| i.wrapping_add_signed(step * n);
            let end = at(7);
            if cell(i) != cell(end) || pixels[end][3] != 255 || pixels[end] == INK {
                continue;
            }
            if pixels[at(1)] == INK
                && pixels[at(2)] == INK
                && (3..7).all(|k| {
                    let [r, g, b, a] = pixels[at(k)];
                    a == 255 && r.max(g).max(b) >= 150
                })
            {
                pixels[end] = pixels[at(6)];
            }
        }
    }
}

// A pair of strips per profile. A bent tab on one side
// corresponds to a recess on the other. Pack the exposed core, glint,
// shadow and coverage separately so each finish can use its own alloy.
fn tear_profiles(out: &mut [u8]) {
    use super::arc_jitter;
    for x in 0..WIDTH {
        let seed = x / TEXELS;
        let along = x % TEXELS;
        // Bend and stagger the breaks so neighboring shards don't
        // repeat a straight sawtooth, even when the same shape piles up.
        let run = 10. + 4. * arc_jitter(seed, 0, 2);
        let u = (along as f32 + 2.2 * arc_jitter(seed, along / 4, 3)) / run + 1.;
        let step = u.floor() as u32;
        let tooth = |j: u32| {
            let dir = if (seed + j).is_multiple_of(2) {
                1.
            } else {
                -1.
            };
            dir * (4.8 + 2.0 * arc_jitter(seed, j, 0))
        };
        let t = (u.fract() * 1.5).min(1.);
        let jag =
            tooth(step) * (1. - t) + tooth(step + 1) * t + arc_jitter(seed, along / 2, 1) * 1.55;
        let bite = (6. + jag.round()).clamp(1., 11.) as i32;
        for (side, cut) in [bite, 12 - bite].into_iter().enumerate() {
            let lit = (step + seed + side as u32).is_multiple_of(2);
            for depth in 0..TEAR_DEPTH {
                let y = side as u32 * TEAR_DEPTH + depth;
                let i = ((y * WIDTH + x) * 4) as usize;
                let ink = match depth as i32 - cut {
                    ..=-1 => [0; 4],
                    0..=2 => [0, 0, 255, 255],
                    3..=5 if lit => [255, 130, 0, 255],
                    3..=5 => [215, 0, 88, 255],
                    6..=7 => [0, 0, 170, 255],
                    8..=11 if t < 0.25 => [0, 0, 155, 255],
                    _ => [0, 0, 0, 255],
                };
                out[i..i + 4].copy_from_slice(&ink);
            }
        }
    }
}

// Build 60- and 30-texel faces once on upload. All tile boundaries divide
// by four. Weight the ink by coverage so transparent pixels add no dark halo.
fn with_mips(pixels: Vec<u8>) -> Vec<u8> {
    sheet_mips(pixels, WIDTH)
}

fn sheet_mips(mut pixels: Vec<u8>, width: u32) -> Vec<u8> {
    let mut offset = 0;

    for level in 1..LEVELS {
        let stride = (width as usize >> (level - 1)) * 4;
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

// Stream one scene at a time. A ten-panel resident sheet would consume
// 35 MiB on every phone, including players who never open a puzzle.
pub(super) struct PuzzleArt {
    texture: wgpu::Texture,
    current: u8,
}
impl PuzzleArt {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Puzzle stage"),
            size: wgpu::Extent3d {
                width: 1280,
                height: 720,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self {
            texture,
            current: 0,
        }
    }
    pub(super) fn load(&mut self, queue: &wgpu::Queue, number: u8) {
        if number == self.current || !(1..=10).contains(&number) {
            return;
        }
        let stages: [&[u8]; 10] = [
            include_bytes!("../assets/puzzles/1.png"),
            include_bytes!("../assets/puzzles/2.png"),
            include_bytes!("../assets/puzzles/3.png"),
            include_bytes!("../assets/puzzles/4.png"),
            include_bytes!("../assets/puzzles/5.png"),
            include_bytes!("../assets/puzzles/6.png"),
            include_bytes!("../assets/puzzles/7.png"),
            include_bytes!("../assets/puzzles/8.png"),
            include_bytes!("../assets/puzzles/9.png"),
            include_bytes!("../assets/puzzles/10.png"),
        ];
        let mut data = vec![0; 1280 * 720 * 4];
        read_sheet(stages[usize::from(number - 1)], 1280, 720, &mut data);
        queue.write_texture(
            self.texture.as_image_copy(),
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(1280 * 4),
                rows_per_image: Some(720),
            },
            self.texture.size(),
        );
        self.current = number;
    }
}

const YARD_W: u32 = 3840;
const YARD_H: u32 = 1648;

fn launch_bay() -> Vec<u8> {
    let mut data = vec![0; (YARD_W * YARD_H * 4) as usize];
    read_sheet(
        include_bytes!("../assets/launch-bay.png"),
        YARD_W,
        YARD_H,
        &mut data,
    );
    sheet_mips(data, YARD_W)
}

pub(super) fn atlas(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &wgpu::RenderPipeline,
    puzzle: &PuzzleArt,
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
    let skyline = {
        let pixels = launch_bay();
        // The phone uses the same artwork, starting at the 1920-wide mip.
        let lod = u32::from(crate::MOBILE);
        let start = (lod * YARD_W * YARD_H * 4) as usize;
        upload(
            "Launch Bay",
            YARD_W >> lod,
            YARD_H >> lod,
            LEVELS - lod,
            &pixels[start..],
        )
    };
    let linear = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Lettering"),
        min_filter: wgpu::FilterMode::Linear,
        mag_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let backdrop = puzzle.texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Scrapyard"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&skyline),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(&backdrop),
            },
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
    // The first two texture rows are standard cargo. Leave all special
    // finishes on the same painted objects, including their broken edges.
    pub(super) fn cargo_set(&mut self, first: usize, bay: usize) {
        if !(2..=10).contains(&bay) {
            return;
        }
        let row = THEMES_Y + (bay as u32 - 2) * 2 * TEXELS;
        for q in &mut self.0[first..] {
            if matches!(q.style[0], 5. | 11.) && q.glyph[0] >> 16 < 2 * TEXELS {
                q.style[3] += (row << 4) as f32;
            }
        }
    }

    pub(super) fn yard_skyline(&mut self) {
        self.shape([640., 376., 1280., 550.], WHITE, 14.);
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

    pub(super) fn special(&mut self, x: f32, y: f32, size: f32, angle: f32, finish: u8) {
        // Reuse a material-bearing corner for the tiny, bulk and standing-wall cells.
        let [u, v] = [
            TEXELS,
            (u32::from(finish) * 2 + 1) * TEXELS + CARGO_HEIGHT / 2,
        ];
        self.sprite([x, y, size, size], [u, v, TEXELS, TEXELS], angle);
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
                self.special(pos[0] + x * size, pos[1] + y * size, size, 0., finish);
            }
        }
    }

    pub(super) fn cargo(&mut self, b: &Block) {
        match b.item {
            Item::Scrap(id) => self.tile(b.x, b.y, CELL, id, b.angle),
            Item::Special { finish, cuts } => {
                self.special(b.x, b.y, CELL, b.angle, finish);
                self.0.last_mut().unwrap().style[3] = f32::from(cuts);
            }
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
    crate::sim::cut_faces(&cells(shape), cell, linked, 0)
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
fn each_finish_keeps_its_ink_and_extends_the_tv_highlight_one_texel_inward() {
    let pixels = sheet().as_chunks::<4>().0;
    for finish in 0..crate::model::FINISHES.len() as u32 {
        let i = ((2 * TEXELS * finish + TEXELS) * WIDTH) as usize;
        assert_eq!(pixels[i..i + 3], [[9, 9, 28, 255]; 3]);
        assert_eq!(pixels[i + 7], pixels[i + 6]);
        assert_ne!(pixels[i + 8], pixels[i + 7]);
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

#[test]
fn launch_bay_keeps_the_sky_open_and_the_crane_edges_translucent() {
    let data = launch_bay();
    // The lights must land on the painted crane and stack, using the same
    // crop the GPU sees. A transparent pixel here means a floating lamp.
    let mut b = Batch::default();
    b.yard_skyline();
    let [cx, cy, w, h] = b.0[0].rect;
    b.song_lights(
        1,
        super::Beat {
            available: true,
            ..Default::default()
        },
    );
    let alpha = |x: f32, y: f32| {
        let u = ((0.5 + (x - cx) / w) * YARD_W as f32) as usize;
        let v = ((0.5 + (y - cy) / h) * YARD_H as f32) as usize;
        data[(v * YARD_W as usize + u) * 4 + 3]
    };
    let mut mounted = 0;
    for shape in &b.0 {
        let [x, y, width, height] = shape.rect;
        if [width, height] == [75., 44.] {
            assert_eq!(alpha(x, y - 5.), 0, "vent must open into the sky");
        } else if [width, height] != [6., 4.] {
            continue;
        }
        assert!(alpha(x, y) > 128, "light over empty sky at {x}, {y}");
        mounted += 1;
    }
    assert_eq!(mounted, 5);

    let mut offset = 0;
    for level in 0..LEVELS {
        let (width, height) = ((YARD_W >> level) as usize, (YARD_H >> level) as usize);
        let end = offset + width * height * 4;
        let px = data[offset..end].as_chunks::<4>().0;
        assert!(px[..width * (height / 15)].iter().all(|p| p[3] == 0));
        let mut partial = 0;
        for row in px.chunks_exact(width).take(height / 2) {
            for &[r, g, b, a] in &row[..width / 3] {
                if (1..255).contains(&a) {
                    assert!(
                        g <= r.max(b).saturating_add(10),
                        "green spill at mip {level}"
                    );
                    partial += 1;
                }
            }
        }
        assert!(partial > width / 2, "lost the cable edges at mip {level}");
        offset = end;
    }
    assert_eq!(offset, data.len());
}

// The machinery has crisp opaque contours.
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
fn only_standard_cargo_changes_with_the_bay_on_the_belt_ghost_pile_and_fragments() {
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
                    assert_eq!(q.style[3] as u32 >> 4, if finish == 0 { row } else { 0 });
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

#[test]
fn each_bird_pose_is_distinct_and_has_a_clear_margin() {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    let pixels = sheet();
    for frame in 0..plumes::FRAMES {
        let [x, row] = plumes::origin(frame);
        let y = FLIGHT_Y + row;
        let mut silhouette = Vec::new();
        for v in 0..plumes::H {
            for u in 0..plumes::W {
                let p = (((y + v) * WIDTH + x + u) * 4) as usize;
                let a = pixels[p + 3];
                if a > 0 {
                    assert!(
                        (4..plumes::W - 4).contains(&u) && (4..plumes::H - 4).contains(&v),
                        "clipped frame {frame} at {u},{v}"
                    );
                    silhouette.push((u, v));
                }
            }
        }
        assert!(
            silhouette.len() > 5000 && seen.insert(silhouette),
            "empty or repeated frame {frame}"
        );
    }
}

// Each real joint has two complementary contours, even in the small
// previews. Inspect the delivered pixels, including the generated mips.
#[test]
fn both_sides_of_a_tear_interlock_at_every_scale() {
    let rgba = with_mips(sheet().to_vec());
    let mut offset = 0;
    for level in 0..LEVELS {
        let stride = WIDTH >> level;
        let h = HEIGHT >> level;
        let depth = TEAR_DEPTH >> level;
        let n = TEXELS >> level;
        for k in 0..WIDTH / TEXELS {
            let mut min = depth * 255;
            let mut max = 0;
            for i in 0..n {
                let cut = |side| -> u32 {
                    (0..depth)
                        .map(|j| {
                            let x = k * n + i;
                            let y = h - (2u32 - side) * depth + j;
                            255 - u32::from(rgba[offset + ((y * stride + x) * 4 + 3) as usize])
                        })
                        .sum()
                };
                let a = cut(0u32);
                let b = cut(1u32);
                assert!(
                    a > 0 && b > 0,
                    "mip {level}, tear {k}, sample {i} still has a flush face ({a}, {b})"
                );
                assert!(
                    (a + b).abs_diff((12 * 255) >> level) < 12,
                    "mip {level}, tear {k}, sample {i} has a gap of {a}+{b}"
                );
                min = min.min(a);
                max = max.max(a);
            }
            assert!(
                // The finer original teeth still vary at the smallest mip.
                max - min >= ((6 * 255) >> level),
                "straight edge at mip {level}, tear {k}"
            );
        }
        offset += (stride * h * 4) as usize;
    }
}

#[test]
fn cutting_any_joint_only_opens_the_two_opposing_faces() {
    let mut count = 0;
    for shape in 0..7 {
        let points = cells(shape).map(|v| v.map(|x| x * CELL));
        for (a, b) in crate::sim::seams(&points) {
            let from = exposed(shape, a as u8, !(1 << b));
            let to = exposed(shape, b as u8, !(1 << a));
            assert!(matches!((from, to), (1, 2) | (2, 1) | (4, 8) | (8, 4)));
            for i in 0..4 {
                assert_eq!(exposed(shape, i, 0xf), 0);
            }
            count += 1;
        }
    }
    assert_eq!(count, 22);
}

#[test]
fn every_broken_size_draws_its_exposed_edges_after_a_turn() {
    use crate::campaign::Bay;
    use crate::sim::Sim;
    for size in [2, 4, 5] {
        for shape in 0..7 {
            for turn in 0..4 {
                let mut bay = Bay::default();
                bay.level.piece_size = size;
                bay.level.piece_sequence = Some(vec![shape]);
                bay.level.bond_breaker_charges = 1;
                let mut sim = Sim::for_bay(&bay);
                for _ in 0..turn {
                    sim.rotate();
                }
                sim.fire().unwrap();
                sim.bond().unwrap();
                let scene = sim.scene();
                assert_eq!(scene.blocks.len(), size as usize);
                for block in &scene.blocks {
                    let mut batch = Batch::default();
                    batch.cargo(block);
                    let q = batch.0[0];
                    let mut expected = 0;
                    // The block's physical neighbors before it moves away
                    // identify which sides of the emitted sprite must tear.
                    for neighbor in &scene.blocks {
                        let dx = neighbor.x - block.x;
                        let dy = neighbor.y - block.y;
                        let u = (dx * q.style[1] + dy * q.style[2]) / CELL;
                        let v = (dy * q.style[1] - dx * q.style[2]) / CELL;
                        expected |= match (u.round() as i32, v.round() as i32) {
                            (-1, 0) => 1,
                            (1, 0) => 2,
                            (0, -1) => 4,
                            (0, 1) => 8,
                            _ => 0,
                        };
                    }
                    assert_ne!(expected, 0);
                    assert_eq!(
                        q.style[3] as u32 & 15,
                        expected,
                        "size {size} shape {shape} turn {turn}"
                    );
                }
            }
        }
    }
}
