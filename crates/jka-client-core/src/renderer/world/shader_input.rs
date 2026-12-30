//! World and capsule shader stages from Slang source.
//!
//! Vulkan gets Slang's SPIR-V through passthrough, after Khronos validation and
//! with the bindings of the registered layout. DX12 gets Slang's HLSL
//! (`slang_dx12.rs`). Metal, and stages those routes cannot carry, import the
//! SPIR-V with Naga. A stage that does not compile leaves its pipeline invalid
//! and is reported: there is no second source.
use crate::renderer::{MaterialFragmentKey, WorldShaderVariantKey};
pub use jka_client_core::renderer::shader_input::*;
use std::sync::{Arc, OnceLock, atomic::Ordering};
#[path = "slang_world.rs"]
pub mod slang_world;

/// Sky box face and cloud layer pipelines: both stages from the Slang sky
/// source. The modules in `desc` are placeholders.
pub(in crate::renderer) fn create_sky_pipeline(
    device: &wgpu::Device, desc: &wgpu::RenderPipelineDescriptor<'_>,
) -> wgpu::RenderPipeline {
    use wgpu::hal::djk_shader_progress::{self as progress, Origin};
    let vertex_entry = desc.vertex.entry_point.unwrap_or_default();
    let original = desc.fragment.as_ref().expect("sky pipeline fragment stage");
    let entry = original.entry_point.expect("explicit sky fragment entry");
    let modules = (|| -> Result<_, String> {
        let map = desc.layout.and_then(registered_map).ok_or("BSP pipeline layout not registered")?;
        let route = slang_world::FragmentSource::Sky;
        Ok((slang_world::prepare_vertex(device, route, vertex_entry, &[], &map)?,
            slang_world::prepare(device, route, entry, &[], &map)?))
    })();
    match modules {
        Ok((vertex, fragment)) => {
            let mut slang = desc.clone();
            slang.vertex.module = &vertex;
            slang.fragment = Some(wgpu::FragmentState { module: &fragment, ..original.clone() });
            let pipeline = progress::with_native_pair(Some((Origin::Slang, Origin::Slang)),
                || device.create_render_pipeline(&slang));
            record_compiler(true, vertex_entry, entry, "trusted vertex and fragment");
            pipeline
        }
        Err(error) => {
            log_slang_failure(&format!("sky {entry}: {error}"));
            device.create_render_pipeline(desc)
        }
    }
}

#[derive(Clone)]
pub(in crate::renderer) struct StageModules {
    pub vertex: wgpu::ShaderModule,
    pub fragment: wgpu::ShaderModule,
}

pub(super) use slang_world::map_stage_scope;

struct BaseStage {
    stage: crate::slang_runtime::Stage,
    route: slang_world::FragmentSource,
    entry: &'static str,
    constants: Vec<(&'static str, f64)>,
    claimed: std::sync::atomic::AtomicBool,
    module: OnceLock<Result<wgpu::ShaderModule, String>>,
}

pub(super) struct BaseStages {
    stages: Vec<BaseStage>,
    pairs: std::collections::BTreeMap<(crate::renderer::PipelineKey, bool), (usize, usize)>,
    map: Arc<naga::back::spv::BindingMap>,
}

impl BaseStages {
    // PSO workers claim their own stages first. If another worker owns both,
    // use the wait to start an unclaimed dependency of a later pipeline.
    // Never wait inside an initializer, including on compiler failure.
    pub(super) fn resolve(&self, device: &wgpu::Device, job: (crate::renderer::PipelineKey, bool),
        cancelled: &std::sync::atomic::AtomicBool) -> Option<StageModules>
    {
        let &(vs, fs) = self.pairs.get(&job)?;
        let compile = |r: &BaseStage| slang_world::prepare_stage(device, r.stage, r.route,
            r.entry, &r.constants, &self.map, None);
        let vertex = &self.stages[vs];
        let fragment = &self.stages[fs];
        for r in [fragment, vertex].into_iter().chain(&self.stages) {
            if cancelled.load(Ordering::Acquire) { return None; }
            if fragment.module.get().is_some() && vertex.module.get().is_some() { break; }
            if !r.claimed.swap(true, Ordering::Relaxed) {
                r.module.get_or_init(|| compile(r));
            }
        }
        let _wait = (vertex.module.get().is_none() || fragment.module.get().is_none())
            .then(|| crate::slang_runtime::ShaderProfile::new("spv.base_pair_wait"));
        // OnceLock also handles a race between claiming and initializing.
        // The regular preparation reports a failed pair.
        let fragment = fragment.module.get_or_init(|| compile(fragment)).as_ref().ok()?;
        let vertex = vertex.module.get_or_init(|| compile(vertex)).as_ref().ok()?;
        Some(StageModules { vertex: vertex.clone(), fragment: fragment.clone() })
    }
}

pub(super) fn plan_base_stages(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, variant: WorldShaderVariantKey,
    jobs: &[(crate::renderer::PipelineKey, bool)], cancelled: &std::sync::atomic::AtomicBool,
) -> Option<BaseStages> {
    use crate::slang_runtime::Stage;
    use crate::renderer::models::pipelines::world_stage_inputs;
    if jobs.len() < 2 || variant.ray_traced_shadows
        || device.adapter_info().backend != wgpu::Backend::Vulkan
        || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)
    {
        return None;
    }
    let map = registered_map(layout)?;
    let mut stages = Vec::<BaseStage>::new();
    let mut pairs = std::collections::BTreeMap::new();
    for &(key, fog) in jobs {
        if cancelled.load(Ordering::Acquire) { return None; }
        let inputs = world_stage_inputs(key, fog, false, Some(variant), false,
            false, None, false, false, false);
        let (vertex_route, fragment_route) = routes(Some(variant), None, inputs.fragment_entry_point);
        // Only a handful of unique entries in a general pass. Compare full
        // overrides, including the per-fragment alpha-test bit.
        let mut intern = |stage: Stage, route: slang_world::FragmentSource, entry: &'static str, constants: Vec<(&'static str, f64)>| {
            if let Some(index) = stages.iter().position(|r| r.stage as u32 == stage as u32
                && r.route == route && r.entry == entry && r.constants == constants)
            {
                return index;
            }
            stages.push(BaseStage { stage, route, entry, constants,
                claimed: false.into(), module: OnceLock::new() });
            stages.len() - 1
        };
        let fs = intern(Stage::Fragment, fragment_route, inputs.fragment_entry_point, inputs.shader_constants.unwrap_or_default());
        let vs = intern(Stage::Vertex, vertex_route, inputs.vertex_entry_point, inputs.vertex_shader_constants.unwrap_or_default());
        pairs.insert((key, fog), (vs, fs));
    }
    (stages.len() < pairs.len() * 2).then_some(BaseStages { stages, pairs, map })
}

/// The vertex and fragment sources of a world pipeline. `None` is the companion
/// camera program, which has its own two-group layout.
fn routes(variant: Option<WorldShaderVariantKey>, material: Option<MaterialFragmentKey>,
    fragment_entry: &str) -> (slang_world::FragmentSource, slang_world::FragmentSource) {
    use slang_world::FragmentSource;
    let Some(variant) = variant else { return (FragmentSource::Companion, FragmentSource::Companion) };
    if variant.ubershader && !variant.ray_traced_shadows {
        let route = if matches!(fragment_entry, "fs_sky" | "fs_sky_outer") { FragmentSource::UbershaderSky }
            else { FragmentSource::Ubershader };
        return (route, route);
    }
    let glass = variant.rt_receiver_glass;
    // Encoded blending is the LEGACY_WORLD_ENCODED_BLEND override, not a source.
    let surface = match (variant.ray_traced_shadows, variant.live_gi) {
        (true, true) => FragmentSource::RtLeanLiveGi(glass),
        (true, false) => FragmentSource::RtLean(glass),
        (false, true) => FragmentSource::LeanLiveGi,
        (false, false) => FragmentSource::Lean,
    };
    let fragment = match (fragment_entry, material) {
        ("fs_generated", Some(material)) => {
            let route = FragmentSource::Generated(variant, material);
            return (route, route);
        }
        // The sky traces no rays; it only needs the pipeline's layout.
        ("fs_sky" | "fs_sky_outer", _) => return (FragmentSource::Sky, FragmentSource::Sky),
        // The minimal entries have no dynamic receiver for live GI to light.
        ("fs_world_minimal", _) if !variant.ray_traced_shadows => return (FragmentSource::Lean, FragmentSource::Lean),
        ("fs_material_map_debug" | "fs_material_map_skip" | "fs_cost", _) => FragmentSource::Diagnostics,
        _ => surface,
    };
    (surface, fragment)
}

/// Both stages of a world pipeline. `None` after reporting why one did not compile.
pub(in crate::renderer) fn prepare(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, variant: Option<WorldShaderVariantKey>,
    material: Option<MaterialFragmentKey>,
    vertex_entry: &str, fragment_entry: &str,
    vertex_constants: &[(&str, f64)], fragment_constants: &[(&str, f64)],
) -> Option<StageModules> {
    use crate::slang_runtime::Stage;
    let (vertex_route, fragment_route) = routes(variant, material, fragment_entry);
    let modules = (|| -> Result<StageModules, String> {
        let map = registered_map(layout).ok_or("BSP pipeline layout not registered")?;
        let prepare_vertex = || slang_world::prepare_vertex(device, vertex_route, vertex_entry, vertex_constants, &map);
        // Compile the vertex while another worker finishes a shared fragment.
        let mut early = None;
        let fragment = slang_world::prepare_stage(device, Stage::Fragment, fragment_route, fragment_entry,
            fragment_constants, &map, Some(&mut || early = Some(prepare_vertex())))?;
        let vertex = early.unwrap_or_else(prepare_vertex)?;
        Ok(StageModules { vertex, fragment })
    })();
    modules.map_err(|error| log_slang_failure(&format!("BSP {}/{} {vertex_entry}/{fragment_entry}: {error}",
        vertex_route.name(), fragment_route.name()))).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rt_receiver_layout_packs_acceleration_structure_and_sparse_cache() {
        use crate::renderer::lighting::{ray_tracing::rt_receiver_layout_entries, rt_diagnostics::ReceiverFeatures};
        for glass in [false, true] {
            let entries = rt_receiver_layout_entries(ReceiverFeatures { glass });
            let map = native_binding_map(&[&[], &[], &[], &entries]).unwrap();
            // Base + sparse cache, Tidewater (21..31, 39 and 40), snow melt, wall rain and the rain field.
            assert_eq!(map.len(), 17 + 13 + 3);
            assert_eq!(map[&naga::ResourceBinding { group: 3, binding: 41 }].binding, 32);
            assert_eq!(map[&naga::ResourceBinding { group: 3, binding: 38 }].binding, 29);
            for binding in 0..16 {
                assert_eq!(map[&naga::ResourceBinding { group: 3, binding }].binding, binding);
            }
            assert!(matches!(entries.iter().find(|entry| entry.binding == 8).unwrap().ty,
                wgpu::BindingType::AccelerationStructure { vertex_return: false }));
            assert!(!map.contains_key(&naga::ResourceBinding { group: 3, binding: 16 }));
            assert_eq!(map[&naga::ResourceBinding { group: 3, binding: 17 }].binding, 16);
        }
    }
}
