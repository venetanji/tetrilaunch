use super::{Batch, GOLD, NAVY, WHITE};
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
    rgba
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
                height: 456,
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
        let id = u32::from(item);
        self.sprite(
            [x, y, size, size],
            [24 * (id % 4), 360 + 24 * (id / 4), 24, 24],
            angle,
        );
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
        let points = crate::sim::offsets(shape, rotation)
            .map(|[x, y]| [pos[0] + x * size / 40., pos[1] + y * size / 40.]);
        for ([x, y], item) in points.into_iter().zip(items) {
            self.tile(x, y, size, item, 0.);
        }
        self.clamps(&points, size);
    }

    // Brass straps span shared edges only. A diagonal gap never gets a tie.
    pub(super) fn clamps(&mut self, points: &[[f32; 2]; 4], size: f32) {
        for (i, &[x, y]) in points.iter().enumerate() {
            for &[u, v] in &points[..i] {
                let (dx, dy) = (u - x, v - y);
                if dx * dx + dy * dy > 1.3 * size * size {
                    continue;
                }
                let mid = [(x + u) * 0.5, (y + v) * 0.5];
                let a = [mid[0] - dx * 0.19, mid[1] - dy * 0.19];
                let b = [mid[0] + dx * 0.19, mid[1] + dy * 0.19];
                self.rod(a, b, size * 0.21, NAVY);
                self.rod(a, b, size * 0.12, GOLD);
                self.rect(mid[0], mid[1], size * 0.08, size * 0.08, WHITE);
            }
        }
    }
}

#[test]
fn four_loads_per_shape_cover_the_sheet_and_survive_rotation() {
    let pixels = decode();
    for shape in 0..7 {
        let mut seen = std::collections::HashSet::new();
        for serial in 0..4 {
            let mut b = Batch::default();
            let items = crate::model::shipment(shape, serial);
            for id in items {
                assert!(id < 16 && seen.insert(id));
                let x = 24 * (id % 4) as usize;
                let y = 360 + 24 * (id / 4) as usize;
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
                assert_eq!(b.0.len(), 4 + 3 * joins);
            }
        }
    }
}

// The source sheets had white backdrops. Downsampling can leave pale opaque
// texels along transparent edges, especially on cables against the night sky.
#[test]
fn cutouts_keep_dark_ink_along_transparency() {
    let pixels = decode();
    let rgba = pixels.as_chunks::<4>().0;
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
