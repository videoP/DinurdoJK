//! Blurred map-wide volume of how much of the air is open to the sky, for snow and
//! sand haze. Looking the roof up at a few points along a view ray draws the
//! outline of every skylight bar and roof edge into the haze; averaging whole
//! stretches of air does not. Built once per map from the weather field.
use super::cpu_field::exposure_from_cover;
use super::rain::WEATHER_NO_SURFACE_HEIGHT;
use super::CpuField;

/// Weather field texels per cell side (8 units each on all but the largest maps).
const FIELD_TEXELS: usize = 8;
/// Every axis is a multiple of 16, so the five mips line up exactly.
const MIPS: u32 = 5;
const ALIGN: usize = 1 << (MIPS - 1);
/// At most 128 x 128 x 128 bytes plus mips (2.3 MB).
const MAX_SLICES: usize = 128;
const MIN_SLICE_UNITS: f32 = 32.0;
/// Coarser slices would let haze through the roof of a low room. A map taller than
/// this many of them keeps the heights where most of its roofs and floors are.
const MAX_SLICE_UNITS: f32 = 64.0;

pub struct OpenSkyVolume {
    /// Render-space corner, and inverse size.
    pub min: [f32; 3],
    pub inv_size: [f32; 3],
    /// Mean cell side, map units.
    pub cell: f32,
    size: [usize; 3],
    /// R8 open fraction, mip after mip; x, then z, then y.
    texels: Vec<u8>,
}

impl OpenSkyVolume {
    /// `None` when no part of the map has a roof.
    pub fn build(field: &CpuField) -> Option<Self> {
        let info = field.info();
        let (width, height) = (info.width as usize, info.height as usize);
        let covered = |top: &f32| *top > WEATHER_NO_SURFACE_HEIGHT + 1.0 && top.is_finite();
        let mut tops: Vec<f32> = field.cover_heights().filter(covered).collect();
        tops.sort_unstable_by(f32::total_cmp);
        let (low, high) = busiest_range(&tops, MAX_SLICE_UNITS * (MAX_SLICES - 4) as f32)?;
        drop(tops);
        let step = [1.0 / (info.inv_extent_xz[0] * info.width as f32), 1.0 / (info.inv_extent_xz[1] * info.height as f32)];
        // The lowest slice is below these covers, the highest above them.
        let (bottom, reach) = (low - 2.0 * MIN_SLICE_UNITS, high - low + 4.0 * MIN_SLICE_UNITS);
        let slices = ((reach / MIN_SLICE_UNITS).ceil() as usize).next_multiple_of(ALIGN).min(MAX_SLICES);
        let slice = (reach / slices as f32).max(MIN_SLICE_UNITS);
        let nx = width.div_ceil(FIELD_TEXELS).next_multiple_of(ALIGN);
        let nz = height.div_ceil(FIELD_TEXELS).next_multiple_of(ALIGN);

        // Open air per cell and slice, in texels. A cover only shades the slices
        // below it: `starts` marks where a texel opens and is summed upward.
        let mut starts = vec![0_u16; nx * nz * (slices + 1)];
        let mut partial = vec![0.0_f32; nx * nz * slices];
        let centre = |y: usize| bottom + (y as f32 + 0.5) * slice;
        let mut covers = field.cover_heights();
        for z in 0..height {
            for x in 0..width {
                let Some(top) = covers.next() else { continue };
                let cell = z / FIELD_TEXELS * nx + x / FIELD_TEXELS;
                if !covered(&top) {
                    starts[cell] += 1;
                    continue;
                }
                // The exposure ramp ends below the cover itself.
                let open = (((top - bottom) / slice - 0.5).ceil().max(0.0) as usize).min(slices);
                starts[open * nx * nz + cell] += 1;
                for y in (0..open).rev() {
                    let exposure = exposure_from_cover(top, centre(y));
                    if exposure <= 0.0 { break; }
                    partial[y * nx * nz + cell] += exposure;
                }
            }
        }
        let area = (FIELD_TEXELS * FIELD_TEXELS) as f32;
        let mut open = vec![0_u32; nx * nz];
        // Cells reach past the field where its size is no multiple of theirs: open.
        for (cell, open) in open.iter_mut().enumerate() {
            let side = |cell: usize, texels: usize| texels.saturating_sub(cell * FIELD_TEXELS).min(FIELD_TEXELS);
            *open = (FIELD_TEXELS * FIELD_TEXELS - side(cell % nx, width) * side(cell / nx, height)) as u32;
        }
        let mut texels = Vec::with_capacity(nx * nz * slices * 8 / 7 + 64);
        for y in 0..slices {
            for cell in 0..nx * nz {
                let i = y * nx * nz + cell;
                open[cell] += u32::from(starts[i]);
                texels.push(((open[cell] as f32 + partial[i]) / area * 255.0).round().clamp(0.0, 255.0) as u8);
            }
        }
        let mut from = 0;
        for mip in 1..MIPS {
            let [w, h, d] = [nx, nz, slices].map(|n| n >> (mip - 1));
            for i in 0..(w / 2) * (h / 2) * (d / 2) {
                let (x, z, y) = (i % (w / 2) * 2, i / (w / 2) % (h / 2) * 2, i / (w / 2) / (h / 2) * 2);
                let sum: u32 = (0..8).map(|k| {
                    u32::from(texels[from + ((y + (k >> 2)) * h + z + ((k >> 1) & 1)) * w + x + (k & 1)])
                }).sum();
                texels.push(((sum + 4) / 8) as u8);
            }
            from += w * h * d;
        }
        let cell = [step[0] * FIELD_TEXELS as f32, slice, step[1] * FIELD_TEXELS as f32];
        Some(Self {
            min: [info.min_xz[0], bottom, info.min_xz[1]],
            inv_size: [1.0 / (cell[0] * nx as f32), 1.0 / (slice * slices as f32), 1.0 / (cell[2] * nz as f32)],
            cell: (cell[0] * cell[1] * cell[2]).cbrt(),
            size: [nx, nz, slices],
            texels,
        })
    }

    /// The CPU copy is not read after `upload`.
    pub fn release_texels(&mut self) { self.texels = Vec::new(); }

    /// Texture axes: x, z, y.
    pub fn upload(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
        let extent = |mip: u32| wgpu::Extent3d {
            width: self.size[0] as u32 >> mip,
            height: self.size[1] as u32 >> mip,
            depth_or_array_layers: self.size[2] as u32 >> mip,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("JKA open sky volume"),
            size: extent(0),
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut from = 0;
        for mip in 0..MIPS {
            let size = extent(mip);
            let bytes = (size.width * size.height * size.depth_or_array_layers) as usize;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: mip, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &self.texels[from..from + bytes],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.width), rows_per_image: Some(size.height) },
                size,
            );
            from += bytes;
        }
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }
}

/// The stretch of at most `limit` units that holds the most of the sorted heights.
fn busiest_range(sorted: &[f32], limit: f32) -> Option<(f32, f32)> {
    let (mut best, mut first) = ((0, 0), 0);
    for last in 0..sorted.len() {
        while sorted[last] - sorted[first] > limit { first += 1; }
        if last + 1 - first > best.1 - best.0 { best = (first, last + 1); }
    }
    (best.1 > best.0).then(|| (sorted[best.0], sorted[best.1 - 1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::rain::WeatherOcclusionInfo;

    #[test]
    fn a_far_off_roof_does_not_stretch_the_slices() {
        assert_eq!(busiest_range(&[-20_000.0, 0.0, 10.0, 90.0, 30_000.0], 100.0), Some((0.0, 90.0)));
        assert_eq!(busiest_range(&[], 100.0), None);
    }

    #[test]
    fn a_roof_shades_the_air_below_it_and_mips_keep_the_mean() {
        // A 128 x 128 texel map at 8 units; the left half has a roof at 256.
        let info = WeatherOcclusionInfo { min_xz: [0.0; 2], inv_extent_xz: [1.0 / 1024.0; 2], width: 128, height: 128 };
        let texels = (0..128 * 128).map(|i| if i % 128 < 64 { [256.0, 0.0, 0.0, 0.0] } else { [-1.0e20, 0.0, 0.0, 0.0] }).collect();
        let volume = OpenSkyVolume::build(&CpuField::new(info, texels)).unwrap();
        let [w, h, d] = volume.size;
        assert_eq!([w, h], [16, 16]);
        let at = |x: usize, y: usize| volume.texels[(y * h + 3) * w + x];
        assert_eq!((at(2, 0), at(12, 0)), (0, 255));
        assert_eq!((at(2, d - 1), at(12, d - 1)), (255, 255));
        let mean = |t: &[u8]| t.iter().map(|&v| f32::from(v)).sum::<f32>() / t.len() as f32;
        let last = volume.texels.len() - (w * h * d >> (3 * (MIPS - 1)));
        assert!((mean(&volume.texels[..w * h * d]) - mean(&volume.texels[last..])).abs() < 1.0);
    }
}
