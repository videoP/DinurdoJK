//! The tornado of a `misc_sailing_waterspout`: what the renderer needs of it, its proportions, and the noise its
//! funnel is made of. No GPU here: `renderer::tornado` draws a `TornadoFrame`.
//!
//! The funnel's shape and motion (`web/common.js`, `web/volume.js`, `tools/timeline.py`) and the noise
//! (`tools/gen_noise.py`) are ported from "Tornado (three.js)". Copyright (c) 2026 crossps. MIT License.
use crate::ocean::OCEAN_UNITS_PER_METER;
use glam::Vec3;
use std::sync::Arc;

/// The original funnel, metres: from the ground to its lean's end under the cloud base, and its waist's radius.
pub const FILM_HEIGHT: f32 = 560.0;
pub const FILM_WAIST: f32 = 80.6;
/// Radians and metres per second at the original's size.
pub const SPIN: f64 = 0.5;
pub const RISE: f64 = 22.0;

/// Up to the cloud base as designed here, the original's metres: its foot and cloud, and a longer column between them.
/// So high that it still goes up where players fly.
pub const HEIGHT: f32 = 2400.0;
/// Its metres against the original's at the same authored height.
pub const SCALE: f32 = 1.3;

/// Discrete stops on the 0..1 tornado quality slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TornadoQuality(u8);

impl TornadoQuality {
    pub const OFF: Self = Self(0);
    pub const REALTIME: Self = Self(5);

    pub fn from_value(value: f32) -> Self {
        Self((value.clamp(0.0, 1.0) * 5.0).round() as u8)
    }

    pub fn value(self) -> f32 { f32::from(self.0) / 5.0 }

    /// Completed storm and cloud bakes per game second.
    pub fn bake_hz(self) -> Option<u8> {
        match self.0 {
            1..=4 => Some(1 << self.0),
            _ => None,
        }
    }
}

impl Default for TornadoQuality {
    fn default() -> Self { Self(2) } // 4 Hz
}

/// How it is shaped, `r_tornadoWidth` and so on: all but `taper` and `fade` against its design.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TornadoLook {
    pub width: f32,
    pub height: f32,
    /// How much narrower the foot is than the top, 0 as wide .. 1 a point.
    pub taper: f32,
    /// How far it opens where it meets the cloud.
    pub flare: f32,
    /// Side to side on the way up, and how far apart those bends are.
    pub bend: f32,
    pub bend_length: f32,
    /// How far the top drifts about, the column trailing behind.
    pub wander: f32,
    pub bulge: f32,
    pub dust: f32,
    /// How gradually its cloud ends in the sky, 0..1.
    pub fade: f32,
    /// Spread of the cloud around its top.
    pub cloud: f32,
    pub speed: f32,
    /// Of the smoke that whirls over the ground into its foot, and of the pieces it carries round.
    pub smoke: f32,
    pub smoke_width: f32,
    pub smoke_height: f32,
    pub debris: f32,
}
impl Default for TornadoLook {
    fn default() -> Self {
        Self { width: 1.0, height: 1.0, taper: 0.75, flare: 1.0, bend: 1.0, bend_length: 1.0, wander: 1.0, bulge: 1.0,
            dust: 1.0, fade: 0.5, cloud: 1.0, speed: 1.0, smoke: 1.0, smoke_width: 1.0,
            smoke_height: 1.0, debris: 1.0 }
    }
}
impl TornadoLook {
    /// The original's metres its column is longer than the original's.
    pub fn column(&self) -> f32 { HEIGHT * self.height - FILM_HEIGHT }
}

/// The ground around a tornado's foot, for the storm to stand on.
#[derive(Clone, Debug, PartialEq)]
pub struct TornadoGround {
    /// The middle in the renderer's frame, x and z.
    pub center: [f32; 2],
    /// Map units between two heights.
    pub cell: f32,
    /// The renderer's height `heights` count from.
    pub base: f32,
    /// `GROUND_SIDE` squared, rows along x.
    pub heights: Vec<f32>,
}
pub const GROUND_SIDE: usize = 33;

#[derive(Clone, Debug, PartialEq)]
pub struct TornadoFrame {
    /// The funnel's foot in the renderer's frame, map units.
    pub origin: Vec3,
    /// From there to the cloud base, map units.
    pub height: f32,
    /// Radius of the strongest wind: the funnel's waist, map units.
    pub core_radius: f32,
    /// 0..1, formed from the cloud down.
    pub intensity: f32,
    /// 1 counter-clockwise from above, -1 clockwise.
    pub direction: f32,
    pub seed: u32,
    /// Tint of the cloud.
    pub color: Vec3,
    /// 0 land, where the skirt is earth, 1 water, where it is spray.
    pub over_water: f32,
    /// The game's clock, seconds.
    pub time: f64,
    pub ground: Option<Arc<TornadoGround>>,
    /// Height of the water it stands in or near, in the renderer's frame.
    pub water: Option<f32>,
    pub look: TornadoLook,
    pub quality: TornadoQuality,
}

impl TornadoFrame {
    /// Map units in one of the original's metres.
    pub fn units(&self) -> f32 { (self.height / FILM_HEIGHT * SCALE).max(0.1) }
    /// Its width against the original's at this height (`uRs`): on land the original's own, a waterspout's by its
    /// core radius.
    pub fn girth(&self) -> f32 {
        let authored = (self.core_radius / self.units() / FILM_WAIST).clamp(0.2, 1.3);
        1.0 + (authored - 1.0) * self.over_water
    }
    /// How far the smoke at its foot reaches on land and how high, the original's metres.
    pub fn smoke_size(&self) -> [f32; 2] {
        let foot = 200.0 * self.look.width * (1.0 - self.look.taper).max(0.04) * self.girth();
        let reach = (3.0 * foot + 44.0).min(525.0);
        // Above 300 the ground no longer lifts it.
        [reach * self.look.smoke_width, ((reach * 0.67).min(204.0) * self.look.smoke_height).min(300.0)]
    }
    /// A smaller storm turns faster, as the square root of its size.
    pub fn speed(&self) -> f64 { f64::from(OCEAN_UNITS_PER_METER / self.units()).sqrt().clamp(0.3, 6.0) * f64::from(self.look.speed) }
}

pub const NOISE_SIZE: usize = 128;

fn cell_hash(i: i32, j: i32, k: i32, s: u32) -> u32 {
    let mut h = (i as u32).wrapping_mul(374_761_393).wrapping_add((j as u32).wrapping_mul(668_265_263))
        .wrapping_add((k as u32).wrapping_mul(1_442_695_041)).wrapping_add(s.wrapping_mul(951_274_213));
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn gradient(h: u32, x: f32, y: f32, z: f32) -> f32 {
    match h % 12 {
        0 => x + y, 1 => -x + y, 2 => x - y, 3 => -x - y,
        4 => x + z, 5 => -x + z, 6 => x - z, 7 => -x - z,
        8 => y + z, 9 => -y + z, 10 => y - z, _ => -y - z,
    }
}

fn perlin(at: [f32; 3], period: i32, seed: u32) -> f32 {
    let cell = at.map(|v| v.floor() as i32);
    let f: [f32; 3] = std::array::from_fn(|i| at[i] - cell[i] as f32);
    let ease = f.map(|v| v * v * v * (v * (v * 6.0 - 15.0) + 10.0));
    let mut sum = 0.0;
    for corner in 0..8 {
        let step: [i32; 3] = [corner >> 2 & 1, corner >> 1 & 1, corner & 1];
        let c: [i32; 3] = std::array::from_fn(|i| (cell[i] + step[i]).rem_euclid(period));
        let weight: f32 = (0..3).map(|i| if step[i] == 1 { ease[i] } else { 1.0 - ease[i] }).product();
        sum += weight * gradient(cell_hash(c[0], c[1], c[2], seed), f[0] - step[0] as f32, f[1] - step[1] as f32, f[2] - step[2] as f32);
    }
    sum
}

fn worley(at: [f32; 3], period: i32, seed: u32) -> f32 {
    let cell = at.map(|v| v.floor() as i32);
    let mut best = 9.0f32;
    for a in -1..2 {
        for b in -1..2 {
            for c in -1..2 {
                let n = [cell[0] + a, cell[1] + b, cell[2] + c];
                let h = cell_hash(n[0].rem_euclid(period), n[1].rem_euclid(period), n[2].rem_euclid(period), seed);
                let d: f32 = (0..3).map(|i| {
                    let point = n[i] as f32 + (h >> (10 * i) & 1023) as f32 / 1024.0;
                    (point - at[i]).powi(2)
                }).sum();
                best = best.min(d);
            }
        }
    }
    best.sqrt().min(1.0)
}

fn noise_texel(at: [f32; 3]) -> [f32; 4] {
    let octaves = |count: u32, base: i32, fall: f32, seed: u32| {
        let (mut sum, mut amplitude, mut f) = (0.0, 0.5, base);
        for o in 0..count {
            sum += amplitude * perlin(at.map(|v| v * f as f32), f, seed + o);
            amplitude *= fall;
            f *= 2;
        }
        sum
    };
    let cells = |f: i32, seed: u32| 1.0 - worley(at.map(|v| v * f as f32), f, seed);
    let (w4, w8, w16, w32) = (cells(4, 11), cells(8, 12), cells(16, 13), cells(32, 14));
    let wide = w4 * 0.625 + w8 * 0.25 + w16 * 0.125;
    let billow = (octaves(4, 4, 0.55, 1) * 1.1 + 0.5).clamp(0.0, 1.0);
    [
        ((billow - (1.0 - wide) * 0.55) / 0.62 * 0.8 + 0.05).clamp(0.0, 1.0),
        w8 * 0.625 + w16 * 0.25 + w32 * 0.125,
        (octaves(3, 8, 0.6, 31) * 1.25 + 0.5).clamp(0.0, 1.0),
        wide,
    ]
}

/// Each channel fills 0..1 but for its outermost 0.4%. As bytes.
fn stretched(texels: &[[f32; 4]]) -> Vec<u8> {
    let range: [(f32, f32); 4] = std::array::from_fn(|channel| {
        let mut values: Vec<f32> = texels.iter().map(|texel| texel[channel]).collect();
        let cut = (values.len() as f64 * 0.004) as usize;
        let low = *values.select_nth_unstable_by(cut, f32::total_cmp).1;
        let last = values.len() - 1 - cut;
        (low, *values.select_nth_unstable_by(last, f32::total_cmp).1)
    });
    texels.iter().flat_map(|texel| {
        std::array::from_fn::<u8, 4, _>(|c| {
            let (low, high) = range[c];
            (((texel[c] - low) / (high - low).max(1e-6)).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
        })
    }).collect()
}

/// `count` texels of `texel`, on a few threads.
fn fill(count: usize, texel: impl Fn(usize) -> [f32; 4] + Sync) -> Vec<[f32; 4]> {
    let mut texels = vec![[0.0f32; 4]; count];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    let per_thread = count.div_ceil(threads);
    let texel = &texel;
    std::thread::scope(|scope| {
        for (part, slab) in texels.chunks_mut(per_thread).enumerate() {
            scope.spawn(move || {
                for (i, out) in slab.iter_mut().enumerate() { *out = texel(i + part * per_thread); }
            });
        }
    });
    texels
}

/// A tiling square, or cube, of `size` with its mip levels.
fn with_mips(first: Vec<u8>, mut size: usize, volume: bool) -> Vec<Vec<u8>> {
    let mut levels = vec![first];
    let corners = if volume { 8 } else { 4 };
    while size > 1 {
        let (fine, half) = (levels.last().expect("the first level"), size / 2);
        let layers = if volume { half } else { 1 };
        let mut level = Vec::with_capacity(half * half * layers * 4);
        for z in 0..layers {
            for y in 0..half {
                for x in 0..half {
                    for c in 0..4 {
                        let sum: u32 = (0..corners).map(|k| {
                            let (x, y, z) = (2 * x + (k & 1), 2 * y + (k >> 1 & 1), 2 * z + (k >> 2));
                            u32::from(fine[((z * size + y) * size + x) * 4 + c])
                        }).sum();
                        level.push(((sum + corners as u32 / 2) / corners as u32) as u8);
                    }
                }
            }
        }
        levels.push(level);
        size = half;
    }
    levels
}

/// The tiling volume `n3.bin` of the original with its mip levels, RGBA8. Half a second or so on a worker thread.
pub fn noise_volume() -> Vec<Vec<u8>> {
    const N: usize = NOISE_SIZE;
    let texels = fill(N * N * N, |i| noise_texel([i % N, i / N % N, i / (N * N)].map(|v| v as f32 / N as f32)));
    with_mips(stretched(&texels), N, true)
}

pub const PLANE_SIZE: usize = 1024;

/// `plane` of the original: two billows, the rounded cells of hanging pouches, and grain.
fn plane_texel(x: f32, y: f32) -> [f32; 4] {
    let octaves = |count: u32, base: i32, fall: f32, z: f32, seed: u32| {
        let (mut sum, mut amplitude, mut f) = (0.0, 0.5, base);
        for o in 0..count {
            sum += amplitude * perlin([x * f as f32, y * f as f32, z], f, seed + o);
            amplitude *= fall;
            f *= 2;
        }
        sum
    };
    const CELLS: i32 = 16;
    let at = [x * CELLS as f32, y * CELLS as f32];
    let cell = at.map(|v| v.floor() as i32);
    let mut best = 9.0f32;
    for u in -1..2 {
        for v in -1..2 {
            let h = cell_hash((cell[0] + u).rem_euclid(CELLS), (cell[1] + v).rem_euclid(CELLS), 3, 77);
            let part = |shift: u32| (h >> shift & 1023) as f32 / 1024.0;
            let dx = (cell[0] + u) as f32 + 0.15 + 0.7 * part(0) - at[0];
            let dy = (cell[1] + v) as f32 + 0.15 + 0.7 * part(10) - at[1];
            best = best.min(dx.hypot(dy) / (0.55 + 0.45 * part(20)));
        }
    }
    [
        (octaves(6, 8, 0.55, 0.37, 41) * 1.15 + 0.5).clamp(0.0, 1.0),
        (octaves(5, 16, 0.62, 0.61, 57) * 1.05 + 0.5).clamp(0.0, 1.0),
        (1.0 - best * best).max(0.0).sqrt(),
        (octaves(3, 64, 0.6, 0.13, 91) * 1.2 + 0.5).clamp(0.0, 1.0),
    ]
}

/// The tiling plane `n2.bin` of the original with its mip levels, RGBA8.
pub fn noise_plane() -> Vec<Vec<u8>> {
    const N: usize = PLANE_SIZE;
    let texels = fill(N * N, |i| plane_texel((i % N) as f32 / N as f32, (i / N) as f32 / N as f32));
    // The grain is stretched, the pouches are not.
    let mut first = stretched(&texels);
    for (bytes, texel) in first.chunks_exact_mut(4).zip(&texels) { bytes[2] = (texel[2] * 255.0 + 0.5) as u8; }
    with_mips(first, N, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_size_keeps_the_original_proportions_and_pace() {
        let frame = TornadoFrame { origin: Vec3::ZERO, height: FILM_HEIGHT / SCALE * OCEAN_UNITS_PER_METER,
            core_radius: FILM_WAIST * OCEAN_UNITS_PER_METER, intensity: 1.0, direction: 1.0, seed: 1, color: Vec3::ONE,
            over_water: 0.0, time: 0.0, ground: None, water: None, look: Default::default(), quality: Default::default() };
        assert!((frame.girth() - 1.0).abs() < 1e-4 && (frame.speed() - 1.0).abs() < 1e-4);
        assert_eq!(TornadoFrame { core_radius: 260.0, ..frame.clone() }.girth(), 1.0);
        let small = TornadoFrame { height: 6000.0, core_radius: 260.0, over_water: 1.0, ..frame };
        assert!((0.22..0.24).contains(&small.girth()) && small.speed() > 1.5);
    }

    #[test]
    fn the_noise_tiles() {
        for f in [4, 8] {
            let (a, b) = ([0.0, 1.3, 2.7], [f as f32, 1.3, 2.7]);
            assert!((perlin(a, f, 1) - perlin(b, f, 1)).abs() < 1e-5 && (worley(a, f, 11) - worley(b, f, 11)).abs() < 1e-5);
        }
    }
}
