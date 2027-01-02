//! Steam Audio room acoustics: what the level does to a sound beyond the walls
//! on its straight way (that is the direct path in `audio.rs`).
//!
//! - Reflections: one simulation source stands where the listener stands. A
//!   worker thread traces rays from there through the level and Steam Audio
//!   turns what comes back into the impulse response of the room. Every
//!   positional voice sends what got past the walls into one reverb bus; the
//!   bus is convolved with that response and decoded to two ears (HRTF) or
//!   two speakers.
//! - Paths: for a sound the walls hide, the way round the corners is found from
//!   the baked probes of the level, in the same worker pass. Each voice renders
//!   the hidden part of itself through a path effect, from the direction of the
//!   last corner, faded by the game's distance fade over the path's length.
//!
//! A pass waits at least `PASS_MIN` after the last one was asked for and at
//! least twice as long as the last one took, so the worker threads rest at
//! least as long as they work. Inputs are set in the worker thread that runs
//! the pass; outputs are read by the audio thread (the response through Steam
//! Audio's own triple buffer) and by the voices (paths copied into atomics).
use super::{attenuation_parameters, source, Gains, Listener, Source, STEAM_AUDIO_HRTF_FRAME_SIZE};
use crate::steam_audio::{build_scene_from_acoustic_mesh, jka_to_steam_point, steam_to_jka_point, SteamAudioBakeData, JKA_UNITS_PER_METER};
use crate::steam_audio::benchmark as bench;
use serde_json::json;
use audionimbus::{
    AmbisonicsDecodeEffect, AmbisonicsDecodeEffectParams, AmbisonicsDecodeEffectSettings, AudioBufferMut,
    AudioBufferRef, AudioSettings, BakedDataIdentifier, BakedDataVariation, Context, Convolution,
    ConvolutionParameters, ConvolutionSettings, CoordinateSystem, DefaultRayTracer, DeviationModel, Direct,
    DirectSimulationParameters, DirectSimulationSettings, DistanceAttenuationCallback, DistanceAttenuationModel,
    Hrtf, Parametric, PathEffect, PathEffectSettings, Pathing, PathingSimulationParameters,
    PathingSimulationSettings, PathingVisualizationCallback, ProbeBatch, ReflectionEffect, ReflectionEffectParams,
    ReflectionEffectSettings, ReflectionMixer, Reflections, ReflectionsSharedInputs, Rendering, Scene, SerializedObject,
    SimulationInputs, SimulationParameters, SimulationSettings, SimulationSharedInputs, Simulator,
    Source as SimulationSource, SpeakerLayout, Spatialization, Vector3,
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError, SyncSender, TrySendError},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

/// How long a room can ring (seconds), and the directions of what comes back:
/// first-order Ambisonics, four channels.
pub(super) const REVERB_SECONDS: f32 = 1.5;
static REVERB_SECONDS_BITS: AtomicU32 = AtomicU32::new(0x4040_0000); // 3.0
const REVERB_ORDER: u32 = 1;
const REVERB_CHANNELS: usize = 4;
const DIFFUSE_SAMPLES: u32 = 32;
const PASS_MIN: Duration = Duration::from_millis(50);
const PASS_DUTY: u32 = 2;
/// Probes asked whether they see each other while paths are looked up.
const PATH_VIS_SAMPLES: u32 = 4;
const PATH_RADIUS_M: f32 = 1.0;
const PATH_THRESHOLD: f32 = 0.1;
const PATH_VIS_RANGE_M: f32 = 1000.0;
/// Of a way round the corners, how far its direction follows each block.
const PATH_SMOOTH: f32 = 0.3;
/// Sources that look for a way round the corners in one pass, nearest first.
const MAX_PATH_SOURCES: usize = 64;
/// Probe-to-probe stretches kept for `s_steamAudioDebug` 4.
pub const MAX_DEBUG_SEGMENTS: usize = 512;
/// The reverb bus: mono frames of the sends, by the time of the mixer.
const BUS_FRAMES: usize = 16_384;
/// The listener moved by more than this (meters): Steam Audio starts its sum anew
/// (SimulationManager::hasListenerChanged), as it does on any scene commit.
const SETTLE_DISTANCE_M: f32 = 1e-4;
/// The room pass keeps the listener where it was until he moved this far
/// (meters, one game unit). Steam Audio starts its sum of passes anew at
/// 0.1 mm, which float noise of the eye (view height smoothing, prediction)
/// crosses every frame: each pass was then a fresh, noisy response swapped in
/// ~9 times a second, heard as chirping near a source. A reverb does not
/// change audibly within 2.5 cm.
const ROOM_LISTENER_HOLD_M: f32 = 0.0254;

// ---- settings (cvars), read live by the worker and the audio thread ----------

static EAL_REVERB: AtomicBool = AtomicBool::new(true);
pub fn eal_reverb() -> bool { EAL_REVERB.load(Ordering::Relaxed) }
pub fn set_eal_reverb(on: bool) { EAL_REVERB.store(on, Ordering::Relaxed); }
static EAL_OBSTRUCTION: AtomicBool = AtomicBool::new(true);
pub fn eal_obstruction() -> bool { EAL_OBSTRUCTION.load(Ordering::Relaxed) }
pub fn set_eal_obstruction(on: bool) { EAL_OBSTRUCTION.store(on, Ordering::Relaxed); }
static EAL_PATHS: AtomicBool = AtomicBool::new(true);
pub fn eal_paths() -> bool { EAL_PATHS.load(Ordering::Relaxed) }
pub fn set_eal_paths(on: bool) { EAL_PATHS.store(on, Ordering::Relaxed); }
static EAL_PROBES: AtomicBool = AtomicBool::new(true);
pub fn eal_probes() -> bool { EAL_PROBES.load(Ordering::Relaxed) }
pub fn set_eal_probes(on: bool) { EAL_PROBES.store(on, Ordering::Relaxed); }

static REFLECTIONS: AtomicBool = AtomicBool::new(true);
static REVERB_GAIN: AtomicU32 = AtomicU32::new(0x4080_0000); // 4.0
static RAYS: AtomicU32 = AtomicU32::new(2048);
static BOUNCES: AtomicU32 = AtomicU32::new(64);
static PATHS: AtomicBool = AtomicBool::new(true);
static PATH_LOSS: AtomicBool = AtomicBool::new(true);
static DEBUG_SEGMENTS: AtomicBool = AtomicBool::new(false);
static SOURCES: AtomicU32 = AtomicU32::new(8);
static ECHO: AtomicBool = AtomicBool::new(false);
static PHYSICAL: AtomicBool = AtomicBool::new(false);
static DOPPLER: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0
/// With physical fades a sound is not heard below this (-50 dB).
const PHYSICAL_QUIET: f32 = 0.003_16;
/// Metres a second.
pub(super) const SPEED_OF_SOUND: f32 = 343.0;

/// A speaker playing a song (`spawnspeaker`, like a box of the
/// boombox): heard to the end of its range and gone there, as loud as it is
/// set times (1 - distance / range)^2, on a channel the game does not fade, so
/// its way round the corners is not faded by its length either.
pub(super) const BOX_RANGE: f32 = 1536.0;
/// Heard as music across a hall: what of it the room and its own
/// reflections get falls off slower than its straight way, that much more for
/// every such distance, up to this many times.
const BOX_WET_NEAR: f32 = 192.0;
const BOX_WET_MAX: f32 = 4.0;
/// A stream is louder than a sound against the same HRTF/panning data
/// (voice 1.25 / sound 0.5 with HRTF, 1.4 / 0.8 panned).
pub(super) const BOX_GAIN_HRTF: f32 = 1.25 / 0.5;
pub(super) const BOX_GAIN_PANNING: f32 = 1.4 / 0.8;

/// How loud a box is at `distance` units, of what it is set to.
pub(super) fn box_fade(distance: f32) -> f32 {
    let near = (1.0 - distance / BOX_RANGE).clamp(0.0, 1.0);
    near * near
}

/// How much more of a box the room gets than its straight way at `distance`.
pub(super) fn box_wet(distance: f32) -> f32 {
    if neutral_comparison() { 1.0 } else { (distance / BOX_WET_NEAR).clamp(1.0, BOX_WET_MAX) }
}
/// The precalculated echo takes the numbers of the bake of Valve's Unity
/// plugin, whatever `s_steamAudioRays` is; its bounces are those of the moment
/// the bake starts.
const ECHO_BAKE_RAYS: u32 = 16_384;
const ECHO_BAKE_DIFFUSE: u32 = 1024;
const ECHO_FILE: &str = "echo.bin";
const ECHO_MANIFEST: &str = "echo.json";
const ECHO_VERSION: u64 = 1;
static NEUTRAL_COMPARISON: AtomicBool = AtomicBool::new(false);
pub fn neutral_comparison() -> bool { NEUTRAL_COMPARISON.load(Ordering::Relaxed) }
pub fn set_neutral_comparison(enabled: bool) { NEUTRAL_COMPARISON.store(enabled, Ordering::Relaxed); }
static SHOCK: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0

/// The most `s_steamAudioSources` can be. A slot is about 7 MB (its impulse
/// response as Steam Audio partitions it, and its convolution).
pub const MAX_REFLECT_SLOTS: u32 = 16;
/// A sound that has reflections of its own keeps them against one up to this
/// much louder, and against any for `REFLECT_HOLD` after it got them.
pub(super) const REFLECT_KEEP: f32 = 4.0;
pub(super) const REFLECT_HOLD: Duration = Duration::from_millis(1000);
/// The lows of an explosion are added once more, to both ears alike: the HRTF
/// data has no direction below about 200 Hz and gives both ears half of them.
const SHOCK_HZ: f64 = 120.0;

/// `s_steamAudioReflections`: the room around the listener rings.
pub fn set_reflections(on: bool) { REFLECTIONS.store(on, Ordering::Relaxed); }
pub fn reflections() -> bool { REFLECTIONS.load(Ordering::Relaxed) }
/// `s_steamAudioReverb`: how loud the reverb is.
pub fn set_reverb_gain(gain: f32) { REVERB_GAIN.store(if gain.is_finite() { gain.clamp(0.0, 4.0) } else { 1.0 }.to_bits(), Ordering::Relaxed); }
pub fn reverb_gain() -> f32 { f32::from_bits(REVERB_GAIN.load(Ordering::Relaxed)) }
/// `s_steamAudioReverbSeconds`: how long a room can ring (the simulated
/// impulse response, 0.5..8 s). Longer lets large hard rooms decay as long as
/// they would; convolution cost grows with it. A change restarts the room.
pub fn set_reverb_seconds(seconds: f32) {
    let seconds = if seconds.is_finite() { seconds.clamp(0.5, 8.0) } else { REVERB_SECONDS };
    REVERB_SECONDS_BITS.store(seconds.to_bits(), Ordering::Relaxed);
}
pub fn reverb_seconds() -> f32 { f32::from_bits(REVERB_SECONDS_BITS.load(Ordering::Relaxed)) }
/// The response length a room started now uses. Baked echo data is saved at
/// REVERB_SECONDS, so that mode keeps it.
pub(super) fn room_seconds() -> f32 { if echo() { REVERB_SECONDS } else { reverb_seconds() } }
/// `s_steamAudioRays`: rays of a pass. The simulator is made for exactly the
/// rays it traces (Steam Audio spreads the rays it was made for round the
/// listener in order of direction and a pass of fewer takes the first of
/// them, one side only), so a change restarts the room.
pub fn set_rays(rays: u32) { RAYS.store(rays.clamp(256, 8192), Ordering::Relaxed); }
pub fn rays() -> u32 { RAYS.load(Ordering::Relaxed) }
/// `s_steamAudioBounces`: how often a ray is followed off a wall.
/// Up to 128: in a large hard room each ray travels a mean free path per
/// bounce, so 16 bounces end a 23 m concrete room's tail after ~0.7 s.
pub fn set_bounces(bounces: u32) { BOUNCES.store(bounces.clamp(1, 128), Ordering::Relaxed); }
pub fn bounces() -> u32 { BOUNCES.load(Ordering::Relaxed) }
/// `s_steamAudioPaths`: a hidden sound comes round the corners.
pub fn set_paths(on: bool) { PATHS.store(on, Ordering::Relaxed); }
pub fn paths() -> bool { PATHS.load(Ordering::Relaxed) }
/// `s_steamAudioPathLoss`: 0 a way round the corners only gets duller, without
/// what bending costs (its EQ normalized).
pub fn set_path_loss(on: bool) { PATH_LOSS.store(on, Ordering::Relaxed); }
pub fn path_loss() -> bool { PATH_LOSS.load(Ordering::Relaxed) }
/// Record the probe-to-probe stretches of each pass (debug view only).
pub fn set_debug_segments(on: bool) { DEBUG_SEGMENTS.store(on, Ordering::Relaxed); }
/// `s_steamAudioSources`: how many of the loudest sounds have reflections of
/// their own (of what reaches the listener from where they are, off the walls
/// round them), 0 to 16; the rest ring with the room of the listener. The
/// slots are made with the room, so a change restarts it.
pub fn set_sources(count: u32) { SOURCES.store(count.min(MAX_REFLECT_SLOTS), Ordering::Relaxed); }
pub fn sources() -> u32 { SOURCES.load(Ordering::Relaxed) }
/// `s_steamAudioEcho`: 0 the echo is worked out as you go (rays every pass,
/// echoes of their own for the loudest sounds); 1 it is worked out once per
/// level, in the background after the paths, kept in the level's cache, and
/// looked up at the probes where you stand: it does not flutter while you
/// move, every sound rings with the room you are in, and no sound has echoes
/// of its own. Until the bake is done the echo is worked out as you go.
pub fn set_echo(baked: bool) { ECHO.store(baked, Ordering::Relaxed); }
pub fn echo() -> bool { ECHO.load(Ordering::Relaxed) }
/// `s_positionalAudioPhysical`, in every `s_positionalAudio` mode: a sound
/// fades with the distance as a real one does (full volume as far as the game
/// has it, then 1/r, 6 dB per doubling, not heard below -50 dB) instead of the
/// game's linear fade, and a sound that starts is heard when it got here
/// (343 m/s). With Steam Audio it also loses its highs in the air (Steam
/// Audio's own model; Echofield has its own, s_echoFieldAirAbsorption). The
/// soundscape keeps its authored ranges.
pub fn set_physical(on: bool) { PHYSICAL.store(on, Ordering::Relaxed); }
pub fn physical() -> bool { PHYSICAL.load(Ordering::Relaxed) }
/// `s_doppler` (0..1): how much of its doppler every positional sound gets,
/// from its motion and the player's, in every positional-audio mode.
pub fn set_doppler_scale(scale: f32) {
    let scale = if scale.is_finite() { scale.clamp(0.0, 1.0) } else { 0.0 };
    DOPPLER.store(scale.to_bits(), Ordering::Relaxed);
}
pub fn doppler_scale() -> f32 { f32::from_bits(DOPPLER.load(Ordering::Relaxed)) }
pub fn doppler() -> bool { doppler_scale() > 0.0 }

/// The fade by distance: the game's, or with physical fades full volume as
/// far as the game has it and then 1/r.
pub(super) fn distance_fade(distance: f32, full: f32, attenuation: f32) -> f32 {
    if physical() && full > 0.0 {
        let fade = if !full.is_finite() || distance <= full { 1.0 } else { full / distance };
        return if fade >= PHYSICAL_QUIET { fade } else { 0.0 };
    }
    linear_fade(distance, full, attenuation)
}
/// The game's linear fade (OpenJK S_SpatializeOrigin).
pub(super) fn linear_fade(distance: f32, full: f32, attenuation: f32) -> f32 {
    (1.0 - ((distance - full).max(0.0) * attenuation).max(0.0)).max(0.0)
}
/// How far a sound is heard at all with physical fades (-50 dB), in units.
pub(super) fn physical_range(full: f32) -> f32 {
    if full.is_finite() { full / PHYSICAL_QUIET } else { f32::MAX }
}
/// `s_steamAudioShock`: how strong the thump of an explosion is, 0 to 2.
pub fn set_shock(gain: f32) { SHOCK.store(if gain.is_finite() { gain.clamp(0.0, 2.0) } else { 1.0 }.to_bits(), Ordering::Relaxed); }
pub fn shock() -> f32 { f32::from_bits(SHOCK.load(Ordering::Relaxed)) }

/// An explosion, which gets the thump: "explo" in its name, or the hit of a
/// rocket, a proton torpedo, a concussion missile or a vehicle mine.
pub(super) fn is_shock_sound(qpath: &str) -> bool {
    let name = qpath.to_ascii_lowercase();
    name.contains("explo")
        || ["rocket/hit_wall", "proton/impact", "conc_missile/impact", "mine/impact"].iter().any(|p| name.contains(p))
}

/// Second-order low pass at `SHOCK_HZ` (RBJ, Q = 1/sqrt 2), per voice.
pub(super) struct Shock {
    k: [f32; 5],
    z: [f32; 2],
    through: f32,
    fresh: bool,
}
impl Shock {
    pub(super) fn new(rate: u32) -> Self {
        let w = 2.0 * std::f64::consts::PI * SHOCK_HZ / f64::from(rate.max(1));
        let alpha = w.sin() * std::f64::consts::FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        let b0 = (1.0 - w.cos()) * 0.5 / a0;
        Self {
            k: [b0 as f32, ((1.0 - w.cos()) / a0) as f32, b0 as f32, (-2.0 * w.cos() / a0) as f32, ((1.0 - alpha) / a0) as f32],
            z: [0.0; 2],
            through: 1.0,
            fresh: true,
        }
    }
    /// Adds the lows of `mono` (at `gain`) to both channels of the interleaved
    /// `output`, as much as the walls let through of a sound's lows.
    pub(super) fn add(&mut self, mono: &[f32], gain: &[f32], through: f32, output: &mut [f32]) {
        let strength = if neutral_comparison() { 0.0 } else { shock() };
        let from = if self.fresh { through } else { self.through };
        self.fresh = false;
        self.through = through;
        let n = mono.len();
        let [b0, b1, b2, a1, a2] = self.k;
        let [mut z1, mut z2] = self.z;
        for i in 0..n {
            let x = mono[i] * gain[i];
            let low = b0 * x + z1;
            z1 = b1 * x - a1 * low + z2;
            z2 = b2 * x - a2 * low;
            let add = low * (from + (through - from) * i as f32 / n as f32) * strength;
            output[i * 2] += add;
            output[i * 2 + 1] += add;
        }
        self.z = [z1, z2];
    }
}

// ---- coordinates --------------------------------------------------------------

fn steam_direction(v: [f32; 3]) -> Vector3 { Vector3::new(v[0], v[2], -v[1]) }

/// The listener as Steam Audio has it: meters, +Y up, right-handed.
pub(super) fn listener_space(listener: &Listener) -> CoordinateSystem {
    CoordinateSystem {
        right: steam_direction(listener.left.map(|v| -v)),
        up: steam_direction(listener.up),
        ahead: steam_direction(listener.ahead),
        origin: jka_to_steam_point(listener.origin),
    }
}

fn source_space(origin: [f32; 3]) -> CoordinateSystem {
    CoordinateSystem { origin: jka_to_steam_point(origin), ..CoordinateSystem::default() }
}

/// Listener orientation for the audio thread (path and decode effects): the
/// game thread stores it every frame, blocks read it.
#[derive(Default)]
pub(super) struct ListenerAtomics([AtomicU32; 12]);
impl ListenerAtomics {
    pub(super) fn store(&self, space: &CoordinateSystem) {
        let values = [
            space.right.x, space.right.y, space.right.z, space.up.x, space.up.y, space.up.z,
            space.ahead.x, space.ahead.y, space.ahead.z, space.origin.x, space.origin.y, space.origin.z,
        ];
        for (slot, value) in self.0.iter().zip(values) { slot.store(value.to_bits(), Ordering::Relaxed); }
    }
    pub(super) fn load(&self) -> CoordinateSystem {
        let v: [f32; 12] = std::array::from_fn(|i| f32::from_bits(self.0[i].load(Ordering::Relaxed)));
        if v[..9].iter().all(|value| *value == 0.0) { return CoordinateSystem::default(); }
        CoordinateSystem {
            right: Vector3::new(v[0], v[1], v[2]),
            up: Vector3::new(v[3], v[4], v[5]),
            ahead: Vector3::new(v[6], v[7], v[8]),
            origin: Vector3::new(v[9], v[10], v[11]),
        }
    }
}

// ---- shared state ---------------------------------------------------------------

/// A native visibility test or a leg of a validated authored route (JKA units).
#[derive(Clone, Copy, Debug)]
pub struct RoomSegment {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub blocked: bool,
    pub authored: bool,
}

#[derive(Default)]
struct Energy { direct: f64, reverb: f64, frames: u64 }

pub(super) struct Capture {
    start: u64,
    data: Vec<f32>,
    rate: u32,
    pub(super) path: std::path::PathBuf,
}

impl Capture {
    /// 16-bit stereo PCM WAV.
    pub(super) fn write_wav(&self) -> Result<(), String> {
        let frames = self.data.len() / 2;
        let bytes = (frames * 4) as u32;
        let mut out = Vec::with_capacity(44 + bytes as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + bytes).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16_u32.to_le_bytes());
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&2_u16.to_le_bytes());
        out.extend_from_slice(&self.rate.to_le_bytes());
        out.extend_from_slice(&(self.rate * 4).to_le_bytes());
        out.extend_from_slice(&4_u16.to_le_bytes());
        out.extend_from_slice(&16_u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&bytes.to_le_bytes());
        for sample in &self.data {
            out.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
        }
        if let Some(parent) = self.path.parent() { std::fs::create_dir_all(parent).map_err(|error| error.to_string())?; }
        std::fs::write(&self.path, out).map_err(|error| format!("could not write {}: {error}", self.path.display()))
    }
}

pub(super) struct RoomShared {
    /// The reverb source's reflection parameters, fetched by the worker after
    /// its first pass and taken once by the audio thread. Their impulse
    /// response is a stable handle into Steam Audio's triple buffer, which
    /// every later pass updates; fetching outputs per block would take the
    /// simulator's reflections lock (held for a whole pass) on the audio thread.
    reverb_params: Mutex<Option<ReflectionEffectParams<Convolution>>>,
    authored_room: Mutex<Option<super::steam_eal::AuthoredRoom>>,
    authored_supported: AtomicBool,
    authored_paths: AtomicU32,
    authored_active: AtomicBool,
    bench_active: AtomicBool,
    bench_parametric_blocks: AtomicU64,
    bench_convolution_blocks: AtomicU64,
    ready: AtomicBool,
    passes: AtomicU64,
    pass_micros: AtomicU64,
    probe_timing: super::audiobench::StageTiming,
    settled_passes: AtomicU32,
    /// Why the last pass started its sum anew: 0 it did not, 1 the listener
    /// moved, 2 a door or lift moved (the scene changed).
    reset_reason: AtomicU32,
    rays: AtomicU32,
    bounces: AtomicU32,
    threads: AtomicU32,
    probes: AtomicU32,
    path_sources: AtomicU32,
    paths_found: AtomicU32,
    /// DSP calls that failed on the audio thread (shown, never silent).
    pub(super) dsp_errors: AtomicU32,
    /// The precalculated echo: 0 none, 1 baking, 2 ready (looked up), 3 failed.
    echo_state: AtomicU32,
    echo_progress: AtomicU32,
    echo_probes: AtomicU32,
    /// `s_steamAudioCapture`: what the voices and the reverb give the mixer,
    /// by the mixer's time, stereo.
    capturing: AtomicBool,
    capture: Mutex<Option<Capture>>,
    /// Reflections of a sound of its own: each slot's parameters (taken once
    /// by the audio thread, as the reverb's) and the voice id the last pass
    /// simulated it for (0: none). A voice uses its slot only once a pass
    /// with it in it is done.
    slot_params: Vec<Mutex<Option<ReflectionEffectParams<Convolution>>>>,
    slot_ready: Vec<AtomicU64>,
    segments: Mutex<Vec<RoomSegment>>,
    error: Mutex<Option<String>>,
    energy: Mutex<Energy>,
    /// Impulse response length fixed when this room started (room_seconds()).
    seconds: f32,
}

impl RoomShared {
    fn new(slots: u32, seconds: f32) -> Self {
        Self {
            seconds,
            slot_params: (0..slots).map(|_| Mutex::new(None)).collect(),
            slot_ready: (0..slots).map(|_| AtomicU64::new(0)).collect(),
            authored_room: Mutex::new(None), authored_supported: AtomicBool::new(false), authored_paths: AtomicU32::new(0), authored_active: AtomicBool::new(false),
            bench_active: AtomicBool::new(false), bench_parametric_blocks: AtomicU64::new(0), bench_convolution_blocks: AtomicU64::new(0),
            reverb_params: Mutex::new(None), ready: AtomicBool::new(false), passes: AtomicU64::new(0),
            probe_timing: super::audiobench::StageTiming::default(), pass_micros: AtomicU64::new(0), settled_passes: AtomicU32::new(0), reset_reason: AtomicU32::new(0), rays: AtomicU32::new(0),
            bounces: AtomicU32::new(0), threads: AtomicU32::new(0), probes: AtomicU32::new(0),
            path_sources: AtomicU32::new(0), paths_found: AtomicU32::new(0), dsp_errors: AtomicU32::new(0),
            echo_state: AtomicU32::new(0), echo_progress: AtomicU32::new(0), echo_probes: AtomicU32::new(0),
            capturing: AtomicBool::new(false), capture: Mutex::new(None), segments: Mutex::new(Vec::new()),
            error: Mutex::new(None), energy: Mutex::new(Energy::default()),
        }
    }
    /// The voice `id` may use reflections of its own in `slot`.
    pub(super) fn slot_ready_for(&self, slot: usize, id: u64) -> bool {
        self.slot_ready.get(slot).is_some_and(|ready| ready.load(Ordering::Acquire) == id)
    }
    /// Adds an interleaved stereo block heard from mixer frame `start` on to a
    /// running capture.
    pub(super) fn capture_add(&self, start: u64, stereo: &[f32]) {
        if !self.capturing.load(Ordering::Relaxed) { return; }
        let Ok(mut slot) = self.capture.lock() else { return };
        let Some(capture) = slot.as_mut() else { return };
        for (frame, pair) in stereo.chunks_exact(2).enumerate() {
            let at = start + frame as u64;
            if at < capture.start { continue; }
            let index = ((at - capture.start) * 2) as usize;
            if index + 1 >= capture.data.len() { break; }
            capture.data[index] += pair[0];
            capture.data[index + 1] += pair[1];
        }
    }
    pub(super) fn start_capture(&self, start: u64, frames: usize, rate: u32, path: std::path::PathBuf) {
        if let Ok(mut slot) = self.capture.lock() {
            *slot = Some(Capture { start, data: vec![0.0; frames * 2], rate, path });
            self.capturing.store(true, Ordering::Release);
        }
    }
    /// The capture, once the mixer is past its end (and a block more).
    pub(super) fn finished_capture(&self, now: u64) -> Option<Capture> {
        if !self.capturing.load(Ordering::Relaxed) { return None; }
        let mut slot = self.capture.lock().ok()?;
        let done = slot.as_ref().is_some_and(|capture| now > capture.start + (capture.data.len() / 2) as u64 + 2048);
        if !done { return None; }
        self.capturing.store(false, Ordering::Release);
        slot.take()
    }
    pub(super) fn authored_active(&self) -> bool { self.authored_active.load(Ordering::Acquire) }
    /// The echo is looked up at the probes now (s_steamAudioEcho 1, bake done).
    pub(super) fn echo_baked(&self) -> bool { echo() && self.echo_state.load(Ordering::Acquire) == 2 }
    fn set_error(&self, error: String) {
        if let Ok(mut slot) = self.error.lock() { *slot = Some(error); }
    }
    /// Sum of squares of what a voice (`reverb` false) or the reverb put into
    /// the mixer, for the level meters. Never blocks the audio thread.
    pub(super) fn add_energy(&self, stereo: &[f32], reverb: bool) {
        let sum: f64 = stereo.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
        if let Ok(mut energy) = self.energy.try_lock() {
            if reverb { energy.reverb += sum; energy.frames += (stereo.len() / 2) as u64; } else { energy.direct += sum; }
        }
    }
}

/// What the room shows of itself for `s_steamAudioDebug`.
#[derive(Clone, Debug, Default)]
pub struct RoomDebug {
    pub active: bool,
    pub reflections: bool,
    pub authored_rt60: Option<[f32; 3]>,
    pub authored_paths: u32,
    pub paths: bool,
    pub passes: u64,
    pub pass_ms: f32,
    pub settled_passes: u32,
    /// Why the echo started over at the last pass: 0 settled, 1 the listener
    /// moved (more than the hold), 2 a door or lift moved.
    pub reset_reason: u32,
    pub rays: u32,
    pub bounces: u32,
    pub threads: u32,
    pub probes: u32,
    pub path_sources: u32,
    pub paths_found: u32,
    pub dsp_errors: u32,
    /// s_steamAudioEcho, and the state of the precalculated echo: 0 none,
    /// 1 being baked (`echo_progress` percent), 2 looked up, 3 the bake failed.
    pub echo: bool,
    pub echo_state: u32,
    pub echo_progress: u32,
    pub echo_probes: u32,
    pub reverb_gain: f32,
    /// Slots for reflections of a sound of its own, and how many are in use.
    pub slots: u32,
    pub slots_used: u32,
    /// Mean square of the mixer contributions since the last read, as dB of
    /// full scale (None when nothing was measured).
    pub direct_db: Option<f32>,
    pub reverb_db: Option<f32>,
    pub segments: Vec<RoomSegment>,
    pub error: Option<String>,
}

// ---- the worker -------------------------------------------------------------

#[derive(Clone)]
pub(super) struct RoomPathSource {
    pub id: u64,
    pub origin: [f32; 3],
    pub channel: i32,
    pub gains: Arc<Gains>,
}

#[derive(Clone, Copy)]
pub(super) struct RoomSlot {
    pub id: u64,
    pub origin: [f32; 3],
}

pub(super) struct RoomFrame {
    pub authored: Option<Arc<crate::eal::EalMap>>,
    pub listener: Listener,
    pub jk2: bool,
    pub sources: Vec<RoomPathSource>,
    /// Which sound each slot of reflections of its own is for.
    pub slots: Vec<Option<RoomSlot>>,
    /// Where the doors, lifts and other brush models are.
    pub movers: Arc<[crate::steam_audio::SteamMover]>,
}

type RoomSimulator = Simulator<DefaultRayTracer, Direct, Reflections, Pathing, Convolution>;

struct PathSource {
    source: SimulationSource<Direct, (), Pathing>,
    channel: i32,
    gains: Arc<Gains>,
}

struct RoomWork {
    frame: RoomFrame,
    job: Option<bench::Job>,
}

pub(super) struct SteamRoomRuntime {
    sender: SyncSender<RoomWork>,
    bench_epochs: bench::EpochGuard,
    shared: Arc<RoomShared>,
    stop: Arc<AtomicBool>,
    pub(super) rays: u32,
    pub(super) slots: u32,
    pub(super) seconds: f32,
    bake: Option<Arc<SteamAudioBakeData>>,
}

impl Drop for SteamRoomRuntime {
    fn drop(&mut self) { self.stop.store(true, Ordering::Release); }
}

impl SteamRoomRuntime {
    pub(super) fn try_start(
        mesh: Arc<jka_assets::bsp::AcousticMesh>,
        bake: Option<Arc<SteamAudioBakeData>>,
        sample_rate: u32,
        benchmark: bool,
    ) -> Result<Self, String> {
        let (sender, receiver) = mpsc::sync_channel::<RoomWork>(1);
        let slots = sources();
        let seconds = room_seconds();
        let shared = Arc::new(RoomShared::new(slots, seconds));
        let stop = Arc::new(AtomicBool::new(false));
        let rays = rays();
        let (thread_shared, thread_stop, thread_bake) = (Arc::clone(&shared), Arc::clone(&stop), bake.clone());
        thread::Builder::new()
            .name("steam-audio-room".into())
            .spawn(move || {
                if let Err(error) = run_room(mesh, thread_bake, sample_rate, rays, slots, receiver, &thread_shared, &thread_stop, benchmark) {
                    eprintln!("STEAM AUDIO ROOM STOPPED: {error}");
                    thread_shared.set_error(error);
                }
                thread_shared.ready.store(false, Ordering::Release);
            })
            .map_err(|error| format!("could not start the Steam Audio room thread: {error}"))?;
        Ok(Self { sender, bench_epochs: bench::EpochGuard::default(), shared, stop, rays, slots, seconds, bake })
    }

    pub(super) fn same_bake(&self, bake: &Option<Arc<SteamAudioBakeData>>) -> bool {
        match (&self.bake, bake) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    pub(super) fn submit(&self, frame: RoomFrame) {
        // A benchmark runtime is dedicated until teardown.
        if self.shared.bench_active.load(Ordering::Acquire) { return; }
        match self.sender.try_send(RoomWork { frame, job: None }) {
            Ok(()) | Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {}
        }
    }

    /// Replace (do not supplement) the ordinary room submission in benchmark mode.
    /// No queue wait here; offline host waits on the returned ticket, realtime polls.
    pub(super) fn submit_benchmark(&mut self, frame: RoomFrame, request: bench::RoomRequest) -> Result<bench::Ticket, String> {
        self.bench_epochs.check(request.stamp)?;
        if frame.authored.is_some() != request.eal_sha256.is_some()
            || request.eal_sha256.as_deref().is_some_and(|hash| !bench::valid_sha256(hash)) {
            return Err("Steam benchmark EAL input/hash mismatch".into());
        }
        if frame.sources.iter().map(|s| s.id).chain(frame.slots.iter().flatten().map(|s| s.id))
            .any(|id| !request.source_ids.contains_key(&id)) {
            return Err("Steam benchmark missing stable scene source ID".into());
        }
        if request.source_ids.values().any(|id| id.is_empty())
            || request.source_ids.values().collect::<std::collections::HashSet<_>>().len() != request.source_ids.len() {
            return Err("Steam benchmark empty or duplicate scene source ID".into());
        }
        let stamp = request.stamp;
        let (ticket, job) = bench::Ticket::pair(request);
        self.sender.try_send(RoomWork { frame, job: Some(job) })
            .map_err(|error| match error {
                TrySendError::Full(_) => "Steam benchmark room queue full",
                TrySendError::Disconnected(_) => "Steam benchmark room worker disconnected",
            }.to_owned())?;
        self.bench_epochs.accepted(stamp);
        self.shared.bench_active.store(true, Ordering::Release);
        Ok(ticket)
    }

    /// Cumulative successful DSP applies on this runtime, sampled by host
    /// before/after a measurement window. Not attribution to a solver epoch.
    pub(super) fn benchmark_render_counts(&self) -> (u64, u64) {
        (self.shared.bench_parametric_blocks.load(Ordering::Relaxed),
         self.shared.bench_convolution_blocks.load(Ordering::Relaxed))
    }

    pub(super) fn probe_timing(&self)->serde_json::Value {self.shared.probe_timing.snapshot()}
    pub(super) fn shared(&self) -> Arc<RoomShared> { Arc::clone(&self.shared) }

    pub(super) fn debug(&self) -> RoomDebug {
        let s = &self.shared;
        let (direct_db, reverb_db) = match s.energy.lock() {
            Ok(mut energy) => {
                let frames = std::mem::take(&mut energy.frames);
                let db = |sum: f64| (frames > 0).then(|| {
                    let mean = sum / (2.0 * frames as f64);
                    if mean > 0.0 { (10.0 * mean.log10()).max(-96.0) as f32 } else { -96.0 }
                });
                let result = (db(energy.direct), db(energy.reverb));
                energy.direct = 0.0;
                energy.reverb = 0.0;
                result
            }
            Err(_) => (None, None),
        };
        RoomDebug {
            active: s.ready.load(Ordering::Acquire),
            reflections: reflections(),
            authored_rt60: s.authored_room.lock().ok().and_then(|r| r.map(|r| r.rt60)),
            authored_paths: s.authored_paths.load(Ordering::Relaxed),
            paths: paths(),
            passes: s.passes.load(Ordering::Relaxed),
            pass_ms: s.pass_micros.load(Ordering::Relaxed) as f32 / 1000.0,
            settled_passes: s.settled_passes.load(Ordering::Relaxed),
            reset_reason: s.reset_reason.load(Ordering::Relaxed),
            rays: s.rays.load(Ordering::Relaxed),
            bounces: s.bounces.load(Ordering::Relaxed),
            threads: s.threads.load(Ordering::Relaxed),
            probes: s.probes.load(Ordering::Relaxed),
            path_sources: s.path_sources.load(Ordering::Relaxed),
            paths_found: s.paths_found.load(Ordering::Relaxed),
            dsp_errors: s.dsp_errors.load(Ordering::Relaxed),
            echo: echo(),
            echo_state: s.echo_state.load(Ordering::Relaxed),
            echo_progress: s.echo_progress.load(Ordering::Relaxed),
            echo_probes: s.echo_probes.load(Ordering::Relaxed),
            reverb_gain: reverb_gain(),
            slots: s.slot_ready.len() as u32,
            slots_used: s.slot_ready.iter().filter(|ready| ready.load(Ordering::Relaxed) != 0).count() as u32,
            direct_db,
            reverb_db,
            segments: s.segments.lock().map(|segments| segments.clone()).unwrap_or_default(),
            error: s.error.lock().ok().and_then(|slot| slot.clone()),
        }
    }
}

/// A pass gets a quarter of the logical cores, one to four.
fn pass_threads() -> u32 {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 4).clamp(1, 4)) as u32
}

/// The game's fade of a sound of `channel` at `distance` JKA units (OpenJK
/// S_SpatializeOrigin), for the length of a way round the corners.
pub(super) fn game_fade(distance: f32, channel: i32, jk2: bool) -> f32 {
    let (full, attenuation) = attenuation_parameters(channel, jk2);
    if !full.is_finite() || distance <= full { return 1.0; }
    distance_fade(distance, full, attenuation)
}

/// The baked paths of the level. A batch of fewer than two probes is never
/// handed to the simulator: a lookup in it has no tree to ask.
fn load_path_probes(context: &Context, bake: Option<&SteamAudioBakeData>) -> Result<Option<ProbeBatch>, String> {
    Ok(match bake {
        Some(bake) => {
            let mut serialized = SerializedObject::try_with_buffer(context, bake.probe_batch_bytes.to_vec())
                .map_err(|error| format!("could not wrap the baked probes: {error}"))?;
            let batch = ProbeBatch::load(context, &mut serialized)
                .map_err(|error| format!("could not load the baked probes: {error}"))?;
            let pathing = batch.data_size(BakedDataIdentifier::Pathing { variation: BakedDataVariation::Dynamic });
            (batch.num_probes() >= 2 && pathing > 0).then_some(batch)
        }
        None => None,
    })
}

fn run_room(
    mesh: Arc<jka_assets::bsp::AcousticMesh>,
    bake: Option<Arc<SteamAudioBakeData>>,
    sample_rate: u32,
    rays: u32,
    slots: u32,
    receiver: mpsc::Receiver<RoomWork>,
    shared: &RoomShared,
    stop: &AtomicBool,
    benchmark: bool,
) -> Result<(), String> {
    let context = Context::default();
    let bake = bake.filter(|bake| bake.runtime_validated);
    let mut scene = match &bake {
        Some(bake) => {
            let serialized = SerializedObject::try_with_buffer(&context, bake.scene_bytes.to_vec())
                .map_err(|error| format!("could not wrap the baked scene: {error}"))?;
            Scene::<DefaultRayTracer>::load(&context, &serialized)
                .map_err(|error| format!("could not load the baked scene: {error}"))?
        }
        None => build_scene_from_acoustic_mesh(&context, &mesh)?,
    };
    let threads = pass_threads();
    let audio = AudioSettings { sampling_rate: sample_rate, frame_size: STEAM_AUDIO_HRTF_FRAME_SIZE };
    let settings = SimulationSettings::new(&audio)
        .with_direct(DirectSimulationSettings { max_num_occlusion_samples: 1 })
        .with_reflections(ConvolutionSettings {
            max_num_rays: rays,
            num_diffuse_samples: DIFFUSE_SAMPLES,
            max_duration: shared.seconds,
            max_num_sources: 1 + slots,
            num_threads: threads,
            max_order: REVERB_ORDER,
        })
        .with_pathing(PathingSimulationSettings { num_visibility_samples: PATH_VIS_SAMPLES });
    // Doors and lifts in the scene the rays bounce in (never in the path bake).
    let mut movers = crate::steam_audio::SteamMovers::build(&context, &mut scene, &mesh)?;
    let mut simulator: RoomSimulator = Simulator::try_new(&context, &settings)
        .map_err(|error| format!("could not create the room simulator: {error}"))?;
    simulator.set_scene(&scene);

    let probes = load_path_probes(&context, bake.as_deref())?;
    if let Some(batch) = &probes {
        batch.commit();
        simulator.add_probe_batch(batch);
        shared.probes.store(batch.num_probes() as u32, Ordering::Relaxed);
    }

    let reverb = SimulationSource::<(), Reflections, (), Convolution>::try_new_subset(&simulator)
        .map_err(|error| format!("could not create the reverb source: {error}"))?;
    simulator.add_source(&reverb);
    simulator.commit();
    let mut reverb_published = false;
    // The precalculated echo: from its file, or baked in a thread of its own
    // (the passes go on live meanwhile), then added to the simulator between
    // two passes.
    let echo_dir = bake.as_ref().map(|bake| bake.cache_dir.clone());
    let mut echo_batch: Option<ProbeBatch> = None;
    let mut echo_receiver: Option<mpsc::Receiver<Result<ProbeBatch, String>>> = None;
    let mut echo_bake_started: Option<Instant> = None;
    let mut echo_bake_observed_us: Option<u64> = None;
    let mut echo_cache_hit = None;
    let mut bench_echo_bounces = None;
    // Reflections of a sound of its own: a source per slot, in the simulator
    // only while the slot has a sound.
    let mut slot_sources = Vec::with_capacity(slots as usize);
    for _ in 0..slots {
        slot_sources.push(SimulationSource::<(), Reflections, (), Convolution>::try_new_subset(&simulator)
            .map_err(|error| format!("could not create a reflection slot: {error}"))?);
    }
    let mut slot_added = vec![false; slots as usize];
    let mut slot_published = vec![false; slots as usize];
    shared.rays.store(rays, Ordering::Relaxed);
    shared.threads.store(threads, Ordering::Relaxed);
    shared.ready.store(true, Ordering::Release);
    devprintln!(
        1,
        "STEAM AUDIO ROOM: ready, {} acoustic tris, {rays} rays x {} bounces, {threads} pass thread(s), {} path probes",
        mesh.triangles.len(),
        bounces(),
        probes.as_ref().map_or(0, ProbeBatch::num_probes),
    );

    let shared_echo_progress = Arc::new(AtomicU32::new(0));
    let mut path_sources: HashMap<u64, PathSource> = HashMap::new();
    let mut authored_previous: HashMap<u64, Arc<Gains>> = HashMap::new();
    let mut authored_trace = None;
    let mut trace_attempted = false;
    // Distance fade callbacks by (channel, jk2), kept alive as long as the
    // sources that point at them.
    let mut fades: HashMap<(i32, bool), DistanceAttenuationCallback> = HashMap::new();
    let mut last_asked: Option<Instant> = None;
    let mut last_listener: Option<Vector3> = None;
    let mut settled = 0_u32;
    let segments = Arc::new(Mutex::new(Vec::<RoomSegment>::with_capacity(MAX_DEBUG_SEGMENTS)));
    let vis_segments = Arc::clone(&segments);
    let visualization = PathingVisualizationCallback::new(move |from: Vector3, to: Vector3, occluded: bool| {
        if let Ok(mut list) = vis_segments.lock() {
            if list.len() < MAX_DEBUG_SEGMENTS {
                list.push(RoomSegment { from: steam_to_jka_point(from), to: steam_to_jka_point(to), blocked: occluded, authored: false });
            }
        }
    });

    loop {
        if stop.load(Ordering::Acquire) { return Ok(()); }
        let mut work = match receiver.recv_timeout(Duration::from_millis(200)) {
            Ok(frame) => frame,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        // The threads rest at least as long as they work.
        if let Some(asked) = last_asked.filter(|_| !work.job.as_ref().is_some_and(|job| job.request.mode == bench::Mode::Offline)) {
            let last_pass = Duration::from_micros(shared.pass_micros.load(Ordering::Relaxed));
            let wait = PASS_MIN.max(last_pass * PASS_DUTY);
            let elapsed = asked.elapsed();
            if elapsed < wait { thread::sleep(wait - elapsed); }
        }
        while !work.job.as_ref().is_some_and(|job| job.request.mode == bench::Mode::Offline) {
            match receiver.try_recv() { Ok(newer) => work = newer, Err(_) => break }
        }
        let RoomWork { frame, job } = work;
        let tagged = job.is_some();
        let mut pass_failed = false;
        let measurement = job.as_ref().is_some_and(|job| job.request.phase == bench::Phase::Measurement);
        let offline = job.as_ref().is_some_and(|job| job.request.mode == bench::Mode::Offline);
        let queue_wall_us = job.as_ref().map(|job| bench::micros(job.queued.elapsed()));
        if stop.load(Ordering::Acquire) { return Ok(()); }
        last_asked = Some(Instant::now());
        let cycle_start=if benchmark {super::audiobench::thread_cycles()} else {None};
        let started = Instant::now();
        // A change goes into the scene only while no pass runs: here.
        let scene_changed = movers.update(&mut scene, &frame.movers);
        if scene_changed { scene.commit(); }

        let exact = listener_space(&frame.listener);
        // Hold the listener's place for the pass until he really moved.
        let listener = match last_listener.filter(|_| !offline) {
            Some(held) => {
                let (dx, dy, dz) = (exact.origin.x - held.x, exact.origin.y - held.y, exact.origin.z - held.z);
                if dx * dx + dy * dy + dz * dz < ROOM_LISTENER_HOLD_M * ROOM_LISTENER_HOLD_M {
                    CoordinateSystem { origin: held, ..exact }
                } else {
                    exact
                }
            }
            None => exact,
        };
        let moved = last_listener.is_none_or(|last| {
            let (dx, dy, dz) = (listener.origin.x - last.x, listener.origin.y - last.y, listener.origin.z - last.z);
            dx * dx + dy * dy + dz * dz > SETTLE_DISTANCE_M * SETTLE_DISTANCE_M
        });
        let use_reflections = reflections();
        let authored_room = frame.authored.as_ref()
            .filter(|_| use_reflections && eal_reverb() && shared.authored_supported.load(Ordering::Acquire))
            .and_then(|map| super::steam_eal::room(map, frame.listener.origin));
        let native_reflections = use_reflections && authored_room.is_none();
        settled = if !native_reflections || moved || scene_changed { 0 } else { settled.saturating_add(1) };
        shared.reset_reason.store(if moved { 1 } else if scene_changed { 2 } else { 0 }, Ordering::Relaxed);
        last_listener = Some(listener.origin);

        // An authored room is rendered by Steam's parametric effect, instead
        // of tracing a second room. Unsupported presets retain native convolution.
        if let Ok(mut room) = shared.authored_room.lock() { *room = authored_room; }
        shared.authored_active.store(authored_room.is_some(), Ordering::Release);
        shared.rays.store(if native_reflections { rays } else { 0 }, Ordering::Relaxed);
        let use_paths = paths();
        let paths_started = tagged.then(Instant::now);
        let authored_map = frame.authored.as_ref().filter(|map| {
            use_paths && eal_paths() && map.has_guide_points()
        });
        if authored_map.is_some() && !trace_attempted && !frame.sources.is_empty() {
            trace_attempted = true;
            match super::steam_eal::Trace::build(Arc::clone(&mesh), |id| movers.was_placed(id), &|| stop.load(Ordering::Acquire)) {
                Ok(trace) => authored_trace = Some(trace),
                Err(error) => eprintln!("STEAM AUDIO EAL route validation unavailable: {error}"),
            }
        }
        // Update even when the toggle is off, so disappeared movers stay absent.
        if let Some(trace) = authored_trace.as_mut() { trace.update(&frame.movers); }
        // Which sources look for a way round the corners: the nearest ones.
        let want_paths = use_paths && probes.is_some();
        let mut candidates: Vec<&RoomPathSource> = if want_paths || (authored_map.is_some() && authored_trace.is_some()) {
            frame.sources.iter().collect()
        } else {
            Vec::new()
        };
        let listener_origin = frame.listener.origin;
        candidates.sort_by(|a, b| {
            let d = |p: [f32; 3]| (0..3).map(|i| (p[i] - listener_origin[i]).powi(2)).sum::<f32>();
            d(a.origin).total_cmp(&d(b.origin))
        });
        candidates.truncate(MAX_PATH_SOURCES);
        let mut authored = Vec::new();
        if let (Some(map), Some(trace)) = (authored_map, authored_trace.as_ref()) {
            candidates.retain(|candidate| {
                if let Some((point, length)) = super::steam_eal::route(trace, map, candidate.origin, listener_origin, PATH_VIS_RANGE_M * JKA_UNITS_PER_METER) {
                    authored.push((*candidate, point, length));
                    false // one renderer per indirect path, not two
                } else { true }
            });
        }
        if !want_paths { candidates.clear(); }
        let mut changed = false;
        let wanted: std::collections::HashSet<u64> = candidates.iter().map(|source| source.id).collect();
        path_sources.retain(|id, entry| {
            let keep = wanted.contains(id);
            if !keep {
                simulator.remove_source(&entry.source);
                entry.gains.clear_path();
                changed = true;
            }
            keep
        });
        for candidate in &candidates {
            if path_sources.contains_key(&candidate.id) { continue; }
            match SimulationSource::<Direct, (), Pathing>::try_new_subset(&simulator) {
                Ok(source) => {
                    simulator.add_source(&source);
                    path_sources.insert(candidate.id, PathSource { source, channel: candidate.channel, gains: Arc::clone(&candidate.gains) });
                    changed = true;
                }
                Err(error) => { pass_failed = true; eprintln!("STEAM AUDIO PATH SOURCE WARNING: {error}"); }
            }
        }
        if measurement && (echo_receiver.is_some() || (native_reflections && echo()
            && (echo_batch.is_none() || bench_echo_bounces != Some(bounces())))) {
            if let Some(job) = job { let _ = job.reply.try_send(Err("Steam benchmark echo not prepared for current bounces; no bake in measurement".into())); }
            return Err("Steam benchmark measurement attempted with unready echo".into());
        }
        if !measurement && (!tagged || native_reflections) && authored_room.is_none() && echo() && echo_batch.is_none() && echo_receiver.is_none() && shared.echo_state.load(Ordering::Relaxed) != 3 {
            if let (Some(dir), Some(bake)) = (&echo_dir, &bake) {
                let loaded = if tagged { load_benchmark_echo(&context, dir, bake.probe_count, bounces()) } else { load_echo(&context, dir) };
                match loaded {
                    Some(batch) => {
                        batch.commit();
                        simulator.add_probe_batch(&batch);
                        changed = true;
                        shared.echo_probes.store(batch.num_probes() as u32, Ordering::Relaxed);
                        shared.echo_state.store(2, Ordering::Release);
                        devprintln!(1, "STEAM AUDIO ECHO: precalculated echo read from {}", dir.join(ECHO_FILE).display());
                        echo_batch = Some(batch);
                        if tagged { echo_cache_hit = Some(true); bench_echo_bounces = Some(bounces()); }
                    }
                    None => {
                        if job.as_ref().is_some_and(|job| !job.request.allow_echo_bake) {
                            if let Some(job) = job { let _ = job.reply.try_send(Err("Steam benchmark warm echo cache missing or invalid".into())); }
                            return Err("Steam benchmark warm echo cache missing or invalid".into());
                        }
                        if tagged { echo_cache_hit = Some(false); bench_echo_bounces = Some(bounces()); echo_bake_started = Some(Instant::now()); }
                        echo_receiver = Some(start_echo_bake(Arc::clone(bake), dir.clone(), bounces(), Arc::clone(&shared_echo_progress)));
                        shared.echo_state.store(1, Ordering::Release);
                    }
                }
            }
        }
        if let Some(receiver) = &echo_receiver {
            match receiver.try_recv() {
                Ok(Ok(batch)) => {
                    batch.commit();
                    simulator.add_probe_batch(&batch);
                    changed = true;
                    shared.echo_probes.store(batch.num_probes() as u32, Ordering::Relaxed);
                    shared.echo_state.store(2, Ordering::Release);
                    echo_batch = Some(batch);
                    echo_bake_observed_us = echo_bake_started.take().map(|started| bench::micros(started.elapsed()));
                    echo_receiver = None;
                }
                Ok(Err(error)) => {
                    eprintln!("STEAM AUDIO ECHO BAKE FAILED: {error}");
                    shared.set_error(format!("echo bake failed: {error}"));
                    shared.echo_state.store(3, Ordering::Release);
                    echo_receiver = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    shared.echo_state.store(3, Ordering::Release);
                    echo_receiver = None;
                }
            }
        }
        shared.echo_progress.store(shared_echo_progress.load(Ordering::Relaxed), Ordering::Relaxed);
        if tagged && native_reflections && echo() && (bake.is_none() || shared.echo_state.load(Ordering::Acquire) == 3) {
            if let Some(job) = job { let _ = job.reply.try_send(Err("Steam benchmark requested echo unavailable: missing path bake or echo bake failed".into())); }
            return Err("Steam benchmark requested echo unavailable".into());
        }
        let echo_baked = echo() && echo_batch.is_some();
        let path_setup_us = paths_started.map(|started| bench::micros(started.elapsed()));
        let reflection_started = tagged.then(Instant::now);
        let mut reflection_bounces = None;

        // The slots follow what the game thread chose; a slot taken out of the
        // simulator rings out of its last response in the audio thread.
        let mut slot_ids = vec![0_u64; slots as usize];
        for (i, source) in slot_sources.iter().enumerate() {
            let wanted = native_reflections && !echo_baked && frame.slots.get(i).copied().flatten().is_some();
            if wanted != slot_added[i] {
                if wanted { simulator.add_source(source); } else { simulator.remove_source(source); }
                slot_added[i] = wanted;
                changed = true;
            }
            if !wanted { shared.slot_ready[i].store(0, Ordering::Release); }
        }
        if changed { simulator.commit(); }

        if native_reflections {
            let bounces = bounces();
            reflection_bounces = Some(bounces);
            let shared_inputs = SimulationSharedInputs::new(listener).with_reflections(ReflectionsSharedInputs {
                num_rays: rays,
                num_bounces: bounces,
                duration: shared.seconds,
                order: REVERB_ORDER,
                irradiance_min_distance: 1.0,
            });
            simulator
                .set_shared_reflections_inputs(&shared_inputs)
                .map_err(|error| format!("invalid reflection inputs: {error}"))?;
            // The echo where the listener stands: from the probes around him
            // (no ray, nothing that starts anew) or traced this pass.
            let baked = echo_baked.then_some(BakedDataIdentifier::Reflections { variation: BakedDataVariation::Reverb });
            let inputs = SimulationInputs {
                source: listener,
                parameters: SimulationParameters::new().with_reflections(ConvolutionParameters { baked_data_identifier: baked }),
            };
            reverb.set_reflections_inputs(&inputs).map_err(|error| format!("invalid reverb inputs: {error}"))?;
            for (i, source) in slot_sources.iter().enumerate() {
                if echo_baked { break; }
                let Some(slot) = frame.slots.get(i).copied().flatten() else { continue };
                let inputs = SimulationInputs {
                    source: source_space(slot.origin),
                    parameters: SimulationParameters::new().with_reflections(ConvolutionParameters { baked_data_identifier: None }),
                };
                if let Err(error) = source.set_reflections_inputs(&inputs) {
                    pass_failed = true;
                    eprintln!("STEAM AUDIO SLOT INPUT WARNING: {error}");
                    continue;
                }
                slot_ids[i] = slot.id;
            }
            simulator.run_reflections().map_err(|error| format!("reflections pass failed: {error}"))?;
            // A pass with the sound in it is done: its impulse response is its own.
            for (i, source) in slot_sources.iter().enumerate() {
                if slot_ids[i] == 0 { continue; }
                if !slot_published[i] {
                    match source.get_reflections_outputs() {
                        Ok(params) => {
                            if let Ok(mut slot) = shared.slot_params[i].lock() { *slot = Some(params); }
                            slot_published[i] = true;
                        }
                        Err(error) => {
                            pass_failed = true;
                            eprintln!("STEAM AUDIO SLOT OUTPUT WARNING: {error}");
                            continue;
                        }
                    }
                }
                shared.slot_ready[i].store(slot_ids[i], Ordering::Release);
            }
            shared.bounces.store(bounces, Ordering::Relaxed);
            if !reverb_published {
                match reverb.get_reflections_outputs() {
                    Ok(params) => {
                        if let Ok(mut slot) = shared.reverb_params.lock() { *slot = Some(params); }
                        reverb_published = true;
                    }
                    Err(error) => { pass_failed = true; eprintln!("STEAM AUDIO REVERB OUTPUT WARNING: {error}"); }
                }
            }
        }

        let reflection_us = reflection_started.map(|started| bench::micros(started.elapsed()));
        let path_started = tagged.then(Instant::now);
        let mut native_paths = tagged.then(HashMap::new);
        let mut found = 0_u32;
        if want_paths && !path_sources.is_empty() {
            let debug = DEBUG_SEGMENTS.load(Ordering::Relaxed);
            if let Ok(mut list) = segments.lock() { list.clear(); }
            let shared_inputs = SimulationSharedInputs::new(listener).with_pathing();
            let shared_inputs = if debug { shared_inputs.with_pathing_visualization_callback(visualization.clone()) } else { shared_inputs };
            simulator
                .set_shared_pathing_inputs(&shared_inputs)
                .map_err(|error| format!("invalid path inputs: {error}"))?;
            let batch = probes.as_ref().expect("want_paths implies probes");
            for candidate in &candidates {
                let Some(entry) = path_sources.get(&candidate.id) else { continue };
                let key = (entry.channel, frame.jk2);
                let ambience = entry.gains.ambience_attenuation();
                let fade = if let Some((full, attenuation)) = ambience {
                    DistanceAttenuationCallback::new(move |meters: f32| linear_fade(meters * JKA_UNITS_PER_METER, full, attenuation))
                } else { fades.entry(key).or_insert_with(|| {
                    let (channel, jk2) = key;
                    DistanceAttenuationCallback::new(move |meters: f32| game_fade(meters * JKA_UNITS_PER_METER, channel, jk2))
                }).clone() };
                let inputs = SimulationInputs {
                    source: source_space(candidate.origin),
                    parameters: SimulationParameters::new()
                        .with_direct(DirectSimulationParameters::new().with_distance_attenuation(
                            DistanceAttenuationModel::Callback { callback: fade, dirty: ambience.is_some() },
                        ))
                        .with_pathing(PathingSimulationParameters {
                            pathing_probes: batch.clone(),
                            visibility_radius: PATH_RADIUS_M,
                            visibility_threshold: PATH_THRESHOLD,
                            visibility_range: PATH_VIS_RANGE_M,
                            pathing_order: REVERB_ORDER,
                            // Each stretch of a baked way is tested against the
                            // live scene (doors where they are now), and a blocked
                            // one is replaced by a way found in real time.
                            enable_validation: true,
                            find_alternate_paths: true,
                            deviation: DeviationModel::default(),
                        }),
                };
                // Set with the direct flag too, so the source keeps its
                // distance callback alive (pathing reads that model).
                if let Err(error) = entry.source.set_inputs_subset::<Direct, (), Pathing, Direct, (), Pathing>(&inputs) {
                    pass_failed = true;
                    eprintln!("STEAM AUDIO PATH INPUT WARNING: {error}");
                }
            }
            simulator.run_pathing().map_err(|error| format!("path pass failed: {error}"))?;
            for (&id, entry) in &path_sources {
                match entry.source.get_outputs_subset::<(), (), Pathing>() {
                    Ok(outputs) => {
                        // Steam Audio fills the SH pointer and EQ, leaving the
                        // order for the caller. AudioNimbus uses it to size
                        // the SH slice, so supply the order used for this run
                        // before converting the raw outputs.
                        // SAFETY: outputs owns the allocated result on this worker.
                        unsafe { (*outputs.raw_ptr()).pathing.order = REVERB_ORDER as i32; }
                        let params = outputs.pathing();
                        match <[f32; 4]>::try_from(params.sh_coeffs) {
                            Ok(sh) if sh.iter().any(|&value| value != 0.0) => {
                                found += 1;
                                entry.gains.set_path(sh, params.eq_coeffs);
                                if let Some(paths) = &mut native_paths { paths.insert(id, (sh, params.eq_coeffs)); }
                            }
                            _ => entry.gains.clear_path(),
                        }
                    }
                    Err(error) => {
                        entry.gains.clear_path();
                        pass_failed = true;
                        eprintln!("STEAM AUDIO PATH OUTPUT WARNING: {error}");
                    }
                }
            }
            if debug {
                if let (Ok(list), Ok(mut published)) = (segments.lock(), shared.segments.lock()) {
                    published.clear();
                    published.extend_from_slice(&list);
                }
            }
        } else if let Ok(mut published) = shared.segments.lock() {
            published.clear();
        }

        // Publish authored results after native removal/outputs (which may clear
        // a source that switched providers). Clear vanished authored paths only.
        let authored_ids: std::collections::HashSet<_> = authored.iter().map(|(s,_,_)| s.id).collect();
        authored_previous.retain(|id,gains| {
            if authored_ids.contains(id) { true } else {
                if !path_sources.contains_key(id) { gains.clear_path(); }
                false
            }
        });
        for (candidate, point, length) in &authored {
            let gain = if let Some((full, attenuation)) = candidate.gains.ambience_attenuation() {
                linear_fade(*length, full, attenuation)
            } else if candidate.gains.room_box.load(Ordering::Relaxed) { 1. } else { game_fade(*length, candidate.channel, frame.jk2) };
            candidate.gains.set_path(super::steam_eal::sh(listener_origin, *point, gain), super::steam_eal::bend_eq(candidate.origin, *point, listener_origin));
            authored_previous.insert(candidate.id, Arc::clone(&candidate.gains));
            if DEBUG_SEGMENTS.load(Ordering::Relaxed) {
                if let Ok(mut list) = shared.segments.lock() {
                    if list.len() + 2 <= MAX_DEBUG_SEGMENTS {
                        list.push(RoomSegment { from: candidate.origin, to: *point, blocked: false, authored: true });
                        list.push(RoomSegment { from: *point, to: listener_origin, blocked: false, authored: true });
                    }
                }
            }
        }
        shared.authored_paths.store(authored.len() as u32, Ordering::Relaxed);
        found += authored.len() as u32;
        shared.path_sources.store((path_sources.len() + authored.len()) as u32, Ordering::Relaxed);
        shared.paths_found.store(found, Ordering::Relaxed);
        shared.settled_passes.store(settled, Ordering::Relaxed);
        let elapsed=started.elapsed().as_micros().min(u64::MAX as u128) as u64;
        shared.pass_micros.store(elapsed, Ordering::Relaxed);
        if benchmark {shared.probe_timing.record(elapsed,super::audiobench::cycle_delta(cycle_start));}
        shared.passes.fetch_add(1, Ordering::AcqRel);
        if let Some(job) = job {
            let stamp = job.request.stamp;
            let path_solve_us = path_started.map(|at| bench::micros(at.elapsed()));
            let worker_wall_us = bench::micros(started.elapsed());
            let guided_count = bake.as_ref().filter(|_| probes.is_some()).map_or(0, |b| b.guided_probe_count);
            let mode = if authored_room.is_some() { "authored_parametric" }
                else if !native_reflections { "off" }
                else if echo_baked { "baked_convolution" } else { "realtime_convolution" };
            let echo_state = shared.echo_state.load(Ordering::Acquire);
            let measurement_ready = !pass_failed && (!native_reflections || !echo() || (echo_baked && bench_echo_bounces == Some(bounces())))
                && echo_receiver.is_none() && (!native_reflections || reverb_published);
            let mut rows = vec![bench::row(stamp, "acoustics", None, json!({
                "reverb_rt60_s": authored_room.map(|r| r.rt60),
                "eal_used": authored_room.is_some(),
                "extensions": {"steam": {
                    "stage":"room_solver_publication", "reflection_mode":mode,
                    "listener_pos_gu": steam_to_jka_point(listener.origin), "listener_requested_pos_gu":frame.listener.origin,
                    "eal_sha256":job.request.eal_sha256.as_deref(), "eal_reverb_used":authored_room.is_some(),
                    "eal_room_preset":authored_room.map(|r| r.preset), "eal_room_gain":authored_room.map(|r| r.gain),
                    "eal_paths_used_count":authored.len(), "eal_guided_probes_in_loaded_batch":guided_count,
                    "eal_probes_used_per_lookup":null, "native_path_probes":probes.as_ref().map_or(0, ProbeBatch::num_probes),
                    "reflection_rays_configured":rays,"reflection_bounces_configured":reflection_bounces,
                    "ray_count_measured":null,"shared_listener_simulation":native_reflections,
                    "reflection_slots_configured":slots,"reflection_slots_published":shared.slot_ready.iter().filter(|id| id.load(Ordering::Acquire)!=0).count(),
                    "path_sources_budget":MAX_PATH_SOURCES,"path_sources_found":found,
                    "echo_state":echo_state,"echo_cache_hit":echo_cache_hit,"echo_bake_observed_wall_us":echo_bake_observed_us,
                    "echo_bake_bounces":bench_echo_bounces,"settled_passes":settled,"ir_duration_configured_s":shared.seconds,
                    "measured_ir":null,"early_reflections":null,"measurement_ready":measurement_ready,"pass_failed":pass_failed,
                    "eal_flags":{"reverb":eal_reverb(),"paths":eal_paths(),"obstruction":eal_obstruction(),"probes":eal_probes()}
                }}
            })), bench::row(stamp, "performance", None, json!({
                "worker_wall_us":worker_wall_us, "source_count":frame.sources.len(),
                "extensions":{"steam":{"queue_wall_us":queue_wall_us,"reflection_wall_us":reflection_us,
                    "path_setup_and_echo_poll_wall_us":path_setup_us,"path_solve_publish_wall_us":path_solve_us,
                    "threads_configured":threads,"dsp_errors_total":shared.dsp_errors.load(Ordering::Relaxed)}}
            }))];
            // Use scene IDs, not allocator addresses. Native path length is not
            // exposed by this wrapper; authored route has an actual length.
            for (&id, scene_id) in &job.request.source_ids {
                let route = authored.iter().find(|(s, _, _)| s.id == id);
                let native = native_paths.as_ref().and_then(|p| p.get(&id));
                let slot = slot_ids.iter().enumerate().position(|(i, &slot_id)| slot_id == id && shared.slot_ready[i].load(Ordering::Acquire) == id);
                rows.push(bench::row(stamp, "acoustics", Some(scene_id), json!({
                    "route_kind": if route.is_some() { "eal_guide" } else if native.is_some() { "steam_probe_path" } else { "none" },
                    "path_length_m":route.map(|(_, _, length)| *length / JKA_UNITS_PER_METER),
                    "apparent_pos_gu":route.map(|(_, point, _)| *point),"eal_used":route.is_some(),
                    "extensions":{"steam":{"stage":"source_room_publication","native_path_sh":native.map(|p| p.0),"native_path_eq":native.map(|p| p.1),
                        "reflection_slot_published":slot,"eal_sha256":job.request.eal_sha256.as_deref(),"eal_path_used":route.is_some()}}
                })));
            }
            if stop.load(Ordering::Acquire) { return Ok(()); }
            let result = if measurement && !measurement_ready { Err("Steam benchmark room output not ready".into()) }
                else { Ok(bench::RoomResult { stamp, rows, completed:Instant::now(), measurement_ready }) };
            let _ = job.reply.try_send(result);
        }
    }
}

/// The precalculated echo of a level from its cache, when there is one with
/// reverb data in it.
fn load_echo(context: &Context, dir: &std::path::Path) -> Option<ProbeBatch> {
    let manifest: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join(ECHO_MANIFEST)).ok()?).ok()?;
    if manifest.get("version").and_then(serde_json::Value::as_u64) != Some(ECHO_VERSION) { return None; }
    let bytes = std::fs::read(dir.join(ECHO_FILE)).ok()?;
    let mut serialized = SerializedObject::try_with_buffer(context, bytes).ok()?;
    let batch = ProbeBatch::load(context, &mut serialized).ok()?;
    let reverb = batch.data_size(BakedDataIdentifier::Reflections { variation: BakedDataVariation::Reverb });
    (batch.num_probes() >= 2 && reverb > 0).then_some(batch)
}

/// Benchmark cache identity is isolated by the host-supplied input digest;
/// additionally validate the echo-specific settings and actual probe count.
fn load_benchmark_echo(context: &Context, dir: &std::path::Path, probes: usize, bounces: u32) -> Option<ProbeBatch> {
    let manifest: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join(ECHO_MANIFEST)).ok()?).ok()?;
    if manifest["rays"].as_u64() != Some(u64::from(ECHO_BAKE_RAYS))
        || manifest["diffuse_samples"].as_u64() != Some(u64::from(ECHO_BAKE_DIFFUSE))
        || manifest["bounces"].as_u64() != Some(u64::from(bounces))
        || manifest["seconds"].as_f64() != Some(f64::from(REVERB_SECONDS))
        || manifest["order"].as_u64() != Some(u64::from(REVERB_ORDER))
        || manifest["probes"].as_u64() != Some(probes as u64) { return None; }
    load_echo(context, dir).filter(|batch| batch.num_probes() == probes)
}

/// Works the echo of a level out at its probes, in a thread of its own with
/// half the cores, keeps it in the level's cache and hands the probes back.
/// It is never stopped inside Steam Audio; a bake for a level that is gone
/// still finishes and is kept for the next visit.
fn start_echo_bake(
    bake: Arc<SteamAudioBakeData>,
    dir: std::path::PathBuf,
    bounces: u32,
    progress: Arc<AtomicU32>,
) -> mpsc::Receiver<Result<ProbeBatch, String>> {
    let (sender, receiver) = mpsc::channel();
    let spawned = thread::Builder::new().name("steam-audio-echo-bake".into()).spawn(move || {
        let result = (|| -> Result<ProbeBatch, String> {
            let context = Context::default();
            // The world alone, as the paths were baked: brush models move.
            let serialized = SerializedObject::try_with_buffer(&context, bake.scene_bytes.to_vec())
                .map_err(|error| format!("could not wrap the baked scene: {error}"))?;
            let scene = Scene::<DefaultRayTracer>::load(&context, &serialized)
                .map_err(|error| format!("could not load the baked scene: {error}"))?;
            let mut probes_object = SerializedObject::try_with_buffer(&context, bake.probe_batch_bytes.to_vec())
                .map_err(|error| format!("could not wrap the probes: {error}"))?;
            let mut batch = ProbeBatch::load(&context, &mut probes_object)
                .map_err(|error| format!("could not load the probes: {error}"))?;
            batch.commit();
            let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1)) as u32;
            let started = Instant::now();
            devprintln!(1, "STEAM AUDIO ECHO: working out the echo of this level in the background ({} probes, {ECHO_BAKE_RAYS} rays, {ECHO_BAKE_DIFFUSE} diffuse samples, {bounces} bounces, {threads} threads)", batch.num_probes());
            let progress = Arc::clone(&progress);
            audionimbus::ReflectionsBaker::<DefaultRayTracer>::new()
                .bake_with_progress_callback(&context, &mut batch, &scene, audionimbus::ReflectionsBakeParams {
                    identifier: BakedDataIdentifier::Reflections { variation: BakedDataVariation::Reverb },
                    bake_flags: audionimbus::ReflectionsBakeFlags::BAKE_CONVOLUTION,
                    num_rays: ECHO_BAKE_RAYS,
                    num_diffuse_samples: ECHO_BAKE_DIFFUSE,
                    num_bounces: bounces,
                    simulated_duration: REVERB_SECONDS,
                    saved_duration: REVERB_SECONDS,
                    order: REVERB_ORDER,
                    num_threads: threads,
                    irradiance_min_distance: 1.0,
                    bake_batch_size: 1,
                }, audionimbus::ProgressCallback::new(move |fraction| {
                    progress.store((fraction.clamp(0.0, 1.0) * 100.0) as u32, Ordering::Relaxed);
                }))
                .map_err(|error| format!("reflections bake failed: {error}"))?;
            let bytes = batch.try_save(&context).map_err(|error| format!("could not serialize the echo: {error}"))?.to_vec();
            std::fs::create_dir_all(&dir).map_err(|error| format!("could not create {}: {error}", dir.display()))?;
            crate::steam_audio::atomic_write(&dir.join(ECHO_FILE), &bytes)?;
            let manifest = serde_json::json!({
                "version": ECHO_VERSION, "rays": ECHO_BAKE_RAYS, "diffuse_samples": ECHO_BAKE_DIFFUSE,
                "bounces": bounces, "seconds": REVERB_SECONDS, "order": REVERB_ORDER, "probes": batch.num_probes(),
                "bake_wall_us": bench::micros(started.elapsed()),
            });
            crate::steam_audio::atomic_write(&dir.join(ECHO_MANIFEST), manifest.to_string().as_bytes())?;
            devprintln!(1, "STEAM AUDIO ECHO: the echo of this level is worked out, {} probes in {:.1} s, {:.1} MiB, kept in {}",
                batch.num_probes(), started.elapsed().as_secs_f32(), bytes.len() as f64 / (1024.0 * 1024.0), dir.join(ECHO_FILE).display());
            Ok(batch)
        })();
        let _ = sender.send(result);
    });
    if let Err(error) = spawned {
        let (sender, receiver) = mpsc::channel();
        let _ = sender.send(Err(format!("could not start the echo bake thread: {error}")));
        return receiver;
    }
    receiver
}

// ---- the reverb bus ----------------------------------------------------------

/// Mono sends of every voice, summed by the time of the mixer. Voices add the
/// block they render at the frame it will be heard; the reverb takes each
/// block one block later, when every voice that sounds then has added to it.
pub(super) struct ReverbBus {
    ring: Mutex<BusRing>,
}
struct BusRing {
    samples: Box<[f32]>,
    /// Frames before this were taken; nothing may be added there again.
    read: u64,
}
impl ReverbBus {
    pub(super) fn new() -> Self {
        Self { ring: Mutex::new(BusRing { samples: vec![0.0; BUS_FRAMES].into_boxed_slice(), read: 0 }) }
    }
    pub(super) fn add(&self, start: u64, block: &[f32]) {
        let Ok(mut ring) = self.ring.lock() else { return };
        let read = ring.read;
        for (offset, &sample) in block.iter().enumerate() {
            let frame = start + offset as u64;
            // Late (already heard) or so far ahead it would wrap onto unread frames.
            if frame < read || frame >= read + (BUS_FRAMES - STEAM_AUDIO_HRTF_FRAME_SIZE as usize) as u64 { continue; }
            ring.samples[frame as usize % BUS_FRAMES] += sample;
        }
    }
    fn take(&self, start: u64, out: &mut [f32]) {
        let Ok(mut ring) = self.ring.lock() else { out.fill(0.0); return };
        for (offset, slot) in out.iter_mut().enumerate() {
            let index = (start + offset as u64) as usize % BUS_FRAMES;
            *slot = ring.samples[index];
            ring.samples[index] = 0.0;
        }
        ring.read = start + out.len() as u64;
    }
}

/// What a voice needs to take part in the room: the bus and the mixer's time
/// to send by, and the listener for its path effect.
pub(super) struct RoomLink {
    pub bus: Arc<ReverbBus>,
    /// A bus per slot of reflections of a sound of its own.
    pub slot_buses: Vec<ReverbBus>,
    pub clock: Arc<AtomicU64>,
    pub listener: Arc<ListenerAtomics>,
    pub shared: Arc<RoomShared>,
}

/// The room a voice takes part in, read by the voice every block: the room
/// is restarted (new rays, slots, bake, level) under voices that keep playing,
/// and each must send to the bus the reverb that runs now reads.
#[derive(Default)]
pub(super) struct RoomLinkCell {
    link: Mutex<Option<Arc<RoomLink>>>,
}
impl RoomLinkCell {
    pub(super) fn set(&self, link: Option<Arc<RoomLink>>) {
        if let Ok(mut slot) = self.link.lock() { *slot = link; }
    }
    /// The current room; None when the cell is busy (try again next block).
    pub(super) fn current(&self) -> Option<Option<Arc<RoomLink>>> {
        self.link.try_lock().ok().map(|slot| slot.clone())
    }
}

/// A voice's way round the corners: its effect and the smoothed direction.
pub(super) struct VoicePath {
    effect: PathEffect,
    hrtf: Hrtf,
    sh: [f32; 4],
    fresh: bool,
    pub(super) last_hidden: f32,
    pub(super) left: Vec<f32>,
    pub(super) right: Vec<f32>,
    input: Vec<f32>,
}
impl VoicePath {
    pub(super) fn try_new(context: &Context, audio: &AudioSettings, hrtf: &Hrtf) -> Result<Self, String> {
        let effect = PathEffect::try_new(context, audio, &PathEffectSettings {
            max_order: REVERB_ORDER,
            spatialization: Some(Spatialization { speaker_layout: SpeakerLayout::Stereo, hrtf: hrtf.clone() }),
        }).map_err(|error| format!("could not create a Steam Audio path effect: {error}"))?;
        let frame = audio.frame_size as usize;
        Ok(Self {
            effect,
            hrtf: hrtf.clone(),
            sh: [0.0; 4],
            fresh: true,
            last_hidden: 0.0,
            left: vec![0.0; frame],
            right: vec![0.0; frame],
            input: vec![0.0; frame],
        })
    }
    pub(super) fn reset(&mut self) {
        self.effect.reset();
        self.fresh = true;
        self.last_hidden = 0.0;
        self.left.fill(0.0);
        self.right.fill(0.0);
    }
    /// Renders `mono` (at `level`) round the corners into `left`/`right`.
    ///
    /// Called on Steam Audio directly: a spatialized path effect writes two
    /// channels (ears or speakers), while AudioNimbus' wrapper requires the
    /// ambisonic channel count of the unspatialized effect and refuses a
    /// stereo buffer, which left every voice without its way round corners.
    /// With panning Steam Audio writes one channel per buffer channel, so the
    /// buffer must be exactly stereo.
    pub(super) fn render(&mut self, mono: &[f32], level: f32, path: ([f32; 4], [f32; 3]), binaural: bool, listener: CoordinateSystem) -> bool {
        let (target, eq) = path;
        for i in 0..4 {
            self.sh[i] = if self.fresh { target[i] } else { self.sh[i] + (target[i] - self.sh[i]) * PATH_SMOOTH };
        }
        self.fresh = false;
        for (out, &sample) in self.input.iter_mut().zip(mono) { *out = sample * level; }
        let flag = |on: bool| if on { audionimbus_sys::IPLbool::IPL_TRUE } else { audionimbus_sys::IPLbool::IPL_FALSE };
        let mut sh = self.sh;
        let mut params = audionimbus_sys::IPLPathEffectParams {
            eqCoeffs: eq,
            shCoeffs: sh.as_mut_ptr(),
            order: REVERB_ORDER as i32,
            binaural: flag(binaural),
            hrtf: self.hrtf.raw_ptr(),
            listener: listener.into(),
            normalizeEQ: flag(!path_loss()),
        };
        let n = self.input.len();
        let mut input_channels = [self.input.as_mut_ptr()];
        let mut output_channels = [self.left.as_mut_ptr(), self.right.as_mut_ptr()];
        let mut input = audionimbus_sys::IPLAudioBuffer { numChannels: 1, numSamples: n as i32, data: input_channels.as_mut_ptr() };
        let mut output = audionimbus_sys::IPLAudioBuffer { numChannels: 2, numSamples: n as i32, data: output_channels.as_mut_ptr() };
        // SAFETY: the effect was made for this frame size and one order; the
        // buffers are `n` frames, the input mono and the output stereo as the
        // effect's stereo speaker layout requires; `sh` outlives the call.
        unsafe { audionimbus_sys::iplPathEffectApply(self.effect.raw_ptr(), &mut params, &mut input, &mut output); }
        true
    }
}

// ---- the reverb, rendered on the audio thread ---------------------------------

/// The room around the listener, rendered from the reverb bus: convolution
/// with the last pass's impulse response, then the four directions turned to
/// how the listener stands and decoded to two ears or two speakers.
struct SlotEffect {
    effect: ReflectionEffect<Convolution>,
    params: Option<ReflectionEffectParams<Convolution>>,
    read: Option<u64>,
    /// Frames since the slot last had anything in it: past the length of a
    /// room's ring it is silent and not convolved.
    quiet: usize,
}

pub(super) struct SteamReverbSource {
    link: Arc<RoomLink>,
    effect: ReflectionEffect<Convolution>,
    authored_effect: Option<ReflectionEffect<Parametric>>,
    authored: Option<super::steam_eal::AuthoredRoom>,
    authored_params: Option<ReflectionEffectParams<Parametric>>,
    authored_size: u32,
    authored_output: Vec<f32>,
    slots: Vec<SlotEffect>,
    mixer: Option<ReflectionMixer<Convolution>>,
    mixed: Vec<f32>,
    scratch: Vec<f32>,
    slot_input: Vec<f32>,
    ring_frames: usize,
    /// Two ears (HRTF) or two speakers (panning), as the voices are rendered.
    decode_binaural: AmbisonicsDecodeEffect,
    decode_panning: AmbisonicsDecodeEffect,
    hrtf: Hrtf,
    binaural: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    rate: source::SampleRate,
    params: Option<ReflectionEffectParams<Convolution>>,
    read: Option<u64>,
    input: Vec<f32>,
    ambisonics: Vec<f32>,
    stereo: Vec<f32>,
    output: Vec<f32>,
    cursor: usize,
    gain: f32,
}

impl SteamReverbSource {
    pub(super) fn try_new(
        link: Arc<RoomLink>,
        context: &Context,
        audio: &AudioSettings,
        hrtf: &Hrtf,
        binaural: Arc<AtomicBool>,
        stop: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let settings = ReflectionEffectSettings {
            impulse_response_size: (link.shared.seconds * audio.sampling_rate as f32) as u32,
            num_channels: REVERB_CHANNELS as u32,
        };
        let effect = ReflectionEffect::<Convolution>::try_new(context, audio, &settings)
            .map_err(|error| format!("could not create the Steam Audio reverb: {error}"))?;
        let authored_settings = ReflectionEffectSettings { num_channels: 1, impulse_response_size: settings.impulse_response_size };
        let authored_effect = match ReflectionEffect::<Parametric>::try_new(context, audio, &authored_settings) {
            Ok(effect) => Some(effect),
            Err(error) => { eprintln!("STEAM AUDIO EAL parametric renderer unavailable; using native reflections: {error}"); None }
        };
        link.shared.authored_supported.store(authored_effect.is_some(), Ordering::Release);
        let mut slots = Vec::with_capacity(link.slot_buses.len());
        for _ in 0..link.slot_buses.len() {
            slots.push(SlotEffect {
                effect: ReflectionEffect::<Convolution>::try_new(context, audio, &settings)
                    .map_err(|error| format!("could not create a Steam Audio reflection slot: {error}"))?,
                params: None,
                read: None,
                quiet: usize::MAX,
            });
        }
        let mixer = if slots.is_empty() {
            None
        } else {
            Some(ReflectionMixer::<Convolution>::try_new(context, audio, &settings)
                .map_err(|error| format!("could not create the Steam Audio reflection mixer: {error}"))?)
        };
        let decoder = |rendering| AmbisonicsDecodeEffect::try_new(context, audio, &AmbisonicsDecodeEffectSettings {
            speaker_layout: SpeakerLayout::Stereo,
            hrtf: hrtf.clone(),
            max_order: REVERB_ORDER,
            rendering,
        }).map_err(|error| format!("could not create the Steam Audio reverb decoder: {error}"));
        let decode_binaural = decoder(Rendering::Binaural)?;
        let decode_panning = decoder(Rendering::Panning)?;
        let frame = audio.frame_size as usize;
        let ring_frames = (link.shared.seconds * audio.sampling_rate as f32) as usize + frame;
        Ok(Self {
            link,
            effect,
            authored_effect, authored: None, authored_params: None, authored_size: authored_settings.impulse_response_size, authored_output: vec![0.; frame],
            slots,
            mixer,
            mixed: vec![0.0; frame * REVERB_CHANNELS],
            scratch: vec![0.0; frame * REVERB_CHANNELS],
            slot_input: vec![0.0; frame],
            ring_frames,
            decode_binaural,
            decode_panning,
            hrtf: hrtf.clone(),
            binaural,
            stop,
            rate: source::SampleRate::new(audio.sampling_rate).expect("audio sample rate is non-zero"),
            params: None,
            read: None,
            input: vec![0.0; frame],
            ambisonics: vec![0.0; frame * REVERB_CHANNELS],
            stereo: vec![0.0; frame * 2],
            output: vec![0.0; frame * 2],
            cursor: frame * 2,
            gain: 0.0,
        })
    }

    fn fill(&mut self) {
        let frame = self.input.len() as u64;
        let now = self.link.clock.load(Ordering::Acquire);
        // One block behind the mixer: every voice heard then has added to it.
        // At startup there is no completed block. Taking frame zero early
        // would advance the bus before any voice can write its first send.
        let Some(behind) = now.checked_sub(frame) else {
            self.output.fill(0.0);
            self.cursor = 0;
            return;
        };
        let start = match self.read {
            Some(read) if read.abs_diff(behind) <= 4 * frame => read,
            _ => behind,
        };
        self.link.bus.take(start, &mut self.input);
        self.read = Some(start + frame);

        let shared = &self.link.shared;
        if self.params.is_none() {
            // Never wait on the worker here: try again next block.
            if let Ok(mut slot) = shared.reverb_params.try_lock() { self.params = slot.take(); }
        }
        if let Ok(room) = shared.authored_room.try_lock() {
            if *room != self.authored {
                if self.authored.is_some() != room.is_some() {
                    if let Some(effect) = self.authored_effect.as_mut() { effect.reset(); }
                }
                self.authored = *room;
                self.authored_params = self.authored.map(|r| ReflectionEffectParams::<Parametric>::new(r.rt60, 1, self.authored_size));
            }
        }
        let bench_active = shared.bench_active.load(Ordering::Relaxed);
        let authored_ring = reflections() && self.authored_params.is_some();
        let ring = reflections() && !authored_ring && self.params.is_some();
        self.ambisonics.fill(0.0);
        if let Some(params) = self.params.as_ref().filter(|_| ring) {
            if let (Ok(input), Ok(mut output)) = (
                AudioBufferRef::try_from(&self.input[..]),
                AudioBufferMut::try_new(&mut self.ambisonics[..], REVERB_CHANNELS),
            ) {
                if self.effect.apply(params, &input, &mut output).is_err() { shared.dsp_errors.fetch_add(1, Ordering::Relaxed); }
                else if bench_active { shared.bench_convolution_blocks.fetch_add(1, Ordering::Relaxed); }
            }
        }
        // The sounds with reflections of their own: each slot's convolution
        // adds into the mixer, which is decoded with the room of the listener.
        // A slot whose sound let go rings out of its last response.
        if let Some(mixer) = self.mixer.as_mut() {
            let frame = self.input.len();
            let mut any = false;
            for (i, slot) in self.slots.iter_mut().enumerate() {
                if slot.params.is_none() {
                    if let Ok(mut taken) = shared.slot_params[i].try_lock() { slot.params = taken.take(); }
                }
                let start = match slot.read {
                    Some(read) if read.abs_diff(behind) <= 4 * frame as u64 => read,
                    _ => behind,
                };
                self.link.slot_buses[i].take(start, &mut self.slot_input);
                slot.read = Some(start + frame as u64);
                let Some(params) = slot.params.as_ref() else { continue };
                let loud = self.slot_input.iter().any(|v| *v != 0.0);
                slot.quiet = if loud { 0 } else { slot.quiet.saturating_add(frame) };
                if slot.quiet > self.ring_frames || !ring { continue; }
                if let (Ok(input), Ok(mut output)) = (
                    AudioBufferRef::try_from(&self.slot_input[..]),
                    AudioBufferMut::try_new(&mut self.scratch[..], REVERB_CHANNELS),
                ) {
                    if slot.effect.apply_into_mixer(params, &input, &mut output, mixer).is_err() { shared.dsp_errors.fetch_add(1, Ordering::Relaxed); }
                }
                any = true;
            }
            if any {
                if let Some(params) = self.params.as_mut() {
                    self.mixed.fill(0.0);
                    if let Ok(mut output) = AudioBufferMut::try_new(&mut self.mixed[..], REVERB_CHANNELS) {
                        if mixer.apply(params, &mut output).is_ok() {
                            for (sum, add) in self.ambisonics.iter_mut().zip(&self.mixed) { *sum += *add; }
                        }
                    }
                }
            }
        }
        self.stereo.fill(0.0);
        let decode = AmbisonicsDecodeEffectParams { order: REVERB_ORDER, hrtf: self.hrtf.clone(), orientation: self.link.listener.load() };
        let decoder = if self.binaural.load(Ordering::Relaxed) { &mut self.decode_binaural } else { &mut self.decode_panning };
        if let (Ok(input), Ok(mut output)) = (
            AudioBufferRef::try_new(&self.ambisonics[..], REVERB_CHANNELS),
            AudioBufferMut::try_new(&mut self.stereo[..], 2),
        ) {
            if decoder.apply(&decode, &input, &mut output).is_err() { shared.dsp_errors.fetch_add(1, Ordering::Relaxed); }
        }
        // Steam's parametric renderer is mono late reverb. Center it equally
        // in stereo; do not layer the convolution response over it.
        if authored_ring {
            self.authored_output.fill(0.);
            if let (Some(effect), Some(params), Ok(input), Ok(mut output)) = (
                self.authored_effect.as_mut(), self.authored_params.as_ref(),
                AudioBufferRef::try_from(&self.input[..]), AudioBufferMut::try_new(&mut self.authored_output[..], 1),
            ) {
                if effect.apply(params, &input, &mut output).is_err() { shared.dsp_errors.fetch_add(1, Ordering::Relaxed); }
                else if bench_active { shared.bench_parametric_blocks.fetch_add(1, Ordering::Relaxed); }
            }
            let gain = self.authored.map_or(0., |r| r.gain) * std::f32::consts::FRAC_1_SQRT_2;
            let n = self.input.len();
            for i in 0..n { self.stereo[i] = self.authored_output[i] * gain; self.stereo[n+i] = self.stereo[i]; }
        }
        let target = if ring || authored_ring { reverb_gain() } else { 0.0 };
        let n = self.input.len();
        let step = (target - self.gain) / n as f32;
        for i in 0..n {
            let gain = self.gain + step * i as f32;
            self.output[i * 2] = self.stereo[i] * gain;
            self.output[i * 2 + 1] = self.stereo[n + i] * gain;
        }
        self.gain = target;
        shared.add_energy(&self.output, true);
        // Heard now, a block after the window it was made from.
        shared.capture_add(start + frame, &self.output);
        self.cursor = 0;
    }
}

impl Iterator for SteamReverbSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.stop.load(Ordering::Relaxed) { return None; }
        if self.cursor >= self.output.len() { self.fill(); }
        let sample = self.output[self.cursor];
        self.cursor += 1;
        Some(sample)
    }
}

impl Source for SteamReverbSource {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> source::ChannelCount { std::num::NonZero::new(2).unwrap() }
    fn sample_rate(&self) -> source::SampleRate { self.rate }
    fn total_duration(&self) -> Option<Duration> { None }
}

// ---- the own player's sounds into the room ------------------------------------

/// What comes from the entity the game listens from (steps, shots, saber
/// swings, the character's voice) is played by the mixer as it always was,
/// in both ears. The room also hears it: this renders nothing but what goes
/// into the reverb, as loud as the game plays it, with no walls and no
/// direction. The reverb is the one of where the listener stands, which for
/// these sounds is the right place.
pub(super) struct RoomSendSource {
    sound: Arc<super::RegisteredSound>,
    gains: Arc<Gains>,
    link: Arc<RoomLink>,
    rate: source::SampleRate,
    position: f64,
    step: f64,
    loop_start: Option<usize>,
    block: Vec<f32>,
    cursor: usize,
    bus_pos: Option<u64>,
    done: bool,
}

impl RoomSendSource {
    pub(super) fn new(sound: Arc<super::RegisteredSound>, gains: Arc<Gains>, link: Arc<RoomLink>, output_rate: u32, loop_start: Option<usize>, start: usize) -> Self {
        let frame = STEAM_AUDIO_HRTF_FRAME_SIZE as usize;
        let step = f64::from(sound.sample_rate.get()) / f64::from(output_rate.max(1));
        Self {
            sound, gains, link,
            rate: source::SampleRate::new(output_rate.max(1)).expect("non-zero rate"),
            position: start as f64, step, loop_start,
            block: vec![0.0; frame], cursor: frame * 2, bus_pos: None, done: false,
        }
    }

    fn fill(&mut self) -> bool {
        if self.done || self.gains.stopping.load(Ordering::Relaxed) { return false; }
        let samples = &self.sound.samples;
        let len = samples.len();
        if len == 0 { return false; }
        let gain = self.gains.hrtf().0;
        for out in self.block.iter_mut() {
            if self.position >= len as f64 {
                match self.loop_start {
                    Some(start) if start < len => self.position = start as f64 + (self.position - len as f64) % (len - start) as f64,
                    _ => { *out = 0.0; self.done = true; continue; }
                }
            }
            let i0 = self.position as usize;
            let frac = (self.position - i0 as f64) as f32;
            let a = samples[i0.min(len - 1)];
            let b = samples[(i0 + 1).min(len - 1)];
            *out = (a + (b - a) * frac) * gain;
            self.position += self.step;
        }
        let clock = self.link.clock.load(Ordering::Acquire);
        let start = match self.bus_pos {
            Some(position) if position.abs_diff(clock) <= 4096 => position,
            _ => clock,
        };
        if reflections() { self.link.bus.add(start, &self.block); }
        self.bus_pos = Some(start + self.block.len() as u64);
        self.cursor = 0;
        true
    }
}

impl Iterator for RoomSendSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.cursor >= self.block.len() * 2 && !self.fill() { return None; }
        self.cursor += 1;
        Some(0.0)
    }
}

impl Source for RoomSendSource {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> source::ChannelCount { std::num::NonZero::new(2).unwrap() }
    fn sample_rate(&self) -> source::SampleRate { self.rate }
    fn total_duration(&self) -> Option<Duration> { None }
}
