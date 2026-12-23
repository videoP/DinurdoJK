//! The cheaper cloud choices of snow and sand weather: TaystJK's blowing smoke
//! (`r_snowDust 2`, `r_sandDust 2`) in place of the volumetric dust veil, and
//! AtSaturn's ground fog (`r_snowSwirls 2`, `r_sandSwirls 2`) in place of the
//! volumetric swirls. Neither marches rays. Both are drawn over the resolved scene
//! and find walls through the scene depth, like the snow haze.
use super::{Mat4, Vec3};
use bytemuck::{Pod, Zeroable};

mod ground_fog;
mod smoke;
pub(in crate::renderer) use ground_fog::GroundFog;
pub(in crate::renderer) use smoke::Smoke;

/// Colour target of the scene and whether its depth is multisampled.
pub(in crate::renderer) type TargetKey = (wgpu::TextureFormat, bool);

/// Light on the clouds: the snow haze's, without its forward scattering.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct CloudLight {
    pub ambient: Vec3,
    pub sun: Vec3,
    pub to_sun: Vec3,
    /// `r_snowCloudColor` / `r_sandCloudColor`, linear.
    pub color: Vec3,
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

/// A vertex and fragment pair without vertex buffers or depth.
struct PassDesc<'a> {
    source: &'a str,
    entries: [&'a str; 2],
    bindings: &'a [u32],
    layout: &'a wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    cull: Option<wgpu::Face>,
    msaa_depth: bool,
}

fn pipeline(device: &wgpu::Device, desc: PassDesc) -> Result<wgpu::RenderPipeline, String> {
    use crate::slang_runtime::Stage;
    let mut defines = std::collections::BTreeMap::new();
    if desc.msaa_depth { defines.insert("DJK_MSAA".to_owned(), "1".to_owned()); }
    let stage = |entry, stage| crate::renderer::prepare_slang_stage(
        device, desc.source, entry, stage, &defines, &[desc.bindings], (1, 1, 1));
    let vs = stage(desc.entries[0], Stage::Vertex)?;
    let fs = stage(desc.entries[1], Stage::Fragment)?;
    let cache = crate::pipeline_cache::get();
    crate::weather::blizzard::scoped(device, false, || device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(desc.entries[1]),
        layout: Some(desc.layout),
        vertex: wgpu::VertexState { module: &vs, entry_point: Some(desc.entries[0]), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { cull_mode: desc.cull, ..Default::default() },
        depth_stencil: None,
        multisample: Default::default(),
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
