//! Depth-only draw of the static opaque world before the main pass, used while
//! the weather paints the ground (r_snowGround, r_sandGround). Snow and sand
//! are the most expensive pixels in the world pass; this rejects the ones that
//! a wall, pillar or roof covers later in the draw order.
//!
//! The image does not change: the written depth lies slightly behind the real
//! surface, so the main pass still passes its own depth test on every visible
//! pixel. Only triangles the main pass is certain to draw may be added here, so
//! the face culling is the batch's own: a back face the main pass skips would
//! leave a hole.
use super::types::{WorldBatch, WorldPipelineVariant};
use crate::renderer::{
    camera_depth_compare, depth_format, pipeline_hash, BlendMode, CullMode, DrawClass, PipelineJobKey,
};
use crate::scene::GpuVertex;

const CULL_MODES: [CullMode; 3] = [CullMode::None, CullMode::Front, CullMode::Back];

/// One pipeline per `CULL_MODES` entry.
pub(in crate::renderer) type OccluderPipelines = [wgpu::RenderPipeline; 3];

#[derive(Default)]
pub(in crate::renderer) struct GroundOccluders {
    /// The sample count they were built for, and the pipelines.
    pipelines: Option<(u32, OccluderPipelines)>,
}

impl GroundOccluders {
    /// The pipelines once a worker has built them. Until then the main pass draws alone.
    pub(in crate::renderer) fn pipelines(
        &mut self, device: &wgpu::Device, camera_layout: &wgpu::BindGroupLayout,
        jobs: &mut crate::pipeline_jobs::PipelineJobManager, samples: u32,
    ) -> Option<OccluderPipelines> {
        if let Some((built, pipelines)) = &self.pipelines {
            if *built == samples { return Some(pipelines.clone()); }
        }
        let key = PipelineJobKey::new("ground-occluders", 0, pipeline_hash(&samples));
        if let Some(pipelines) = jobs.take_ready::<OccluderPipelines>(key) {
            self.pipelines = Some((samples, pipelines.clone()));
            return Some(pipelines);
        }
        let (device, camera_layout) = (device.clone(), camera_layout.clone());
        jobs.request(key, "ground occluder depth", move || create_pipelines(&device, &camera_layout, samples));
        None
    }
}

fn create_pipelines(
    device: &wgpu::Device, camera_layout: &wgpu::BindGroupLayout, samples: u32,
) -> OccluderPipelines {
    use crate::renderer::screen_slang::{render, ScreenShader};
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("JKA ground occluder layout"),
        bind_group_layouts: &[Some(camera_layout)],
        immediate_size: 0,
    });
    CULL_MODES.map(|cull| render(device, ScreenShader::GroundOccluder, &wgpu::RenderPipelineDescriptor {
        label: Some("JKA ground occluder depth"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &crate::renderer::slang_source::no_module(device),
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuVertex>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3],
            })],
        },
        // The same faces as the base world pipelines.
        primitive: wgpu::PrimitiveState {
            cull_mode: match cull {
                CullMode::None => None,
                CullMode::Front => Some(wgpu::Face::Front),
                CullMode::Back => Some(wgpu::Face::Back),
            },
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth_format(),
            depth_write_enabled: Some(true),
            depth_compare: Some(camera_depth_compare()),
            stencil: Default::default(),
            // Reversed Z: negative moves away from the camera.
            bias: wgpu::DepthBiasState { constant: -64, slope_scale: -2.0, clamp: 0.0 },
        }),
        multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
        fragment: None,
        multiview_mask: None,
        cache: crate::pipeline_cache::get().as_ref(),
    }))
}

/// Static, opaque, undeformed and drawn by the main pass this frame.
/// Per-view filters (frustum, area, hidden surfaces) stay with the caller.
pub(in crate::renderer) fn occludes(batch: &WorldBatch, variant: &WorldPipelineVariant) -> bool {
    let source = &batch.source;
    let state = &source.pipeline;
    state.class == DrawClass::Opaque
        && state.blend == BlendMode::Opaque
        && state.depth_write
        && !(state.depth_equal || state.offset || state.depth_test_disabled)
        && !(state.auto_sprite || state.auto_sprite2 || state.deform_move)
        && source.deforms.is_empty()
        && !(source.foliage_wind || source.water || source.acid_slime || source.glass_primary)
        && !(source.late_sorted_material || source.fog_only || source.force_sight_only)
        && !batch.is_inline_entity
        && batch.ocean_pool.is_none()
        && !batch.promotion_replaced()
        // Tracks open holes in it.
        && !source.deep_snow
        && variant.pipeline(batch, false).is_some()
}

/// `occludes` for the Hi-Z early pass, as the `CULL_MODES` index to draw with.
/// Decided once per visible set, so a batch that some setting can replace later
/// (promoted river, lava, sea) never counts.
pub(in crate::renderer) fn hiz_side(batch: &WorldBatch) -> Option<usize> {
    let source = &batch.source;
    let state = &source.pipeline;
    let solid = state.class == DrawClass::Opaque
        && state.blend == BlendMode::Opaque
        && state.depth_write
        && !(state.depth_equal || state.offset || state.depth_test_disabled)
        && !(state.auto_sprite || state.auto_sprite2 || state.deform_move)
        && source.deforms.is_empty()
        && !(source.foliage_wind || source.water || source.acid_slime || source.glass_primary)
        && !(source.late_sorted_material || source.fog_only || source.force_sight_only)
        && !batch.is_inline_entity
        && batch.ocean_pool.is_none()
        && batch.ocean_owners == 0
        && batch.river_owner.is_none()
        && !(batch.lava_owned || batch.slime_owned || batch.under_sea || source.deep_snow);
    solid.then(|| CULL_MODES.iter().position(|&mode| mode == state.cull).unwrap_or(0))
}

/// An occluder's `CULL_MODES` index and its index range.
pub(in crate::renderer) fn range(batch: &WorldBatch) -> (usize, std::ops::Range<u32>) {
    let cull = batch.source.pipeline.cull;
    (CULL_MODES.iter().position(|&mode| mode == cull).unwrap_or(0), batch.indexed_range.clone())
}

/// Draws the ranges by cull mode in index order, joining neighbours into one draw.
pub(in crate::renderer) fn draw(
    pass: &mut wgpu::RenderPass<'_>, pipelines: &OccluderPipelines, ranges: &mut [(usize, std::ops::Range<u32>)],
) {
    ranges.sort_unstable_by_key(|(cull, range)| (*cull, range.start));
    for group in ranges.chunk_by(|a, b| a.0 == b.0) {
        pass.set_pipeline(&pipelines[group[0].0]);
        let mut pending = 0..0;
        for (_, range) in group {
            if range.start <= pending.end && !pending.is_empty() {
                pending.end = pending.end.max(range.end);
                continue;
            }
            if !pending.is_empty() { pass.draw_indexed(pending, 0, 0..1); }
            pending = range.clone();
        }
        if !pending.is_empty() { pass.draw_indexed(pending, 0, 0..1); }
    }
}
