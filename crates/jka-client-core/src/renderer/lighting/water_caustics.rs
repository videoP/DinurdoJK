//! The map water's caustics: light mirrored onto the world and the models above
//! it (r_waterReflectedLight), and focused on the bed below it (r_waterCaustics).
//! Tidewater lights its sea's bed itself (`set_sea_beds`).
//!
//! On the bed it is Tidewater's own lookup at the refracted entry point, without its
//! absorption: lakes, rivers and stock water draw their own.
//!
//! There is no upstream reference for reflected caustics (OpenJK/rend2 have
//! none; Tidewater, Blue Water and Source light only submerged receivers), so
//! the transport is our own approximation; the caustic shape is Tidewater's:
//!
//! * a top-down field, built once per map from the BSP water brushes, holds the
//!   water height where the water is open to the sky (R) and the height of the
//!   nearest water within the largest reach (G), and the bottom of the water (B);
//! * the receiver mirrors the light direction in the water plane, walks back to
//!   the water point it came from and reads Tidewater's two caustic maps there
//!   (fine 7.1 m tile with focal planes at 1.2 / 4 m, broad 33.3 m at 3 / 9 m),
//!   with the reflected path length mapped to Tidewater's refracted depth;
//! * with r_oceanType 5 the maps are Tidewater's own, rasterised from its FFT
//!   ocean; otherwise `Generator` runs that ocean's two short-wave cascades alone
//!   (ocean/tidewater/caustic_waves.rs) and rasterises them with Tidewater's splat,
//!   or draws noise like them (r_waterCausticsNoise, ocean/tidewater/caustic_noise.rs);
//! * the light is the relit or authored sun times the water's Fresnel
//!   reflectance at the sun's angle, added to the receiver's light;
//! * water under a roof, and all water of a map without a sun, mirrors the light
//!   the lightgrid (or `_minlight` / `ambient`) holds just above it instead. It
//!   comes from all around, so each wall takes it from the water in front of it
//!   and each ceiling from the water below, up to the water's own roof.
//!   `LOCAL_REFLECTANCE` is a look, not physics: Fresnel's 2% would not show.
//!
//! Approximations: open-sky cover is tested straight up, not along the sun,
//! nothing tests the path from the water to the receiver, and other waters take
//! the caustics of Tidewater's default sea, not of their own waves.

use crate::ocean::tidewater::caustic_noise::CausticNoise;
use crate::ocean::tidewater::caustic_waves::{CausticSea, CausticWaves, BROAD_LAYER, FINE_LAYER};
use crate::ocean::{AtmosphericWind, WaterVolume, OCEAN_UNITS_PER_METER};
use crate::scene::WeatherOcclusionSource;
use bytemuck::{Pod, Zeroable};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Empty field texel (no water / no water in reach).
const NONE: f32 = -1.0e20;
const FIELD_MAX_AXIS: usize = 512;
const FIELD_MIN_STEP: f32 = 16.0;
/// The field reaches this far past the water: the largest r_waterReflectedLightReach.
const FIELD_PAD: f32 = 60.0 * OCEAN_UNITS_PER_METER;
/// A drawn underside this far above the water roofs it (the water sky
/// admission's JKA_WATER_COVER_REACH), so a stacked arena is not a roof.
const COVER_REACH: f32 = 2048.0;
/// No roof over the water.
const OPEN: f32 = 1.0e20;
/// Share of water's physical reflectance at r_waterReflectedLight 1: all of it looked too harsh.
const REFLECTED_STRENGTH: f32 = 0.5;
/// Share of the lightgrid's light the water mirrors at r_waterReflectedLight 1, before `REFLECTED_STRENGTH`.
const LOCAL_REFLECTANCE: f32 = 0.3;
/// Tidewater's caustic strength (lighting.rs CAUSTIC_STRENGTH) times the mean of its gust factor
/// (causticsDetailK), whose gusts are hundreds of metres wide.
const BED_STRENGTH: f32 = 0.75 * 0.9;
/// Strength of the bed caustics under the local light.
const LOCAL_BED: f32 = 0.7;
/// Heights above the water where its light is read; the next if a probe is in a solid.
const LOCAL_PROBE_HEIGHTS: [f32; 3] = [16.0, 64.0, 128.0];

// Tidewater's caustic maps (ocean/tidewater/lighting.rs, Caustics.js:32-62):
// [fine, broad] size, mips, splat grid, tile (m) and focal depths (m).
const CAUSTIC_SIZE: [u32; 2] = [512, 256];
const CAUSTIC_MIPS: [u32; 2] = [10, 9];
const CAUSTIC_GRID: [u32; 2] = [436, 218];
const CAUSTIC_TILE: [f32; 2] = [7.1, 33.3];
const CAUSTIC_FOCUS: [[f32; 2]; 2] = [[1.2, 4.0], [3.0, 9.0]];
/// The wave cascade each map is drawn from, and the level read (Caustics.js).
const CAUSTIC_LAYER: [u32; 2] = [FINE_LAYER, BROAD_LAYER];
const CAUSTIC_LEVEL: [f32; 2] = [1.0, 0.5];
/// Updates a second of the generator's maps: Tidewater's default r_tidewaterFftRate.
const CAUSTIC_RATE: f32 = 48.0;

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

/// Shader-side `WaterCaustics` (water_caustic_light.slang).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(in crate::renderer) struct WaterCausticsUniform {
    /// xyz toward the light (renderer space, unit), w 1 while lit.
    pub sun: [f32; 4],
    /// rgb light x Fresnel reflectance x strength, w strength on the bed.
    pub radiance: [f32; 4],
    /// xy field origin (renderer x, z), z texel size, w map units per metre.
    pub field: [f32; 4],
    /// xy field texel counts, z reach of the reflected light (units, 0 none), w the topmost water's height.
    pub shape: [f32; 4],
    /// The light of water without a sun: x its reflectance x strength, y 1 when open water takes it too,
    /// z its strength on the bed.
    pub local: [f32; 4],
}

/// CPU water field, two blocks of `width * height` texels. The first is open water height, nearest water
/// height, bottom, and the height its light stops at (the nearest water's roof). The second is the light the
/// water mirrors without a sun: RGB, and `pack_lean` (negative for open water, 0 for none).
pub(in crate::renderer) struct WaterField {
    pub min: [f32; 2],
    pub step: f32,
    pub width: usize,
    pub height: usize,
    pub texels: Vec<[f32; 4]>,
    /// Height of the topmost water.
    pub top: f32,
    /// Roofed water, and open water, that has light of its own in the second block.
    pub local: [bool; 2],
    /// Per texel, whether its water is sea. Empty where the map's waters are all of one kind.
    pub sea: Vec<bool>,
}

impl WaterField {
    /// Tells the sea from the lakes, for `set_sea_beds`.
    pub(in crate::renderer) fn mark_sea(&mut self, bodies: &crate::ocean::water_kind::WaterBodies) {
        use crate::ocean::water_kind::WaterKind;
        let of = |kind| bodies.iter().any(|body| body.kind == kind);
        if !(of(WaterKind::Salt) && of(WaterKind::Fresh)) { return; }
        // The smaller bounds last: a pond can lie inside those of a sea at its height.
        let size = |s: &crate::ocean::OceanSurface| (s.maximum[0] - s.minimum[0]) * (s.maximum[1] - s.minimum[1]);
        let mut order: Vec<_> = bodies.iter().collect();
        order.sort_by(|a, b| size(&b.surface).total_cmp(&size(&a.surface)));
        self.sea = vec![false; self.width * self.height];
        for body in order {
            let s = &body.surface;
            for z in span(self.min[1], self.step, self.height, s.minimum[1], s.maximum[1]) {
                for x in span(self.min[0], self.step, self.width, s.minimum[0], s.maximum[0]) {
                    let at = z * self.width + x;
                    if (self.texels[at][1] - s.plane_height).abs() <= 4.0 { self.sea[at] = body.kind == WaterKind::Salt; }
                }
            }
        }
    }
}

/// The field of a map with both kinds of water, on the CPU to take the sea's beds out of it.
struct SeaBeds {
    texture: wgpu::Texture,
    /// The field's first block.
    texels: Vec<[f32; 4]>,
    sea: Vec<bool>,
}

/// The horizontal direction of the light over a water texel times its directional share, 11 bits each, from 1.
fn pack_lean(lean: [f32; 2]) -> f32 {
    let [x, z] = lean.map(|v| ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 2047.0).round());
    1.0 + x * 2048.0 + z
}

#[derive(Clone, Copy, PartialEq)]
struct Placement {
    min: [f32; 2],
    step: f32,
    width: usize,
    height: usize,
    top: f32,
    local: [bool; 2],
}

/// Texel indices overlapped by `lo..hi` along an axis.
fn span(origin: f32, step: f32, count: usize, lo: f32, hi: f32) -> std::ops::Range<usize> {
    let first = ((lo - origin) / step).floor().max(0.0) as usize;
    let last = (((hi - origin) / step).ceil().max(0.0) as usize).min(count);
    first.min(count)..last
}

/// Builds the field from the water brushes (renderer coordinates) and the
/// weather blockers (JKA coordinates). None when the map has no water. `grid`
/// and `floor` (light units / 255) light the water no sun reaches: under a roof,
/// and with `sunless` all of it.
pub(in crate::renderer) fn build_field(water: &[WaterVolume], cover: Option<&WeatherOcclusionSource>,
    grid: Option<&crate::scene::StaticLightGrid>, floor: [f32; 3], sunless: bool) -> Option<WaterField> {
    let bodies: Vec<&WaterVolume> = water.iter().filter(|v| {
        (0..3).all(|a| v.minimum[a].is_finite() && v.maximum[a].is_finite())
            && v.maximum[0] - v.minimum[0] > 1.0 && v.maximum[2] - v.minimum[2] > 1.0
    }).collect();
    if bodies.is_empty() {
        return None;
    }
    let mut lo = [f32::INFINITY; 2];
    let mut hi = [f32::NEG_INFINITY; 2];
    for v in &bodies {
        lo = [lo[0].min(v.minimum[0]), lo[1].min(v.minimum[2])];
        hi = [hi[0].max(v.maximum[0]), hi[1].max(v.maximum[2])];
    }
    let lo = [lo[0] - FIELD_PAD, lo[1] - FIELD_PAD];
    let hi = [hi[0] + FIELD_PAD, hi[1] + FIELD_PAD];
    let step = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / FIELD_MAX_AXIS as f32).max(FIELD_MIN_STEP);
    let width = (((hi[0] - lo[0]) / step).ceil() as usize).clamp(1, FIELD_MAX_AXIS);
    let height = (((hi[1] - lo[1]) / step).ceil() as usize).clamp(1, FIELD_MAX_AXIS);
    let centre = |x: usize, z: usize| [lo[0] + (x as f32 + 0.5) * step, lo[1] + (z as f32 + 0.5) * step];

    // Topmost water surface per texel.
    let mut level = vec![NONE; width * height];
    for v in &bodies {
        for z in span(lo[1], step, height, v.minimum[2], v.maximum[2]) {
            for x in span(lo[0], step, width, v.minimum[0], v.maximum[0]) {
                let texel = &mut level[z * width + x];
                *texel = texel.max(v.maximum[1]);
            }
        }
    }

    // Its bottom, through the brushes stacked under it.
    let mut bottom = level.clone();
    let mut downward = bodies.clone();
    downward.sort_by(|a, b| b.maximum[1].total_cmp(&a.maximum[1]));
    for v in downward {
        for z in span(lo[1], step, height, v.minimum[2], v.maximum[2]) {
            for x in span(lo[0], step, width, v.minimum[0], v.maximum[0]) {
                let texel = &mut bottom[z * width + x];
                if v.maximum[1] >= *texel - 1.0 { *texel = texel.min(v.minimum[1]); }
            }
        }
    }

    // Water under a drawn roof reflects no sky light, water inside a solid that
    // crosses its surface no light at all.
    let mut solid = vec![false; width * height];
    let mut roof = vec![OPEN; width * height];
    if let Some(source) = cover {
        for brush in &source.brushes {
            // JKA (x, y) is renderer (x, -z).
            for z in span(lo[1], step, height, -brush.maxs_xy[1], -brush.mins_xy[1]) {
                for x in span(lo[0], step, width, brush.mins_xy[0], brush.maxs_xy[0]) {
                    let offset = z * width + x;
                    let h = level[offset];
                    if h <= NONE || solid[offset] {
                        continue;
                    }
                    let [jka_x, render_z] = centre(x, z);
                    let jka_y = -render_z;
                    let mut lower = f32::NEG_INFINITY;
                    let mut upper = f32::INFINITY;
                    let mut inside = true;
                    for side in &brush.sides {
                        let [nx, ny, nz] = side.normal;
                        let remaining = side.distance - nx * jka_x - ny * jka_y;
                        if nz.abs() <= 1.0e-6 {
                            if remaining < -0.05 {
                                inside = false;
                                break;
                            }
                        } else if nz > 0.0 {
                            upper = upper.min(remaining / nz);
                        } else {
                            lower = lower.max(remaining / nz);
                        }
                    }
                    if !inside || lower > upper + 0.05 {
                        continue;
                    }
                    solid[offset] = lower <= h + 1.0 && upper > h + 1.0;
                    if brush.drawn_underside && lower > h && lower < h + COVER_REACH {
                        roof[offset] = roof[offset].min(lower);
                    }
                }
            }
        }
        // Patch and triangle-soup blockers are drawn from both sides.
        for triangle in &source.triangles {
            let p = triangle.positions.map(|p| [p[0], -p[1], p[2]]);
            let (a, b, c) = (p[0], p[1], p[2]);
            let denom = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            if denom.abs() <= 1.0e-8 {
                continue;
            }
            let zs = span(lo[1], step, height, a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
            let xs = span(lo[0], step, width, a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0]));
            for z in zs {
                for x in xs.clone() {
                    let offset = z * width + x;
                    let h = level[offset];
                    if h <= NONE || solid[offset] {
                        continue;
                    }
                    let [px, pz] = centre(x, z);
                    let w0 = ((b[1] - c[1]) * (px - c[0]) + (c[0] - b[0]) * (pz - c[1])) / denom;
                    let w1 = ((c[1] - a[1]) * (px - c[0]) + (a[0] - c[0]) * (pz - c[1])) / denom;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -0.001 || w1 < -0.001 || w2 < -0.001 {
                        continue;
                    }
                    let y = w0 * a[2] + w1 * b[2] + w2 * c[2];
                    if y > h + 1.0 && y < h + COVER_REACH {
                        roof[offset] = roof[offset].min(y);
                    }
                }
            }
        }
    }

    // G: the nearest water's height (two-pass chamfer), within the field pad.
    let mut distance = vec![f32::INFINITY; width * height];
    let mut nearest = vec![0_u32; width * height];
    for (i, &h) in level.iter().enumerate() {
        if h > NONE {
            distance[i] = 0.0;
            nearest[i] = i as u32;
        }
    }
    let diagonal = std::f32::consts::SQRT_2;
    let relax = |distance: &mut [f32], nearest: &mut [u32], at: usize, from: usize, cost: f32| {
        let candidate = distance[from] + cost;
        if candidate < distance[at] {
            distance[at] = candidate;
            nearest[at] = nearest[from];
        }
    };
    for z in 0..height {
        for x in 0..width {
            let at = z * width + x;
            if x > 0 { relax(&mut distance, &mut nearest, at, at - 1, 1.0); }
            if z > 0 {
                relax(&mut distance, &mut nearest, at, at - width, 1.0);
                if x > 0 { relax(&mut distance, &mut nearest, at, at - width - 1, diagonal); }
                if x + 1 < width { relax(&mut distance, &mut nearest, at, at - width + 1, diagonal); }
            }
        }
    }
    for z in (0..height).rev() {
        for x in (0..width).rev() {
            let at = z * width + x;
            if x + 1 < width { relax(&mut distance, &mut nearest, at, at + 1, 1.0); }
            if z + 1 < height {
                relax(&mut distance, &mut nearest, at, at + width, 1.0);
                if x + 1 < width { relax(&mut distance, &mut nearest, at, at + width + 1, diagonal); }
                if x > 0 { relax(&mut distance, &mut nearest, at, at + width - 1, diagonal); }
            }
        }
    }
    let texels = (0..width * height).map(|i| {
        let open = if level[i] > NONE && !solid[i] && roof[i] == OPEN { level[i] } else { NONE };
        let near = nearest[i] as usize;
        // The ceiling itself takes the light: a texel's slope and a little more.
        let (near_level, stop) = if distance[i] * step <= FIELD_PAD { (level[near], roof[near] + step + 8.0) } else { (NONE, NONE) };
        [open, near_level, bottom[i], stop]
    });
    // The light above the water no sun reaches.
    use rayon::prelude::*;
    let light = (0..width * height).into_par_iter().map(|i| {
        let roofed = roof[i] < OPEN;
        if level[i] <= NONE || solid[i] || !(roofed || sunless) {
            return [0.0; 4];
        }
        let [x, z] = centre(i % width, i / width);
        let probe = grid.and_then(|grid| LOCAL_PROBE_HEIGHTS.iter()
            .filter(|&&up| level[i] + up < roof[i])
            .find_map(|up| grid.probe([x, -z, level[i] + up])));
        let (rgb, lean) = probe.map_or((floor, [0.0; 2]), |(rgb, toward)| (rgb.map(|c| c / 255.0), [toward[0], toward[2]]));
        let lean = pack_lean(lean);
        [rgb[0], rgb[1], rgb[2], if roofed { lean } else { -lean }]
    }).collect::<Vec<_>>();
    let local = [light.iter().any(|t| t[3] > 0.0), light.iter().any(|t| t[3] < 0.0)];
    let texels: Vec<_> = texels.chain(light.iter().copied()).collect();
    (local != [false; 2] || texels[..width * height].iter().any(|t| t[0] > NONE)).then_some(WaterField {
        min: lo, step, width, height, texels, top: bodies.iter().fold(NONE, |top, v| top.max(v.maximum[1])), local, sea: Vec::new(),
    })
}

/// Splat uniform (water_caustics_generate.slang `CausticGen`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GenUniform {
    /// x tile (m), y focal depth (m), z grid cells, w channel.
    params: [f32; 4],
    /// xyz toward the sun.
    sun: [f32; 4],
    /// x derivative layer, y its level.
    source: [f32; 4],
}

struct CausticMap {
    sampled: wgpu::TextureView,
    /// Single-mip render views, level 0 first.
    levels: Vec<wgpu::TextureView>,
    /// mip_groups[i] reads level i into level i + 1.
    mip_groups: Vec<wgpu::BindGroup>,
}

/// Tidewater's caustic splat over its short waves.
struct WaveSplat {
    pipeline: wgpu::RenderPipeline,
    /// Per map and focal plane.
    planes: [[(wgpu::Buffer, wgpu::BindGroup); 2]; 2],
    waves: CausticWaves,
    /// Per layer, level 0 of the wave derivatives into level 1.
    wave_mips: [wgpu::BindGroup; 2],
}

enum Pattern {
    Waves(WaveSplat),
    Noise(CausticNoise),
}

/// The caustic maps of the water renderers that have no Tidewater maps, in one
/// of the two patterns. Built on first use and when r_waterCausticsNoise changes.
pub(in crate::renderer) struct Generator {
    mip: wgpu::RenderPipeline,
    maps: [CausticMap; 2],
    pattern: Pattern,
}

impl Generator {
    fn new(device: &wgpu::Device, noise: bool) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = Self::build(device, noise);
        let validation = futures_lite::future::block_on(scope.pop());
        match (result, validation) {
            (Err(error), _) => Err(error),
            (Ok(_), Some(error)) => Err(error.to_string()),
            (Ok(generator), None) => Ok(generator),
        }
    }

    fn build(device: &wgpu::Device, noise: bool) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        const SOURCE: &str = include_str!("water_caustics_generate.slang");
        let mip_defines: std::collections::BTreeMap<String, String> = [("WATER_CAUSTIC_MIP".to_owned(), "1".to_owned())].into();
        let stage = |entry, stage, defines: &std::collections::BTreeMap<String, String>, groups: &[&[u32]]| {
            crate::renderer::prepare_slang_stage(device, SOURCE, entry, stage, defines, groups, (1, 1, 1))
                .map_err(|error| format!("{entry}: {error}"))
        };
        let mip_vs = stage("vs_mip", Stage::Vertex, &mip_defines, &[&[0, 1]])?;
        let mip_fs = stage("fs_mip", Stage::Fragment, &mip_defines, &[&[0, 1]])?;

        let splat_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water caustics splat"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1, visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water caustics mip"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        // Caustics.js:110-117: add colour and alpha, no depth or culling.
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add,
        };
        let pipeline = |label, layout: &wgpu::BindGroupLayout, vs: &wgpu::ShaderModule, vs_entry, fs: &wgpu::ShaderModule, fs_entry,
            blend: Option<wgpu::BlendState>, topology| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label), bind_group_layouts: &[Some(layout)], immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label), layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: vs, entry_point: Some(vs_entry), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: fs, entry_point: Some(fs_entry), compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba16Float, blend, write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState { topology, cull_mode: None, ..Default::default() },
                depth_stencil: None, multisample: Default::default(), multiview_mask: None,
                cache: crate::pipeline_cache::get().as_ref(),
            })
        };
        let mip = pipeline("water caustics mip", &mip_layout, &mip_vs, "vs_mip", &mip_fs, "fs_mip",
            None, wgpu::PrimitiveTopology::TriangleList);
        let mip_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water caustics mip sampler"),
            address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let mip_group = |label, source: &wgpu::TextureView| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label), layout: &mip_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&mip_sampler) },
            ],
        });
        let maps: [CausticMap; 2] = std::array::from_fn(|scale| {
            let label = ["water caustics fine", "water caustics broad"][scale];
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: CAUSTIC_SIZE[scale], height: CAUSTIC_SIZE[scale], depth_or_array_layers: 1 },
                mip_level_count: CAUSTIC_MIPS[scale], sample_count: 1, dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let levels: Vec<_> = (0..CAUSTIC_MIPS[scale]).map(|level| texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some(label), base_mip_level: level, mip_level_count: Some(1), ..Default::default()
            })).collect();
            let mip_groups = levels[..levels.len() - 1].iter().map(|source| mip_group(label, source)).collect();
            CausticMap { sampled: texture.create_view(&Default::default()), levels, mip_groups }
        });
        if noise {
            return Ok(Self { mip, maps, pattern: Pattern::Noise(CausticNoise::new(device)?) });
        }
        let splat_vs = stage("vs_splat", Stage::Vertex, &Default::default(), &[&[0, 1, 2]])?;
        let splat_fs = stage("fs_splat", Stage::Fragment, &Default::default(), &[&[0, 1, 2]])?;
        let splat = pipeline("water caustics splat", &splat_layout, &splat_vs, "vs_splat", &splat_fs, "fs_splat",
            Some(wgpu::BlendState { color: add, alpha: add }), wgpu::PrimitiveTopology::TriangleStrip);
        let waves = CausticWaves::new(device)?;
        let wave_mips = std::array::from_fn(|layer| mip_group("water caustics wave mip", &waves.levels[layer][0]));
        let planes = std::array::from_fn(|_| std::array::from_fn(|_| {
            let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("water caustics splat"), size: std::mem::size_of::<GenUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water caustics splat"), layout: &splat_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&waves.derivatives) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&mip_sampler) },
                ],
            });
            (uniform, group)
        }));
        Ok(Self { mip, maps, pattern: Pattern::Waves(WaveSplat { pipeline: splat, planes, waves, wave_mips }) })
    }

    /// One mip level: `group` reads the level above, `target` is drawn.
    fn encode_mip(&self, encoder: &mut wgpu::CommandEncoder, group: &wgpu::BindGroup, target: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water caustics mip"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target, depth_slice: None, resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.mip);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// The waves `dt` seconds on, with the one mip level the splat reads.
    fn encode_waves(&self, splat: &WaveSplat, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, sea: &mut CausticSea, wind: AtmosphericWind, dt: f32) {
        splat.waves.encode(queue, encoder, sea, wind, dt);
        for (group, levels) in splat.wave_mips.iter().zip(&splat.waves.levels) {
            self.encode_mip(encoder, group, &levels[1]);
        }
    }

    /// Caustics.js:124-142,171-180: per scale one clear and two focal planes,
    /// then the mip chain.
    fn encode_maps(&self, splat: &WaveSplat, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, toward_sun: [f32; 3]) {
        for (scale, map) in self.maps.iter().enumerate() {
            for (plane, (uniform, _)) in splat.planes[scale].iter().enumerate() {
                queue.write_buffer(uniform, 0, bytemuck::bytes_of(&GenUniform {
                    params: [CAUSTIC_TILE[scale], CAUSTIC_FOCUS[scale][plane], CAUSTIC_GRID[scale] as f32, plane as f32],
                    sun: [toward_sun[0], toward_sun[1], toward_sun[2], 0.0],
                    source: [CAUSTIC_LAYER[scale] as f32, CAUSTIC_LEVEL[scale], 0.0, 0.0],
                }));
            }
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("water caustics splat"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &map.levels[0], depth_slice: None, resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&splat.pipeline);
                let cells = CAUSTIC_GRID[scale];
                for (_, group) in &splat.planes[scale] {
                    pass.set_bind_group(0, group, &[]);
                    pass.draw(0..2 * (cells + 1), 0..cells);
                }
            }
        }
        self.encode_map_mips(encoder);
    }

    fn encode_map_mips(&self, encoder: &mut wgpu::CommandEncoder) {
        for map in &self.maps {
            for (level, group) in map.mip_groups.iter().enumerate() {
                self.encode_mip(encoder, group, &map.levels[level + 1]);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Source {
    /// The 1x1 fallbacks.
    None,
    /// Tidewater's maps, by its resource generation.
    Tidewater(u64),
    /// Our generator's maps.
    Own,
}

/// Field, caustic maps, sampler and uniform, shared by the world receiver group
/// and the model lighting group. Clones share the GPU handles.
#[derive(Clone)]
pub(in crate::renderer) struct WaterCausticsBinding {
    field_view: wgpu::TextureView,
    fine_view: wgpu::TextureView,
    broad_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    pub(in crate::renderer) uniform: wgpu::Buffer,
    placement: Option<Placement>,
    source: Source,
    generator: Option<Arc<Generator>>,
    generator_failed: bool,
    /// r_waterCausticsNoise, as the generator was last wanted.
    noise: bool,
    /// Toward the light while lit (overhead without a sun), for the generator.
    lit_sun: Option<[f32; 3]>,
    sea_beds: Option<Arc<SeaBeds>>,
    sea_beds_shown: bool,
    /// Changes whenever a view changes; models rebind on a new value.
    generation: u64,
    clock: Clock,
}

/// When the generator's waves and maps are next due.
#[derive(Clone)]
struct Clock {
    sea: CausticSea,
    last: Option<std::time::Instant>,
    /// Seconds since the waves last moved.
    pending: f32,
    /// The noise's time.
    seconds: f64,
    /// The maps still show the waves before the last ones.
    maps_due: bool,
}

fn texture(device: &wgpu::Device, label: &str, size: (u32, u32), format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl WaterCausticsBinding {
    /// 1x1 fallbacks and a zero (disabled) uniform.
    pub(in crate::renderer) fn new(device: &wgpu::Device) -> Self {
        let field = texture(device, "water caustics field fallback", (1, 1), wgpu::TextureFormat::Rgba32Float);
        let map = texture(device, "water caustics map fallback", (1, 1), wgpu::TextureFormat::Rgba16Float);
        // Tidewater's smpAnisoRepeat.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water caustics sampler"),
            address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 8,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water caustics uniform"),
            size: std::mem::size_of::<WaterCausticsUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let map_view = map.create_view(&Default::default());
        Self {
            field_view: field.create_view(&Default::default()),
            fine_view: map_view.clone(), broad_view: map_view,
            sampler, uniform, placement: None, source: Source::None,
            generator: None, generator_failed: false, noise: false, lit_sun: None, sea_beds: None, sea_beds_shown: true,
            generation: NEXT_GENERATION.fetch_add(1, Ordering::Relaxed),
            clock: Clock { sea: CausticSea::new(), last: None, pending: 0.0, seconds: 0.0, maps_due: false },
        }
    }

    /// Field (unfilterable RGBA32F), fine map, broad map, sampler, uniform at
    /// `base..base + 5`.
    pub(in crate::renderer) fn layout_entries(base: u32, visibility: wgpu::ShaderStages) -> Vec<wgpu::BindGroupLayoutEntry> {
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding, visibility,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
            },
            count: None,
        };
        vec![
            texture(base, false),
            texture(base + 1, true),
            texture(base + 2, true),
            wgpu::BindGroupLayoutEntry { binding: base + 3, visibility,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            wgpu::BindGroupLayoutEntry { binding: base + 4, visibility,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None },
        ]
    }

    pub(in crate::renderer) fn entries(&self, base: u32) -> Vec<wgpu::BindGroupEntry<'_>> {
        vec![
            wgpu::BindGroupEntry { binding: base, resource: wgpu::BindingResource::TextureView(&self.field_view) },
            wgpu::BindGroupEntry { binding: base + 1, resource: wgpu::BindingResource::TextureView(&self.fine_view) },
            wgpu::BindGroupEntry { binding: base + 2, resource: wgpu::BindingResource::TextureView(&self.broad_view) },
            wgpu::BindGroupEntry { binding: base + 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            wgpu::BindGroupEntry { binding: base + 4, resource: self.uniform.as_entire_binding() },
        ]
    }

    pub(in crate::renderer) fn generation(&self) -> u64 {
        self.generation
    }

    pub(in crate::renderer) fn has_field(&self) -> bool {
        self.placement.is_some()
    }

    /// Installs a map's field (None on unload or a map without water). Returns
    /// whether the views changed (rebind the receiver group).
    pub(in crate::renderer) fn install(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, field: Option<WaterField>) -> bool {
        self.sea_beds = None;
        self.sea_beds_shown = true;
        let Some(field) = field else {
            if self.placement.take().is_none() {
                return false;
            }
            let fallback = texture(device, "water caustics field fallback", (1, 1), wgpu::TextureFormat::Rgba32Float);
            self.field_view = fallback.create_view(&Default::default());
            self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            return true;
        };
        let size = (field.width as u32, field.height as u32 * 2);
        let texture_field = texture(device, "water caustics field", size, wgpu::TextureFormat::Rgba32Float);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture_field, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&field.texels),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * 16), rows_per_image: Some(size.1) },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
        self.field_view = texture_field.create_view(&Default::default());
        self.placement = Some(Placement { min: field.min, step: field.step, width: field.width, height: field.height, top: field.top, local: field.local });
        if !field.sea.is_empty() {
            let mut texels = field.texels;
            texels.truncate(field.width * field.height);
            texels.shrink_to_fit();
            self.sea_beds = Some(Arc::new(SeaBeds { texture: texture_field, texels, sea: field.sea }));
            self.sea_beds_shown = true;
        }
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// Whether the bed of the sea has these caustics, beside that of the lakes: not while Tidewater lights it.
    pub(in crate::renderer) fn set_sea_beds(&mut self, queue: &wgpu::Queue, shown: bool) {
        if self.sea_beds_shown == shown { return; }
        self.sea_beds_shown = shown;
        let (Some(beds), Some(placement)) = (&self.sea_beds, self.placement) else { return };
        // A bottom above everything: no point lies in this water (water_caustic_light.slang waterCausticBed).
        let texels: Vec<[f32; 4]> = beds.texels.iter().zip(&beds.sea)
            .map(|(&[open, near, bottom, stop], &sea)| [open, near, if sea && !shown { -NONE } else { bottom }, stop]).collect();
        let (width, height) = (placement.width as u32, placement.height as u32);
        queue.write_texture(
            beds.texture.as_image_copy(), bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 16), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }

    /// Per frame, while the effect is on: binds Tidewater's caustic maps when
    /// `tidewater` gives them (fine, broad, resource generation), otherwise
    /// the generator's (built here on first use, as `noise` or waves). Returns whether the views
    /// changed (rebind the receiver group).
    pub(in crate::renderer) fn select_source(&mut self, device: &wgpu::Device,
        tidewater: Option<(&wgpu::TextureView, &wgpu::TextureView, u64)>, noise: bool) -> bool {
        if self.noise != noise {
            self.noise = noise;
            self.generator_failed = false;
            // The bound views stay valid until the new ones replace them below.
            if self.generator.take().is_some() && self.source == Source::Own { self.source = Source::None; }
            (self.clock.last, self.clock.maps_due) = (None, false);
        }
        let (wanted, fine, broad) = if let Some((fine, broad, generation)) = tidewater {
            (Source::Tidewater(generation), fine.clone(), broad.clone())
        } else {
            if self.generator.is_none() && !self.generator_failed {
                match Generator::new(device, noise) {
                    Ok(generator) => self.generator = Some(Arc::new(generator)),
                    Err(error) => {
                        log::warn!("r_waterReflectedLight, r_waterCaustics: caustic generator unavailable: {error}");
                        self.generator_failed = true;
                    }
                }
            }
            let Some(generator) = &self.generator else {
                return false;
            };
            (Source::Own, generator.maps[0].sampled.clone(), generator.maps[1].sampled.clone())
        };
        if self.source == wanted {
            return false;
        }
        self.fine_view = fine;
        self.broad_view = broad;
        self.source = wanted;
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// Moves the generator's waves and maps, when they are the bound source and
    /// the light is on: `CAUSTIC_RATE` times a second, the two in separate frames
    /// where the frame rate allows. Encode before the world and model passes.
    pub(in crate::renderer) fn encode(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, wind: AtmosphericWind) {
        if self.source != Source::Own {
            return;
        }
        if let (Some(generator), Some(sun)) = (&self.generator, self.lit_sun) {
            let clock = &mut self.clock;
            let now = std::time::Instant::now();
            let first = clock.last.is_none();
            // Water that was off or out of sight goes on where it stopped.
            let dt = clock.last.replace(now).map_or(0.0, |last| (now - last).as_secs_f32().min(0.25));
            clock.pending += dt;
            let due = first || clock.pending * CAUSTIC_RATE >= 1.0;
            let splat = match &generator.pattern {
                Pattern::Waves(splat) => splat,
                Pattern::Noise(noise) => {
                    if due {
                        clock.seconds += f64::from(std::mem::take(&mut clock.pending));
                        let (z, x) = wind.direction.to_radians().sin_cos();
                        noise.encode(queue, encoder, [&generator.maps[0].levels[0], &generator.maps[1].levels[0]], clock.seconds, [x, z]);
                        generator.encode_map_mips(encoder);
                    }
                    return;
                }
            };
            if std::mem::take(&mut clock.maps_due) {
                generator.encode_maps(splat, queue, encoder, sun);
            } else if due {
                generator.encode_waves(splat, queue, encoder, &mut clock.sea, wind, std::mem::take(&mut clock.pending));
                if first || dt * CAUSTIC_RATE * 2.0 >= 1.0 {
                    generator.encode_maps(splat, queue, encoder, sun);
                } else {
                    clock.maps_due = true;
                }
            }
        }
    }

    /// Per frame: `light` is (direction the light travels, linear radiance),
    /// None disables the lookup. `strength` is r_waterReflectedLight, `reach`
    /// r_waterReflectedLightReach in metres, `bed` r_waterCaustics. `sunless`:
    /// the map has no sun at all, so its open water takes the local light too.
    pub(in crate::renderer) fn write(&mut self, queue: &wgpu::Queue, light: Option<([f32; 3], [f32; 3])>, sunless: bool,
        strength: f32, reach: f32, bed: f32) {
        let strength = strength * REFLECTED_STRENGTH;
        // Both effects off: nothing reads the maps, so `encode` must not draw them either.
        let placement = self.placement.filter(|_| self.source != Source::None && (strength > 0.0 || bed > 0.0));
        let sun = light.and_then(|(travel, radiance)| {
            let toward = glam::Vec3::from_array(travel).try_normalize().map(|d| -d)?;
            // Below ~1 degree the mirrored ray runs along the water.
            (toward.y > 0.0175).then_some((toward, radiance))
        });
        let lit = placement.map(|placement| (placement, placement.local[0] || sunless && placement.local[1]))
            .filter(|&(_, local)| local || sun.is_some());
        let Some((placement, local)) = lit else {
            if self.lit_sun.take().is_some() {
                queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&WaterCausticsUniform::default()));
            }
            return;
        };
        let (toward, radiance) = sun.unwrap_or((glam::Vec3::Y, [0.0; 3]));
        // Schlick, water F0 0.02, at the sun's incidence on the mean surface.
        let fresnel = 0.02 + 0.98 * (1.0 - toward.y).powi(5);
        // Fade in over 1..3.5 degrees instead of popping at the horizon.
        let horizon = ((toward.y - 0.0175) / 0.0435).clamp(0.0, 1.0);
        let gain = fresnel * strength * horizon;
        let uniform = WaterCausticsUniform {
            sun: [toward.x, toward.y, toward.z, f32::from(u8::from(sun.is_some()))],
            radiance: [radiance[0] * gain, radiance[1] * gain, radiance[2] * gain, BED_STRENGTH * bed * horizon],
            field: [placement.min[0], placement.min[1], placement.step, OCEAN_UNITS_PER_METER],
            shape: [placement.width as f32, placement.height as f32,
                if strength > 0.0 { reach * OCEAN_UNITS_PER_METER } else { 0.0 }, placement.top],
            local: if local { [LOCAL_REFLECTANCE * strength, f32::from(u8::from(sunless)), LOCAL_BED * bed, 0.0] } else { [0.0; 4] },
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        self.lit_sun = Some(toward.to_array());
    }
}
