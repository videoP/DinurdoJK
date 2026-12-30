//! What the world shaders read to paint the ocean's bed (r_seabed, seabed.slang): how high the still water stands
//! over each spot, and Tidewater's detail texture (MIT, ocean/reef/LICENSE-Tidewater.txt; DetailTextures.js).
use crate::ocean::{volume::ocean_brushes, AtmosphericWind, WaterVolume, OCEAN_UNITS_PER_METER};
use bytemuck::{Pod, Zeroable};
use rayon::prelude::*;
use std::sync::OnceLock;

/// No ocean over the texel.
const NONE: f32 = -1.0e9;
const FIELD_MAX_AXIS: f32 = 1024.0;
const FIELD_MIN_STEP: f32 = 16.0;
/// Brushes stacked with a gap no larger than this are one body of water.
const STACK_GAP: f32 = 8.0;

/// Shader-side `SeabedParams`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct Params {
    /// x, z of texel 0, texels per unit, 1 on a map with an ocean.
    field: [f32; 4],
    /// Swell direction x, z, units per metre.
    look: [f32; 4],
    size: [u32; 4],
}

struct Field {
    min: [f32; 2],
    step: f32,
    size: [u32; 2],
    /// Surface and bottom of the topmost ocean water.
    texels: Vec<[f32; 2]>,
}

fn build_field(water: &[WaterVolume]) -> Option<Field> {
    let mut sea = ocean_brushes(water);
    sea.retain(|v| (0..3).all(|a| v.minimum[a].is_finite() && v.maximum[a].is_finite()));
    if sea.is_empty() { return None; }
    let low = [0, 2].map(|a| sea.iter().map(|v| v.minimum[a]).fold(f32::INFINITY, f32::min));
    let high = [0, 2].map(|a| sea.iter().map(|v| v.maximum[a]).fold(f32::NEG_INFINITY, f32::max));
    let extent = [high[0] - low[0], high[1] - low[1]];
    let step = (extent[0].max(extent[1]) / FIELD_MAX_AXIS).max(FIELD_MIN_STEP);
    let size = extent.map(|e| ((e / step).ceil() as usize).max(1));
    let mut texels = vec![[NONE, 0.0]; size[0] * size[1]];
    // From the top down, so each texel keeps the first water it meets and what continues it.
    sea.sort_by(|a, b| b.maximum[1].total_cmp(&a.maximum[1]));
    for v in &sea {
        let span = |axis: usize, i: usize| {
            let first = ((v.minimum[axis] - low[i]) / step).floor().max(0.0) as usize;
            first..(((v.maximum[axis] - low[i]) / step).ceil() as usize).min(size[i])
        };
        for z in span(2, 1) {
            for texel in &mut texels[z * size[0]..][span(0, 0)] {
                if texel[0] == NONE {
                    *texel = [v.maximum[1], v.minimum[1]];
                } else if v.maximum[1] >= texel[1] - STACK_GAP {
                    texel[1] = texel[1].min(v.minimum[1]);
                }
            }
        }
    }
    Some(Field { min: low, step, size: size.map(|s| s as u32), texels })
}

/// Group 3 bindings 42..=44 of the world shaders.
pub(in crate::renderer) struct SeabedBinding {
    field: wgpu::TextureView,
    detail: wgpu::TextureView,
    uniform: wgpu::Buffer,
    params: Params,
    /// The map in play was looked at: `has_field` is the answer for it.
    installed: bool,
}

impl SeabedBinding {
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        let blank = |format| texture(device, "Seabed (none)", [1, 1], 1, format).create_view(&Default::default());
        Self {
            field: blank(wgpu::TextureFormat::Rg32Float),
            detail: blank(wgpu::TextureFormat::Rgba8Unorm),
            uniform: device.create_buffer(&wgpu::BufferDescriptor { label: Some("Seabed"), size: std::mem::size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
            params: Params::zeroed(),
            installed: false,
        }
    }

    pub(in crate::renderer) fn layout_entries(first: u32) -> [wgpu::BindGroupLayoutEntry; 3] {
        let entry = |offset, ty| wgpu::BindGroupLayoutEntry { binding: first + offset, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let map = |filterable| wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        [entry(0, map(false)), entry(1, map(true)),
            entry(2, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })]
    }

    pub(in crate::renderer) fn entries(&self, first: u32) -> [wgpu::BindGroupEntry<'_>; 3] {
        [
            wgpu::BindGroupEntry { binding: first, resource: wgpu::BindingResource::TextureView(&self.field) },
            wgpu::BindGroupEntry { binding: first + 1, resource: wgpu::BindingResource::TextureView(&self.detail) },
            wgpu::BindGroupEntry { binding: first + 2, resource: self.uniform.as_entire_binding() },
        ]
    }

    pub(in crate::renderer) fn installed(&self) -> bool { self.installed }

    /// Whether the map in play has an ocean.
    pub(in crate::renderer) fn has_field(&self) -> bool { self.params.field[3] > 0.0 }

    /// Tidewater's detail texture, blank before the first ocean.
    pub(in crate::renderer) fn detail(&self) -> &wgpu::TextureView { &self.detail }

    /// Installs a map's water, or None between maps. Returns whether the views changed.
    pub(in crate::renderer) fn install(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, water: Option<&[WaterVolume]>) -> bool {
        self.installed = water.is_some();
        let had = self.has_field();
        let Some(field) = water.and_then(build_field) else {
            if had { *self = Self { installed: self.installed, ..Self::new(device) }; }
            return had;
        };
        let map = texture(device, "Seabed water levels", field.size, 1, wgpu::TextureFormat::Rg32Float);
        upload(queue, &map, 0, field.size, 8, bytemuck::cast_slice(&field.texels));
        self.field = map.create_view(&Default::default());
        if !had {
            let mips = detail();
            let map = texture(device, "Tidewater detail", [DETAIL as u32; 2], mips.len() as u32, wgpu::TextureFormat::Rgba8Unorm);
            for (level, pixels) in mips.iter().enumerate() {
                upload(queue, &map, level as u32, [DETAIL as u32 >> level; 2], 4, bytemuck::cast_slice(pixels));
            }
            self.detail = map.create_view(&Default::default());
        }
        self.params.field = [field.min[0], field.min[1], 1.0 / field.step, 1.0];
        self.params.size = [field.size[0], field.size[1], 0, 0];
        self.params.look[2] = OCEAN_UNITS_PER_METER;
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.params));
        true
    }

    /// The ripples lie across the wind's swell.
    pub(in crate::renderer) fn write(&mut self, queue: &wgpu::Queue, wind: AtmosphericWind) {
        let (sin, cos) = wind.sanitize().direction.to_radians().sin_cos();
        if self.params.look[..2] == [cos, sin] { return; }
        self.params.look[..2].copy_from_slice(&[cos, sin]);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&self.params));
    }
}

fn texture(device: &wgpu::Device, label: &str, size: [u32; 2], mips: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor { label: Some(label),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: 1,
        dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] })
}

fn upload(queue: &wgpu::Queue, texture: &wgpu::Texture, mip_level: u32, size: [u32; 2], texel: u32, bytes: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo { texture, mip_level, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        bytes,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * texel), rows_per_image: Some(size[1]) },
        wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
    );
}

impl crate::renderer::Renderer {
    /// r_seabed on an ocean. Lakes and pools keep the map's own ground.
    pub(in crate::renderer) fn seabed_wanted(&self) -> bool {
        self.ocean_enabled && self.ocean_settings.seabed > 0.0 && matches!(self.ocean_settings.backend, 2 | 4)
    }

    /// The seabed compiled into the world shaders.
    pub(in crate::renderer) fn seabed_active(&self) -> bool {
        self.seabed_wanted() && self.shadow_resources.seabed.has_field()
    }

    /// Per frame, and once at map load so the first pipelines already have it.
    pub(in crate::renderer) fn sync_seabed(&mut self) {
        if !self.seabed_wanted() { return; }
        if !self.shadow_resources.seabed.installed()
            && self.shadow_resources.seabed.install(&self.device, &self.queue, Some(&self.map_water)) {
            self.rebuild_weather_surface_receiver_bind_group();
        }
        self.shadow_resources.seabed.write(&self.queue, self.weather_wind);
    }

    /// Forgets the last map's water.
    pub(in crate::renderer) fn clear_seabed(&mut self) {
        if self.shadow_resources.seabed.install(&self.device, &self.queue, None) {
            self.rebuild_weather_surface_receiver_bind_group();
        }
    }
}

// ---- DetailTextures.js: four tileable height fields. R rock: fractured plates with chipped facets and grain,
// G soil: leaf litter, clumps, small stones, B sand: grains, shell grit, scattered pebbles, A smooth noise.

/// Texels along a side.
const DETAIL: usize = 512;
type Texel = [u8; 4];

/// The texture and its mips, generated once and kept: rocks and pebbles are placed by its noise.
fn detail() -> &'static [Vec<Texel>] {
    static MIPS: OnceLock<Vec<Vec<Texel>>> = OnceLock::new();
    MIPS.get_or_init(|| {
        let mut mips = vec![detail_base()];
        let mut side = DETAIL;
        while side > 1 {
            let above = mips.last().expect("the base level");
            let half = side / 2;
            let next = (0..half * half).map(|i| {
                let at = (i / half * 2) * side + i % half * 2;
                std::array::from_fn(|c| {
                    let sum: u32 = [at, at + 1, at + side, at + side + 1].iter().map(|&t| u32::from(above[t][c])).sum();
                    ((sum + 2) / 4) as u8
                })
            }).collect();
            mips.push(next);
            side = half;
        }
        mips
    })
}

/// The noise channel, bilinear, at texture coordinates (`seabed_detail` in the shader).
pub(in crate::renderer) fn detail_noise(uv: [f32; 2]) -> f32 {
    let base = &detail()[0];
    let [x, y] = uv.map(|v| (v - v.floor()) * DETAIL as f32 - 0.5);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let wrap = |v: f32, step: i32| (v.floor() as i32 + step).rem_euclid(DETAIL as i32) as usize;
    let at = |dx, dy| f32::from(base[wrap(y, dy) * DETAIL + wrap(x, dx)][3]);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    (top + (bottom - top) * fy) / 255.0
}

/// TerrainNoise.js `hash2`, 0..1.
pub(in crate::renderer) fn hash2(i: i32, j: i32, s: i32) -> f32 {
    let mut h = i.wrapping_mul(374_761_393).wrapping_add(j.wrapping_mul(668_265_263)).wrapping_add(s.wrapping_mul(1_274_126_177)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (f64::from(h) / 4_294_967_296.0) as f32
}

pub(in crate::renderer) fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Periodic gradient noise over `period`² lattice points, about -1..1.
struct Noise { period: usize, gradients: Vec<[f32; 2]> }
impl Noise {
    fn new(period: usize, seed: i32) -> Self {
        let gradients = (0..period * period).map(|k| {
            let (sin, cos) = (hash2((k % period) as i32, (k / period) as i32, seed) * std::f32::consts::TAU).sin_cos();
            [cos, sin]
        }).collect();
        Self { period, gradients }
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        let (xf, yf) = (x - x.floor(), y - y.floor());
        let wrap = |v: f32| (v.floor() as i32).rem_euclid(self.period as i32) as usize;
        let (x0, y0) = (wrap(x), wrap(y));
        let (x1, y1) = ((x0 + 1) % self.period, (y0 + 1) % self.period);
        let dot = |x: usize, y: usize, dx: f32, dy: f32| {
            let g = self.gradients[y * self.period + x];
            g[0] * dx + g[1] * dy
        };
        let (a, b) = (dot(x0, y0, xf, yf), dot(x1, y0, xf - 1.0, yf));
        let (c, d) = (dot(x0, y1, xf, yf - 1.0), dot(x1, y1, xf - 1.0, yf - 1.0));
        let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (u, v) = (ease(xf), ease(yf));
        (a + (b - a) * u + (c - a + (a - b - c + d) * u) * v) * 1.414
    }
}

struct Fbm(Vec<Noise>);
impl Fbm {
    fn new(period: usize, octaves: usize, seed: i32) -> Self {
        Self((0..octaves).map(|o| Noise::new(period << o, seed + o as i32 * 17)).collect())
    }
    fn at(&self, x: f32, y: f32) -> f32 {
        let (mut sum, mut weight, mut amp, mut f) = (0.0, 0.0, 1.0, 1.0);
        for noise in &self.0 {
            sum += noise.at(x * f, y * f) * amp;
            weight += amp;
            amp *= 0.5;
            f *= 2.0;
        }
        sum / weight
    }
}

/// Periodic Voronoi cells, their sites stored with an apron of two so that the search never wraps.
struct Worley { side: usize, sites: Vec<[f32; 3]> }
#[derive(Clone, Copy)]
struct Cell { f1: f32, edge: f32, id: f32, dx: f32, dy: f32 }
impl Worley {
    fn new(period: i32, seed: i32) -> Self {
        let side = period + 4;
        let sites = (0..side * side).map(|k| {
            let (i, j) = (k % side, k / side);
            let (wi, wj) = ((i - 2).rem_euclid(period), (j - 2).rem_euclid(period));
            [hash2(wi, wj, seed) + (i - 2) as f32, hash2(wi, wj, seed + 1) + (j - 2) as f32, hash2(wi, wj, seed + 2)]
        }).collect();
        Self { side: side as usize, sites }
    }
    /// `borders`: also the distance to the nearest cell border.
    fn at(&self, x: f32, y: f32, borders: bool) -> Cell {
        let index = |i: usize, j: usize| (y as usize + j) * self.side + x as usize + i;
        let (mut f1, mut near) = (99.0f32, 0);
        for j in 1..=3 {
            for i in 1..=3 {
                let k = index(i, j);
                let (dx, dy) = (self.sites[k][0] - x, self.sites[k][1] - y);
                let d = dx * dx + dy * dy;
                if d < f1 { (f1, near) = (d, k); }
            }
        }
        let [ax, ay, id] = self.sites[near];
        let mut edge = 99.0f32;
        if borders {
            for j in 0..=4 {
                for i in 0..=4 {
                    let k = index(i, j);
                    if k == near { continue; }
                    let [bx, by, _] = self.sites[k];
                    let (ex, ey) = (bx - ax, by - ay);
                    let length = ex.hypot(ey);
                    edge = edge.min((((ax + bx) * 0.5 - x) * ex + ((ay + by) * 0.5 - y) * ey) / length);
                }
            }
        }
        Cell { f1: f1.sqrt(), edge, id, dx: x - ax, dy: y - ay }
    }
}

fn detail_base() -> Vec<Texel> {
    let (warp_a, warp_b) = (Fbm::new(4, 2, 11), Fbm::new(4, 2, 23));
    let (rock_cells, rock_chips) = (Worley::new(7, 101), Worley::new(23, 211));
    let rock_grain = Fbm::new(16, 3, 307);
    let (leaf_cells, stone_cells) = (Worley::new(26, 401), Worley::new(12, 601));
    let soil = Fbm::new(10, 3, 503);
    let (grain_a, grain_b) = (Noise::new(180, 701), Noise::new(90, 709));
    let pebbles = Worley::new(18, 801);
    let smooth_noise = Fbm::new(4, 5, 907);
    let pixel = |i: usize| -> Texel {
        let (u, v) = ((i % DETAIL) as f32 / DETAIL as f32, (i / DETAIL) as f32 / DETAIL as f32);
        // Rock: plates split by warped cracks, each a tilted facet broken into chips. The tilts fade out at the
        // joints, or each step would light up as a line in the bump.
        // `min`: a warp that rounds to 1 would index past the apron.
        let wrap = |t: f32| (t - t.floor()).min(0.999_999);
        let wu = wrap(u + warp_a.at(u * 4.0, v * 4.0) * 0.035);
        let wv = wrap(v + warp_b.at(u * 4.0, v * 4.0) * 0.035);
        let plate = rock_cells.at(wu * 7.0, wv * 7.0, true);
        let tilt = |cell: Cell| { let (sin, cos) = (cell.id * 40.0).sin_cos(); cell.dx * cos + cell.dy * sin };
        let facet = (tilt(plate) * 0.5 + (plate.id - 0.5) * 0.22) * smoothstep(0.0, 0.2, plate.edge);
        let joint = smoothstep(0.0, 0.1 + 0.08 * plate.id, plate.edge);
        let chips = rock_chips.at(wu * 23.0, wv * 23.0, true);
        let chip_edge = smoothstep(0.0, 0.14, chips.edge);
        let chip = (tilt(chips) * 0.22 + (chips.id - 0.5) * 0.1) * chip_edge;
        let r = (0.45 + facet + chip * 0.6 + 0.16 * rock_grain.at(u * 16.0, v * 16.0)) * (0.66 + 0.34 * joint) * (0.94 + 0.06 * chip_edge);
        // Soil: flat leaves, clumps and a few stones.
        let cell = leaf_cells.at(u * 26.0, v * 26.0, false);
        let leaf = if cell.id < 0.6 { (1.0 - smoothstep(0.1 + 0.15 * cell.id, 0.45, cell.f1)) * (0.4 + 0.6 * cell.id) } else { 0.0 };
        let cell = stone_cells.at(u * 12.0, v * 12.0, false);
        let stone = if cell.id < 0.15 { 1.0 - smoothstep(0.06, 0.28, cell.f1) } else { 0.0 };
        let g = 0.34 + 0.3 * soil.at(u * 10.0, v * 10.0) + 0.26 * leaf + 0.45 * stone;
        // Sand: grains, grit and sparse pebbles.
        let grain = grain_a.at(u * 180.0, v * 180.0) * 0.55 + grain_b.at(u * 90.0, v * 90.0) * 0.45;
        let cell = pebbles.at(u * 18.0, v * 18.0, false);
        let pebble = if cell.id < 0.2 { (1.0 - (cell.f1 / (0.14 + 0.6 * cell.id)).powi(2)).max(0.0) } else { 0.0 };
        let b = 0.45 + 0.2 * grain + 0.5 * pebble.sqrt();
        let a = 0.5 + 0.55 * smooth_noise.at(u * 4.0, v * 4.0);
        [r, g, b, a].map(|value| (value.clamp(0.0, 1.0) * 255.0) as u8)
    };
    (0..DETAIL * DETAIL).into_par_iter().map(pixel).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_holds_the_topmost_sea_and_what_continues_it() {
        let brush = |x: [f32; 2], y: [f32; 2]| WaterVolume { minimum: [x[0], y[0], 0.0], maximum: [x[1], y[1], 4000.0], mask_slot: None };
        let field = build_field(&[brush([0.0, 4000.0], [-400.0, 0.0]), brush([0.0, 2000.0], [-900.0, -400.0])]).unwrap();
        let at = |x: f32| field.texels[(x / field.step) as usize];
        assert_eq!((at(1000.0), at(3000.0)), ([0.0, -900.0], [0.0, -400.0]));
        // A pool is not an ocean.
        assert!(build_field(&[WaterVolume { minimum: [0.0, -80.0, 0.0], maximum: [400.0, 0.0, 400.0], mask_slot: None }]).is_none());
    }

    #[test]
    fn detail_noise_is_centred_and_tiles() {
        let mean = detail()[0].iter().map(|t| f32::from(t[3])).sum::<f32>() / (DETAIL * DETAIL) as f32 / 255.0;
        assert!((mean - 0.5).abs() < 0.05, "{mean}");
        assert!((detail_noise([0.3, 0.7]) - detail_noise([1.3, -0.3])).abs() < 0.01);
    }
}
