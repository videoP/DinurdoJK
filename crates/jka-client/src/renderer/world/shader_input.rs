//! World-stage input-format A/B, deliberately independent of fragment program mode.
//!
//! Mode 0 uses the existing WGSL modules and pipeline overrides unchanged.
//! Modes 1 and 4 use wgpu's SPIR-V importer after Khronos validation.
//! Modes 2 and 3 use Vulkan passthrough for common lean BSP entry pairs
//! on the registered layout. Modes 3 and 4 also run Khronos optimization.
//! The disk cache separates logical and native bindings and keys each stage
//! on its source, entry point, mode, layout mapping, and reachable overrides.
//!
//! This is an on-demand *persistent* SPIR-V cache, not a claim that every modded
//! shader has been precompiled into the executable. First use must parse WGSL.
//! RT BSP fragments use the Vulkan Slang route in mode 5; other RT input modes retain WGSL.
use crate::renderer::{MaterialFragmentKey, WorldShaderFamily, WorldShaderVariantKey};
use crate::renderer::world::programs::StageProgram;
use std::{borrow::Cow, cell::OnceCell, collections::HashSet, path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock, atomic::{AtomicU64, Ordering}}};
use sha2::{Digest, Sha256};
use spirv_tools::{opt::Optimizer, val::Validator, TargetEnv};

#[path = "slang_fragment_probe.rs"]
mod slang_fragment_probe;

#[path = "slang_bsp_fragment.rs"]
mod slang_bsp_fragment;

#[path = "slang_world.rs"]
mod slang_world;

#[path = "slang_stage_ram.rs"]
mod slang_stage_ram;

#[cfg(windows)]
#[path = "slang_dx12.rs"]
mod slang_dx12;

/// All Slang sources that already have a Vulkan recipe may try the validated
/// SPIR-V input on DX12. Unlike passthrough, this uses the ordinary wgpu ABI.
pub(in crate::renderer) fn dx12_slang_bridge_enabled(device: &wgpu::Device) -> bool {
    #[cfg(windows)]
    {
        static ENABLED: OnceLock<bool> = OnceLock::new();
        device.adapter_info().backend == wgpu::Backend::Dx12
            && *ENABLED.get_or_init(|| std::env::var("DJK_SLANG_DX12").as_deref() == Ok("1"))
    }
    #[cfg(not(windows))]
    { let _ = device; false }
}

/// Native DXIL Phase 3 remains available for explicit A/B testing only.
/// It does not determine which sources can use the general bridge.
#[cfg(windows)]
fn dx12_native_pilot_enabled(device: &wgpu::Device, source: &str) -> bool {
    static PILOT: OnceLock<bool> = OnceLock::new();
    *PILOT.get_or_init(|| std::env::var("DJK_SLANG_DX12_NATIVE").as_deref() == Ok("1"))
        && slang_dx12::source_enabled(device, source)
}

/// Vulkan's compact physical descriptor numbering is NOT a DX12 input ABI.
/// Keep all logical bindings for wgpu's validated SPIR-V import. The HAL
/// already allocates physical registers, descriptor views and sampler indices.
pub(super) fn logical_binding_map(map: &naga::back::spv::BindingMap) -> naga::back::spv::BindingMap {
    map.iter().map(|(binding, info)| (*binding, naga::back::spv::BindingInfo {
        descriptor_set: binding.group, binding: binding.binding,
        binding_array_size: info.binding_array_size,
    })).collect()
}

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
#[path = "encoded_layout_probe.rs"]
mod encoded_layout_probe;

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
pub(in crate::renderer) fn register_fragment_probe() {
    wgpu::hal::djk_shader_progress::set_naga_stage_observer(report_naga_stage);
    wgpu::hal::djk_shader_progress::set_dx12_stage_observer(report_dx12_stage);
    if encoded_layout_probe::enabled() {
        wgpu::hal::vulkan::set_fragment_probe(encoded_layout_probe::candidate);
    } else if slang_fragment_probe::enabled() {
        wgpu::hal::vulkan::set_fragment_probe(slang_fragment_probe::intermediate_candidate);
    }
}

/// Catch-all for the fallback log: passes that build their pipeline straight
/// from WGSL never reach a Slang route that could report them. Vertex stages are
/// left out because the BSP world route keeps its Naga vertex by design.
#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
fn report_naga_stage(label: Option<&str>, stage: &str, entry: &str) {
    let label = label.unwrap_or("-");
    if label.starts_with("(wgpu") { return; }
    crate::logging::shader_event(crate::logging::ShaderEvent::Unported,
        &format!("Naga {stage} stage entry={entry} pipeline={label}"));
}

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
fn report_dx12_stage(label: Option<&str>, stage: &str, entry: &str, bridge: bool) {
    use crate::logging::{shader_event, ShaderEvent};
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var("DJK_SLANG_DX12").as_deref() == Ok("1")) { return; }
    let label = label.unwrap_or("-");
    if label.starts_with("(wgpu") { return; }
    if bridge {
        shader_event(ShaderEvent::Bridge, &format!("DX12 Slang SPIR-V -> Naga HLSL {stage} entry={entry} pipeline={label}"));
    } else {
        shader_event(ShaderEvent::Unported, &format!("DX12 non-Slang validated {stage} entry={entry} pipeline={label}"));
    }
}

static CACHE_ROOT: OnceLock<PathBuf> = OnceLock::new();
static CACHE_HITS: AtomicU64 = AtomicU64::new(0);
static CACHE_MISSES: AtomicU64 = AtomicU64::new(0);
static WGSL_FALLBACKS: AtomicU64 = AtomicU64::new(0);
static NATIVE_PAIRS: AtomicU64 = AtomicU64::new(0);
static SLANG_PIPELINES: AtomicU64 = AtomicU64::new(0);
static NAGA_PIPELINES: AtomicU64 = AtomicU64::new(0);

// Log each distinct bounded Slang selection failure once even if earlier
// unsupported world passes consumed the normal fallback log's sample budget.
/// Whether a Naga fallback followed a rejected attempt or a missing route.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::renderer) enum SlangFallback { Failed, Unported }

impl SlangFallback {
    fn event(self) -> crate::logging::ShaderEvent {
        match self {
            Self::Failed => crate::logging::ShaderEvent::Failed,
            Self::Unported => crate::logging::ShaderEvent::Unported,
        }
    }
}

pub(in crate::renderer) fn log_slang_fallback(kind: SlangFallback, reason: &str) {
    crate::logging::shader_event(kind.event(), &format!("Slang -> Naga: {reason}"));
    static REASONS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let mut reasons = REASONS.get_or_init(|| Mutex::new(HashSet::new()))
        .lock().unwrap_or_else(|p| p.into_inner());
    if (reasons.len() < 64 && reasons.insert(reason.to_owned())) || crate::pipeline_jobs::pipeline_trace_enabled() {
        eprintln!("[SHADER COMPILER FALLBACK] Naga: {reason}");
    }
}

pub(in crate::renderer) fn compiler_counts() -> (u64, u64) {
    (SLANG_PIPELINES.load(Ordering::Relaxed), NAGA_PIPELINES.load(Ordering::Relaxed))
}

// Called only after a successful PSO creation (or exact PSO reuse), not
// after module creation. These are session request counts, not scene draws.
pub(in crate::renderer) fn record_compiler(slang: bool, vs: &str, fs: &str, reason: &str) {
    // Failures are recorded where they occur; this names each Naga pass.
    if !slang && !matches!(reason, "pipeline fallback" | "exact pipeline reuse") {
        crate::logging::shader_event(crate::logging::ShaderEvent::Unported,
            &format!("Naga pipeline vs={vs} fs={fs}: {reason}"));
    }
    let counter = if slang { &SLANG_PIPELINES } else { &NAGA_PIPELINES };
    let count = counter.fetch_add(1, Ordering::Relaxed) + 1;
    if count <= 4 || count.is_power_of_two() || crate::pipeline_jobs::pipeline_trace_enabled() {
        eprintln!("[SHADER COMPILER] fragment={} vs={vs} fs={fs} count={count} reason={reason}",
            if slang { "slang" } else { "naga" });
        if slang {
            eprintln!("[SLANG STAGE CACHE] capsule {}", slang_stage_ram::report());
        }
    }
}
// A rejected variant never gets submitted to wgpu again during this session.
// Useful when many map surfaces share a shader with a Naga SPIR-V round-trip bug.
static REJECTED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
// Keep concurrent misses for a shared stage from compiling it multiple times.
// Compile and validation can hold a stripe for over a second. Use 12 bits
// of the existing digest so unrelated vertex/fragment requests rarely queue.
static CACHE_WRITES: [Mutex<()>; 4096] = [const { Mutex::new(()) }; 4096];
// Hold only the most recently registered lean layout and its physical bindings.
static NATIVE_LAYOUT: Mutex<Option<(wgpu::PipelineLayout, Arc<naga::back::spv::BindingMap>)>> =
    Mutex::new(None);
static ENHANCED_LAYOUT: Mutex<Option<(wgpu::PipelineLayout, Arc<naga::back::spv::BindingMap>)>> =
    Mutex::new(None);

pub(in crate::renderer) fn register_enhanced_layout(
    layout: &wgpu::PipelineLayout,
    groups: &[&[wgpu::BindGroupLayoutEntry]],
) {
    let map = native_binding_map(groups);
    *ENHANCED_LAYOUT.lock().unwrap_or_else(|p| p.into_inner()) = match map {
        Ok(map) => Some((layout.clone(), Arc::new(map))),
        Err(error) => {
            eprintln!("[SHADER INPUT] enhanced native layout unavailable: {error}");
            None
        }
    };
}

fn native_binding_map(groups: &[&[wgpu::BindGroupLayoutEntry]]) -> Result<naga::back::spv::BindingMap, String> {
    let mut map = naga::back::spv::BindingMap::default();
    for (group, entries) in groups.iter().enumerate() {
        // wgpu-core supplies bindings in ascending order and Vulkan HAL packs
        // ordinary descriptors into consecutive physical binding numbers.
        let mut entries = entries.to_vec();
        entries.sort_unstable_by_key(|entry| entry.binding);
        for (slot, entry) in entries.iter().enumerate() {
            if entry.count.is_some() || !matches!(entry.ty,
                wgpu::BindingType::Buffer { .. } | wgpu::BindingType::Sampler(_)
                | wgpu::BindingType::Texture { .. } | wgpu::BindingType::AccelerationStructure { .. }) {
                return Err(format!("unsupported native binding {group}:{}", entry.binding));
            }
            let logical = naga::ResourceBinding { group: group as u32, binding: entry.binding };
            let physical = naga::back::spv::BindingInfo {
                descriptor_set: group as u32, binding: slot as u32, binding_array_size: None,
            };
            if map.insert(logical, physical).is_some() {
                return Err("duplicate native binding".into());
            }
        }
    }
    Ok(map)
}

pub(in crate::renderer) fn register_native_layout(
    layout: &wgpu::PipelineLayout,
    groups: &[&[wgpu::BindGroupLayoutEntry]],
) {
    let registered = native_binding_map(groups);
    let mut slot = NATIVE_LAYOUT.lock().unwrap_or_else(|p| p.into_inner());
    *slot = match registered {
        Ok(map) => Some((layout.clone(), Arc::new(map))),
        Err(error) => {
            eprintln!("[SHADER INPUT] native layout disabled: {error}");
            None
        }
    };
}

fn registered_map(layout: &wgpu::PipelineLayout) -> Option<Arc<naga::back::spv::BindingMap>> {
    NATIVE_LAYOUT.lock().unwrap_or_else(|p| p.into_inner()).as_ref()
        .filter(|(registered, _)| registered == layout)
        .map(|(_, map)| Arc::clone(map))
}

// RT replaces group 3 only. All other groups are the exact same handles and
// entry lists registered in initialize.rs for the corresponding raster layout.
type RegisteredLayout = (wgpu::PipelineLayout, Arc<naga::back::spv::BindingMap>);
static RT_LAYOUTS: Mutex<[Option<RegisteredLayout>; 2]> = Mutex::new([None, None]);

pub(in crate::renderer) fn clear_rt_layouts() {
    *RT_LAYOUTS.lock().unwrap_or_else(|p| p.into_inner()) = [None, None];
}

pub(in crate::renderer) fn unregister_rt_layouts(lean: &wgpu::PipelineLayout, enhanced: &wgpu::PipelineLayout) {
    let mut layouts = RT_LAYOUTS.lock().unwrap_or_else(|p| p.into_inner());
    for slot in layouts.iter_mut() {
        if slot.as_ref().is_some_and(|(layout, _)| layout == lean || layout == enhanced) {
            *slot = None;
        }
    }
}

pub(in crate::renderer) fn register_rt_layouts(
    lean: &wgpu::PipelineLayout, raster_lean: &wgpu::PipelineLayout,
    enhanced: &wgpu::PipelineLayout, raster_enhanced: &wgpu::PipelineLayout,
    receiver: &[wgpu::BindGroupLayoutEntry],
) {
    let build = |rt: &wgpu::PipelineLayout, base: Option<Arc<naga::back::spv::BindingMap>>|
        -> Result<RegisteredLayout, String> {
        let base = base.ok_or("matching raster layout not registered")?;
        let mut map = (*base).clone();
        map.retain(|logical, _| logical.group != 3);
        // HAL assigns one physical slot per ordinary descriptor, including
        // acceleration structures. In group 3 logical 17 becomes physical 16.
        map.extend(native_binding_map(&[&[], &[], &[], receiver])?);
        Ok((rt.clone(), Arc::new(map)))
    };
    let enhanced_base = ENHANCED_LAYOUT.lock().unwrap_or_else(|p| p.into_inner()).as_ref()
        .filter(|(registered, _)| registered == raster_enhanced)
        .map(|(_, map)| Arc::clone(map));
    let lean_base = registered_map(raster_lean);
    // An offscreen renderer with unregistered raster layouts must not evict
    // the main renderer's native RT layouts.
    if lean_base.is_none() && enhanced_base.is_none() {
        return;
    }
    let results = [build(lean, lean_base), build(enhanced, enhanced_base)];
    *RT_LAYOUTS.lock().unwrap_or_else(|p| p.into_inner()) = results.map(|result| match result {
        Ok(registered) => Some(registered),
        Err(error) => {
            eprintln!("[SHADER INPUT] RT native layout unavailable: {error}");
            None
        }
    });
}

fn rt_registered_map(layout: &wgpu::PipelineLayout) -> Option<Arc<naga::back::spv::BindingMap>> {
    RT_LAYOUTS.lock().unwrap_or_else(|p| p.into_inner()).iter().flatten()
        .find(|(registered, _)| registered == layout)
        .map(|(_, map)| Arc::clone(map))
}

/// Physical bindings of either registered raster BSP layout.
fn raster_map(layout: &wgpu::PipelineLayout) -> Option<Arc<naga::back::spv::BindingMap>> {
    registered_map(layout).or_else(|| {
        ENHANCED_LAYOUT.lock().unwrap_or_else(|p| p.into_inner()).as_ref()
            .filter(|(registered, _)| registered == layout).map(|(_, map)| Arc::clone(map))
    })
}

/// Sky box face and cloud layer pipelines: both stages from the Slang sky
/// source. `desc` is the complete WGSL descriptor and remains the fallback.
pub(in crate::renderer) fn create_sky_pipeline(
    device: &wgpu::Device, enhanced: bool, desc: &wgpu::RenderPipelineDescriptor<'_>,
) -> wgpu::RenderPipeline {
    use wgpu::hal::djk_shader_progress::{self as progress, Origin};
    let vertex_entry = desc.vertex.entry_point.unwrap_or_default();
    let original = desc.fragment.as_ref().expect("sky pipeline fragment stage");
    let entry = original.entry_point.expect("explicit sky fragment entry");
    if !dx12_slang_bridge_enabled(device) && (device.adapter_info().backend != wgpu::Backend::Vulkan
        || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS))
    {
        let pipeline = device.create_render_pipeline(desc);
        record_compiler(false, vertex_entry, entry, "sky Slang backend unavailable");
        return pipeline;
    }
    let native = (|| -> Result<wgpu::RenderPipeline, String> {
        let map = desc.layout.and_then(raster_map).ok_or("BSP logical layout unavailable")?;
        let route = slang_world::FragmentSource::Sky(enhanced);
        let module = slang_world::prepare(device, route, entry, &[], &map)?;
        let vertex = slang_world::prepare_vertex(device, route, vertex_entry, &[], &map)?;
        let mut slang = desc.clone();
        slang.vertex.module = &vertex;
        slang.vertex.compilation_options = Default::default();
        slang.fragment = Some(wgpu::FragmentState {
            module: &module, compilation_options: Default::default(), ..original.clone()
        });
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let pipeline = progress::with_native_pair(Some((Origin::Slang, Origin::Slang)),
            || device.create_render_pipeline(&slang));
        let validation = futures_lite::future::block_on(validation.pop());
        let internal = futures_lite::future::block_on(internal.pop());
        match validation.or(internal) {
            Some(error) => Err(error.to_string()),
            None => Ok(pipeline),
        }
    })();
    match native {
        Ok(pipeline) => {
            record_compiler(true, vertex_entry, entry, "trusted vertex and fragment");
            pipeline
        }
        Err(error) => {
            log_slang_fallback(SlangFallback::Failed, &format!("sky {entry}: {error}"));
            let pipeline = device.create_render_pipeline(desc);
            record_compiler(false, vertex_entry, entry, "pipeline fallback");
            pipeline
        }
    }
}

fn is_native(mode: u8) -> bool { matches!(mode, 2 | 3) }
fn optimized(mode: u8) -> bool { matches!(mode, 3 | 4) }

fn validate_khronos(words: &[u32]) -> Result<(), String> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.validate_khronos");
    spirv_tools::val::create(Some(TargetEnv::Vulkan_1_1)).validate(words, None)
        .map_err(|error| format!("Khronos spirv-val: {error:?}"))
}

fn optimize_words(words: &[u32]) -> Result<Vec<u32>, String> {
    let mut optimizer = spirv_tools::opt::create(Some(TargetEnv::Vulkan_1_1));
    optimizer.register_performance_passes();
    let mut diagnostics = Vec::new();
    let options = spirv_tools::opt::Options { preserve_bindings: true, ..Default::default() };
    let output = optimizer.optimize(words, &mut |message: spirv_tools::error::Message| {
        diagnostics.push(format!("{message:?}"));
    }, Some(options)).map_err(|error| format!("Khronos spirv-opt: {error:?}: {}", diagnostics.join("; ")))?;
    Ok(output.as_words().to_vec())
}

pub(in crate::renderer) fn install_cache_root(base: &Path) -> Result<(), String> {
    let root = crate::pipeline_cache::shader_test_root(base)?
        .unwrap_or_else(|| jka_assets::pk3::dinurdojk_cache_directory(base)).join("world_spirv");
    if std::env::var_os("DINURDOJK_VK_CACHE_TEST_ROOT").is_some() {
        eprintln!("[SHADER PROFILE] isolated world cache={}", root.display());
    }
    let _ = CACHE_ROOT.set(root);
    Ok(())
}

fn source_for(variant: WorldShaderVariantKey, material: Option<MaterialFragmentKey>) -> String {
    if let Some(material) = material {
        if matches!(material.program, StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced) {
            return super::programs::generated_source(variant, material);
        }
    }
    if enhanced_world_source(variant, material) {
        ENHANCED_SOURCE.get_or_init(|| crate::renderer::compose_world_shader(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp.wgsl")))).clone()
    } else {
        LEAN_SOURCE.get_or_init(|| crate::renderer::compose_world_shader(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp_lean.wgsl")))).clone()
    }
}

fn enhanced_world_source(variant: WorldShaderVariantKey, material: Option<MaterialFragmentKey>) -> bool {
    variant.family() == WorldShaderFamily::Enhanced
        && material.is_none_or(|m| matches!(m.program, StageProgram::Specialized | StageProgram::SharedEnhanced))
}
static LEAN_SOURCE: OnceLock<String> = OnceLock::new();
static ENHANCED_SOURCE: OnceLock<String> = OnceLock::new();

fn entry_cache_id(source_digest: &[u8], stage: naga::ShaderStage, entry: &str) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update(b"dinurdojk/world-spv/naga30/ndc-y-up-v4\0");
    sha.update(source_digest);
    sha.update([match stage { naga::ShaderStage::Vertex => 1, naga::ShaderStage::Fragment => 2, _ => 3 }]);
    sha.update(entry.as_bytes());
    sha.finalize().into()
}

fn cache_id(
    entry_id: &[u8; 32], unused: &str, constants: &[(&str, f64)],
    mode: u8, native_map: Option<&naga::back::spv::BindingMap>,
) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update(b"dinurdojk/world-spv/khronos-0.13.3/vulkan11-v5\0");
    sha.update(entry_id);
    sha.update([mode]);
    sha.update((native_map.map_or(0, |map| map.len()) as u64).to_le_bytes());
    if let Some(map) = native_map {
        for (logical, physical) in map {
            for value in [logical.group, logical.binding, physical.descriptor_set, physical.binding] {
                sha.update(value.to_le_bytes());
            }
        }
    }
    let unused: HashSet<_> = unused.lines().collect();
    let mut constants = constants.iter().copied()
        .filter(|(name, _)| !unused.contains(name))
        .collect::<Vec<_>>();
    constants.sort_by(|(name_a, _), (name_b, _)| name_a.cmp(name_b));
    for (name, value) in constants {
        sha.update(name.as_bytes());
        sha.update([0]);
        sha.update(value.to_bits().to_le_bytes());
    }
    sha.finalize().into()
}

fn hex_id(id: &[u8; 32]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

fn cache_write_lock(id: &[u8; 32]) -> std::sync::MutexGuard<'static, ()> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.stripe_lock_wait");
    CACHE_WRITES[usize::from(u16::from_be_bytes([id[0], id[1]])) % CACHE_WRITES.len()]
        .lock().unwrap_or_else(|p| p.into_inner())
}

fn cache_checksum(id: &[u8; 32], bytes: &[u8]) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update(id);
    sha.update(bytes);
    sha.finalize().into()
}

fn read_cache(path: &Path, id: &[u8; 32]) -> Option<Vec<u8>> {
    read_stage_cache(path, id, None).map(|(bytes, _)| bytes)
}

fn read_stage_cache(path: &Path, id: &[u8; 32], linked: Option<&[u8; 32]>) -> Option<(Vec<u8>, bool)> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.read_checksum");
    let mut bytes = std::fs::read(path).ok()?;
    let data_len = bytes.len().checked_sub(32)?;
    let (data, checksum) = bytes.split_at(data_len);
    let is_linked = cache_checksum(id, data).as_slice() != checksum;
    if is_linked && cache_checksum(linked?, data).as_slice() != checksum { return None; }
    bytes.truncate(data_len);
    Some((bytes, is_linked))
}

fn read_words(path: &Path, id: &[u8; 32]) -> Option<Vec<u32>> {
    read_stage_words(path, id, None).map(|(words, _)| words)
}

fn read_stage_words(path: &Path, id: &[u8; 32], linked: Option<&[u8; 32]>) -> Option<(Vec<u32>, bool)> {
    let (binary, is_linked) = read_stage_cache(path, id, linked)?;
    if binary.len() < 20 || binary.len() % 4 != 0 { return None; }
    let words = binary.chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect::<Vec<_>>();
    (words.first() == Some(&0x0723_0203)).then_some((words, is_linked))
}
fn persist_cache(path: &Path, id: &[u8; 32], mut bytes: Vec<u8>) -> bool {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.persist");
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() { return false; }
    }
    let checksum = cache_checksum(id, &bytes);
    bytes.extend_from_slice(&checksum);
    // Atomic publication keeps incomplete writes out of future lookups.
    let thread_id = format!("{:?}", std::thread::current().id())
        .replace('(', "_").replace(')', "");
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
    let temporary = path.with_extension(format!("{extension}.{}.{thread_id}.tmp", std::process::id()));
    let saved = std::fs::write(&temporary, &bytes)
        .and_then(|()| std::fs::rename(&temporary, path)).is_ok();
    let _ = std::fs::remove_file(temporary);
    saved
}

struct ParsedShader {
    module: naga::Module,
    info: naga::valid::ModuleInfo,
}

fn parse_shader(source: &str) -> Result<ParsedShader, String> {
    wgpu::hal::djk_slang_capture::naga_use("WGSL parse", "BSP WGSL input specialization", format_args!("world stage"));
    let shader = naga::front::wgsl::parse_str(source)
        .map_err(|e| format!("WGSL parse: {}", e.emit_to_string(source)))?;
    wgpu::hal::djk_slang_capture::naga_use("validation", "BSP WGSL input specialization", format_args!("world stage"));
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()
    ).validate(&shader).map_err(|e| format!("WGSL validate: {e}"))?;
    Ok(ParsedShader { module: shader, info })
}

fn unused_overrides(shader: &ParsedShader, stage: naga::ShaderStage, entry: &str) -> Result<String, String> {
    let mut compacted = shader.module.clone();
    compacted.entry_points.retain(|point| point.stage == stage && point.name == entry);
    if compacted.entry_points.is_empty() {
        return Err(format!("WGSL missing entry {stage:?}::{entry}"));
    }
    // Match process_overrides so dependencies through helper functions,
    // initializers, and types all count. Keep explicit numeric IDs in the key
    // because Naga accepts multiple spellings of them.
    naga::compact::compact(&mut compacted, naga::compact::KeepUnused::No);
    let retained: HashSet<_> = compacted.overrides.iter()
        .filter_map(|(_, value)| value.name.as_deref())
        .collect();
    let unused = shader.module.overrides.iter()
        .filter(|(_, value)| value.id.is_none())
        .filter_map(|(_, value)| value.name.as_deref())
        .filter(|name| !retained.contains(name))
        .collect::<Vec<_>>();
    Ok(unused.join("\n"))
}

fn compile_words(
    shader: &ParsedShader, stage: naga::ShaderStage, entry: &str,
    constants: &[(&str, f64)], native_map: Option<&naga::back::spv::BindingMap>,
) -> Result<Vec<u32>, String> {
    let values: naga::back::PipelineConstants = constants.iter()
        .map(|(key, value)| ((*key).to_owned(), *value)).collect();
    // Crucial for passthrough: wgpu 30 cannot apply these WGSL overrides to a
    // native SPIR-V module. Bake the exact per-entry values into SPIR-V instead.
    let (shader, info) = naga::back::pipeline_constants::process_overrides(
        &shader.module, &shader.info, Some((stage, entry)), &values,
    ).map_err(|e| format!("resolve override constants: {e}"))?;
    let mut options = spv_writer_options();
    if let Some(map) = native_map {
        options.binding_map = map.clone();
        let restrict = naga::proc::BoundsCheckPolicy::Restrict;
        options.bounds_check_policies = naga::proc::BoundsCheckPolicies {
            index: restrict, buffer: restrict, image_load: restrict, binding_array: restrict,
        };
        use naga::back::spv::Capability as C;
        // The registered world layout already requires a depth cube-array
        // texture for local shadows, as does the normal wgpu Vulkan path.
        options.capabilities = Some([C::Shader, C::Matrix, C::ImageQuery,
            C::DerivativeControl, C::Sampled1D, C::Image1D, C::SampledCubeArray].into_iter().collect());
        options.use_storage_input_output_16 = false;
    } else {
        // The wgpu importer expects logical bindings; HAL remaps them later.
        for binding in shader.global_variables.iter().filter_map(|(_, global)| global.binding) {
            options.binding_map.insert(binding, naga::back::spv::BindingInfo {
                descriptor_set: binding.group, binding: binding.binding, binding_array_size: None,
            });
        }
    }
    wgpu::hal::djk_slang_capture::naga_use("SPIR-V generation", "BSP Naga specialization",
        format_args!("stage={stage:?}, entry={entry}"));
    naga::back::spv::write_vec(
        &shader, &info, &options,
        Some(&naga::back::spv::PipelineOptions {
            shader_stage: stage, entry_point: entry.to_owned(),
        }),
    ).map_err(|e| format!("SPIR-V emission: {e}"))
}

/// WGPU 30's `ShaderSource::SpirV` imports with
/// `adjust_coordinate_space: false` (the NDC_Y_UP convention). Naga's
/// SPIR-V writer defaults to ADJUST_COORDINATE_SPACE, which flips position.y.
/// A converted vertex shader with that default flips triangle winding and
/// can make the BSP appear mirrored, upside down, or inside out.
fn spv_writer_options() -> naga::back::spv::Options<'static> {
    let mut options = naga::back::spv::Options::default();
    options.flags.remove(naga::back::spv::WriterFlags::ADJUST_COORDINATE_SPACE);
    // Never invent descriptor bindings for a program that is not ready to
    // emit valid SPIR-V: compilation failure must use the WGSL fallback.
    options.fake_missing_bindings = false;
    options
}

/// Match WGPU 30's validated-SPIR-V importer exactly, including its NDC
/// convention. Using Naga's importer defaults here silently hides Y flips.
#[cfg(test)]
fn spv_import_options() -> naga::front::spv::Options {
    naga::front::spv::Options {
        adjust_coordinate_space: false,
        strict_capabilities: true,
        block_ctx_dump_prefix: None,
    }
}

#[cfg(test)]
#[test]
fn dx12_bridge_preserves_sparse_logical_bindings() {
    let mut physical = naga::back::spv::BindingMap::default();
    let key = naga::ResourceBinding { group: 2, binding: 17 };
    physical.insert(key, naga::back::spv::BindingInfo { descriptor_set: 2, binding: 3, binding_array_size: None });
    let logical = logical_binding_map(&physical);
    assert_eq!(logical[&key].descriptor_set, 2);
    assert_eq!(logical[&key].binding, 17);
    assert_eq!(physical[&key].binding, 3);
    // Two OpDecorate instructions for the same descriptor id. The bridge
    // must preserve binding 17; Vulkan still compacts it to binding 3.
    let words = vec![0x07230203, 0x00010300, 0, 2, 0,
        (4 << 16) | 71, 1, 34, 2,
        (4 << 16) | 71, 1, 33, 17];
    let mut imported = words.clone();
    slang_world::remap_bindings(&mut imported, &logical).unwrap();
    assert_eq!(imported, words);
    slang_world::remap_bindings(&mut imported, &physical).unwrap();
    assert_eq!(imported[12], 3);
}

/// Test the import convention separately from Khronos validation.
#[cfg(test)]
fn validate_words(words: &[u32], stage: naga::ShaderStage, entry: &str) -> Result<(), String> {
    let mut bytes = Vec::with_capacity(words.len() * 4);
    for word in words { bytes.extend_from_slice(&word.to_le_bytes()); }
    let imported = naga::front::spv::parse_u8_slice(
        &bytes, &spv_import_options(),
    ).map_err(|error| format!("SPIR-V re-import: {error}"))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all(),
    ).validate(&imported)
        .map_err(|error| format!("SPIR-V round-trip validation: {error}"))?;
    if !imported.entry_points.iter().any(|point| point.stage == stage && point.name == entry) {
        return Err(format!("SPIR-V round-trip missing entry {stage:?}::{entry}"));
    }
    Ok(())
}

fn rejected_ids() -> &'static Mutex<HashSet<String>> {
    REJECTED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn reject_stage(id: &str) {
    rejected_ids().lock().unwrap_or_else(|p| p.into_inner()).insert(id.to_owned());
    if let Some(root) = CACHE_ROOT.get() {
        let _ = std::fs::remove_file(root.join(format!("{id}.spv")));
    }
}

fn load_unused_overrides(
    entry_id: &[u8; 32],
    derive: impl FnOnce() -> Result<String, String>,
) -> Result<String, String> {
    let Some(root) = CACHE_ROOT.get() else { return derive(); };
    // One dependency list per entry lets warm lookups skip WGSL parsing.
    let path = root.join(format!("{}.overrides", hex_id(entry_id)));
    let load = || read_cache(&path, entry_id).and_then(|bytes| String::from_utf8(bytes).ok());
    if let Some(unused) = load() { return Ok(unused); }
    let _write = cache_write_lock(entry_id);
    if let Some(unused) = load() { return Ok(unused); }
    let unused = derive()?;
    persist_cache(&path, entry_id, unused.as_bytes().to_vec());
    Ok(unused)
}

fn stage_words(
    source: &str, source_digest: &[u8], parsed: &OnceCell<Result<ParsedShader, String>>,
    stage: naga::ShaderStage, entry: &str, constants: &[(&str, f64)],
    mode: u8, native_map: Option<&naga::back::spv::BindingMap>,
) -> Result<(String, Vec<u32>), String> {
    let parse = || parsed.get_or_init(|| parse_shader(source)).as_ref().map_err(Clone::clone);
    let entry_id = entry_cache_id(source_digest, stage, entry);
    let unused = load_unused_overrides(&entry_id, || unused_overrides(parse()?, stage, entry))?;
    let digest = cache_id(&entry_id, &unused, constants, mode, native_map);
    let id = hex_id(&digest);
    let path = CACHE_ROOT.get().map(|root| root.join(format!("{id}.spv")));
    let shader_cache = path.is_some();
    let lookup = std::time::Instant::now();
    let load = || path.as_ref().and_then(|p| read_words(p, &digest));
    let mut cached = load();
    let _write = if cached.is_none() && path.is_some() {
        let guard = cache_write_lock(&digest);
        cached = load();
        Some(guard)
    } else {
        None
    };
    if rejected_ids().lock().unwrap_or_else(|p| p.into_inner()).contains(&id) {
        return Err(format!("previously rejected SPIR-V variant {}", &id[..12]));
    }
    let result = (|| -> Result<Vec<u32>, String> {
        if let Some(words) = cached {
            // wgpu validates logical input when it imports the module.
            // Native hits need independent validation before passthrough.
            if is_native(mode) { validate_khronos(&words)?; }
            CACHE_HITS.fetch_add(1, Ordering::Relaxed);
            crate::pipeline_jobs::record_spirv_lookup(true, lookup.elapsed(), shader_cache);
            return Ok(words);
        }
        crate::pipeline_jobs::record_spirv_lookup(false, lookup.elapsed(), shader_cache);
        let build = std::time::Instant::now();
        let compile = crate::slang_runtime::ShaderProfile::new("naga.parse_emit");
        let mut words = compile_words(parse()?, stage, entry, constants, native_map)?;
        drop(compile);
        validate_khronos(&words)?;
        if optimized(mode) {
            words = optimize_words(&words)?;
            validate_khronos(&words)?;
        }
        crate::pipeline_jobs::record_spirv_build(build.elapsed());
        CACHE_MISSES.fetch_add(1, Ordering::Relaxed);
        if let Some(ref path) = path {
            let save = std::time::Instant::now();
            let bytes = words.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<_>>();
            let saved = persist_cache(path, &digest, bytes);
            crate::pipeline_jobs::record_spirv_save(saved, save.elapsed());
        }
        Ok(words)
    })();
    if let Ok(words) = &result {
        if wgpu::hal::djk_slang_capture::enabled() {
            let source_id = wgpu::hal::djk_slang_capture::save("wgsl", "wgsl", source.as_bytes(), "kind=client-world-composed-source");
            let values: naga::back::PipelineConstants = constants.iter().map(|(k,v)| ((*k).to_owned(), *v)).collect();
            let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            let _ = wgpu::hal::djk_slang_capture::save("world-stage", "spv", &bytes, &format!(
                "kind=client-specialized-reference\nsource_id={source_id:?}\nentry={entry}\nstage={stage:?}\nconstants_bits={}\ninput_mode={mode}\nphysical_binding_map={native_map:?}\ncache_id={id}",
                wgpu::hal::djk_slang_capture::constants(&values)));
        }
    }
    if result.is_err() {
        // Never retry this invalid stage in the current session or keep its
        // disk copy. The next session may retry after a compiler upgrade.
        reject_stage(&id);
    }
    result.map_err(|error| format!("{stage:?}::{entry} SPIR-V [{}]: {error}", &id[..12]))
        .map(|words| (id, words))
}

/// Exact little-endian word digest, independent of the stage input/cache ID.
/// Trace only; not a new cache key or a claim about driver machine code.
fn word_digest(words: &[u32]) -> String {
    let mut sha = Sha256::new();
    for word in words {
        sha.update(word.to_le_bytes());
    }
    hex_id(&sha.finalize().into())
}

fn module(device: &wgpu::Device, words: Vec<u32>, entry: &str, mode: u8) -> Result<wgpu::ShaderModule, String> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.wgpu_module");
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = if is_native(mode) {
        // prepare checked the device, layout and entry pair, and stage_words
        // validated the bytecode. Native mode trusts the game-owned cache and
        // can still encounter unrecoverable driver faults.
        unsafe { device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough {
            label: Some("DinurdoJK BSP Khronos-validated native SPIR-V"),
            entry_points: Cow::Owned(vec![wgpu::PassthroughShaderEntryPoint {
                name: Cow::Borrowed(entry), workgroup_size: (1, 1, 1),
            }]),
            spirv: Some(Cow::Owned(words)),
            ..Default::default()
        }) }
    } else {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("DinurdoJK BSP Khronos + wgpu validated SPIR-V"),
            source: wgpu::ShaderSource::SpirV(Cow::Owned(words)),
        })
    };
    let validation_error = futures_lite::future::block_on(scope.pop());
    let internal_error = futures_lite::future::block_on(internal.pop());
    if let Some(error) = validation_error.or(internal_error) {
        return Err(format!("wgpu SPIR-V module validation: {error}"));
    }
    Ok(module)
}

/// Validated, logical Slang SPIR-V input for DX12. Not passthrough, and not
/// WGSL text. Naga's importer/backend must accept it before PSO creation.
/// The exact label is used by the vendored core for provenance diagnostics.
pub(super) fn dx12_bridge_module(device: &wgpu::Device, words: Vec<u32>, entry: &str)
    -> Result<wgpu::ShaderModule, String> {
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("DinurdoJK Slang logical SPIR-V DX12 bridge"),
        source: wgpu::ShaderSource::SpirV(Cow::Owned(words)),
    });
    let validation_error = futures_lite::future::block_on(validation.pop());
    let internal_error = futures_lite::future::block_on(internal.pop());
    if let Some(error) = validation_error.or(internal_error) {
        return Err(format!("DX12 Slang SPIR-V import {entry}: {error}"));
    }
    Ok(module)
}

// Non-world capsule stage input. Cache *logical* SPIR-V just like the world
// Slang route; remap to the actual Vulkan physical slots on Vulkan only.
// DX12 uses logical bindings for the validated importer. The caller supplies the exact layout binding lists, not an
// assumed identity map. Workgroup metadata must match the selected entry.
pub(crate) fn prepare_capsule_stage(
    device: &wgpu::Device, source: &str, entry: &str,
    stage: crate::slang_runtime::Stage,
    defines: &std::collections::BTreeMap<String, String>,
    groups: &[&[u32]], workgroup: (u32, u32, u32),
) -> Result<wgpu::ShaderModule, String> {
    let bridge = dx12_slang_bridge_enabled(device);
    #[cfg(windows)]
    if bridge && dx12_native_pilot_enabled(device, source) {
        return slang_dx12::prepare(device, source, entry, stage, defines, Some(groups), workgroup);
    }
    if !bridge && (device.adapter_info().backend != wgpu::Backend::Vulkan
        || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)) {
        return Err("capsule Slang backend unavailable (enable DJK_SLANG_DX12=1 on DX12)".into());
    }
    const VERSION: &str = "2026.8";
    // Ray query needs SPIR-V 1.4, like the RT world fragments.
    let ray_query = source.contains("// DJK_RAY_QUERY");
    let profile = if ray_query { "spirv_1_4" } else { "spirv_1_3" };
    // The camera matrices come from glam::Mat4::to_cols_array_2d(). Hand ports
    // read them column-major; sources generated by slang/wgsl_port.py keep
    // WGSL's convention (columns as rows) like the world shaders and say so.
    let layout = if source.contains("// DJK_ROW_MAJOR") {
        "-matrix-layout-row-major"
    } else {
        "-matrix-layout-column-major"
    };
    let flags: &[&str] = &[
        "-emit-spirv-directly", "-fvk-use-entrypoint-name", "-fvk-use-gl-layout", layout, "-O2",
    ];
    let mut map = naga::back::spv::BindingMap::default();
    for (group, bindings) in groups.iter().enumerate() {
        if bindings.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err("capsule binding list must be sorted and unique".into());
        }
        for (slot, &binding) in bindings.iter().enumerate() {
            map.insert(naga::ResourceBinding { group: group as u32, binding },
                naga::back::spv::BindingInfo { descriptor_set: group as u32,
                    binding: slot as u32, binding_array_size: None });
        }
    }
    if bridge { map = logical_binding_map(&map); }
    let mut key = Sha256::new();
    key.update(b"dinurdojk/capsule-slang-logical-v1\0");
    key.update(VERSION.as_bytes()); key.update([0]);
    key.update(profile.as_bytes()); key.update([0]);
    key.update([stage as u8]);
    for flag in flags { key.update(flag.as_bytes()); key.update([0]); }
    key.update(entry.as_bytes()); key.update([0]);
    key.update(Sha256::digest(source.as_bytes()));
    for (name, value) in defines {
        key.update(name.as_bytes()); key.update([0]);
        key.update(value.as_bytes()); key.update([0]);
    }
    let digest: [u8; 32] = key.finalize().into();
    let path = CACHE_ROOT.get().map(|root| root.join(format!("{}.spv", hex_id(&digest))));
    let linked_digest = crate::slang_runtime::module_digest(digest, defines);
    let validate = |mut words: Vec<u32>| -> Result<Vec<u32>, String> {
        slang_world::remap_bindings(&mut words, &map)?;
        if ray_query {
            spirv_tools::val::create(Some(TargetEnv::Vulkan_1_2)).validate(&words, None)
                .map_err(|error| format!("Khronos spirv-val: {error:?}"))?;
        } else {
            validate_khronos(&words)?;
        }
        validate_capsule_entry(&words, entry, stage, workgroup)?;
        Ok(words)
    };
    let ram_key = slang_stage_ram::Key {
        digest, groups: groups.iter().map(|bindings| bindings.to_vec()).collect(),
        bridge, workgroup,
    };
    let (words, hit, tier) = {
        // Keep the existing single-flight order. Reuse only post-validation
        // bytes for this exact layout/backend/workgroup, never a GPU module.
        let _lock = cache_write_lock(&digest);
        if let Some(words) = slang_stage_ram::get(&ram_key) {
            (words, true, "ram")
        } else {
            let (words, hit) = if let Some(words) = path.as_ref()
                .and_then(|p| read_stage_words(p, &digest, linked_digest.as_ref()))
                .and_then(|(words, _)| validate(words).ok()) {
                slang_stage_ram::record_disk_hit();
                (words, true)
            } else {
                slang_stage_ram::record_compile();
                if let Some(error) = slang_world::remembered_compile_failure(&digest) {
                    return Err(error);
                }
                let ((bytes, words), linked) = crate::slang_runtime::compile_validated(
                    source, entry, stage, defines, flags, profile, VERSION, linked_digest.is_some(), |bytes| {
                        if bytes.len() < 20 || bytes.len() % 4 != 0 {
                            return Err("unaligned capsule Slang SPIR-V".into());
                        }
                        let words = validate(bytes.chunks_exact(4)
                            .map(|w| u32::from_le_bytes(w.try_into().unwrap())).collect())?;
                        Ok((bytes, words))
                    }).inspect_err(|error| slang_world::remember_compile_failure(digest, error))?;
                let key = if linked { linked_digest.unwrap() } else { digest };
                if let Some(path) = path.as_ref() { persist_cache(path, &key, bytes); }
                (words, false)
            };
            slang_stage_ram::insert(ram_key, &words);
            (words, hit, if hit { "disk" } else { "compile" })
        }
    };
    if bridge {
        let module = dx12_bridge_module(device, words, entry)?;
        if crate::pipeline_jobs::pipeline_trace_enabled() {
            eprintln!("[CAPSULE SLANG] entry={entry} stage={} shader_cache_hit={hit} tier={tier} backend=dx12-bridge", stage as u32);
        }
        return Ok(module);
    }
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.capsule_module");
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = unsafe { device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough {
        label: Some("Capsule Slang Khronos-validated native SPIR-V"),
        entry_points: Cow::Owned(vec![wgpu::PassthroughShaderEntryPoint {
            name: Cow::Borrowed(entry), workgroup_size: workgroup,
        }]),
        spirv: Some(Cow::Owned(words)), ..Default::default()
    }) };
    let validation = futures_lite::future::block_on(scope.pop());
    let internal = futures_lite::future::block_on(internal.pop());
    if let Some(error) = validation.or(internal) {
        return Err(format!("capsule native module {entry}: {error}"));
    }
    if crate::pipeline_jobs::pipeline_trace_enabled() {
        eprintln!("[CAPSULE SLANG] entry={entry} stage={} shader_cache_hit={hit} tier={tier} backend=vulkan", stage as u32);
    }
    Ok(module)
}

// spirv-val checks the binary, not the application-supplied passthrough
// metadata. Require the exact entry execution model and fixed local size.
fn validate_capsule_entry(words: &[u32], entry: &str, stage: crate::slang_runtime::Stage,
    workgroup: (u32, u32, u32)) -> Result<(), String> {
    use crate::slang_runtime::Stage;
    let execution_model = match stage { Stage::Vertex => 0, Stage::Fragment => 4, Stage::Compute => 5 };
    let mut entry_id = None;
    let mut local_sizes = Vec::new();
    let mut offset = 5;
    while offset < words.len() {
        let header = words[offset];
        let count = (header >> 16) as usize;
        if count == 0 || count > words.len() - offset {
            return Err("invalid capsule SPIR-V instruction".into());
        }
        let op = &words[offset..offset+count];
        match header & 0xffff {
            15 if count >= 4 => { // OpEntryPoint
                let name: Vec<u8> = op[3..].iter().flat_map(|w| w.to_le_bytes())
                    .take_while(|b| *b != 0).collect();
                if name.as_slice() == entry.as_bytes() && op[1] == execution_model {
                    entry_id = Some(op[2]);
                }
            }
            16 if count == 6 && op[2] == 17 => { // OpExecutionMode LocalSize
                local_sizes.push((op[1], (op[3], op[4], op[5])));
            }
            _ => {}
        }
        offset += count;
    }
    let id = entry_id.ok_or_else(|| format!("missing capsule SPIR-V entry {entry}"))?;
    if matches!(stage, Stage::Compute) && !local_sizes.contains(&(id, workgroup)) {
        return Err(format!("capsule compute local size differs from {workgroup:?}"));
    }
    Ok(())
}

// Experimental final-output identities. Owned by a specialized compile batch,
// never a process-global GPU handle cache. Input IDs remain independent.
fn final_identity_mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("DINURDOJK_WORLD_FINAL_IDENTITY").as_deref() {
        Ok("1") => 1, // exact stage module reuse only
        Ok("2") => 2, // also reuse complete equivalent PSOs
        _ => 0,
    })
}

#[derive(PartialEq, Eq, Hash)]
struct FinalStageKey {
    mode: u8,
    stage: naga::ShaderStage,
    entry: String,
    words: Vec<u32>,
}

#[derive(Default)]
struct FinalStages {
    device: Option<wgpu::Device>,
    entries: std::collections::HashMap<FinalStageKey, (u64, wgpu::ShaderModule)>,
    bytes: usize,
    next: u64,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct FinalPipelineKey {
    layout: wgpu::PipelineLayout,
    vertex: u64,
    fragment: u64,
    vertex_buffers: Vec<Option<(u64, wgpu::VertexStepMode, Vec<wgpu::VertexAttribute>)>>,
    primitive: wgpu::PrimitiveState,
    depth: Option<wgpu::DepthStencilState>,
    samples: wgpu::MultisampleState,
    colors: Vec<Option<wgpu::ColorTargetState>>,
    multiview: Option<std::num::NonZeroU32>,
    label: Option<String>,
}

pub(in crate::renderer) type FinalPipelineSlot = Arc<Mutex<Option<wgpu::RenderPipeline>>>;

#[derive(Default)]
struct FinalPipelines {
    entries: std::collections::HashMap<FinalPipelineKey, FinalPipelineSlot>,
    order: std::collections::VecDeque<FinalPipelineKey>,
}

#[derive(Default)]
pub(in crate::renderer) struct FinalIdentityCache {
    stages: Mutex<FinalStages>,
    pipelines: Mutex<FinalPipelines>,
}

impl FinalIdentityCache {
    fn stage(&self, device: &wgpu::Device, stage: naga::ShaderStage, entry: &str,
        mode: u8, words: Vec<u32>) -> Result<(wgpu::ShaderModule, Option<u64>), String> {
        if final_identity_mode() == 0 || device.adapter_info().backend != wgpu::Backend::Vulkan {
            return module(device, words, entry, mode).map(|module| (module, None));
        }
        let key = FinalStageKey { mode, stage, entry: entry.to_owned(), words };
        let mut stages = self.stages.lock().unwrap_or_else(|e| e.into_inner());
        // The owning renderer never merges device catalogs, but keep that
        // invariant checked so a stale catalog cannot reuse another device's handle.
        if stages.device.as_ref().is_some_and(|owner| owner != device) {
            drop(stages);
            return module(device, key.words, entry, mode).map(|module| (module, None));
        }
        if stages.device.is_none() { stages.device = Some(device.clone()); }
        if let Some((id, module)) = stages.entries.get(&key) {
            if crate::pipeline_jobs::pipeline_trace_enabled() {
                println!("[WORLD FINAL STAGE] hit=true stage={stage:?} id={id} mode={mode} sha256={}", word_digest(&key.words));
            }
            return Ok((module.clone(), Some(*id)));
        }
        // Renderer-local bounded history. IDs are monotonic and NEVER recycled;
        // an evicted module can cause a safe miss, never a false PSO hit.
        const MAX_BYTES: usize = 64 * 1024 * 1024;
        let bytes = key.words.len().saturating_mul(4);
        if bytes > MAX_BYTES {
            drop(stages);
            return module(device, key.words, entry, mode).map(|module| (module, None));
        }
        while stages.entries.len() >= 512 || stages.bytes.saturating_add(bytes) > MAX_BYTES {
            let oldest = stages.entries.values().map(|(id, _)| *id).min().expect("nonempty bounded stage cache");
            let mut removed = 0;
            stages.entries.retain(|key, (id, _)| {
                if *id == oldest { removed = key.words.len() * 4; false } else { true }
            });
            stages.bytes -= removed;
        }
        let created = module(device, key.words.clone(), entry, mode)?;
        let id = stages.next;
        stages.next += 1;
        stages.bytes += bytes;
        if crate::pipeline_jobs::pipeline_trace_enabled() {
            println!("[WORLD FINAL STAGE] hit=false stage={stage:?} id={id} mode={mode} sha256={}", word_digest(&key.words));
        }
        stages.entries.insert(key, (id, created.clone()));
        Ok((created, Some(id)))
    }

    // All callers use one device and one explicit layout per ProgramModules
    // batch. Include the actual layout and every fixed descriptor field anyway.
    // Both module IDs were allocated after successful module creation; both
    // compilation options are default (no remaining specialization constants).
    pub(in crate::renderer) fn pipeline_slot(&self, modules: &StageModules,
        desc: &wgpu::RenderPipelineDescriptor<'_>) -> Option<FinalPipelineSlot> {
        if final_identity_mode() != 2 || desc.cache.is_some() { return None; }
        let key = FinalPipelineKey {
            layout: desc.layout?.clone(),
            vertex: modules.vertex_id?, fragment: modules.fragment_id?,
            vertex_buffers: desc.vertex.buffers.iter().map(|b| b.as_ref().map(|b|
                (b.array_stride, b.step_mode, b.attributes.to_vec()))).collect(),
            primitive: desc.primitive, depth: desc.depth_stencil.clone(),
            samples: desc.multisample, colors: desc.fragment.as_ref()?.targets.to_vec(),
            multiview: desc.multiview_mask, label: desc.label.map(str::to_owned),
        };
        let mut pipelines = self.pipelines.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = pipelines.entries.get(&key).cloned() {
            pipelines.order.retain(|old| old != &key);
            pipelines.order.push_back(key);
            return Some(slot);
        }
        // Separate from the existing semantic PSO catalog. Extra resident
        // PSOs are capped at 128; never evict a slot currently being compiled.
        if pipelines.entries.len() >= 128 {
            let oldest = pipelines.order.iter().position(|key| pipelines.entries.get(key)
                .is_some_and(|slot| Arc::strong_count(slot) == 1))?;
            let evicted = pipelines.order.remove(oldest)?;
            pipelines.entries.remove(&evicted);
        }
        let slot = Arc::new(Mutex::new(None));
        pipelines.order.push_back(key.clone());
        pipelines.entries.insert(key, Arc::clone(&slot));
        Some(slot)
    }
}

#[derive(Clone)]
pub(in crate::renderer) struct StageModules {
    pub vertex: wgpu::ShaderModule,
    pub fragment: wgpu::ShaderModule,
    vertex_id: Option<u64>,
    fragment_id: Option<u64>,
    pub vertex_baked: bool,
    pub slang: bool,
    pub slang_vertex: bool,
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
        // Failed pairs take the regular preparation and fallback path.
        let fragment = fragment.module.get_or_init(|| compile(fragment)).as_ref().ok()?;
        let vertex = vertex.module.get_or_init(|| compile(vertex)).as_ref().ok()?;
        Some(StageModules {
            vertex: vertex.clone(), fragment: fragment.clone(), vertex_id: None, fragment_id: None,
            vertex_baked: true, slang: true, slang_vertex: true,
        })
    }
}

pub(super) fn plan_base_stages(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, variant: WorldShaderVariantKey,
    jobs: &[(crate::renderer::PipelineKey, bool)], cancelled: &std::sync::atomic::AtomicBool,
) -> Option<BaseStages> {
    use crate::slang_runtime::Stage;
    use crate::renderer::models::pipelines::world_stage_inputs;
    if jobs.len() < 2 || variant.shader_input_mode != 5 || variant.ray_traced_shadows
        || device.adapter_info().backend != wgpu::Backend::Vulkan
        || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)
    {
        return None;
    }
    let map = raster_map(layout)?;
    let mut stages = Vec::<BaseStage>::new();
    let mut pairs = std::collections::BTreeMap::new();
    for &(key, fog) in jobs {
        if cancelled.load(Ordering::Acquire) { return None; }
        let inputs = world_stage_inputs(key, fog, false, Some(variant), false,
            false, None, false, false, false);
        let Some(route) = raster_slang_route(variant, None, inputs.fragment_entry_point, false)
            else { continue; };
        if wgsl_only_vertex_entry(inputs.vertex_entry_point) { continue; }
        // Only a handful of unique entries in a general pass. Compare full
        // overrides, including the per-fragment alpha-test bit.
        let mut intern = |stage: Stage, entry: &'static str, constants: Vec<(&'static str, f64)>| {
            if let Some(index) = stages.iter().position(|r| r.stage as u32 == stage as u32
                && r.route == route && r.entry == entry && r.constants == constants)
            {
                return index;
            }
            stages.push(BaseStage { stage, route, entry, constants,
                claimed: false.into(), module: OnceLock::new() });
            stages.len() - 1
        };
        let fs = intern(Stage::Fragment, inputs.fragment_entry_point, inputs.shader_constants.unwrap_or_default());
        let vs = intern(Stage::Vertex, inputs.vertex_entry_point, inputs.vertex_shader_constants.unwrap_or_default());
        pairs.insert((key, fog), (vs, fs));
    }
    (stages.len() < pairs.len() * 2).then_some(BaseStages { stages, pairs, map })
}

/// Pair a Slang fragment with the Slang vertex from the same template. wgpu
/// cannot check a WGSL fragment against a passthrough vertex, so this only ever
/// upgrades pipelines whose fragment is already native.
fn prepare_slang_pair(
    device: &wgpu::Device, original_vertex: &wgpu::ShaderModule,
    fragment_route: slang_world::FragmentSource, fragment_entry: &str, fragment_constants: &[(&str, f64)],
    route: slang_world::FragmentSource,
    entry: &str, constants: &[(&str, f64)], map: &naga::back::spv::BindingMap,
) -> Result<StageModules, String> {
    let ocean = wgsl_only_vertex_entry(entry);
    let prepare_vertex = || slang_world::prepare_vertex(device, route, entry, constants, map);
    let mut early = None;
    let fragment = slang_world::prepare_stage(device, crate::slang_runtime::Stage::Fragment,
        fragment_route, fragment_entry, fragment_constants, map, Some(&mut || {
            if !ocean { early = Some(prepare_vertex()); }
        }))?;
    let mut modules = StageModules {
        vertex: original_vertex.clone(), fragment, vertex_id: None, fragment_id: None,
        vertex_baked: false, slang: true, slang_vertex: false,
    };
    // The analytic far / Blue Water native ocean vertices exist only in WGSL.
    if ocean {
        if dx12_slang_bridge_enabled(device) {
            log_slang_fallback(SlangFallback::Unported, &format!("DX12 BSP vertex {entry} has no Slang source"));
        }
        return Ok(modules);
    }
    match early.unwrap_or_else(prepare_vertex) {
        Ok(vertex) => {
            modules.vertex = vertex;
            modules.vertex_baked = true;
            modules.slang_vertex = true;
        }
        Err(error) => log_slang_fallback(SlangFallback::Failed, &format!("BSP {} {entry}: {error}", route.name())),
    }
    Ok(modules)
}

/// Ocean vertex entries without a Slang translation (bsp.wgsl only). The
/// reserved ocean PSO's vs_ocean/vs_ocean_legacy are in the Enhanced templates.
fn wgsl_only_vertex_entry(entry: &str) -> bool {
    matches!(entry, "vs_ocean_native" | "vs_ocean_far")
}

fn raster_slang_route(variant: WorldShaderVariantKey, material: Option<MaterialFragmentKey>,
    fragment_entry: &str, encoded_bsp_fragment: bool) -> Option<slang_world::FragmentSource> {
    use slang_world::FragmentSource;
    // Match the actual authored fragment source, not the attachment's
    // encoding. Encoded fog uses the full raster module with the
    // LEGACY_WORLD_ENCODED_BLEND override; only the explicit stripped
    // encoded BSP module selects the Encoded translation.
    let raster = if encoded_bsp_fragment {
        FragmentSource::Encoded
    } else if enhanced_world_source(variant, material) {
        FragmentSource::Enhanced
    } else {
        FragmentSource::Lean
    };
    let generated_material = material.is_some_and(|key| matches!(key.program,
        StageProgram::GeneratedBasic | StageProgram::GeneratedEnhanced));
    match fragment_entry {
        "fs_generated" => material.filter(|_| generated_material)
            .map(|key| FragmentSource::Generated(variant, key)),
        // These entries already exist in both full lean/enhanced
        // translations (and the stripped encoded translation). Keep
        // their exact per-pass and per-material compile-time constants.
        "fs_main" | "fs_main_legacy_fog" | "fs_ocean"
        | "fs_legacy_fog_pass" | "fs_legacy_dlight_pass"
        | "fs_legacy_srgb_three_stage"
        | "fs_additive_fused2" | "fs_additive_fused3"
        | "fs_wireframe"
            if !generated_material => Some(raster),
        "fs_world_minimal" if !generated_material && matches!(raster, FragmentSource::Lean) => Some(raster),
        "fs_sky" | "fs_sky_outer" if !generated_material =>
            Some(FragmentSource::Sky(enhanced_world_source(variant, material))),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::renderer) fn prepare(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, original_vertex: &wgpu::ShaderModule, variant: WorldShaderVariantKey,
    material: Option<MaterialFragmentKey>,
    vertex_entry: &str, fragment_entry: &str,
    vertex_constants: &[(&str, f64)], fragment_constants: &[(&str, f64)],
    encoded_bsp_fragment: bool,
    final_cache: Option<&FinalIdentityCache>,
) -> Option<StageModules> {
    // Keep the optimized Naga vertex input and fallback cache keys identical.
    let use_slang = variant.shader_input_mode == 5;
    let mode = if use_slang { 3 } else { variant.shader_input_mode };
    if mode == 0 { return None; }
    use slang_world::FragmentSource;
    let sky = matches!(fragment_entry, "fs_sky" | "fs_sky_outer");
    if variant.ray_traced_shadows {
        // Do not feed a non-RT source into the existing raster Naga cache on
        // failure. None selects the original RT WGSL module and overrides.
        if !use_slang { return None; }
        let unported = |reason: String| (SlangFallback::Unported, reason);
        let result = (|| -> Result<StageModules, (SlangFallback, String)> {
            let bridge = dx12_slang_bridge_enabled(device);
            if !bridge && (device.adapter_info().backend != wgpu::Backend::Vulkan
                || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)) {
                return Err(unported("RT Slang backend unavailable".into()));
            }
            if !device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
                return Err(unported("RT Slang requires EXPERIMENTAL_RAY_QUERY".into()));
            }
            if encoded_bsp_fragment {
                return Err(unported("encoded RT BSP fragment has no composed Slang receiver".into()));
            }
            if !sky && !matches!(fragment_entry, "fs_main" | "fs_main_legacy_fog" | "fs_ocean" | "fs_additive_fused2" | "fs_additive_fused3" | "fs_legacy_srgb_three_stage" | "fs_legacy_dlight_pass" | "fs_legacy_fog_pass" | "fs_wireframe") {
                return Err(unported(format!("RT BSP entry {fragment_entry} has no composed Slang receiver")));
            }
            let glass = variant.rt_receiver_glass;
            if !sky && glass != crate::renderer::lighting::rt_diagnostics::config().receiver.glass {
                return Err(unported("RT glass specialization differs from the original WGSL receiver".into()));
            }
            // The sky traces no rays; it only needs the RT pipeline's layout.
            let route = match variant.family() {
                family if sky => FragmentSource::Sky(family == WorldShaderFamily::Enhanced),
                WorldShaderFamily::Enhanced => FragmentSource::RtEnhanced(glass),
                WorldShaderFamily::Lean => FragmentSource::RtLean(glass),
            };
            let map = rt_registered_map(layout)
                .ok_or_else(|| (SlangFallback::Failed, format!("{} Vulkan layout not registered", route.name())))?;
            prepare_slang_pair(device, original_vertex, route, fragment_entry, fragment_constants,
                route, vertex_entry, vertex_constants, &map)
                .map_err(|error| (SlangFallback::Failed, format!("{} {fragment_entry}: {error}", route.name())))
        })();
        return match result {
            Ok(modules) => Some(modules),
            Err((kind, reason)) => { log_slang_fallback(kind, &reason); None }
        };
    }
    let bridge = dx12_slang_bridge_enabled(device);
    let slang_route = if use_slang && (bridge || device.adapter_info().backend == wgpu::Backend::Vulkan) {
        if !bridge && !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS) {
            log_slang_fallback(SlangFallback::Unported, "native Slang BSP requires Vulkan passthrough support");
            None
        } else {
            raster_slang_route(variant, material, fragment_entry, encoded_bsp_fragment)
        }
    } else {
        None
    };
    let attempted_slang_route = slang_route.is_some();
    if let Some(route) = slang_route {
        // The stripped encoded template has no vertex entries; its vertex is the
        // one the full raster template provides.
        let vertex_route = match route {
            FragmentSource::Encoded if enhanced_world_source(variant, material) => FragmentSource::Enhanced,
            FragmentSource::Encoded => FragmentSource::Lean,
            route => route,
        };
        let result = raster_map(layout).ok_or_else(|| "BSP logical layout unavailable".to_owned())
            .and_then(|map| prepare_slang_pair(device, original_vertex, route, fragment_entry,
                fragment_constants, vertex_route, vertex_entry, vertex_constants, &map));
        match result {
            Ok(modules) => return Some(modules),
            Err(error) => log_slang_fallback(SlangFallback::Failed, &format!("BSP {} {fragment_entry}: {error}", route.name())),
        }
    }
    if variant.tidewater_lighting && fragment_constants.iter().any(|(k, _)| *k == "ENABLE_TIDEWATER_LIGHTING") {
        return None; // native hook route failed; ordinary WGSL renders without hooks
    }
    if use_slang && bridge {
        if !attempted_slang_route {
            log_slang_fallback(SlangFallback::Unported, &format!("DX12 BSP no Slang source pair {vertex_entry}/{fragment_entry}"));
        }
        return None;
    }
    if use_slang && device.adapter_info().backend == wgpu::Backend::Dx12 {
        let result = (|| -> Result<StageModules, String> {
            if !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS) {
                return Err("DX12 passthrough unavailable".into());
            }
            #[cfg(windows)]
            {
                let hal = unsafe { device.as_hal::<wgpu::hal::api::Dx12>() };
                if !hal.as_ref().is_some_and(|hal| hal.djk_supports_dxil_sm60()) {
                    return Err("DX12 shader model 6.0 unavailable".into());
                }
            }
            #[cfg(not(windows))]
            return Err("DX12 unavailable on this target".into());
            #[cfg(windows)]
            {
                if encoded_bsp_fragment || vertex_entry != "vs_world_minimal" {
                    return Err("DX12 entry/layout not approved for minimal BSP DXIL".into());
                }
                let map = registered_map(layout).ok_or("DX12 layout not registered")?;
                let recipe = slang_bsp_fragment::recipe(variant, material, fragment_entry, fragment_constants, &map)
                    .ok_or("DX12 material/feature recipe not ported")?;
                let bytes = slang_bsp_fragment::dxil(recipe).ok_or("DXIL artifact absent or not approved")?;
                let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
                let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
                // Trusted immutable artifact, one entry, reviewed digest and
                // physical layout, shader model checked above. Never mod input.
                let fragment = unsafe { device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough {
                    label: Some("DinurdoJK approved Slang minimal BSP DXIL"),
                    entry_points: Cow::Owned(vec![wgpu::PassthroughShaderEntryPoint {
                        name: Cow::Borrowed(fragment_entry), workgroup_size: (1, 1, 1),
                    }]),
                    dxil: Some(Cow::Borrowed(bytes)),
                    ..Default::default()
                }) };
                let validation_error = futures_lite::future::block_on(scope.pop());
                let internal_error = futures_lite::future::block_on(internal.pop());
                if let Some(error) = validation_error.or(internal_error) {
                    return Err(format!("DXIL module rejected: {error}"));
                }
                eprintln!("[WORLD MINIMAL COMPILER] candidate=slang backend=Dx12 recipe={recipe} bytes={} sha256={:x}", bytes.len(), Sha256::digest(bytes));
                // Preserve the validated WGSL vertex and its exact overrides.
                // DX12 Naga HLSL generation stays in its usual HAL path.
                Ok(StageModules { vertex: original_vertex.clone(), fragment, vertex_id: None,
                    fragment_id: None, vertex_baked: false, slang: true, slang_vertex: false })
            }
        })();
        return match result {
            Ok(modules) => Some(modules),
            Err(reason) => {
                // A rejected approved DXIL artifact is a failure; the rest are unported cases.
                let kind = if reason.starts_with("DXIL module rejected") { SlangFallback::Failed } else { SlangFallback::Unported };
                log_slang_fallback(kind, &reason);
                log_fallback(kind, &reason);
                None
            }
        };
    }
    if mode > 4 {
        log_fallback(SlangFallback::Unported, "unknown shader input mode");
        return None;
    }
    let native_map = if is_native(mode) {
        if device.adapter_info().backend != wgpu::Backend::Vulkan
            || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)
        {
            log_fallback(SlangFallback::Unported, "native SPIR-V requires Vulkan passthrough support");
            return None;
        }
        if variant.family() != WorldShaderFamily::Lean || material.is_none()
            || !matches!((vertex_entry, fragment_entry),
                ("vs_generated", "fs_generated") | ("vs_world_minimal", "fs_world_minimal"))
        {
            log_fallback(SlangFallback::Unported, "native SPIR-V not eligible for this world entry pair");
            return None;
        }
        let Some(map) = registered_map(layout) else {
            log_fallback(SlangFallback::Unported, "native SPIR-V requires the registered lean BSP layout");
            return None;
        };
        Some(map)
    } else {
        None
    };
    let map = native_map.as_deref();
    let source = source_for(variant, material);
    let source_digest = Sha256::digest(source.as_bytes());
    let parsed = OnceCell::new();
    let compiled = (|| -> Result<StageModules, String> {
        // The current native route still prepares its vertex through Naga.
        if use_slang { crate::pipeline_jobs::record_naga_input(); }
        let (vertex_id, vertex) = stage_words(&source, &source_digest, &parsed,
            naga::ShaderStage::Vertex, vertex_entry, vertex_constants, mode, map)?;
        let prepare_module = |stage, entry: &str, words| match final_cache {
            Some(cache) => cache.stage(device, stage, entry, mode, words),
            None => module(device, words, entry, mode).map(|module| (module, None)),
        };
        let recipe = map.and_then(|map|
            slang_bsp_fragment::recipe(variant, material, fragment_entry, fragment_constants, map));
        if let Some(recipe) = recipe.filter(|_| use_slang && !encoded_bsp_fragment && vertex_entry == "vs_world_minimal") {
            if let Some(words) = slang_bsp_fragment::words(recipe) {
                let started = std::time::Instant::now();
                match prepare_module(naga::ShaderStage::Fragment, fragment_entry, words.to_vec()) {
                    Ok((fragment, fragment_id)) => {
                        let (vertex, vertex_id) = prepare_module(naga::ShaderStage::Vertex, vertex_entry, vertex)
                            .map_err(|error| {
                                reject_stage(&vertex_id);
                                error
                            })?;
                        println!("[WORLD MINIMAL COMPILER] compiler=slang recipe={recipe} thread={:?} bytes={} sha256={} module_pair_ms={:.3}",
                            std::thread::current().id(), words.len() * 4, word_digest(words),
                            started.elapsed().as_secs_f64() * 1000.0);
                        return Ok(StageModules { vertex, fragment, vertex_id, fragment_id, vertex_baked: true, slang: true, slang_vertex: false });
                    }
                    Err(error) => eprintln!("[WORLD SLANG FRAGMENT] recipe={recipe} fallback: {error}"),
                }
            }
        }
        if use_slang { log_slang_fallback(SlangFallback::Unported, "Slang fragment recipe unavailable or not eligible; using optimized Naga SPIR-V"); }
        let fragment_started = recipe.filter(|_| crate::pipeline_jobs::pipeline_trace_enabled())
            .map(|_| std::time::Instant::now());
        let (fragment_id, fragment) = if encoded_bsp_fragment {
            let bsp = super::legacy_blend::bsp_fragment_source();
            stage_words(bsp, &Sha256::digest(bsp.as_bytes()), &OnceCell::new(),
                naga::ShaderStage::Fragment, fragment_entry, fragment_constants, mode, map)?
        } else {
            stage_words(&source, &source_digest, &parsed,
                naga::ShaderStage::Fragment, fragment_entry, fragment_constants, mode, map)?
        };
        if let (Some(recipe), Some(started)) = (recipe, fragment_started) {
            println!("[WORLD MINIMAL COMPILER] compiler=naga recipe={recipe} thread={:?} bytes={} sha256={} fragment_prepare_ms={:.3}",
                std::thread::current().id(), fragment.len() * 4, word_digest(&fragment),
                started.elapsed().as_secs_f64() * 1000.0);
        }
        if crate::pipeline_jobs::pipeline_trace_enabled() {
            // Native mode has already baked constants and remapped bindings.
            // Imported SPIR-V can be rewritten by WGPU; its digest is not HAL output.
            println!("[WORLD SPIRV INPUT PAIR] thread={:?} mode={mode} native={} vs={vertex_entry} fs={fragment_entry} vs_input={vertex_id} fs_input={fragment_id} vs_words={} fs_words={} vs_sha256={} fs_sha256={}",
                std::thread::current().id(), is_native(mode), vertex.len(), fragment.len(),
                word_digest(&vertex), word_digest(&fragment));
        }
        let (vertex_module, vertex_final_id) = prepare_module(naga::ShaderStage::Vertex, vertex_entry, vertex).map_err(|error| {
            reject_stage(&vertex_id);
            error
        })?;
        let trial = if mode == 3 && !use_slang {
            slang_fragment_probe::candidate(&fragment, fragment_entry, || {
                let shader = parsed.get_or_init(|| parse_shader(&source))
                    .as_ref().map_err(Clone::clone)?;
                compile_words(shader, naga::ShaderStage::Fragment, fragment_entry,
                    fragment_constants, map).map(Some)
            })
        } else {
            None
        };
        let trial_module = trial.and_then(|words| {
            let digest = word_digest(&words);
            match prepare_module(naga::ShaderStage::Fragment, fragment_entry, words) {
                Ok(module) => {
                    eprintln!("[SLANG PROBE] selected thread={:?} baseline={} candidate={digest} entry={fragment_entry}",
                        std::thread::current().id(), word_digest(&fragment));
                    Some(module)
                }
                Err(error) => {
                    eprintln!("[SLANG PROBE] candidate module rejected; using original Naga: {error}");
                    None
                }
            }
        });
        let slang = trial_module.is_some();
        let (fragment_module, fragment_final_id) = match trial_module {
            Some(module) => module,
            None => prepare_module(naga::ShaderStage::Fragment, fragment_entry, fragment).map_err(|error| {
                reject_stage(&fragment_id);
                error
            })?,
        };
        Ok(StageModules { vertex: vertex_module, fragment: fragment_module,
            vertex_id: vertex_final_id, fragment_id: fragment_final_id, vertex_baked: true, slang, slang_vertex: false })
    })();
    match compiled {
        Ok(modules) => {
            if is_native(mode) {
                let count = NATIVE_PAIRS.fetch_add(1, Ordering::Relaxed) + 1;
                if count <= 4 || count.is_power_of_two() {
                    eprintln!("[SHADER INPUT NATIVE] prepared pairs={count}, optimized={}", optimized(mode));
                }
            }
            Some(modules)
        }
        Err(error) => {
            log_fallback(SlangFallback::Failed, &error);
            None
        }
    }
}

pub(in crate::renderer) fn log_fallback(kind: SlangFallback, reason: &str) {
    crate::logging::shader_event(kind.event(), &format!("SPIR-V -> WGSL: {reason}"));
    let count = WGSL_FALLBACKS.fetch_add(1, Ordering::Relaxed) + 1;
    if count <= 4 || count.is_power_of_two() {
        eprintln!("[SHADER INPUT FALLBACK] using WGSL, count={count}, reason={reason}");
    }
}

pub(in crate::renderer) fn counters() -> (u64, u64, u64) {
    (CACHE_HITS.load(Ordering::Relaxed), CACHE_MISSES.load(Ordering::Relaxed), WGSL_FALLBACKS.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wgsl_overrides_are_baked_into_spirv_per_entry() {
        let src = r#"
            override ENABLE_TEST: bool = false;
            override VERTEX_OFFSET: f32 = 0.0;
            @group(1) @binding(4) var<uniform> material_offset: vec4<f32>;
            fn offset() -> vec4<f32> {
                return vec4<f32>(VERTEX_OFFSET, 0.0, 0.0, 0.0) + material_offset;
            }
            @vertex fn vs_main(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
                return vec4<f32>(f32(vertex), 0.0, 0.0, 1.0) + offset();
            }
            @fragment fn fs_main() -> @location(0) vec4<f32> {
                if (ENABLE_TEST) { return vec4<f32>(1.0, 1.0, 1.0, 1.0); }
                return vec4<f32>(0.0, 0.0, 0.0, 1.0);
            }
        "#;
        let shader = parse_shader(src).unwrap();
        let vertex_stage = naga::ShaderStage::Vertex;
        let fragment_stage = naga::ShaderStage::Fragment;
        let digest = Sha256::digest(src.as_bytes());
        let vertex_id = entry_cache_id(&digest, vertex_stage, "vs_main");
        let fragment_id = entry_cache_id(&digest, fragment_stage, "fs_main");
        let vertex_unused = unused_overrides(&shader, vertex_stage, "vs_main").unwrap();
        let fragment_unused = unused_overrides(&shader, fragment_stage, "fs_main").unwrap();

        let off = [("ENABLE_TEST", 0.0), ("VERTEX_OFFSET", 0.0)];
        let on = [("ENABLE_TEST", 1.0), ("VERTEX_OFFSET", 0.0)];
        let moved = [("ENABLE_TEST", 0.0), ("VERTEX_OFFSET", 1.0)];
        let vertex_key = |constants: &[(&str, f64)]| cache_id(&vertex_id, &vertex_unused, constants, 1, None);
        let fragment_key = |constants: &[(&str, f64)]| cache_id(&fragment_id, &fragment_unused, constants, 1, None);
        assert_eq!(vertex_key(&off), vertex_key(&on));
        assert_ne!(vertex_key(&off), vertex_key(&moved));
        assert_ne!(fragment_key(&off), fragment_key(&on));
        assert_eq!(fragment_key(&off), fragment_key(&moved));

        let vertex = compile_words(&shader, vertex_stage, "vs_main", &off, None).unwrap();
        let same_vertex = compile_words(&shader, vertex_stage, "vs_main", &on, None).unwrap();
        assert_eq!(vertex, same_vertex);
        let off = compile_words(&shader, fragment_stage, "fs_main", &off, None).unwrap();
        let on = compile_words(&shader, fragment_stage, "fs_main", &on, None).unwrap();
        assert_eq!(off.first(), Some(&0x0723_0203));
        assert_eq!(on.first(), Some(&0x0723_0203));
        assert_ne!(off, on, "specialization must change the emitted SPIR-V");
        assert_eq!(vertex.first(), Some(&0x0723_0203));
        // In contrast to the original patch, test both sides of the round-trip.
        validate_words(&off, naga::ShaderStage::Fragment, "fs_main").unwrap();
        validate_words(&on, naga::ShaderStage::Fragment, "fs_main").unwrap();
        validate_words(&vertex, naga::ShaderStage::Vertex, "vs_main").unwrap();
    }

    #[test]
    fn emitted_spirv_preserves_wgpu_ndc_y_up_coordinates() {
        // The writer's default flips Position.y, while WGPU 30 deliberately
        // does NOT flip Y when importing ShaderSource::SpirV. The options
        // must always agree; otherwise culling and geometry invert.
        assert!(!spv_writer_options().flags.contains(
            naga::back::spv::WriterFlags::ADJUST_COORDINATE_SPACE
        ));
        assert!(!spv_import_options().adjust_coordinate_space);
        let source = r#"
            @vertex fn vs_main() -> @builtin(position) vec4<f32> {
                return vec4<f32>(0.0, 0.25, 0.0, 1.0);
            }
        "#;
        let words = compile_words(&parse_shader(source).unwrap(), naga::ShaderStage::Vertex, "vs_main", &[], None).unwrap();
        validate_words(&words, naga::ShaderStage::Vertex, "vs_main").unwrap();
    }

    #[test]
    fn corrupted_spirv_never_reaches_wgpu() {
        let invalid = [0x0723_0203u32, 0, 0, 0, 0];
        assert!(validate_words(&invalid, naga::ShaderStage::Fragment, "fs_main").is_err());
        assert!(validate_khronos(&invalid).is_err());
    }

    #[test]
    fn rt_receiver_layout_packs_acceleration_structure_and_sparse_cache() {
        use crate::renderer::lighting::{ray_tracing::rt_receiver_layout_entries, rt_diagnostics::ReceiverFeatures};
        for glass in [false, true] {
            let entries = rt_receiver_layout_entries(ReceiverFeatures { glass });
            let map = native_binding_map(&[&[], &[], &[], &entries]).unwrap();
            assert_eq!(map.len(), 17);
            for binding in 0..16 {
                assert_eq!(map[&naga::ResourceBinding { group: 3, binding }].binding, binding);
            }
            assert!(matches!(entries.iter().find(|entry| entry.binding == 8).unwrap().ty,
                wgpu::BindingType::AccelerationStructure { vertex_return: false }));
            assert!(!map.contains_key(&naga::ResourceBinding { group: 3, binding: 16 }));
            assert_eq!(map[&naga::ResourceBinding { group: 3, binding: 17 }].binding, 16);
        }
    }

    #[test]
    fn sparse_native_bindings_are_packed_in_wgpu_order() {
        let entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None,
            },
            count: None,
        };
        let entries = [entry(17), entry(0), entry(16)];
        let map = native_binding_map(&[&entries]).unwrap();
        assert_eq!(map[&naga::ResourceBinding { group: 0, binding: 16 }].binding, 1);
        assert_eq!(map[&naga::ResourceBinding { group: 0, binding: 17 }].binding, 2);

        let source = r#"
            @group(0) @binding(16) var<uniform> data: vec4<f32>;
            @fragment fn fs_main() -> @location(0) vec4<f32> { return data; }
        "#;
        let shader = parse_shader(source).unwrap();
        let stage = naga::ShaderStage::Fragment;
        let logical = compile_words(&shader, stage, "fs_main", &[], None).unwrap();
        let native = compile_words(&shader, stage, "fs_main", &[], Some(&map)).unwrap();
        assert_ne!(logical, native);
        validate_khronos(&logical).unwrap();
        validate_khronos(&native).unwrap();
        validate_khronos(&optimize_words(&native).unwrap()).unwrap();
    }

    #[test]
    fn hybrid_generated_source_matches_existing_generator() {
        use crate::renderer::world::programs::{WorldProgramMode, StageProgram};
        let variant = WorldShaderVariantKey {
            program_mode: WorldProgramMode::Hybrid,
            shader_input_mode: 2,
            material_specialization: true,
            ..Default::default()
        };
        let generated = MaterialFragmentKey {
            tc_gen: 2,
            program: StageProgram::GeneratedBasic,
            ..Default::default()
        };
        assert_eq!(source_for(variant, Some(generated)),
            super::super::programs::generated_source(variant, generated));
        assert!(source_for(variant, Some(generated)).contains("fn vs_generated("));
        assert!(source_for(variant, Some(generated)).contains("fn fs_generated("));
    }

    #[test]
    fn cache_id_is_order_independent_but_source_and_overrides_are_not() {
        let source = Sha256::digest(b"source");
        let entry = entry_cache_id(&source, naga::ShaderStage::Fragment, "fs_main");
        let values = [("one", 1.0), ("two", 0.0)];
        let a = cache_id(&entry, "", &values, 1, None);
        assert_eq!(a, cache_id(&entry, "", &[("two", 0.0), ("one", 1.0)], 1, None));
        assert_ne!(a, cache_id(&entry, "", &[("one", 0.0), ("two", 0.0)], 1, None));
        assert_ne!(a, cache_id(&entry, "", &values, 4, None));
        assert_ne!(entry, entry_cache_id(&Sha256::digest(b"different"), naga::ShaderStage::Fragment, "fs_main"));
        assert_ne!(entry, entry_cache_id(&source, naga::ShaderStage::Vertex, "fs_main"));
        assert_ne!(entry, entry_cache_id(&source, naga::ShaderStage::Fragment, "fs_other"));
    }
}
