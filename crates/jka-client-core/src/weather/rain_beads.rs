//! Repeatable wall-water slopes for r_rainSurfaceBeads 2. RG is stationary
//! and BA scrolls down the wall. Both pairs use 128 as the flat normal.
use super::cpu_field::hash12;
use wgpu::util::DeviceExt;

const SIDE: i32 = 256;

pub(crate) fn create_tile(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let mut pixels = vec![128; (SIDE * SIDE * 4) as usize];
    // One jittered drop per cell. Paint through the borders so both the head
    // and the long tail wrap without a seam in the scrolling layer.
    for (channel, columns, rows) in [(0, 10, 10), (2, 4, 1)] {
        let moving = channel == 2;
        for i in 0..columns * rows {
            let seed = i as f32 + channel as f32 * 71.0;
            let x = (i % columns) as f32 + 0.15 + 0.7 * hash12(seed, 13.0);
            let y = (i / columns) as f32 + hash12(seed, 27.0);
            let cx = (x * SIDE as f32 / columns as f32) as i32;
            let cy = (y * SIDE as f32 / rows as f32) as i32;
            let size = hash12(seed, 43.0);
            let radius = if moving { 3.2 + size } else { 1.4 + 1.7 * size };
            let tail = if moving { 74 + (size * 70.0) as i32 } else { 0 };
            for dy in -tail.max(5)..=7 {
                let height = dy as f32;
                let trail = moving && dy < -2;
                let taper = if trail { 1.0 + height / tail as f32 } else { 1.0 };
                let width = if trail { radius * (0.2 + 0.34 * taper) } else { radius };
                let bend = if moving { 3.0 * (height * 0.04).sin() } else { 0.0 };
                let v = if trail { 0.0 } else { height / radius * if moving { 0.64 } else { 1.0 } };
                for dx in -8..=8 {
                    let u = (dx as f32 - bend) / width;
                    let edge = (1.0 - (u * u + v * v).sqrt()) * width + 0.5;
                    if edge <= 0.0 { continue; }
                    let gain = 127.0 * edge.min(1.0) * taper;
                    let col = (cx + dx).rem_euclid(SIDE);
                    let row = (cy + dy).rem_euclid(SIDE);
                    let offset = ((row * SIDE + col) * 4) as usize + channel;
                    pixels[offset] = (128.0 + u * gain).round() as u8;
                    pixels[offset + 1] = (128.0 + v * gain).round() as u8;
                }
            }
        }
    }
    let size = SIDE as u32;
    let (data, levels) = crate::materials::build_mip_chain(size, size, pixels);
    device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("Rain beads and trails on walls"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &data,
    ).create_view(&wgpu::TextureViewDescriptor::default())
}
