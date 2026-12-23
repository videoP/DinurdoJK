//! Shared VK_KHR_pipeline_binary path for graphics, graphics libraries and compute.
//! Ash 0.38 / Vulkan-Headers 1.3.281 predates this extension. Keep the small
//! revision-1 ABI here rather than changing the dependency graph. The layouts,
//! structure tags and signatures below follow the Khronos Vulkan-Headers registry.
//! All extension calls are device-scoped and loaded only after feature enablement.
use super::{
    graphics_libraries,
    pipeline_cache_progress::{Operation, Progress},
    pipeline_disk_cache, DeviceShared,
};
use alloc::{format, string::String, vec, vec::Vec};
use ash::vk;
use core::{
    ffi::{c_void, CStr},
    ptr,
};
use parking_lot::Mutex;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock, Weak,
    },
    time::Instant,
};

pub(super) const NAME: &CStr = c"VK_KHR_pipeline_binary";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    Fragment,
    Monolithic,
    Graphics,
    VertexInput,
    PreRaster,
    FragmentOutput,
    Compute,
}

impl Scope {
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Fragment => ("VK BINARY", "native-pipeline-v1"),
            Self::Monolithic => ("VK MONOLITHIC BINARY", "native-monolithic-pipeline-v1"),
            Self::Graphics => ("VK GRAPHICS BINARY", "native-graphics-pipeline-v1"),
            Self::VertexInput => ("VK VERTEX INPUT BINARY", "native-vertex-input-pipeline-v1"),
            Self::PreRaster => ("VK PRE RASTER BINARY", "native-pre-raster-pipeline-v1"),
            Self::FragmentOutput => ("VK FRAGMENT OUTPUT BINARY", "native-fragment-output-pipeline-v1"),
            Self::Compute => ("VK COMPUTE BINARY", "native-compute-pipeline-v1"),
        }
    }
}

/// A restore rejection is distinct from a missing or corrupt disk entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RestoreStatus {
    NotAttempted,
    Miss,
    Rejected,
    Hit,
}

/// Exactly one owner receives the successfully created Vulkan pipeline.
// Payload fields are diagnostic detail kept for Debug traces.
#[allow(dead_code)]
#[derive(Debug)]
pub(super) enum NativeResult {
    Ineligible(&'static str),
    RestoreHit(vk::Pipeline),
    Captured { pipeline: vk::Pipeline, saved: bool, released: bool },
    CaptureFailed(vk::Result),
    RejectedFallback,
}

#[allow(dead_code)]
#[derive(Debug)]
pub(super) struct Outcome {
    pub(super) restore: RestoreStatus,
    pub(super) result: NativeResult,
}

impl Outcome {
    fn ineligible(reason: &'static str) -> Self {
        Self { restore: RestoreStatus::NotAttempted, result: NativeResult::Ineligible(reason) }
    }

    /// Consume the outcome and transfer its handle, or let the caller fall back.
    pub(super) fn into_pipeline(self) -> Option<vk::Pipeline> {
        match self.result {
            NativeResult::RestoreHit(pipeline) | NativeResult::Captured { pipeline, .. } => Some(pipeline),
            _ => None,
        }
    }
}

const BASE: i32 = 1_000_483_000;
const MAX_PARTS: usize = 64;
const MAX_BYTES: usize = 64 * 1024 * 1024;
const CAPTURE_DATA: u64 = 0x8000_0000;
const MAX_MANIFEST_BYTES: usize = 1 + MAX_PARTS * 33;
const FLAGS2_TYPE: i32 = 1_000_470_005;
// FAIL_ON_PIPELINE_COMPILE_REQUIRED is forbidden with non-empty binary info.
const FAIL_ON_COMPILE: u64 = 0x100;
const MAX_REJECTED_KEYS: usize = 4096;

fn trace() -> bool {
    static TRACE: OnceLock<bool> = OnceLock::new();
    *TRACE.get_or_init(|| std::env::var_os("DINURDOJK_VK_BINARY_TRACE")
        .is_some_and(|v| v == "1") || graphics_libraries::trace())
}

#[repr(C)]
pub(super) struct BinaryFeature {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    pub(super) enabled: vk::Bool32,
}
// SAFETY: this structure has the registry layout and extends both chains.
unsafe impl vk::ExtendsPhysicalDeviceFeatures2 for BinaryFeature {}
unsafe impl vk::ExtendsDeviceCreateInfo for BinaryFeature {}

impl BinaryFeature {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            s_type: vk::StructureType::from_raw(BASE),
            p_next: ptr::null_mut(),
            enabled: enabled.into(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Key {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    size: u32,
    bytes: [u8; 32],
}
impl Key {
    fn new() -> Self {
        Self {
            s_type: vk::StructureType::from_raw(BASE + 3),
            p_next: ptr::null_mut(),
            size: 0,
            bytes: [0; 32],
        }
    }
    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() || bytes.len() > 32 {
            return None;
        }
        let mut key = Self::new();
        key.size = bytes.len() as u32;
        key.bytes[..bytes.len()].copy_from_slice(bytes);
        Some(key)
    }
    fn data(&self) -> Option<&[u8]> {
        (self.size != 0).then_some(())?;
        self.bytes.get(..self.size as usize)
    }
}

// Vulkan non-dispatchable handle: 64 bits on all supported architectures.
type Binary = u64;
#[repr(C)]
struct Data {
    size: usize,
    data: *mut c_void,
}
#[repr(C)]
struct KeysAndData {
    count: u32,
    keys: *const Key,
    data: *const Data,
}
#[repr(C)]
struct PipelineInfo {
    s_type: vk::StructureType,
    p_next: *mut c_void,
}
#[repr(C)]
struct CreateInfo {
    s_type: vk::StructureType,
    p_next: *const c_void,
    keys_and_data: *const KeysAndData,
    pipeline: vk::Pipeline,
    pipeline_info: *const PipelineInfo,
}
#[repr(C)]
struct Handles {
    s_type: vk::StructureType,
    p_next: *const c_void,
    count: u32,
    binaries: *mut Binary,
}
#[repr(C)]
struct BinaryInfo {
    s_type: vk::StructureType,
    p_next: *const c_void,
    count: u32,
    binaries: *const Binary,
}
#[repr(C)]
struct DataInfo {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    binary: Binary,
}
#[repr(C)]
struct ReleaseInfo {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    pipeline: vk::Pipeline,
}
#[repr(C)]
struct Flags2 {
    s_type: vk::StructureType,
    p_next: *const c_void,
    flags: u64,
}

// The descriptor is copied shallowly; all borrowed Vulkan substructures remain
// live for the synchronous key/create calls. Only the top-level pNext changes.
#[derive(Clone, Copy)]
enum Input<'a> {
    Graphics(vk::GraphicsPipelineCreateInfo<'a>),
    Compute(vk::ComputePipelineCreateInfo<'a>),
}

impl Input<'_> {
    fn ptr(&self) -> *mut c_void {
        match self {
            Self::Graphics(info) => ptr::from_ref(info).cast_mut().cast(),
            Self::Compute(info) => ptr::from_ref(info).cast_mut().cast(),
        }
    }

    fn next(&self) -> *const c_void {
        match self {
            Self::Graphics(info) => info.p_next,
            Self::Compute(info) => info.p_next,
        }
    }

    fn flags(&self) -> u64 {
        match self {
            Self::Graphics(info) => u64::from(info.flags.as_raw()),
            Self::Compute(info) => u64::from(info.flags.as_raw()),
        }
    }

    fn create(self, raw: &ash::Device, next: *const c_void)
        -> Result<vk::Pipeline, vk::Result>
    {
        match self {
            Self::Graphics(mut info) => {
                info.p_next = next;
                graphics_libraries::create(raw, vk::PipelineCache::null(), &info)
            }
            Self::Compute(mut info) => {
                info.p_next = next;
                match unsafe { raw.create_compute_pipelines(vk::PipelineCache::null(), core::slice::from_ref(&info), None) } {
                    Ok(mut pipelines) => Ok(pipelines.pop().expect("one Vulkan pipeline")),
                    Err((pipelines, error)) => {
                        for pipeline in pipelines.into_iter().filter(|p| *p != vk::Pipeline::null()) {
                            unsafe { raw.destroy_pipeline(pipeline, None) };
                        }
                        Err(error)
                    }
                }
            }
        }
    }
}

#[repr(C)]
struct ChainHeader {
    s_type: vk::StructureType,
    p_next: *const c_void,
}

// A flags2 node overrides, rather than augments, the original 32-bit flags.
// When it already exists, replace that node in a local copy of the chain.
// Never write through caller-owned pNext memory. All currently used pipeline
// chain prefixes are supported; an unfamiliar prefix is a safe legacy bypass.
enum Prefix {
    Library(vk::GraphicsPipelineLibraryCreateInfoEXT<'static>),
    Links(vk::PipelineLibraryCreateInfoKHR<'static>),
    Feedback(vk::PipelineCreationFeedbackCreateInfo<'static>),
    Rendering(vk::PipelineRenderingCreateInfo<'static>),
}

impl Prefix {
    fn link(&mut self, next: *const c_void) -> *const c_void {
        macro_rules! link { ($node:expr) => {{
            $node.p_next = next;
            ptr::from_ref($node).cast()
        }}; }
        match self {
            Self::Library(node) => link!(node),
            Self::Links(node) => link!(node),
            Self::Feedback(node) => link!(node),
            Self::Rendering(node) => link!(node),
        }
    }
}

struct CaptureChain {
    flags: Flags2,
    prefix: Vec<Prefix>,
}

impl CaptureChain {
    fn new(input: &Input<'_>) -> Result<Self, &'static str> {
        let mut node = input.next();
        let mut flags = input.flags();
        let mut existing = None;
        while !node.is_null() {
            let header = unsafe { &*node.cast::<ChainHeader>() };
            if header.s_type.as_raw() == BASE + 2 {
                return Err("caller-binary-info");
            }
            if header.s_type.as_raw() == FLAGS2_TYPE {
                if existing.is_some() {
                    return Err("duplicate-flags2");
                }
                let original = unsafe { &*node.cast::<Flags2>() };
                flags = original.flags;
                existing = Some((node, original.p_next));
            }
            node = header.p_next;
        }
        if flags & CAPTURE_DATA != 0 {
            return Err("caller-capture-data");
        }
        if flags & FAIL_ON_COMPILE != 0 {
            return Err("fail-on-compile-required");
        }
        let mut prefix = Vec::new();
        let tail = if let Some((target, tail)) = existing {
            let mut node = input.next();
            while node != target {
                let header = unsafe { &*node.cast::<ChainHeader>() };
                // Copy only known layouts. Raw pointees remain borrowed for this call.
                let copy = match header.s_type {
                    vk::StructureType::GRAPHICS_PIPELINE_LIBRARY_CREATE_INFO_EXT =>
                        Prefix::Library(unsafe { *node.cast() }),
                    vk::StructureType::PIPELINE_LIBRARY_CREATE_INFO_KHR =>
                        Prefix::Links(unsafe { *node.cast() }),
                    vk::StructureType::PIPELINE_CREATION_FEEDBACK_CREATE_INFO =>
                        Prefix::Feedback(unsafe { *node.cast() }),
                    vk::StructureType::PIPELINE_RENDERING_CREATE_INFO =>
                        Prefix::Rendering(unsafe { *node.cast() }),
                    _ => return Err("unsupported-flags2-prefix"),
                };
                prefix.push(copy);
                node = header.p_next;
            }
            tail
        } else {
            input.next()
        };
        Ok(Self {
            flags: Flags2 { s_type: vk::StructureType::from_raw(FLAGS2_TYPE), p_next: tail, flags: flags | CAPTURE_DATA },
            prefix,
        })
    }

    fn head(&mut self) -> *const c_void {
        let mut next = ptr::from_ref(&self.flags).cast();
        for node in self.prefix.iter_mut().rev() {
            next = node.link(next);
        }
        next
    }
}

type Create = unsafe extern "system" fn(
    vk::Device,
    *const CreateInfo,
    *const vk::AllocationCallbacks<'_>,
    *mut Handles,
) -> vk::Result;
type Destroy = unsafe extern "system" fn(vk::Device, Binary, *const vk::AllocationCallbacks<'_>);
type GetKey = unsafe extern "system" fn(vk::Device, *const PipelineInfo, *mut Key) -> vk::Result;
type GetData = unsafe extern "system" fn(
    vk::Device,
    *const DataInfo,
    *mut Key,
    *mut usize,
    *mut c_void,
) -> vk::Result;
type Release = unsafe extern "system" fn(
    vk::Device,
    *const ReleaseInfo,
    *const vk::AllocationCallbacks<'_>,
) -> vk::Result;

/// Calls `vkGetPipelineKeyKHR` and restores the callee-saved registers after it.
///
/// NVIDIA 32.0.16.2101 returns from the global key query (null create info) with
/// the low 32 bits of `rdi` zeroed, although the Win64 ABI requires the callee to
/// preserve it. Whether that crashes depends on what rustc keeps in `rdi` at the
/// call site. The two empty asm blocks mark the registers as used on both sides
/// of the call, so this function's prologue saves them and its epilogue restores
/// them for the caller. It must stay `inline(never)`.
#[inline(never)]
unsafe fn call_get_key(
    get_key: GetKey,
    device: vk::Device,
    info: *const PipelineInfo,
    key: *mut Key,
) -> vk::Result {
    macro_rules! clobber_callee_saved {
        () => {
            #[cfg(all(windows, target_arch = "x86_64"))]
            unsafe {
                core::arch::asm!(
                    "",
                    out("rdi") _, out("rsi") _, out("r12") _,
                    out("r13") _, out("r14") _, out("r15") _,
                    options(nomem, nostack, preserves_flags),
                )
            }
        };
    }
    clobber_callee_saved!();
    let result = unsafe { get_key(device, info, key) };
    clobber_callee_saved!();
    result
}

pub(super) struct BinaryCache {
    device: vk::Device,
    create: Create,
    destroy: Destroy,
    get_key: GetKey,
    get_data: GetData,
    release: Release,
    file_scope: String,
    flights: Option<BinaryFlights>,
    rejected: Mutex<HashSet<String>>,
    validation_bypass: bool,
    probe_fault: Option<ProbeFault>,
}

// One map per logical device and global compatibility key. The entry uses
// the entire driver key, and the cache publishes bytes, never a VkPipeline.
#[derive(Default)]
struct BinaryFlights(Mutex<HashMap<String, Weak<Mutex<()>>>>);

impl BinaryFlights {
    fn slot(&self, key: &str) -> Arc<Mutex<()>> {
        let mut slots = self.0.lock();
        if let Some(slot) = slots.get(key).and_then(Weak::upgrade) {
            return slot;
        }
        slots.retain(|_, slot| slot.strong_count() != 0);
        let slot = Arc::new(Mutex::new(()));
        slots.insert(key.into(), Arc::downgrade(&slot));
        slot
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FaultAction {
    Capture,
    Restore,
}

// Faults are available only in a fresh, explicitly tagged probe namespace.
struct ProbeFault {
    action: FaultAction,
    key: String,
    injected: AtomicBool,
}

impl ProbeFault {
    fn configured() -> Option<Self> {
        let spec = std::env::var("DINURDOJK_VK_MONOLITHIC_PROBE_FAULT").ok()?;
        let (action, key) = spec.split_once(':')?;
        let action = match action {
            "capture" => FaultAction::Capture,
            "restore" => FaultAction::Restore,
            _ => return None,
        };
        Some(Self { action, key: key.into(), injected: AtomicBool::new(false) })
    }

    fn take(&self, action: FaultAction, key: &str) -> bool {
        self.action == action && self.key == key && !self.injected.swap(true, Ordering::Relaxed)
    }
}

fn rejection_identity(manifest: &[u8], payloads: &[Vec<u8>]) -> Vec<u8> {
    use core::hash::{Hash, Hasher};
    let mut identity = manifest.to_vec();
    for payload in payloads {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        payload.hash(&mut hash);
        identity.extend_from_slice(&hash.finish().to_le_bytes());
    }
    identity
}

fn hex(bytes: &[u8]) -> String {
    use core::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

// Always release the returned handles, including partial results on errors.
struct OwnedBinaries<'a> {
    api: &'a BinaryCache,
    device: vk::Device,
    handles: Vec<Binary>,
}
impl Drop for OwnedBinaries<'_> {
    fn drop(&mut self) {
        for &handle in &self.handles {
            if handle != 0 {
                unsafe { (self.api.destroy)(self.device, handle, ptr::null()) };
            }
        }
    }
}

impl BinaryCache {
    /// False when a validation layer forces the ordinary cache path.
    pub(super) fn active(&self) -> bool {
        !self.validation_bypass
    }

    pub(super) fn load(shared: &DeviceShared) -> Option<Self> {
        let device = shared.raw.handle();
        macro_rules! load {
            ($name:literal, $ty:ty) => {{
                let Some(f) = (unsafe {
                    shared.instance.raw.get_device_proc_addr(device, $name.as_ptr())
                }) else {
                    eprintln!("[VK BINARY] missing device entry point {:?}", $name);
                    return None;
                };
                // Vulkan proc-address API returns PFN_vkVoidFunction. The
                // named entry point has exactly the registry signature above.
                unsafe { core::mem::transmute::<unsafe extern "system" fn(), $ty>(f) }
            }};
        }
        // A validation-layer run has returned colliding keys for incompatible
        // creation infos. Keep this experiment on the ordinary fallback in
        // that configuration, including explicitly loader-enabled validation.
        let validation_bypass = shared.instance.flags.intersects(
            wgt::InstanceFlags::VALIDATION | wgt::InstanceFlags::GPU_BASED_VALIDATION)
            || ["VK_INSTANCE_LAYERS", "VK_LOADER_LAYERS_ENABLE"].iter().any(|name| {
                std::env::var(name).is_ok_and(|list| list.contains("validation") || list.contains('*'))
            });
        let mut api = Self {
            device,
            create: load!(c"vkCreatePipelineBinariesKHR", Create),
            destroy: load!(c"vkDestroyPipelineBinaryKHR", Destroy),
            get_key: load!(c"vkGetPipelineKeyKHR", GetKey),
            get_data: load!(c"vkGetPipelineBinaryDataKHR", GetData),
            release: load!(c"vkReleaseCapturedPipelineDataKHR", Release),
            file_scope: String::new(),
            flights: (!validation_bypass).then(BinaryFlights::default),
            validation_bypass,
            rejected: Mutex::new(HashSet::new()),
            probe_fault: None,
        };
        let mut global = Key::new();
        let result = unsafe { call_get_key(api.get_key, device, ptr::null(), &mut global) };
        if result != vk::Result::SUCCESS {
            eprintln!("[VK BINARY] global key query failed: {result:?}");
            return None;
        }
        let Some(bytes) = global.data() else {
            eprintln!("[VK BINARY] invalid global key size={}", global.size);
            return None;
        };
        let global = hex(bytes);
        eprintln!("[VK BINARY] global_key={global}");
        // An isolated benchmark can start with empty manifest and part
        // names while still using the normal directory, blobs and budget.
        api.file_scope = match std::env::var("DINURDOJK_VK_MONOLITHIC_PROBE_TAG") {
            Ok(tag) if tag.len() == 16 && tag.bytes().all(|b| b.is_ascii_hexdigit()) => {
                eprintln!("[VK MONOLITHIC BINARY] probe_tag={tag}");
                if api.flights.is_some() {
                    api.probe_fault = ProbeFault::configured();
                }
                format!("{global}-probe-{tag}")
            }
            _ => global,
        };
        eprintln!("[VK BINARY SINGLE FLIGHT] enabled={} validation_bypass={validation_bypass}", api.flights.is_some());
        Some(api)
    }

    fn part_name(&self, owner: Option<u64>, key: &Key) -> Option<String> {
        Some(pipeline_disk_cache::owned_name(owner, &format!(
            "native-part-v1-{}-{}.bin",
            self.file_scope,
            hex(key.data()?)
        )))
    }

    fn handles<'a>(
        &'a self,
        device: vk::Device,
        info: &CreateInfo,
        expected: Option<usize>,
    ) -> Option<OwnedBinaries<'a>> {
        let mut out = Handles {
            s_type: vk::StructureType::from_raw(BASE + 9),
            p_next: ptr::null(),
            count: 0,
            binaries: ptr::null_mut(),
        };
        // For restoration the count is known; capture queries it first.
        if let Some(count) = expected {
            out.count = count as u32;
        } else if unsafe { (self.create)(device, info, ptr::null(), &mut out) }
            != vk::Result::SUCCESS
        {
            return None;
        }
        let count = out.count as usize;
        if count == 0 || count > MAX_PARTS {
            return None;
        }
        let mut owned = OwnedBinaries {
            api: self,
            device,
            handles: vec![0; count],
        };
        out.binaries = owned.handles.as_mut_ptr();
        let result = unsafe { (self.create)(device, info, ptr::null(), &mut out) };
        if result != vk::Result::SUCCESS
            || out.count as usize != count
            || owned.handles.contains(&0)
        {
            eprintln!(
                "[VK BINARY] create binaries failed: {result:?} count={}/{}",
                out.count, count
            );
            return None;
        }
        Some(owned)
    }

    fn read_parts(&self, owner: Option<u64>, manifest: &[u8]) -> Option<(Vec<Key>, Vec<Vec<u8>>)> {
        // Ordered list of length-prefixed driver binary keys. The complete
        // pipeline key selects the manifest; the global key namespaces every part.
        let mut rest = manifest;
        let count = *rest.first()? as usize;
        rest = &rest[1..];
        if count == 0 || count > MAX_PARTS {
            return None;
        }
        let mut keys = Vec::with_capacity(count);
        let mut payloads = Vec::with_capacity(count);
        let mut total = 0usize;
        for _ in 0..count {
            let len = *rest.first()? as usize;
            rest = &rest[1..];
            let key = Key::from_bytes(rest.get(..len)?)?;
            rest = rest.get(len..)?;
            // Old caches put every part under its fragment. Large parts may
            // now be shared across owners within the same driver namespace.
            let read = |scope| pipeline_disk_cache::read_binary_bounded(
                &self.part_name(scope, &key)?, MAX_BYTES - total);
            let data = read(owner).or_else(|| {
                owner?;
                read(None).filter(|bytes| pipeline_disk_cache::should_chunk(bytes.len()))
            })?;
            total = total.checked_add(data.len())?;
            if data.is_empty() || total > MAX_BYTES {
                return None;
            }
            keys.push(key);
            payloads.push(data);
        }
        if !rest.is_empty() {
            return None;
        }
        Some((keys, payloads))
    }

    fn restore(
        &self,
        raw: &ash::Device,
        info: Input<'_>,
        keys: &[Key],
        payloads: &mut [Vec<u8>],
    ) -> Result<vk::Pipeline, Option<vk::Result>> {
        let data: Vec<_> = payloads
            .iter_mut()
            .map(|p| Data {
                size: p.len(),
                data: p.as_mut_ptr().cast(),
            })
            .collect();
        let pairs = KeysAndData {
            count: keys.len() as u32,
            keys: keys.as_ptr(),
            data: data.as_ptr(),
        };
        let create_info = CreateInfo {
            s_type: vk::StructureType::from_raw(BASE + 1),
            p_next: ptr::null(),
            keys_and_data: &pairs,
            pipeline: vk::Pipeline::null(),
            pipeline_info: ptr::null(),
        };
        let reconstruct = super::pipeline_cache_progress::ShaderProfile::new("vk.restore_handles");
        let handles = self.handles(raw.handle(), &create_info, Some(keys.len())).ok_or(None)?;
        drop(reconstruct);
        let binaries = BinaryInfo {
            s_type: vk::StructureType::from_raw(BASE + 2),
            p_next: info.next(),
            count: handles.handles.len() as u32,
            binaries: handles.handles.as_ptr(),
        };
        let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.restore_driver_create");
        match info.create(raw, ptr::from_ref(&binaries).cast()) {
            Ok(pipeline) => Ok(pipeline),
            Err(error) => {
                eprintln!("[VK BINARY] restore pipeline failed: {error:?}");
                Err(Some(error))
            }
        }
    }

    fn save(
        &self,
        raw: &ash::Device,
        pipeline: vk::Pipeline,
        owner: Option<u64>,
        manifest_name: &str,
    ) -> Option<(usize, usize)> {
        let info = CreateInfo {
            s_type: vk::StructureType::from_raw(BASE + 1),
            p_next: ptr::null(),
            keys_and_data: ptr::null(),
            pipeline,
            pipeline_info: ptr::null(),
        };
        let extraction = super::pipeline_cache_progress::ShaderProfile::new("vk.binary_extract");
        let handles = self.handles(raw.handle(), &info, None)?;
        let mut parts = Vec::with_capacity(handles.handles.len());
        let mut total = 0usize;
        for &binary in &handles.handles {
            let data_info = DataInfo {
                s_type: vk::StructureType::from_raw(BASE + 6),
                p_next: ptr::null_mut(),
                binary,
            };
            let mut key = Key::new();
            let mut size = 0usize;
            if unsafe {
                (self.get_data)(
                    raw.handle(),
                    &data_info,
                    &mut key,
                    &mut size,
                    ptr::null_mut(),
                )
            } != vk::Result::SUCCESS
                || size == 0
                || size > MAX_BYTES - total
            {
                return None;
            }
            let mut bytes = Vec::new();
            bytes.try_reserve_exact(size).ok()?;
            bytes.resize(size, 0);
            if unsafe {
                (self.get_data)(
                    raw.handle(),
                    &data_info,
                    &mut key,
                    &mut size,
                    bytes.as_mut_ptr().cast(),
                )
            } != vk::Result::SUCCESS
                || size == 0
                || size > bytes.len()
            {
                return None;
            }
            bytes.truncate(size);
            key.data()?;
            total += size;
            parts.push((key, bytes));
        }
        drop(extraction);
        let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.binary_persist_parts");
        // Publish all components before their manifest. If normal LRU
        // eviction removes a component independently, restoration is a miss.
        let mut manifest = vec![parts.len() as u8];
        for (key, data) in &parts {
            let key_bytes = key.data()?;
            manifest.push(key_bytes.len() as u8);
            manifest.extend_from_slice(key_bytes);
            // The driver binary key identifies the part independently of the
            // pipeline. Keep small parts local for prompt fragment retirement.
            // Shared keys are subject to normal age/budget eviction.
            let part_owner = owner.filter(|_| !pipeline_disk_cache::should_chunk(data.len()));
            pipeline_disk_cache::write_binary(&self.part_name(part_owner, key)?, data).ok()?;
        }
        pipeline_disk_cache::write_binary(manifest_name, &manifest).ok()?;
        Some((parts.len(), total))
    }

    pub(super) fn create_graphics_outcome(
        &self,
        raw: &ash::Device,
        info: &vk::GraphicsPipelineCreateInfo<'_>,
        progress: Progress,
        request: u64,
        spv: Option<u64>,
        scope: Scope,
        explicit_cache: bool,
    ) -> Outcome {
        if scope == Scope::Compute {
            return Outcome::ineligible("wrong-scope");
        }
        self.create_native(raw, Input::Graphics(*info), progress, request, spv, scope, explicit_cache)
    }

    pub(super) fn create_compute(
        &self,
        raw: &ash::Device,
        info: &vk::ComputePipelineCreateInfo<'_>,
        progress: Progress,
        request: u64,
        spv: Option<u64>,
        explicit_cache: bool,
    ) -> Outcome {
        self.create_native(raw, Input::Compute(*info), progress, request, spv, Scope::Compute, explicit_cache)
    }

    fn create_native(
        &self,
        raw: &ash::Device,
        info: Input<'_>,
        progress: Progress,
        request: u64,
        spv: Option<u64>,
        scope: Scope,
        explicit_cache: bool,
    ) -> Outcome {
        let (tag, namespace) = scope.names();
        let log = trace();
        let ineligible = |reason| {
            if trace() {
                eprintln!("[{tag}] request={request} spv={spv:?} action=ineligible reason={reason}");
            }
            Outcome::ineligible(reason)
        };
        if raw.handle() != self.device {
            return ineligible("wrong-logical-device");
        }
        if explicit_cache {
            return ineligible("explicit-cache");
        }
        if self.validation_bypass {
            return ineligible("validation-layer-key-collision");
        }
        if !pipeline_disk_cache::binary_directory_available() {
            return ineligible("cache-directory");
        }
        let mut capture = match CaptureChain::new(&info) {
            Ok(chain) => chain,
            Err(reason) => return ineligible(reason),
        };
        let lookup = progress.begin("Checking native Vulkan binaries");
        let mut key = Key::new();
        let query = PipelineInfo {
            s_type: vk::StructureType::from_raw(BASE + 7),
            p_next: info.ptr(),
        };
        let key_profile = super::pipeline_cache_progress::ShaderProfile::new("vk.native_driver_key");
        let key_result = unsafe { call_get_key(self.get_key, raw.handle(), &query, &mut key) };
        drop(key_profile);
        if key_result != vk::Result::SUCCESS {
            progress.end(lookup, Operation::Lookup);
            return ineligible("driver-key-failed");
        }
        let Some(key_bytes) = key.data() else {
            progress.end(lookup, Operation::Lookup);
            return ineligible("invalid-driver-key");
        };
        let key_hex = hex(key_bytes);
        let file = format!("{namespace}-{}-{key_hex}.bin", self.file_scope);
        // `spv` is the fragment shader only for the scopes that contain one.
        let owner = spv.filter(|_| matches!(scope, Scope::Fragment | Scope::Monolithic | Scope::Graphics));
        let name = pipeline_disk_cache::owned_name(owner, &file);
        // Per logical device and complete manifest identity, never a raw pipeline handle.
        let slot = self.flights.as_ref().map(|flights| flights.slot(&name));
        let _guard = slot.as_ref().map(|slot| {
            if let Some(guard) = slot.try_lock() {
                return guard;
            }
            let waiting = Instant::now();
            let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.native_single_flight_wait");
            let guard = slot.lock();
            if log {
                eprintln!("[VK BINARY SINGLE FLIGHT] request={request} key={key_hex} waited_ms={:.3}",
                    waiting.elapsed().as_secs_f64() * 1000.0);
            }
            guard
        });
        if self.rejected.lock().contains(&name) {
            progress.end(lookup, Operation::Lookup);
            if log { eprintln!("[{tag}] request={request} key={key_hex} action=rejected-bypass"); }
            return Outcome { restore: RestoreStatus::Rejected, result: NativeResult::RejectedFallback };
        }
        let reads = super::pipeline_cache_progress::ShaderProfile::new("vk.native_manifest_and_parts");
        let stored = pipeline_disk_cache::read_binary_bounded(&name, MAX_MANIFEST_BYTES)
            .and_then(|manifest| {
                let (keys, payloads) = self.read_parts(owner, &manifest)?;
                Some((manifest, keys, payloads))
            });
        drop(reads);
        // Markers are ordinary bounded, checksummed, evictable cache entries.
        // Do not quarantine a missing/corrupt part, a fault injection, or a
        // transient error. Key the record by representation + driver keys;
        // verify the original ordered manifest and the data fingerprints.
        let marker = self.probe_fault.is_none()
            .then(|| pipeline_disk_cache::owned_name(owner, &format!("rejected-v1-{file}")));
        if let (Some(marker), Some((manifest, _, payloads))) = (&marker, &stored) {
            let max = MAX_MANIFEST_BYTES + MAX_PARTS * 8;
            // Avoid an extra full binary hash on ordinary warm restores.
            if pipeline_disk_cache::read_binary_bounded(marker, max)
                .is_some_and(|old| old == rejection_identity(manifest, payloads)) {
                progress.end(lookup, Operation::Lookup);
                if log { eprintln!("[{tag}] request={request} key={key_hex} action=rejected-bypass source=persistent"); }
                return Outcome { restore: RestoreStatus::Rejected, result: NativeResult::RejectedFallback };
            }
        }
        progress.end(lookup, Operation::Lookup);
        let mut restore = RestoreStatus::Miss;
        if let Some((manifest, keys, mut payloads)) = stored {
            let bytes: usize = payloads.iter().map(Vec::len).sum();
            let start = Instant::now();
            let restoring = progress.begin("Restoring native Vulkan pipeline binary");
            let restored = if self.probe_fault.as_ref().is_some_and(|fault| fault.take(FaultAction::Restore, &key_hex)) {
                eprintln!("[VK BINARY PROBE FAULT] request={request} key={key_hex} action=restore");
                Err(None)
            } else {
                self.restore(raw, info, &keys, &mut payloads)
            };
            if log {
                eprintln!("[{tag}] request={request} spv={spv:?} key={key_hex} action=restore success={} parts={} bytes={bytes} driver_ms={:.3} error={:?}", restored.is_ok(), keys.len(), start.elapsed().as_secs_f64() * 1000.0, restored.as_ref().err());
            }
            let error = match restored {
                Ok(pipeline) => {
                    progress.end(restoring, Operation::DiskHit);
                    return Outcome { restore: RestoreStatus::Hit, result: NativeResult::RestoreHit(pipeline) };
                }
                Err(error) => error,
            };
            progress.end(restoring, Operation::Lookup);
            restore = RestoreStatus::Rejected;
            // Avoid repeated rejected restores/recaptures on this device; the
            // caller falls back to the ordinary path. Do not delete shared
            // parts or invalidate other devices' manifests.
            if error == Some(vk::Result::PIPELINE_COMPILE_REQUIRED) && self.probe_fault.is_none() {
                if let Some(marker) = marker {
                    let identity = rejection_identity(&manifest, &payloads);
                    let saved = pipeline_disk_cache::write_binary(&marker, &identity).is_ok();
                    if log || !saved {
                        eprintln!("[{tag}] request={request} key={key_hex} action=quarantine saved={saved} reason=PIPELINE_COMPILE_REQUIRED");
                    }
                }
            }
            let mut rejected = self.rejected.lock();
            if rejected.len() < MAX_REJECTED_KEYS { rejected.insert(name); }
            return Outcome { restore, result: NativeResult::RejectedFallback };
        }
        let start = Instant::now();
        let building = progress.begin("Creating Vulkan pipeline for binary capture");
        let built = if self.probe_fault.as_ref().is_some_and(|fault| fault.take(FaultAction::Capture, &key_hex)) {
            std::thread::sleep(std::time::Duration::from_millis(50));
            eprintln!("[VK BINARY PROBE FAULT] request={request} key={key_hex} action=capture");
            Err(vk::Result::ERROR_UNKNOWN)
        } else {
            let _profile = super::pipeline_cache_progress::ShaderProfile::new("vk.capture_driver_create");
            info.create(raw, capture.head())
        };
        if log {
            eprintln!("[{tag}] request={request} spv={spv:?} key={key_hex} action=capture success={} driver_ms={:.3}", built.is_ok(), start.elapsed().as_secs_f64() * 1000.0);
        }
        let pipeline = match built {
            Ok(pipeline) => {
                progress.end(building, Operation::DiskMiss);
                pipeline
            }
            Err(error) => {
                progress.end(building, Operation::Build);
                eprintln!("[VK BINARY] capture failed: {error:?}; using existing cache");
                return Outcome { restore, result: NativeResult::CaptureFailed(error) };
            }
        };
        let saving = progress.begin("Saving native Vulkan pipeline binary");
        let start = Instant::now();
        let saved = self.save(raw, pipeline, owner, &name);
        let release = ReleaseInfo {
            s_type: vk::StructureType::from_raw(BASE + 5),
            p_next: ptr::null_mut(),
            pipeline,
        };
        // Never throw away a usable VkPipeline because capture persistence or
        // release reporting failed. Temporary binary handles were already dropped.
        let release_profile = super::pipeline_cache_progress::ShaderProfile::new("vk.release_captured");
        let released = unsafe { (self.release)(raw.handle(), &release, ptr::null()) };
        drop(release_profile);
        if log || saved.is_none() || released != vk::Result::SUCCESS {
            eprintln!("[{tag}] request={request} spv={spv:?} key={key_hex} action=save result={saved:?} release={released:?} ms={:.3}", start.elapsed().as_secs_f64() * 1000.0);
        }
        progress.end(saving, if saved.is_some() { Operation::Saved } else { Operation::SaveFailed });
        Outcome { restore, result: NativeResult::Captured { pipeline, saved: saved.is_some(), released: released == vk::Result::SUCCESS } }
    }
}
