//! Upstream lake material on the shared CDLOD mesh (`cdlod`), independent of the ocean FFT.
//! Copyright (c) 2026 Bill Yang. MIT; see vendor/blue-water-sea-and-sky/LICENSE.
use crate::bindings::{
    buffer, entry_buffer, entry_sampler, entry_texture, placeholder, sampled, sampler, storage, uniform,
};
use crate::surface_inputs::{SurfaceBoundary, SurfaceCamera};
use bytemuck::{Pod, Zeroable};
use crate::shader_host::{try_module, Stage};

/// Rows of `LakeUniforms::lod` (lake.slang).
pub const LOD_LEVELS: usize = 10;

/// One vertex of a map river's sheet (lake_river.slang), in metres.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct RiverVertex {
    pub position: [f32; 3],
    /// Along and across the painted flow, then the flow's heading in xz.
    pub stream: [f32; 4],
    /// Distance to the bank, rapids 0..1, lean of the sheet (-dh/dx, -dh/dz).
    pub bank: [f32; 4],
    /// Share of the foam: 0 where the river comes in or runs out, 1 away from there.
    pub foam: f32,
}
const RIVER_ATTRS: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x4, 3 => Float32];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct LakeUniforms {
    pub offset: [f32; 4],
    /// xy: how far the wind has carried the surface.
    pub wind: [f32; 4],
    pub mask: [f32; 4],
    pub land: [f32; 4],
    pub sea: [f32; 4],
    pub fresh_absorption: [f32; 4],
    pub fresh_backscatter: [f32; 4],
    /// Direction and weather-adjusted intensity of the water's sun or moon.
    pub light_direction_intensity: [f32; 4],
    pub light_color: [f32; 4],
    pub photo: [f32; 4],
    pub photo_haze: [f32; 4],
    /// `Cdlod::morph_rows` of the lake mesh.
    pub lod: [[f32; 4]; LOD_LEVELS],
    /// Wave height in metres, 1 with waves, unused, how much longer the waves are.
    pub deformation: [f32; 4],
    pub tint: [f32; 4],
    pub reflection: [f32; 4],
    pub base_color: [f32; 4],
    pub appearance: [f32; 4],
    pub transmission: [f32; 4],
    pub shallow_color: [f32; 4],
    pub deep_color: [f32; 4],
    pub ripples: [f32; 4],
    /// x 1: the camera is underwater (the Source $bottommaterial); y 1: its surface reflects from below (`reflection`); z: water depth in metres (0 unknown); w 1: native sky irradiance.
    pub underwater: [f32; 4],
    /// The room light on a map without a sun: minimum xz in metres, inverse span; zero off.
    pub room: [f32; 4],
    /// The pool's cubemaps (`reflection` y 5): each one's probe and the box around it; metres, y over the water.
    /// The first w is their number.
    pub cubemap: [[f32; 4]; 3 * MAX_CUBEMAP_PROBES],
    /// r_waterFrozen: floe coverage (0 open water), floe size, the cover's drift x and z in metres. With
    /// it, `wind` z is the slush's clock.
    pub ice: [f32; 4],
    /// The wind: xz unit heading, speed in m/s, and how much spray it throws (r_lakeSpray, 0 none).
    pub gale: [f32; 4],
    /// r_lakeWindFoam: share of the water the foam lines cover, and how far in metres they drifted (x, z).
    pub gale_foam: [f32; 4],
    /// A map river: wave height in metres, foam amount, ripple strength, metres the water has run.
    pub river: [f32; 4],
    /// A map river: radians each wave train has run.
    pub river_phase: [f32; 4],
}
impl LakeUniforms {
    /// The upstream struct layout is kept for the shared vertex stage; fields
    /// only the removed original/Cheapwater materials read stay zero.
    pub fn new(aerial: bool, light: &crate::sky_environment::CelestialLight) -> Self {
        let mut u = Self::zeroed();
        u.light_direction_intensity = light.direction.extend(light.intensity).to_array();
        u.light_color = light.color.extend(0.0).to_array();
        u.offset[2] = f32::from(aerial);
        u.tint = [1.0, 1.0, 1.0, 1.0];
        u.reflection = [-1.0, 0.0, 24.0, 64.0];
        u.appearance = [0.27, 0.0, 0.0, 0.0];
        u.transmission = [0.0, 0.026, 0.0, 2.4384];
        u.deep_color = [0.03, 0.12, 0.14, 4.0];
        u.ripples = [0.0, 0.0, 0.0, -1.0];
        u
    }
}

/// Public builds have no Fluid Ninja lake wake: the contract function returns nothing.
const NINJA_LAKE_WAKE_OFF: &str = "
float4 ninja_lake_wake(Texture2D<float4> vd, Texture2D<float4> pd, Texture2D<float4> flow_map, SamplerState clamp_sampler,
    SamplerState wrap_sampler, float2 uv, float2 world_cm, float time) {
    return float4(0.0);
}
";

/// The map's shadow on the water from its sun or moon: conventional depth seen from the light.
#[derive(Clone, PartialEq)]
pub struct SunShadow {
    pub view: wgpu::TextureView,
    /// Metres to texture x, texture y and depth.
    pub rows: [[f32; 4]; 3],
    /// Texels a side.
    pub size: f32,
}

/// Bytes of `lake.slang`'s object shadow uniform: eight 112-byte maps and 64 bytes of settings.
const SHADOW_UNIFORM_BYTES: u64 = 8 * 112 + 64;

/// One pool's drops: lake_wind.slang `JKA_SPRAY_SIDE` squared bursts of `JKA_SPRAY_DROPS` quads.
pub const SPRAY_BURSTS: u32 = 32 * 32;
pub const SPRAY_VERTICES: u32 = 48 * 6;
/// Half the side of the square about the camera the bursts fill (m).
pub const SPRAY_REACH_M: f32 = 32.0;

/// What the ocean's foam and drop shaders take from their host, for lake_wind.slang.
const LAKE_WIND_HOST: &str = "
#define sat(x) saturate(x)
static const float INV_PI = 0.3183098861837907;
#define smpLinearRepeat jka_lake_repeat
[[vk::binding(35, 1)]] SamplerState smpAnisoRepeat;
#define WIND_FOAM_BEND(p) float2(value_noise((p) / 600.0, 81u) - 0.5, value_noise((p) / 600.0, 82u) - 0.5)
struct LakeFoamWind { float2 foamAlong; float2 foamDrift; float foamCover; };
static LakeFoamWind seaDetailParams;
struct LakeDropFrame { float4x4 view; float4x4 proj; float2 resolution; float time; float3 sunDir; };
static LakeDropFrame frame;
float3 whitened(float3 light) { return lerp(light, float3(dot(light, float3(0.2126, 0.7152, 0.0722)) * 1.1), 0.6); }
";

/// Lake wake window uniform (binding 26): window centre (cm, track frame x/y),
/// 1 / extent (cm), enabled; spare.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct NinjaLakeWakeUniform {
    pub window: [f32; 4],
    pub params: [f32; 4],
}

/// Cubemap probes over one pool (lake.slang CUBE_PROBES, tw_client_djk_water.slang TW_CUBE_PROBES).
pub const MAX_CUBEMAP_PROBES: usize = 12;

/// A black cubemap without coverage, bound where a pool has none.
pub fn empty_cubemap(device: &wgpu::Device) -> wgpu::TextureView {
    placeholder(device, "no water cubemap", wgpu::TextureFormat::Rgba16Float, wgpu::TextureViewDimension::CubeArray, 6)
}

/// What cdlod.slang takes from the lakes.
const LAKE_CDLOD: &str = "
#define CDLOD_LEVELS 10
#define CDLOD_ROW(j) lake.lod[j]
#define CDLOD_DETAIL(w) 0.0
";

/// The parts of lake.slang compiled in only where they show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LakeVariant {
    /// r_waterFrozen's cover (LAKE_FROZEN).
    pub frozen: bool,
    /// r_waterGlow at night (LAKE_GLOW).
    pub glow: bool,
}

/// The whole module of one variant: lake.slang and the parts it calls.
fn lake_source(define: &str, wake: &str, ice: &str, host: &str, river: &str) -> String {
    format!("{define}{}\n{LAKE_CDLOD}\n{}\n{}\n{}\n{wake}\n{ice}\n{host}\n{LAKE_WIND_HOST}\n{}\n{}\n{}\n{river}", include_str!("lake.slang"),
        include_str!("../../jka-client-core/src/shader_modules/slang/tidewater/djk_shared/cdlod.slang"),
        include_str!("../../jka-client-core/src/shader_modules/slang/tidewater/djk_shared/ponlai_sea_haze.slang"),
        include_str!("../../jka-client-core/src/shader_modules/slang/tidewater/djk_shared/tw_water_grade.slang"),
        include_str!("../../jka-client-core/src/shader_modules/slang/tidewater/djk_shared/tw_wind_foam.slang"),
        include_str!("../../jka-client-core/src/shader_modules/slang/tidewater/djk_shared/tw_spray_drop.slang"),
        include_str!("lake_wind.slang"))
}

struct LakeShaders {
    vertex: wgpu::ShaderModule,
    fragment: wgpu::ShaderModule,
    wireframe: wgpu::ShaderModule,
    spray_vertex: wgpu::ShaderModule,
    spray_fragment: wgpu::ShaderModule,
}

impl LakeShaders {
    /// `ninja_slang`: the private `jka_ninja::lake_wake_slang()` (contract in
    /// jka-ninja lake_api.rs), or None for the inert public stand-in.
    fn new(device: &wgpu::Device, ninja_slang: Option<&str>, variant: LakeVariant) -> Self {
        if let Some(ninja) = ninja_slang {
            // The private material is compiled only here: on failure keep the lake
            // without the Fluid Ninja wake rather than losing the lake material.
            match Self::compile(device, ninja, variant) {
                Ok(shaders) => return shaders,
                Err(e) => eprintln!("[LAKE NINJA] wake material failed, lakes draw without it: {e}"),
            }
        }
        Self::compile(device, NINJA_LAKE_WAKE_OFF, variant).unwrap_or_else(|e| panic!("lake shader: {e}"))
    }

    fn compile(device: &wgpu::Device, wake: &str, variant: LakeVariant) -> Result<Self, String> {
        // r_waterFrozen: a variant of its own, so open water carries none of the ice.
        let (define, ice, host) = if variant.frozen {
            ("#define LAKE_FROZEN 1\n",
                include_str!("../../jka-client-core/src/shader_modules/slang/tidewater/djk_shared/tw_ice.slang"),
                include_str!("lake_frozen.slang"))
        } else if variant.glow {
            ("#define LAKE_GLOW 1\n", "",
                include_str!("../../jka-client-core/src/shader_modules/slang/tidewater/djk_shared/water_glow.slang"))
        } else { ("", "", "") };
        let source = lake_source(define, wake, ice, host, "");
        Ok(Self {
            vertex: try_module(device, &source, "vertex", Stage::Vertex)?,
            fragment: try_module(device, &source, "jka_source_water_fragment", Stage::Fragment)?,
            wireframe: try_module(device, &source, "jka_lake_wireframe", Stage::Fragment)?,
            spray_vertex: try_module(device, &source, "jka_lake_spray_vertex", Stage::Vertex)?,
            spray_fragment: try_module(device, &source, "jka_lake_spray_fragment", Stage::Fragment)?,
        })
    }
}

enum Look<'a> {
    Lake { ninja_slang: Option<&'a str>, variant: LakeVariant },
    River,
}

const LAKE_VERTICES: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [Some(crate::cdlod::GRID_LAYOUT), Some(crate::cdlod::NODE_LAYOUT)];
const RIVER_VERTICES: [Option<wgpu::VertexBufferLayout<'static>>; 1] = [Some(wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<RiverVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &RIVER_ATTRS,
})];

fn lake_render_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    vertex: (&wgpu::ShaderModule, &str),
    vertices: &[Option<wgpu::VertexBufferLayout<'static>>],
    fragment: (&wgpu::ShaderModule, &str),
    format: wgpu::TextureFormat,
    samples: u32,
    wireframe: bool,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Blue Water lakes and ponds"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: vertex.0,
            entry_point: Some(vertex.1),
            compilation_options: Default::default(),
            buffers: vertices,
        },
        fragment: Some(wgpu::FragmentState {
            module: fragment.0,
            entry_point: Some(fragment.1),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: None,
            polygon_mode: if wireframe {
                wgpu::PolygonMode::Line
            } else {
                wgpu::PolygonMode::Fill
            },
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(!wireframe),
            depth_compare: Some(if wireframe { wgpu::CompareFunction::Always } else { wgpu::CompareFunction::GreaterEqual }),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

/// The wind's drops (lake_wind.slang): no vertex buffer, over the water's depth without writing it.
fn lake_spray_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shaders: &LakeShaders,
    format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lake wind spray"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &shaders.spray_vertex,
            entry_point: Some("jka_lake_spray_vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shaders.spray_fragment,
            entry_point: Some("jka_lake_spray_fragment"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        multiview_mask: None,
        cache: None,
    })
}

pub struct LakePipeline {
    /// Source water (Water_DX90 port), the only lake material.
    pub pipeline: wgpu::RenderPipeline,
    pub wireframe: Option<wgpu::RenderPipeline>,
    /// None for a map river.
    pub spray: Option<wgpu::RenderPipeline>,
    /// The foam lines' texture (foam_texture.rs), set by the host before `bindings`; black until then.
    pub wind_foam: wgpu::TextureView,
    aniso: wgpu::Sampler,
    camera_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    environment_layout: wgpu::BindGroupLayout,
    /// Bound by `environment`: set the host's before calling it.
    pub grade: crate::water_grade::WaterGrade,
    /// PonlaiSeaHaze, disabled by the zero-initialized flags until a volume is available.
    pub haze_params: wgpu::Buffer,
    shadows: wgpu::Buffer,
    motion: wgpu::Buffer,
    occluders: wgpu::Buffer,
    occluder_params: wgpu::Buffer,
    shadow_array: wgpu::TextureView,
    shadow_wide: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    sun_shadow: Option<SunShadow>,
    air: wgpu::TextureView,
    linear: wgpu::Sampler,
    repeat: wgpu::Sampler,
    cloud: wgpu::TextureView,
    cloud_params: wgpu::Buffer,
    no_cubemap: wgpu::TextureView,
    photo: wgpu::TextureView,
    ninja_off: wgpu::Buffer,
}
pub struct LakeBindings {
    pub camera: wgpu::Buffer,
    pub uniforms: wgpu::Buffer,
    pub boundary: wgpu::Buffer,
    pub camera_group: wgpu::BindGroup,
    pub material: wgpu::BindGroup,
}
impl LakePipeline {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32, ninja_slang: Option<&str>, variant: LakeVariant) -> Self {
        Self::build(device, format, samples, Look::Lake { ninja_slang, variant })
    }

    /// None: the water has the sun by its share of the sky. True when the bindings have to be made again.
    pub fn set_sun_shadow(&mut self, queue: &wgpu::Queue, shadow: Option<&SunShadow>) -> bool {
        if self.sun_shadow.as_ref() == shadow { return false; }
        self.sun_shadow = shadow.cloned();
        // lake.slang `jka_water_sun_admission`: the second map's last three vectors and `focus.x`.
        queue.write_buffer(&self.shadows, 112 + 64, bytemuck::cast_slice(&shadow.map_or([[0.0; 4]; 3], |s| s.rows)));
        queue.write_buffer(&self.shadows, 8 * 112, bytemuck::bytes_of(&shadow.map_or(0.0, |s| s.size)));
        let Some(shadow) = shadow.filter(|s| s.view != self.shadow_wide) else { return false };
        self.shadow_wide = shadow.view.clone();
        true
    }

    /// The same material on a map river's mesh (`RiverVertex`), running downstream. No drops.
    pub fn river(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        Self::build(device, format, samples, Look::River)
    }

    fn build(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32, look: Look<'_>) -> Self {
        let both = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let frag = wgpu::ShaderStages::FRAGMENT;
        let t2 = wgpu::TextureViewDimension::D2;
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lake camera"),
            entries: &[
                uniform(0, both),
                uniform(1, both),
                sampled(2, both, wgpu::TextureViewDimension::D2Array, true),
                sampled(3, both, t2, true),
                sampler(4, both, true),
                uniform(5, both),
                sampled(6, both, wgpu::TextureViewDimension::D3, false),
                sampler(7, both, false),
                storage(8, both),
                uniform(9, both),
            ],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lake material"),
            entries: &[
                uniform(0, both),
                sampled(1, both, t2, false),
                sampler(2, both, false),
                sampled(3, frag, t2, false),
                sampled(4, frag, t2, true),
                sampled(5, frag, t2, false),
                sampler(6, frag, false),
                uniform(7, frag),
                sampled(8, frag, wgpu::TextureViewDimension::D2Array, false),
                sampler(9, frag, false),
                sampled(10, both, t2, false),
                sampler(11, both, false),
                sampled(12, frag, wgpu::TextureViewDimension::D2Array, false),
                sampler(13, frag, false),
                sampled(14, frag, t2, false),
                sampled(15, frag, wgpu::TextureViewDimension::D2Array, false),
                uniform(16, both),
                crate::bindings::roof_sampled(both),
                // Source water's animated $normalmap frames (placeholder: 1x1 photo).
                sampled(19, frag, wgpu::TextureViewDimension::D2Array, false),
                // Fluid Ninja lake wake: velocity/density, pressure/divergence, flow map, window.
                sampled(23, frag, t2, false),
                sampled(24, frag, t2, false),
                sampled(25, frag, t2, false),
                uniform(26, frag),
                // Host wake foam (R), same window as 23/24 (jka-client ocean/wake_foam.rs).
                sampled(28, frag, t2, false),
                // What the underside mirrors (under_mirror.rs): color and weight, distance.
                sampled(29, frag, t2, false),
                sampled(30, frag, t2, false),
                // The pool's light on a map without a sun (jka-client-core ocean/room_light.rs).
                sampled(31, frag, t2, false),
                // The map shader's own environment image.
                sampled(32, frag, t2, false),
                // The pool's cubemap (jka-client-core renderer/reflections/water_cubemaps.rs).
                sampled(33, frag, wgpu::TextureViewDimension::CubeArray, false),
                // The wind's foam lines and their own 8x sampler.
                sampled(34, frag, t2, false),
                sampler(35, frag, false),
                // The sky past the roofs (jka-client-core weather/field/sky_share.rs). The drops read it too.
                sampled(36, both, t2, false),
            ],
        });
        let environment_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("lake sky"),
                entries: &[
                    sampled(0, both, t2, false),
                    sampler(1, both, false),
                    uniform(2, both),
                    uniform(3, frag),
                    sampled(4, frag, wgpu::TextureViewDimension::D3, false),
                    sampled(5, frag, wgpu::TextureViewDimension::D3, false),
                    uniform(6, frag),
                ],
            });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lake pipeline"),
            bind_group_layouts: &[
                Some(&camera_layout),
                Some(&material_layout),
                Some(&environment_layout),
            ],
            immediate_size: 0,
        });
        let lines = device.features().contains(wgpu::Features::POLYGON_MODE_LINE);
        let (pipeline, spray, wireframe) = match look {
            Look::Lake { ninja_slang, variant } => {
                let shaders = LakeShaders::new(device, ninja_slang, variant);
                let create_pipeline = |wireframe| {
                    let fragment = if wireframe { (&shaders.wireframe, "jka_lake_wireframe") }
                        else { (&shaders.fragment, "jka_source_water_fragment") };
                    lake_render_pipeline(device, &layout, (&shaders.vertex, "vertex"), &LAKE_VERTICES, fragment, format, samples, wireframe)
                };
                (create_pipeline(false), Some(lake_spray_pipeline(device, &layout, &shaders, format, samples)),
                    lines.then(|| create_pipeline(true)))
            }
            Look::River => {
                let source = lake_source("#define LAKE_RIVER 1\n", NINJA_LAKE_WAKE_OFF, "", "", include_str!("lake_river.slang"));
                let module = |entry, stage| try_module(device, &source, entry, stage).unwrap_or_else(|e| panic!("river shader: {e}"));
                let vertex = module("river_vertex", Stage::Vertex);
                let fragment = module("jka_source_water_fragment", Stage::Fragment);
                let wire = lines.then(|| module("jka_lake_wireframe", Stage::Fragment));
                let create_pipeline = |fragment, wireframe| lake_render_pipeline(device, &layout, (&vertex, "river_vertex"),
                    &RIVER_VERTICES, fragment, format, samples, wireframe);
                (create_pipeline((&fragment, "jka_source_water_fragment"), false), None,
                    wire.as_ref().map(|wire| create_pipeline((wire, "jka_lake_wireframe"), true)))
            }
        };
        Self {
            pipeline,
            wireframe,
            spray,
            wind_foam: placeholder(device, "lake no wind foam", wgpu::TextureFormat::Rgba8Unorm, t2, 1),
            aniso: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("lake wind foam"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: blue_water_core::foam_texture::FOAM_ANISOTROPY,
                ..Default::default()
            }),
            camera_layout,
            material_layout,
            environment_layout,
            grade: crate::water_grade::WaterGrade::new(device),
            haze_params: buffer(device, "lake Ponlai sea haze", 108 * 4, false),
            shadows: buffer(
                device,
                "lake disabled object shadows",
                SHADOW_UNIFORM_BYTES,
                false,
            ),
            motion: buffer(device, "lake motion slot", 144, false),
            occluders: buffer(device, "lake disabled occluders", 16, true),
            occluder_params: buffer(
                device,
                "lake occluder params",
                64,
                false,
            ),
            shadow_array: placeholder(
                device,
                "lake shadow array",
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureViewDimension::D2Array,
                7,
            ),
            shadow_wide: placeholder(
                device,
                "lake wide shadow",
                wgpu::TextureFormat::Depth32Float,
                t2,
                1,
            ),
            sun_shadow: None,
            shadow_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                compare: Some(wgpu::CompareFunction::GreaterEqual),
                ..Default::default()
            }),
            air: placeholder(
                device,
                "lake clear air",
                wgpu::TextureFormat::Rgba16Float,
                wgpu::TextureViewDimension::D3,
                1,
            ),
            repeat: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("lake seamless noise"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            linear: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            cloud: placeholder(
                device,
                "lake neutral cloud",
                wgpu::TextureFormat::Rgba8Unorm,
                t2,
                1,
            ),
            cloud_params: buffer(device, "lake disabled cloud", 64, false),
            ninja_off: buffer(device, "lake Fluid Ninja wake off", std::mem::size_of::<NinjaLakeWakeUniform>() as u64, false),
            no_cubemap: empty_cubemap(device),
            photo: placeholder(
                device,
                "lake no satellite photo",
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureViewDimension::D2Array,
                1,
            ),
        }
    }
    pub fn bindings(
        &self,
        device: &wgpu::Device,
        color: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        mirror: Option<&crate::under_mirror::UnderMirror>,
        shore: Option<&wgpu::TextureView>,
        noise: Option<&wgpu::TextureView>,
        planar: Option<(&wgpu::TextureView, &wgpu::Sampler)>,
        normal: Option<&wgpu::TextureView>,
        source_normal: Option<&wgpu::TextureView>,
        ripples: Option<&wgpu::TextureView>,
        sky_roof: Option<&wgpu::TextureView>,
        sky_share: Option<&wgpu::TextureView>,
        ninja: Option<(&wgpu::TextureView, &wgpu::TextureView, &wgpu::TextureView, &wgpu::Buffer, &wgpu::TextureView)>,
        room: Option<&wgpu::TextureView>,
        map_environment: Option<&wgpu::TextureView>,
        cubemap: Option<&wgpu::TextureView>,
    ) -> LakeBindings {
        let camera = buffer(
            device,
            "lake camera",
            std::mem::size_of::<SurfaceCamera>() as u64,
            false,
        );
        let uniforms = buffer(
            device,
            "lake uniforms",
            std::mem::size_of::<LakeUniforms>() as u64,
            false,
        );
        let boundary = buffer(
            device,
            "lake footprint and PVS",
            std::mem::size_of::<SurfaceBoundary>() as u64,
            false,
        );
        let camera_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lake camera"),
            layout: &self.camera_layout,
            entries: &[
                entry_buffer(0, &camera),
                entry_buffer(1, &self.shadows),
                entry_texture(2, &self.shadow_array),
                entry_texture(3, &self.shadow_wide),
                entry_sampler(4, &self.shadow_sampler),
                entry_buffer(5, &self.motion),
                entry_texture(6, &self.air),
                entry_sampler(7, &self.linear),
                entry_buffer(8, &self.occluders),
                entry_buffer(9, &self.occluder_params),
            ],
        });
        let material = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lake material"),
            layout: &self.material_layout,
            entries: &[
                entry_buffer(0, &uniforms),
                entry_texture(1, shore.unwrap_or(&self.cloud)),
                entry_sampler(2, &self.linear),
                entry_texture(3, color),
                entry_texture(4, depth),
                entry_texture(5, &self.cloud),
                entry_sampler(6, &self.linear),
                entry_buffer(7, &self.cloud_params),
                entry_texture(8, &self.photo),
                entry_sampler(9, &self.linear),
                entry_texture(10, noise.unwrap_or(&self.cloud)),
                entry_sampler(11, &self.repeat),
                entry_texture(12, planar.map_or(&self.photo, |p| p.0)),
                entry_sampler(13, planar.map_or(&self.linear, |p| p.1)),
                entry_texture(14, normal.unwrap_or(&self.cloud)),
                entry_texture(19, source_normal.unwrap_or(&self.photo)),
                entry_texture(15, ripples.unwrap_or(&self.photo)),
                entry_buffer(16, &boundary),
                entry_texture(22, sky_roof.unwrap_or(&self.cloud)),
                entry_texture(23, ninja.map_or(&self.cloud, |n| n.0)),
                entry_texture(24, ninja.map_or(&self.cloud, |n| n.1)),
                entry_texture(25, ninja.map_or(&self.cloud, |n| n.2)),
                entry_buffer(26, ninja.map_or(&self.ninja_off, |n| n.3)),
                entry_texture(28, ninja.map_or(&self.cloud, |n| n.4)),
                entry_texture(29, mirror.map_or(&self.cloud, |m| &m.seen)),
                entry_texture(30, mirror.map_or(&self.cloud, |m| &m.distance)),
                entry_texture(31, room.unwrap_or(&self.cloud)),
                entry_texture(32, map_environment.unwrap_or(&self.cloud)),
                entry_texture(33, cubemap.unwrap_or(&self.no_cubemap)),
                entry_texture(34, &self.wind_foam),
                entry_sampler(35, &self.aniso),
                entry_texture(36, sky_share.unwrap_or(&self.cloud)),
            ],
        });
        LakeBindings {
            camera,
            uniforms,
            boundary,
            camera_group,
            material,
        }
    }
    pub fn environment(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        uniforms: &wgpu::Buffer,
        haze: Option<&wgpu::TextureView>,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lake environment"),
            layout: &self.environment_layout,
            entries: &[
                entry_texture(0, view),
                entry_sampler(1, sampler),
                entry_buffer(2, uniforms),
                entry_buffer(3, &self.grade.uniform),
                entry_texture(4, &self.grade.lut),
                entry_texture(5, haze.unwrap_or(&self.air)),
                entry_buffer(6, &self.haze_params),
            ],
        })
    }
    pub fn noise(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texels: &[[f32; 4]],
        size: u32,
    ) -> wgpu::TextureView {
        assert_eq!(texels.len(), (size * size) as usize);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lake smooth noise height and gradient"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let packed: Vec<[u16; 4]> = texels
            .iter()
            .map(|p| p.map(|v| half::f16::from_f32(v).to_bits()))
            .collect();
        queue.write_texture(
            texture.as_image_copy(),
            bytemuck::cast_slice(&packed),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size * 8),
                rows_per_image: Some(size),
            },
            texture.size(),
        );
        texture.create_view(&Default::default())
    }

    pub fn normal_map(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> wgpu::TextureView {
        assert_eq!(rgba.len(), (width * height * 4) as usize);
        let levels = width.max(height).ilog2() + 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lake fallback normal map"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut pixels = rgba.to_vec();
        let (mut w, mut h) = (width, height);
        for mip in 0..levels {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            if w == 1 && h == 1 {
                break;
            }
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            pixels = (0..nw * nh * 4)
                .map(|i| {
                    let (x, y, c) = ((i / 4) % nw * 2, (i / 4) / nw * 2, i % 4);
                    let at = |dx: u32, dy: u32| {
                        pixels[((y + dy).min(h - 1) * w * 4 + (x + dx).min(w - 1) * 4 + c) as usize]
                            as u32
                    };
                    ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8
                })
                .collect();
            (w, h) = (nw, nh);
        }
        texture.create_view(&Default::default())
    }
    /// Source normal map array with the authored
    /// mip chains (each `layers` entry: every level, largest first, tightly packed).
    pub fn normal_array(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layers: &[&[u8]],
        width: u32,
        height: u32,
        mips: u32,
    ) -> wgpu::TextureView {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Source water normal map"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: layers.len() as u32,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (layer, rgba) in layers.iter().enumerate() {
            let mut offset = 0usize;
            for mip in 0..mips {
                let (w, h) = ((width >> mip).max(1), (height >> mip).max(1));
                let size = (w * h * 4) as usize;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: mip,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &rgba[offset..offset + size],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: Some(h),
                    },
                    wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                );
                offset += size;
            }
        }
        texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Geometry, footprint/PVS clipping, level seams and animation of the
    /// Source lake pipeline. Material appearance is not asserted here.
    #[test]
    #[ignore = "needs the client's Slang compiler (shader_host::install)"]
    fn lake_geometry_respects_pvs_footprint_seams_and_speed() {
        futures_lite::future::block_on(async {
            let instance = wgpu::Instance::default();
            let adapter = instance
                .request_adapter(&Default::default())
                .await
                .expect("lake GPU adapter");
            let (device, queue) = adapter
                .request_device(&wgpu::DeviceDescriptor {
                    required_limits: adapter.limits(),
                    required_features: adapter.features() & wgpu::Features::POLYGON_MODE_LINE,
                    ..Default::default()
                })
                .await
                .unwrap();
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let pipeline = LakePipeline::new(&device, wgpu::TextureFormat::Rgba8Unorm, 1, None, LakeVariant::default());
            let _hdr_msaa = LakePipeline::new(&device, wgpu::TextureFormat::Rgba16Float, 4, None, LakeVariant::default());
            let _frozen = LakePipeline::new(&device, wgpu::TextureFormat::Rgba16Float, 4, None, LakeVariant { frozen: true, glow: false });
            let _glow = LakePipeline::new(&device, wgpu::TextureFormat::Rgba16Float, 4, None, LakeVariant { frozen: false, glow: true });
            let texture = |format, usage| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("lake fixture"),
                    size: wgpu::Extent3d {
                        width: 64,
                        height: 64,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
            };
            let color = texture(
                wgpu::TextureFormat::Rgba8Unorm,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            );
            let output = color.create_view(&Default::default());
            let depth = texture(
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            );
            let depth_view = depth.create_view(&Default::default());
            let scene_color = texture(
                wgpu::TextureFormat::Rgba16Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default());
            let scene_depth = texture(
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default());
            let shore = texture(
                wgpu::TextureFormat::R8Unorm,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            );
            queue.write_texture(
                shore.as_image_copy(),
                &[255; 64 * 64],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(64),
                    rows_per_image: Some(64),
                },
                shore.size(),
            );
            let shore = shore.create_view(&Default::default());
            let normal = LakePipeline::normal_map(&device, &queue, &[128, 128, 255, 255], 1, 1);
            let noise = LakePipeline::noise(&device, &queue, &[[0.4, 0.02, -0.03, 0.0]; 4], 2);
            let changing: Vec<[f32; 4]> = (0..64)
                .map(|i| {
                    let x = (i % 8) as f32 * std::f32::consts::TAU / 8.0;
                    let z = (i / 8) as f32 * std::f32::consts::TAU / 8.0;
                    let k = std::f32::consts::TAU / 32.0;
                    [
                        x.sin() * z.cos(),
                        x.cos() * z.cos() * k,
                        -x.sin() * z.sin() * k,
                        0.0,
                    ]
                })
                .collect();
            let moving_noise = LakePipeline::noise(&device, &queue, &changing, 8);
            let bind = |noise: &wgpu::TextureView| {
                pipeline.bindings(
                    &device,
                    &scene_color,
                    &scene_depth,
                    None,
                    Some(&shore),
                    Some(noise),
                    None,
                    Some(&normal),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                )
            };
            let bindings = bind(&noise);
            let moving_bindings = bind(&moving_noise);
            let environment = crate::sky_environment::EnvironmentMap::new(
                &device,
                crate::sky_environment::CubeUvLayout::from_max_mip(7),
            );
            let light = crate::sky_environment::CelestialLight {
                direction: glam::Vec3::Y,
                color: glam::Vec3::ONE,
                intensity: 6.6,
                night: false,
            };
            let env = crate::sky_environment::EnvironmentUniforms::new(
                &environment.layout,
                0,
                &light,
                glam::Vec3::Y,
                -glam::Vec3::Y,
                0.5,
            );
            queue.write_buffer(&environment.uniforms, 0, bytemuck::bytes_of(&env));
            let env = pipeline.environment(
                &device,
                &environment.view,
                &environment.sampler,
                &environment.uniforms,
                None,
            );
            let view = glam::Mat4::look_at_rh(
                glam::Vec3::new(0., 5., 0.),
                glam::Vec3::ZERO,
                glam::Vec3::Z,
            );
            let projection = glam::Mat4::perspective_rh(std::f32::consts::FRAC_PI_2, 1., 100., 0.1);
            let vp = projection * view;
            let mut camera = SurfaceCamera::zeroed();
            camera.view = view.to_cols_array_2d();
            camera.projection = projection.to_cols_array_2d();
            camera.view_projection = vp.to_cols_array_2d();
            camera.inverse_view = view.inverse().to_cols_array_2d();
            camera.inverse_projection = projection.inverse().to_cols_array_2d();
            camera.inverse_view_projection = vp.inverse().to_cols_array_2d();
            camera.position_time = [0., 5., 0., 1.];
            camera.viewport = [64., 64., 1. / 64., 1. / 64.];
            camera.near = 0.1;
            camera.far = 100.;
            camera.tan_half_fov_y = 1.;
            camera.aspect = 1.;
            let mut lod = crate::cdlod::Cdlod::new(crate::cdlod::CdlodConfig { grid_size: 8, leaf_size: 1.0,
                levels: LOD_LEVELS, range_factor: 2.0, min_y: -1.0, max_y: 1.0, ..Default::default() });
            let patch = crate::cdlod::PatchBuffers::new(&device, "lake fixture patch", &lod);
            let mut mesh = crate::cdlod::NodeBuffer::new(&device, "lake fixture", 1);
            mesh.write_rect(&queue, [-4., -4., 4., 4.]);
            // The real mesh, with several levels inside the fixture view. A constant height field must stay
            // constant through every level boundary.
            lod.update(glam::DVec3::new(0., 5., 0.), crate::cdlod::frustum_planes(vp.to_cols_array_2d()), Default::default());
            let full = lod.count() as u32;
            let mut nodes = crate::cdlod::NodeBuffer::new(&device, "lake level fixture", lod.count());
            nodes.write(&queue, &lod, full);
            let read = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lake readback"),
                size: 64 * 256,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bed = vp.project_point3(glam::Vec3::new(0., -2., 0.)).z;
            let mut pixels = Vec::new();
            let mut heights = Vec::new();
            let mut depth_ranges = Vec::new();
            // (visible PVS, relief, footprint masked, moving noise, time, speed)
            for (case, (visible, relief, masked, moving, time, speed)) in [
                (true, false, false, false, 1.0, 1.0),  // 0 flat, half the lake in PVS.
                (false, false, false, false, 1.0, 1.0), // 1 hidden PVS.
                (true, true, false, false, 1.0, 1.0),   // 2 relief.
                (true, true, true, false, 1.0, 1.0),    // 3 relief, footprint outline.
                (true, true, false, false, 1.0, 1.0),   // 4 seam coverage of several levels.
                (true, true, false, true, 0.0, 1.0),    // 5 animated at t=0.
                (true, true, false, true, 1.5, 1.0),    // 6 animated at t=1.5.
                (true, true, false, true, 0.0, 0.0),    // 7 frozen at t=0.
                (true, true, false, true, 1.5, 0.0),    // 8 frozen at t=1.5.
            ]
            .into_iter()
            .enumerate()
            {
                let bindings = if moving { &moving_bindings } else { &bindings };
                camera.position_time[3] = time;
                queue.write_buffer(&bindings.camera, 0, bytemuck::bytes_of(&camera));
                let mut uniforms = LakeUniforms::new(false, &light);
                uniforms.lod = lod.morph_rows();
                uniforms.deformation = [0.0508, f32::from(relief), 0., 0.];
                uniforms.wind = [time * speed, 0., 0., 0.];
                uniforms.mask = [-4., -4., 0.125, 0.125];
                queue.write_buffer(&bindings.uniforms, 0, bytemuck::bytes_of(&uniforms));
                let mut boundary = SurfaceBoundary::zeroed();
                boundary.bounds = [-160., -160., 160., 160.];
                boundary.scale = [40., 0., 0., 0.];
                boundary.counts[2] = 1;
                boundary.pvs = [[if visible { 0xffff } else { 0 }; 4]; 8];
                if case == 4 {
                    boundary.bounds = [-400., -400., 400., 400.];
                    boundary.counts[2] = 0;
                }
                if masked {
                    boundary.counts[0] = 1;
                    boundary.triangles[0] = [-160., -160., 0., 160.];
                    boundary.triangles[1] = [-160., 160., 0., 0.];
                    boundary.prepare_candidates();
                    boundary.counts[3] = 3;
                }
                queue.write_buffer(&bindings.boundary, 0, bytemuck::bytes_of(&boundary));
                let mut encoder = device.create_command_encoder(&Default::default());
                // The opaque scene: a black bed 2 m below the water.
                encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("lake opaque fixture"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &scene_color,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &scene_depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(bed),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("lake GPU fixture"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &output,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        ..Default::default()
                    });
                    pass.set_pipeline(&pipeline.pipeline);
                    pass.set_bind_group(0, &bindings.camera_group, &[]);
                    pass.set_bind_group(1, &bindings.material, &[]);
                    pass.set_bind_group(2, &env, &[]);
                    if case == 4 { &nodes } else { &mesh }.draw(&mut pass, &patch);
                }
                for (source, aspect) in [
                    (&color, wgpu::TextureAspect::All),
                    (&depth, wgpu::TextureAspect::DepthOnly),
                ] {
                    encoder.copy_texture_to_buffer(
                        wgpu::TexelCopyTextureInfo {
                            texture: source,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect,
                        },
                        wgpu::TexelCopyBufferInfo {
                            buffer: &read,
                            layout: wgpu::TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(256),
                                rows_per_image: Some(64),
                            },
                        },
                        source.size(),
                    );
                    queue.submit(Some(std::mem::replace(
                        &mut encoder,
                        device.create_command_encoder(&Default::default()),
                    ).finish()));
                    read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                    device
                        .poll(wgpu::PollType::Wait {
                            submission_index: None,
                            timeout: None,
                        })
                        .unwrap();
                    let data = read.slice(..).get_mapped_range().unwrap();
                    if aspect == wgpu::TextureAspect::All {
                        pixels.push(
                            data.chunks_exact(4)
                                .filter(|p| p[..3].iter().any(|v| *v > 0))
                                .count(),
                        );
                    } else {
                        // This overhead camera's right vector is -X; admitted
                        // negative-X water lies in the right half of the image.
                        let offset = (32 * 64 + 48) * 4;
                        heights.push(f32::from_le_bytes(
                            data[offset..offset + 4].try_into().unwrap(),
                        ));
                        depth_ranges.push(
                            data.chunks_exact(4)
                                .map(|p| f32::from_le_bytes(p.try_into().unwrap()))
                                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                                    (lo.min(v), hi.max(v))
                                }),
                        );
                    }
                    drop(data);
                    read.unmap();
                }
            }
            let error = scope.pop().await;
            assert!(error.is_none(), "lake GPU validation error: {error:?}");
            assert!(
                pixels[0] > 200 && pixels[0] < 1800,
                "partial PVS should show half the lake: {pixels:?}"
            );
            assert_eq!(pixels[1], 0, "hidden PVS must discard water");
            assert!(
                (heights[0] - heights[2]).abs() > 1e-7,
                "relief must move geometry: {heights:?}"
            );
            assert!(
                pixels[2].abs_diff(pixels[0]) < 100,
                "subtle relief should preserve coverage: {pixels:?}"
            );
            assert!(
                pixels[3] > 100 && pixels[3] < pixels[2] * 3 / 4,
                "the lake must respect the exact triangle outline as well as PVS: {pixels:?}"
            );
            assert_eq!(pixels[4], 4096, "level seams must leave no uncovered pixels");
            assert!(
                depth_ranges[4].1 - depth_ranges[4].0 < 1e-6,
                "identical heights must survive level transitions: {:?}",
                depth_ranges[4]
            );
            assert!(
                (heights[5] - heights[6]).abs() > 1e-6,
                "nonzero speed must animate the actual mesh over time: {heights:?}"
            );
            assert_eq!(heights[7], heights[8], "zero speed must freeze geometry");
        });
    }
}
