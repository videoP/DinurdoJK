//! Bounded EAL effects transport. Native OpenAL work and teardown stay on a
//! dedicated thread. The playback callback only exchanges fixed-size blocks.
use crate::{
    eal::EalMap,
    eal_native::{NativeScene, SceneFrame},
};
use std::{
    cell::UnsafeCell,
    mem::MaybeUninit,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

pub mod benchmark;

pub const BLOCK_FRAMES: usize = 256;
pub const LATENCY_BLOCKS: u64 = 2;
const QUEUE_BLOCKS: usize = 8;

// Exactly one producer and one consumer, neither clonable. A release of write
// publishes a slot; a release of read permits reuse. Operations never wait,
// allocate, or acquire a mutex. The handles require &mut access to exchange data.
struct Ring<T: Copy + Send> {
    slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    read: AtomicUsize,
    write: AtomicUsize,
}
// SAFETY: slots are only accessed by their exclusive producer/consumer, and
// acquire/release counters prevent simultaneous access or reuse before reading.
unsafe impl<T: Copy + Send> Sync for Ring<T> {}
struct Producer<T: Copy + Send>(Arc<Ring<T>>);
struct Consumer<T: Copy + Send>(Arc<Ring<T>>);
fn ring<T: Copy + Send>() -> (Producer<T>, Consumer<T>) {
    let state = Arc::new(Ring {
        slots: (0..QUEUE_BLOCKS)
            .map(|_| UnsafeCell::new(MaybeUninit::uninit()))
            .collect::<Vec<_>>()
            .into_boxed_slice(),
        read: AtomicUsize::new(0),
        write: AtomicUsize::new(0),
    });
    (Producer(Arc::clone(&state)), Consumer(state))
}
impl<T: Copy + Send> Producer<T> {
    fn push(&mut self, value: T) -> bool {
        let write = self.0.write.load(Ordering::Relaxed);
        if write.wrapping_sub(self.0.read.load(Ordering::Acquire)) >= QUEUE_BLOCKS {
            return false;
        }
        // SAFETY: the consumer released this slot and cannot read until write is published.
        unsafe {
            (*self.0.slots[write % QUEUE_BLOCKS].get()).write(value);
        }
        self.0.write.store(write.wrapping_add(1), Ordering::Release);
        true
    }
}
impl<T: Copy + Send> Consumer<T> {
    fn pop(&mut self) -> Option<T> {
        let read = self.0.read.load(Ordering::Relaxed);
        if read == self.0.write.load(Ordering::Acquire) {
            return None;
        }
        // SAFETY: the producer published this slot and cannot reuse it before read is released.
        let value = unsafe { (*self.0.slots[read % QUEUE_BLOCKS].get()).assume_init_read() };
        self.0.read.store(read.wrapping_add(1), Ordering::Release);
        Some(value)
    }
}

#[derive(Clone, Copy)]
struct InputBlock {
    sequence: u64,
    enabled: bool,
    offline: bool,
    #[cfg(test)]
    samples: [f32; BLOCK_FRAMES],
    frame: SceneFrame,
}
#[derive(Clone, Copy)]
struct OutputBlock {
    sequence: u64,
    samples: [f32; BLOCK_FRAMES * 2],
}

/// `s_positionalAudioDebug` is on: the native scene records what it does with
/// each source. Off (the default), the worker checks this once per block.
static SAUERRACT_DEBUG_MASK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub fn set_sauerract_debug_mask(mask: u8) { SAUERRACT_DEBUG_MASK.store(mask, Ordering::Relaxed); }
pub(crate) fn sauerract_debug_mask() -> u8 { SAUERRACT_DEBUG_MASK.load(Ordering::Relaxed) }
static DEBUG: AtomicBool = AtomicBool::new(false);
static VERCIDIUM_LISTENER_PREVIEW: AtomicBool = AtomicBool::new(false);
static VERCIDIUM_SOURCE_PREVIEW: AtomicBool = AtomicBool::new(false);
static ECHO_DEBUG_PATHS: AtomicBool = AtomicBool::new(false);
pub fn set_debug(enabled: bool, listener_preview: bool, source_preview: bool, echo_paths: bool) {
    DEBUG.store(enabled, Ordering::Relaxed);
    VERCIDIUM_LISTENER_PREVIEW.store(enabled && listener_preview, Ordering::Relaxed);
    VERCIDIUM_SOURCE_PREVIEW.store(enabled && source_preview, Ordering::Relaxed);
    ECHO_DEBUG_PATHS.store(enabled && echo_paths, Ordering::Relaxed);
    if !enabled {
        publish_vercidium_debug(None);
    }
}
pub(crate) fn debug_enabled() -> bool { DEBUG.load(Ordering::Relaxed) }
pub(crate) fn echo_debug_paths() -> bool { ECHO_DEBUG_PATHS.load(Ordering::Relaxed) }
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) fn vercidium_preview_enabled() -> [bool; 2] {
    [VERCIDIUM_LISTENER_PREVIEW.load(Ordering::Relaxed), VERCIDIUM_SOURCE_PREVIEW.load(Ordering::Relaxed)]
}

/// One Vercidium emitter in the debug view (JKA units).
#[derive(Clone, Debug, Default)]
pub struct VercidiumDebugEmitter {
    /// EAL stream ID ([`crate::eal_native::EalDebugVoice::id`]); 0 the listener.
    pub id: u64,
    pub origin: [f32; 3],
    /// Occlusion low-pass from the listener's rays: low gain, highs ratio.
    pub gain: f32,
    pub hf: f32,
    /// Grouped reverb slot; negative none.
    pub group: i32,
    /// The listener's occlusion rays have reached it at least once.
    pub raytraced: bool,
    /// Latest SDK preview callback (not the audible simulation trails).
    pub bounces: Vec<([f32; 3], [f32; 3])>,
    /// Earlier preview callbacks, bounded by time and hit count, excluding latest.
    pub history_bounces: Vec<([f32; 3], [f32; 3])>,
    pub preview_callbacks: u64,
    pub preview_age_ms: Option<u64>,
    pub rays: i32,
    pub bounces_per_ray: i32,
    /// Where the SDK has the emitter (`vaEmitterGetPosition`, back in JKA units).
    pub sdk_origin: [f32; 3],
    /// `vaEmitterGetWithinWorldBounds`: outside emitters are not raytraced.
    pub within_world: bool,
    /// Has not cast its own reverb rays yet.
    pub initialising: bool,
    pub suspended: bool,
    /// The SDK's low-pass for this target as returned (gain LF, gain HF).
    pub raw_filter: Option<[f32; 2]>,
    /// Energy needed for full volume (`vaEmitterGetOcclusionEnergyCap` / permeation).
    pub occlusion_cap: f32,
    pub permeation_cap: f32,
    /// Trails (rays, bounces) and how many are refreshed per update.
    pub trails: (i32, i32),
    pub trail_refresh: i32,
}

/// One material in the Vercidium world.
#[derive(Clone, Debug, Default)]
pub struct VercidiumDebugMaterial {
    pub name: &'static str,
    pub triangles: usize,
    /// Closed brush shells (depth-based transmission) rather than open
    /// surfaces (flat transmission).
    pub solid: bool,
    /// Flat: share of energy lost per surface touched by a permeation ray.
    pub flat_lost_lf: f32,
    pub flat_lost_hf: f32,
    /// Solid: metres travelled inside before all LF / HF energy is lost.
    pub depth_lf: f32,
    pub depth_hf: f32,
}

/// Vercidium 3D simulation stats and visualisation rays, published by its
/// simulation thread while [`set_debug`] is on.
#[derive(Clone, Debug, Default)]
pub struct VercidiumDebug {
    /// `s_vercidiumWallLoss` as applied (0: SDK defaults).
    pub wall_loss: f32,
    pub rays_cast: i32,
    pub rays_last_second: i32,
    pub preparation_ms: f64,
    pub analysis_ms: f64,
    pub latency_ms: f64,
    pub materials: Vec<VercidiumDebugMaterial>,
    /// Latest SDK log messages, oldest first.
    pub log: Vec<String>,
    /// Average background raytracing time per update.
    pub raytracing_ms: f64,
    /// Average `vaWorldUpdate` time on the simulation thread.
    pub update_ms: f64,
    pub emitters: i32,
    /// Bounds reported by the SDK, in JKA units.
    pub world_bounds: [[f32; 3]; 2],
    /// (rays, bounces) per kind: listener occlusion and permeation, source reverb.
    pub occlusion: (i32, i32),
    pub permeation: (i32, i32),
    pub reverb: (i32, i32),
    pub authored_reverb: Option<i32>,
    pub listener_reverb: (i32, i32),
    /// (effect gain, relative send gain, decay seconds, reflections gain, late gain).
    pub reverb_slots: [Option<[f32; 5]>; 4],
    pub pending_tails: usize,
    pub listener: VercidiumDebugEmitter,
    pub sources: Vec<VercidiumDebugEmitter>,
}

impl VercidiumDebug {
    pub fn contains_bounce(&self, point: [f32; 3]) -> bool {
        let [min, max] = self.world_bounds;
        (0..3).all(|axis| point[axis] >= min[axis] - 1.0 && point[axis] <= max[axis] + 1.0)
    }
}

static VERCIDIUM_DEBUG: Mutex<Option<Arc<VercidiumDebug>>> = Mutex::new(None);

pub fn vercidium_viewer_installed() -> bool {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        // The menu checks the local SDK once per launch. Opening the viewer
        // rechecks the files before asking the simulation to load it.
        static INSTALLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *INSTALLED.get_or_init(|| crate::vercidium::check_viewer_files().is_ok())
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        false
    }
}

pub fn set_vercidium_viewer(enabled: bool) -> Result<(), String> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        crate::vercidium::set_viewer(enabled)
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        let _ = enabled;
        Err("Vercidium 3D requires Windows x64".into())
    }
}

/// `s_vercidiumWallLoss` (f32 bits): 0 keeps the SDK's flat-transmission
/// defaults; otherwise the share of energy every wall surface takes from a
/// permeation ray (low frequencies; highs at least as much).
static VERCIDIUM_WALL_LOSS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn vercidium_wall_loss() -> f32 { f32::from_bits(VERCIDIUM_WALL_LOSS.load(Ordering::Relaxed)) }
pub fn set_vercidium_wall_loss(value: f32) {
    VERCIDIUM_WALL_LOSS.store(value.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

static VERCIDIUM_SOURCE_RAYS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(64);
pub fn vercidium_source_rays() -> i32 { VERCIDIUM_SOURCE_RAYS.load(Ordering::Relaxed) }
pub fn set_vercidium_source_rays(value: i32) { VERCIDIUM_SOURCE_RAYS.store(value.clamp(1, 256), Ordering::Relaxed); }
static VERCIDIUM_SOURCE_BOUNCES: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(64);
pub fn vercidium_source_bounces() -> i32 { VERCIDIUM_SOURCE_BOUNCES.load(Ordering::Relaxed) }
pub fn set_vercidium_source_bounces(value: i32) { VERCIDIUM_SOURCE_BOUNCES.store(value.clamp(1, 128), Ordering::Relaxed); }
pub fn vercidium_source_reverb() -> (i32, i32) { (vercidium_source_rays(), vercidium_source_bounces()) }
static VERCIDIUM_LISTENER_RAYS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(64);
pub fn vercidium_listener_rays() -> i32 { VERCIDIUM_LISTENER_RAYS.load(Ordering::Relaxed) }
pub fn set_vercidium_listener_rays(value: i32) { VERCIDIUM_LISTENER_RAYS.store(value.clamp(1, 256), Ordering::Relaxed); }
static VERCIDIUM_LISTENER_BOUNCES: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(64);
pub fn vercidium_listener_bounces() -> i32 { VERCIDIUM_LISTENER_BOUNCES.load(Ordering::Relaxed) }
pub fn set_vercidium_listener_bounces(value: i32) { VERCIDIUM_LISTENER_BOUNCES.store(value.clamp(1, 128), Ordering::Relaxed); }
pub fn vercidium_listener_reverb() -> (i32, i32) { (vercidium_listener_rays(), vercidium_listener_bounces()) }

static VERCIDIUM_STRONGER_OBSTRUCTION: AtomicBool = AtomicBool::new(false);
#[cfg(all(windows, target_arch = "x86_64"))]
pub(crate) fn vercidium_stronger_obstruction() -> bool {
    VERCIDIUM_STRONGER_OBSTRUCTION.load(Ordering::Relaxed)
}
pub fn set_vercidium_stronger_obstruction(enabled: bool) {
    VERCIDIUM_STRONGER_OBSTRUCTION.store(enabled, Ordering::Relaxed);
}

/// `s_vercidiumPermeationCap` (f32 bits): 0 follows Obstruction strength;
/// other values override the permeation threshold for diagnosis.
static VERCIDIUM_PERMEATION_CAP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn vercidium_permeation_cap() -> f32 { f32::from_bits(VERCIDIUM_PERMEATION_CAP.load(Ordering::Relaxed)) }
pub fn set_vercidium_permeation_cap(value: f32) {
    VERCIDIUM_PERMEATION_CAP.store(value.clamp(0.0, 4.0).to_bits(), Ordering::Relaxed);
}
/// The latest Vercidium debug snapshot; None while it is off or not running.
pub fn vercidium_debug() -> Option<Arc<VercidiumDebug>> {
    // Only an Arc is exchanged under this lock; do not drop an entire overlay
    // frame merely because the publisher is swapping its snapshot.
    VERCIDIUM_DEBUG.lock().unwrap_or_else(|err| err.into_inner()).clone()
}
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
pub(crate) fn publish_vercidium_debug(debug: Option<VercidiumDebug>) {
    *VERCIDIUM_DEBUG.lock().unwrap_or_else(|err| err.into_inner()) = debug.map(Arc::new);
}

#[derive(Default)]
pub struct WorkerStatus {
    pub running: AtomicBool,
    pub underruns: AtomicU64,
    pub overflows: AtomicU64,
    pub max_render_us: AtomicU64,
    pub sources: AtomicU64,
    pub rooms: AtomicU64,
    pub filtered_sources: AtomicU64,
    pub diffracted_sources: AtomicU64,
    pub directional_rooms: AtomicU64,
    pub hrtf: AtomicBool,
    pub queue_starves: AtomicU64,
    pub restarts: AtomicU64,
    pub multi_processed: AtomicU64,
    pub buffer_reuse: AtomicU64,
    pub input_edge_bits: AtomicUsize,
    pub output_edge_bits: AtomicUsize,
    pub callback_underfeed_samples: AtomicU64,
    pub callback_dropped_samples: AtomicU64,
    pub transport: AtomicU64,
    pub hrtf_status: AtomicU64,
    pub(crate) ambience: Mutex<crate::echo_runtime::AmbienceScene>,
    pub(crate) weather: Mutex<jka_echofield::soundscape::Weather>,
    pub(crate) ambience_paused: AtomicBool,
    pub(crate) movers: Mutex<Arc<[crate::EchoMover]>>,
    pub(crate) river_contacts: Mutex<Option<(Instant, Vec<jka_echofield::world::Contact>)>>,
    /// VFS reader for Echofield recordings; the geometry worker takes it once.
    pub(crate) ambience_assets: Mutex<Option<jka_assets::pk3::AssetSearchPath>>,
    pub(crate) software_underwater: AtomicBool,
    pub(crate) echo_settings: Mutex<crate::EchoSettings>,
    pub(crate) doppler: Mutex<Option<std::collections::HashMap<u64, f32>>>,
    /// Where the player is (JKA space): the listener's doppler speed comes
    /// from it, not from the camera, which a third-person view swings round.
    pub(crate) listener_motion: Mutex<Option<[f32; 3]>>,
    /// Peak envelope of the scene output (f32 bits), for the debug panel.
    pub(crate) output_level: std::sync::atomic::AtomicU32,
    /// `s_positionalAudioDebug`: the native scene's latest per-source results,
    /// written by the worker only while [`set_debug`] is on.
    pub(crate) debug: Mutex<Option<Box<crate::eal_native::EalDebug>>>,
    /// `s_positionalAudioDebug`: the Echofield runtime's latest room profile
    /// and per-source results (only while [`set_debug`] is on).
    pub(crate) echo_debug: Mutex<Option<Arc<crate::echo_runtime::EchoDebug>>>,
    pub(crate) vercidium_ready: AtomicBool,
    pub(crate) sauerract_ready: AtomicBool,
    pub(crate) sauerract_error: Mutex<Option<String>>,
    pub(crate) sauerract_debug: Mutex<Option<Arc<crate::sauerract::DebugSnapshot>>>,
    pub(crate) vercidium_eal: AtomicBool,
    pub(crate) vercidium_error: Mutex<Option<String>>,
    pub(crate) benchmark: Option<benchmark::Telemetry>,
    pub(crate) benchmark_echo_timing: crate::audio::audiobench::StageTiming,
    pub(crate) benchmark_echo_epoch: AtomicU64,
    pub(crate) benchmark_echo_sequence: AtomicU64,
    offline_waiter: Mutex<Option<thread::Thread>>,
    benchmark_completion: Mutex<Option<mpsc::Receiver<()>>>,
    error: Mutex<Option<String>>,
}
impl WorkerStatus {
    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn wake_offline(&self) {
        if let Some(waiter) = self.offline_waiter.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            waiter.unpark();
        }
    }
    fn fail(&self, error: String) {
        *self.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(error);
        self.running.store(false, Ordering::Release);
    }
}

pub struct EalWorker {
    input: Producer<InputBlock>,
    output: Consumer<OutputBlock>,
    pending: [Option<OutputBlock>; QUEUE_BLOCKS],
    sequence: u64,
    stop: Arc<AtomicBool>,
    thread: thread::Thread,
    pub status: Arc<WorkerStatus>,
}
impl EalWorker {
    pub fn new(rate: u32, map: Arc<EalMap>) -> Result<Self, String> {
        Self::new_authored(rate, map, None, false)
    }
    pub fn new_authored(
        rate: u32,
        map: Arc<EalMap>,
        bsp: Option<crate::EchoGeometryInput>,
        offline: bool,
    ) -> Result<Self, String> {
        Self::new_inner(rate, Some(map), bsp, offline, false, None)
    }
    /// A silent worker transports the listener clock to the soundscape generator.
    /// No OpenAL device or EFX context is required for Vanilla/Steam Effects.
    pub fn new_soundscape(rate: u32, bsp: crate::EchoGeometryInput, offline: bool) -> Result<Self, String> {
        Self::spawn_with_status(move |status| {
            let mut echo = crate::echo_runtime::EchoRuntime::new(rate, bsp, false, offline, Arc::clone(&status), None)?;
            Ok(move |job: InputBlock| {
                if job.enabled && !status.ambience_paused.load(Ordering::Relaxed) {
                    echo.update(job.sequence, &job.frame, false, true)?;
                }
                Ok([0.0; BLOCK_FRAMES * 2])
            })
        })
    }
    pub fn new_echo(rate: u32, bsp: crate::EchoGeometryInput, offline: bool) -> Result<Self, String> {
        Self::new_echo_guided(rate, bsp, offline, None)
    }
    pub fn new_echo_guided(rate: u32, bsp: crate::EchoGeometryInput, offline: bool, hints: Option<Arc<EalMap>>) -> Result<Self, String> {
        Self::new_inner(rate, None, Some(bsp), offline, false, hints)
    }
    #[cfg(all(windows, target_arch = "x86_64"))]
    pub fn new_vercidium(rate: u32, bsp: Option<crate::EchoGeometryInput>, offline: bool, eal: Option<Arc<EalMap>>) -> Result<Self, String> {
        Self::new_inner(rate, None, bsp, offline, true, eal)
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    pub fn new_vercidium(_: u32, _: Option<crate::EchoGeometryInput>, _: bool, _: Option<Arc<EalMap>>) -> Result<Self, String> {
        Err("Vercidium 3D currently requires Windows x64".into())
    }
    fn new_inner(rate:u32,map:Option<Arc<EalMap>>,bsp:Option<crate::EchoGeometryInput>,offline:bool,vercidium_mode:bool,hints:Option<Arc<EalMap>>)->Result<Self,String>{
        Self::new_inner_config(rate, map, bsp, offline, vercidium_mode, hints, None)
    }
    pub fn new_sauerract(rate: u32, bsp: Option<crate::EchoGeometryInput>, offline: bool) -> Result<Self, String> {
        #[cfg(windows)]
        { Self::new_inner_routed(rate, None, bsp, offline, false, true, None, None) }
        #[cfg(not(windows))]
        { let _ = (rate, bsp, offline); Err("Sauerract requires the Windows OpenAL backend".into()) }
    }
    fn new_inner_config(rate:u32,map:Option<Arc<EalMap>>,bsp:Option<crate::EchoGeometryInput>,offline:bool,vercidium_mode:bool,hints:Option<Arc<EalMap>>,config:Option<benchmark::Config>)->Result<Self,String>{
        Self::new_inner_routed(rate,map,bsp,offline,vercidium_mode,false,hints,config)
    }
    fn new_inner_routed(rate:u32,map:Option<Arc<EalMap>>,bsp:Option<crate::EchoGeometryInput>,offline:bool,vercidium_mode:bool,sauerract_mode:bool,hints:Option<Arc<EalMap>>,config:Option<benchmark::Config>)->Result<Self,String>{
        Self::spawn_config(config, move |status| {
            let strict = status.benchmark.is_some();
            let independent_acoustics = vercidium_mode || sauerract_mode;
            let static_reverb = map.is_none() && !independent_acoustics;
            let mut scene = if let Some(map) = map {
                NativeScene::new(rate, &map)?
            } else {
                NativeScene::new_echo(rate)?
            };
            #[cfg(all(windows, target_arch = "x86_64"))]
            let mut vercidium = if vercidium_mode {
                let runtime = bsp.clone().ok_or_else(|| "no BSP acoustic geometry for this map".to_owned())
                    .and_then(|geometry| crate::vercidium::Runtime::new(geometry, rate, offline, hints.clone(), strict));
                match runtime {
                    Ok(runtime) => Some(runtime),
                    Err(error) if strict => return Err(error),
                    Err(error) => {
                        *status.vercidium_error.lock().unwrap_or_else(|err| err.into_inner()) = Some(error);
                        None
                    }
                }
            } else {
                None
            };
            #[cfg(windows)]
            let mut sauerract = if sauerract_mode {
                match bsp.clone().ok_or_else(|| "no BSP acoustic geometry for this map".to_owned()).and_then(|input| crate::sauerract::Runtime::new(input, rate, Arc::clone(&status))) {
                    Ok(runtime) => Some(runtime),
                    Err(error) => { *status.sauerract_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(error); None }
                }
            } else { None };
            let dry_3d = independent_acoustics.then(|| {
                crate::eal_native::EchoFrame::new(jka_echofield::reverb::base_slots(0.0, 1.0, 0.0))
            });
            // In Vercidium mode EchoField only provides its optional soundscape.
            let mut pending_soundscape = if independent_acoustics { bsp.clone() } else { None };
            let mut echo = bsp.filter(|_| !independent_acoustics).map(|bsp| {
                crate::echo_runtime::EchoRuntime::new(rate, bsp, static_reverb, offline, Arc::clone(&status), hints)
            }).transpose()?;
            let mut previous_sequence: Option<u64> = None;
            let mut debug_applied = false;
            // s_acousticReverbLevel scratch: reused, never allocated per block.
            let mut level_frame: Option<Box<crate::eal_native::EchoFrame>> = None;
            Ok(
                move |job: InputBlock| -> Result<[f32; BLOCK_FRAMES * 2], String> {
                    let mut output = [0.0; BLOCK_FRAMES * 2];
                    if strict && (job.frame.debug_mode != 0 || job.frame.acoustic_stem != 0) {
                        return Err("benchmark cannot render diagnostic PCM or isolated stem".into());
                    }
                    let debug = DEBUG.load(Ordering::Relaxed);
                    let native_debug = debug || strict;
                    if native_debug != debug_applied {
                        scene.set_debug(native_debug);
                        debug_applied = native_debug;
                    }
                    let mut frame = job.frame;
                    if !job.enabled {
                        for voice in &mut frame.voices {
                            voice.active = 0;
                            voice.id = 0;
                        }
                    }
                    // Advance native effect time after missed blocks instead of
                    // replaying old source PCM. Recovery is bounded.
                    if let Some(previous) = previous_sequence {
                        let missing = job
                            .sequence
                            .saturating_sub(previous + 1)
                            .min(QUEUE_BLOCKS as u64);
                        let mut silent = frame;
                        for voice in &mut silent.voices {
                            voice.pcm.fill(0.0);
                        }
                        for _ in 0..missing {
                            let snapshot = echo.as_ref().map(|echo| echo.latest());
                            #[cfg(all(windows, target_arch = "x86_64"))]
                            let snapshot = if vercidium_mode {
                                vercidium.as_ref().map(|runtime| runtime.latest())
                            } else {
                                snapshot
                            };
                            #[cfg(windows)]
                            let snapshot = if sauerract_mode { sauerract.as_ref().map(|runtime| runtime.latest()) } else { snapshot };
                            if let Some(snapshot) = snapshot.or(dry_3d.as_ref()) {
                                scene.render_echo(&silent, snapshot, &mut output)?;
                            } else {
                                scene.render(&silent, &mut output)?;
                            }
                        }
                    }
                    previous_sequence = Some(job.sequence);
                    // PCM reference bypasses OpenAL, EAX and EalMan, but keeps
                    // the EAL per-source sample clocks, worker queue and
                    // Native playback/crossfade entirely unchanged. Test this
                    // before changing EAX or audio-device buffering.
                    let mut stats = if frame.debug_mode == 1 {
                        let mut stats = crate::eal_native::SceneStats::default();
                        for voice in &frame.voices {
                            if voice.active == 0 || voice.active == 3 {
                                continue;
                            }
                            stats.sources += 1;
                            for (i, &sample) in voice.pcm.iter().enumerate() {
                                output[2 * i] += sample * 0.5;
                                output[2 * i + 1] += sample * 0.5;
                            }
                        }
                        stats
                    } else {
                        if pending_soundscape.is_some()
                            && status.echo_settings.try_lock().is_ok_and(|settings| settings.enhancements)
                        {
                            if let Some(bsp) = pending_soundscape.take() {
                                match crate::echo_runtime::EchoRuntime::new(rate, bsp, false, offline, Arc::clone(&status), None) {
                                    Ok(runtime) => echo = Some(runtime),
                                    Err(error) if strict => return Err(error),
                                    Err(error) => eprintln!("ECHOFIELD AMBIENCE: {error}"),
                                }
                            }
                        }
                        let mut snapshot = None;
                        let mut geometry_failed = false;
                        if let Some(runtime) = &mut echo {
                            let effects_needed = !independent_acoustics || status.echo_settings.try_lock().map_or(true, |s| s.enhancements);
                            if effects_needed && job.enabled && !status.ambience_paused.load(Ordering::Relaxed) {
                                match runtime.update(job.sequence, &frame, status.hrtf.load(Ordering::Relaxed), independent_acoustics) {
                                    Ok(result) => snapshot = Some(result),
                                    Err(error) if static_reverb || strict => return Err(error),
                                    Err(error) => {
                                        eprintln!("ECHOFIELD AMBIENCE: {error}");
                                        geometry_failed = true;
                                    }
                                }
                            } else {
                                snapshot = Some(runtime.latest());
                            }
                        }
                        #[cfg(all(windows, target_arch = "x86_64"))]
                        if vercidium_mode {
                            if let Some(runtime) = vercidium.as_mut().filter(|_| !status.ambience_paused.load(Ordering::Relaxed)) {
                                match runtime.update(job.sequence, &frame, status.vercidium_eal.load(Ordering::Relaxed), &status.movers) {
                                    Ok(ready) => status.vercidium_ready.store(ready, Ordering::Release),
                                    Err(error) if strict => return Err(error),
                                    Err(error) => {
                                        eprintln!("VERCIDIUM: {error}; using dry 3D playback");
                                        *status.vercidium_error.lock().unwrap_or_else(|err| err.into_inner()) = Some(error);
                                        status.vercidium_ready.store(false, Ordering::Release);
                                        vercidium = None;
                                    }
                                }
                            }
                            snapshot = vercidium.as_ref().map(|runtime| runtime.latest());
                        }
                        #[cfg(windows)]
                        if sauerract_mode {
                            snapshot = sauerract.as_mut().map(|runtime| runtime.update(job.sequence, &frame));
                        }
                        if let Some(bench) = &status.benchmark {
                            if let Some(snapshot) = snapshot {
                                let epoch = status.benchmark_echo_epoch.load(Ordering::Relaxed);
                                let epoch = epoch.checked_sub(1);
                                #[cfg(all(windows, target_arch = "x86_64"))]
                                let epoch = if vercidium_mode { vercidium.as_ref().and_then(|runtime| runtime.latest_sequence()) } else { epoch };
                                // The snapshot can be older than the submitted block in realtime.
                                bench.record(job.sequence, job.sequence, "acoustics", serde_json::json!({
                                    "extensions":{"applied_snapshot":{"result_epoch":epoch,
                                        "epoch_unit":if vercidium_mode {"native_block"} else {"20hz_tick"},
                                        "result_age_ms":if vercidium_mode {epoch.map(|seq| job.sequence.saturating_sub(seq) as f64 * BLOCK_FRAMES as f64 * 1000.0 / rate as f64)} else { status.benchmark_echo_sequence.load(Ordering::Relaxed).checked_sub(1).map(|seq| job.sequence.saturating_sub(seq) as f64 * BLOCK_FRAMES as f64 * 1000.0 / rate as f64) },
                                        "frame":benchmark::echo_frame_snapshot(snapshot)}}}));
                            }
                            #[cfg(all(windows, target_arch = "x86_64"))]
                            if let Some(runtime) = vercidium.as_ref() {
                                if let Some(epoch) = runtime.latest_sequence() {
                                    bench.record(job.sequence, epoch, "acoustics", runtime.benchmark_snapshot(job.sequence));
                                }
                            }
                        }
                        let level = acoustic_reverb_level();
                        let snapshot = match snapshot.or(dry_3d.as_ref()) {
                            Some(base) if level != 1.0 => {
                                let scaled = level_frame.get_or_insert_with(|| Box::new(base.clone()));
                                (**scaled).clone_from(base);
                                for slot in &mut scaled.slots {
                                    slot.reflections_gain = (slot.reflections_gain * level).min(3.16);
                                    slot.late_gain = (slot.late_gain * level).min(10.0);
                                }
                                Some(&**scaled)
                            }
                            other => other,
                        };
                        let stats = if let Some(snapshot) = snapshot {
                            let mut stats = scene.render_echo(&frame, snapshot, &mut output)?;
                            #[cfg(all(windows, target_arch = "x86_64"))]
                            if vercidium_mode {
                                (stats.rooms, stats.directional_rooms) = vercidium.as_ref()
                                    .map_or((0, 0), crate::vercidium::Runtime::room_counts);
                            }
                            if sauerract_mode {
                                stats.rooms = if snapshot.slot_gain[0] > 0.0 && snapshot.slots[0].gain > 0.0 { 1 } else { 0 };
                                stats.directional_rooms = 0;
                            }
                            stats
                        } else {
                            scene.render(&frame, &mut output)?
                        };
                        if geometry_failed {
                            echo = None;
                        }
                        stats
                    };
                    if let Some(bench) = &status.benchmark {
                        let mut native = crate::eal_native::EalDebug::zeroed();
                        scene.debug(&mut native);
                        bench.record(job.sequence, job.sequence, "acoustics", benchmark::native_snapshot(&frame, &stats, &native));
                    }
                    if debug {
                        // Skipped when the game thread is reading it.
                        if let Ok(mut slot) = status.debug.try_lock() {
                            scene.debug(slot.get_or_insert_with(crate::eal_native::EalDebug::zeroed));
                        }
                    }
                    status
                        .sources
                        .store(stats.sources as u64, Ordering::Relaxed);
                    if static_reverb && echo.as_ref().is_some_and(|echo| !echo.is_ready()) {
                        stats.rooms = 0;
                    }
                    status.rooms.store(stats.rooms as u64, Ordering::Relaxed);
                    status
                        .filtered_sources
                        .store(stats.filtered_sources as u64, Ordering::Relaxed);
                    status
                        .diffracted_sources
                        .store(stats.diffracted_sources as u64, Ordering::Relaxed);
                    status
                        .directional_rooms
                        .store(stats.directional_rooms as u64, Ordering::Relaxed);
                    status.hrtf.store(stats.hrtf != 0, Ordering::Relaxed);
                    status
                        .callback_underfeed_samples
                        .store(stats.callback_underfeed_samples, Ordering::Relaxed);
                    status
                        .callback_dropped_samples
                        .store(stats.callback_dropped_samples, Ordering::Relaxed);
                    status
                        .transport
                        .store(u64::from(stats.transport), Ordering::Relaxed);
                    status
                        .hrtf_status
                        .store(u64::from(stats.hrtf_status), Ordering::Relaxed);
                    status
                        .queue_starves
                        .store(u64::from(stats.queue_starves), Ordering::Relaxed);
                    status
                        .restarts
                        .store(u64::from(stats.restarts), Ordering::Relaxed);
                    status
                        .multi_processed
                        .store(u64::from(stats.multi_processed), Ordering::Relaxed);
                    status
                        .buffer_reuse
                        .store(u64::from(stats.buffer_reuse), Ordering::Relaxed);
                    status
                        .input_edge_bits
                        .store(stats.input_edge_max.to_bits() as usize, Ordering::Relaxed);
                    status
                        .output_edge_bits
                        .store(stats.output_edge_max.to_bits() as usize, Ordering::Relaxed);
                    Ok(output)
                },
            )
        })
    }

    #[cfg(test)]
    pub fn test_silent() -> Self {
        Self::spawn(|| {
            let mut previous = [0.0; BLOCK_FRAMES * 2];
            Ok(move |job: InputBlock| {
                let mut output = [0.0; BLOCK_FRAMES * 2];
                for voice in &job.frame.voices {
                    if voice.active != 0 {
                        for i in 0..BLOCK_FRAMES {
                            output[i * 2] += voice.pcm[i];
                            output[i * 2 + 1] += voice.pcm[i];
                        }
                    }
                }
                Ok(std::mem::replace(&mut previous, output))
            })
        })
        .unwrap()
    }

    #[cfg(test)]
    fn spawn<F, P>(setup: F) -> Result<Self, String>
    where
        F: FnOnce() -> Result<P, String> + Send + 'static,
        P: FnMut(InputBlock) -> Result<[f32; BLOCK_FRAMES * 2], String> + 'static,
    {
        Self::spawn_with_status(move |_| setup())
    }

    fn spawn_with_status<F, P>(setup: F) -> Result<Self, String>
    where
        F: FnOnce(Arc<WorkerStatus>) -> Result<P, String> + Send + 'static,
        P: FnMut(InputBlock) -> Result<[f32; BLOCK_FRAMES * 2], String> + 'static,
    {
        Self::spawn_config(None, setup)
    }

    fn spawn_config<F, P>(config: Option<benchmark::Config>, setup: F) -> Result<Self, String>
    where
        F: FnOnce(Arc<WorkerStatus>) -> Result<P, String> + Send + 'static,
        P: FnMut(InputBlock) -> Result<[f32; BLOCK_FRAMES * 2], String> + 'static,
    {
        let (input, mut requests) = ring::<InputBlock>();
        let (mut replies, output) = ring::<OutputBlock>();
        let (completion_tx, completion_rx) = if config.is_some() {
            let (tx, rx) = mpsc::sync_channel(1);
            (Some(tx), Some(rx))
        } else { (None, None) };
        let status = Arc::new(WorkerStatus { benchmark: config.map(benchmark::Telemetry::new),
            benchmark_completion: Mutex::new(completion_rx), ..WorkerStatus::default() });
        if let Some(config) = config {
            *status.echo_settings.lock().unwrap_or_else(|e| e.into_inner()) = config.echo_settings;
            status.vercidium_eal.store(config.use_eal, Ordering::Relaxed);
        }
        let worker_status = Arc::clone(&status);
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let (ready, initialized) = mpsc::sync_channel(1);
        let handle = thread::Builder::new()
            .name("eal-effects".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                // P may contain !Send OpenAL handles; it is constructed here and
                // never crosses a thread boundary, including during cleanup.
                let mut process = match setup(Arc::clone(&worker_status)) {
                    Ok(process) => process,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return;
                    }
                };
                worker_status.running.store(true, Ordering::Release);
                if ready.send(Ok(())).is_err() {
                    return;
                }
                while !worker_stop.load(Ordering::Acquire) {
                    let Some(job) = requests.pop() else {
                        thread::park();
                        continue;
                    };
                    let cycle_start = worker_status.benchmark.as_ref().and_then(|_| crate::audio::audiobench::thread_cycles());
                    let started = Instant::now();
                    let samples = match process(job) {
                        Ok(samples) => samples,
                        Err(error) => {
                            worker_status.fail(error);
                            if job.offline { worker_status.wake_offline(); }
                            break;
                        }
                    };
                    let elapsed = started.elapsed().as_micros() as u64;
                    worker_status.max_render_us.fetch_max(elapsed, Ordering::Relaxed);
                    if let Some(bench) = &worker_status.benchmark {
                        bench.record(job.sequence, job.sequence, "performance", serde_json::json!({
                            "worker_wall_us":elapsed,"worker_cpu_us":null,"worker_thread_cycles":crate::audio::audiobench::cycle_delta(cycle_start),"voice_count":worker_status.sources.load(Ordering::Relaxed),
                            "underruns":worker_status.underruns.load(Ordering::Relaxed),
                            "extensions":{"overflows":worker_status.overflows.load(Ordering::Relaxed)}}));
                    }
                    if !replies.push(OutputBlock {
                        sequence: job.sequence,
                        samples,
                    }) {
                        worker_status.overflows.fetch_add(1, Ordering::Relaxed);
                    }
                    if job.offline { worker_status.wake_offline(); }
                }
                worker_status.running.store(false, Ordering::Release);
                // For benchmark teardown, acknowledge only after the renderer
                // and its geometry owners have actually been dropped.
                drop(process);
                if let Some(tx) = completion_tx { let _ = tx.send(()); }
            })
            .map_err(|e| format!("cannot start EAL effects worker: {e}"))?;
        let thread = handle.thread().clone();
        match initialized.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => Ok(Self {
                input,
                output,
                pending: [None; QUEUE_BLOCKS],
                sequence: 0,
                stop,
                thread,
                status,
            }),
            Ok(Err(error)) => {
                stop.store(true, Ordering::Release);
                thread.unpark();
                Err(error)
            }
            Err(error) => {
                stop.store(true, Ordering::Release);
                thread.unpark();
                Err(format!("EAL worker initialization failed: {error}"))
            }
        }
    }

    pub fn process_scene(
        &mut self,
        frame: SceneFrame,
        enabled: bool,
        output: &mut [f32; BLOCK_FRAMES * 2],
        offline: bool,
    ) -> bool {
        self.exchange(
            InputBlock {
                sequence: 0,
                offline,
                #[cfg(test)]
                samples: [0.0; BLOCK_FRAMES],
                enabled,
                frame,
            },
            output,
            offline,
        )
    }

    #[cfg(test)]
    pub fn process(
        &mut self,
        samples: [f32; BLOCK_FRAMES],
        _environment: i32,
        enabled: bool,
        output: &mut [f32; BLOCK_FRAMES * 2],
        offline: bool,
    ) -> bool {
        let mut frame = SceneFrame::silent();
        frame.voices[0].active = 1;
        frame.voices[0].id = 1;
        frame.voices[0].position = [100.0, 0.0, 0.0];
        frame.voices[0].pcm = samples;
        self.exchange(
            InputBlock {
                sequence: 0,
                offline,
                samples,
                enabled,
                frame,
            },
            output,
            offline,
        )
    }

    fn exchange(
        &mut self,
        mut input: InputBlock,
        output: &mut [f32; BLOCK_FRAMES * 2],
        offline: bool,
    ) -> bool {
        let enabled = input.enabled;
        output.fill(0.0);
        let sequence = self.sequence;
        self.sequence = self.sequence.wrapping_add(1);
        self.receive(sequence);
        if offline {
            *self.status.offline_waiter.lock().unwrap_or_else(|e| e.into_inner()) = Some(thread::current());
        }
        if self.status.running.load(Ordering::Acquire) {
            input.sequence = sequence;
            if !self.input.push(input) {
                self.status.overflows.fetch_add(1, Ordering::Relaxed);
                if offline { self.status.fail("EAL offline request queue full".into()); }
            } else {
                // Wake without waiting for the worker; no timer-resolution
                // assumptions are needed for Windows playback deadlines.
                self.thread.unpark();
            }
        }
        // Offline export advances its software mixer faster than wall time.
        // Wait only in that mode; physical playback always takes the path below.
        if offline {
            let deadline = Instant::now() + Duration::from_secs(5);
            while self.status.running.load(Ordering::Acquire) {
                self.receive(sequence);
                if self.pending[sequence as usize % QUEUE_BLOCKS].as_ref().is_some_and(|block| block.sequence == sequence) {
                    break;
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    self.status.fail("EAL offline renderer timed out".into());
                    break;
                }
                // Reply publication unparks this thread; timeout is only a bound.
                thread::park_timeout(remaining);
            }
            *self.status.offline_waiter.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if !self.status.running.load(Ordering::Acquire) { return false; }
        }
        if sequence >= LATENCY_BLOCKS && self.status.running.load(Ordering::Acquire) {
            let wanted = sequence - LATENCY_BLOCKS;
            let slot = &mut self.pending[wanted as usize % QUEUE_BLOCKS];
            if slot.as_ref().is_some_and(|block| block.sequence == wanted) {
                *output = slot.take().unwrap().samples;
                return true;
            } else if enabled {
                self.status.underruns.fetch_add(1, Ordering::Relaxed);
            }
        }
        sequence < LATENCY_BLOCKS || !enabled
    }
    fn receive(&mut self, sequence: u64) {
        for _ in 0..QUEUE_BLOCKS {
            let Some(reply) = self.output.pop() else {
                break;
            };
            if reply.sequence + LATENCY_BLOCKS >= sequence {
                self.pending[reply.sequence as usize % QUEUE_BLOCKS] = Some(reply);
            }
        }
    }
}
impl Drop for EalWorker {
    fn drop(&mut self) {
        // No join or native destruction in the audio callback. The worker owns
        // all native handles and releases them after observing this flag.
        self.stop.store(true, Ordering::Release);
        self.thread.unpark();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ring_bounds_and_wraparound_preserve_order() {
        let (mut producer, mut consumer) = ring::<usize>();
        for cycle in 0..100 {
            for i in 0..QUEUE_BLOCKS {
                assert!(producer.push(cycle * QUEUE_BLOCKS + i));
            }
            assert!(!producer.push(999));
            for i in 0..QUEUE_BLOCKS {
                assert_eq!(consumer.pop(), Some(cycle * QUEUE_BLOCKS + i));
            }
            assert_eq!(consumer.pop(), None);
        }
    }
    #[test]
    fn ring_exchanges_blocks_across_threads() {
        let (mut producer, mut consumer) = ring::<usize>();
        let worker = thread::spawn(move || {
            for value in 0..100_000 {
                while !producer.push(value) {
                    thread::yield_now();
                }
            }
        });
        for value in 0..100_000 {
            loop {
                if let Some(got) = consumer.pop() {
                    assert_eq!(got, value);
                    break;
                }
                thread::yield_now();
            }
        }
        worker.join().unwrap();
    }
    #[test]
    fn slow_renderer_never_blocks_callback_and_does_not_replay_late_audio() {
        let mut worker = EalWorker::spawn(|| {
            Ok(|job: InputBlock| {
                thread::sleep(Duration::from_millis(100));
                Ok([job.sequence as f32 + 1.0; BLOCK_FRAMES * 2])
            })
        })
        .unwrap();
        let mut output = [0.0; BLOCK_FRAMES * 2];
        let started = Instant::now();
        for _ in 0..20 {
            worker.process([0.0; BLOCK_FRAMES], -1, true, &mut output, false);
        }
        assert!(started.elapsed() < Duration::from_millis(50));
        assert!(worker.status.underruns.load(Ordering::Relaxed) > 0);
        thread::sleep(Duration::from_millis(120));
        worker.process([0.0; BLOCK_FRAMES], -1, true, &mut output, false);
        assert!(output.iter().all(|&v| v == 0.0));
    }
    #[test]
    fn offline_render_preserves_fixed_latency_without_scheduler_underruns() {
        let mut worker =
            EalWorker::spawn(|| Ok(|job: InputBlock| Ok([job.samples[0]; BLOCK_FRAMES * 2])))
                .unwrap();
        let mut output = [0.0; BLOCK_FRAMES * 2];
        for sequence in 0..20 {
            worker.process(
                [sequence as f32 + 1.0; BLOCK_FRAMES],
                -1,
                true,
                &mut output,
                true,
            );
            let expected = if sequence < LATENCY_BLOCKS {
                0.0
            } else {
                (sequence - LATENCY_BLOCKS) as f32 + 1.0
            };
            assert!(output.iter().all(|&v| v == expected));
        }
        assert_eq!(worker.status.underruns.load(Ordering::Relaxed), 0);
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "requires EAL_TEST_OPENAL_DLL and EAL_TEST_MAP"]
    fn native_worker_handles_room_changes_and_live_deadlines() {
        let path = std::env::var_os("EAL_TEST_MAP").expect("EAL_TEST_MAP");
        let map = Arc::new(EalMap::decode(&std::fs::read(path).unwrap()).unwrap());
        let mut worker = EalWorker::new(48000, map).unwrap();
        let mut output = [0.0; BLOCK_FRAMES * 2];
        let mut energy = 0.0f64;
        for sequence in 0..160 {
            let samples = std::array::from_fn(|i| {
                ((sequence * BLOCK_FRAMES + i) as f32 * 440.0 * std::f32::consts::TAU / 48000.0)
                    .sin()
                    * 0.05
            });
            worker.process(
                samples,
                if sequence / 32 % 2 == 0 { -1 } else { 0 },
                !(100..120).contains(&sequence),
                &mut output,
                true,
            );
            assert!(output.iter().all(|value| value.is_finite()));
            energy += output.iter().map(|&v| (v as f64).powi(2)).sum::<f64>();
        }
        assert!(energy > 0.000001);
        assert_eq!(worker.status.underruns.load(Ordering::Relaxed), 0);
        assert!(worker.status.error().is_none());
        let mut max_callback_us = 0;
        for _ in 0..80 {
            let started = Instant::now();
            worker.process([0.01; BLOCK_FRAMES], 0, true, &mut output, false);
            max_callback_us = max_callback_us.max(started.elapsed().as_micros());
            thread::sleep(Duration::from_micros(5333));
        }
        println!("Native EAL worker: max callback {max_callback_us} us, max render {} us, {} underruns, {} dropped blocks",
            worker.status.max_render_us.load(Ordering::Relaxed), worker.status.underruns.load(Ordering::Relaxed),
            worker.status.overflows.load(Ordering::Relaxed));
        assert!(worker.status.error().is_none());
        assert_eq!(worker.status.overflows.load(Ordering::Relaxed), 0);
    }
}

/// `s_acousticReverbLevel`: scales the reverb (reflections and late gain) the
/// native renderer gets from EchoField, Vercidium or authored EAX rooms. 1 is
/// unchanged; realism tests found their rooms too dry (C50 10-30 dB high).
static ACOUSTIC_REVERB_LEVEL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x4080_0000); // 4.0
pub fn acoustic_reverb_level() -> f32 { f32::from_bits(ACOUSTIC_REVERB_LEVEL.load(Ordering::Relaxed)) }
pub fn set_acoustic_reverb_level(level: f32) {
    let level = if level.is_finite() { level.clamp(0.0, 8.0) } else { 1.0 };
    ACOUSTIC_REVERB_LEVEL.store(level.to_bits(), Ordering::Relaxed);
}
/// Opt-in reference material mode, latched when the Vercidium world is built.
static SHARED_ACOUSTIC_MATERIALS: AtomicBool = AtomicBool::new(false);
pub fn shared_acoustic_materials() -> bool { SHARED_ACOUSTIC_MATERIALS.load(Ordering::Relaxed) }
pub fn set_shared_acoustic_materials(on: bool) { SHARED_ACOUSTIC_MATERIALS.store(on, Ordering::Relaxed); }
/// `s_vercidiumReferenceAbsorption`: keep Vercidium's native materials and
/// depth transmission, but give them the Steam reference absorption, so room
/// decay follows the same surface data. Latched when the world is built.
static VERCIDIUM_REFERENCE_ABSORPTION: AtomicBool = AtomicBool::new(true);
pub fn vercidium_reference_absorption() -> bool { VERCIDIUM_REFERENCE_ABSORPTION.load(Ordering::Relaxed) }
pub fn set_vercidium_reference_absorption(on: bool) { VERCIDIUM_REFERENCE_ABSORPTION.store(on, Ordering::Relaxed); }
