use super::{Batch, GOLD, IRON, NAVY, STEEL, WHITE};
use wgpu::util::DeviceExt;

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
                height: 600 + 360 * 9,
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
        serial: u32,
        rotation: u8,
        pos: [f32; 2],
        size: f32,
    ) {
        let items = crate::model::shipment(shape, serial);
        let offsets = crate::sim::offsets(shape, rotation);
        let points = offsets.map(|[x, y]| [pos[0] + x * size / 40., pos[1] + y * size / 40.]);
        for ([x, y], item) in points.into_iter().zip(items) {
            self.tile(x, y, size, item, 0.);
        }
        for (i, j) in crate::sim::seams(&offsets) {
            self.clamp([points[i], points[j]], size);
        }
    }

    // A short steel fishplate and two brass rivets turn with the seam.
    // Use plain rotated quads here so small previews get no machinery padding.
    pub(super) fn clamp(&mut self, [[x, y], [u, v]]: [[f32; 2]; 2], size: f32) {
        let (dx, dy) = (u - x, v - y);
        let len = dx.hypot(dy).max(0.01);
        let (cx, cy) = ((x + u) * 0.5, (y + v) * 0.5);
        let (c, s) = (dx / len, dy / len);
        for (w, h, color) in [(0.46, 0.20, NAVY), (0.39, 0.14, IRON), (0.30, 0.09, STEEL)] {
            self.shape([cx, cy, size * w, size * h], color, 0.).style = [0., c, s, 0.];
        }
        let pin = (size * 0.08).max(2.);
        for sign in [-1., 1.] {
            let d = size * 0.125 * sign;
            self.rect(cx + c * d, cy + s * d, pin, pin, GOLD);
        }
    }
}

#[test]
fn five_loads_per_shape_cover_the_sheet_and_survive_rotation() {
    let pixels = decode();
    for shape in 0..7 {
        let mut seen = std::collections::HashSet::new();
        for serial in 0..5 {
            let mut b = Batch::default();
            let items = crate::model::shipment(shape, serial);
            for id in items {
                assert!(id < 20 && seen.insert(id));
                let [x, y] = item_origin(id).map(|coord| coord as usize);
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
            for rot in 0..4 {
                b.0.clear();
                b.preview(shape, serial, rot, [150., 288.], 16.);
                for (face, id) in b.0.iter().take(4).zip(items) {
                    let mut pile = Batch::default();
                    pile.tile(1200., 700., 40., id, 0.8);
                    assert_eq!(face.glyph, pile.0[0].glyph);
                }
                let joins = if shape == 1 { 4 } else { 3 };
                assert_eq!(b.0.len(), 4 + 5 * joins);
            }
        }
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
    assert_eq!(pixels.len(), 640 * (456 + 3 * 48 + 360 * 9) * 4);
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
