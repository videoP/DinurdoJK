//! Shared Slang compilation, binding remapping and module cache.
use naga::back::spv::BindingMap;
use std::collections::BTreeMap;
use std::{borrow::Cow, collections::HashSet, path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock, atomic::{AtomicU64, Ordering}}};
use sha2::{Digest, Sha256};
use spirv_tools::{val::Validator, TargetEnv};

#[path = "slang_stage_ram.rs"]
pub mod slang_stage_ram;
#[path = "shader_cache_files.rs"]
pub mod shader_cache_files;

#[cfg(windows)]
#[path = "slang_dx12.rs"]
pub mod slang_dx12;
#[cfg(windows)]
#[path = "slang_hlsl.rs"]
mod slang_hlsl;

/// Whether Slang's SPIR-V goes through wgpu's importer (naga) instead of Vulkan
/// passthrough: on Metal, on a Vulkan device without passthrough, and for DX12
/// stages the native route (slang_dx12.rs) cannot carry. It uses the ordinary
/// wgpu binding ABI. naga's importer has no ray query.
pub fn slang_bridge_enabled(device: &wgpu::Device) -> bool {
    device.adapter_info().backend != wgpu::Backend::Vulkan
        || !device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)
}

pub const BRIDGE_NO_RAY_QUERY: &str =
    "ray query shaders cannot pass through the SPIR-V bridge";

/// Vulkan's compact physical descriptor numbering is NOT a DX12 input ABI.
/// Keep all logical bindings for wgpu's validated SPIR-V import. The HAL
/// already allocates physical registers, descriptor views and sampler indices.
pub fn logical_binding_map(map: &naga::back::spv::BindingMap) -> naga::back::spv::BindingMap {
    map.iter().map(|(binding, info)| (*binding, naga::back::spv::BindingInfo {
        descriptor_set: binding.group, binding: binding.binding,
        binding_array_size: info.binding_array_size,
    })).collect()
}

#[cfg(any(windows, target_os = "linux", target_os = "android", target_os = "freebsd"))]
pub fn register_stage_observers() {
    wgpu::hal::djk_shader_progress::set_naga_stage_observer(report_naga_stage);
    wgpu::hal::djk_shader_progress::set_dx12_stage_observer(report_dx12_stage);
}

/// Catch-all for the fallback log: passes that build their pipeline straight
/// from WGSL never reach a Slang route that could report them.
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
    let label = label.unwrap_or("-");
    if label.starts_with("(wgpu") { return; }
    if bridge {
        shader_event(ShaderEvent::Bridge, &format!("DX12 Slang SPIR-V -> Naga HLSL {stage} entry={entry} pipeline={label}"));
    } else {
        shader_event(ShaderEvent::Unported, &format!("DX12 non-Slang validated {stage} entry={entry} pipeline={label}"));
    }
}

pub static CACHE_ROOT: OnceLock<PathBuf> = OnceLock::new();
static SLANG_PIPELINES: AtomicU64 = AtomicU64::new(0);
static NAGA_PIPELINES: AtomicU64 = AtomicU64::new(0);

/// Report a stage or pipeline that did not compile, once per reason.
pub fn log_slang_failure(reason: &str) {
    crate::logging::shader_event(crate::logging::ShaderEvent::Failed, &format!("Slang: {reason}"));
    static REASONS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let mut reasons = REASONS.get_or_init(|| Mutex::new(HashSet::new()))
        .lock().unwrap_or_else(|p| p.into_inner());
    if (reasons.len() < 64 && reasons.insert(reason.to_owned())) || crate::pipeline_jobs::pipeline_trace_enabled() {
        eprintln!("[SHADER COMPILER FAILED] {reason}");
    }
}

pub fn compiler_counts() -> (u64, u64) {
    (SLANG_PIPELINES.load(Ordering::Relaxed), NAGA_PIPELINES.load(Ordering::Relaxed))
}

// Called only after a successful PSO creation (or exact PSO reuse), not
// after module creation. These are session request counts, not scene draws.
pub fn record_compiler(slang: bool, vs: &str, fs: &str, reason: &str) {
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
// Keep concurrent misses for a shared stage from compiling it multiple times.
// Compile and validation can hold a stripe for over a second. Use 12 bits
// of the existing digest so unrelated vertex/fragment requests rarely queue.
static CACHE_WRITES: [Mutex<()>; 4096] = [const { Mutex::new(()) }; 4096];
type RegisteredLayout = (wgpu::PipelineLayout, Arc<naga::back::spv::BindingMap>);
/// Physical bindings of the live world pipeline layouts (main and offscreen
/// renderers: lean, companion and ray traced).
static LAYOUTS: Mutex<Vec<RegisteredLayout>> = Mutex::new(Vec::new());
pub fn native_binding_map(groups: &[&[wgpu::BindGroupLayoutEntry]]) -> Result<naga::back::spv::BindingMap, String> {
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

/// Keeps the bindings of one layout registered. Owned beside the layout.
pub struct LayoutRegistration(wgpu::PipelineLayout);
impl Drop for LayoutRegistration {
    fn drop(&mut self) {
        LAYOUTS.lock().unwrap_or_else(|p| p.into_inner()).retain(|(layout, _)| *layout != self.0);
    }
}

pub fn register_layout(
    layout: &wgpu::PipelineLayout, groups: &[&[wgpu::BindGroupLayoutEntry]],
) -> LayoutRegistration {
    match native_binding_map(groups) {
        Ok(map) => LAYOUTS.lock().unwrap_or_else(|p| p.into_inner()).push((layout.clone(), Arc::new(map))),
        Err(error) => eprintln!("[SHADER INPUT] world layout not registered: {error}"),
    }
    LayoutRegistration(layout.clone())
}

pub fn registered_map(layout: &wgpu::PipelineLayout) -> Option<Arc<naga::back::spv::BindingMap>> {
    LAYOUTS.lock().unwrap_or_else(|p| p.into_inner()).iter()
        .find(|(registered, _)| registered == layout)
        .map(|(_, map)| Arc::clone(map))
}

/// The ray traced layout replaces group 3 only. All other groups are the exact
/// same handles and entry lists as in `raster`. The HAL assigns one physical slot
/// per descriptor, acceleration structures included: logical 17 becomes slot 16.
pub fn register_rt_layout(
    layout: &wgpu::PipelineLayout, raster: &wgpu::PipelineLayout,
    receiver: &[wgpu::BindGroupLayoutEntry],
) -> LayoutRegistration {
    let registered = registered_map(raster).ok_or_else(|| "raster layout not registered".to_owned())
        .and_then(|base| Ok((base, native_binding_map(&[&[], &[], &[], receiver])?)));
    match registered {
        Ok((base, receiver)) => {
            let mut map = (*base).clone();
            map.retain(|logical, _| logical.group != 3);
            map.extend(receiver);
            LAYOUTS.lock().unwrap_or_else(|p| p.into_inner()).push((layout.clone(), Arc::new(map)));
        }
        Err(error) => eprintln!("[SHADER INPUT] ray traced layout not registered: {error}"),
    }
    LayoutRegistration(layout.clone())
}

pub fn validate_khronos(words: &[u32]) -> Result<(), String> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.validate_khronos");
    spirv_tools::val::create(Some(TargetEnv::Vulkan_1_1)).validate(words, None)
        .map_err(|error| format!("Khronos spirv-val: {error:?}"))
}

pub fn install_cache_root(base: &Path) -> Result<(), String> {
    let isolated = crate::pipeline_cache::shader_test_root(base)?;
    let live = isolated.is_none();
    let root = isolated.unwrap_or_else(|| jka_assets::pk3::dinurdojk_cache_directory(base)).join("world_spirv");
    if std::env::var_os("DINURDOJK_VK_CACHE_TEST_ROOT").is_some() {
        eprintln!("[SHADER PROFILE] isolated world cache={}", root.display());
    }
    if CACHE_ROOT.set(root.clone()).is_ok() && live { shader_cache_files::tidy(root); }
    Ok(())
}

pub fn hex_id(id: &[u8; 32]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn cache_write_lock(id: &[u8; 32]) -> std::sync::MutexGuard<'static, ()> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.stripe_lock_wait");
    CACHE_WRITES[usize::from(u16::from_be_bytes([id[0], id[1]])) % CACHE_WRITES.len()]
        .lock().unwrap_or_else(|p| p.into_inner())
}

pub fn cache_checksum(id: &[u8; 32], bytes: &[u8]) -> [u8; 32] {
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
    let file = std::fs::read(path).ok()?;
    let packed = shader_cache_files::is_packed(&file);
    let (data, checksum) = shader_cache_files::unpack(file)?;
    let is_linked = cache_checksum(id, &data) != checksum;
    if is_linked && cache_checksum(linked?, &data) != checksum { return None; }
    if packed { shader_cache_files::touch(path); }
    else if let Ok(file) = shader_cache_files::pack(&data, &checksum) { write_file(path, &file); }
    Some((data, is_linked))
}

fn read_stage_words(path: &Path, id: &[u8; 32], linked: Option<&[u8; 32]>) -> Option<(Vec<u32>, bool)> {
    let (binary, is_linked) = read_stage_cache(path, id, linked)?;
    if binary.len() < 20 || binary.len() % 4 != 0 { return None; }
    let words = binary.chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect::<Vec<_>>();
    (words.first() == Some(&0x0723_0203)).then_some((words, is_linked))
}
fn persist_cache(path: &Path, id: &[u8; 32], bytes: Vec<u8>) -> bool {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.persist");
    if let Some(parent) = path.parent() {
        if std::fs::create_dir_all(parent).is_err() { return false; }
    }
    shader_cache_files::pack(&bytes, &cache_checksum(id, &bytes)).is_ok_and(|file| write_file(path, &file))
}

/// Atomic publication keeps incomplete writes out of future lookups.
fn write_file(path: &Path, bytes: &[u8]) -> bool {
    let thread_id = format!("{:?}", std::thread::current().id())
        .replace('(', "_").replace(')', "");
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or_default();
    let temporary = path.with_extension(format!("{extension}.{}.{thread_id}.tmp", std::process::id()));
    let saved = std::fs::write(&temporary, bytes)
        .and_then(|()| std::fs::rename(&temporary, path)).is_ok();
    let _ = std::fs::remove_file(temporary);
    saved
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
    remap_bindings(&mut imported, &logical).unwrap();
    assert_eq!(imported, words);
    remap_bindings(&mut imported, &physical).unwrap();
    assert_eq!(imported[12], 3);
}

/// Vulkan passthrough. The caller validated the words and remapped their bindings.
pub fn module(device: &wgpu::Device, words: Vec<u32>, entry: &str) -> Result<wgpu::ShaderModule, String> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.wgpu_module");
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = unsafe { device.create_shader_module_passthrough(wgpu::ShaderModuleDescriptorPassthrough {
        label: Some("DinurdoJK BSP Khronos-validated native SPIR-V"),
        entry_points: Cow::Owned(vec![wgpu::PassthroughShaderEntryPoint {
            name: Cow::Borrowed(entry), workgroup_size: (1, 1, 1),
        }]),
        spirv: Some(Cow::Owned(words)),
        ..Default::default()
    }) };
    let validation_error = futures_lite::future::block_on(scope.pop());
    let internal_error = futures_lite::future::block_on(internal.pop());
    if let Some(error) = validation_error.or(internal_error) {
        return Err(format!("wgpu SPIR-V module validation: {error}"));
    }
    Ok(module)
}

/// Rewrite what Slang emits that Naga's SPIR-V reader handles differently
/// from Vulkan. Applied only to the DX12/Metal bridge.
///
/// * Slang leaves storage images and buffers-as-images undecorated, so Naga
///   reads every one as read-write and rejects a write-only bind group entry.
///   Images the module never reads are marked `NonReadable`, images it never
///   writes `NonWritable`.
/// * `SV_VertexID`/`SV_InstanceID` subtract the draw's base through builtins
///   Naga does not import. The bases are replaced by zero, which also gives
///   the indices WGSL's `vertex_index`/`instance_index` meaning.
/// * Slang folds expressions such as `log2(0.0)` into infinite constants,
///   which WGSL (and so Naga) has no literal for. They become the largest
///   finite float of the same sign.
fn adapt_for_naga(words: Vec<u32>) -> Vec<u32> {
    use std::collections::{HashMap, HashSet};
    const OP_EXTENSION: u32 = 10;
    const OP_TYPE_FLOAT: u32 = 22;
    const OP_CONSTANT: u32 = 43;
    const OP_ENTRY_POINT: u32 = 15;
    const OP_CAPABILITY: u32 = 17;
    const OP_TYPE_IMAGE: u32 = 25;
    const OP_TYPE_SAMPLED_IMAGE: u32 = 27;
    const OP_TYPE_POINTER: u32 = 32;
    const OP_CONSTANT_NULL: u32 = 46;
    const OP_FUNCTION: u32 = 54;
    const OP_FUNCTION_CALL: u32 = 57;
    const OP_VARIABLE: u32 = 59;
    const OP_IMAGE_TEXEL_POINTER: u32 = 60;
    const OP_LOAD: u32 = 61;
    const OP_DECORATE: u32 = 71;
    const OP_MEMBER_DECORATE: u32 = 72;
    const OP_COPY_OBJECT: u32 = 83;
    const OP_SAMPLED_IMAGE: u32 = 86;
    // Sample, SampleDref (and their Proj forms), Fetch, Gather, DrefGather.
    const OP_IMAGE_SAMPLES: std::ops::RangeInclusive<u32> = 87..=97;
    const OP_IMAGE_DREF_SAMPLES: [u32; 5] = [89, 90, 93, 94, 97];
    const OP_IMAGE: u32 = 100;
    const OP_IMAGE_READ: u32 = 98;
    const OP_IMAGE_WRITE: u32 = 99;
    const OP_SELECT: u32 = 169;
    const OP_PHI: u32 = 245;
    const NON_WRITABLE: u32 = 24;
    const NON_READABLE: u32 = 25;
    const BUILT_IN: u32 = 11;
    const BASE_VERTEX: u32 = 4424;
    const BASE_INSTANCE: u32 = 4425;
    const DRAW_PARAMETERS: u32 = 4427;

    if words.len() < 5 {
        return words;
    }
    let mut instructions = Vec::new();
    let mut at = 5;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        if count == 0 || at + count > words.len() {
            return words; // Malformed: let the importer report it.
        }
        instructions.push((words[at] & 0xffff, &words[at + 1..at + count]));
        at += count;
    }

    let mut bases = HashSet::new();
    let mut decorated = HashSet::new();
    let mut storage_images = HashSet::new();
    let mut image_pointers = HashSet::new();
    let mut images = Vec::new();
    let mut loads = HashMap::new();
    let mut float_types = HashSet::new();
    let mut sampled = HashMap::new();
    let (mut compared, mut plain) = (HashSet::new(), HashSet::new());
    let mut infinities = false;
    let (mut read, mut written, mut escaped) = (HashSet::new(), HashSet::new(), HashSet::new());
    for &(op, args) in &instructions {
        match (op, args) {
            (OP_TYPE_FLOAT, [id, 32, ..]) => {
                float_types.insert(*id);
            }
            (OP_CONSTANT, [ty, _, value]) if float_types.contains(ty) => {
                infinities |= value & 0x7fff_ffff == 0x7f80_0000;
            }
            (OP_DECORATE, [target, BUILT_IN, BASE_VERTEX | BASE_INSTANCE]) => {
                bases.insert(*target);
            }
            (OP_DECORATE, [target, NON_WRITABLE | NON_READABLE]) => {
                decorated.insert(*target);
            }
            // Sampled operand 2: used without a sampler, a storage image.
            (OP_TYPE_IMAGE, [id, _, _, _, _, _, 2, ..]) => {
                storage_images.insert(*id);
            }
            (OP_TYPE_POINTER, [id, _, pointee]) if storage_images.contains(pointee) => {
                image_pointers.insert(*id);
            }
            (OP_VARIABLE, [ty, id, ..]) if image_pointers.contains(ty) => images.push(*id),
            (OP_LOAD, [_, id, pointer, ..]) => {
                loads.insert(*id, *pointer);
            }
            (OP_SAMPLED_IMAGE, [_, id, image, _]) => {
                sampled.extend(loads.get(image).map(|&pointer| (*id, pointer)));
            }
            (op, [_, _, image, ..]) if OP_IMAGE_SAMPLES.contains(&op) => {
                let pointer = sampled.get(image).or_else(|| loads.get(image)).copied();
                if OP_IMAGE_DREF_SAMPLES.contains(&op) { compared.extend(pointer) } else { plain.extend(pointer) }
            }
            (OP_IMAGE, _) => escaped.extend(args.iter().filter_map(|id| sampled.get(id).copied())),
            (OP_IMAGE_READ, [_, _, image, ..]) => {
                read.extend(loads.get(image).copied());
            }
            (OP_IMAGE_WRITE, [image, ..]) => {
                written.extend(loads.get(image).copied());
            }
            // Anything else that can hand the image on: leave it read-write.
            (OP_FUNCTION_CALL | OP_IMAGE_TEXEL_POINTER | OP_COPY_OBJECT | OP_SELECT | OP_PHI, _) => {
                escaped.extend(args.iter().copied());
                escaped.extend(args.iter().filter_map(|id| loads.get(id).copied()));
            }
            _ => {}
        }
    }
    let access: Vec<(u32, u32)> = images.into_iter()
        .filter(|id| !decorated.contains(id) && !escaped.contains(id))
        .filter_map(|id| match (read.contains(&id), written.contains(&id)) {
            (false, true) => Some((id, NON_READABLE)),
            (true, false) => Some((id, NON_WRITABLE)),
            _ => None,
        })
        .collect();
    // naga makes an image a depth texture only at its first comparison, so a
    // plain fetch before it keeps the colour result type and fails validation.
    // Declare those images with their own depth type from the start.
    let depth: HashSet<u32> = compared.intersection(&plain).copied()
        .filter(|id| !escaped.contains(id)).collect();
    if bases.is_empty() && access.is_empty() && !infinities && depth.is_empty() {
        return words;
    }

    let last_annotation = instructions.iter()
        .rposition(|&(op, _)| matches!(op, OP_DECORATE | OP_MEMBER_DECORATE));
    let mut bound = words[3];
    let mut zeros = HashMap::new();
    for &(op, args) in &instructions {
        if let (OP_LOAD, [ty, _, pointer, ..]) = (op, args) {
            if bases.contains(pointer) {
                zeros.entry(*ty).or_insert_with(|| {
                    bound += 1;
                    bound - 1
                });
            }
        }
    }

    // Original type id -> its depth twin, for the images above.
    let mut depth_types = HashMap::new();
    if !depth.is_empty() {
        let mut twin = |ty: u32| { depth_types.entry(ty).or_insert_with(|| { bound += 1; bound - 1 }); };
        for &(op, args) in &instructions {
            match (op, args) {
                (OP_VARIABLE, [ty, id, ..]) if depth.contains(id) => twin(*ty),
                (OP_LOAD, [ty, _, pointer, ..]) if depth.contains(pointer) => twin(*ty),
                (OP_SAMPLED_IMAGE, [ty, id, ..]) if sampled.get(id).is_some_and(|p| depth.contains(p)) => twin(*ty),
                _ => {}
            }
        }
    }

    let mut out = words[..5].to_vec();
    out[3] = bound;
    let mut emit = |op: u32, args: &[u32]| {
        out.push(((args.len() as u32 + 1) << 16) | op);
        out.extend_from_slice(args);
    };
    let mut constants_emitted = false;
    for (index, &(op, args)) in instructions.iter().enumerate() {
        let dropped = !bases.is_empty()
            && match (op, args) {
                (OP_CAPABILITY, [DRAW_PARAMETERS]) => true,
                (OP_EXTENSION, name) => name.iter().flat_map(|w| w.to_le_bytes())
                    .take_while(|&b| b != 0)
                    .eq("SPV_KHR_shader_draw_parameters".bytes()),
                (OP_VARIABLE, [_, id, ..]) => bases.contains(id),
                (OP_DECORATE, [target, ..]) => bases.contains(target),
                // OpName.
                (5, [target, ..]) => bases.contains(target),
                _ => false,
            };
        if op == OP_FUNCTION && !constants_emitted {
            constants_emitted = true;
            for (&ty, &id) in &zeros {
                emit(OP_CONSTANT_NULL, &[ty, id]);
            }
        }
        if !dropped {
            match (op, args) {
                (OP_ENTRY_POINT, _) if !bases.is_empty() => {
                    // Model, function, nul-terminated name, then interface ids.
                    let name_end = args.iter().skip(2)
                        .position(|w| w.to_le_bytes().contains(&0))
                        .map_or(args.len(), |i| i + 3);
                    let mut kept = args[..name_end].to_vec();
                    kept.extend(args[name_end..].iter().filter(|id| !bases.contains(*id)));
                    emit(op, &kept);
                }
                (OP_LOAD, [ty, id, pointer, ..]) if bases.contains(pointer) => {
                    emit(OP_COPY_OBJECT, &[*ty, *id, zeros[ty]]);
                }
                (OP_TYPE_IMAGE, [id, sampled_type, dim, _, rest @ ..]) if depth_types.contains_key(id) => {
                    emit(op, args);
                    let mut twin = vec![depth_types[id], *sampled_type, *dim, 1];
                    twin.extend_from_slice(rest);
                    emit(op, &twin);
                }
                (OP_TYPE_SAMPLED_IMAGE, [id, image]) if depth_types.contains_key(id) => {
                    emit(op, args);
                    emit(op, &[depth_types[id], depth_types[image]]);
                }
                (OP_TYPE_POINTER, [id, class, image]) if depth_types.contains_key(id) => {
                    emit(op, args);
                    emit(op, &[depth_types[id], *class, depth_types[image]]);
                }
                (OP_VARIABLE, [ty, id, rest @ ..]) if depth.contains(id) => {
                    let mut variable = vec![depth_types[ty], *id];
                    variable.extend_from_slice(rest);
                    emit(op, &variable);
                }
                (OP_LOAD, [ty, id, pointer, rest @ ..]) if depth.contains(pointer) => {
                    let mut load = vec![depth_types[ty], *id, *pointer];
                    load.extend_from_slice(rest);
                    emit(op, &load);
                }
                (OP_SAMPLED_IMAGE, [ty, id, image, sampler]) if sampled.get(id).is_some_and(|p| depth.contains(p)) => {
                    emit(op, &[depth_types[ty], *id, *image, *sampler]);
                }
                (OP_CONSTANT, [ty, id, value])
                    if float_types.contains(ty) && value & 0x7fff_ffff == 0x7f80_0000 =>
                {
                    emit(op, &[*ty, *id, (value & 0x8000_0000) | 0x7f7f_ffff]);
                }
                _ => emit(op, args),
            }
        }
        if Some(index) == last_annotation {
            for &(id, decoration) in &access {
                emit(OP_DECORATE, &[id, decoration]);
            }
        }
    }
    out
}

/// Validated, logical Slang SPIR-V input for DX12. Not passthrough, and not
/// WGSL text. Naga's importer/backend must accept it before PSO creation.
/// The exact label is used by the vendored core for provenance diagnostics.
pub fn dx12_bridge_module(device: &wgpu::Device, words: Vec<u32>, entry: &str)
    -> Result<wgpu::ShaderModule, String> {
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("DinurdoJK Slang logical SPIR-V DX12 bridge"),
        source: wgpu::ShaderSource::SpirV(Cow::Owned(adapt_for_naga(words))),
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
pub fn prepare_capsule_stage(
    device: &wgpu::Device, source: &str, entry: &str,
    stage: crate::slang_runtime::Stage,
    defines: &std::collections::BTreeMap<String, String>,
    groups: &[&[u32]], workgroup: (u32, u32, u32),
) -> Result<wgpu::ShaderModule, String> {
    capsule_stage(device, source, entry, stage, defines, groups, workgroup, Numbering::Logical)
}

/// As `prepare_capsule_stage`, for bind group layouts that number each binding
/// by its position in `groups` rather than by its source binding (Tidewater).
pub fn prepare_slotted_stage(
    device: &wgpu::Device, source: &str, entry: &str,
    stage: crate::slang_runtime::Stage,
    defines: &std::collections::BTreeMap<String, String>,
    groups: &[&[u32]], workgroup: (u32, u32, u32),
) -> Result<wgpu::ShaderModule, String> {
    capsule_stage(device, source, entry, stage, defines, groups, workgroup, Numbering::Slotted)
}

/// A module that keeps its source binding numbers, for callers that do not
/// name them (the river). Vulkan passes the Slang SPIR-V through; the vendored
/// HAL renumbers and checks the bindings against the layout of the pipeline
/// that uses it, which must be explicit (`layout: None` needs Naga). DX12 and
/// Metal still take the Naga bridge.
pub fn prepare_source_numbered_stage(
    device: &wgpu::Device, source: &str, entry: &str, stage: crate::slang_runtime::Stage,
) -> Result<wgpu::ShaderModule, String> {
    capsule_stage(device, source, entry, stage, &Default::default(), &[], (1, 1, 1), Numbering::Source)
}

/// How a capsule stage's bindings relate to the caller's bind group layouts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Numbering { Logical, Slotted, Source }

fn capsule_stage(
    device: &wgpu::Device, source: &str, entry: &str,
    stage: crate::slang_runtime::Stage,
    defines: &std::collections::BTreeMap<String, String>,
    groups: &[&[u32]], workgroup: (u32, u32, u32), numbering: Numbering,
) -> Result<wgpu::ShaderModule, String> {
    let source_numbered = numbering == Numbering::Source;
    let bridge = slang_bridge_enabled(device);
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
    // The bridge hands Naga the bind group layout's own numbering. That is the
    // source binding, unless the layout already numbers by slot.
    let logical = bridge && numbering == Numbering::Logical;
    if logical { map = logical_binding_map(&map); }
    let mut key = Sha256::new();
    key.update(b"dinurdojk/capsule-slang-logical-v1\0");
    key.update(VERSION.as_bytes()); key.update([0]);
    key.update(profile.as_bytes()); key.update([0]);
    key.update([stage as u8]);
    // The name predates the passthrough route; keeping it keeps the cache.
    if source_numbered { key.update(b"reflected\0"); }
    for flag in flags { key.update(flag.as_bytes()); key.update([0]); }
    key.update(entry.as_bytes()); key.update([0]);
    key.update(Sha256::digest(source.as_bytes()));
    for (name, value) in defines {
        key.update(name.as_bytes()); key.update([0]);
        key.update(value.as_bytes()); key.update([0]);
    }
    let digest: [u8; 32] = key.finalize().into();
    #[cfg(windows)]
    if let Some(module) = slang_dx12::module(device, source, entry, stage, defines, flags, &digest,
        (numbering == Numbering::Slotted).then_some(&map), workgroup) {
        return Ok(module);
    }
    if ray_query && bridge { return Err(BRIDGE_NO_RAY_QUERY.into()); }
    let path = CACHE_ROOT.get().map(|root| root.join(format!("{}.spv", hex_id(&digest))));
    let linked_digest = crate::slang_runtime::module_digest(digest, defines);
    let validate = |mut words: Vec<u32>| -> Result<Vec<u32>, String> {
        if !source_numbered { remap_bindings(&mut words, &map)?; }
        if ray_query {
            spirv_tools::val::create(Some(TargetEnv::Vulkan_1_2)).validate(&words, None)
                .map_err(|error| format!("Khronos spirv-val: {error:?}"))?;
        } else {
            validate_khronos(&words)?;
        }
        if !source_numbered { validate_capsule_entry(&words, entry, stage, workgroup)?; }
        Ok(words)
    };
    let ram_key = slang_stage_ram::Key {
        digest, groups: groups.iter().map(|bindings| bindings.to_vec()).collect(),
        bridge: logical, workgroup,
    };
    let (mut words, hit, tier) = {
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
                if let Some(error) = remembered_compile_failure(&digest) {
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
                    }).inspect_err(|error| remember_compile_failure(digest, error))?;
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
    if source_numbered { words[4] = wgpu::hal::DJK_LOGICAL_SPIRV_SCHEMA; }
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

// Remap the actual active descriptors in the emitted entry. The HAL packs
// sparse logical bindings into consecutive physical Vulkan descriptor slots.
pub fn remap_bindings(words: &mut [u32], map: &BindingMap) -> Result<(), String> {
    let _profile = crate::slang_runtime::ShaderProfile::new("spv.remap");
    let mut descriptors = BTreeMap::<u32, (Option<usize>, Option<usize>)>::new();
    let mut offset = 5;
    while offset < words.len() {
        let instruction = words[offset];
        let count = (instruction >> 16) as usize;
        if count == 0 || offset + count > words.len() {
            return Err("malformed Slang SPIR-V instruction".into());
        }
        if instruction & 0xffff == 71 && count == 4 { // OpDecorate
            match words[offset + 2] {
                33 => descriptors.entry(words[offset + 1]).or_default().1 = Some(offset + 3),
                34 => descriptors.entry(words[offset + 1]).or_default().0 = Some(offset + 3),
                _ => {}
            }
        }
        offset += count;
    }
    for (group, binding) in descriptors.into_values() {
        let (Some(group), Some(binding)) = (group, binding) else {
            return Err("incomplete Slang SPIR-V descriptor decoration".into());
        };
        let logical = naga::ResourceBinding { group: words[group], binding: words[binding] };
        let physical = map.get(&logical)
            .ok_or_else(|| format!("Slang descriptor missing from BSP layout: {logical:?}"))?;
        words[group] = physical.descriptor_set;
        words[binding] = physical.binding;
    }
    Ok(())
}

/// A source-level Slang failure is deterministic for its compiler identity
/// (route, entry, source dependencies and defines). Remember a bounded set
/// for the process so later PSOs sharing that stage fail at once
/// instead of repeating a multi-second compile and its diagnostics.
/// Only compiler errors qualify; binding remap/validation depends on the map.
static FAILED_COMPILES: Mutex<std::collections::VecDeque<([u8; 32], String)>> =
    Mutex::new(std::collections::VecDeque::new());
const MAX_FAILED_COMPILES: usize = 64;

pub fn remembered_compile_failure(digest: &[u8; 32]) -> Option<String> {
    FAILED_COMPILES.lock().unwrap_or_else(|p| p.into_inner()).iter()
        .find(|(id, _)| id == digest)
        .map(|(_, error)| format!("previous identical Slang compile failed: {error}"))
}

pub fn remember_compile_failure(digest: [u8; 32], error: &str) {
    if !error.starts_with("compile Slang shader") { return; }
    let mut failed = FAILED_COMPILES.lock().unwrap_or_else(|p| p.into_inner());
    if failed.iter().any(|(id, _)| *id == digest) { return; }
    if failed.len() == MAX_FAILED_COMPILES { failed.pop_front(); }
    // The first line identifies the failure; the full text was already logged.
    failed.push_back((digest, error.lines().next().unwrap_or_default().to_owned()));
}

