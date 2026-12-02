//! C ABI to the statically linked EalMan/OpenAL scene. Created, used and dropped
//! exclusively by the EAL worker; no native object crosses an audio thread.
pub const MAX_SOURCES: usize = 96;
pub const FRAMES: usize = 256;
/// Native PCM input keeps one block ahead to retain continuous filter history.
pub const PREROLL_BLOCKS: u64 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VoiceBlock {
    pub id: u64,
    pub position: [f32; 3],
    /// 0 inactive, 1 world source, 2 soundscape, 3 listener-relative wet-only.
    pub active: u32,
    pub name: [u8; 96],
    pub pcm: [f32; FRAMES],
    pub max_distance: f32,
    pub ambience_gain_hf: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SceneFrame {
    pub listener: [f32; 3],
    pub ahead: [f32; 3],
    pub up: [f32; 3],
    pub hrtf: u32,
    /// 0=EAX callback (queue fallback); 1=PCM; 2..6=queue diagnostics;
    /// 7=forced EAX callback; 8=callback tone; 9=legacy EAX queue.
    pub debug_mode: u32,
    pub acoustic_stem: u32, // consumes existing alignment padding
    pub voices: [VoiceBlock; MAX_SOURCES],
}
// Enforce Rust/C++ ABI layout at compile time (native/eal_scene.cpp also asserts).
const _: [(); 1152] = [(); std::mem::size_of::<VoiceBlock>()];
const _: [(); 110640] = [(); std::mem::size_of::<SceneFrame>()];

impl SceneFrame {
    pub fn silent() -> Self {
        // All fields are numeric; zero is valid even for inactive voice slots.
        let mut frame: Self = unsafe { std::mem::zeroed() };
        frame.ahead = [1.0, 0.0, 0.0];
        frame.up = [0.0, 0.0, 1.0];
        frame
    }
}
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct SceneStats {
    pub sources: u32,
    pub rooms: u32,
    pub filtered_sources: u32,
    pub diffracted_sources: u32,
    pub directional_rooms: u32,
    pub hrtf: u32,
    pub queue_starves: u32,
    pub restarts: u32,
    pub multi_processed: u32,
    pub buffer_reuse: u32,
    pub input_edge_max: f32,
    pub output_edge_max: f32,
    pub callback_underfeed_samples: u64,
    pub callback_dropped_samples: u64,
    /// 0=raw PCM reference, 1=callback transport, 2=legacy queue.
    pub transport: u32,
    pub hrtf_status: u32,
}

const _: [(); 72] = [(); std::mem::size_of::<SceneStats>()];

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EchoVoice {
    pub id: u64,
    pub position: [f32; 3],
    pub direct_gain: f32,
    pub direct_cutoff: f32,
    pub send_gain: [f32; 4],
    pub send_cutoff: [f32; 4],
    pub redirected: u32,
    /// Delayed early reflections only: unit vectors from the listener
    /// in JKA axes, each played by a satellite
    /// source with its own direct filter and no reverb send.
    pub paths: u32,
    pub path_start: u32,
    pub source_rays: u32,
}
/// Shared satellite budget. Keep in sync with native/eal_scene.h.
pub const ECHO_PATHS: usize = 128;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EchoPath {
    pub direction: [f32; 3],
    pub gain: f32,
    pub cutoff: f32,
    pub delay: f32,
}
#[repr(C)]
#[derive(Clone)]
pub struct EchoFrame {
    pub slots: [jka_echofield::reverb::ReverbSlot; 4],
    pub slot_gain: [f32; 4],
    pub voices: [EchoVoice; MAX_SOURCES],
    pub paths: [EchoPath; ECHO_PATHS],
    pub disable_authored_diffraction: u32,
    /// s_echoFieldDirectionSmoothing, seconds.
    pub direction_smoothing: f32,
    /// Maximum reflection delay in ms. Zero keeps the PCM history off.
    pub early_reflection_window_ms: u32,
    /// Allow newly resolved filters and sends to reach queued final PCM.
    pub update_draining_sources: u32,
}
impl EchoFrame {
    pub fn new(slots: [jka_echofield::reverb::ReverbSlot; 4]) -> Self {
        Self {
            slots,
            slot_gain: [1.0; 4],
            voices: [EchoVoice::default(); MAX_SOURCES],
            paths: [EchoPath::default(); ECHO_PATHS],
            disable_authored_diffraction: 0,
            direction_smoothing: 0.0,
            early_reflection_window_ms: 0,
            update_draining_sources: 0,
        }
    }
}
const _: [(); 108] = [(); std::mem::size_of::<jka_echofield::reverb::ReverbSlot>()];
const _: [(); 80] = [(); std::mem::size_of::<EchoVoice>()];
const _: [(); 24] = [(); std::mem::size_of::<EchoPath>()];
const _: [(); 11216] = [(); std::mem::size_of::<EchoFrame>()];
/// `s_positionalAudioDebug`: what the native scene did with each source in
/// its latest block (native/eal_scene.h `DjkEalDebug*`). JKA coordinates.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EalDebugVoice {
    pub id: u64,
    /// Preset ID of the zone the sound is in (-1 the default).
    pub environment: i32,
    /// Room slot (0..3) whose reverb it feeds.
    pub room: i32,
    pub direct_mb: i32,
    pub direct_hf_mb: i32,
    pub obstruction_mb: i32,
    pub occlusion_mb: i32,
    pub exclusion_mb: i32,
    pub obstruction_lf: f32,
    pub occlusion_lf: f32,
    pub occlusion_room: f32,
    /// EalMan (or Echofield) hears it from `virtual_position`, round a corner.
    pub diffracted: u32,
    pub virtual_position: [f32; 3],
    /// Echofield: strongest reverb send, 0..1.
    pub send_gain: f32,
    pub echo_paths: u32,
    pub echo_source_rays: u32,
    /// EalMan's dynamic query before the bridge merges authored attributes
    /// and applies its OpenAL routing. Zero valid flag for Echo/diagnostics.
    pub raw_valid: u32,
    pub raw_obstruction_mb: i32,
    pub raw_occlusion_mb: i32,
    pub raw_obstruction_lf: f32,
    pub raw_occlusion_lf: f32,
    pub raw_occlusion_room: f32,
    pub raw_virtual_position: [f32; 3],
    pub raw_diffraction_flags: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EalDebugRoom {
    /// Preset ID; -999/-998 an unused slot.
    pub environment: i32,
    pub active: u32,
    pub primary: u32,
    pub has_aperture: u32,
    /// Centre of the opening this room's reverb is panned from.
    pub aperture: [f32; 3],
    /// Reverb pan applied (listener space: right, up, behind).
    pub pan: [f32; 3],
    pub size: f32,
    pub decay_time: f32,
    pub decay_hf_ratio: f32,
    pub reflections_delay: f32,
    pub reverb_delay: f32,
    pub room_mb: i32,
    pub room_hf_mb: i32,
    pub reflections_mb: i32,
    pub reverb_mb: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct EalDebugAperture {
    pub environment: i32,
    pub a: [f32; 3],
    pub b: [f32; 3],
}
pub const EAL_DEBUG_APERTURES: usize = 128;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EalDebug {
    pub listener_environment: i32,
    pub echo_mode: u32,
    pub aperture_count: u32,
    /// 1 when native debug snapshot completed; 0 if unavailable.
    pub reserved: u32,
    pub rooms: [EalDebugRoom; 4],
    pub voices: [EalDebugVoice; MAX_SOURCES],
    pub apertures: [EalDebugAperture; EAL_DEBUG_APERTURES],
}
const _: [(); 120] = [(); std::mem::size_of::<EalDebugVoice>()];
const _: [(); 76] = [(); std::mem::size_of::<EalDebugRoom>()];
const _: [(); 28] = [(); std::mem::size_of::<EalDebugAperture>()];
const _: [(); 15424] = [(); std::mem::size_of::<EalDebug>()];
const _: [(); 76] = [(); std::mem::offset_of!(EalDebugVoice, raw_valid)];
const _: [(); 100] = [(); std::mem::offset_of!(EalDebugVoice, raw_virtual_position)];
impl EalDebug {
    pub fn zeroed() -> Box<Self> {
        // All fields are numeric; zero is valid.
        Box::new(unsafe { std::mem::zeroed() })
    }
    pub fn apertures(&self) -> &[EalDebugAperture] {
        &self.apertures[..(self.aperture_count as usize).min(EAL_DEBUG_APERTURES)]
    }
}
impl std::fmt::Debug for EalDebug {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EalDebug").field("listener_environment", &self.listener_environment)
            .field("echo_mode", &self.echo_mode).field("aperture_count", &self.aperture_count).finish_non_exhaustive()
    }
}

pub struct NativeScene {
    #[cfg(windows)]
    scene: *mut std::ffi::c_void,
}
#[cfg(windows)]
unsafe extern "C" {
    fn djk_eal_create(
        dll: *const u16,
        data: *const u8,
        bytes: u32,
        rate: u32,
        error: *mut u8,
        capacity: u32,
    ) -> *mut std::ffi::c_void;
    fn djk_eal_render(
        scene: *mut std::ffi::c_void,
        frame: *const SceneFrame,
        stereo: *mut f32,
        stats: *mut SceneStats,
        error: *mut u8,
        capacity: u32,
    ) -> i32;
    fn djk_echo_render(
        scene: *mut std::ffi::c_void,
        frame: *const SceneFrame,
        echo: *const EchoFrame,
        stereo: *mut f32,
        stats: *mut SceneStats,
        error: *mut u8,
        capacity: u32,
    ) -> i32;
    fn djk_eal_destroy(scene: *mut std::ffi::c_void);
    fn djk_eal_set_debug(scene: *mut std::ffi::c_void, enabled: u32);
    fn djk_eal_debug(scene: *mut std::ffi::c_void, out: *mut EalDebug);
}
impl NativeScene {
    #[cfg(windows)]
    pub fn new(rate: u32, map: &crate::eal::EalMap) -> Result<Self, String> {
        Self::new_inner(rate, Some(map))
    }
    #[cfg(windows)]
    pub fn new_echo(rate: u32) -> Result<Self, String> {
        Self::new_inner(rate, None)
    }
    #[cfg(not(windows))]
    pub fn new_echo(_: u32) -> Result<Self, String> {
        Err("Native EchoField scene currently requires Windows".into())
    }
    #[cfg(windows)]
    fn new_inner(rate: u32, map: Option<&crate::eal::EalMap>) -> Result<Self, String> {
        use std::os::windows::ffi::OsStrExt;
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .parent()
            .ok_or("missing executable directory")?
            .join("DinurdoJK")
            .join("dependencies")
            .join("OpenALSoft.x86_64.dll");
        #[cfg(test)]
        let path = std::env::var_os("EAL_TEST_OPENAL_DLL")
            .map(std::path::PathBuf::from)
            .unwrap_or(path);
        let dll: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut error = [0u8; 512];
        let scene = unsafe {
            djk_eal_create(
                dll.as_ptr(),
                map.map_or(std::ptr::null(), |m| m.raw_data().as_ptr()),
                map.map_or(0, |m| m.raw_data().len() as u32),
                rate,
                error.as_mut_ptr(),
                error.len() as u32,
            )
        };
        if scene.is_null() {
            return Err(message(&error));
        }
        Ok(Self { scene })
    }
    #[cfg(not(windows))]
    pub fn new(_: u32, _: &crate::eal::EalMap) -> Result<Self, String> {
        Err("Native EAL scene currently requires Windows".into())
    }

    /// Record per-source results for `debug` (off: the scene records nothing).
    pub fn set_debug(&mut self, enabled: bool) {
        #[cfg(windows)]
        unsafe { djk_eal_set_debug(self.scene, u32::from(enabled)) };
        #[cfg(not(windows))]
        let _ = enabled;
    }
    /// The latest block's per-source results, rooms and openings.
    pub fn debug(&mut self, out: &mut EalDebug) {
        #[cfg(windows)]
        unsafe { djk_eal_debug(self.scene, out) };
        #[cfg(not(windows))]
        let _ = out;
    }

    pub fn render_echo(
        &mut self,
        frame: &SceneFrame,
        echo: &EchoFrame,
        output: &mut [f32; FRAMES * 2],
    ) -> Result<SceneStats, String> {
        #[cfg(windows)]
        {
            let mut stats = SceneStats::default();
            let mut error = [0; 512];
            if unsafe {
                djk_echo_render(
                    self.scene,
                    frame,
                    echo,
                    output.as_mut_ptr(),
                    &mut stats,
                    error.as_mut_ptr(),
                    error.len() as u32,
                )
            } == 0
            {
                return Err(message(&error));
            }
            Ok(stats)
        }
        #[cfg(not(windows))]
        {
            let _ = (frame, echo, output);
            Err("Native EchoField scene currently requires Windows".into())
        }
    }
    pub fn render(
        &mut self,
        frame: &SceneFrame,
        output: &mut [f32; FRAMES * 2],
    ) -> Result<SceneStats, String> {
        #[cfg(windows)]
        {
            let mut stats = SceneStats::default();
            let mut error = [0u8; 512];
            if unsafe {
                djk_eal_render(
                    self.scene,
                    frame,
                    output.as_mut_ptr(),
                    &mut stats,
                    error.as_mut_ptr(),
                    error.len() as u32,
                )
            } == 0
            {
                return Err(message(&error));
            }
            Ok(stats)
        }
        #[cfg(not(windows))]
        {
            let _ = (frame, output);
            Err("Native EAL scene currently requires Windows".into())
        }
    }
}
#[cfg(windows)]
fn message(error: &[u8]) -> String {
    String::from_utf8_lossy(error.split(|&c| c == 0).next().unwrap_or_default()).into_owned()
}
#[cfg(windows)]
impl Drop for NativeScene {
    fn drop(&mut self) {
        unsafe { djk_eal_destroy(self.scene) };
    }
}

#[cfg(all(test, windows))]
#[path = "eal_native_tests.rs"]
pub mod tests;
