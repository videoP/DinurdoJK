//! `r_aoDebug`: AO without the scene it falls on.
use super::pass::{self, Target, View};
use crate::renderer::screen_slang::ScreenShader;
use crate::renderer::static_ao::atlas_gpu::StaticAoAtlasGpu;
use crate::renderer::{BlendMode, DrawClass, GpuVertex, WorldBatch};
use std::sync::atomic::{AtomicU32, Ordering};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AoDebugView {
    Off,
    /// White, darkened only by AO.
    Occlusion,
    /// How many field boxes are worked on at each pixel: red read the field, blue stopped early.
    Overlap,
    /// `Occlusion` times the AO channel of the packed PBR textures of the map and of MD3 models.
    Combined,
}
/// Session-only, so it lives beside the renderer instead of in its settings.
static VIEW: AtomicU32 = AtomicU32::new(0);
pub fn ao_debug() -> AoDebugView {
    match VIEW.load(Ordering::Relaxed) {
        1 => AoDebugView::Occlusion,
        2 => AoDebugView::Overlap,
        3 => AoDebugView::Combined,
        _ => AoDebugView::Off,
    }
}
pub fn set_ao_debug(view: u32) { VIEW.store(view.min(3), Ordering::Relaxed); }

/// `WHITE` in ao_world.slang, divided out again by `ssao_debug_color` in the post shaders.
const WHITE: f64 = 0.8;

/// The map as this frame draws it.
pub(in crate::renderer) struct DebugWorld<'a> {
    pub(in crate::renderer) vertices: &'a wgpu::Buffer,
    pub(in crate::renderer) indices: &'a wgpu::Buffer,
    pub(in crate::renderer) atlas: &'a StaticAoAtlasGpu,
    pub(in crate::renderer) batches: Vec<&'a WorldBatch>,
    /// Whether the selected mode uses the baked AO.
    pub(in crate::renderer) baked: bool,
    /// The layout of `WorldBatch::bind_group`, to draw the AO of PBR textures too.
    pub(in crate::renderer) authored: Option<&'a wgpu::BindGroupLayout>,
    pub(in crate::renderer) time: f32,
}

pub(super) struct DebugPass {
    target: Target,
    authored: bool,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}
impl DebugPass {
    fn new(device: &wgpu::Device, target: Target, surface: Option<&wgpu::BindGroupLayout>) -> Self {
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture {
            sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled,
        };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("AO debug layout"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, buffer(wgpu::BufferBindingType::Uniform)),
                entry(1, wgpu::ShaderStages::FRAGMENT, texture(wgpu::TextureSampleType::Depth, target.depth_samples > 1)),
                entry(2, wgpu::ShaderStages::VERTEX, buffer(wgpu::BufferBindingType::Storage { read_only: true })),
                entry(3, wgpu::ShaderStages::FRAGMENT, texture(wgpu::TextureSampleType::Float { filterable: true }, false)),
                entry(4, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let mut defines = if target.depth_samples > 1 { format!("#define DJK_SAMPLES {}u\n", target.depth_samples) } else { String::new() };
        let mut layouts = vec![Some(&layout)];
        let mut shader = ScreenShader::AoWorld;
        let mut attributes = vec![
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, shader_location: 0,
                offset: std::mem::offset_of!(GpuVertex, position) as u64 },
            // Holds the vertex AO of surfaces without a lightmap.
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32, shader_location: 1,
                offset: std::mem::offset_of!(GpuVertex, alpha_cutoff) as u64 },
        ];
        if surface.is_some() {
            defines.push_str("#define DJK_AUTHORED\n");
            layouts.push(surface);
            shader = ScreenShader::AoWorldAuthored;
            attributes.push(wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, shader_location: 2,
                offset: std::mem::offset_of!(GpuVertex, uv) as u64 });
        }
        // Stages and overlays of one surface share its AO: the least value stands, it is not applied twice.
        let least = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Min,
        };
        let pipeline = pass::pipeline(device, "AO debug map", shader, &defines, &layouts, pass::Raster {
            primitive: wgpu::PrimitiveState::default(),
            depth: None,
            samples: 1,
            vertices: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        }, wgpu::ColorTargetState {
            format: target.format,
            blend: Some(wgpu::BlendState { color: least, alpha: wgpu::BlendComponent::REPLACE }),
            write_mask: wgpu::ColorWrites::COLOR,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("AO debug atlas"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self { target, authored: surface.is_some(), layout, pipeline, sampler }
    }
}

/// Replace the scene with what `ao_debug` starts from: white with the map's baked and authored AO, or black.
#[allow(clippy::too_many_arguments)]
pub(super) fn begin(
    slot: &mut Option<DebugPass>, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, view: &View, target: Target,
    world: Option<&DebugWorld<'_>>, depth: &wgpu::TextureView, color: &wgpu::TextureView,
) {
    let shows_ao = matches!(ao_debug(), AoDebugView::Occlusion | AoDebugView::Combined);
    let level = if shows_ao { WHITE } else { 0. };
    let world = world.filter(|_| shows_ao);
    if let Some(world) = world {
        if slot.as_ref().is_none_or(|pass| pass.target != target || pass.authored != world.authored.is_some()) {
            *slot = Some(DebugPass::new(device, target, world.authored));
        }
    }
    let map = world.zip(slot.as_ref()).map(|(world, pass)| {
        let frame = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("AO debug frame"),
            contents: bytemuck::bytes_of(&view.debug_frame(world.time, world.baked)),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("AO debug binding"),
            layout: &pass.layout,
            entries: &[
                entry(0, frame.as_entire_binding()),
                entry(1, wgpu::BindingResource::TextureView(depth)),
                entry(2, world.atlas.vertex_uv_buffer.as_entire_binding()),
                entry(3, wgpu::BindingResource::TextureView(&world.atlas.view)),
                entry(4, wgpu::BindingResource::Sampler(&pass.sampler)),
            ],
        });
        (world, pass, group)
    });
    let mut render = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("AO debug"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color { r: level, g: level, b: level, a: 1. }),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    let Some((world, pass, group)) = map else { return; };
    render.set_pipeline(&pass.pipeline);
    render.set_bind_group(0, &group, &[]);
    render.set_vertex_buffer(0, world.vertices.slice(..));
    render.set_index_buffer(world.indices.slice(..), wgpu::IndexFormat::Uint32);
    for batch in world.batches.iter().filter(|batch| holds_ao(batch, pass.authored)) {
        if pass.authored { render.set_bind_group(1, &batch.bind_group, &[]); }
        crate::renderer::draw_world_batch(&mut render, batch, 0..1);
    }
}

/// A solid part of the map itself. Water and overlays have no AO of their own, and
/// movers are drawn elsewhere unless their materials are wanted.
fn holds_ao(batch: &WorldBatch, movers: bool) -> bool {
    let state = &batch.source.pipeline;
    matches!(state.class, DrawClass::Opaque | DrawClass::Mask) && state.blend == BlendMode::Opaque
        && (movers || !batch.is_inline_entity) && batch.ocean_pool.is_none() && !batch.promotion_replaced()
}
