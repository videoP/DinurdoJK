//! World-stage input-format A/B, deliberately independent of fragment program mode.
//!
//! Mode 0 uses the existing WGSL modules and pipeline overrides unchanged.
//! Modes 1 and 4 use wgpu's SPIR-V importer after Khronos validation.
//! Modes 2 and 3 are opt-in Vulkan passthrough for common lean BSP entry pairs
//! on the registered layout. Modes 3 and 4 also run Khronos optimization.
//! The disk cache separates logical and native bindings and keys each stage
//! on its source, entry point, mode, layout mapping, and reachable overrides.
//!
//! This is an on-demand *persistent* SPIR-V cache, not a claim that every modded
//! shader has been precompiled into the executable. First use must parse WGSL.
//! RT shaders and non-BSP passes are not part of this experiment.
use crate::renderer::{MaterialFragmentKey, WorldShaderFamily, WorldShaderVariantKey};
use crate::renderer::world::programs::StageProgram;
use std::{borrow::Cow, cell::OnceCell, collections::HashSet, path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock, atomic::{AtomicU64, Ordering}}};
use sha2::{Digest, Sha256};
use spirv_tools::{opt::Optimizer, val::Validator, TargetEnv};

static CACHE_ROOT: OnceLock<PathBuf> = OnceLock::new();
static CACHE_HITS: AtomicU64 = AtomicU64::new(0);
static CACHE_MISSES: AtomicU64 = AtomicU64::new(0);
static WGSL_FALLBACKS: AtomicU64 = AtomicU64::new(0);
static NATIVE_PAIRS: AtomicU64 = AtomicU64::new(0);
// A rejected variant never gets submitted to wgpu again during this session.
// Useful when many map surfaces share a shader with a Naga SPIR-V round-trip bug.
static REJECTED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
// Keep concurrent misses for a shared stage from compiling it multiple times.
static CACHE_WRITES: [Mutex<()>; 64] = [const { Mutex::new(()) }; 64];
// Hold only the most recently registered lean layout and its physical bindings.
static NATIVE_LAYOUT: Mutex<Option<(wgpu::PipelineLayout, Arc<naga::back::spv::BindingMap>)>> =
    Mutex::new(None);

pub(in crate::renderer) fn native_opt_in() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("JKA_EXPERIMENTAL_NATIVE_SPIRV").as_deref() == Ok("1"))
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
                | wgpu::BindingType::Texture { .. }) {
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
    // Generated/shared/minimal/specialized-lean programs are based on lean WGSL;
    // only the enhanced Specialized path uses bsp.wgsl.
    let enhanced = material.map_or(true, |m| m.program == StageProgram::Specialized)
        && variant.family() == WorldShaderFamily::Enhanced;
    if enhanced {
        ENHANCED_SOURCE.get_or_init(|| crate::renderer::compose_world_shader(include_str!("../../bsp.wgsl"))).clone()
    } else {
        LEAN_SOURCE.get_or_init(|| crate::renderer::compose_world_shader(include_str!("../../bsp_lean.wgsl"))).clone()
    }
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
fn persist_cache(path: &Path, id: &[u8; 32], mut bytes: Vec<u8>) {
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() { return; }
    }
    let checksum = cache_checksum(id, &bytes);
    bytes.extend_from_slice(&checksum);
    // Atomic publication keeps incomplete writes out of future lookups.
    let thread_id = format!("{:?}", std::thread::current().id())
        .replace('(', "_").replace(')', "");
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
    let temporary = path.with_extension(format!("{extension}.{}.{thread_id}.tmp", std::process::id()));
    if std::fs::write(&temporary, &bytes).is_ok() {
        let _ = std::fs::rename(&temporary, path);
    }
    let _ = std::fs::remove_file(temporary);
}

struct ParsedShader {
    module: naga::Module,
    info: naga::valid::ModuleInfo,
}

fn parse_shader(source: &str) -> Result<ParsedShader, String> {
    let shader = naga::front::wgsl::parse_str(source)
        .map_err(|e| format!("WGSL parse: {}", e.emit_to_string(source)))?;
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
            return Ok(words);
        }
        let mut words = compile_words(parse()?, stage, entry, constants, native_map)?;
        validate_khronos(&words)?;
        if optimized(mode) {
            words = optimize_words(&words)?;
            validate_khronos(&words)?;
        }
        CACHE_MISSES.fetch_add(1, Ordering::Relaxed);
        if let Some(ref path) = path {
            let bytes = words.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<_>>();
            persist_cache(path, &digest, bytes);
        }
        Ok(words)
    })();
    if result.is_err() {
        // Never retry this invalid stage in the current session or keep its
        // disk copy. The next session may retry after a compiler upgrade.
        reject_stage(&id);
    }
    result.map_err(|error| format!("{stage:?}::{entry} SPIR-V [{}]: {error}", &id[..12]))
        .map(|words| (id, words))
}

fn module(device: &wgpu::Device, words: Vec<u32>, entry: &str, mode: u8) -> Result<wgpu::ShaderModule, String> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = if is_native(mode) {
        // prepare checked the device, layout and entry pair, and stage_words
        // validated the bytecode. Native mode trusts the game-owned cache and
        // remains an opt-in experiment because driver faults are unrecoverable.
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
    if let Some(error) = futures_lite::future::block_on(scope.pop()) {
        return Err(format!("wgpu SPIR-V module validation: {error}"));
    }
    Ok(module)
}

pub(in crate::renderer) struct StageModules {
    pub vertex: wgpu::ShaderModule,
    pub fragment: wgpu::ShaderModule,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::renderer) fn prepare(
    device: &wgpu::Device, layout: &wgpu::PipelineLayout, variant: WorldShaderVariantKey,
    material: Option<MaterialFragmentKey>,
    vertex_entry: &str, fragment_entry: &str,
    vertex_constants: &[(&str, f64)], fragment_constants: &[(&str, f64)],
) -> Option<StageModules> {
    let mode = variant.shader_input_mode;
    if mode == 0 || variant.ray_traced_shadows { return None; }
    if mode > 4 {
        log_fallback("unknown shader input mode");
        return None;
    }
    let native_map = if is_native(mode) {
        if !native_opt_in() {
            log_fallback("native SPIR-V requires JKA_EXPERIMENTAL_NATIVE_SPIRV=1 before launch");
            return None;
        }
        if device.adapter_info().backend != wgpu::Backend::Vulkan
            || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)
        {
            log_fallback("native SPIR-V requires Vulkan passthrough support");
            return None;
        }
        if variant.family() != WorldShaderFamily::Lean || material.is_none()
            || !matches!((vertex_entry, fragment_entry),
                ("vs_generated", "fs_generated") | ("vs_world_minimal", "fs_world_minimal"))
        {
            log_fallback("native SPIR-V not eligible for this world entry pair");
            return None;
        }
        let Some(map) = registered_map(layout) else {
            log_fallback("native SPIR-V requires the registered lean BSP layout");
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
        let (vertex_id, vertex) = stage_words(&source, &source_digest, &parsed,
            naga::ShaderStage::Vertex, vertex_entry, vertex_constants, mode, map)?;
        let (fragment_id, fragment) = stage_words(&source, &source_digest, &parsed,
            naga::ShaderStage::Fragment, fragment_entry, fragment_constants, mode, map)?;
        let vertex_module = module(device, vertex, vertex_entry, mode).map_err(|error| {
            reject_stage(&vertex_id);
            error
        })?;
        let fragment_module = module(device, fragment, fragment_entry, mode).map_err(|error| {
            reject_stage(&fragment_id);
            error
        })?;
        Ok(StageModules { vertex: vertex_module, fragment: fragment_module })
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
            log_fallback(&error);
            None
        }
    }
}

pub(in crate::renderer) fn log_fallback(reason: &str) {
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
