//! Host side of the Fluid Ninja Live Snow blizzard (Snow level "PARTICLES 50m
//! passive - blizzard", NS_PASSIVE_Blizzard), which replaces the legacy flakes
//! for JKA snow weather when the private Ninja build provides it. JKA sand
//! weather runs the same system as the Sand level's "PARTICLES 50m passive -
//! dust" (NS_PASSIVE_SandStorm) with that level's values (`LevelValues`). The provider
//! owns the Slang (spawn/update ported from UE's generated GPU HLSL, and the
//! sprite material) and the TilingCurl16 field; this module owns the particle
//! storage, the per-tick dispatch and the sprite pipeline.
//!
//! Host adapters (DinurdoJK-ninja docs/SNOW_WEATHER_PORT.md, Step 4):
//! - Emitter owner: the camera (the stage pawn), plus the component's
//!   RelativeLocation (0, 0, 100) cm; Sand (0, 0, 280) cm.
//! - Tick rate: UE ticks the GPU emitter once per engine frame and AddVelocity
//!   adds a fixed amount per tick, so the look depends on the frame rate. As for
//!   the Coast whitewater, the host accumulates frame time and ticks at most at
//!   the reference PIE rate (~50 Hz); between ticks the sprites are drawn
//!   advanced along their velocity by the time since the last tick.
//! - Particles that fall onto the rain cover die; those the wind carries in
//!   under it live on in the air there (`field::build_air_gaps`).
//! - AtmosphericLightColor: the active sun colour * intensity / 255.
//!   Snow takes its brightness only, and `r_snowGroundColor` replaces the authored
//!   cyan ParticleInitColor, so flakes match the ground snow (user, 2026-12-21).
//! - Horizontal motion: flakes ride the JKA weather wind (direction, speed,
//!   gusts) instead of the authored per-tick XY push, which drove them far
//!   faster than the wind.
//! - CurlNoiseForce strength: grows with wind speed and gust strength, up to
//!   the authored value in a gale (`curl_scale`).
//! - `r_snowFlakeBatch`: one simulated flake is drawn several times, clustered.
//! - `r_snowFlakeCull`: a compute pass lists the flakes in view each frame.
use crate::camera::Camera;
use crate::pipeline_jobs::{hash_config, PipelineJobKey, PipelineJobManager};
use crate::slang_runtime::Stage;

use super::rain::WeatherOcclusionInfo;
use jka_ninja::SnowLevel;

const PARTICLE_BYTES: u64 = 64;
const PARAMS_BYTES: u64 = 96;
const ARGS_BYTES: u64 = 52;
const DRAW_BYTES: u64 = 64;
const CULL_ARGS_BYTES: u64 = 16;
/// Particle pool step; the pool grows with `r_snowFlakeDensity` (`capacity_for`).
const CAPACITY_STEP: u32 = 65_536;
/// What the two levels author differently on the host side.
struct LevelValues {
    /// User.SpawnRate.
    spawn_rate: f32,
    /// The level's "Light Source" DirectionalLight, lux.
    sun_lux: f32,
    /// Speed the authored curl force gives a particle by the end of its life (m/s).
    curl_swirl_mps: f32,
    /// Particle component RelativeLocation Z under the NinjaLiveComponent.
    owner_offset_cm: f32,
}
/// Snow: sun colour 203/231/255 (PIE query C:/UE/snow_runtime.txt).
const SNOW: LevelValues = LevelValues { spawn_rate: 50_000.0, sun_lux: 3.5, curl_swirl_mps: 29.0, owner_offset_cm: 100.0 };
/// Sand: white sun, CurlNoiseStrength 2000 against Snow's 10000.
const SAND: LevelValues = LevelValues { spawn_rate: 30_000.0, sun_lux: 4.0, curl_swirl_mps: 5.8, owner_offset_cm: 280.0 };
fn values(level: SnowLevel) -> &'static LevelValues {
    match level { SnowLevel::Snow => &SNOW, SnowLevel::Sand => &SAND }
}
/// The host's reference sun intensity.
const HOST_REFERENCE_SUN: f32 = 250.0;
const MIN_TICK_SECONDS: f32 = 1.0 / 50.0;
const MAX_PENDING_SECONDS: f32 = 0.25;
/// CurlNoiseForce pans (1,0,0) * Time * 125 * .001 texture lengths per second:
/// the lookup repeats exactly every 8 s.
const CURL_PAN_PERIOD: f32 = 8.0;
const CM_PER_UNIT: f32 = 2.54;
const EMITTER_SEED: u32 = 0x5b1a_7c3d;
/// Byte offsets into the argument buffer (snow_blizzard_sim.slang `bz_args`).
const UPDATE_ARGS: u64 = 0;
const SPAWN_ARGS: u64 = 12;
const DRAW_ARGS: u64 = 24;
const CULL_DISPATCH_ARGS: u64 = 40;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Sorted bindings per group, for the Slang binding remap.
const SIM_GROUPS: &[&[u32]] = &[&[0, 1, 2, 3, 4, 5, 6, 7], &[0]];
const DRAW_GROUPS: &[&[u32]] = &[&[0, 1, 2, 3, 4], &[0, 1, 2, 3, 7]];
const CULL_GROUPS: &[&[u32]] = &[&[0, 1, 2, 3, 4], &[0, 1, 4, 5, 6]];

/// Live flakes at SpawnRate x density x the longest lifetime (.5 s), plus room
/// for a long frame of births, in whole steps.
fn capacity_for(level: SnowLevel, density: f32) -> u32 {
    let flakes = values(level).spawn_rate * density.clamp(0.0, super::SNOW_FLAKE_DENSITY_MAX) * 0.65;
    (flakes as u32).div_ceil(CAPACITY_STEP).max(1) * CAPACITY_STEP
}

/// The weather field as the shaders take it: min x/z and inverse extent, texels.
fn field_of(occlusion: Option<WeatherOcclusionInfo>) -> ([f32; 4], [u32; 2]) {
    occlusion.map_or(([0.0; 4], [0; 2]), |info| (
        [info.min_xz[0], info.min_xz[1], info.inv_extent_xz[0], info.inv_extent_xz[1]],
        [info.width, info.height],
    ))
}

/// Swirl speed for this wind, as a share of the authored curl: a breeze stirs
/// the snow gently, gusty and strong winds much more.
fn curl_scale(level: SnowLevel, wind: crate::ocean::OceanWind, seconds: f32) -> f32 {
    let wind = wind.sanitize();
    let [x, z] = wind.at(seconds);
    let speed = x.hypot(z) / crate::ocean::OCEAN_UNITS_PER_METER;
    ((0.5 + speed * (0.3 + wind.gust)) / values(level).curl_swirl_mps).clamp(0.015, 1.0)
}

/// The cull pass's visible-flake list, one index per simulated flake.
fn visible_buffer(device: &wgpu::Device, capacity: u32) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Ninja snow blizzard visible"),
        size: u64::from(capacity) * 4,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

fn particle_buffers(device: &wgpu::Device, capacity: u32) -> [wgpu::Buffer; 2] {
    ["Ninja snow blizzard particles A", "Ninja snow blizzard particles B"].map(|label| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: u64::from(capacity) * PARTICLE_BYTES,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        })
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_groups(
    device: &wgpu::Device, layout: &wgpu::BindGroupLayout, buffers: &[wgpu::Buffer; 2], draw_uniform: &wgpu::Buffer,
    weather_height: &wgpu::TextureView, air_gaps: &wgpu::TextureView, visible: &wgpu::Buffer,
) -> [wgpu::BindGroup; 2] {
    std::array::from_fn(|index| device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ninja snow blizzard sprites"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: buffers[index].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: draw_uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(weather_height) },
            wgpu::BindGroupEntry { binding: 3, resource: visible.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(air_gaps) },
        ],
    }))
}

#[allow(clippy::too_many_arguments)]
fn cull_groups(
    device: &wgpu::Device, layout: &wgpu::BindGroupLayout, buffers: &[wgpu::Buffer; 2], draw_uniform: &wgpu::Buffer,
    counters: &wgpu::Buffer, visible: &wgpu::Buffer, cull_args: &wgpu::Buffer,
) -> [wgpu::BindGroup; 2] {
    std::array::from_fn(|index| device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ninja snow blizzard cull"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: buffers[index].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: draw_uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: counters.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 5, resource: visible.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 6, resource: cull_args.as_entire_binding() },
        ],
    }))
}

struct SimPipelines {
    begin: wgpu::ComputePipeline,
    update: wgpu::ComputePipeline,
    spawn: wgpu::ComputePipeline,
    end: wgpu::ComputePipeline,
}

struct DrawPipelines {
    sprites: wgpu::RenderPipeline,
    /// None when it failed to compile: every flake is drawn.
    cull: Option<wgpu::ComputePipeline>,
}

enum Slot<T> {
    Pending,
    Ready(T),
    Failed,
}

fn entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}
fn storage_ty(read_only: bool) -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None }
}
fn uniform_ty() -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }
}

/// Native Slang pipeline creation inside validation and internal-error scopes.
pub(crate) fn scoped<T>(device: &wgpu::Device, compute: bool, build: impl FnOnce() -> T) -> Result<T, String> {
    use wgpu::hal::djk_shader_progress::{self as progress, Origin};
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result = if compute {
        progress::with_native_compute(Some(Origin::Slang), build)
    } else {
        progress::with_native_pair(Some((Origin::Slang, Origin::Slang)), build)
    };
    let validation = futures_lite::future::block_on(validation.pop());
    let internal = futures_lite::future::block_on(internal.pop());
    match validation.or(internal) {
        Some(error) => Err(error.to_string()),
        None => Ok(result),
    }
}

fn build_sim(
    device: &wgpu::Device, source: &str, sim_layout: &wgpu::PipelineLayout, args_layout: &wgpu::PipelineLayout,
) -> Result<SimPipelines, String> {
    let cache = crate::pipeline_cache::get();
    let make = |entry: &str, layout: &wgpu::PipelineLayout, workgroup: (u32, u32, u32)| -> Result<wgpu::ComputePipeline, String> {
        let module = crate::renderer::prepare_slang_stage(
            device, source, entry, Stage::Compute, &Default::default(), SIM_GROUPS, workgroup,
        )?;
        scoped(device, true, || device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry), layout: Some(layout), module: &module, entry_point: Some(entry),
            compilation_options: Default::default(), cache: cache.as_ref(),
        }))
    };
    Ok(SimPipelines {
        begin: make("bz_begin", args_layout, (1, 1, 1))?,
        update: make("bz_update_main", sim_layout, (64, 1, 1))?,
        spawn: make("bz_spawn_main", sim_layout, (64, 1, 1))?,
        end: make("bz_end", args_layout, (1, 1, 1))?,
    })
}

fn build_cull(device: &wgpu::Device, source: &str, layout: &wgpu::PipelineLayout) -> Result<wgpu::ComputePipeline, String> {
    let module = crate::renderer::prepare_slang_stage(
        device, source, "bz_cull", Stage::Compute, &Default::default(), CULL_GROUPS, (64, 1, 1),
    )?;
    let cache = crate::pipeline_cache::get();
    scoped(device, true, || device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("bz_cull"), layout: Some(layout), module: &module, entry_point: Some("bz_cull"),
        compilation_options: Default::default(), cache: cache.as_ref(),
    }))
}

fn build_draw(
    device: &wgpu::Device, source: &str, layout: &wgpu::PipelineLayout, format: wgpu::TextureFormat, samples: u32,
) -> Result<wgpu::RenderPipeline, String> {
    let vs = crate::renderer::prepare_slang_stage(device, source, "bz_vs", Stage::Vertex, &Default::default(), DRAW_GROUPS, (1, 1, 1))?;
    let fs = crate::renderer::prepare_slang_stage(device, source, "bz_fs", Stage::Fragment, &Default::default(), DRAW_GROUPS, (1, 1, 1))?;
    // BLEND_Translucent; the target's alpha is left as it is.
    let blend = wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add,
        },
    };
    let cache = crate::pipeline_cache::get();
    scoped(device, false, || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Ninja snow blizzard sprites"),
        layout: Some(layout),
        vertex: wgpu::VertexState { module: &vs, entry_point: Some("bz_vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &fs,
            entry_point: Some("bz_fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: cache.as_ref(),
    }))
}

pub struct BlizzardSystem {
    level: SnowLevel,
    assets: jka_ninja::SnowBlizzardAssets,
    sim_layout: wgpu::BindGroupLayout,
    sim_pipeline_layout: wgpu::PipelineLayout,
    args_pipeline_layout: wgpu::PipelineLayout,
    draw_pipeline_layout: wgpu::PipelineLayout,
    cull_pipeline_layout: wgpu::PipelineLayout,
    cull_layout: wgpu::BindGroupLayout,
    curl: wgpu::TextureView,
    wrap: wgpu::Sampler,
    buffers: [wgpu::Buffer; 2],
    counters: wgpu::Buffer,
    args: wgpu::Buffer,
    params: wgpu::Buffer,
    draw_uniform: wgpu::Buffer,
    sim_groups: [wgpu::BindGroup; 2],
    args_group: wgpu::BindGroup,
    draw_groups: [wgpu::BindGroup; 2],
    draw_layout: wgpu::BindGroupLayout,
    weather_height: wgpu::TextureView,
    air_gaps: wgpu::TextureView,
    /// Particles each pool buffer holds.
    capacity: u32,
    visible: wgpu::Buffer,
    cull_args: wgpu::Buffer,
    cull_groups: [wgpu::BindGroup; 2],
    /// `r_snowFlakeBatch` and `r_snowFlakeCull`.
    batch: u32,
    cull: bool,
    /// This frame draws the cull pass's list.
    culling: bool,
    sim: Slot<SimPipelines>,
    draw: Slot<DrawPipelines>,
    format: wgpu::TextureFormat,
    samples: u32,
    /// Buffer the last tick wrote (what the sprites draw).
    current: usize,
    ticked: bool,
    previous_owner: Option<[f32; 3]>,
    /// Frame time not yet simulated (MIN_TICK_SECONDS).
    pending: f32,
    tick: u32,
    /// `prepare` wrote this frame's tick parameters; `dispatch` encodes the tick.
    queued: bool,
    /// Counters must be cleared before the next tick (first use or re-enable).
    reset: bool,
}

impl BlizzardSystem {
    pub fn new(
        device: &wgpu::Device, queue: &wgpu::Queue, level: SnowLevel, assets: jka_ninja::SnowBlizzardAssets,
        camera_layout: &wgpu::BindGroupLayout, format: wgpu::TextureFormat, samples: u32,
        weather_height: &wgpu::TextureView, air_gaps: &wgpu::TextureView,
    ) -> Result<Self, String> {
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let c = wgpu::ShaderStages::COMPUTE;
        let sim_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja snow blizzard simulation"),
            entries: &[
                entry(0, c, uniform_ty()), entry(1, c, storage_ty(true)), entry(2, c, storage_ty(false)),
                entry(3, c, storage_ty(false)),
                entry(4, c, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D3, multisampled: false,
                }),
                entry(5, c, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(6, c, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
                }),
                entry(7, c, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false,
                }),
            ],
        });
        let args_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja snow blizzard arguments"),
            entries: &[entry(0, c, storage_ty(false))],
        });
        let v = wgpu::ShaderStages::VERTEX;
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja snow blizzard sprites"),
            entries: &[
                entry(0, v, storage_ty(true)), entry(1, v | wgpu::ShaderStages::FRAGMENT, uniform_ty()),
                entry(2, v, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
                }),
                entry(3, v, storage_ty(true)),
                entry(7, v, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false,
                }),
            ],
        });
        let cull_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ninja snow blizzard cull"),
            entries: &[
                entry(0, c, storage_ty(true)), entry(1, c, uniform_ty()), entry(4, c, storage_ty(true)),
                entry(5, c, storage_ty(false)), entry(6, c, storage_ty(false)),
            ],
        });
        let pipeline_layout = |label, groups: &[Option<&wgpu::BindGroupLayout>]| device.create_pipeline_layout(
            &wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: groups, immediate_size: 0 },
        );
        let sim_pipeline_layout = pipeline_layout("Ninja snow blizzard simulation", &[Some(&sim_layout)]);
        let args_pipeline_layout = pipeline_layout("Ninja snow blizzard bookkeeping", &[Some(&sim_layout), Some(&args_layout)]);
        let draw_pipeline_layout = pipeline_layout("Ninja snow blizzard sprites", &[Some(camera_layout), Some(&draw_layout)]);
        let cull_pipeline_layout = pipeline_layout("Ninja snow blizzard cull", &[Some(camera_layout), Some(&cull_layout)]);

        if assets.curl16.len() != 16 * 16 * 16 * 8 {
            return Err(format!("TilingCurl16 expected {} bytes, got {}", 16 * 16 * 16 * 8, assets.curl16.len()));
        }
        let extent = wgpu::Extent3d { width: 16, height: 16, depth_or_array_layers: 16 };
        let curl_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Ninja snow blizzard TilingCurl16"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            curl_texture.as_image_copy(),
            assets.curl16,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(16 * 8), rows_per_image: Some(16) },
            extent,
        );
        let curl = curl_texture.create_view(&Default::default());
        let wrap = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Ninja snow blizzard curl wrap"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let make = |label, size, usage| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size, usage, mapped_at_creation: false,
        });
        let storage = wgpu::BufferUsages::STORAGE;
        let capacity = CAPACITY_STEP;
        let buffers = particle_buffers(device, capacity);
        let counters = make("Ninja snow blizzard counters", 32, storage | wgpu::BufferUsages::COPY_DST);
        let args = make("Ninja snow blizzard indirect", ARGS_BYTES,
            storage | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST);
        let params = make("Ninja snow blizzard params", PARAMS_BYTES, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let draw_uniform = make("Ninja snow blizzard draw", DRAW_BYTES, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        queue.write_buffer(&args, 0, &[0u8; ARGS_BYTES as usize]);
        queue.write_buffer(&draw_uniform, 0, &[0u8; DRAW_BYTES as usize]);
        let visible = visible_buffer(device, capacity);
        let cull_args = make("Ninja snow blizzard cull indirect", CULL_ARGS_BYTES,
            storage | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST);
        let draw_groups = draw_groups(device, &draw_layout, &buffers, &draw_uniform, weather_height, air_gaps, &visible);
        let cull_groups = cull_groups(device, &cull_layout, &buffers, &draw_uniform, &counters, &visible, &cull_args);
        let args_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ninja snow blizzard arguments"),
            layout: &args_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: args.as_entire_binding() }],
        });
        let sim_groups = sim_groups(device, &sim_layout, &params, &buffers, &counters, &curl, &wrap, weather_height, air_gaps);
        let validation = jka_river::river_ninja::checked_scope(validation);
        let memory = jka_river::river_ninja::checked_scope(memory);
        validation.and(memory)?;
        Ok(Self {
            level, assets, sim_layout, sim_pipeline_layout, args_pipeline_layout, draw_pipeline_layout, curl, wrap,
            buffers, counters, args, params, draw_uniform, sim_groups, args_group, draw_groups,
            draw_layout, weather_height: weather_height.clone(), air_gaps: air_gaps.clone(), capacity,
            cull_pipeline_layout, cull_layout, visible, cull_args, cull_groups, batch: 1, cull: false, culling: false,
            sim: Slot::Pending, draw: Slot::Pending, format, samples,
            current: 0, ticked: false, previous_owner: None, pending: 0.0, tick: 0, queued: false, reset: true,
        })
    }

    /// Switch between the Snow and Sand particles; the pool restarts.
    pub fn set_level(&mut self, level: SnowLevel) {
        if level == self.level { return; }
        let Some(assets) = jka_ninja::snow_blizzard_assets(level) else { return };
        self.level = level;
        self.assets = assets;
        self.sim = Slot::Pending;
        self.draw = Slot::Pending;
        self.suspend();
    }

    /// False once a pipeline failed to compile; the caller falls back to the legacy flakes.
    pub fn usable(&self) -> bool {
        !matches!(self.sim, Slot::Failed) && !matches!(self.draw, Slot::Failed)
    }

    pub fn rebuild_field(&mut self, device: &wgpu::Device, weather_height: &wgpu::TextureView, air_gaps: &wgpu::TextureView) {
        self.weather_height = weather_height.clone();
        self.air_gaps = air_gaps.clone();
        self.sim_groups = sim_groups(
            device, &self.sim_layout, &self.params, &self.buffers, &self.counters, &self.curl, &self.wrap, weather_height, air_gaps,
        );
        self.draw_groups = draw_groups(
            device, &self.draw_layout, &self.buffers, &self.draw_uniform, weather_height, air_gaps, &self.visible,
        );
    }

    /// Flakes drawn per simulated flake, and whether to draw only those in view.
    pub fn set_strategy(&mut self, batch: u32, cull: bool) {
        self.cull = cull;
        if batch != self.batch {
            // The drawn instance count follows the next tick, so restart.
            self.batch = batch.max(1);
            self.suspend();
        }
    }

    /// Resize the pool to what `density` needs; a resize restarts the flakes.
    pub fn reserve(&mut self, device: &wgpu::Device, density: f32) {
        let capacity = capacity_for(self.level, density / self.batch as f32);
        if capacity == self.capacity {
            return;
        }
        self.capacity = capacity;
        self.buffers = particle_buffers(device, capacity);
        self.sim_groups = sim_groups(
            device, &self.sim_layout, &self.params, &self.buffers, &self.counters, &self.curl, &self.wrap,
            &self.weather_height, &self.air_gaps,
        );
        self.visible = visible_buffer(device, capacity);
        self.draw_groups = draw_groups(
            device, &self.draw_layout, &self.buffers, &self.draw_uniform, &self.weather_height, &self.air_gaps, &self.visible,
        );
        self.cull_groups = cull_groups(
            device, &self.cull_layout, &self.buffers, &self.draw_uniform, &self.counters, &self.visible, &self.cull_args,
        );
        self.suspend();
    }

    pub fn set_target(&mut self, format: wgpu::TextureFormat, samples: u32) {
        if (format, samples) != (self.format, self.samples) {
            self.format = format;
            self.samples = samples;
            self.draw = Slot::Pending;
        }
    }

    /// Request the pipelines in use for another scene target. After the usual rebuild
    /// the owner finds them by their job key.
    pub fn prewarm_scene_target(
        &mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32,
    ) {
        if !matches!(self.draw, Slot::Ready(_)) { return; }
        let current = (self.format, self.samples, std::mem::replace(&mut self.draw, Slot::Pending));
        (self.format, self.samples) = (format, samples);
        self.ensure_pipelines(jobs, device);
        (self.format, self.samples, self.draw) = current;
    }

    /// The next enabled frame starts from an empty pool.
    pub fn suspend(&mut self) {
        self.reset = true;
        self.ticked = false;
        self.previous_owner = None;
        self.pending = 0.0;
        self.queued = false;
    }

    pub fn ensure_pipelines(&mut self, jobs: &mut PipelineJobManager, device: &wgpu::Device) {
        if matches!(self.sim, Slot::Pending) {
            let key = PipelineJobKey::new("snow blizzard sim", 0, hash_config(&self.level));
            match jobs.take_ready::<Result<SimPipelines, String>>(key) {
                Some(Ok(pipelines)) => self.sim = Slot::Ready(pipelines),
                Some(Err(error)) => {
                    log::warn!("[NINJA SNOW] {:?} particle simulation unavailable ({error})", self.level);
                    self.sim = Slot::Failed;
                }
                None => {
                    let device = device.clone();
                    let source = self.assets.sim;
                    let sim_layout = self.sim_pipeline_layout.clone();
                    let args_layout = self.args_pipeline_layout.clone();
                    jobs.request(key, "snow blizzard simulation", move || build_sim(&device, source, &sim_layout, &args_layout));
                }
            }
        }
        if matches!(self.draw, Slot::Pending) {
            let key = PipelineJobKey::new("snow blizzard draw", 0, hash_config(&(self.level, self.format, self.samples)));
            match jobs.take_ready::<Result<DrawPipelines, String>>(key) {
                Some(Ok(pipelines)) => self.draw = Slot::Ready(pipelines),
                Some(Err(error)) => {
                    log::warn!("[NINJA SNOW] {:?} particle sprites unavailable ({error})", self.level);
                    self.draw = Slot::Failed;
                }
                None => {
                    let device = device.clone();
                    let source = self.assets.draw;
                    let layout = self.draw_pipeline_layout.clone();
                    let cull_layout = self.cull_pipeline_layout.clone();
                    let (format, samples) = (self.format, self.samples);
                    jobs.request(key, "snow blizzard sprites", move || build_draw(&device, source, &layout, format, samples)
                        .map(|sprites| DrawPipelines {
                            sprites,
                            cull: build_cull(&device, source, &cull_layout)
                                .map_err(|error| log::warn!("[NINJA SNOW] flake cull unavailable ({error})"))
                                .ok(),
                        }));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self, queue: &wgpu::Queue, camera: &Camera, frame_time: f32, previous_frame_time: f32, frozen: bool,
        occlusion: Option<WeatherOcclusionInfo>, sun_color: [f32; 3], sun_intensity: f32,
        wind: crate::ocean::OceanWind, density: f32, snow_color: [f32; 3],
    ) {
        // AtmosphericLightColor: the Snow level's sun (3.5 lux, linear colour .60/.80/1)
        // saturates the material clamp on every channel. Map the host's reference sun
        // (FALLBACK_SUN_INTENSITY 250) to those 3.5 lux, so daylight saturates as in UE
        // (Sand: 4 lux, white) and only a dim or absent sun falls toward the .3 floor.
        let light = glam::Vec3::from_array(sun_color) * (sun_intensity.max(0.0) * (values(self.level).sun_lux / HOST_REFERENCE_SUN));
        // Snow flakes have the picked snow hue, so their light sets brightness only:
        // clamped per channel, a dim blue sun saturates green and blue before red
        // and turns the flakes cyan. Sand keeps the authored light and colour.
        let (light, flake_color) = match self.level {
            SnowLevel::Snow => (glam::Vec3::splat(light.max_element()), [snow_color[0], snow_color[1], snow_color[2], 1.0]),
            SnowLevel::Sand => (light, [0.0; 4]),
        };
        if self.reset {
            queue.write_buffer(&self.counters, 0, &[0u8; 32]);
            self.reset = false;
        }
        let delta = if previous_frame_time > 0.0 { (frame_time - previous_frame_time).max(0.0) } else { 0.0 };
        let mut ticked_now = false;
        if !frozen && delta > 0.0 && matches!(self.sim, Slot::Ready(_)) {
            self.pending = (self.pending + delta).min(MAX_PENDING_SECONDS);
            if self.pending >= MIN_TICK_SECONDS {
                let dt = std::mem::take(&mut self.pending);
                // Host wind adapter: the air's velocity (gusts included) in cm/s,
                // UE axes (X = map x, Y = -map z); the fall stays authored.
                let [wind_x, wind_z] = wind.sanitize().at(frame_time);
                let air = [wind_x * CM_PER_UNIT, -wind_z * CM_PER_UNIT];
                let p = camera.position;
                let owner = [p.x * CM_PER_UNIT, -p.z * CM_PER_UNIT, p.y * CM_PER_UNIT + values(self.level).owner_offset_cm];
                let previous = self.previous_owner.replace(owner).unwrap_or(owner);
                self.tick = self.tick.wrapping_add(1);
                let (field_uv, field_size) = field_of(occlusion);
                let floats: [f32; 16] = [
                    owner[0], owner[1], owner[2], dt,
                    previous[0], previous[1], previous[2], frame_time.rem_euclid(CURL_PAN_PERIOD),
                    field_uv[0], field_uv[1], field_uv[2], field_uv[3],
                    // User.SpawnRate scaled by r_snowFlakeDensity, shared out over the batch.
                    values(self.level).spawn_rate * density.clamp(0.0, super::SNOW_FLAKE_DENSITY_MAX) / self.batch as f32,
                    air[0], air[1], curl_scale(self.level, wind, frame_time),
                ];
                let uints: [u32; 8] = [self.capacity, self.tick, EMITTER_SEED, self.batch, field_size[0], field_size[1], 0, 0];
                let mut params = [0u8; PARAMS_BYTES as usize];
                params[..64].copy_from_slice(bytemuck::cast_slice(&floats));
                params[64..].copy_from_slice(bytemuck::cast_slice(&uints));
                queue.write_buffer(&self.params, 0, &params);
                self.queued = true;
                ticked_now = true;
            }
        }
        // Presentation lead: time since the drawn tick.
        let lead = if frozen || ticked_now { 0.0 } else { self.pending };
        self.culling = self.cull && matches!(&self.draw, Slot::Ready(draw) if draw.cull.is_some());
        let (field_uv, field_size) = field_of(occlusion);
        let floats = [lead, light.x, light.y, light.z];
        let options = [self.batch, u32::from(self.culling), field_size[0], field_size[1]];
        let mut draw = [0u8; DRAW_BYTES as usize];
        draw[..16].copy_from_slice(bytemuck::cast_slice(&floats));
        draw[16..32].copy_from_slice(bytemuck::cast_slice(&options));
        draw[32..48].copy_from_slice(bytemuck::cast_slice(&field_uv));
        draw[48..].copy_from_slice(bytemuck::cast_slice(&flake_color));
        queue.write_buffer(&self.draw_uniform, 0, &draw);
        if self.culling {
            // The pass counts the instances up from none.
            queue.write_buffer(&self.cull_args, 0, bytemuck::cast_slice(&[6u32, 0, 0, 0]));
        }
    }

    pub fn dispatch(&mut self, encoder: &mut wgpu::CommandEncoder, camera_bind_group: &wgpu::BindGroup) {
        self.dispatch_tick(encoder);
        self.dispatch_cull(encoder, camera_bind_group);
    }

    fn dispatch_cull(&self, encoder: &mut wgpu::CommandEncoder, camera_bind_group: &wgpu::BindGroup) {
        let Slot::Ready(DrawPipelines { cull: Some(cull), .. }) = &self.draw else { return };
        if !self.culling || !self.ticked {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Ninja snow blizzard cull"),
            timestamp_writes: None,
        });
        pass.set_pipeline(cull);
        pass.set_bind_group(0, camera_bind_group, &[]);
        pass.set_bind_group(1, &self.cull_groups[self.current], &[]);
        pass.dispatch_workgroups_indirect(&self.args, CULL_DISPATCH_ARGS);
    }

    fn dispatch_tick(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Slot::Ready(sim) = &self.sim else { return };
        if !std::mem::take(&mut self.queued) {
            return;
        }
        let src = if self.ticked { self.current } else { 0 };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Ninja snow blizzard"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.sim_groups[src], &[]);
        pass.set_bind_group(1, &self.args_group, &[]);
        pass.set_pipeline(&sim.begin);
        pass.dispatch_workgroups(1, 1, 1);
        // The update and spawn layouts have one group; the arguments group is inactive there.
        pass.set_pipeline(&sim.update);
        pass.dispatch_workgroups_indirect(&self.args, UPDATE_ARGS);
        pass.set_pipeline(&sim.spawn);
        pass.dispatch_workgroups_indirect(&self.args, SPAWN_ARGS);
        pass.set_pipeline(&sim.end);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        self.current = 1 - src;
        self.ticked = true;
    }

    pub fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, camera_bind_group: &'a wgpu::BindGroup) {
        let Slot::Ready(draw) = &self.draw else { return };
        if !self.ticked {
            return;
        }
        pass.set_pipeline(&draw.sprites);
        pass.set_bind_group(0, camera_bind_group, &[]);
        pass.set_bind_group(1, &self.draw_groups[self.current], &[]);
        if self.culling {
            pass.draw_indirect(&self.cull_args, 0);
        } else {
            pass.draw_indirect(&self.args, DRAW_ARGS);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn sim_groups(
    device: &wgpu::Device, layout: &wgpu::BindGroupLayout, params: &wgpu::Buffer, buffers: &[wgpu::Buffer; 2],
    counters: &wgpu::Buffer, curl: &wgpu::TextureView, wrap: &wgpu::Sampler, weather_height: &wgpu::TextureView,
    air_gaps: &wgpu::TextureView,
) -> [wgpu::BindGroup; 2] {
    let group = |src: usize| device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ninja snow blizzard simulation"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: buffers[src].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: buffers[1 - src].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: counters.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(curl) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(wrap) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(weather_height) },
            wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(air_gaps) },
        ],
    });
    [group(0), group(1)]
}
