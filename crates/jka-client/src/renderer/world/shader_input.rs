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

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
#[path = "encoded_layout_probe.rs"]
mod encoded_layout_probe;

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
pub(in crate::renderer) fn register_fragment_probe() {
    if encoded_layout_probe::enabled() {
        wgpu::hal::vulkan::set_fragment_probe(encoded_layout_probe::candidate);
    } else if slang_fragment_probe::enabled() {
        wgpu::hal::vulkan::set_fragment_probe(slang_fragment_probe::intermediate_candidate);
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
    }
}
// A rejected variant never gets submitted to wgpu again during this session.
// Useful when many map surfaces share a shader with a Naga SPIR-V round-trip bug.
static REJECTED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
// Keep concurrent misses for a shared stage from compiling it multiple times.
static CACHE_WRITES: [Mutex<()>; 64] = [const { Mutex::new(()) }; 64];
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

fn is_native(mode: u8) -> bool { matches!(mode, 2 | 3) }
fn optimized(mode: u8) -> bool { matches!(mode, 3 | 4) }

fn validate_khronos(words: &[u32]) -> Result<(), String> {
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

pub(in crate::renderer) fn install_cache_root(base: &Path) {
    let _ = CACHE_ROOT.set(jka_assets::pk3::dinurdojk_cache_directory(base).join("world_spirv"));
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
    CACHE_WRITES[usize::from(id[0]) % CACHE_WRITES.len()]
        .lock().unwrap_or_else(|p| p.into_inner())
}

fn cache_checksum(id: &[u8; 32], bytes: &[u8]) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update(id);
    sha.update(bytes);
    sha.finalize().into()
}

fn read_cache(path: &Path, id: &[u8; 32]) -> Option<Vec<u8>> {
    let mut bytes = std::fs::read(path).ok()?;
    let data_len = bytes.len().checked_sub(32)?;
    let (data, checksum) = bytes.split_at(data_len);
    if cache_checksum(id, data).as_slice() != checksum { return None; }
    bytes.truncate(data_len);
    Some(bytes)
}

fn read_words(path: &Path, id: &[u8; 32]) -> Option<Vec<u32>> {
    let binary = read_cache(path, id)?;
    if binary.len() < 20 || binary.len() % 4 != 0 { return None; }
    let words = binary.chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect::<Vec<_>>();
    (words.first() == Some(&0x0723_0203)).then_some(words)
}
fn persist_cache(path: &Path, id: &[u8; 32], mut bytes: Vec<u8>) -> bool {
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
        options.capabilities = Some([C::Shader, C::Matrix, C::ImageQuery,
            C::DerivativeControl, C::Sampled1D, C::Image1D].into_iter().collect());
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
        let mut words = compile_words(parse()?, stage, entry, constants, native_map)?;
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

pub(in crate::renderer) struct StageModules {
    pub vertex: wgpu::ShaderModule,
    pub fragment: wgpu::ShaderModule,
    vertex_id: Option<u64>,
    fragment_id: Option<u64>,
    pub vertex_baked: bool,
    pub slang: bool,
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
    if variant.ray_traced_shadows {
        // Do not feed a non-RT source into the existing raster Naga cache on
        // failure. None selects the original RT WGSL module and overrides.
        if !use_slang { return None; }
        let unported = |reason: String| (SlangFallback::Unported, reason);
        let result = (|| -> Result<StageModules, (SlangFallback, String)> {
            if device.adapter_info().backend != wgpu::Backend::Vulkan {
                return Err(unported("RT Slang is Vulkan-only; DX12 RT stays on WGSL".into()));
            }
            if !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS | wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
                return Err(unported("RT Slang requires Vulkan passthrough and EXPERIMENTAL_RAY_QUERY".into()));
            }
            if encoded_bsp_fragment {
                return Err(unported("encoded RT BSP fragment has no composed Slang receiver".into()));
            }
            if !matches!(fragment_entry, "fs_main" | "fs_main_legacy_fog" | "fs_additive_fused2" | "fs_additive_fused3" | "fs_legacy_srgb_three_stage" | "fs_legacy_dlight_pass" | "fs_legacy_fog_pass") {
                return Err(unported(format!("RT BSP entry {fragment_entry} has no composed Slang receiver")));
            }
            let glass = variant.rt_receiver_glass;
            if glass != crate::renderer::lighting::rt_diagnostics::config().receiver.glass {
                return Err(unported("RT glass specialization differs from the original WGSL receiver".into()));
            }
            let route = match variant.family() {
                WorldShaderFamily::Enhanced => FragmentSource::RtEnhanced(glass),
                WorldShaderFamily::Lean => FragmentSource::RtLean(glass),
            };
            let map = rt_registered_map(layout)
                .ok_or_else(|| (SlangFallback::Failed, format!("{} Vulkan layout not registered", route.name())))?;
            let fragment = slang_world::prepare(device, route, fragment_entry, fragment_constants, &map)
                .map_err(|error| (SlangFallback::Failed, format!("{} {fragment_entry}: {error}", route.name())))?;
            Ok(StageModules {
                vertex: original_vertex.clone(), fragment,
                vertex_id: None, fragment_id: None, vertex_baked: false, slang: true,
            })
        })();
        return match result {
            Ok(modules) => Some(modules),
            Err((kind, reason)) => { log_slang_fallback(kind, &reason); None }
        };
    }
    let slang_route = if use_slang && device.adapter_info().backend == wgpu::Backend::Vulkan {
        if !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS) {
            log_slang_fallback(SlangFallback::Unported, "native Slang BSP requires Vulkan passthrough support");
            None
        } else {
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
                "fs_main" | "fs_main_legacy_fog"
                | "fs_legacy_fog_pass" | "fs_legacy_dlight_pass"
                | "fs_legacy_srgb_three_stage"
                | "fs_additive_fused2" | "fs_additive_fused3"
                    if !generated_material => Some(raster),
                "fs_world_minimal" if !generated_material && matches!(raster, FragmentSource::Lean) => Some(raster),
                _ => None,
            }
        }
    } else {
        None
    };
    if let Some(route) = slang_route {
        let map = registered_map(layout).or_else(|| {
            ENHANCED_LAYOUT.lock().unwrap_or_else(|p| p.into_inner()).as_ref()
                .filter(|(registered, _)| registered == layout).map(|(_, map)| Arc::clone(map))
        });
        let result = map.ok_or_else(|| "BSP Vulkan layout unavailable".to_owned())
            .and_then(|map| slang_world::prepare(device, route, fragment_entry, fragment_constants, &map));
        match result {
            Ok(fragment) => return Some(StageModules {
                vertex: original_vertex.clone(),
                fragment,
                vertex_id: None,
                fragment_id: None,
                vertex_baked: false,
                slang: true,
            }),
            Err(error) => log_slang_fallback(SlangFallback::Failed, &format!("BSP {} {fragment_entry}: {error}", route.name())),
        }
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
                    fragment_id: None, vertex_baked: false, slang: true })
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
                        return Ok(StageModules { vertex, fragment, vertex_id, fragment_id, vertex_baked: true, slang: true });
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
            vertex_id: vertex_final_id, fragment_id: fragment_final_id, vertex_baked: true, slang })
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
