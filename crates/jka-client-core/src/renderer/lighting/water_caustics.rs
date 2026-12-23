//! Reflected water light: sunlight mirrored by map water onto the world and the
//! models above it, as moving caustics (r_waterReflectedLight).
//!
//! There is no upstream reference for reflected caustics (OpenJK/rend2 have
//! none; Tidewater, Blue Water and Source light only submerged receivers), so
//! the transport is our own approximation; the caustic shape is Tidewater's:
//!
//! * a top-down field, built once per map from the BSP water brushes, holds the
//!   water height where the water is open to the sky (R) and the height of the
//!   nearest water within the largest reach (G);
//! * the receiver mirrors the light direction in the water plane, walks back to
//!   the water point it came from and reads Tidewater's two caustic maps there
//!   (fine 7.1 m tile with focal planes at 1.2 / 4 m, broad 33.3 m at 3 / 9 m),
//!   with the reflected path length mapped to Tidewater's refracted depth;
//! * with r_oceanType 5 the maps are Tidewater's own, rasterised from its FFT
//!   ocean; otherwise `Generator` rasterises them with Tidewater's splat from a
//!   set of analytic periodic waves (water_caustics_generate.slang);
//! * the light is the relit or authored sun times the water's Fresnel
//!   reflectance at the sun's angle, added to the receiver's light.
//!
//! Approximations: open-sky cover is tested straight up, not along the sun,
//! nothing tests the path from the water to the receiver, and the analytic wave
//! set stands in for the ocean when Tidewater is not running.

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

// Tidewater's caustic maps (ocean/tidewater/lighting.rs, Caustics.js:32-62):
// [fine, broad] size, mips, splat grid, tile (m) and focal depths (m).
const CAUSTIC_SIZE: [u32; 2] = [512, 256];
const CAUSTIC_MIPS: [u32; 2] = [10, 9];
const CAUSTIC_GRID: [u32; 2] = [436, 218];
const CAUSTIC_TILE: [f32; 2] = [7.1, 33.3];
const CAUSTIC_FOCUS: [[f32; 2]; 2] = [[1.2, 4.0], [3.0, 9.0]];
/// Analytic wave set (ours): count, the largest wave number per tile, and the
/// RMS surface curvature (1/m) at 4.5 m/s wind. The fine set folds near its far
/// focal plane like a light chop; the broad set only modulates.
const WAVE_COUNT: usize = 12;
const WAVE_MAX_NUMBER: [f32; 2] = [10.0, 8.0];
const WAVE_CURVATURE: [f32; 2] = [1.4, 0.45];
/// Spread of the wave directions either side of the wind.
const WAVE_SPREAD_DEGREES: f32 = 80.0;

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

/// Shader-side `WaterCaustics` (water_caustics.slang, model_lighting_resources.slang).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(in crate::renderer) struct WaterCausticsUniform {
    /// xyz toward the light (renderer space, unit), w 1 while lit.
    pub sun: [f32; 4],
    /// rgb light x Fresnel reflectance x strength.
    pub radiance: [f32; 4],
    /// xy field origin (renderer x, z), z texel size, w map units per metre.
    pub field: [f32; 4],
    /// xy field texel counts, z reach (units).
    pub shape: [f32; 4],
}

/// CPU water field: RG per texel, see the module comment.
pub(in crate::renderer) struct WaterField {
    pub min: [f32; 2],
    pub step: f32,
    pub width: usize,
    pub height: usize,
    pub texels: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, PartialEq)]
struct Placement {
    min: [f32; 2],
    step: f32,
    width: usize,
    height: usize,
}

/// Texel indices overlapped by `lo..hi` along an axis.
fn span(origin: f32, step: f32, count: usize, lo: f32, hi: f32) -> std::ops::Range<usize> {
    let first = ((lo - origin) / step).floor().max(0.0) as usize;
    let last = (((hi - origin) / step).ceil().max(0.0) as usize).min(count);
    first.min(count)..last
}

/// Builds the field from the water brushes (renderer coordinates) and the
/// weather blockers (JKA coordinates). None when the map has no water.
pub(in crate::renderer) fn build_field(water: &[WaterVolume], cover: Option<&WeatherOcclusionSource>) -> Option<WaterField> {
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

    // Water under a drawn roof, or inside a solid that crosses its surface,
    // reflects no sky light.
    let mut covered = vec![false; width * height];
    if let Some(source) = cover {
        for brush in &source.brushes {
            // JKA (x, y) is renderer (x, -z).
            for z in span(lo[1], step, height, -brush.maxs_xy[1], -brush.mins_xy[1]) {
                for x in span(lo[0], step, width, brush.mins_xy[0], brush.maxs_xy[0]) {
                    let offset = z * width + x;
                    let h = level[offset];
                    if h <= NONE || covered[offset] {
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
                    let crosses = lower <= h + 1.0 && upper > h + 1.0;
                    let roof = brush.drawn_underside && lower > h && lower < h + COVER_REACH;
                    covered[offset] = crosses || roof;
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
                    if h <= NONE || covered[offset] {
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
                    covered[offset] = y > h + 1.0 && y < h + COVER_REACH;
                }
            }
        }
    }

    // G: the nearest water's height (two-pass chamfer), within the field pad.
    let mut distance = vec![f32::INFINITY; width * height];
    let mut source_level = vec![NONE; width * height];
    for (i, &h) in level.iter().enumerate() {
        if h > NONE {
            distance[i] = 0.0;
            source_level[i] = h;
        }
    }
    let diagonal = std::f32::consts::SQRT_2;
    let relax = |distance: &mut [f32], source_level: &mut [f32], at: usize, from: usize, cost: f32| {
        let candidate = distance[from] + cost;
        if candidate < distance[at] {
            distance[at] = candidate;
            source_level[at] = source_level[from];
        }
    };
    for z in 0..height {
        for x in 0..width {
            let at = z * width + x;
            if x > 0 { relax(&mut distance, &mut source_level, at, at - 1, 1.0); }
            if z > 0 {
                relax(&mut distance, &mut source_level, at, at - width, 1.0);
                if x > 0 { relax(&mut distance, &mut source_level, at, at - width - 1, diagonal); }
                if x + 1 < width { relax(&mut distance, &mut source_level, at, at - width + 1, diagonal); }
            }
        }
    }
    for z in (0..height).rev() {
        for x in (0..width).rev() {
            let at = z * width + x;
            if x + 1 < width { relax(&mut distance, &mut source_level, at, at + 1, 1.0); }
            if z + 1 < height {
                relax(&mut distance, &mut source_level, at, at + width, 1.0);
                if x + 1 < width { relax(&mut distance, &mut source_level, at, at + width + 1, diagonal); }
                if x > 0 { relax(&mut distance, &mut source_level, at, at + width - 1, diagonal); }
            }
        }
    }
    let texels = (0..width * height).map(|i| {
        let open = if level[i] > NONE && !covered[i] { level[i] } else { NONE };
        let nearest = if distance[i] * step <= FIELD_PAD { source_level[i] } else { NONE };
        [open, nearest]
    }).collect::<Vec<_>>();
    texels.iter().any(|t| t[0] > NONE).then_some(WaterField { min: lo, step, width, height, texels })
}

/// Splat uniform (water_caustics_generate.slang `CausticGen`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GenUniform {
    /// xy wave vector (rad/m), z amplitude (m), w phase.
    waves: [[f32; 4]; WAVE_COUNT],
    /// x tile (m), y focal depth (m), z grid cells, w channel.
    params: [f32; 4],
    /// xyz toward the sun.
    sun: [f32; 4],
}

fn fract(v: f32) -> f32 {
    v - v.floor()
}

/// The analytic waves of one map scale at `seconds`: integer wave numbers per
/// tile keep the map periodic, directions spread around the wind (`wind` is the
/// angle in the renderer xz plane), amplitudes give every wave the same
/// curvature, phases follow deep-water dispersion.
fn wave_set(scale: usize, wind: f32, curvature: f32, seconds: f64) -> [[f32; 4]; WAVE_COUNT] {
    use std::f64::consts::TAU;
    let tile = CAUSTIC_TILE[scale];
    let per_wave = curvature * (2.0 / WAVE_COUNT as f32).sqrt();
    std::array::from_fn(|i| {
        let i_f = i as f32;
        let number = 2.0 + (WAVE_MAX_NUMBER[scale] - 2.0) * fract(i_f * 0.618_034 + 0.31);
        let spread = (fract(i_f * 0.754_877_7 + 0.17 + scale as f32 * 0.5) * 2.0 - 1.0) * WAVE_SPREAD_DEGREES.to_radians();
        let angle = wind + spread;
        let mut m = [(number * angle.cos()).round(), (number * angle.sin()).round()];
        if m == [0.0, 0.0] {
            m[0] = angle.cos().signum();
        }
        let k = m.map(|v| v * std::f32::consts::TAU / tile);
        let length = (k[0] * k[0] + k[1] * k[1]).sqrt();
        let omega = (9.81 * f64::from(length)).sqrt();
        let phase0 = TAU * f64::from(fract(i_f * 0.381_966 + scale as f32 * 0.29));
        let phase = (phase0 - omega * seconds).rem_euclid(TAU) as f32;
        [k[0], k[1], per_wave / (length * length), phase]
    })
}

struct CausticMap {
    sampled: wgpu::TextureView,
    uniforms: [wgpu::Buffer; 2],
    splat_groups: [wgpu::BindGroup; 2],
    /// Single-mip render views, level 0 first.
    levels: Vec<wgpu::TextureView>,
    /// mip_groups[i] reads level i into level i + 1.
    mip_groups: Vec<wgpu::BindGroup>,
}

/// Tidewater's caustic splat over analytic waves, for the water renderers
/// that have no Tidewater maps. Built on first use.
pub(in crate::renderer) struct Generator {
    splat: wgpu::RenderPipeline,
    mip: wgpu::RenderPipeline,
    maps: [CausticMap; 2],
}

impl Generator {
    fn new(device: &wgpu::Device) -> Result<Self, String> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = Self::build(device);
        let validation = futures_lite::future::block_on(scope.pop());
        match (result, validation) {
            (Err(error), _) => Err(error),
            (Ok(_), Some(error)) => Err(error.to_string()),
            (Ok(generator), None) => Ok(generator),
        }
    }

    fn build(device: &wgpu::Device) -> Result<Self, String> {
        use crate::slang_runtime::Stage;
        use wgpu::util::DeviceExt;
        const SOURCE: &str = include_str!("water_caustics_generate.slang");
        let mip_defines: std::collections::BTreeMap<String, String> = [("WATER_CAUSTIC_MIP".to_owned(), "1".to_owned())].into();
        let stage = |entry, stage, defines: &std::collections::BTreeMap<String, String>, groups: &[&[u32]]| {
            crate::renderer::prepare_slang_stage(device, SOURCE, entry, stage, defines, groups, (1, 1, 1))
                .map_err(|error| format!("{entry}: {error}"))
        };
        let splat_vs = stage("vs_splat", Stage::Vertex, &Default::default(), &[&[0]])?;
        let splat_fs = stage("fs_splat", Stage::Fragment, &Default::default(), &[&[0]])?;
        let mip_vs = stage("vs_mip", Stage::Vertex, &mip_defines, &[&[0, 1]])?;
        let mip_fs = stage("fs_mip", Stage::Fragment, &mip_defines, &[&[0, 1]])?;

        let splat_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water caustics splat"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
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
        let splat = pipeline("water caustics splat", &splat_layout, &splat_vs, "vs_splat", &splat_fs, "fs_splat",
            Some(wgpu::BlendState { color: add, alpha: add }), wgpu::PrimitiveTopology::TriangleStrip);
        let mip = pipeline("water caustics mip", &mip_layout, &mip_vs, "vs_mip", &mip_fs, "fs_mip",
            None, wgpu::PrimitiveTopology::TriangleList);
        let mip_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water caustics mip sampler"),
            address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let maps = std::array::from_fn(|scale| {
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
            let uniforms: [wgpu::Buffer; 2] = std::array::from_fn(|_| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label), contents: bytemuck::bytes_of(&GenUniform::zeroed()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }));
            let splat_groups = std::array::from_fn(|plane| device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label), layout: &splat_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms[plane].as_entire_binding() }],
            }));
            let mip_groups = levels[..levels.len() - 1].iter().map(|source| device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label), layout: &mip_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&mip_sampler) },
                ],
            })).collect();
            CausticMap { sampled: texture.create_view(&Default::default()), uniforms, splat_groups, levels, mip_groups }
        });
        Ok(Self { splat, mip, maps })
    }

    /// Caustics.js:124-142,171-180: per scale one clear and two focal planes,
    /// then the mip chain.
    fn encode(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, seconds: f64, toward_sun: [f32; 3], wind: AtmosphericWind) {
        let speed = wind.speed / OCEAN_UNITS_PER_METER;
        let roughness = (0.55 + 0.1 * speed).clamp(0.6, 1.5);
        // JKA (x, y) is renderer (x, -z).
        let angle = -wind.direction.to_radians();
        for (scale, map) in self.maps.iter().enumerate() {
            let waves = wave_set(scale, angle, WAVE_CURVATURE[scale] * roughness, seconds);
            for plane in 0..2 {
                queue.write_buffer(&map.uniforms[plane], 0, bytemuck::bytes_of(&GenUniform {
                    waves,
                    params: [CAUSTIC_TILE[scale], CAUSTIC_FOCUS[scale][plane], CAUSTIC_GRID[scale] as f32, plane as f32],
                    sun: [toward_sun[0], toward_sun[1], toward_sun[2], 0.0],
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
                pass.set_pipeline(&self.splat);
                let cells = CAUSTIC_GRID[scale];
                for group in &map.splat_groups {
                    pass.set_bind_group(0, group, &[]);
                    pass.draw(0..2 * (cells + 1), 0..cells);
                }
            }
            for (level, group) in map.mip_groups.iter().enumerate() {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("water caustics mip"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &map.levels[level + 1], depth_slice: None, resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&self.mip);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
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
    /// Toward the light while lit, for the generator.
    lit_sun: Option<[f32; 3]>,
    /// Changes whenever a view changes; models rebind on a new value.
    generation: u64,
    started: std::time::Instant,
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
        let field = texture(device, "water caustics field fallback", (1, 1), wgpu::TextureFormat::Rg32Float);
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
            generator: None, generator_failed: false, lit_sun: None,
            generation: NEXT_GENERATION.fetch_add(1, Ordering::Relaxed),
            started: std::time::Instant::now(),
        }
    }

    /// Field (unfilterable RG32F), fine map, broad map, sampler, uniform at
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
        let Some(field) = field else {
            if self.placement.take().is_none() {
                return false;
            }
            let fallback = texture(device, "water caustics field fallback", (1, 1), wgpu::TextureFormat::Rg32Float);
            self.field_view = fallback.create_view(&Default::default());
            self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            return true;
        };
        let size = (field.width as u32, field.height as u32);
        let texture_field = texture(device, "water caustics field", size, wgpu::TextureFormat::Rg32Float);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &texture_field, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&field.texels),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * 8), rows_per_image: Some(size.1) },
            wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        );
        self.field_view = texture_field.create_view(&Default::default());
        self.placement = Some(Placement { min: field.min, step: field.step, width: field.width, height: field.height });
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// Per frame, while the effect is on: binds Tidewater's caustic maps when
    /// `tidewater` gives them (fine, broad, resource generation), otherwise
    /// the generator's (built here on first use). Returns whether the views
    /// changed (rebind the receiver group).
    pub(in crate::renderer) fn select_source(&mut self, device: &wgpu::Device,
        tidewater: Option<(&wgpu::TextureView, &wgpu::TextureView, u64)>) -> bool {
        let (wanted, fine, broad) = if let Some((fine, broad, generation)) = tidewater {
            (Source::Tidewater(generation), fine.clone(), broad.clone())
        } else {
            if self.generator.is_none() && !self.generator_failed {
                match Generator::new(device) {
                    Ok(generator) => self.generator = Some(Arc::new(generator)),
                    Err(error) => {
                        log::warn!("r_waterReflectedLight: caustic generator unavailable: {error}");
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

    /// Rasterises the generator's maps for this frame, when they are the bound
    /// source and the light is on. Encode before the world and model passes.
    pub(in crate::renderer) fn encode(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, wind: AtmosphericWind) {
        if self.source != Source::Own {
            return;
        }
        if let (Some(generator), Some(sun)) = (&self.generator, self.lit_sun) {
            let seconds = self.started.elapsed().as_secs_f64();
            generator.encode(queue, encoder, seconds, sun, wind);
        }
    }

    /// Per frame: `light` is (direction the light travels, linear radiance),
    /// None disables the lookup. `strength` is r_waterReflectedLight, `reach`
    /// r_waterReflectedLightReach in metres.
    pub(in crate::renderer) fn write(&mut self, queue: &wgpu::Queue, light: Option<([f32; 3], [f32; 3])>, strength: f32, reach: f32) {
        let lit = self.placement.filter(|_| self.source != Source::None).zip(light).and_then(|(placement, (travel, radiance))| {
            let toward = glam::Vec3::from_array(travel).try_normalize().map(|d| -d)?;
            // Below ~1 degree the mirrored ray runs along the water.
            (toward.y > 0.0175).then_some((placement, toward, radiance))
        });
        let Some((placement, toward, radiance)) = lit else {
            if self.lit_sun.take().is_some() {
                queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&WaterCausticsUniform::default()));
            }
            return;
        };
        // Schlick, water F0 0.02, at the sun's incidence on the mean surface.
        let fresnel = 0.02 + 0.98 * (1.0 - toward.y).powi(5);
        // Fade in over 1..3.5 degrees instead of popping at the horizon.
        let horizon = ((toward.y - 0.0175) / 0.0435).clamp(0.0, 1.0);
        let gain = fresnel * strength * horizon;
        let uniform = WaterCausticsUniform {
            sun: [toward.x, toward.y, toward.z, 1.0],
            radiance: [radiance[0] * gain, radiance[1] * gain, radiance[2] * gain, 0.0],
            field: [placement.min[0], placement.min[1], placement.step, OCEAN_UNITS_PER_METER],
            shape: [placement.width as f32, placement.height as f32, reach * OCEAN_UNITS_PER_METER, 0.0],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        self.lit_sun = Some(toward.to_array());
    }
}
