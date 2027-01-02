//! The clouds of snow and sand weather: TaystJK's blowing smoke (the dust in
//! the air), and AtSaturn's ground fog (`r_groundFogDensity`). Both find walls
//! through the scene depth and take the map's light: the
//! fog the lightmap under it, the smoke the light grid;
//! over ground in weather light both take it. They are drawn inside the scene, before the effects that write
//! no depth: drawn later, they would cover a saber blade with the fog behind it.
use super::{models::types::EntityWeatherLight, sample_entity_classic_light, EntitySunRelight, Mat4, Vec3};
use crate::scene::ClassicEntityLightGrid;
use bytemuck::{Pod, Zeroable};

mod floor_light;
mod ground_fog;
mod lava_fog;
mod rolling_fog;
mod smoke;
pub(in crate::renderer) use ground_fog::{FogFloor, GroundFog};
pub(in crate::renderer) use lava_fog::LavaFog;
pub(in crate::renderer) use rolling_fog::RollingFog;
pub(in crate::renderer) use smoke::{Smoke, SmokeSprite, SmokeSprites};

/// Colour target of the scene and the samples of its colour and depth.
pub(in crate::renderer) type TargetKey = (wgpu::TextureFormat, u32);

/// Light on the clouds: the snow haze's, without its forward scattering.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct CloudLight {
    pub ambient: Vec3,
    pub sun: Vec3,
    /// `r_snowCloudColor` / `r_sandColor`, linear.
    pub color: Vec3,
}

/// Share of the directed light that fog and smoke scatter toward the eye.
const LIGHT_DIRECTED: f32 = 0.6;

/// What the map's light is read from.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct MapLightSource<'a> {
    pub grid: &'a ClassicEntityLightGrid,
    pub relight: Option<EntitySunRelight>,
    /// The weather light of relit ground, as models take it.
    pub weather: Option<&'a EntityWeatherLight>,
    /// `classic_light_linear`: the grid's light is linear, not display bytes.
    pub linear: bool,
}

/// Light of the map's light grid at a render position, as shown on screen (1 = a fully
/// lit texture), and 1; all 0 where the grid knows nothing.
fn map_light_at(source: &MapLightSource, at: Vec3) -> [f32; 4] {
    let origin = jka_render_core::coordinates::jka_position(at.to_array());
    let Some(mut light) = sample_entity_classic_light(source.grid, origin, source.relight) else { return [0.0; 4] };
    if let Some(weather) = source.weather { light.apply_weather_light(weather.hue, weather.share(at.to_array()), weather.map_sun_cut); }
    let rgb: [f32; 3] = std::array::from_fn(|i| {
        ((light.ambient[i] + LIGHT_DIRECTED * (light.directed[i] + light.sun_directed[i])) / 255.0).clamp(0.0, 1.5)
    });
    // A probe in solid rock is black on every channel.
    if rgb.iter().sum::<f32>() < 0.003 { return [0.0; 4]; }
    // Its readers decode it.
    let [r, g, b] = if source.linear { rgb.map(|c| c.powf(1.0 / 2.2)) } else { rgb };
    [r, g, b, 1.0]
}

/// `CloudView` of the two shaders.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::renderer) struct CloudView {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    camera: [f32; 4],
}

impl CloudView {
    pub fn new(view_proj: Mat4, camera: Vec3) -> Self {
        Self {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            camera: camera.extend(0.0).to_array(),
        }
    }
}

enum Slot<T> {
    Pending,
    Ready(T),
    Failed,
}

fn uniform_buffer(device: &wgpu::Device, label: &str, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label), size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
    })
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None }
}
fn uniform(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(binding, wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None,
    })
}
fn texture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(binding, wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2, multisampled: false,
    })
}
fn depth(binding: u32, multisampled: bool) -> wgpu::BindGroupLayoutEntry {
    entry(binding, wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled,
    })
}
fn sampler(binding: u32) -> wgpu::BindGroupLayoutEntry {
    entry(binding, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering))
}

fn bind<'a>(binding: u32, view: &'a wgpu::TextureView) -> wgpu::BindGroupEntry<'a> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}

fn linear_sampler(device: &wgpu::Device, mode: wgpu::AddressMode) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("JKA snow clouds"),
        address_mode_u: mode,
        address_mode_v: mode,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

/// A vertex and fragment pair for a cloud pass.
struct PassDesc<'a> {
    source: &'a str,
    entries: [&'a str; 2],
    bindings: &'a [u32],
    layout: &'a wgpu::PipelineLayout,
    vertices: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    cull: Option<wgpu::Face>,
    /// Samples of the target, and of the depth it reads.
    samples: u32,
}

fn pipeline(device: &wgpu::Device, desc: PassDesc) -> Result<wgpu::RenderPipeline, String> {
    pipeline_with_depth(device, desc, None)
}

/// For a target with `samples` of its own; `desc.samples` are then the depth's alone.
fn pipeline_onto(device: &wgpu::Device, desc: PassDesc, samples: u32) -> Result<wgpu::RenderPipeline, String> {
    pipeline_of(device, desc, None, samples)
}

fn pipeline_with_depth(device: &wgpu::Device, desc: PassDesc, depth: Option<wgpu::TextureFormat>) -> Result<wgpu::RenderPipeline, String> {
    let samples = desc.samples;
    pipeline_of(device, desc, depth, samples)
}

fn pipeline_of(device: &wgpu::Device, desc: PassDesc, depth: Option<wgpu::TextureFormat>, samples: u32) -> Result<wgpu::RenderPipeline, String> {
    use crate::slang_runtime::Stage;
    let mut defines = std::collections::BTreeMap::new();
    if desc.samples > 1 { defines.insert("DJK_MSAA".to_owned(), "1".to_owned()); }
    let stage = |entry, stage| crate::renderer::prepare_slang_stage(
        device, desc.source, entry, stage, &defines, &[desc.bindings], (1, 1, 1));
    let vs = stage(desc.entries[0], Stage::Vertex)?;
    let fs = stage(desc.entries[1], Stage::Fragment)?;
    let cache = crate::pipeline_cache::get();
    crate::weather::blizzard::scoped(device, false, || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(desc.entries[1]),
        layout: Some(desc.layout),
        vertex: wgpu::VertexState { module: &vs, entry_point: Some(desc.entries[0]), compilation_options: Default::default(), buffers: desc.vertices },
        primitive: wgpu::PrimitiveState { cull_mode: desc.cull, ..Default::default() },
        depth_stencil: depth.map(|format| wgpu::DepthStencilState {
            format, depth_write_enabled: Some(false),
            depth_compare: Some(crate::renderer::camera_depth_compare()),
            stencil: Default::default(), bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &fs, entry_point: Some(desc.entries[1]), compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format: desc.format, blend: desc.blend, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: cache.as_ref(),
    }))
}

/// Premultiplied "over"; the scene's alpha is left as it is.
const OVER: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add,
    },
};

fn color_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder, label: &str, view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view, depth_slice: None, resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
