//! Opt-in BSP graphics pipeline libraries. The resident cache stores live
//! driver handles. The existing device pipeline cache directory stores the
//! opaque data used to recreate each part after restarting the game.
use super::pipeline_cache_progress::{Operation, Progress};
use super::{
    pipeline_disk_cache, Device, PipelineCache, PipelineLayout, RenderPassKey, ShaderModule,
};
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use ash::vk;
use core::hash::{Hash, Hasher};
use naga::FastHashMap;
use parking_lot::Mutex;
use std::{collections::VecDeque, sync::OnceLock, time::Instant};

type Descriptor<'a> =
    crate::RenderPipelineDescriptor<'a, PipelineLayout, ShaderModule, PipelineCache>;
type Stage<'a> = crate::ProgrammableStage<'a, ShaderModule>;
const MAX_RESIDENT_PARTS: usize = 192;
const MAX_REQUEST_ALIASES: usize = 192;

pub(super) type FragmentProbe = fn(&[u32], &str) -> Option<Vec<u32>>;
static FRAGMENT_PROBE: OnceLock<FragmentProbe> = OnceLock::new();

pub(super) fn fragment_probe() -> Option<FragmentProbe> {
    FRAGMENT_PROBE.get().copied()
}

/// Install the client's opt-in capture and validated replay callback.
pub fn set_fragment_probe(probe: FragmentProbe) {
    let _ = FRAGMENT_PROBE.set(probe);
}

// Independent, opt-in switches permit same-executable A/B testing. None
// changes the GPL eligibility rules or the persistent cache format.
macro_rules! opt_in {
    ($fn:ident, $var:literal) => {
        pub(super) fn $fn() -> bool {
            static ENABLED: OnceLock<bool> = OnceLock::new();
            *ENABLED.get_or_init(|| std::env::var_os($var).is_some_and(|v| v == "1"))
        }
    };
}
opt_in!(layout_reuse, "DINURDOJK_VK_GPL_LAYOUT_REUSE");
opt_in!(intermediate_reuse, "DINURDOJK_VK_GPL_INTERMEDIATE_REUSE");
opt_in!(lru, "DINURDOJK_VK_GPL_LRU");

// Exact, conservative descriptor identity: the Vulkan backend builds set
// layouts in entry order, with no immutable samplers; array flags depend on
// count and PARTIALLY_BOUND. Keep original binding numbers for Naga remapping.
// None and an explicitly empty group remain distinct (safe false misses).
#[derive(Debug, Hash, PartialEq, Eq)]
pub(super) struct GroupKey {
    pub(super) entries: Box<[wgt::BindGroupLayoutEntry]>,
    pub(super) partially_bound: bool,
}

#[derive(Debug, Hash, PartialEq, Eq)]
pub(super) struct LayoutKey {
    pub(super) immediate_size: u32,
    pub(super) groups: Vec<Option<GroupKey>>,
}

#[derive(Clone, Hash, PartialEq, Eq)]
enum LayoutIdentity {
    Object(u64),
    Structural(Arc<LayoutKey>),
}

#[derive(Clone, Hash, PartialEq, Eq)]
enum FixedState {
    VertexInput {
        topology: wgt::PrimitiveTopology,
        restart: bool,
        buffers: Vec<Option<(u64, wgt::VertexStepMode, Vec<wgt::VertexAttribute>)>>,
    },
    Vertex {
        pass: RenderPassKey,
        front_face: wgt::FrontFace,
        cull_mode: Option<wgt::Face>,
        polygon_mode: wgt::PolygonMode,
        unclipped_depth: bool,
        bias: Option<(i32, u32, u32)>,
    },
    Fragment {
        pass: RenderPassKey,
        samples: wgt::MultisampleState,
        depth: Option<wgt::DepthStencilState>,
    },
    Output {
        pass: RenderPassKey,
        samples: wgt::MultisampleState,
        colors: Vec<Option<wgt::ColorTargetState>>,
    },
    // Last, so the disk identities of the other parts keep their discriminants.
    /// The ubershader's fragment part: the depth settings are `DynamicDepth`.
    DynamicDepthFragment {
        pass: RenderPassKey,
        samples: wgt::MultisampleState,
    },
}

/// Depth settings recorded when the pipeline is bound. Compiling the ubershader takes
/// the driver over 20 seconds, so its depth settings must not make another part.
#[derive(Clone, Copy, Debug)]
pub(super) struct DynamicDepth {
    pub(super) test: bool,
    pub(super) write: bool,
    pub(super) compare: vk::CompareOp,
}

impl FixedState {
    fn part(
        &self,
    ) -> (
        vk::GraphicsPipelineLibraryFlagsEXT,
        &'static str,
        &'static [vk::DynamicState],
    ) {
        use vk::{DynamicState as D, GraphicsPipelineLibraryFlagsEXT as L};
        match self {
            Self::VertexInput { .. } => (L::VERTEX_INPUT_INTERFACE, "input", &[]),
            Self::Vertex { .. } => (
                L::PRE_RASTERIZATION_SHADERS,
                "vertex",
                &[D::VIEWPORT, D::SCISSOR],
            ),
            Self::Fragment { .. } => (L::FRAGMENT_SHADER, "fragment", &[D::STENCIL_REFERENCE]),
            Self::Output { .. } => (
                L::FRAGMENT_OUTPUT_INTERFACE,
                "output",
                &[D::BLEND_CONSTANTS],
            ),
            Self::DynamicDepthFragment { .. } => (
                L::FRAGMENT_SHADER,
                "fragment",
                &[D::STENCIL_REFERENCE, D::DEPTH_TEST_ENABLE, D::DEPTH_WRITE_ENABLE, D::DEPTH_COMPARE_OP],
            ),
        }
    }
}

impl FixedState {
    fn is_fragment(&self) -> bool {
        matches!(self, Self::Fragment { .. } | Self::DynamicDepthFragment { .. })
    }
}

// Hash the precomputed digest, but compare exact bytes on a resident hit.
// Disk cache digests are only lookup hints; resident handles need exact equality.
#[derive(Clone, PartialEq, Eq)]
struct NativeCode {
    hash: u64,
    words: Arc<[u32]>,
}
impl Hash for NativeCode {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash.hash(state);
    }
}

#[derive(Clone, Hash, PartialEq, Eq)]
enum ModuleKey {
    Intermediate(u64),
    Native(NativeCode),
    FinalIntermediate(NativeCode, u32),
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct StageKey {
    module: ModuleKey,
    layout: LayoutIdentity,
    entry: String,
    constants: Box<[(String, u64)]>,
    zero_workgroup: bool,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct Key {
    state: FixedState,
    stage: Option<StageKey>,
}

impl Key {
    fn with_final_code(&self, compiled: &super::device::CompiledStage) -> Option<Self> {
        let words = compiled.final_words.as_ref()?;
        let mut key = self.clone();
        let stage = key.stage.as_mut()?;
        stage.module = ModuleKey::FinalIntermediate(
            NativeCode {
                hash: compiled.spirv_hash,
                words: Arc::clone(words),
            },
            compiled.create_info.flags.as_raw(),
        );
        stage.constants = Box::default();
        Some(key)
    }
}

struct Library {
    raw: vk::Pipeline,
    device: ash::Device,
}

impl Drop for Library {
    fn drop(&mut self) {
        unsafe { self.device.destroy_pipeline(self.raw, None) };
    }
}

pub(super) struct LinkedLibraries {
    parts: [Arc<Library>; 4],
    pub(super) depth: Option<DynamicDepth>,
}

impl core::fmt::Debug for LinkedLibraries {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_list()
            .entries(self.parts.iter().map(|part| part.raw))
            .finish()
    }
}

type Entry = Arc<OnceLock<Option<Arc<Library>>>>;

#[derive(Default)]
struct ResidentParts {
    entries: FastHashMap<Key, Entry>,
    order: VecDeque<Key>,
    // Bounded request -> emitted identity index. Aliases own no handles and
    // are removed when the canonical entry is evicted.
    aliases: FastHashMap<Key, Key>,
    alias_order: VecDeque<Key>,
}

fn touch(order: &mut VecDeque<Key>, key: &Key) {
    if let Some(index) = order.iter().position(|old| old == key) {
        // Move the existing key, not another copy of its vectors.
        let old = order.remove(index).expect("position exists");
        order.push_back(old);
    }
}

#[derive(Default)]
pub(super) struct LibraryCache {
    resident: Mutex<ResidentParts>,
    shared_fragment_cache: OnceLock<Result<DriverCache, vk::Result>>,
}

impl LibraryCache {
    fn slot(&self, key: Key) -> Entry {
        self.slot_with_policy(key, lru())
    }

    fn slot_with_policy(&self, key: Key, use_lru: bool) -> Entry {
        let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.gpl_resident_lookup");
        let mut resident = self.resident.lock();
        if let Some(entry) = resident.entries.get(&key).cloned() {
            if use_lru {
                touch(&mut resident.order, &key);
            }
            return entry;
        }
        let mut evicted = None;
        if resident.entries.len() >= MAX_RESIDENT_PARTS {
            let index = if use_lru {
                // A caller holding the slot may still be compiling or waiting.
                // Never evict it and permit a second driver build for that key.
                resident.order.iter().position(|key| {
                    resident.entries.get(key).is_some_and(|entry| Arc::strong_count(entry) == 1)
                })
            } else {
                Some(0)
            };
            let Some(index) = index else {
                // Strict bound: all slots are pinned by concurrent callers.
                // Bypass residency for this rare overflow, not the GPL path.
                if trace() {
                    eprintln!("[VK GPL RESIDENT] transient_slot all_slots_busy=true");
                }
                return Arc::new(OnceLock::new());
            };
            if let Some(oldest) = resident.order.remove(index) {
                evicted = resident.entries.remove(&oldest);
                if !resident.aliases.is_empty() {
                    resident.aliases.retain(|_, canonical| canonical != &oldest);
                    let ResidentParts { aliases, alias_order, .. } = &mut *resident;
                    alias_order.retain(|key| aliases.contains_key(key));
                }
            }
        }
        let entry = Arc::new(OnceLock::new());
        resident.order.push_back(key.clone());
        resident.entries.insert(key, Arc::clone(&entry));
        drop(resident);
        if evicted.is_some() && trace() {
            eprintln!("[VK GPL RESIDENT] evicted=true lru={use_lru}");
        }
        // Dropping the last library reference can call vkDestroyPipeline.
        // Do not hold the global resident lock across that driver call.
        drop(evicted);
        entry
    }

    fn resolve_alias(&self, request: &Key) -> Option<Entry> {
        let mut resident = self.resident.lock();
        let ResidentParts { entries, order, aliases, alias_order } = &mut *resident;
        let canonical = aliases.get(request)?;
        let entry = entries.get(canonical)?.clone();
        touch(alias_order, request);
        if lru() {
            touch(order, canonical);
        }
        Some(entry)
    }

    fn remember_alias(&self, request: Key, canonical: &Key, slot: &Entry) {
        let mut resident = self.resident.lock();
        // Use the resident key's Arc, not another bytecode allocation from
        // an independently emitted but equal module. Reject transient slots.
        let Some((stored, entry)) = resident.entries.get_key_value(canonical) else {
            return;
        };
        if !Arc::ptr_eq(entry, slot) {
            return;
        }
        let stored = stored.clone();
        if resident.aliases.contains_key(&request) {
            touch(&mut resident.alias_order, &request);
        } else {
            if resident.aliases.len() >= MAX_REQUEST_ALIASES {
                if let Some(old) = resident.alias_order.pop_front() {
                    resident.aliases.remove(&old);
                }
            }
            resident.alias_order.push_back(request.clone());
        }
        resident.aliases.insert(request, stored);
    }
}

#[derive(Clone, Copy, Debug)]
enum FragmentCacheProbe {
    Isolated,
    Shared,
}

fn fragment_cache_probe() -> Option<FragmentCacheProbe> {
    static MODE: OnceLock<Option<FragmentCacheProbe>> = OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("DINURDOJK_VK_GPL_FRAGMENT_CACHE").as_deref() {
        Ok("isolated") => Some(FragmentCacheProbe::Isolated),
        Ok("shared") => Some(FragmentCacheProbe::Shared),
        _ => None,
    })
}

struct DriverCache {
    raw: vk::PipelineCache,
    device: ash::Device,
}

impl DriverCache {
    fn new(device: &ash::Device) -> Result<Self, vk::Result> {
        let raw = unsafe {
            device.create_pipeline_cache(&vk::PipelineCacheCreateInfo::default(), None)
        }?;
        Ok(Self { raw, device: device.clone() })
    }
}

impl Drop for DriverCache {
    fn drop(&mut self) {
        unsafe { self.device.destroy_pipeline_cache(self.raw, None) };
    }
}

pub(super) fn trace() -> bool {
    static TRACE: OnceLock<bool> = OnceLock::new();
    *TRACE.get_or_init(|| ["DINURDOJK_VK_GPL_TRACE", "DINURDOJK_VK_BINARY_TRACE"].iter()
        .any(|name| std::env::var_os(name).is_some_and(|v| v == "1")))
}

fn final_identity_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var_os("DINURDOJK_VK_GPL_FINAL_IDENTITY").is_some_and(|value| value == "1")
    })
}

pub(super) fn create(
    device: &ash::Device,
    cache: vk::PipelineCache,
    info: &vk::GraphicsPipelineCreateInfo<'_>,
) -> Result<vk::Pipeline, vk::Result> {
    match unsafe { device.create_graphics_pipelines(cache, core::slice::from_ref(info), None) } {
        Ok(mut pipelines) => Ok(pipelines.pop().expect("one Vulkan pipeline")),
        Err((pipelines, error)) => {
            for pipeline in pipelines.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                unsafe { device.destroy_pipeline(pipeline, None) };
            }
            Err(error)
        }
    }
}

fn library(
    device: &Device,
    cache: &LibraryCache,
    layout: &PipelineLayout,
    state: FixedState,
    stage: Option<(&Stage<'_>, naga::ShaderStage)>,
    request: u64,
    info: vk::GraphicsPipelineCreateInfo<'_>,
) -> Option<Arc<Library>> {
    let stage_key = stage.map(|(stage, _)| {
        let mut constants: Vec<_> = stage
            .constants
            .iter()
            .map(|(name, value)| (name.clone(), value.to_bits()))
            .collect();
        constants.sort_unstable();
        StageKey {
            module: match stage.module {
                ShaderModule::Raw(_, hash, _, Some(words)) => ModuleKey::Native(NativeCode {
                    hash: *hash,
                    words: Arc::clone(words),
                }),
                _ => ModuleKey::Intermediate(stage.module.graphics_id()),
            },
            layout: match &layout.graphics_layout_key {
                Some(key) if layout_reuse() => LayoutIdentity::Structural(Arc::clone(key)),
                _ => LayoutIdentity::Object(layout.graphics_id),
            },
            entry: stage.entry_point.into(),
            constants: constants.into_boxed_slice(),
            zero_workgroup: stage.zero_initialize_workgroup_memory,
        }
    });
    let (flags, name, dynamic_states) = state.part();
    let fragment_probe = (name == "fragment").then(fragment_probe).flatten();
    let progress = Progress::new(match name {
        "input" => "Vertex input",
        "vertex" => "Vertex shader",
        "fragment" => "Fragment shader",
        _ => "Fragment output",
    });
    let mut memory_lookup = progress.begin("Checking memory cache");
    let key = Key {
        state: state.clone(),
        stage: stage_key,
    };
    let trace_key = if request != 0 {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hash);
        hash.finish()
    } else {
        0
    };
    if request != 0 {
        eprintln!("[VK GPL REQUEST] request={request} part={name} key={trace_key:016x} thread={:?}", std::thread::current().id());
    }
    let intermediate = key.stage.as_ref().is_some_and(|stage| {
        matches!(stage.module, ModuleKey::Intermediate(_))
    });
    let alias_lookup = intermediate && intermediate_reuse();
    let exact_key = (intermediate && !alias_lookup && final_identity_enabled())
        .then(|| key.clone());
    let mut prepared = None;
    let mut request_alias = false;
    let mut emitted_lookup = false;
    let slot = if !alias_lookup {
        cache.slot(key)
    } else if let Some(slot) = cache.resolve_alias(&key) {
        request_alias = true;
        slot
    } else {
        progress.end(memory_lookup, Operation::Lookup);
        let (shader, kind) = stage.expect("intermediate stage");
        let preparation = progress.begin("Preparing pipeline piece");
        let compiled = device.compile_stage_with_identity(
            shader, kind, layout, true, fragment_probe,
        );
        progress.end(preparation, Operation::Prepare);
        let Ok(compiled) = compiled else {
            return None; // The normal pipeline path reports shader errors.
        };
        memory_lookup = progress.begin("Checking final SPIR-V identity");
        let slot = if let Some(canonical) = key.with_final_code(&compiled) {
            emitted_lookup = true;
            let slot = cache.slot(canonical.clone());
            cache.remember_alias(key, &canonical, &slot);
            slot
        } else {
            cache.slot(key)
        };
        prepared = Some(compiled);
        slot
    };
    let raw = &device.shared.raw;
    let mut created = false;
    let slot_wait = super::pipeline_cache_progress::ShaderProfile::new("vk.gpl_slot_wait_or_build");
    let result = slot.get_or_init(|| {
        created = true;
        progress.end(memory_lookup, Operation::Lookup);
        let compiled = match (prepared.take(), stage) {
            (Some(compiled), _) => Some(compiled),
            (None, Some((stage, kind))) => {
                let preparation = progress.begin("Preparing pipeline piece");
                let Ok(compiled) = device.compile_stage_with_identity(
                    stage, kind, layout, exact_key.is_some(), fragment_probe,
                ) else {
                    return None; // The normal pipeline path reports shader errors.
                };
                progress.end(preparation, Operation::Prepare);
                Some(compiled)
            }
            (None, None) => None,
        };
        // Preserve the original two-slot experiment when the alias index is off.
        let exact_slot = exact_key.and_then(|key| {
            key.with_final_code(compiled.as_ref()?).map(|key| cache.slot(key))
        });
        let create_library = || {
            let spirv_hash = compiled.as_ref().map(|shader| shader.spirv_hash);
            let retain = |raw_pipeline| Arc::new(Library {
                raw: raw_pipeline,
                device: raw.clone(),
            });
            // Both arms bypass application disk data for the fragment part. Only
            // the lifetime of its VkPipelineCache differs.
            let probe = if state.is_fragment() {
                fragment_cache_probe()
            } else {
                None
            };
            let stages = compiled.as_ref().map(|stage| stage.create_info);
            let mut part = vk::GraphicsPipelineLibraryCreateInfoEXT::default().flags(flags);
            let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(dynamic_states);
            let mut info = info
                .flags(vk::PipelineCreateFlags::LIBRARY_KHR)
                .stages(stages.as_slice())
                .dynamic_state(&dynamic)
                .push_next(&mut part);
            if probe.is_none() {
                if let Some(binary) = device.shared.pipeline_binaries.get() {
                    use super::pipeline_binaries::Scope;
                    // Persist the four reusable GPL pieces, not a duplicate
                    // final link.
                    let scope = match &state {
                        FixedState::Fragment { .. } | FixedState::DynamicDepthFragment { .. } => Scope::Fragment,
                        FixedState::Vertex { .. } => Scope::PreRaster,
                        FixedState::VertexInput { .. } => Scope::VertexInput,
                        FixedState::Output { .. } => Scope::FragmentOutput,
                    };
                    let native = binary.create_graphics_outcome(raw, &info, progress, request,
                        spirv_hash, scope, false).into_pipeline();
                    if request != 0 {
                        let result = if native.is_some() { "native-handle" }
                            else { "native-unavailable-legacy" };
                        eprintln!("[VK GRAPHICS COVERAGE] request={request} part={name} result={result}");
                    }
                    if let Some(raw_pipeline) = native {
                        return Some(retain(raw_pipeline));
                    }
                }
            }
            let isolated;
            let probe_cache = match probe {
                Some(FragmentCacheProbe::Isolated) => {
                    isolated = DriverCache::new(raw);
                    Some(&isolated)
                }
                Some(FragmentCacheProbe::Shared) => {
                    Some(cache.shared_fragment_cache.get_or_init(|| DriverCache::new(raw)))
                }
                None => None,
            };
            let probe_cache = match probe_cache {
                Some(Ok(cache)) => Some(cache.raw),
                Some(Err(error)) => {
                    eprintln!("[VK FAST LINK] fragment cache probe failed: {error:?}");
                    return None;
                }
                None => None,
            };
            let stage_id = stage
                .zip(compiled.as_ref())
                .map(|((requested, _), compiled)| {
                    (
                        layout.graphics_disk_key,
                        requested.entry_point,
                        compiled.spirv_hash,
                        compiled.create_info.flags.as_raw(),
                    )
                });
            let lookup = progress.begin("Checking Vulkan disk cache");
            let owner = spirv_hash.filter(|_| state.is_fragment());
            let disk = probe.is_none().then(|| pipeline_disk_cache::open(
                raw,
                device.shared.pipeline_cache_validation_key,
                owner,
                (
                    "graphics-library-v2",
                    device.shared.vendor_id,
                    &state,
                    stage_id,
                ),
            )).flatten();
            progress.end(lookup, Operation::Lookup);
            let pipeline_cache = probe_cache
                .or_else(|| disk.as_ref().map(|slot| slot.cache))
                .unwrap_or(vk::PipelineCache::null());
            let mut feedback = vk::PipelineCreationFeedback::default();
            let mut feedback_info = vk::PipelineCreationFeedbackCreateInfo::default()
                .pipeline_creation_feedback(&mut feedback);
            if device.shared.pipeline_creation_feedback {
                info = info.push_next(&mut feedback_info);
            }
            let seeded = disk.as_ref().is_some_and(pipeline_disk_cache::Slot::seeded);
            let driver = progress.begin(if seeded {
                "Cache file found, restoring"
            } else if disk.is_some() {
                "Disk cache miss, building"
            } else {
                "Building without disk cache"
            });
            let start = Instant::now();
            let driver_profile = super::pipeline_cache_progress::ShaderProfile::new("vk.gpl_legacy_driver_create");
            let result = create(raw, pipeline_cache, &info);
            drop(driver_profile);
            if result.is_ok() {
                progress.driver_result(driver, seeded, disk.is_some(), feedback);
            }
            if request != 0 {
                let feedback_valid = feedback.flags.contains(vk::PipelineCreationFeedbackFlags::VALID);
                let application_hit = feedback_valid && feedback
                    .flags
                    .contains(vk::PipelineCreationFeedbackFlags::APPLICATION_PIPELINE_CACHE_HIT);
                let disk_hit = probe.is_none() && application_hit;
                if let Some(mode) = probe {
                    eprintln!("[VK GPL CACHE PROBE] request={request} mode={mode:?} feedback_valid={feedback_valid} application_hit={application_hit}");
                }
                eprintln!(
                    "[VK FAST LINK] request={request} {name} key={trace_key:016x} seeded={seeded} feedback_valid={feedback_valid} disk_hit={disk_hit} spv={:?} driver_ms={:.3} success={} disk_file={}",
                    compiled.as_ref().map(|s| s.spirv_hash),
                    start.elapsed().as_secs_f64() * 1000.0,
                    result.is_ok(), disk.as_ref().map_or("-", |slot| slot.file_name())
                );
            }
            if let Some(disk) = disk {
                pipeline_disk_cache::close_reported(raw, disk, result.is_ok(), progress);
            }
            match result {
                Ok(raw_pipeline) => Some(retain(raw_pipeline)),
                Err(error) => {
                    eprintln!(
                        "[VK FAST LINK] {name} library failed ({error:?}); using regular pipelines"
                    );
                    None
                }
            }
        };
        let result = if let Some(exact_slot) = exact_slot {
            let mut built = false;
            let lookup = progress.begin("Checking final SPIR-V identity");
            let result = exact_slot.get_or_init(|| {
                built = true;
                progress.end(lookup, Operation::Lookup);
                create_library()
            }).clone();
            if !built && result.is_some() {
                progress.end(lookup, Operation::MemoryHit);
                if request != 0 {
                    eprintln!("[VK FAST LINK] request={request} {name} key={trace_key:016x} final_code_hit=true spv={:?}",
                        compiled.as_ref().map(|shader| shader.spirv_hash));
                }
            }
            result
        } else {
            create_library()
        };
        if let Some(module) = compiled.and_then(|shader| shader.temp_raw_module) {
            unsafe { raw.destroy_shader_module(module, None) };
        }
        result
    });
    drop(slot_wait);
    // An emitted-code hit can race or reuse an already resident library.
    if let Some(module) = prepared.and_then(|shader| shader.temp_raw_module) {
        unsafe { raw.destroy_shader_module(module, None) };
    }
    if !created && result.is_some() {
        progress.end(memory_lookup, Operation::MemoryHit);
        if request != 0 {
            eprintln!(
                "[VK FAST LINK] request={request} {name} key={trace_key:016x} memory_hit=true emitted_lookup={emitted_lookup} request_alias={request_alias}"
            );
        }
    } else if result.is_none() && request != 0 {
        eprintln!("[VK FAST LINK] request={request} {name} key={trace_key:016x} failed=true cached_failure={}", !created);
    }
    result.clone()
}

// Keep native main on complete pipelines outside the controlled trial.
// Intermediate stages retain their existing legacy entry combinations.
opt_in!(bench_native_main, "DINURDOJK_GPL_BENCH_NATIVE_MAIN");

fn stage_rejection(
    vertex: &Stage<'_>,
    fragment: &Stage<'_>,
    lean: bool,
    ubershader: bool,
) -> Option<&'static str> {
    let pair = (vertex.entry_point, fragment.entry_point);
    let specialized = matches!(pair,
        ("vs_generated", "fs_generated") | ("vs_world_minimal", "fs_world_minimal"));
    let ordinary = matches!(pair,
        ("vs_main" | "vs_main_legacy", "fs_main" | "fs_main_legacy_fog"));
    if !specialized && !ordinary && !ubershader {
        return Some("entry-pair");
    }
    match (vertex.module, fragment.module) {
        (ShaderModule::Intermediate { .. }, ShaderModule::Intermediate { .. }) => return None,
        (ShaderModule::Raw(_, _, _, Some(_)), ShaderModule::Raw(_, _, _, Some(_))) => {}
        (ShaderModule::Raw(..), ShaderModule::Raw(..)) => return Some("missing-words"),
        _ => return Some("mixed-modules"),
    }
    if !lean {
        return Some("layout");
    }
    if !vertex.constants.is_empty() || !fragment.constants.is_empty() {
        return Some("overrides");
    }
    if specialized || ubershader {
        return None;
    }
    if pair != ("vs_main", "fs_main") {
        return Some("native-legacy");
    }
    (!bench_native_main()).then_some("native-main-control")
}

pub(super) fn try_link(
    device: &Device,
    cache: &LibraryCache,
    desc: &Descriptor<'_>,
    pass: &RenderPassKey,
    full: &vk::GraphicsPipelineCreateInfo<'_>,
    attempted: &mut bool,
) -> Option<(vk::Pipeline, LinkedLibraries)> {
    // One program for every map: its parts are shared by all its pipelines, and no
    // blend, cull or depth setting may compile it again.
    let ubershader = desc.label == Some("JKA BSP ubershader pipeline");
    if !ubershader && !matches!(desc.label, Some("JKA BSP pipeline" | "JKA encoded BSP pipeline")) {
        return None;
    }
    let request = if trace() {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    } else {
        0
    };
    if request != 0 && device.shared.pipeline_binaries.get().is_some() {
        eprintln!("[VK GRAPHICS COVERAGE] request={request} label={:?} route=gpl-candidate", desc.label);
    }
    let reject = |reason: &str| {
        if request != 0 {
            eprintln!(
                "[VK FAST LINK] request={request} bypass={reason} thread={:?}",
                std::thread::current().id()
            );
        }
        None
    };
    let crate::VertexProcessor::Standard {
        vertex_buffers,
        vertex_stage,
    } = &desc.vertex_processor
    else {
        return reject("mesh");
    };
    let Some(fragment) = desc.fragment_stage.as_ref() else {
        return reject("no-fragment");
    };
    if request != 0 {
        let origin = |module: &ShaderModule| match module {
            ShaderModule::Intermediate { .. } => "intermediate",
            ShaderModule::Raw(_, _, _, Some(_)) => "game-native",
            ShaderModule::Raw(..) => "other-raw",
            ShaderModule::Logical { .. } => "logical",
        };
        let raw_hash = |module: &ShaderModule| match module {
            ShaderModule::Raw(_, hash, ..) => Some(*hash),
            _ => None,
        };
        if request == 1 {
            eprintln!("[VK GPL RESIDENT] layout_reuse={} intermediate_reuse={} lru={}",
                layout_reuse(), intermediate_reuse(), lru());
        }
        eprintln!("[VK FAST LINK] request={request} thread={:?} vs={} fs={} modules={}/{} vs_spv={:?} fs_spv={:?} layout={} layout_digest={:016x} lean={} vs_overrides={} fs_overrides={} primitive={:?} depth={:?} samples={:?} colors={:?}",
            std::thread::current().id(), vertex_stage.entry_point, fragment.entry_point,
            origin(vertex_stage.module), origin(fragment.module),
            raw_hash(vertex_stage.module), raw_hash(fragment.module), desc.layout.graphics_id, desc.layout.graphics_disk_key,
            desc.layout.graphics_lean_world, vertex_stage.constants.len(), fragment.constants.len(),
            desc.primitive, desc.depth_stencil,
            desc.multisample, desc.color_targets);
    }
    if desc.cache.is_some() {
        return reject("explicit-cache");
    }
    if desc.multiview_mask.is_some()
        || desc.primitive.conservative
        || desc.color_targets.len() != 1
        || desc.color_targets[0].is_none()
    {
        return reject("unsupported-render-state");
    }
    if let Some(reason) = stage_rejection(vertex_stage, fragment, desc.layout.graphics_lean_world, ubershader) {
        return reject(reason);
    }
    // make_render_pass constructs a single subpass with these attachment formats
    // and samples. Attachment layouts are ignored by render-pass compatibility.
    // Keep the real pass on each create info; normalize only its cache key.
    let mut compatible_pass = pass.clone();
    if let Some(depth) = compatible_pass.depth_stencil.as_mut() {
        depth.base.layout = vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL;
    }
    let pass = &compatible_pass;
    // All descriptor-only rejections precede this point. The caller may
    // select complete-pipeline persistence only before GPL work has started.
    *attempted = true;
    let linked = (|| {
        let render_pass = if ubershader {
            // The depth layout follows the depth settings; the driver must not see it.
            device.shared.make_render_pass(pass.clone()).ok()?
        } else {
            full.render_pass
        };
        let base = vk::GraphicsPipelineCreateInfo::default()
            .layout(full.layout)
            .render_pass(render_pass);
        let mut input = vk::GraphicsPipelineCreateInfo::default();
        input.p_vertex_input_state = full.p_vertex_input_state;
        input.p_input_assembly_state = full.p_input_assembly_state;
        let input = library(
            device,
            cache,
            desc.layout,
            FixedState::VertexInput {
                topology: desc.primitive.topology,
                restart: desc.primitive.strip_index_format.is_some(),
                buffers: vertex_buffers
                    .iter()
                    .map(|buffer| {
                        buffer.as_ref().map(|buffer| {
                            (
                                buffer.array_stride,
                                buffer.step_mode,
                                buffer.attributes.to_vec(),
                            )
                        })
                    })
                    .collect(),
            },
            None,
            request,
            input,
        )?;

        let mut vertex = base;
        vertex.p_viewport_state = full.p_viewport_state;
        vertex.p_rasterization_state = full.p_rasterization_state;
        let vertex = library(
            device,
            cache,
            desc.layout,
            FixedState::Vertex {
                pass: pass.clone(),
                front_face: desc.primitive.front_face,
                cull_mode: desc.primitive.cull_mode,
                polygon_mode: desc.primitive.polygon_mode,
                unclipped_depth: desc.primitive.unclipped_depth,
                bias: desc
                    .depth_stencil
                    .as_ref()
                    .filter(|d| d.bias.is_enabled())
                    .map(|d| {
                        (
                            d.bias.constant,
                            d.bias.slope_scale.to_bits(),
                            d.bias.clamp.to_bits(),
                        )
                    }),
            },
            Some((vertex_stage, naga::ShaderStage::Vertex)),
            request,
            vertex,
        )?;

        let depth = desc
            .depth_stencil
            .as_ref()
            .filter(|state| ubershader && !state.stencil.is_enabled())
            .map(|state| DynamicDepth {
                test: state.is_depth_enabled(),
                write: state.is_depth_enabled() && state.depth_write_enabled.unwrap_or_default(),
                compare: super::conv::map_comparison(state.depth_compare.unwrap_or_default()),
            });
        let any_depth = vk::PipelineDepthStencilStateCreateInfo::default();
        let mut pixel = base;
        pixel.p_depth_stencil_state = if depth.is_some() { &any_depth } else { full.p_depth_stencil_state };
        pixel.p_multisample_state = full.p_multisample_state;
        let pixel = library(
            device,
            cache,
            desc.layout,
            if depth.is_some() {
                FixedState::DynamicDepthFragment { pass: pass.clone(), samples: desc.multisample }
            } else {
                FixedState::Fragment {
                    pass: pass.clone(),
                    samples: desc.multisample,
                    depth: desc.depth_stencil.clone().map(|mut d| {
                        // Bias is rasterization state, not depth/stencil state.
                        d.bias = wgt::DepthBiasState::default();
                        d
                    }),
                }
            },
            Some((fragment, naga::ShaderStage::Fragment)),
            request,
            pixel,
        )?;

        let mut output = vk::GraphicsPipelineCreateInfo::default().render_pass(render_pass);
        output.p_color_blend_state = full.p_color_blend_state;
        output.p_multisample_state = full.p_multisample_state;
        let output = library(
            device,
            cache,
            desc.layout,
            FixedState::Output {
                pass: pass.clone(),
                samples: desc.multisample,
                colors: desc.color_targets.to_vec(),
            },
            None,
            request,
            output,
        )?;

        let parts = [input.raw, vertex.raw, pixel.raw, output.raw];
        let mut links = vk::PipelineLibraryCreateInfoKHR::default().libraries(&parts);
        let info = base.push_next(&mut links);
        let progress = Progress::new("World pipeline");
        // The reusable parts are the persistence route; the inexpensive
        // final link uses the existing null-cache creation path.
        let link = progress.begin("Linking pipeline");
        let start = Instant::now();
        let link_profile = super::pipeline_cache_progress::ShaderProfile::new("vk.gpl_final_link");
        let result = create(&device.shared.raw, vk::PipelineCache::null(), &info);
        drop(link_profile);
        if result.is_ok() {
            progress.end(link, Operation::Link);
        }
        if request != 0 {
            eprintln!(
                "[VK FAST LINK] request={request} assemble_ms={:.3} success={}",
                start.elapsed().as_secs_f64() * 1000.0,
                result.is_ok()
            );
        }
        result
            .ok()
            .map(|raw| (raw, LinkedLibraries { parts: [input, vertex, pixel, output], depth }))
    })();
    if linked.is_none() && request != 0 {
        eprintln!(
            "[VK FAST LINK] request={request} fallback=library-or-link-failure thread={:?}",
            std::thread::current().id()
        );
    }
    linked
}

#[cfg(test)]
mod resident_tests {
    use super::*;

    fn input_key(id: usize) -> Key {
        Key {
            state: FixedState::VertexInput {
                topology: wgt::PrimitiveTopology::TriangleList,
                restart: false,
                buffers: alloc::vec![Some((id as u64, wgt::VertexStepMode::Vertex, Vec::new()))],
            },
            stage: None,
        }
    }

    #[test]
    fn equal_layout_descriptors_share_but_flags_and_immediates_do_not() {
        let make = |partially_bound, immediate_size| LayoutKey {
            immediate_size,
            groups: alloc::vec![Some(GroupKey {
                entries: Box::new([]),
                partially_bound,
            })],
        };
        assert!(make(false, 0) == make(false, 0));
        assert!(make(false, 0) != make(true, 0));
        assert!(make(false, 0) != make(false, 4));
        let mut missing = make(false, 0);
        missing.groups[0] = None;
        assert!(missing != make(false, 0));
    }

    #[test]
    fn emitted_identity_requires_exact_words_even_on_digest_collision() {
        let code = |word| ModuleKey::FinalIntermediate(NativeCode {
            hash: 123,
            words: Arc::from([word]),
        }, 0);
        assert!(code(1) == code(1));
        assert!(code(1) != code(2));
    }

    #[test]
    fn lru_refreshes_hits_and_never_evicts_a_held_slot() {
        let cache = LibraryCache::default();
        for i in 0..MAX_RESIDENT_PARTS {
            cache.slot_with_policy(input_key(i), true);
        }
        // Pin the oldest entry, then refresh the next oldest.
        let pinned = cache.resident.lock().entries.get(&input_key(0)).unwrap().clone();
        cache.slot_with_policy(input_key(1), true);
        cache.slot_with_policy(input_key(MAX_RESIDENT_PARTS), true);
        let resident = cache.resident.lock();
        assert_eq!(resident.entries.len(), MAX_RESIDENT_PARTS);
        assert!(Arc::ptr_eq(&pinned, resident.entries.get(&input_key(0)).unwrap()));
        assert!(resident.entries.contains_key(&input_key(1)));
        assert!(!resident.entries.contains_key(&input_key(2)));
    }

    #[test]
    fn aliases_are_removed_when_the_canonical_slot_is_evicted() {
        let cache = LibraryCache::default();
        let canonical = input_key(0);
        let request = input_key(MAX_RESIDENT_PARTS + 1);
        let slot = cache.slot_with_policy(canonical.clone(), true);
        cache.remember_alias(request.clone(), &canonical, &slot);
        assert!(cache.resolve_alias(&request).is_some());
        drop(slot);
        for i in 1..=MAX_RESIDENT_PARTS {
            cache.slot_with_policy(input_key(i), true);
        }
        assert!(cache.resolve_alias(&request).is_none());
        let resident = cache.resident.lock();
        assert!(resident.aliases.is_empty());
        assert!(resident.alias_order.is_empty());
    }
}
