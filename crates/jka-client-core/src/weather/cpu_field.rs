//! CPU copy of the weather field and of the puddle shape.
//!
//! The GPU decides where standing water is (`weather_surface.wgsl`); the CPU needs
//! the same answer in a few places: whether the camera is under cover (the
//! wet-weather grade fades out indoors) and whether a footstep landed in water
//! (only then does it make a splash). `puddle_at` is a line-for-line port of
//! `weather_sample_field` + `weather_puddle_shape`; keep them in step, and see the
//! reference-value tests below.

use super::rain::{WeatherOcclusionInfo, WEATHER_NO_SURFACE_HEIGHT};

pub struct CpuField {
    info: WeatherOcclusionInfo,
    texels: Vec<[f32; 4]>,
    detail: Vec<[f32; 4]>,
    spread: Vec<[f32; 4]>,
    /// `field::build_heat`; empty without hot surfaces.
    heat: Vec<[f32; 4]>,
    /// `field::build_snow_ground`; empty: the top surface is `texels` G.
    snow_ground: Vec<[f32; 3]>,
    /// Mip 1 of rain_surface_map. Two bottom/top pairs per column, highest first.
    water: Vec<[f32; 4]>,
    /// Bright spots of glow textures.
    glow: Vec<glam::Vec3>,
}

pub fn scores(t: [f32; 4]) -> [f32; 2] {
    if t[2] >= 0.0 { return [t[2], t[3]]; }
    let packed = t[3] as u32;
    [(packed & 4095) as f32 / 4095., (packed >> 12) as f32 / 4095.]
}

/// Standing water at a point, as the shaders draw it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PuddleSample {
    /// 0..1: how much of the point is under water (soft shoreline).
    pub coverage: f32,
    /// 0..1: 0 at the shore, 1 in the deepest water.
    pub depth: f32,
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn fract(value: f32) -> f32 {
    value - value.floor()
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn hash12(x: f32, y: f32) -> f32 {
    let p = [fract(x * 0.1031), fract(y * 0.1031), fract(x * 0.1031)];
    let d = p[0] * (p[1] + 33.33) + p[1] * (p[2] + 33.33) + p[2] * (p[0] + 33.33);
    let q = [p[0] + d, p[1] + d, p[2] + d];
    fract((q[0] + q[1]) * q[2])
}

pub fn value_noise(x: f32, y: f32) -> f32 {
    let (cx, cy) = (x.floor(), y.floor());
    let (fx, fy) = (x - cx, y - cy);
    let ux = fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0);
    let uy = fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0);
    let n00 = hash12(cx, cy);
    let n10 = hash12(cx + 1.0, cy);
    let n01 = hash12(cx, cy + 1.0);
    let n11 = hash12(cx + 1.0, cy + 1.0);
    mix(mix(n00, n10, ux), mix(n01, n11, ux), uy)
}

fn rotate(x: f32, y: f32) -> (f32, f32) {
    (0.8 * x - 0.6 * y, 0.6 * x + 0.8 * y)
}

pub fn relief(x: f32, z: f32) -> f32 {
    let (mut px, mut py) = (x / 210.0, z / 210.0);
    let n0 = value_noise(px, py);
    (px, py) = rotate(px, py);
    (px, py) = (px * 2.37 + 17.3, py * 2.37 + 5.1);
    let n1 = value_noise(px, py);
    (px, py) = rotate(px, py);
    (px, py) = (px * 2.41 + 3.7, py * 2.41 + 11.9);
    let n2 = value_noise(px, py);
    0.62 * n0 + 0.26 * n1 + 0.12 * n2
}

pub fn cluster(x: f32, z: f32) -> f32 {
    value_noise(x / 900.0 + 31.7, z / 900.0 + 7.3)
}

/// What the field says about the ground under a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldSample {
    pub exposure: f32,
    pub flat_area: f32,
    pub basin: f32,
}

/// `weather_puddle_shape`. Returns `(coverage, depth)`.
pub fn puddle_shape(
    field: FieldSample,
    x: f32,
    z: f32,
    accumulation: f32,
    scatter_amount: f32,
) -> (f32, f32) {
    let mut level = 0.0_f32;
    if field.basin > 0.001 {
        level = field.basin * (0.14 + 1.6 * accumulation);
    }
    if field.flat_area > 0.02 && scatter_amount > 0.01 {
        let eligibility = smoothstep(0.05, 0.6, field.flat_area);
        let amount = smoothstep(0.0, 1.0, scatter_amount).sqrt();
        let scatter_level =
            amount * (0.235 + 0.15 * accumulation + (cluster(x, z) - 0.5) * 0.14);
        level = level.max(scatter_level * eligibility);
    }
    if level <= 0.001 {
        return (0.0, 0.0);
    }
    let submerged = level - relief(x, z);
    (
        smoothstep(0.0, 0.055, submerged),
        (submerged / 0.10).clamp(0.0, 1.0),
    )
}

impl CpuField {
    /// Base, adaptive cover and spread mips for the collision texture.
    pub fn surface_layers(&self) -> (&[[f32; 4]], &[[f32; 4]], &[[f32; 4]]) {
        (&self.texels, &self.detail, &self.spread)
    }

    /// Map-lifetime BSP rain inputs (8 MiB maximum) plus an optional 2 MiB
    /// mip of water intervals for weather snow and sand.
    /// RG stores both puddle noises, B the receiving floor's exposure, A the
    /// spread grain. Dynamic accumulation, ripples, wind and wakes stay live.
    pub(super) fn bake_rain_surface(&self) -> Vec<[u16; 4]> {
        use crate::materials::f32_to_f16_bits;
        use rayon::prelude::*;
        let w = self.info.width as usize;
        let h = self.info.height as usize;
        let mut pixels = Vec::with_capacity(w * h + self.water.len());
        pixels.resize(w * h, [0; 4]);
        let dx = 1.0 / (w as f32 * self.info.inv_extent_xz[0]);
        let dz = 1.0 / (h as f32 * self.info.inv_extent_xz[1]);
        pixels.par_chunks_mut(w).enumerate().for_each(|(j, row)| {
            let z = self.info.min_xz[1] + (j as f32 + 0.5) * dz;
            for (i, pixel) in row.iter_mut().enumerate() {
                let x = self.info.min_xz[0] + (i as f32 + 0.5) * dx;
                let y = self.texels[j * w + i][1];
                let exposure = if y > WEATHER_NO_SURFACE_HEIGHT {
                    self.surface_exposure([x, y, z])
                } else { 0.0 };
                *pixel = [relief(x, z), cluster(x, z), exposure, value_noise(x / 26., z / 26.)]
                    .map(f32_to_f16_bits);
            }
        });
        pixels.extend(self.water.iter().map(|cell| cell.map(f32_to_f16_bits)));
        pixels
    }

    pub fn new(info: WeatherOcclusionInfo, texels: Vec<[f32; 4]>) -> Self {
        Self::with_detail(info, texels, Vec::new(), Vec::new(), Vec::new())
    }

    pub fn with_detail(info: WeatherOcclusionInfo, texels: Vec<[f32; 4]>, detail: Vec<[f32; 4]>, spread: Vec<[f32; 4]>, heat: Vec<[f32; 4]>) -> Self {
        debug_assert_eq!(texels.len(), info.width as usize * info.height as usize);
        Self { info, texels, detail, spread, heat, snow_ground: Vec::new(), water: Vec::new(), glow: Vec::new() }
    }

    pub fn has_water(&self) -> bool { !self.water.is_empty() }

    pub(super) fn with_water(mut self, volumes: &[crate::scene::WeatherOcclusionBrush]) -> Self {
        self.water = super::field::water_columns(self.info, volumes);
        self
    }

    /// `weather_dry` in weather_cover.slang.
    fn dry(&self, position: [f32; 3]) -> f32 {
        if self.water.is_empty() { return 1.0; }
        let Some((u, v)) = self.uv(position) else { return 1.0 };
        let (w, h) = (self.info.width as i32 / 2, self.info.height as i32 / 2);
        let (x, z) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
        let tap = |i: i32, j: i32| {
            let i = (x.floor() as i32 + i).clamp(0, w - 1);
            let j = (z.floor() as i32 + j).clamp(0, h - 1);
            let [a, b, c, d] = self.water[(j * w + i) as usize];
            let y = position[1];
            if (a <= y && y <= b) || (c <= y && y <= d) { 0.0 } else { 1.0 }
        };
        smoothstep(0.0, 1.0, mix(mix(tap(0, 0), tap(1, 0), fract(x)), mix(tap(0, 1), tap(1, 1), fract(x)), fract(z)))
    }

    fn submerged(&self, position: [f32; 3]) -> bool {
        if self.water.is_empty() { return false; }
        let Some((u, v)) = self.uv(position) else { return false };
        let (w, h) = (self.info.width / 2, self.info.height / 2);
        let i = (v * h as f32) as usize * w as usize + (u * w as f32) as usize;
        let [a, b, c, d] = self.water[i];
        let y = position[1];
        (a <= y && y <= b) || (c <= y && y <= d)
    }

    pub fn with_snow_ground(mut self, snow_ground: Vec<[f32; 3]>, glow: Vec<glam::Vec3>) -> Self {
        debug_assert_eq!(snow_ground.len(), self.texels.len());
        self.snow_ground = snow_ground;
        self.glow = glow;
        self
    }

    pub(super) fn glow(&self) -> &[glam::Vec3] { &self.glow }

    pub fn info(&self) -> WeatherOcclusionInfo { self.info }

    /// Highest rain cover per texel, row by row (`WEATHER_NO_SURFACE_HEIGHT`: none).
    pub fn cover_heights(&self) -> impl Iterator<Item = f32> + '_ { self.texels.iter().map(|t| t[0]) }

    /// Heights of the storeys that can hold snow in one texel, highest first
    /// (`WEATHER_NO_SURFACE_HEIGHT`: none).
    pub(super) fn snow_storeys(&self, x: usize, z: usize) -> [f32; 3] {
        let i = z * self.info.width as usize + x;
        self.snow_ground.get(i).copied().unwrap_or([self.texels[i][1], WEATHER_NO_SURFACE_HEIGHT, WEATHER_NO_SURFACE_HEIGHT])
    }

    /// XZ boxes of the blocks a hot surface can reach.
    pub(super) fn warm_blocks(&self) -> Vec<(glam::Vec2, glam::Vec2)> {
        if self.heat.is_empty() { return Vec::new(); }
        let block = super::field::HEAT_BLOCK;
        let (w, h) = (self.info.width as usize / block, self.info.height as usize / block);
        let size = glam::Vec2::new(
            block as f32 / (self.info.inv_extent_xz[0] * self.info.width as f32),
            block as f32 / (self.info.inv_extent_xz[1] * self.info.height as f32),
        );
        let min = glam::Vec2::from(self.info.min_xz);
        // A point filters its own block and the neighbours.
        let warm = |x: usize, z: usize| (z.saturating_sub(1)..(z + 2).min(h))
            .any(|z| (x.saturating_sub(1)..(x + 2).min(w))
                .any(|x| self.heat.chunks_exact(w * h).any(|layer| layer[z * w + x][3] > 0.0)));
        (0..h).flat_map(|z| (0..w).map(move |x| (x, z))).filter(|&(x, z)| warm(x, z))
            .map(|(x, z)| {
                let lo = min + glam::Vec2::new(x as f32, z as f32) * size;
                (lo, lo + size)
            }).collect()
    }

    /// Highest cover of the four cells around a point: `weather_melt_layer`'s `top`.
    pub(super) fn cover_around(&self, x: f32, z: f32) -> Option<f32> {
        let (u, v) = self.uv([x, 0.0, z])?;
        let bx = (u * self.info.width as f32 - 0.5).floor() as i32;
        let bz = (v * self.info.height as f32 - 0.5).floor() as i32;
        Some((0..4).map(|i| self.texel(bx + (i & 1), bz + (i >> 1)))
            .fold(WEATHER_NO_SURFACE_HEIGHT, |top, t| top.max(t[0]).max(t[1])))
    }

    /// Heights of the snow at a point: the storey at the top of the column, the next and
    /// the lowest one (repeated where there are fewer), each blended between its cells.
    /// The lower two are under the first and share a layer of the mask. A ledge that
    /// ends within the four cells counts, so that its rim has the same height as the
    /// rest of it. Where snow can lie on the second only, the layer is its alone: the
    /// lava far below a landing pad must not melt the pad's floor beside a crate. The
    /// split is `weather_melt_layer`'s in weather_cover.slang.
    pub(super) fn snow_levels(&self, x: f32, z: f32) -> Option<[f32; 3]> {
        use super::field::STOREY;
        let (u, v) = self.uv([x, 0.0, z])?;
        let (px, pz) = (u * self.info.width as f32 - 0.5, v * self.info.height as f32 - 0.5);
        let (bx, bz) = (px.floor(), pz.floor());
        let (fx, fz) = (px - bx, pz - bz);
        let taps: [[f32; 3]; 4] = std::array::from_fn(|i| {
            let (x, z) = (bx as i32 + (i & 1) as i32, bz as i32 + (i >> 1) as i32);
            if self.snow_ground.is_empty() { return [self.texel(x, z)[1], WEATHER_NO_SURFACE_HEIGHT, WEATHER_NO_SURFACE_HEIGHT]; }
            let x = x.clamp(0, self.info.width as i32 - 1) as usize;
            let z = z.clamp(0, self.info.height as i32 - 1) as usize;
            self.snow_ground[z * self.info.width as usize + x]
        });
        let highest = |below: f32| taps.iter().flatten().copied()
            .filter(|&h| h > WEATHER_NO_SURFACE_HEIGHT + 1.0 && h < below).max_by(f32::total_cmp);
        let cover = self.cover_around(x, z)?;
        let first = highest(f32::INFINITY)?;
        let levels = match highest(cover - STOREY) {
            Some(next) if first >= cover - STOREY => {
                let lowest = taps.iter().flatten().copied()
                    .filter(|&h| h > WEATHER_NO_SURFACE_HEIGHT + 1.0).fold(next, f32::min);
                let open = |y: f32| self.surface_exposure([x, y, z]) > 0.01;
                let lowest = if next - lowest > STOREY && open(next) && !open(lowest) { next } else { lowest };
                [first, next, lowest]
            }
            _ => [first; 3],
        };
        Some(levels.map(|own| {
            let tap = |i: usize| {
                let near = taps[i].into_iter().fold(f32::INFINITY, |a, b| if (b - own).abs() < (a - own).abs() { b } else { a });
                if (near - own).abs() <= STOREY { near } else { own }
            };
            mix(mix(tap(0), tap(1), fx), mix(tap(2), tap(3), fx), fz)
        }))
    }

    /// 1 at a hot surface, 0 at its reach.
    pub fn heat(&self, position: [f32; 3]) -> f32 {
        self.heat_and_reach(position).0
    }

    /// Melt mask of the hot surfaces alone.
    pub(super) fn source_melt(&self, position: [f32; 3]) -> f32 {
        let (heat, reach) = self.heat_and_reach(position);
        super::melt::source_mask(heat, reach, position[0], position[2])
    }

    fn heat_and_reach(&self, position: [f32; 3]) -> (f32, f32) {
        if self.heat.is_empty() { return (0.0, 0.0); }
        let Some((u, v)) = self.uv(position) else { return (0.0, 0.0) };
        let block = super::field::HEAT_BLOCK as f32;
        let (width, height) = (self.info.width as f32, self.info.height as f32);
        let (w, h) = (self.info.width as i32 / block as i32, self.info.height as i32 / block as i32);
        let (x, z) = (u * width / block - 0.5, v * height / block - 0.5);
        let (fx, fz) = (fract(x), fract(z));
        let world = glam::Vec3::from_array(position);
        let pitch = (block / (self.info.inv_extent_xz[0] * width)).hypot(block / (self.info.inv_extent_xz[1] * height));
        let mut nearest = (1.0_f32, 0.0_f32);
        for layer in self.heat.chunks_exact((w * h) as usize) {
            let (mut centre, mut total) = (glam::Vec4::ZERO, 0.0_f32);
            let (mut lo, mut hi) = (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN));
            for i in 0..4 {
                let cx = (x.floor() as i32 + (i & 1)).clamp(0, w - 1);
                let cz = (z.floor() as i32 + (i >> 1)).clamp(0, h - 1);
                let tap = glam::Vec4::from_array(layer[(cz * w + cx) as usize]);
                if tap.w <= 0.0 { continue; }
                let weight = (if i & 1 == 0 { 1.0 - fx } else { fx }) * (if i >> 1 == 0 { 1.0 - fz } else { fz }) + 1.0e-4;
                centre += tap * weight;
                total += weight;
                let point = tap.truncate();
                let relative = world.distance(point) / tap.w;
                if relative < nearest.0 { nearest = (relative, tap.w); }
                lo = lo.min(point);
                hi = hi.max(point);
            }
            if total > 0.0 && (hi.x - lo.x).hypot(hi.z - lo.z) <= 1.25 * pitch {
                let reach = centre.w / total;
                let relative = world.distance(centre.truncate() / total) / reach;
                if relative < nearest.0 { nearest = (relative, reach); }
            }
        }
        (1.0 - nearest.0, nearest.1)
    }

    /// Sky exposure of weather snow, less what hot surfaces melt.
    pub fn snow_exposure(&self, position: [f32; 3], melt: bool) -> f32 {
        let dry = self.dry(position);
        if dry <= 0.0 { return 0.0; }
        let exposure = dry * self.surface_exposure(position);
        if !melt || exposure <= 0.0 { return exposure; }
        exposure * (1.0 - super::melt::bare(self.source_melt(position))).max(0.0)
    }

    fn texel(&self, x: i32, z: i32) -> [f32; 4] {
        let x = x.clamp(0, self.info.width as i32 - 1) as usize;
        let z = z.clamp(0, self.info.height as i32 - 1) as usize;
        self.texels[z * self.info.width as usize + x]
    }

    fn uv(&self, position: [f32; 3]) -> Option<(f32, f32)> {
        let u = (position[0] - self.info.min_xz[0]) * self.info.inv_extent_xz[0];
        let v = (position[2] - self.info.min_xz[1]) * self.info.inv_extent_xz[1];
        (u > 0.0 && u < 1.0 && v > 0.0 && v < 1.0).then_some((u, v))
    }

    // The atlas stores consecutive 2x2 quads, in row order within each quad.
    fn quad(&self, code: usize, side: usize, x: usize, z: usize) -> [f32; 4] {
        self.detail[code / 4 + z / 2 * (side / 2) + x / 2]
    }

    /// Exact vertical column for physical shelter and particle collision.
    pub fn exposure_at(&self, position: [f32; 3]) -> f32 {
        let Some((u, v)) = self.uv(position) else { return 1.0 };
        let x = u * self.info.width as f32;
        let z = v * self.info.height as f32;
        let t = self.texel(x as i32, z as i32);
        let height = if t[2] < 0.0 {
            let code = (-t[2]) as usize - 1;
            let side = 2usize << (code & 3);
            let i = (x.fract() * side as f32) as usize;
            let j = (z.fract() * side as f32) as usize;
            self.quad(code, side, i, j)[(j % 2) * 2 + i % 2]
        } else { t[0] };
        exposure_from_cover(height, position[1])
    }

    /// Surface-only feather, matching weather_surface_exposure on flat ground.
    /// Each tap covers two by two fine columns, even across page boundaries.
    pub fn surface_exposure(&self, position: [f32; 3]) -> f32 {
        let Some((u, v)) = self.uv(position) else { return 1.0 };
        let px = u * self.info.width as f32;
        let pz = v * self.info.height as f32;
        let local = self.local_exposure(px, pz, position[1]);
        if self.spread.is_empty() { return local; }
        let (w, h) = (self.info.width as i32 / 4, self.info.height as i32 / 4);
        let x = px * 0.25 - 0.5;
        let z = pz * 0.25 - 0.5;
        let tap = |i: i32, j: i32| {
            let i = (x.floor() as i32 + i).clamp(0, w-1);
            let j = (z.floor() as i32 + j).clamp(0, h-1);
            let [first, first_bits, second, second_bits] = self.spread[(j*w+i) as usize];
            [(first, first_bits), (second, second_bits)].into_iter().fold(local, |value, (height, bits)| {
                let (open, weight) = super::field::unpack_spread(height, bits, position[1]);
                mix(value, open, weight)
            })
        };
        let amount = mix(mix(tap(0,0), tap(1,0), fract(x)), mix(tap(0,1), tap(1,1), fract(x)), fract(z));
        if amount <= 0.0 || amount >= 1.0 { return amount; }
        let noise = value_noise(position[0]/26., position[2]/26.) - 0.5;
        amount + 0.45 * amount * (1.0 - amount) * noise
    }

    fn local_exposure(&self, px: f32, pz: f32, y: f32) -> f32 {
        let first = self.texel(px as i32, pz as i32);
        if first[2] >= 0. && first[0] <= y + 6. &&
            (px.fract() - 0.5).abs() <= 0.25 && (pz.fract() - 0.5).abs() <= 0.25 {
            return 1.0;
        }
        let kernel = |p: f32| {
            let t = p.fract();
            let a = 0.5 * (1.0 - t) * (1.0 - t);
            let b = 0.5 * t * t;
            [(p as i32 - 1, a), (p as i32, 1.0 - a - b), (p as i32 + 1, b)]
        };
        let xs = kernel(px * 4.);
        let zs = kernel(pz * 4.);
        let (mut mean, mut square) = (0.0, 0.0);
        for (z, wz) in zs {
            for (x, wx) in xs {
                let t = self.texel(x.div_euclid(4), z.div_euclid(4));
                let heights = if t[2] < 0.0 {
                    let code = (-t[2]) as usize - 1;
                    let side = 2usize << (code & 3);
                    let i = (x as usize & 3) * side / 4;
                    let j = (z as usize & 3) * side / 4;
                    let q = self.quad(code, side, i, j);
                    if side == 8 { q } else { [q[(j % 2) * 2 + i % 2]; 4] }
                } else { [t[0]; 4] };
                let weight = wx * wz * 0.25;
                for h in heights {
                    let e = exposure_from_cover(h, y);
                    mean += weight * e;
                    square += weight * e * e;
                }
            }
        }
        let fine = mean + 2.0 * (square - mean * mean).max(0.0);
        if fine >= 0.99999 { return 1.0; }

        // Base-pitch feather uses the same four columns as puddle scoring. For low lips
        // only: from a high walkway it would draw the shelter line in whole cells.
        let bx = (px - 0.5).floor() as i32;
        let bz = (pz - 0.5).floor() as i32;
        let (fx, fz) = (fract(px - 0.5), fract(pz - 0.5));
        let (mut mean, mut square) = (0.0, 0.0);
        let mut cover = WEATHER_NO_SURFACE_HEIGHT;
        for (z, wz) in [(bz, 1.0-fz), (bz+1, fz)] {
            for (x, wx) in [(bx, 1.0-fx), (bx+1, fx)] {
                let top = self.texel(x, z)[0];
                cover = cover.max(top);
                let e = exposure_from_cover(top, y);
                mean += wx * wz * e;
                square += wx * wz * e * e;
            }
        }
        let lip = 1.0 - smoothstep(64.0, 128.0, cover - y);
        fine.max(lip * (mean + 3.0 * (square - mean * mean).max(0.0))).min(1.0)
    }

    /// Highest physical top-facing surface (G) at the nearest texel and how
    /// open it is to the sky (R against it, the rain shelter rule).
    pub fn ground_at(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let (u, v) = self.uv([x, 0.0, z])?;
        let texel = self.texel((u * self.info.width as f32) as i32, (v * self.info.height as f32) as i32);
        (texel[1] > WEATHER_NO_SURFACE_HEIGHT + 1.0).then(|| (texel[1], self.exposure_at([x, texel[1], z])))
    }

    /// Ground for fog that lies on it: height and openness to the sky. A floor under an
    /// overhang above `cap` counts instead of the overhang; ground that itself rises
    /// above `cap` stays the ground.
    pub fn fog_ground(&self, x: f32, z: f32, cap: f32) -> Option<[f32; 2]> {
        let levels = self.snow_levels(x, z)?;
        let height = levels.into_iter().find(|&y| y <= cap).unwrap_or(levels[0]);
        if self.submerged([x, height, z]) { return None; }
        Some([height, self.surface_exposure([x, height, z])])
    }

    /// `weather_sample_field`.
    pub fn sample(&self, position: [f32; 3]) -> FieldSample {
        let open = FieldSample { exposure: 1.0, flat_area: 0.0, basin: 0.0 };
        let Some((u, v)) = self.uv(position) else { return open };
        let px = u * self.info.width as f32 - 0.5;
        let pz = v * self.info.height as f32 - 0.5;
        let (bx, bz) = (px.floor() as i32, pz.floor() as i32);
        let (fx, fz) = (px - bx as f32, pz - bz as f32);
        let corners = [
            self.texel(bx, bz),
            self.texel(bx + 1, bz),
            self.texel(bx, bz + 1),
            self.texel(bx + 1, bz + 1),
        ];
        let y = position[1];
        let bilinear = |f: &dyn Fn(&[f32; 4]) -> f32| {
            let [a, b, c, d] = [
                f(&corners[0]),
                f(&corners[1]),
                f(&corners[2]),
                f(&corners[3]),
            ];
            mix(mix(a, b, fx), mix(c, d, fx), fz)
        };
        let height_match = |t: &[f32; 4]| 1.0 - smoothstep(6.0, 20.0, (t[1] - y).abs());
        FieldSample {
            exposure: self.surface_exposure(position),
            flat_area: bilinear(&|t| scores(*t)[0] * height_match(t)),
            basin: bilinear(&|t| scores(*t)[1] * height_match(t)),
        }
    }

    /// Standing water under a point, exactly as the shaders would draw it.
    pub fn puddle_at(&self, position: [f32; 3], accumulation: f32, scatter: f32) -> PuddleSample {
        if accumulation <= 0.001 {
            return PuddleSample::default();
        }
        let field = self.sample(position);
        if field.exposure <= 0.001 {
            return PuddleSample::default();
        }
        let (coverage, depth) = puddle_shape(field, position[0], position[2], accumulation, scatter);
        PuddleSample { coverage: coverage * field.exposure, depth }
    }
}

pub fn exposure_from_cover(cover_y: f32, surface_y: f32) -> f32 {
    if cover_y <= WEATHER_NO_SURFACE_HEIGHT + 1.0 {
        return 1.0;
    }
    1.0 - smoothstep(6.0, 24.0, cover_y - surface_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reference values from an independent float32 port of weather_surface.wgsl
    // (hash12 / value noise / relief / cluster).
    #[test]
    fn noise_matches_the_wgsl_reference_values() {
        for ((x, y), expected) in [
            ((3.0, 7.0), 0.572_753_9),
            ((-12.5, 41.25), 0.124_511_72),
            ((123.5, -77.25), 0.437_988_28),
        ] {
            let actual = hash12(x, y);
            assert!((actual - expected).abs() < 0.006, "hash12({x}, {y}) = {actual}, expected {expected}");
        }
        for ((x, z), expected_relief, expected_cluster) in [
            ((0.0, 0.0), 0.253_720_88, 0.580_809_65),
            ((150.0, 300.0), 0.594_604_6, 0.556_327_3),
            ((-420.0, 910.0), 0.558_993_5, 0.626_831_5),
            ((1234.5, -987.25), 0.601_138_95, 0.412_768_8),
        ] {
            let r = relief(x, z);
            let c = cluster(x, z);
            assert!((r - expected_relief).abs() < 0.012, "relief({x}, {z}) = {r}, expected {expected_relief}");
            assert!((c - expected_cluster).abs() < 0.012, "cluster({x}, {z}) = {c}, expected {expected_cluster}");
        }
    }

    #[test]
    fn relief_is_bounded_with_the_expected_mean() {
        let mut sum = 0.0;
        let mut count = 0.0;
        for i in 0..64 {
            for j in 0..64 {
                let r = relief(i as f32 * 60.0, j as f32 * 60.0);
                assert!((0.0..=1.0).contains(&r));
                sum += r;
                count += 1.0;
            }
        }
        let mean = sum / count;
        assert!((0.45..0.58).contains(&mean), "relief mean {mean}");
    }

    fn info() -> WeatherOcclusionInfo {
        WeatherOcclusionInfo { min_xz: [0.0, 0.0], inv_extent_xz: [1.0 / 800.0; 2], width: 100, height: 100 }
    }

    fn plaza(cover: f32) -> CpuField {
        // Open flat ground at y = 0 everywhere.
        CpuField::new(info(), vec![[cover, 0.0, 1.0, 0.0]; 100 * 100])
    }

    #[test]
    fn dry_or_unmapped_ground_has_no_puddle() {
        let field = plaza(WEATHER_NO_SURFACE_HEIGHT);
        assert_eq!(field.puddle_at([400.0, 0.0, 400.0], 0.0, 1.0), PuddleSample::default());
        assert_eq!(field.puddle_at([400.0, 0.0, 400.0], 1.0, 0.0), PuddleSample::default());
        assert_eq!(field.puddle_at([-50.0, 0.0, 400.0], 1.0, 1.0), PuddleSample::default());
    }

    #[test]
    fn heavy_rain_floods_a_share_of_flat_ground_and_cover_stops_it() {
        let open = plaza(WEATHER_NO_SURFACE_HEIGHT);
        let mut wet = 0;
        let mut total = 0;
        for i in 0..80 {
            for j in 0..80 {
                let position = [40.0 + i as f32 * 9.0, 0.0, 40.0 + j as f32 * 9.0];
                total += 1;
                if open.puddle_at(position, 1.0, 1.0).coverage > 0.5 {
                    wet += 1;
                }
            }
        }
        let share = wet as f32 / total as f32;
        assert!((0.05..0.35).contains(&share), "flooded share {share}");

        // The same ground under a roof 100 units up stays dry.
        let roofed = plaza(100.0);
        for i in 0..40 {
            let position = [40.0 + i as f32 * 19.0, 0.0, 400.0];
            assert_eq!(roofed.puddle_at(position, 1.0, 1.0).coverage, 0.0);
        }
        assert!(roofed.exposure_at([400.0, 0.0, 400.0]) < 0.01);
        assert!(open.exposure_at([400.0, 0.0, 400.0]) > 0.99);
    }

    /// The shoreline and depth windows must stay small enough that a scattered
    /// puddle's interior is water, not a permanent shoreline ramp. When they were
    /// 0.22 / 0.35 against a level that only reaches ~0.42 on flat ground, mean
    /// coverage inside the water was 0.33 and mean depth 0.23, so the reflection
    /// normal, roughness, ripples and post film all ran at a third of their
    /// intended authority. Guard the interior, not just the flooded share.
    #[test]
    fn scattered_puddles_have_a_fully_submerged_interior() {
        let open = plaza(WEATHER_NO_SURFACE_HEIGHT);
        let mut wet = Vec::new();
        for i in 0..80 {
            for j in 0..80 {
                let sample = open.puddle_at([40.0 + i as f32 * 9.0, 0.0, 40.0 + j as f32 * 9.0], 1.0, 1.0);
                if sample.coverage > 0.01 {
                    wet.push(sample);
                }
            }
        }
        assert!(!wet.is_empty(), "heavy rain put no water on open flat ground");
        let mean = |f: fn(&PuddleSample) -> f32| wet.iter().map(f).sum::<f32>() / wet.len() as f32;
        let mean_coverage = mean(|s| s.coverage);
        let mean_depth = mean(|s| s.depth);
        assert!(mean_coverage > 0.65, "mean coverage inside water {mean_coverage}");
        assert!(mean_depth > 0.45, "mean depth inside water {mean_depth}");
        // Most of the water must be fully covered, or the mirror response and the
        // full-strength ripples are never reached anywhere.
        let share = |keep: fn(&PuddleSample) -> bool| {
            wet.iter().filter(|s| keep(s)).count() as f32 / wet.len() as f32
        };
        let full_coverage = share(|s| s.coverage > 0.99);
        let full_depth = share(|s| s.depth > 0.99);
        assert!(full_coverage > 0.35, "share of water at full coverage {full_coverage}");
        assert!(full_depth > 0.15, "share of water at full depth {full_depth}");
    }

    #[test]
    fn basins_flood_before_flat_ground_does() {
        let basin = CpuField::new(info(), vec![[WEATHER_NO_SURFACE_HEIGHT, 0.0, 0.0, 1.0]; 100 * 100]);
        let flat = plaza(WEATHER_NO_SURFACE_HEIGHT);
        let count = |field: &CpuField| {
            (0..60)
                .flat_map(|i| (0..60).map(move |j| [40.0 + i as f32 * 12.0, 0.0, 40.0 + j as f32 * 12.0]))
                .filter(|position| field.puddle_at(*position, 0.22, 1.0).coverage > 0.5)
                .count()
        };
        assert!(count(&basin) > 2 * count(&flat));
    }
}
