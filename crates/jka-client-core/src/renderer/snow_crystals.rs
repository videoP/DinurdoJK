//! Up close, snow is a heap of ice plates, needles and broken star arms. wobble-fx's crystals.mjs (MIT,
//! `deep_snow/LICENSE-wobble-fx.txt`) drops thousands of them onto a small tile and photographs it from above. Here the
//! CPU takes the picture, once: which way every face points (x, z) and how high it lies, with its smaller copies.
use super::Vec3;
use glam::{EulerRot, Mat3, Vec2};

const CELLS: usize = 1024;
/// Under them all lies older snow.
const FLOOR: [f32; 3] = [0.0, 0.0, 0.3];

/// random.mjs: mulberry32 by Tommy Ettinger (public domain).
struct Random(u32);
impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (f64::from(t ^ (t >> 14)) / 4_294_967_296.0) as f32
    }
}

type Face = [Vec3; 3];
fn fan(points: &[Vec3]) -> impl Iterator<Item = Face> + '_ { (1..points.len() - 1).map(|i| [points[0], points[i], points[i + 1]]) }

/// A six-sided column along y.
fn column(top: f32, bottom: f32, height: f32) -> Vec<Face> {
    let ring = |radius: f32, y: f32| -> Vec<Vec3> {
        (0..6).map(|i| { let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos(); Vec3::new(radius * sin, y, radius * cos) }).collect()
    };
    let (high, low) = (ring(top, height * 0.5), ring(bottom, -height * 0.5));
    let mut faces: Vec<Face> = fan(&high).chain(fan(&low)).collect();
    for i in 0..6 { let j = (i + 1) % 6; faces.extend(fan(&[high[i], low[i], low[j], high[j]])); }
    faces
}

/// Six arms, each with two pairs of side branches.
fn star() -> Vec<Face> {
    let mut faces = Vec::new();
    let mut bar = |a: Vec2, b: Vec2, wide: f32| {
        let side = (b - a).normalize().perp() * wide;
        faces.push([a + side, a - side, b].map(|p| Vec3::new(p.x, 0.0, p.y)));
    };
    let third = std::f32::consts::FRAC_PI_3;
    for arm in 0..6 {
        let angle = arm as f32 * third;
        let way = Vec2::from_angle(angle);
        bar(Vec2::ZERO, way, 0.13);
        for (along, long) in [(0.45, 0.38), (0.7, 0.24)] {
            for side in [-1.0, 1.0] { bar(way * along, way * along + Vec2::from_angle(angle + side * third) * long, 0.07); }
        }
    }
    faces
}

fn lump() -> Vec<Face> {
    let t = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let corners = [(-1.0, t, 0.0), (1.0, t, 0.0), (-1.0, -t, 0.0), (1.0, -t, 0.0), (0.0, -1.0, t), (0.0, 1.0, t), (0.0, -1.0, -t), (0.0, 1.0, -t),
        (t, 0.0, -1.0), (t, 0.0, 1.0), (-t, 0.0, -1.0), (-t, 0.0, 1.0)].map(|(x, y, z)| Vec3::new(x, y, z).normalize());
    [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2],
        [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]].map(|face| face.map(|i| corners[i])).to_vec()
}

/// One face into the picture, over whatever lies lower. Its second axis runs against z, as the camera looks down.
fn draw(tile: &mut [[f32; 3]], heights: &mut [f32], face: Face) {
    let normal = (face[1] - face[0]).cross(face[2] - face[0]).normalize_or_zero();
    let normal = if normal.y < 0.0 { -normal } else { normal };
    let p = face.map(|p| Vec2::new(p.x + 0.5, 0.5 - p.z) * CELLS as f32);
    let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
    if area.abs() < 1e-9 { return; }
    let (low, high) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
    let first = |v: f32| (v - 0.5).ceil().max(0.0) as usize;
    let last = |v: f32| ((v - 0.5).floor() + 1.0).clamp(0.0, CELLS as f32) as usize;
    for y in first(low.y)..last(high.y) {
        for x in first(low.x)..last(high.x) {
            let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - p[0];
            let (v, w) = (d.perp_dot(p[2] - p[0]) / area, (p[1] - p[0]).perp_dot(d) / area);
            if v < 0.0 || w < 0.0 || v + w > 1.0 { continue; }
            let height = face[0].y + (face[1].y - face[0].y) * v + (face[2].y - face[0].y) * w;
            let at = y * CELLS + x;
            if height > heights[at] {
                heights[at] = height;
                tile[at] = [normal.x, normal.z, (height * 16.0 + 0.5).clamp(0.0, 1.0)];
            }
        }
    }
}

fn picture() -> Vec<[f32; 3]> {
    let mut random = Random(7);
    let (mut tile, mut heights) = (vec![FLOOR; CELLS * CELLS], vec![f32::MIN; CELLS * CELLS]);
    let needle = column(0.13, 0.10, 2.0).iter().map(|face| face.map(|p| Vec3::new(-p.y, p.x, p.z))).collect();
    for (shape, count, small, large) in [(column(1.0, 1.0, 0.16), 2600, 0.0036, 0.0100), (star(), 1900, 0.0055, 0.0130), (needle, 2400, 0.0040, 0.0100),
        (lump(), 5200, 0.0016, 0.0042)] {
        for _ in 0..count {
            let (x, z, y) = (random.next() - 0.5, random.next() - 0.5, (random.next() - 0.5) * 0.022);
            let scale = small + (large - small) * random.next().powf(2.2);
            // Flakes settle roughly flat, but every one at its own tilt.
            let (a, b, c) = ((random.next() - 0.5) * 2.1, random.next() * 6.283, (random.next() - 0.5) * 2.1);
            let turn = Mat3::from_euler(EulerRot::YXZ, b, a, c) * scale;
            // Whatever hangs over an edge comes in on the other side, so the tile repeats cleanly.
            for dx in [0.0, if x > 0.0 { -1.0 } else { 1.0 }] {
                for dz in [0.0, if z > 0.0 { -1.0 } else { 1.0 }] {
                    let at = Vec3::new(x + dx, y, z + dz);
                    if at.x.abs().max(at.z.abs()) > 0.52 { continue; }
                    for face in &shape { draw(&mut tile, &mut heights, face.map(|p| turn * p + at)); }
                }
            }
            random.next(); // skipping one keeps the pile that was picked by eye
        }
    }
    tile
}

pub(super) fn crystals(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    use wgpu::util::DeviceExt;
    let mut level = picture();
    let mut bytes: Vec<i8> = Vec::with_capacity(CELLS * CELLS * 16 / 3);
    let mut side = CELLS;
    loop {
        let store = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8;
        bytes.extend(level.iter().flat_map(|&[x, z, height]| [store(x), store(z), store(height), 127]));
        if side == 1 { break; }
        side /= 2;
        level = (0..side * side).map(|i| {
            let at = (i / side * 2) * side * 2 + i % side * 2;
            let four = [at, at + 1, at + side * 2, at + side * 2 + 1].map(|i| level[i]);
            std::array::from_fn(|c| four.iter().map(|texel| texel[c]).sum::<f32>() * 0.25)
        }).collect();
    }
    device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
        label: Some("Snow crystals"), size: wgpu::Extent3d { width: CELLS as u32, height: CELLS as u32, depth_or_array_layers: 1 },
        mip_level_count: CELLS.ilog2() + 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Snorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
    }, wgpu::util::TextureDataOrder::MipMajor, bytemuck::cast_slice(&bytes)).create_view(&Default::default())
}
