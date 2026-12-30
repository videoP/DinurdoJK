//! Ordered authored BSP stages blend in display space, as in TaystJK.
//! Keep material stages and their fog redraws in one attachment scope.
use crate::renderer::{
    BlendFactor, BlendMode, DrawClass, MaterialFragmentKey, PipelineKey, WorldGpu,
    WorldShaderVariantKey,
};
use crate::material_flags::MATERIAL_FLAG_HEIGHT_MAP;
use super::types::WorldStage;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub(in crate::renderer) fn additive_pipeline(key: PipelineKey) -> bool {
    (matches!(
        key.blend,
        BlendMode::Custom(BlendFactor::SrcAlpha, BlendFactor::One)
            | BlendMode::Custom(BlendFactor::One, BlendFactor::One)
    ) && key.class == crate::renderer::DrawClass::Transparent)
        // Opaque stack that folded an additive stage (`plan_opaque_stack`).
        || (key.legacy_srgb_three_stage && key.additive_fusion_count == 1)
}

/// Color attachment format of an encoded world pass: the UNORM alias of an
/// sRGB scene, otherwise the float encoded-blend target.
pub(in crate::renderer) fn encoded_format(scene: wgpu::TextureFormat) -> wgpu::TextureFormat {
    if scene.is_srgb() { scene.remove_srgb_suffix() } else { wgpu::TextureFormat::Rgba16Float }
}

pub(super) fn ordinary_fragment(key: PipelineKey) -> bool {
    key.class != DrawClass::Sky && key.additive_fusion_count < 2 && !key.legacy_srgb_three_stage
}

/// Material jobs that can draw in display space: every blended stage, and an
/// opaque one only where `WorldTransparencyOrder` holds it back with its blended
/// siblings. Nothing under an opaque stage shows through, so everywhere else,
/// movers included, it draws in the base format and needs no second PSO.
pub(super) fn encoded_jobs<'a, B: WorldStage + 'a>(
    batches: impl Iterator<Item = &'a B>,
) -> BTreeSet<(PipelineKey, MaterialFragmentKey)> {
    let mut order = crate::renderer::frame::plan::WorldTransparencyOrder::default();
    batches.filter_map(|batch| {
        let source = batch.source();
        let key = source.pipeline;
        // The draw loop's call, with the choice that defers the most.
        let deferred = order.defer_stage(&source.vertices, source.bsp_shader_index, key.class, false,
            source.late_sorted_material, source.authored_sort_priority < crate::scene::SS_OPAQUE_SORT_PRIORITY);
        (key.class != DrawClass::Sky && (key.blend != BlendMode::Opaque || deferred))
            .then_some((key, batch.fragment_key()))
    }).collect()
}

/// Material jobs that only ever draw in display space, so a base-format PSO
/// would never be bound: every batch of the job is a static stage that is always
/// deferred. The deferred queues use the display-space PSO whenever the variant
/// has one (`encoded_world` in frame/draw.rs holds on every frame that draws BSP
/// stages). Glow and thermal replays, inline movers and snow shells draw base
/// format; glass has its own PSO. A replay counts only while `variant` has it on.
pub(super) fn encoded_only_jobs<'a, B: WorldStage + 'a>(
    batches: impl Iterator<Item = &'a B>,
    variant: WorldShaderVariantKey,
) -> BTreeSet<(PipelineKey, MaterialFragmentKey)> {
    use crate::renderer::frame::plan::WorldTransparencyOrder;
    let mut jobs = BTreeMap::<_, bool>::new();
    for batch in batches {
        let source = batch.source();
        let key = source.pipeline;
        if key.blend == BlendMode::Opaque || !super::pipelines::material_specialization_eligible(&key) { continue; }
        *jobs.entry((key, batch.fragment_key())).or_insert(true) &= !batch.is_inline_entity()
            && !(variant.glow_replay && source.authored_glow)
            && !(variant.thermal_replay && source.thermal_source_stage)
            && !source.glass_primary
            && u32::from(source.surface_material) != crate::renderer::MATERIAL_SNOW
            && WorldTransparencyOrder::always_deferred(
                key.class, key.offset, source.opaque_composite_before_clouds, source.late_sorted_material,
                source.authored_sort_priority < crate::scene::SS_OPAQUE_SORT_PRIORITY,
            );
    }
    jobs.into_iter().filter_map(|(job, encoded_only)| encoded_only.then_some(job)).collect()
}

/// FPS A/B: `DJK_AB_ENCODED_GENERAL=1` at launch restores the general programs.
pub(super) fn ab_general() -> bool {
    static GENERAL: OnceLock<bool> = OnceLock::new();
    *GENERAL.get_or_init(|| std::env::var_os("DJK_AB_ENCODED_GENERAL").is_some_and(|value| value == "1"))
}

/// A shared encoded pipeline may drop POM only when every uploaded batch
/// that can bind it lacks a height map. This includes inline and AUTO4 batches.
pub(super) fn no_height_keys<'a, B: WorldStage + 'a>(
    batches: impl Iterator<Item = &'a B>,
) -> BTreeSet<PipelineKey> {
    let mut uses_height = BTreeMap::<PipelineKey, bool>::new();
    for batch in batches {
        let key = batch.source().pipeline;
        if ordinary_fragment(key) {
            *uses_height.entry(key).or_default() |=
                batch.fragment_key().flags & MATERIAL_FLAG_HEIGHT_MAP != 0;
        }
    }
    uses_height.into_iter().filter_map(|(key, uses_height)| (!uses_height).then_some(key)).collect()
}

pub(super) fn effective_variant(
    mut variant: WorldShaderVariantKey, key: PipelineKey, no_height: &BTreeSet<PipelineKey>,
) -> WorldShaderVariantKey {
    // In the ordinary main fragment, parallax_uv returns the original UV
    // without HEIGHT_MAP, and the shared tangent-frame guard checks it too.
    if !variant.ray_traced_shadows && no_height.contains(&key) {
        variant.pom = false;
        variant.pom_mip_aware = false;
        variant.pom_adaptive_steps = false;
    }
    variant
}

pub(super) fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    samples: u32,
    key: PipelineKey,
    variant: WorldShaderVariantKey,
) -> wgpu::RenderPipeline {
    crate::renderer::create_world_pipeline_specialized(
        device, layout, format, key, samples, variant.legacy_fog,
        false, Some(variant), false, false, None, false, false, true, false, None,
    )
}

pub(in crate::renderer) fn pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    samples: u32,
    keys: impl Iterator<Item = PipelineKey>,
    variant: crate::renderer::WorldShaderVariantKey,
    parallel: bool,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Option<BTreeMap<PipelineKey, wgpu::RenderPipeline>> {
    let encoded_format = encoded_format(format);
    let keys = keys.collect::<std::collections::BTreeSet<_>>();
    if parallel {
        let jobs = keys.into_iter().filter(|key| key.class != crate::renderer::DrawClass::Sky)
            .collect::<Vec<_>>();
        let compiled = super::pipelines::compile_world_pipeline_jobs("encoded-world", &jobs, cancelled, |&key|
            create_pipeline(device, layout, encoded_format, samples, key, variant))?;
        return Some(jobs.into_iter().zip(compiled).collect());
    }
    let total = keys.iter().filter(|key| key.class != crate::renderer::DrawClass::Sky).count() as u32;
    Some(keys.into_iter().filter(|key| key.class != crate::renderer::DrawClass::Sky)
        .enumerate()
        .map(|(index, key)| {
            let stage = crate::pipeline_jobs::WorldPipelineStageGuard::begin_if_tracked(index as u32 + 1, total);
            let create = || create_pipeline(device, layout, encoded_format, samples, key, variant);
            let pipeline = if let Some(stage) = stage {
                let pipeline = stage.build(create);
                stage.finish("encoded-world", &key, false);
                pipeline
            } else {
                create()
            };
            (key, pipeline)
        })
        .collect())
}

pub(in crate::renderer) fn fog_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    samples: u32,
    keys: impl Iterator<Item = PipelineKey>,
    variant: crate::renderer::WorldShaderVariantKey,
    parallel: bool,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Option<BTreeMap<(PipelineKey, bool), wgpu::RenderPipeline>> {
    let keys = keys.collect::<std::collections::BTreeSet<_>>();
    if !variant.legacy_fog || !keys.iter().any(|key| additive_pipeline(*key)) {
        return Some(BTreeMap::new());
    }
    let encoded_format = encoded_format(format);
    if parallel {
        // Same jobs and dedup as the serial path below, compiled concurrently.
        let jobs = keys.into_iter().filter(|key| key.class != crate::renderer::DrawClass::Sky)
            .flat_map(|key| [false, true].map(move |depth| (key, depth)))
            .collect::<Vec<_>>();
        let unique = jobs.iter()
            .map(|&(original, depth)| super::pipelines::legacy_fog_pass_pipeline_key(original, depth))
            .collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        let compiled = super::pipelines::compile_world_pipeline_jobs("encoded-fog", &unique, cancelled, |&key|
            crate::renderer::create_world_pipeline_specialized(
                device, layout, encoded_format, key, samples,
                true, true, Some(variant), false, false, None, false, false, true, false, None,
            ))?;
        let by_key = unique.into_iter().zip(compiled).collect::<BTreeMap<_, _>>();
        return Some(jobs.into_iter().map(|(original, depth)| {
            let key = super::pipelines::legacy_fog_pass_pipeline_key(original, depth);
            ((original, depth), by_key[&key].clone())
        }).collect());
    }
    let mut compiled = BTreeMap::new();
    let total = 2 * keys.iter().filter(|key| key.class != crate::renderer::DrawClass::Sky).count() as u32;
    Some(keys.into_iter().filter(|key| key.class != crate::renderer::DrawClass::Sky)
        .flat_map(|key| [false, true].map(move |depth| (key, depth)))
        .enumerate()
        .map(|(index, (original, depth))| {
            let key = super::pipelines::legacy_fog_pass_pipeline_key(original, depth);
            let stage = crate::pipeline_jobs::WorldPipelineStageGuard::begin_if_tracked(index as u32 + 1, total);
            let reused = compiled.contains_key(&key);
            let mut create = || compiled.entry(key).or_insert_with(||
                crate::renderer::create_world_pipeline_specialized(
                    device, layout, encoded_format, key, samples,
                    true, true, Some(variant), false, false, None, false, false, true, false, None,
                )).clone();
            let pipeline = if let Some(stage) = stage {
                let pipeline = stage.build(create);
                stage.finish("encoded-fog", &(original, depth), reused);
                pipeline
            } else {
                create()
            };
            ((original, depth), pipeline)
        }).collect())
}

/// Resume the existing ordered command stream after changing attachment views.
/// Restore all world bindings because ending a render pass resets GPU state.
pub(in crate::renderer) fn resume<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    color: &wgpu::TextureView,
    resolve: Option<&wgpu::TextureView>,
    depth: &wgpu::TextureView,
    world: &WorldGpu,
    camera: &wgpu::BindGroup,
    lighting: &wgpu::BindGroup,
    shadow: &wgpu::BindGroup,
    planar: &wgpu::BindGroup,
    occlusion: Option<&wgpu::QuerySet>,
) -> wgpu::RenderPass<'a> {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("JKA ordered world blend continuation"),
        occlusion_query_set: occlusion,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            depth_slice: None,
            resolve_target: resolve,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    pass.set_bind_group(0, camera, &[]);
    pass.set_bind_group(2, lighting, &[]);
    pass.set_bind_group(3, shadow, &[]);
    pass.set_bind_group(4, planar, &[]);
    pass.set_vertex_buffer(0, world.vertex_buffer.slice(..));
    pass.set_vertex_buffer(1, world.legacy_dlight_surface_id_buffer.slice(..));
    pass.set_index_buffer(world.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    pass
}
