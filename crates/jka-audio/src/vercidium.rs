//! Vercidium 1.11.3 3D C ABI. The proprietary SDK is supplied by the user.
//! Its world and handles live on one simulation thread. The OpenAL worker
//! exchanges positions and copied effect parameters with that thread.

use crate::{
    eal::{authored::RoomPreset, EalMap},
    eal_native::{EchoFrame, EchoVoice, SceneFrame, FRAMES, MAX_SOURCES},
    EchoGeometryInput,
};
use jka_assets::bsp::{AcousticMesh, ACOUSTIC_SKY};
use jka_echofield::reverb::{base_slots, ReverbSlot};
use std::{
    collections::VecDeque,
    ffi::c_void,
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{FreeLibrary, HMODULE},
    System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
    },
};

const ROOMS: usize = 4;
const LISTENER_SLOT: usize = ROOMS - 1;
const MAX_RETIRED: usize = MAX_SOURCES * 2;
const TICKS_PER_SECOND: u64 = 20;
const OK: i32 = 0;
const UNCHANGED: i32 = 19;
const IN_USE: i32 = 5;
const PENDING_REMOVAL: i32 = 22;
const NOT_FOUND: i32 = 20;

type Handle = *mut c_void;

// Latched at world creation. Steam already uses the reference table, so its
// serialized scene and path bake are unchanged by this comparison switch.

static VIEWER_ENABLED: AtomicBool = AtomicBool::new(false);

fn sdk_directory(viewer: bool) -> Result<PathBuf, String> {
    let dependencies = std::env::current_exe()
        .map_err(|error| error.to_string())?
        .with_file_name("DinurdoJK")
        .join("dependencies");
    Ok(if viewer { dependencies.join("vercidium-dev") } else { dependencies })
}

pub(crate) fn check_viewer_files() -> Result<(), String> {
    let directory = sdk_directory(true)?;
    for file in ["vaudionative.dll", "vaudio-debug-window.exe", "glfw3.dll"] {
        if !directory.join(file).is_file() {
            return Err(format!("missing {file} in {}. Stage the dev SDK with build.ps1 -VercidiumViewer.", directory.display()));
        }
    }
    Ok(())
}

pub(crate) fn set_viewer(enabled: bool) -> Result<(), String> {
    if enabled {
        check_viewer_files()?;
    }
    VIEWER_ENABLED.store(enabled, Ordering::Relaxed);
    Ok(())
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vector {
    x: f32,
    y: f32,
    z: f32,
}

impl Vector {
    fn jka([x, y, z]: [f32; 3]) -> Self {
        let meters = 1.0 / crate::steam_audio::JKA_UNITS_PER_METER;
        // Reflect the right-handed JKA axes into the SDK's default Y-up
        // space. Outward BSP brush faces become clockwise in SDK coordinates.
        Self {
            x: -y * meters,
            y: z * meters,
            z: x * meters,
        }
    }

    fn xyz(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    fn from_xyz([x, y, z]: [f32; 3]) -> Self {
        Self { x, y, z }
    }
}

#[repr(C)]
struct LowPass {
    gain_lf: f32,
    gain_hf: f32,
}

#[repr(C)]
struct EaxReverb {
    outside_percent: f32,
    returned_percent: f32,
    material_absorption_lf: f32,
    material_absorption_hf: f32,
    material_roughness: f32,
    relative_emitters: *const Handle,
    relative_directions: *const Vector,
    relative_gains: *const f32,
    relative_count: i32,
    relative_capacity: i32,
    reflections_delay: f32,
    density: f32,
    diffusion: f32,
    gain_lf: f32,
    gain_hf: f32,
    gain: f32,
    decay_time: f32,
    decay_lf_ratio: f32,
    decay_hf_ratio: f32,
    reflections_gain: f32,
    late_gain: f32,
    late_delay: f32,
    echo_time: f32,
    echo_depth: f32,
    modulation_time: f32,
    modulation_depth: f32,
    air_absorption_gain_hf: f32,
    hf_reference: f32,
    lf_reference: f32,
    room_rolloff: f32,
    decay_hf_limit: i32,
}

const _: [(); 144] = [(); std::mem::size_of::<EaxReverb>()];

struct Library(HMODULE);

impl Library {
    fn open(viewer: bool) -> Result<Self, String> {
        let path = sdk_directory(viewer)?.join("vaudionative.dll");
        let wide: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let handle = unsafe {
            LoadLibraryExW(
                wide.as_ptr(),
                ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
            )
        };
        if handle.is_null() {
            return Err(format!(
                "cannot load {} ({})",
                path.display(),
                std::io::Error::last_os_error()
            ));
        }
        Ok(Self(handle))
    }
}

impl Drop for Library {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0) };
    }
}

macro_rules! api {
    ($($field:ident : $signature:ty = $symbol:literal),+ $(,)?) => {
        struct Api {
            $($field: $signature,)+
            _library: Library,
        }

        impl Api {
            fn load(viewer: bool) -> Result<Self, String> {
                let library = Library::open(viewer)?;
                // This export exists in the 3D SDK only. Verify precision and
                // version before passing any geometry or dereferencing EAX.
                if unsafe { GetProcAddress(library.0, c"vaCapsulePrimitiveGetTransform".as_ptr().cast()) }.is_none() {
                    return Err("expected the native 3D Vercidium SDK".into());
                }
                let api = Self {
                    $($field: {
                        let address = unsafe { GetProcAddress(library.0, concat!($symbol, "\0").as_ptr()) }
                            .ok_or(concat!("missing Vercidium export ", $symbol))?;
                        unsafe {
                            std::mem::transmute::<unsafe extern "system" fn() -> isize, $signature>(address)
                        }
                    },)+
                    _library: library,
                };
                let (mut major, mut minor, mut patch) = (0, 0, 0);
                unsafe { (api.version)(&mut major, &mut minor, &mut patch) };
                if (major, minor, patch) != (1, 11, 3) || unsafe { (api.float_size)() } != 4 {
                    return Err(format!("expected Vercidium 3D single-precision SDK 1.11.3, found {major}.{minor}.{patch}"));
                }
                Ok(api)
            }
        }
    }
}

api! {
    version: unsafe extern "C" fn(*mut i32, *mut i32, *mut i32) = "vaGetVersion",
    float_size: unsafe extern "C" fn() -> i32 = "vaGetFloatSize",
    world_create: unsafe extern "C" fn() -> Handle = "vaWorldCreate",
    world_destroy: unsafe extern "C" fn(Handle) -> i32 = "vaWorldDestroy",
    world_update: unsafe extern "C" fn(Handle) -> i32 = "vaWorldUpdate",
    world_wait: unsafe extern "C" fn(Handle) -> i32 = "vaWorldWait",
    world_rendering: unsafe extern "C" fn(Handle, bool) -> i32 = "vaWorldSetRenderingEnabled",
    world_camera_position: unsafe extern "C" fn(Handle, Vector) -> i32 = "vaWorldSetCameraPosition",
    world_render_primitives: unsafe extern "C" fn(Handle, bool) -> i32 = "vaWorldSetShouldRenderPrimitives",
    world_render_rays: unsafe extern "C" fn(Handle, bool) -> i32 = "vaWorldSetShouldRenderRays",
    world_shutdown: unsafe extern "C" fn(Handle, bool) -> i32 = "vaWorldSetPendingShutdown",
    world_min: unsafe extern "C" fn(Handle, Vector) -> i32 = "vaWorldSetPosition",
    world_max: unsafe extern "C" fn(Handle, Vector) -> i32 = "vaWorldSetMaximumBounds",
    get_world_min: unsafe extern "C" fn(Handle) -> Vector = "vaWorldGetPosition",
    get_world_max: unsafe extern "C" fn(Handle) -> Vector = "vaWorldGetMaximumBounds",
    world_set_groups: unsafe extern "C" fn(Handle, i32) -> i32 = "vaWorldSetMaximumGroupedEAXCount",
    world_bounds_absorb: unsafe extern "C" fn(Handle, bool) -> i32 = "vaWorldSetOcclusionRaysLoseEnergyFromWorldBounds",
    world_groups: unsafe extern "C" fn(Handle) -> *const *const EaxReverb = "vaWorldGetGroupedEAX",
    world_group_count: unsafe extern "C" fn(Handle) -> i32 = "vaWorldGetGroupedEAXCount",
    add_primitive: unsafe extern "C" fn(Handle, Handle) -> i32 = "vaWorldAddPrimitive_",
    remove_primitive: unsafe extern "C" fn(Handle, Handle) -> i32 = "vaWorldRemovePrimitive_",
    mesh_create: unsafe extern "C" fn(i32, *const Vector, i32, Vector, Vector, *const [f32; 16], *mut Handle) -> i32 = "vaMeshPrimitiveCreate",
    mesh_destroy: unsafe extern "C" fn(Handle) -> i32 = "vaMeshPrimitiveDestroy",
    mesh_flat: unsafe extern "C" fn(Handle, bool) -> i32 = "vaMeshPrimitiveSetUseFlatTransmission",
    mesh_transform: unsafe extern "C" fn(Handle, *const [f32; 16]) -> i32 = "vaMeshPrimitiveSetTransform",
    add_emitter: unsafe extern "C" fn(Handle, Handle) -> i32 = "vaWorldAddEmitter",
    remove_emitter: unsafe extern "C" fn(Handle, Handle) -> i32 = "vaWorldRemoveEmitter",
    emitter_create: unsafe extern "C" fn() -> Handle = "vaEmitterCreate",
    emitter_destroy: unsafe extern "C" fn(Handle) -> i32 = "vaEmitterDestroy",
    emitter_position: unsafe extern "C" fn(Handle, Vector) -> i32 = "vaEmitterSetPosition",
    emitter_name: unsafe extern "C" fn(Handle, *const std::ffi::c_char) -> i32 = "vaEmitterSetName",
    emitter_trail_color: unsafe extern "C" fn(Handle, Color) -> i32 = "vaEmitterSetTrailColor",
    emitter_occlusion_color: unsafe extern "C" fn(Handle, Color) -> i32 = "vaEmitterSetOcclusionColor",
    emitter_permeation_color: unsafe extern "C" fn(Handle, Color) -> i32 = "vaEmitterSetPermeationColor",
    emitter_reverb_rays: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetReverbRayCount",
    emitter_reverb_bounces: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetReverbBounceCount",
    emitter_occlusion_rays: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetOcclusionRayCount",
    emitter_occlusion_bounces: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetOcclusionBounceCount",
    emitter_permeation_rays: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetPermeationRayCount",
    emitter_permeation_bounces: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetPermeationBounceCount",
    emitter_ambient_occlusion: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetAmbientOcclusionRayCount",
    emitter_ambient_permeation: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetAmbientPermeationRayCount",
    emitter_set_grouped: unsafe extern "C" fn(Handle, bool) -> i32 = "vaEmitterSetAffectsGroupedEAX",
    emitter_relative: unsafe extern "C" fn(Handle, bool) -> i32 = "vaEmitterSetHasRelativeReverb",
    emitter_keep_tail: unsafe extern "C" fn(Handle, bool) -> i32 = "vaEmitterSetKeepReverbTailAlive",
    emitter_eax: unsafe extern "C" fn(Handle) -> *const EaxReverb = "vaEmitterGetEAX",
    emitter_group: unsafe extern "C" fn(Handle) -> i32 = "vaEmitterGetGroupedEAXIndex",
    add_target: unsafe extern "C" fn(Handle, Handle) -> i32 = "vaEmitterAddTarget",
    remove_target: unsafe extern "C" fn(Handle, Handle) -> i32 = "vaEmitterRemoveTarget",
    target_filter: unsafe extern "C" fn(Handle, Handle, *mut *const LowPass) -> i32 = "vaEmitterGetTargetFilter",
    reverb_gain: unsafe extern "C" fn(*const EaxReverb, Handle) -> *const f32 = "vaEAXReverbGetRelativeGain",
    reverb_direction: unsafe extern "C" fn(*const EaxReverb, Handle) -> *const Vector = "vaEAXReverbGetRelativeDirection",
    rays_cast: unsafe extern "C" fn(Handle) -> i32 = "vaWorldGetRaysCastThisFrame",
    raytracing_time: unsafe extern "C" fn(Handle) -> f64 = "vaWorldGetRaytracingTime",
    main_thread_time: unsafe extern "C" fn(Handle) -> f64 = "vaWorldGetMainThreadTime",
    emitter_count: unsafe extern "C" fn(Handle) -> i32 = "vaWorldGetEmitterCount",
    has_raytraced_target: unsafe extern "C" fn(Handle, Handle) -> i32 = "vaEmitterHasRaytracedTarget",
    emitter_vis_rays: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetVisualisationRayCount",
    emitter_vis_bounces: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetVisualisationBounceCount",
    emitter_vis_interval: unsafe extern "C" fn(Handle, i32) -> i32 = "vaEmitterSetVisualisationUpdateFrequency",
    emitter_vis_clear_seed: unsafe extern "C" fn(Handle) -> i32 = "vaEmitterClearVisualisationSeed",
    emitter_vis_callback: unsafe extern "C" fn(Handle, Option<VisualisationCallback>) -> i32 = "vaEmitterSetVisualisationCallback",
    world_log: unsafe extern "C" fn(Handle, Option<LogCallback>) -> i32 = "vaWorldSetLogCallback",
    emitter_log: unsafe extern "C" fn(Handle, Option<LogCallback>) -> i32 = "vaEmitterSetLogCallback",
    emitter_log_error: unsafe extern "C" fn(Handle, Option<LogCallback>) -> i32 = "vaEmitterSetLogErrorCallback",
    emitter_within_world: unsafe extern "C" fn(Handle) -> bool = "vaEmitterGetWithinWorldBounds",
    emitter_initialising: unsafe extern "C" fn(Handle) -> bool = "vaEmitterGetInitialising",
    emitter_suspended: unsafe extern "C" fn(Handle) -> bool = "vaEmitterGetSuspended",
    emitter_get_position: unsafe extern "C" fn(Handle) -> Vector = "vaEmitterGetPosition",
    emitter_trails: unsafe extern "C" fn(Handle) -> i32 = "vaEmitterGetTrailCount",
    emitter_trail_bounces: unsafe extern "C" fn(Handle) -> i32 = "vaEmitterGetTrailBounceCount",
    emitter_trail_refresh: unsafe extern "C" fn(Handle) -> i32 = "vaEmitterGetTrailRefreshCount",
    emitter_occlusion_cap: unsafe extern "C" fn(Handle) -> f32 = "vaEmitterGetOcclusionEnergyCap",
    emitter_permeation_cap: unsafe extern "C" fn(Handle) -> f32 = "vaEmitterGetPermeationEnergyCap",
    material_flat_lf: unsafe extern "C" fn(Handle, i32, *mut f32) -> i32 = "vaWorldGetMaterialFlatTransmissionLF",
    material_flat_hf: unsafe extern "C" fn(Handle, i32, *mut f32) -> i32 = "vaWorldGetMaterialFlatTransmissionHF",
    set_material_flat_lf: unsafe extern "C" fn(Handle, i32, f32) -> i32 = "vaWorldSetMaterialFlatTransmissionLF",
    set_material_flat_hf: unsafe extern "C" fn(Handle, i32, f32) -> i32 = "vaWorldSetMaterialFlatTransmissionHF",
    emitter_reset_trails: unsafe extern "C" fn(Handle) -> i32 = "vaEmitterResetTrails",
    emitter_set_occlusion_cap: unsafe extern "C" fn(Handle, f32) -> i32 = "vaEmitterSetOcclusionEnergyCap",
    emitter_set_permeation_cap: unsafe extern "C" fn(Handle, f32) -> i32 = "vaEmitterSetPermeationEnergyCap",
    material_depth_lf: unsafe extern "C" fn(Handle, i32, *mut f32) -> i32 = "vaWorldGetMaterialTransmissionLF",
    material_depth_hf: unsafe extern "C" fn(Handle, i32, *mut f32) -> i32 = "vaWorldGetMaterialTransmissionHF",
    preparation_time: unsafe extern "C" fn(Handle) -> f64 = "vaWorldGetPreparationTime",
    analysis_time: unsafe extern "C" fn(Handle) -> f64 = "vaWorldGetAnalysisTime",
    latency: unsafe extern "C" fn(Handle) -> f64 = "vaWorldGetLatency",
}

/// `VAColor` is four packed byte channels, passed by value.
#[repr(C)]
struct Color {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

/// `VAWorldLogCallback` / `VAEmitterLogCallback`: (world or emitter, message).
type LogCallback = unsafe extern "C" fn(Handle, *const std::ffi::c_char);

/// `VAMaterialType` names, by ID.
const MATERIAL_NAMES: [&str; NATIVE_MATERIAL_COUNT] = [
    "air", "brick", "cloth", "concrete", "polished concrete", "dirt", "glass", "grass", "gravel",
    "gyprock", "ice", "leaf", "marble", "metal", "mud", "rock", "sand", "snow", "tile", "tree",
    "water", "indoor wood", "outdoor wood",
];

const LOG_LINES: usize = 24;
/// Latest SDK log messages (world and emitters; may arrive on its threads).
static LOG: Mutex<std::collections::VecDeque<(String, u32)>> = Mutex::new(std::collections::VecDeque::new());

fn push_log(kind: &str, message: *const std::ffi::c_char) {
    if message.is_null() {
        return;
    }
    let text = unsafe { std::ffi::CStr::from_ptr(message) }.to_string_lossy();
    let line = format!("{kind}{}", text.trim());
    let mut log = LOG.lock().unwrap_or_else(|err| err.into_inner());
    match log.back_mut() {
        Some((last, count)) if *last == line => *count += 1,
        _ => {
            eprintln!("VERCIDIUM {line}");
            if log.len() == LOG_LINES {
                log.pop_front();
            }
            log.push_back((line, 1));
        }
    }
}

unsafe extern "C" fn on_world_log(_: Handle, message: *const std::ffi::c_char) {
    push_log("world: ", message);
}
unsafe extern "C" fn on_emitter_log(_: Handle, message: *const std::ffi::c_char) {
    push_log("emitter: ", message);
}
unsafe extern "C" fn on_emitter_error(_: Handle, message: *const std::ffi::c_char) {
    push_log("emitter error: ", message);
}

/// `VAVisualisationData`: one bounce of one visualisation ray.
#[repr(C)]
#[derive(Clone, Copy)]
struct VisualisationData {
    position: Vector,
    normal: Vector,
}

/// `VAEmitterVisualisationCallback`. The array is valid only during the call.
type VisualisationCallback = unsafe extern "C" fn(Handle, *const VisualisationData, i32);

const VA_TRUE: i32 = 24;
// Ray budgets (rays, bounces), shared by the emitter setup and the debug view.
// Vercidium's 3D C example listener budgets. The smaller prototype budgets
// returned zero direct and grouped reverb gain at the mp/ffa3 corner repro.
const LISTENER_OCCLUSION: (i32, i32) = (512, 8);
const LISTENER_PERMEATION: (i32, i32) = (128, 3);
fn source_reverb() -> (i32, i32) { crate::eal_worker::vercidium_source_reverb() }
fn listener_reverb() -> (i32, i32) { crate::eal_worker::vercidium_listener_reverb() }
// Use the multi-bounce SDK preview settings and display the hits
// independently because the callback carries no ray IDs.
const LISTENER_VIS: (i32, i32) = (32, 6);
const SOURCE_VIS: (i32, i32) = (8, 4);
const VIS_MAX_BOUNCES: usize = 4096;
const VIS_INTERVAL_MS: i32 = 100;
const VIS_HISTORY_TIME: Duration = Duration::from_secs(1);
const VIS_LISTENER_HISTORY: usize = 1024;
const VIS_SOURCE_HISTORY: usize = 256;
const VIS_RESET_DISTANCE2: f32 = 256.0 * 256.0;

type VisualHit = ([f32; 3], [f32; 3]);
struct VisualBatch {
    time: Instant,
    hits: Vec<VisualHit>,
}
struct Visualisation {
    emitter: usize,
    origin: [f32; 3],
    history_limit: usize,
    latest: Option<VisualBatch>,
    history: VecDeque<VisualBatch>,
    history_count: usize,
    callbacks: u64,
}
impl Visualisation {
    fn clear(&mut self) {
        self.latest = None;
        self.history.clear();
        self.history_count = 0;
    }
    fn prune(&mut self, now: Instant) {
        while self.history.front().is_some_and(|b| now.saturating_duration_since(b.time) >= VIS_HISTORY_TIME)
            || self.history_count > self.history_limit {
            if let Some(old) = self.history.pop_front() { self.history_count -= old.hits.len(); } else { break; }
        }
        if self.latest.as_ref().is_some_and(|b| now.saturating_duration_since(b.time) >= VIS_HISTORY_TIME) {
            self.latest = None;
        }
    }
    fn push(&mut self, batch: VisualBatch) {
        let now = batch.time;
        self.callbacks = self.callbacks.saturating_add(1);
        if let Some(old) = self.latest.replace(batch) {
            if !old.hits.is_empty() {
                self.history_count += old.hits.len();
                self.history.push_back(old);
            }
        }
        self.prune(now);
    }
}

// The SDK preview API supplies positions and normals, not ray identities,
// ordered chains, energy, or simulation-trail membership. Keep recent batches
// in world coordinates; never infer an origin-to-hit path for later bounces.
static VISUALISATION: Mutex<Vec<Visualisation>> = Mutex::new(Vec::new());

unsafe extern "C" fn on_visualisation(emitter: Handle, data: *const VisualisationData, count: i32) {
    let count = usize::try_from(count).unwrap_or(0).min(VIS_MAX_BOUNCES);
    let bounces = if data.is_null() || count == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(data, count) }
    };
    let mut slots = VISUALISATION.lock().unwrap_or_else(|err| err.into_inner());
    if let Some(sample) = slots.iter_mut().find(|sample| sample.emitter == emitter as usize) {
        sample.push(VisualBatch {
            time: Instant::now(),
            hits: bounces.iter().map(|b| (b.position.xyz(), b.normal.xyz())).collect(),
        });
    }
}

/// SDK point back to JKA units (inverse of [`Vector::jka`]).
fn jka_point([x, y, z]: [f32; 3]) -> [f32; 3] {
    let units = crate::steam_audio::JKA_UNITS_PER_METER;
    [z * units, -x * units, y * units]
}

fn jka_direction([x, y, z]: [f32; 3]) -> [f32; 3] {
    [z, -x, y]
}

fn check(result: i32, operation: &str) -> Result<(), String> {
    match result {
        OK | UNCHANGED => Ok(()),
        code => Err(format!("{operation} returned {code}")),
    }
}

// VAMaterialType IDs indexed by the BSP MATERIAL_* value.
const MATERIAL: [usize; 32] = [
    3, 21, 21, 13, 13, 7, 7, 5, 16, 8, 6, 3, 12, 20, 17, 10, 2, 14, 6, 11, 11, 2, 2, 15, 2, 4, 18,
    2, 9, 6, 13, 13,
];
const NATIVE_MATERIAL_COUNT: usize = 23;
const MATERIAL_COUNT: usize = NATIVE_MATERIAL_COUNT + 11; // shared presets, excluding sky
fn sdk_material(index: usize) -> i32 {
    if index < NATIVE_MATERIAL_COUNT { index as i32 } else { 1000 + (index - NATIVE_MATERIAL_COUNT) as i32 }
}
fn material_name(index: usize) -> &'static str {
    if index < NATIVE_MATERIAL_COUNT { MATERIAL_NAMES[index] }
    else { crate::steam_audio::STEAM_MATERIAL_NAMES[index - NATIVE_MATERIAL_COUNT] }
}
fn material_index(bsp: usize, shared: bool) -> usize {
    if shared { NATIVE_MATERIAL_COUNT + crate::steam_audio::steam_material_index(bsp as u8, 0) as usize }
    else { MATERIAL[bsp] }
}

// Only require extra SDK exports when the opt-in comparison is used. All
// calls run on the world owner thread before any primitive is registered.
fn install_shared_materials(api: &Api, world: Handle) -> Result<(), String> {
    type Create = unsafe extern "C" fn(Handle, i32) -> i32;
    type Set = unsafe extern "C" fn(Handle, i32, f32) -> i32;
    macro_rules! symbol {
        ($name:literal, $ty:ty) => {{
            let address = unsafe { GetProcAddress(api._library.0, concat!($name, "\0").as_ptr()) }
                .ok_or(concat!("shared acoustic materials require ", $name))?;
            unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(address) }
        }};
    }
    let create = symbol!("vaWorldCreateMaterial", Create);
    let absorption_lf = symbol!("vaWorldSetMaterialAbsorptionLF", Set);
    let absorption_hf = symbol!("vaWorldSetMaterialAbsorptionHF", Set);
    let scattering = symbol!("vaWorldSetMaterialScattering", Set);
    // Both SDKs document energy fractions. Use low/high endpoints and keep
    // the middle band in Steam. Flat transmission is loss, not throughput.
    // Scattering maps the normalized strength, not identical angular PDFs.
    for (i, material) in crate::steam_audio::steam_material_table().iter().take(11).enumerate() {
        let id = 1000 + i as i32;
        check(unsafe { create(world, id) }, "create shared acoustic material")?;
        for (set, value) in [
            (absorption_lf, material.absorption[0]),
            (absorption_hf, material.absorption[2]),
            (scattering, material.scattering),
            (api.set_material_flat_lf, 1.0 - material.transmission[0]),
            (api.set_material_flat_hf, 1.0 - material.transmission[2]),
        ] {
            check(unsafe { set(world, id, value.clamp(0.0, 1.0)) }, "set shared acoustic material")?;
        }
    }
    Ok(())
}
/// s_vercidiumReferenceAbsorption: give each native SDK material the
/// absorption of the Steam reference preset its game materials map to, and
/// leave transmission, scattering and the native ids untouched. Several game
/// materials share a native id; the later one in surfaceflags order wins
/// (concrete, carpet and solidwood each end on their own preset).
fn install_reference_absorption(api: &Api, world: Handle) -> Result<(), String> {
    type Set = unsafe extern "C" fn(Handle, i32, f32) -> i32;
    let lookup = |name: &'static str| -> Result<Set, String> {
        let symbol = format!("{name}\0");
        let address = unsafe { GetProcAddress(api._library.0, symbol.as_ptr()) }
            .ok_or_else(|| format!("reference absorption requires {name}"))?;
        Ok(unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Set>(address) })
    };
    let (lf, hf) = (lookup("vaWorldSetMaterialAbsorptionLF")?, lookup("vaWorldSetMaterialAbsorptionHF")?);
    let table = crate::steam_audio::steam_material_table();
    for (bsp, &native) in MATERIAL.iter().enumerate() {
        let preset = crate::steam_audio::steam_material_index(bsp as u8, 0) as usize;
        let Some(material) = table.get(preset).filter(|m| m.absorption[0] < 1.0) else { continue };
        let id = sdk_material(native);
        for (set, value) in [(lf, material.absorption[0]), (hf, material.absorption[2])] {
            check(unsafe { set(world, id, value.clamp(0.0, 1.0)) }, "set reference absorption")?;
        }
    }
    Ok(())
}
const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

fn mover_transform(mover: &crate::EchoMover) -> [f32; 16] {
    let [x, y, z] = mover.axis;
    let basis = [y.map(|component| -component), z, x];
    let mut matrix = IDENTITY;
    for (column, [x, y, z]) in matrix.chunks_exact_mut(4).zip(basis) {
        column[..3].copy_from_slice(&[-y, z, x]);
    }
    matrix[12..15].copy_from_slice(&Vector::jka(mover.origin).xyz());
    matrix
}

struct MeshPrimitive {
    handle: Handle,
    in_world: bool,
}

struct Mover {
    model: usize,
    meshes: std::ops::Range<usize>,
    transform: [f32; 16],
    placed: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct ObstructionCaps {
    occlusion: f32,
    permeation: f32,
}

// The stronger preset requires half the reference ray energy instead of
// the SDK's 15%. In the mp/ffa3 doorway comparison this leaves headroom
// for the clear spot and lets the blocked spot fall below full volume.
const STRONGER_OBSTRUCTION_CAP: f32 = 0.5;

struct World {
    api: Api,
    handle: Handle,
    listener: Handle,
    sources: [(u64, Handle); MAX_SOURCES],
    retired: Vec<Handle>,
    budgets: [(i32, i32); 2],
    meshes: Vec<MeshPrimitive>,
    movers: Vec<Mover>,
    last_movers: Arc<[crate::EchoMover]>,
    visualising: [bool; 2],
    open_viewer: bool,
    authored_reverb: bool,
    authored_reverb_rejected: bool,
    /// Per material in the map: (VAMaterialType ID, triangles, the SDK's
    /// default flat transmission loss LF, HF).
    /// Last: closed brush shells (depth-based) rather than flat surfaces.
    material_triangles: Vec<(usize, usize, f32, f32, bool)>,
    /// `s_vercidiumWallLoss` currently applied.
    wall_loss: f32,
    /// Current overrides. Zero uses the SDK defaults read from the first source.
    obstruction_caps: ObstructionCaps,
    default_obstruction_caps: Option<ObstructionCaps>,
    /// Ray counts accumulated by 20 Hz tick, including early source updates.
    rays_history: [(u64, i32); TICKS_PER_SECOND as usize],
}

impl World {
    fn new(api: Api, mesh: &AcousticMesh, solid_brushes: bool, stopped: &AtomicBool, open_viewer: bool) -> Result<Self, String> {
        let handle = unsafe { (api.world_create)() };
        if handle.is_null() {
            return Err("cannot create the Vercidium world".into());
        }
        let mut world = Self {
            api,
            handle,
            listener: ptr::null_mut(),
            sources: [(0, ptr::null_mut()); MAX_SOURCES],
            retired: Vec::new(),
            budgets: [listener_reverb(), source_reverb()],
            meshes: Vec::new(),
            movers: Vec::new(),
            last_movers: Arc::default(),
            visualising: [false; 2],
            open_viewer,
            authored_reverb: false,
            authored_reverb_rejected: false,
            material_triangles: Vec::new(),
            wall_loss: 0.0,
            obstruction_caps: ObstructionCaps::default(),
            default_obstruction_caps: None,
            rays_history: [(0, 0); TICKS_PER_SECOND as usize],
        };
        LOG.lock().unwrap_or_else(|err| err.into_inner()).clear();
        check(
            unsafe { (world.api.world_log)(handle, Some(on_world_log)) },
            "set world log callback",
        )?;
        world.add_geometry(mesh, solid_brushes, stopped)?;
        check(
            unsafe { (world.api.world_set_groups)(handle, LISTENER_SLOT as i32) },
            "set reverb group count",
        )?;
        world.listener = world.add_emitter(true)?;
        Ok(world)
    }

    /// With the clip map's solids, every solid brush is a closed convex
    /// shell: the SDK's depth-based transmission applies to those (a
    /// watertight mesh, per vaMeshPrimitiveSetUseFlatTransmission), flat
    /// transmission to open curve facets. Without them, the BSP's drawn
    /// surfaces, all flat.
    fn add_geometry(&mut self, mesh: &AcousticMesh, solid_brushes: bool, stopped: &AtomicBool) -> Result<(), String> {
        let shared = crate::eal_worker::shared_acoustic_materials();
        if shared {
            install_shared_materials(&self.api, self.handle)?;
            eprintln!("VERCIDIUM: shared Steam-reference materials; per-surface transmission, including solid shells");
        } else if crate::eal_worker::vercidium_reference_absorption() {
            install_reference_absorption(&self.api, self.handle)?;
            eprintln!("VERCIDIUM: native materials with Steam-reference absorption");
        }
        eprintln!(
            "VERCIDIUM geometry: {}",
            if solid_brushes && !shared { "clip-map solid brushes (depth transmission)" } else if solid_brushes { "clip-map solid brushes (shared flat transmission)" } else { "BSP acoustic surfaces (flat transmission)" }
        );
        let mut triangle_counts = [[0; MATERIAL_COUNT]; 2];
        self.add_mesh_range(mesh, 0..mesh.world_triangles(), solid_brushes, shared, stopped, &mut triangle_counts)?;
        if self.meshes.is_empty() {
            return Err("this map has no static acoustic triangles".into());
        }
        for submodel in mesh.submodels.iter().filter(|_| solid_brushes) {
            let start = submodel.first as usize;
            let first_mesh = self.meshes.len();
            self.add_mesh_range(mesh, start..start + submodel.count as usize, true, shared, stopped, &mut triangle_counts)?;
            if first_mesh < self.meshes.len() {
                self.movers.push(Mover {
                    model: submodel.model as usize,
                    meshes: first_mesh..self.meshes.len(),
                    transform: IDENTITY,
                    placed: false,
                });
            }
        }
        for (is_solid, counts) in [false, true].into_iter().zip(triangle_counts) {
            for (material, triangles) in counts.into_iter().enumerate().filter(|&(_, count)| count > 0) {
                let (mut lf, mut hf) = (0.1, 0.25);
                unsafe {
                    (self.api.material_flat_lf)(self.handle, sdk_material(material), &mut lf);
                    (self.api.material_flat_hf)(self.handle, sdk_material(material), &mut hf);
                }
                self.material_triangles.push((material, triangles, lf, hf, is_solid && !shared));
            }
        }
        Ok(())
    }

    fn add_mesh_range(
        &mut self,
        mesh: &AcousticMesh,
        range: std::ops::Range<usize>,
        solid_brushes: bool,
        shared: bool,
        stopped: &AtomicBool,
        triangle_counts: &mut [[usize; MATERIAL_COUNT]; 2],
    ) -> Result<(), String> {
        let world_geometry = range.start == 0;
        // Per brush: has a sky side (left out whole, so the sky stays an
        // opening and every kept shell stays closed), and its sides' materials.
        let mut brushes = std::collections::BTreeMap::<usize, (bool, [u32; 32])>::new();
        for i in range.clone() {
            let Some(&brush) = mesh.brushes.get(i) else { continue };
            let Ok(brush) = usize::try_from(brush) else { continue };
            let entry = brushes.entry(brush).or_default();
            entry.0 |= mesh.acoustic_flags.get(i).is_some_and(|flags| flags & ACOUSTIC_SKY != 0);
            entry.1[usize::from(mesh.materials[i].min(31))] += 1;
        }
        // The SDK measures one entry/exit pair per mesh. Keep each convex
        // shell separate so distinct walls retain their own thicknesses.
        let mut solid: std::collections::BTreeMap<_, _> = brushes
            .into_iter()
            .filter_map(|(brush, (sky, counts))| {
                (!sky).then(|| {
                    // Use the material most triangles carry. Hidden sides
                    // already take the drawn side's shader in the export.
                    let bsp = counts.iter().enumerate().max_by_key(|(_, n)| **n).map_or(0, |(m, _)| m);
                    let triangles = counts.iter().map(|&count| count as usize).sum::<usize>();
                    (brush, (material_index(bsp, shared), Vec::with_capacity(triangles * 3)))
                })
            })
            .collect();
        let mut flat: [Vec<Vector>; MATERIAL_COUNT] = std::array::from_fn(|_| Vec::new());
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for i in range {
            if i % 4096 == 0 && stopped.load(Ordering::Acquire) {
                return Err("Vercidium map preparation cancelled".into());
            }
            let brush = mesh.brushes.get(i).and_then(|&b| usize::try_from(b).ok());
            let [a, b, c] = mesh.triangles[i];
            // Vector::jka already turns outward brush faces clockwise.
            // Preserve the established winding of the flat patch facets.
            let triangle = if solid_brushes && brush.is_none() { [a, c, b] } else { [a, b, c] };
            let points = triangle.map(|vertex| Vector::jka(mesh.vertices[vertex as usize]));
            if points
                .iter()
                .flat_map(|point| point.xyz())
                .any(|value| !value.is_finite())
            {
                continue;
            }
            for point in points {
                extend_bounds(point, &mut min, &mut max);
            }
            if let Some(brush) = brush {
                if let Some((_, vertices)) = solid.get_mut(&brush) {
                    vertices.extend(points);
                }
                continue;
            }
            // The sky is an opening for acoustic rays.
            if mesh
                .acoustic_flags
                .get(i)
                .is_some_and(|flags| flags & ACOUSTIC_SKY != 0)
            {
                continue;
            }
            let [a, b, c] = points;
            let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
            let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
            if cross(ab, ac).iter().map(|axis| axis * axis).sum::<f32>() <= 1.0e-14 {
                continue;
            }
            let material = material_index(usize::from(mesh.materials[i].min(31)), shared);
            flat[material].extend(points);
        }
        if world_geometry && min.iter().all(|value| value.is_finite()) {
            let min = Vector::from_xyz(min.map(|value| value - 16.0));
            let max = Vector::from_xyz(max.map(|value| value + 16.0));
            check(unsafe { (self.api.world_min)(self.handle, min) }, "set Vercidium minimum bounds")?;
            check(unsafe { (self.api.world_max)(self.handle, max) }, "set Vercidium maximum bounds")?;
            // Let rays that escape through the sky lose their energy.
            check(unsafe { (self.api.world_bounds_absorb)(self.handle, true) }, "make world bounds absorb occlusion rays")?;
        }
        let groups = flat
            .into_iter()
            .enumerate()
            .map(|(material, vertices)| (material, vertices, false))
            .chain(solid.into_values().map(|(material, vertices)| (material, vertices, true)));
        for (material, vertices, is_solid) in groups.filter(|(_, vertices, _)| !vertices.is_empty()) {
            if stopped.load(Ordering::Acquire) {
                return Err("Vercidium map preparation cancelled".into());
            }
            let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for &point in &vertices {
                extend_bounds(point, &mut min, &mut max);
            }
            triangle_counts[usize::from(is_solid)][material] += vertices.len() / 3;
            let count = i32::try_from(vertices.len()).map_err(|_| "Vercidium mesh is too large")?;
            let mut primitive = ptr::null_mut();
            check(
                unsafe {
                    (self.api.mesh_create)(
                        sdk_material(material),
                        vertices.as_ptr(),
                        count,
                        Vector::from_xyz(min),
                        Vector::from_xyz(max),
                        &IDENTITY,
                        &mut primitive,
                    )
                },
                "create Vercidium acoustic mesh",
            )?;
            if primitive.is_null() {
                return Err("Vercidium returned an empty mesh handle".into());
            }
            self.meshes.push(MeshPrimitive { handle: primitive, in_world: false });
            check(
                unsafe { (self.api.mesh_flat)(primitive, shared || !is_solid) },
                "set mesh transmission mode",
            )?;
            check(
                unsafe { (self.api.add_primitive)(self.handle, primitive) },
                "add acoustic mesh",
            )?;
            self.meshes.last_mut().unwrap().in_world = true;
        }
        Ok(())
    }

    fn update_movers(&mut self, movers: Arc<[crate::EchoMover]>) -> Result<(), String> {
        if Arc::ptr_eq(&self.last_movers, &movers) || self.movers.is_empty() { return Ok(()); }
        for instance in &mut self.movers {
            let placement = movers.iter().find(|mover| mover.model == instance.model);
            let meshes = &mut self.meshes[instance.meshes.clone()];
            if let Some(mover) = placement {
                let transform = mover_transform(mover);
                for mesh in meshes {
                    if transform != instance.transform {
                        check(unsafe { (self.api.mesh_transform)(mesh.handle, &transform) }, "place Vercidium brush model")?;
                    }
                    if !mesh.in_world {
                        check(unsafe { (self.api.add_primitive)(self.handle, mesh.handle) }, "restore Vercidium brush model")?;
                        mesh.in_world = true;
                    }
                }
                instance.transform = transform;
                instance.placed = true;
            } else if instance.placed {
                for mesh in meshes.iter_mut().filter(|mesh| mesh.in_world) {
                    check(unsafe { (self.api.remove_primitive)(self.handle, mesh.handle) }, "remove Vercidium brush model")?;
                    mesh.in_world = false;
                }
            }
        }
        self.last_movers = movers;
        Ok(())
    }

    fn add_emitter(&self, listener: bool) -> Result<Handle, String> {
        let a = &self.api;
        let emitter = unsafe { (a.emitter_create)() };
        if emitter.is_null() {
            return Err("cannot create a Vercidium emitter".into());
        }
        let configure = || -> Result<(), String> {
            unsafe {
                check((a.emitter_log)(emitter, Some(on_emitter_log)), "set emitter log callback")?;
                check(
                    (a.emitter_log_error)(emitter, Some(on_emitter_error)),
                    "set emitter error log callback",
                )?;
                check(
                    (a.emitter_reverb_rays)(emitter, if listener { listener_reverb().0 } else { source_reverb().0 }),
                    "set reverb rays",
                )?;
                check(
                    (a.emitter_reverb_bounces)(emitter, if listener { listener_reverb().1 } else { source_reverb().1 }),
                    "set reverb bounces",
                )?;
                check(
                    (a.emitter_occlusion_rays)(emitter, if listener { LISTENER_OCCLUSION.0 } else { 0 }),
                    "set occlusion rays",
                )?;
                check(
                    (a.emitter_occlusion_bounces)(emitter, LISTENER_OCCLUSION.1),
                    "set occlusion bounces",
                )?;
                check(
                    (a.emitter_permeation_rays)(emitter, if listener { LISTENER_PERMEATION.0 } else { 0 }),
                    "set permeation rays",
                )?;
                check(
                    (a.emitter_permeation_bounces)(emitter, LISTENER_PERMEATION.1),
                    "set permeation bounces",
                )?;
                check(
                    (a.emitter_ambient_occlusion)(emitter, 0),
                    "disable ambient occlusion",
                )?;
                check(
                    (a.emitter_ambient_permeation)(emitter, 0),
                    "disable ambient permeation",
                )?;
                // AffectsGroupedEAX and HasRelativeReverb are mutually
                // exclusive (VA_CONFIG_ERROR while the other is true): clear
                // both, then enable the one this emitter uses.
                check(
                    (a.emitter_set_grouped)(emitter, false),
                    "clear reverb grouping",
                )?;
                check(
                    (a.emitter_relative)(emitter, false),
                    "clear directional reverb listener",
                )?;
                if listener {
                    check(
                        (a.emitter_relative)(emitter, true),
                        "set directional reverb listener",
                    )?;
                } else {
                    check(
                        (a.emitter_set_grouped)(emitter, true),
                        "set reverb grouping",
                    )?;
                }
                check(
                    (a.emitter_keep_tail)(emitter, !listener),
                    "set emitter lifetime",
                )?;
                if self.visualising[usize::from(!listener)] {
                    self.set_visualisation(emitter, listener, true)?;
                }
                check((a.add_emitter)(self.handle, emitter), "add emitter")
            }
        };
        if let Err(error) = configure() {
            unsafe { (a.emitter_destroy)(emitter) };
            return Err(error);
        }
        Ok(emitter)
    }

    fn set_visualisation(&self, emitter: Handle, listener: bool, on: bool) -> Result<(), String> {
        let a = &self.api;
        let (rays, bounces) = match (on, listener) {
            (false, _) => (0, 0),
            (true, true) => LISTENER_VIS,
            (true, false) => SOURCE_VIS,
        };
        // Independent preview sampling, not the audible simulation budgets.
        unsafe {
            if on {
                check((a.emitter_vis_interval)(emitter, VIS_INTERVAL_MS), "set visualisation interval")?;
                check((a.emitter_vis_clear_seed)(emitter), "randomise visualisation seed")?;
            }
            check((a.emitter_vis_rays)(emitter, rays), "set visualisation rays")?;
            check((a.emitter_vis_bounces)(emitter, bounces), "set visualisation bounces")?;
            check(
                (a.emitter_vis_callback)(emitter, on.then_some(on_visualisation as VisualisationCallback)),
                "set visualisation callback",
            )
        }
    }

    /// Follows `s_positionalAudioDebug`; visualisation rays cost nothing while off.
    fn sync_visualisation(&mut self) -> Result<(), String> {
        let want = crate::eal_worker::vercidium_preview_enabled();
        if want == self.visualising {
            return Ok(());
        }
        if want[0] != self.visualising[0] {
            self.set_visualisation(self.listener, true, want[0])?;
        }
        if want[1] != self.visualising[1] {
            for &(id, emitter) in &self.sources {
                if id != 0 { self.set_visualisation(emitter, false, want[1])?; }
            }
        }
        self.visualising = want;
        VISUALISATION.lock().unwrap_or_else(|err| err.into_inner()).retain(|sample| {
            (sample.emitter != self.listener as usize || want[0])
                && (want[1] || !self.sources.iter().any(|&(id, emitter)| id != 0 && emitter as usize == sample.emitter))
        });
        Ok(())
    }

    fn clear_visualisation(&self) {
        VISUALISATION.lock().unwrap_or_else(|err| err.into_inner()).retain(|sample| {
            sample.emitter != self.listener as usize
                && !self.sources.iter().any(|&(id, emitter)| id != 0 && emitter as usize == sample.emitter)
        });
    }

    fn prepare_visualisation(&self, request: &Request) {
        let mut slots = VISUALISATION.lock().unwrap_or_else(|err| err.into_inner());
        let now = Instant::now();
        let active = std::iter::once((self.listener, request.listener, VIS_LISTENER_HISTORY)).filter(|_| self.visualising[0]).chain(
            self.sources.iter().zip(&request.sources)
                .filter_map(|(&(id, emitter), &(_, position))| (self.visualising[1] && id != 0).then_some((emitter, position, VIS_SOURCE_HISTORY))),
        );
        for (emitter, origin, history_limit) in active {
            if let Some(sample) = slots.iter_mut().find(|sample| sample.emitter == emitter as usize) {
                let moved = origin.iter().zip(sample.origin).map(|(a, b)| (a - b).powi(2)).sum::<f32>() > VIS_RESET_DISTANCE2;
                if moved { sample.clear(); }
                sample.origin = origin;
                sample.prune(now);
            } else {
                slots.push(Visualisation { emitter: emitter as usize, origin, history_limit, latest: None,
                    history: VecDeque::new(), history_count: 0, callbacks: 0 });
            }
        }
    }

    fn publish_debug(&mut self, request: &Request, results: &Results) {
        let rays_cast = unsafe { (self.api.rays_cast)(self.handle) };
        let (tick, count) = &mut self.rays_history[(request.tick % TICKS_PER_SECOND) as usize];
        if *tick != request.tick {
            *tick = request.tick;
            *count = 0;
        }
        *count += rays_cast;
        let a = &self.api;
        // What the SDK itself reports for an emitter.
        let state = |emitter: Handle| unsafe {
            (
                jka_point((a.emitter_get_position)(emitter).xyz()),
                (a.emitter_within_world)(emitter),
                (a.emitter_initialising)(emitter),
                (a.emitter_suspended)(emitter),
                ((a.emitter_trails)(emitter), (a.emitter_trail_bounces)(emitter)),
                (a.emitter_trail_refresh)(emitter),
                (a.emitter_occlusion_cap)(emitter),
                (a.emitter_permeation_cap)(emitter),
            )
        };
        let slots = VISUALISATION.lock().unwrap_or_else(|err| err.into_inner());
        let now = Instant::now();
        let bounces = |emitter: Handle| -> (Vec<VisualHit>, Vec<VisualHit>, u64, Option<u64>) {
            slots.iter().find(|sample| sample.emitter == emitter as usize).map(|sample| {
                let convert = |(p, n): &VisualHit| (jka_point(*p), jka_direction(*n));
                let latest = sample.latest.as_ref().map_or_else(Vec::new, |b| b.hits.iter().map(convert).collect());
                let history = sample.history.iter().flat_map(|b| b.hits.iter()).map(convert).collect();
                let age = sample.latest.as_ref().map(|b| now.saturating_duration_since(b.time).as_millis() as u64);
                (latest, history, sample.callbacks, age)
            }).unwrap_or_default()
        };
        let (sdk_origin, within_world, initialising, suspended, trails, trail_refresh, occlusion_cap, permeation_cap) =
            state(self.listener);
        let (latest, history_bounces, preview_callbacks, preview_age_ms) = bounces(self.listener);
        let listener = crate::eal_worker::VercidiumDebugEmitter {
            id: 0,
            origin: request.listener,
            gain: 1.0,
            hf: 1.0,
            group: -1,
            raytraced: true,
            bounces: latest,
            history_bounces,
            preview_callbacks,
            preview_age_ms,
            rays: LISTENER_VIS.0,
            bounces_per_ray: LISTENER_VIS.1,
            sdk_origin,
            within_world,
            initialising,
            suspended,
            raw_filter: None,
            occlusion_cap,
            permeation_cap,
            trails,
            trail_refresh,
        };
        let sources = self
            .sources
            .iter()
            .zip(&request.sources)
            .zip(&results.sources)
            .filter(|(((id, _), _), _)| *id != 0)
            .map(|(((id, emitter), (_, origin)), result)| {
                let (sdk_origin, within_world, initialising, suspended, trails, trail_refresh, occlusion_cap, permeation_cap) =
                    state(*emitter);
                let (latest, history_bounces, preview_callbacks, preview_age_ms) = bounces(*emitter);
                crate::eal_worker::VercidiumDebugEmitter {
                    id: *id,
                    origin: *origin,
                    gain: result.gain,
                    hf: result.hf,
                    group: result.group,
                    raytraced: unsafe { (a.has_raytraced_target)(self.listener, *emitter) } == VA_TRUE,
                    bounces: latest,
                    history_bounces,
                    preview_callbacks,
                    preview_age_ms,
                    rays: SOURCE_VIS.0,
                    bounces_per_ray: SOURCE_VIS.1,
                    sdk_origin,
                    within_world,
                    initialising,
                    suspended,
                    raw_filter: result.raw,
                    occlusion_cap,
                    permeation_cap,
                    trails,
                    trail_refresh,
                }
            })
            .collect();
        drop(slots);
        let materials = self
            .material_triangles
            .iter()
            .map(|&(material, triangles, _, _, solid)| {
                let (mut lf, mut hf, mut depth_lf, mut depth_hf) = (f32::NAN, f32::NAN, f32::NAN, f32::NAN);
                unsafe {
                    (a.material_flat_lf)(self.handle, sdk_material(material), &mut lf);
                    (a.material_flat_hf)(self.handle, sdk_material(material), &mut hf);
                    if solid { (a.material_depth_lf)(self.handle, sdk_material(material), &mut depth_lf); }
                    if solid { (a.material_depth_hf)(self.handle, sdk_material(material), &mut depth_hf); }
                }
                crate::eal_worker::VercidiumDebugMaterial {
                    name: material_name(material),
                    triangles,
                    solid,
                    flat_lost_lf: lf,
                    flat_lost_hf: hf,
                    depth_lf,
                    depth_hf,
                }
            })
            .collect();
        let log = LOG
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .iter()
            .map(|(line, count)| if *count > 1 { format!("{line} (x{count})") } else { line.clone() })
            .collect();
        let bounds_min = jka_point(unsafe { (a.get_world_min)(self.handle) }.xyz());
        let bounds_max = jka_point(unsafe { (a.get_world_max)(self.handle) }.xyz());
        let world_bounds = [
            std::array::from_fn(|axis| bounds_min[axis].min(bounds_max[axis])),
            std::array::from_fn(|axis| bounds_min[axis].max(bounds_max[axis])),
        ];
        crate::eal_worker::publish_vercidium_debug(Some(crate::eal_worker::VercidiumDebug {
            wall_loss: self.wall_loss,
            rays_cast,
            rays_last_second: self.rays_history.iter()
                .filter(|(tick, _)| request.tick.saturating_sub(*tick) < TICKS_PER_SECOND)
                .map(|(_, count)| *count)
                .sum(),
            preparation_ms: unsafe { (a.preparation_time)(self.handle) },
            analysis_ms: unsafe { (a.analysis_time)(self.handle) },
            latency_ms: unsafe { (a.latency)(self.handle) },
            materials,
            log,
            raytracing_ms: unsafe { (a.raytracing_time)(self.handle) },
            update_ms: unsafe { (a.main_thread_time)(self.handle) },
            emitters: unsafe { (a.emitter_count)(self.handle) },
            world_bounds,
            occlusion: LISTENER_OCCLUSION,
            permeation: LISTENER_PERMEATION,
            reverb: if self.authored_reverb { (0, self.budgets[1].1) } else { self.budgets[1] },
            authored_reverb: results.authored_reverb,
            listener_reverb: if self.authored_reverb { (0, self.budgets[0].1) } else { self.budgets[0] },
            reverb_slots: results.rooms.map(|room| room.map(|r| [r.effect.gain, r.relative_gain, r.effect.decay_time, r.effect.reflections_gain, r.effect.late_gain])),
            pending_tails: self.retired.len(),
            listener,
            sources,
        }));
    }

    /// Applies `s_vercidiumWallLoss` to every material in the map, then
    /// re-casts all trails so the change is heard at once.
    fn sync_wall_loss(&mut self) -> Result<(), String> {
        let want = crate::eal_worker::vercidium_wall_loss();
        if want == self.wall_loss {
            return Ok(());
        }
        self.wall_loss = want;
        self.clear_visualisation();
        let a = &self.api;
        for &(material, _, default_lf, default_hf, _) in &self.material_triangles {
            let (lf, hf) = if want > 0.0 { (want, want) } else { (default_lf, default_hf) };
            check(unsafe { (a.set_material_flat_lf)(self.handle, sdk_material(material), lf) }, "set flat transmission LF")?;
            check(unsafe { (a.set_material_flat_hf)(self.handle, sdk_material(material), hf) }, "set flat transmission HF")?;
        }
        check(unsafe { (a.emitter_reset_trails)(self.listener) }, "reset listener trails")?;
        for &(id, emitter) in &self.sources {
            if id != 0 {
                check(unsafe { (a.emitter_reset_trails)(emitter) }, "reset emitter trails")?;
            }
        }
        Ok(())
    }

    fn apply_obstruction_caps(
        &self,
        emitter: Handle,
        caps: ObstructionCaps,
        defaults: ObstructionCaps,
    ) -> Result<(), String> {
        let occlusion = if caps.occlusion > 0.0 { caps.occlusion } else { defaults.occlusion };
        let permeation = if caps.permeation > 0.0 { caps.permeation } else { defaults.permeation };
        unsafe {
            check((self.api.emitter_set_occlusion_cap)(emitter, occlusion), "set occlusion energy cap")?;
            check((self.api.emitter_set_permeation_cap)(emitter, permeation), "set permeation energy cap")
        }
    }

    fn sync_obstruction_caps(&mut self) -> Result<(), String> {
        let preset = if crate::eal_worker::vercidium_stronger_obstruction() {
            STRONGER_OBSTRUCTION_CAP
        } else {
            0.0
        };
        let permeation_override = crate::eal_worker::vercidium_permeation_cap();
        let caps = ObstructionCaps {
            occlusion: preset,
            permeation: if permeation_override > 0.0 { permeation_override } else { preset },
        };
        if caps == self.obstruction_caps {
            return Ok(());
        }
        if let Some(defaults) = self.default_obstruction_caps {
            let mut sources = self.sources.iter().filter(|(id, _)| *id != 0).peekable();
            if sources.peek().is_some() {
                for &(_, emitter) in sources {
                    self.apply_obstruction_caps(emitter, caps, defaults)?;
                }
                check(
                    unsafe { (self.api.emitter_reset_trails)(self.listener) },
                    "refresh filters for obstruction strength",
                )?;
            }
        }
        self.obstruction_caps = caps;
        Ok(())
    }

    fn start_viewer(&self, listener: [f32; 3]) -> Result<(), String> {
        let a = &self.api;
        unsafe {
            check((a.world_rendering)(self.handle, true), "enable SDK viewer")?;
            check((a.world_camera_position)(self.handle, Vector::jka(listener)), "place SDK viewer camera")?;
            check((a.world_render_primitives)(self.handle, true), "show SDK acoustic mesh")?;
            check((a.world_render_rays)(self.handle, true), "show SDK rays")?;
            check((a.emitter_name)(self.listener, c"Listener".as_ptr()), "label SDK listener")?;
            check((a.emitter_trail_color)(self.listener, Color { r: 100, g: 255, b: 220, a: 90 }), "color SDK listener trails")?;
            check((a.emitter_occlusion_color)(self.listener, Color { r: 120, g: 255, b: 80, a: 255 }), "color SDK occlusion rays")?;
            check((a.emitter_permeation_color)(self.listener, Color { r: 255, g: 155, b: 55, a: 255 }), "color SDK permeation rays")?;
        }
        println!("Vercidium viewer enabled. Mint trails, green occlusion, orange permeation.");
        Ok(())
    }

    fn set_source_reverb(&self, native: bool, update: impl Fn(usize) -> bool) -> Result<(), String> {
        let rays = if native { source_reverb().0 } else { 0 };
        for (i, &(id, emitter)) in self.sources.iter().enumerate() {
            if id == 0 || !update(i) { continue; }
            unsafe {
                check((self.api.emitter_set_grouped)(emitter, native), "set SDK reverb grouping")?;
                check((self.api.emitter_reverb_rays)(emitter, rays), "set SDK source reverb rays")?;
            }
        }
        Ok(())
    }

    fn simulate(&mut self, request: Request, mut authored: Option<(i32, ReverbSlot)>, benchmark: bool) -> Result<Results, String> {
        self.update_movers(Arc::clone(&request.movers))?;
        self.sync_visualisation()?;
        self.sync_wall_loss()?;
        self.sync_obstruction_caps()?;
        // Reconfigure existing handles on the SDK owner thread only.
        let budgets = [listener_reverb(), source_reverb()];
        if budgets != self.budgets {
            for (emitter, (rays, bounces)) in std::iter::once((self.listener, budgets[0]))
                .chain(self.sources.iter().filter(|(id, _)| *id != 0).map(|&(_, e)| (e, budgets[1]))) {
                unsafe {
                    check((self.api.emitter_reverb_bounces)(emitter, bounces), "set live reverb bounces")?;
                    check((self.api.emitter_reverb_rays)(emitter, if self.authored_reverb { 0 } else { rays }), "set live reverb rays")?;
                }
            }
            self.budgets = budgets;
        }
        let position = |emitter, point| {
            check(
                unsafe { (self.api.emitter_position)(emitter, Vector::jka(point)) },
                "update emitter position",
            )
        };
        position(self.listener, request.listener)?;
        let mut added_sources = [false; MAX_SOURCES];
        for (i, (id, point)) in request.sources.iter().copied().enumerate() {
            let (old_id, mut emitter) = self.sources[i];
            if id != old_id {
                if old_id != 0 {
                    let result = unsafe { (self.api.remove_target)(self.listener, emitter) };
                    if result != NOT_FOUND {
                        check(result, "remove occlusion target")?;
                    }
                    let result = unsafe { (self.api.remove_emitter)(self.handle, emitter) };
                    if result != PENDING_REMOVAL {
                        check(result, "remove emitter")?;
                    }
                    self.retired.push(emitter);
                    if self.visualising.iter().any(|&on| on) {
                        VISUALISATION.lock().unwrap_or_else(|err| err.into_inner())
                            .retain(|sample| sample.emitter != emitter as usize);
                    }
                    self.sources[i] = (0, ptr::null_mut());
                }
                if id != 0 {
                    if self.retired.len() >= MAX_RETIRED { continue; }
                    emitter = self.add_emitter(false)?;
                    self.sources[i] = (id, emitter);
                    added_sources[i] = true;
                    let defaults = *self.default_obstruction_caps.get_or_insert_with(|| unsafe {
                        ObstructionCaps {
                            occlusion: (self.api.emitter_occlusion_cap)(emitter),
                            permeation: (self.api.emitter_permeation_cap)(emitter),
                        }
                    });
                    if self.obstruction_caps != ObstructionCaps::default() {
                        self.apply_obstruction_caps(emitter, self.obstruction_caps, defaults)?;
                    }
                    check(
                        unsafe { (self.api.add_target)(self.listener, emitter) },
                        "add occlusion target",
                    )?;
                }
            }
            if id != 0 {
                position(emitter, point)?;
            }
        }
        if self.authored_reverb_rejected {
            authored = None;
        }
        let want_authored = authored.is_some();
        // All emitters start with normal SDK settings. Switch them together on
        // the owning thread, including newly added sources in an authored room.
        let changed = want_authored != self.authored_reverb;
        if changed || (want_authored && added_sources.contains(&true)) {
            match self.set_source_reverb(!want_authored, |i| changed || added_sources[i]).and_then(|_| {
                check(unsafe { (self.api.emitter_reverb_rays)(self.listener, if want_authored { 0 } else { listener_reverb().0 }) }, "set listener reverb rays")
            }) {
                Ok(()) => self.authored_reverb = want_authored,
                Err(error) if want_authored => {
                    self.set_source_reverb(true, |_| true)?;
                    check(unsafe { (self.api.emitter_reverb_rays)(self.listener, listener_reverb().0) }, "restore listener reverb")?;
                    self.authored_reverb = false;
                    self.authored_reverb_rejected = true;
                    authored = None;
                    eprintln!("VERCIDIUM EAL: {error}; retaining SDK reverb for this map");
                }
                Err(error) => return Err(error),
            }
        }
        if self.visualising.iter().any(|&on| on) {
            self.prepare_visualisation(&request);
        }
        // The SDK's debug window is driven by this world's update thread.
        if std::mem::take(&mut self.open_viewer) {
            if let Err(error) = self.start_viewer(request.listener) {
                eprintln!("Vercidium viewer: {error}");
            }
        }
        // This is the simulation owner, never the OpenAL worker or the device
        // callback. Waiting yields a complete snapshot and settles removals.
        check(
            unsafe { (self.api.world_update)(self.handle) },
            "update Vercidium world",
        )?;
        check(
            unsafe { (self.api.world_wait)(self.handle) },
            "wait for Vercidium results",
        )?;
        self.retired
            .retain(|&emitter| matches!(unsafe { (self.api.emitter_destroy)(emitter) }, IN_USE | PENDING_REMOVAL));
        let mut results = self.results(authored);
        if benchmark { results.rays_cast = Some(unsafe { (self.api.rays_cast)(self.handle) }); }
        if crate::eal_worker::debug_enabled() {
            self.publish_debug(&request, &results);
        }
        Ok(results)
    }

    fn sdk_rooms(&self) -> [Option<Room>; ROOMS] {
        let mut rooms = [None; ROOMS];
        let groups = unsafe { (self.api.world_groups)(self.handle) };
        let count =
            unsafe { (self.api.world_group_count)(self.handle) }.clamp(0, LISTENER_SLOT as i32) as usize;
        if !groups.is_null() {
            for (i, room) in rooms.iter_mut().take(count).enumerate() {
                let eax = unsafe { *groups.add(i) };
                if let Some(parameters) = unsafe { eax.as_ref() } {
                    let gain = unsafe { (self.api.reverb_gain)(eax, self.listener).as_ref() }
                        .copied()
                        .unwrap_or(0.0);
                    let direction =
                        unsafe { (self.api.reverb_direction)(eax, self.listener).as_ref() }
                            .map_or([0.0; 3], |v| [v.z, -v.x, v.y]);
                    *room = Some(Room {
                        effect: parameters.effect(),
                        relative_gain: unit(gain),
                        direction,
                    });
                }
            }
        }
        if let Some(eax) = unsafe { (self.api.emitter_eax)(self.listener).as_ref() } {
            rooms[LISTENER_SLOT] = Some(Room { effect: eax.effect(), relative_gain: 1.0, direction: [0.0; 3] });
        }
        rooms
    }

    fn results(&self, authored: Option<(i32, ReverbSlot)>) -> Results {
        let mut results = Results::default();
        results.budgets = self.budgets;
        results.authored_reverb_rejected = self.authored_reverb_rejected;
        if let Some((id, effect)) = authored {
            results.authored_reverb = Some(id);
            results.rooms[0] = Some(Room { effect, relative_gain: 1.0, direction: [0.0; 3] });
        } else {
            results.rooms = self.sdk_rooms();
        }
        for (result, &(id, emitter)) in results.sources.iter_mut().zip(&self.sources) {
            if id == 0 {
                continue;
            }
            let mut filter = ptr::null();
            let code = unsafe { (self.api.target_filter)(self.listener, emitter, &mut filter) };
            let raw = (code == OK && !filter.is_null()).then(|| {
                let filter = unsafe { &*filter };
                [filter.gain_lf, filter.gain_hf]
            });
            let [gain, hf] = if code == OK && !filter.is_null() {
                let filter = unsafe { &*filter };
                let gain = unit(filter.gain_lf);
                [
                    gain,
                    if gain > 0.0001 {
                        unit(filter.gain_hf / gain)
                    } else {
                        1.0
                    },
                ]
            } else {
                [1.0; 2]
            };
            let group = if authored.is_some() { 0 } else { unsafe { (self.api.emitter_group)(emitter) } };
            *result = Source {
                id,
                gain,
                hf,
                group,
                raw,
            };
        }
        results
    }
}

impl Drop for World {
    fn drop(&mut self) {
        if self.visualising.iter().any(|&on| on) {
            self.clear_visualisation();
        }
        let a = &self.api;
        crate::eal_worker::publish_vercidium_debug(None);
        unsafe {
            (a.world_shutdown)(self.handle, true);
            (a.world_wait)(self.handle);
            for &(_, emitter) in self.sources.iter().filter(|(id, _)| *id != 0) {
                (a.remove_target)(self.listener, emitter);
                (a.remove_emitter)(self.handle, emitter);
                self.retired.push(emitter);
            }
            if !self.listener.is_null() {
                (a.remove_emitter)(self.handle, self.listener);
                self.retired.push(self.listener);
            }
            for mesh in self.meshes.iter().filter(|mesh| mesh.in_world) {
                (a.remove_primitive)(self.handle, mesh.handle);
            }
            (a.world_destroy)(self.handle);
            for &emitter in &self.retired {
                (a.emitter_destroy)(emitter);
            }
            for mesh in &self.meshes {
                (a.mesh_destroy)(mesh.handle);
            }
        }
    }
}

fn extend_bounds(point: Vector, min: &mut [f32; 3], max: &mut [f32; 3]) {
    for (i, coordinate) in point.xyz().into_iter().enumerate() {
        min[i] = min[i].min(coordinate);
        max[i] = max[i].max(coordinate);
    }
}

fn cross([x, y, z]: [f32; 3], [u, v, w]: [f32; 3]) -> [f32; 3] {
    [y * w - z * v, z * u - x * w, x * v - y * u]
}

fn unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

impl EaxReverb {
    fn effect(&self) -> ReverbSlot {
        ReverbSlot {
            density: self.density,
            diffusion: self.diffusion,
            gain: unit(self.gain),
            gain_hf: self.gain_hf,
            gain_lf: self.gain_lf,
            decay_time: self.decay_time,
            decay_hf_ratio: self.decay_hf_ratio,
            decay_lf_ratio: self.decay_lf_ratio,
            reflections_gain: self.reflections_gain,
            reflections_delay: self.reflections_delay,
            reflections_pan: [0.0; 3],
            late_gain: self.late_gain,
            late_delay: self.late_delay,
            late_pan: [0.0; 3],
            echo_time: self.echo_time,
            echo_depth: self.echo_depth,
            modulation_time: self.modulation_time,
            modulation_depth: self.modulation_depth,
            air_absorption_gain_hf: self.air_absorption_gain_hf,
            hf_reference: self.hf_reference,
            lf_reference: self.lf_reference,
            room_rolloff: self.room_rolloff,
            decay_hf_limit: u32::from(self.decay_hf_limit != 0),
        }
    }
}

#[derive(Clone, Copy)]
struct Room {
    effect: ReverbSlot,
    relative_gain: f32,
    direction: [f32; 3],
}

#[derive(Clone, Copy, Default)]
struct Source {
    id: u64,
    gain: f32,
    hf: f32,
    group: i32,
    /// The SDK's low-pass as returned (gain LF, gain HF), before clamping.
    raw: Option<[f32; 2]>,
}

struct Results {
    authored_reverb: Option<i32>,
    rays_cast: Option<i32>,
    budgets: [(i32,i32);2],
    authored_reverb_rejected: bool,
    rooms: [Option<Room>; ROOMS],
    sources: [Source; MAX_SOURCES],
}

impl Default for Results {
    fn default() -> Self {
        Self {
            authored_reverb: None,
            rays_cast: None,
            budgets: [(0,0);2],
            authored_reverb_rejected: false,
            rooms: [None; ROOMS],
            sources: [Source::default(); MAX_SOURCES],
        }
    }
}

struct Request {
    sequence: u64,
    tick: u64,
    use_authored_reverb: bool,
    listener: [f32; 3],
    sources: [(u64, [f32; 3]); MAX_SOURCES],
    movers: Arc<[crate::EchoMover]>,
}

#[derive(Default)]
struct Exchange {
    request: Option<Request>,
    result: Option<(u64, Results)>,
    error: Option<String>,
}

#[derive(Default)]
struct Shared {
    benchmark_timing: crate::audio::audiobench::StageTiming,
    mail: Mutex<Exchange>,
    ready: Condvar,
    stopped: AtomicBool,
}

pub(crate) struct Runtime {
    shared: Arc<Shared>,
    thread: thread::Thread,
    tick: Option<u64>,
    submitted_sources: [u64; MAX_SOURCES],
    latest: Results,
    latest_sequence: Option<u64>,
    benchmark: bool,
    benchmark_join: Option<thread::JoinHandle<()>>,
    ready: bool,
    frame: EchoFrame,
    offline: bool,
    rate: u32,
}

impl Runtime {
    pub fn new(geometry: EchoGeometryInput, rate: u32, offline: bool, eal: Option<Arc<EalMap>>, benchmark: bool) -> Result<Self, String> {
        let shared = Arc::new(Shared::default());
        let worker = Arc::clone(&shared);
        let viewer = !offline && !benchmark && VIEWER_ENABLED.load(Ordering::Relaxed);
        let handle = thread::Builder::new()
            .name("vercidium-acoustics".into())
            .spawn(move || {
                if let Err(error) = Self::run(geometry, eal, &worker, viewer, benchmark) {
                    worker
                        .mail
                        .lock()
                        .unwrap_or_else(|err| err.into_inner())
                        .error = Some(error);
                    worker.ready.notify_one();
                }
            })
            .map_err(|error| format!("cannot start Vercidium simulation: {error}"))?;
        let thread = handle.thread().clone();
        Ok(Self {
            shared,
            thread,
            tick: None,
            submitted_sources: [0; MAX_SOURCES],
            latest: Results::default(),
            latest_sequence: None,
            benchmark,
            benchmark_join: benchmark.then_some(handle),
            ready: false,
            frame: EchoFrame {
                update_draining_sources: 1,
                ..EchoFrame::new(base_slots(0.0, 1.0, 0.0))
            },
            offline,
            rate,
        })
    }

    fn run(geometry: EchoGeometryInput, eal: Option<Arc<EalMap>>, shared: &Shared, viewer: bool, benchmark: bool) -> Result<(), String> {
        let (api, viewer) = match Api::load(viewer) {
            Ok(api) => (api, viewer),
            Err(error) if viewer => {
                eprintln!("Vercidium viewer: {error}. Loading the production SDK.");
                (Api::load(false)?, false)
            }
            Err(error) => return Err(error),
        };
        let solids = match geometry.solids() {
            Some(crate::VercidiumSolids::Prepared(mesh)) => Some(mesh),
            Some(crate::VercidiumSolids::Deferred(load)) => load().unwrap_or_else(|error| {
                eprintln!("Vercidium solid brushes unavailable, using flat transmission: {error}");
                None
            }),
            None => None,
        };
        let solid_brushes = solids.is_some();
        let mesh = match solids {
            Some(mesh) => mesh,
            None => geometry.load_mesh(&|| shared.stopped.load(Ordering::Acquire))?,
        };
        let mut world = World::new(api, &mesh, solid_brushes, &shared.stopped, viewer)?;
        drop(mesh);
        // EAX2 inherits neutral EFX settings for fields it does not carry.
        let base = base_slots(0.0, 1.0, 0.0)[0];
        let authored_rooms: Vec<_> = eal.as_ref().into_iter()
            .flat_map(|map| std::iter::once(&map.default).chain(&map.environments))
            .map(|preset| RoomPreset::decode(preset).and_then(|preset| preset.efx(base)))
            .collect();
        while !shared.stopped.load(Ordering::Acquire) {
            let request = shared
                .mail
                .lock()
                .unwrap_or_else(|err| err.into_inner())
                .request
                .take();
            let Some(request) = request else {
                thread::park();
                continue;
            };
            let sequence = request.sequence;
            let authored = eal.as_ref().filter(|_| request.use_authored_reverb).and_then(|map| {
                let env = map.authored_environment_at_jka(request.listener)?;
                // Slot zero holds the default preset, whose EAL ID is -1.
                let effect = authored_rooms.get(usize::try_from(env.id + 1).ok()?)?.as_ref()?;
                Some((env.id, *effect))
            });
            let cycle_start = if benchmark {crate::audio::audiobench::thread_cycles()} else {None};
            let started = benchmark.then(Instant::now);
            let results = world.simulate(request, authored, benchmark)?;
            if let Some(start)=started {shared.benchmark_timing.record(start.elapsed().as_micros() as u64,crate::audio::audiobench::cycle_delta(cycle_start));}
            shared
                .mail
                .lock()
                .unwrap_or_else(|err| err.into_inner())
                .result = Some((sequence, results));
            shared.ready.notify_one();
        }
        Ok(())
    }

    pub fn update(&mut self, sequence: u64, frame: &SceneFrame, use_authored_reverb: bool, movers: &Mutex<Arc<[crate::EchoMover]>>) -> Result<bool, String> {
        let world_source_id = |voice: &crate::eal_native::VoiceBlock| {
            if voice.active == 3 { 0 } else { voice.id }
        };
        let tick = sequence
            .saturating_mul(FRAMES as u64)
            .saturating_mul(TICKS_PER_SECOND)
            / u64::from(self.rate.max(1));
        let mail = if self.offline {
            Some(
                self.shared
                    .mail
                    .lock()
                    .unwrap_or_else(|err| err.into_inner()),
            )
        } else {
            self.shared.mail.try_lock().ok()
        };
        if let Some(mut mail) = mail {
            if let Some(error) = mail.error.take() {
                return Err(error);
            }
            // Trace newly queued streams ahead of the periodic movement
            // update, even when their PCM is still in preroll.
            let new_source = frame.voices.iter().zip(&self.submitted_sources).any(|(voice, &last)| {
                let id = world_source_id(voice);
                id != 0 && id != last
            });
            if new_source || self.tick != Some(tick) {
                mail.request = Some(Request {
                    sequence,
                    tick,
                    use_authored_reverb,
                    listener: frame.listener,
                    movers: Arc::clone(&movers.lock().unwrap_or_else(|err| err.into_inner())),
                    sources: std::array::from_fn(|i| {
                        let voice = &frame.voices[i];
                        let id = world_source_id(voice);
                        self.submitted_sources[i] = id;
                        (id, voice.position)
                    }),
                });
                self.tick = Some(tick);
                self.thread.unpark();
                if self.offline {
                    let (received, timeout) = self
                        .shared
                        .ready
                        .wait_timeout_while(mail, Duration::from_secs(4), |mail| {
                            mail.error.is_none()
                                && !mail.result.as_ref().is_some_and(|(done, _)| *done == sequence)
                        })
                        .unwrap_or_else(|err| err.into_inner());
                    mail = received;
                    if let Some(error) = mail.error.take() {
                        return Err(error);
                    }
                    if timeout.timed_out()
                        && mail.result.as_ref().is_none_or(|(done, _)| *done != sequence)
                    {
                        return Err("offline Vercidium simulation timed out".into());
                    }
                }
            }
            if let Some((epoch, result)) = mail.result.take() {
                if self.benchmark && use_authored_reverb && result.authored_reverb_rejected {
                    return Err("Vercidium rejected authored EAL reverb; benchmark refuses SDK fallback".into());
                }
                if crate::eal_worker::benchmark::accepts_epoch(self.latest_sequence, epoch, sequence) {
                    self.latest = result;
                    self.latest_sequence = Some(epoch);
                    self.ready = true;
                }
            }
        }
        let right = cross(frame.ahead, frame.up);
        let authored = self.latest.authored_reverb.is_some();
        // A retiring SDK group can publish zero relative gain while its
        // OpenAL effect is still ringing. Keep that effect and its output
        // gain in place, and apply the SDK gain to new input at each send.
        for (slot, room) in self.frame.slots.iter_mut().zip(self.latest.rooms) {
            if let Some(room) = room.filter(|room| room.relative_gain > 0.0) {
                if authored {
                    *slot = room.effect;
                    continue;
                }
                let dot = |axis: [f32; 3]| {
                    let pan = axis
                        .iter()
                        .zip(room.direction)
                        .map(|(a, b)| a * b)
                        .sum::<f32>();
                    if pan.is_finite() {
                        pan.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                };
                let pan = [dot(right), dot(frame.up), dot(frame.ahead)];
                *slot = ReverbSlot {
                    reflections_pan: pan,
                    late_pan: pan,
                    ..room.effect
                };
            }
        }
        // Leave unused effects loaded so OpenAL can finish their tails.
        // The source snapshot below stops sends to vacant groups.
        let blend = 1.0 - (-(FRAMES as f32) / (self.rate as f32 * 0.03)).exp();
        for ((output, input), source) in self
            .frame
            .voices
            .iter_mut()
            .zip(&frame.voices)
            .zip(&self.latest.sources)
        {
            if input.active == 3 {
                *output = EchoVoice { id: input.id, direct_gain: 0.0, direct_cutoff: 1.0, send_cutoff: [1.0; ROOMS], ..EchoVoice::default() };
                let group = if authored { 0 } else { LISTENER_SLOT };
                if let Some(room) = self.latest.rooms[group] { output.send_gain[group] = room.relative_gain; }
                continue;
            }
            let id = world_source_id(input);
            if id == 0 || id != source.id {
                *output = EchoVoice::default();
                continue;
            }
            if output.id != source.id {
                *output = EchoVoice {
                    id: source.id,
                    direct_gain: 1.0,
                    direct_cutoff: 1.0,
                    send_cutoff: [1.0; ROOMS],
                    ..EchoVoice::default()
                };
            }
            output.direct_gain += (source.gain - output.direct_gain) * blend;
            output.direct_cutoff += (source.hf - output.direct_cutoff) * blend;
            output.send_gain.fill(0.0);
            output.send_cutoff.fill(1.0);
            let group = source.group as usize;
            if let Some(Some(room)) = self.latest.rooms.get(group) {
                // Authored room sends are not the direct obstruction path.
                output.send_gain[group] = room.relative_gain;
            }
        }
        Ok(self.ready)
    }

    pub(crate) fn latest_sequence(&self) -> Option<u64> { self.latest_sequence }

    pub(crate) fn benchmark_snapshot(&self, sequence: u64) -> serde_json::Value {
        let sources: Vec<_> = self.latest.sources.iter().filter(|s| s.id != 0).map(|s| serde_json::json!({
            "native_stream_id":s.id,"sdk_filter_lf_hf":s.raw,"direct_gain_linear":s.gain,
            "direct_cutoff_ratio":s.hf,"reverb_group":s.group
        })).collect();
        let rooms: Vec<_> = self.latest.rooms.iter().enumerate().filter_map(|(index, r)| r.as_ref().map(|r| serde_json::json!({
            "group":index,"relative_gain":r.relative_gain,"slot_gain":self.frame.slot_gain[index],"effect_gain":r.effect.gain,
            "reverb_rt60_s":r.effect.decay_time,"direction_jka":r.direction
        }))).collect();
        serde_json::json!({"ray_count":self.latest.rays_cast,
            "result_age_ms":self.latest_sequence.map(|epoch| sequence.saturating_sub(epoch) as f64 * FRAMES as f64 * 1000.0 / self.rate as f64),
            "eal_used":self.latest.authored_reverb.is_some(),"eal_zone":self.latest.authored_reverb,
            "extensions":{"wp12_timing":{"geometry":self.shared.benchmark_timing.snapshot()},"vercidium":{"epoch_unit":"native_block","result_sequence":self.latest_sequence,
                "listener_occlusion_budget":LISTENER_OCCLUSION,"listener_permeation_budget":LISTENER_PERMEATION,
                "listener_reverb_budget":self.latest.budgets[0],"emitter_reverb_budget":self.latest.budgets[1],
                "effective_listener_reverb_rays":if self.latest.authored_reverb.is_some() {0} else {self.latest.budgets[0].0},
                "effective_emitter_reverb_rays":if self.latest.authored_reverb.is_some() {0} else {self.latest.budgets[1].0},
                "authored_reverb_rejected":self.latest.authored_reverb_rejected,
                "sources":sources,"rooms":rooms,"discrete_paths":null,"sdk_seed":null}}})
    }

    pub fn latest(&self) -> &EchoFrame {
        &self.frame
    }

    pub fn room_counts(&self) -> (u32, u32) {
        let mut rooms = 0;
        let mut directional = 0;
        for room in self.latest.rooms.iter().flatten().filter(|room| room.effect.gain * room.relative_gain > 0.0) {
            rooms += 1;
            let pans = if self.latest.authored_reverb.is_some() {
                [room.effect.reflections_pan, room.effect.late_pan]
            } else {
                [room.direction, [0.0; 3]]
            };
            directional += u32::from(pans.iter().any(|pan| pan.iter().map(|axis| axis * axis).sum::<f32>() > 0.0001));
        }
        (rooms, directional)
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Release);
        self.thread.unpark();
        if let Some(handle) = self.benchmark_join.take() { let _ = handle.join(); }
    }
}
