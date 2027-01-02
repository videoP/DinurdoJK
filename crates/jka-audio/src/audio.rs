//! Native audio device/mixer and registered SFX cache. No CGame event IDs here.
pub mod variometer;
mod underwater;
pub mod latency;
#[cfg(windows)]
mod low_latency;
mod bench_capture;
pub mod audiobench;
pub use bench_capture::BenchCapture;
use underwater::{DryMusicSource, UnderwaterControl};
mod eal_scene;
mod echofield;
mod positional;
pub use positional::{eal_map_candidates, map_has_eal, read_eal_map, AcousticEngines, EalFallback, PositionalAudio};
use eal_scene::{EalBus, EalVoiceHandle};
use std::{
    collections::{HashMap, HashSet},
    io::Cursor,
    sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, AtomicU8, Ordering},
        mpsc::{self, SyncSender, TrySendError},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use audionimbus::{
    AudioBufferMut, AudioBufferRef, AudioEffectState, AudioSettings as SteamAudioSignalSettings,
    BinauralEffect, BinauralEffectParams, BinauralEffectSettings, Context as SteamAudioContext,
    CoordinateSystem, DefaultRayTracer, Direct, DirectEffect, DirectEffectParams,
    DirectEffectSettings, DirectSimulationParameters, DirectSimulationSettings, Direction, Equalizer,
    Hrtf, HrtfInterpolation, HrtfSettings, Occlusion, OcclusionAlgorithm, Scene, SerializedObject,
    SimulationInputs, SimulationParameters, SimulationSettings, SimulationSharedInputs, Simulator,
    Source as SteamAudioSimulationSource, Transmission, TransmissionParameters,
};
use jka_assets::pk3::AssetSearchPath;
use jka_assets::bsp::AcousticMesh;
use crate::steam_audio::{build_scene_from_acoustic_mesh, jka_to_steam_point, SteamAudioBakeData};
use crate::eal::EalMap;
use crate::eal_worker::{EalWorker, WorkerStatus, LATENCY_BLOCKS, BLOCK_FRAMES};
mod source;
use source::Source;
mod decoder;
use decoder::PcmDecoder;
pub use decoder::PcmDecoder as MediaDecoder;
pub use native_mixer::PreviewOutput;
mod native_mixer;
use native_mixer::{DeviceConfig, DeviceOutput, Mixer, MixerSource, Player};
pub mod steam_room;
pub(crate) mod steam_eal;
use steam_room::{ListenerAtomics, ReverbBus, RoomFrame, RoomLink, RoomLinkCell, RoomPathSource, SteamReverbSource, SteamRoomRuntime, VoicePath};
pub use steam_room::{RoomDebug, RoomSegment};
pub use native_mixer::OfflineOutput;
pub use native_mixer::{low_latency, set_low_latency, take_callback_timing, CallbackTiming};

/// `s_trimSilence`, in ms: stock one-shots with at most this much silence at
/// the head start at their first audible sample. Longer heads are taken as
/// intended and play whole. 0 is off.
static TRIM_SILENCE: AtomicU32 = AtomicU32::new(250);
pub const TRIM_SILENCE_MAX: u32 = 1000;
pub fn trim_silence() -> u32 { TRIM_SILENCE.load(Ordering::Relaxed) }
pub fn set_trim_silence(ms: u32) { TRIM_SILENCE.store(ms.min(TRIM_SILENCE_MAX), Ordering::Relaxed); }

/// `s_captureMix`: the final game mix as the device gets it, stereo.
// Session-only controlled repeat capture. 0 normal, 1 direct/path only,
// 2 reverb only. Simulation and source cursors keep advancing in either mode.
static ACOUSTIC_STEM: AtomicU32 = AtomicU32::new(0);
pub fn acoustic_stem() -> u32 { ACOUSTIC_STEM.load(Ordering::Relaxed) }
pub fn set_acoustic_stem(mode: u32) { ACOUSTIC_STEM.store(mode.min(2), Ordering::Relaxed); }

static MIX_CAPTURING: AtomicBool = AtomicBool::new(false);
static MIX_CAPTURE: Mutex<Option<(Vec<f32>, usize, u32, std::path::PathBuf, bool)>> = Mutex::new(None);
static MIX_CAPTURE_GENERATION: AtomicU64 = AtomicU64::new(0);
static MIX_CAPTURE_DROPPED: AtomicU64 = AtomicU64::new(0);
static MIX_CAPTURE_DONE: AtomicBool = AtomicBool::new(false);

// Common IEEE float32 stereo header for legacy mix capture and streaming benchmark.
fn write_float_wav_header(out: &mut impl std::io::Write, rate: u32, frames: u32) -> std::io::Result<()> {
    let invalid = || std::io::Error::new(std::io::ErrorKind::InvalidInput, "float WAV exceeds RIFF limits");
    let bytes = frames.checked_mul(8).ok_or_else(invalid)?;
    let riff_size = bytes.checked_add(48).ok_or_else(invalid)?;
    let byte_rate = rate.checked_mul(8).ok_or_else(invalid)?;
    out.write_all(b"RIFF")?; out.write_all(&riff_size.to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?; out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&3u16.to_le_bytes())?; out.write_all(&2u16.to_le_bytes())?;
    out.write_all(&rate.to_le_bytes())?; out.write_all(&byte_rate.to_le_bytes())?;
    out.write_all(&8u16.to_le_bytes())?; out.write_all(&32u16.to_le_bytes())?;
    out.write_all(b"fact")?; out.write_all(&4u32.to_le_bytes())?;
    out.write_all(&frames.to_le_bytes())?; out.write_all(b"data")?;
    out.write_all(&bytes.to_le_bytes())
}

// IEEE float WAV preserves actual pre-transfer levels, including overloads.
fn write_wav_float(path: &std::path::Path, rate: u32, data: &[f32]) -> Result<(), String> {
    use std::io::Write;
    if data.len() % 2 != 0 { return Err("float WAV requires complete stereo frames".into()); }
    let frames = u32::try_from(data.len()/2).map_err(|_| "float WAV exceeds RIFF limits".to_owned())?;
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let mut out = std::io::BufWriter::new(std::fs::File::create(path).map_err(|e| e.to_string())?);
    let write = (|| -> std::io::Result<()> {
        write_float_wav_header(&mut out, rate, frames)?;
        for &sample in data { out.write_all(&sample.to_le_bytes())?; }
        out.flush()
    })();
    write.map_err(|e| format!("could not write {}: {e}", path.display()))
}

/// 16-bit stereo PCM WAV of interleaved samples.
pub(crate) fn write_wav_stereo(path: &std::path::Path, rate: u32, data: &[f32]) -> Result<(), String> {
    let bytes = (data.len() / 2 * 4) as u32;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    for sample in &data[..data.len() / 2 * 2] {
        out.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|error| error.to_string())?; }
    std::fs::write(path, out).map_err(|error| format!("could not write {}: {error}", path.display()))
}

/// Resolve the archived s_khz choice before opening any game buses.
/// 0 selects 44.1 kHz for both JKA and JK2.
/// 48 is an explicit modern option; the physical device is independent.
pub const fn mix_rate_for_khz(khz: u8, _jk2: bool) -> u32 {
    match khz {
        11 => 11_025,
        22 => 22_050,
        44 => 44_100,
        48 => 48_000,
        _ => 44_100,
    }
}

pub const UNDERWATER_LOOP: &str = "sound/marine/bubbly_movement_loop__s4-878.ogg";

/// GodotOceanWaves' open-sea beds (tidewater-open-sea.LICENSE in jka-client-game).
pub const OPEN_SEA_LOOPS: [&str; 2] = [
    "sound/japro/water/ambience/ocean_loop.wav",
    "sound/japro/water/ambience/wind_loop.wav",
];
/// Upper gain of a water bed: the open sea's recording is quiet and plays at up to +15 dB.
const MAX_WATER_BED_GAIN: f32 = 6.0;

/// Head-locked beds that sound in the open air: a submerged listener hears them
/// through the water, and they are not the player's own sounds ringing in a room.
fn is_open_sea_loop(path: &str) -> bool { OPEN_SEA_LOOPS.contains(&path) }

fn is_local_water_recording(path: &str) -> bool {
    path.starts_with("sound/japro/water/underwater/")
        || path.starts_with("sound/japro/water/transitions/")
        || path == UNDERWATER_LOOP
}

const MAX_SOUND_BYTES: usize = 16 * 1024 * 1024;
const MAX_MUSIC_BYTES: usize = 64 * 1024 * 1024;
/// Seconds for music to fade in/out or change level.
const MUSIC_FADE_SECONDS: f32 = 1.5;
const MAX_DECODED_SAMPLES: usize = 8 * 1024 * 1024;
// The stock weapon, player and effect sounds alone decode to about 38M samples;
// 32M left the map-load preload no room for player voices.
const MAX_CACHE_SAMPLES: usize = 48 * 1024 * 1024;
const MAX_EMOTE_SAMPLES: usize = 16 * 1024 * 1024;
// One-shot channel pool: snd_local.h MAX_CHANNELS. JK2MV has 96 since its
// initial import; TaystJK raised OpenJK's 32 to 96 (e7467a834, default
// s_UseOpenAL 0 software path). With 32, a busy fight kicked unrelated sounds
// three times sooner than either reference client.
const MAX_VOICES: usize = 96;
// The native EAL scene ABI holds eal_native::MAX_SOURCES (96) sources. Keep the
// split it had before the one-shot pool grew: one-shots may hold this many
// wet sends; the remainder belongs to per-emitter loops. Extra one-shots still
// play dry, exactly as with EAL disabled.
const EAL_ONESHOT_SOURCES: usize = 32;
// OpenJK respatializes once per client frame and paints the next mix-ahead
// chunk at the new left/right volume. With s_separation below 1.0 a nearby
// entity or a turning third-person camera moves gains by large steps each
// frame, and those steps are audible as zipper crackle in the float mixer.
// Glide toward each frame's target instead; 10 ms is shorter than a 60 Hz
// frame, so localisation still follows OpenJK's per-frame spatialization.
const GAIN_GLIDE_SECONDS: f32 = 0.010;
// Optional acoustic/enhancement voices retain the anti-click release.
// Plain legacy channels are stopped immediately instead.
const STOP_FADE_SECONDS: f32 = 0.004;
// S_AddLoopSounds merges every loop of one sfx into a single channel. OpenJK
// and TaystJK take those channels from the one-shot pool; merged loops
// get their own ceiling here so a hum never steals an event sound mid-play.
const MAX_LOOP_VOICES: usize = 32;
/// Loop emitters with a Steam Audio voice of their own (nearest first) when
/// EAL does not split them; the rest merge per asset as in OpenJK.
const STEAM_AUDIO_LOOP_EMITTERS: usize = 24;
// Dedicated dry river budget: never displace a legacy loop or one-shot.
pub const MAX_RIVER_LOOP_VOICES: usize = 16;
/// EchoField's CC0 recordings, grouped by hydraulic role (not filename order).
/// Each loop belongs to exactly one layer: the mixer keys a river voice by
/// (emitter, qpath), so overlapping layer banks would collapse two voices.
pub const RIVER_LOOP_BANKS: [&[&str]; 7] = [
    // Quiet broad water: small waves (upstream still_01..03).
    &["sound/japro/water/still/still_01.ogg", "sound/japro/water/still/still_02.ogg", "sound/japro/water/still/still_03.ogg"],
    // Gentle current: small streams.
    &["sound/japro/water/flow/flow_01.ogg", "sound/japro/water/flow/flow_02.ogg"],
    // Riffles / moderate flow: brooklet.
    &["sound/japro/water/flow/flow_04.ogg"],
    // Fast but relatively smooth current.
    &["sound/japro/water/flow/flow_07.ogg"],
    // Violent whitewater and crashing falls: both strong recordings.
    &["sound/japro/water/flow/flow_03.ogg", "sound/japro/water/flow/flow_08.ogg"],
    // Gentle drop arrivals / small cascades, not major waterfalls.
    &["sound/japro/water/flow/flow_05.ogg", "sound/japro/water/flow/flow_06.ogg"],
    // Aeration / eddies: original still_06 and still_07, renumbered in PK3.
    &["sound/japro/water/still/still_04.ogg", "sound/japro/water/still/still_05.ogg"],
];
pub const RIVER_DRIP_PATHS: [&str; 8] = [
    "sound/japro/water/drip/drip_01.ogg", "sound/japro/water/drip/drip_02.ogg",
    "sound/japro/water/drip/drip_03.ogg", "sound/japro/water/drip/drip_04.ogg",
    "sound/japro/water/drip/drip_05.ogg", "sound/japro/water/drip/drip_06.ogg",
    "sound/japro/water/drip/drip_07.ogg", "sound/japro/water/drip/drip_08.ogg",
];
fn is_river_loop_qpath(qpath: &str) -> bool {
    RIVER_LOOP_BANKS.iter().any(|bank| bank.contains(&qpath))
}
const RIVER_DRIP_ENTITY: u16 = u16::MAX;
fn is_river_drip(request: &SoundRequest) -> bool {
    request.entity == RIVER_DRIP_ENTITY && RIVER_DRIP_PATHS.contains(&request.qpath.as_str())
}
const RIVER_LOOP_PREFIX: &str = "\u{1e}river:";
const CHAN_AUTO: i32 = 0;
const CHAN_VOICE_GLOBAL: i32 = 12;
// 256 samples is ~5.3 ms at 48 kHz: short enough for responsive head rotation,
// while still giving Steam Audio a fixed block size as required by its HRTF DSP.
const STEAM_AUDIO_HRTF_FRAME_SIZE: u32 = 256;
// Direct occlusion/transmission is a scene query, not audio-rate DSP. Keep it
// on its own thread at a bounded update rate; the audio callback only reads the
// most recent atomically published result.
const STEAM_AUDIO_DIRECT_HZ: u64 = 30;
const STEAM_AUDIO_DIRECT_MIN_INTERVAL: Duration = Duration::from_micros(1_000_000 / STEAM_AUDIO_DIRECT_HZ);
// Direct simulation arrives asynchronously. A new positional voice may therefore
// have already emitted a few dry blocks before its first occlusion/transmission
// result is available. Never hard-switch that filter into (or out of) the audio
// stream at a 256-sample boundary: ramp its wet path instead.
const STEAM_AUDIO_DIRECT_CROSSFADE_SECONDS: f32 = 0.010;
// AudioNimbus retains Steam Audio's historical `num_transmission_rays` field
// name, but the value is the maximum number of occluding surfaces whose
// material transmission coefficients are accumulated along the direct path.
const STEAM_AUDIO_TRANSMISSION_RAYS: u32 = 4;
// Volumetric occlusion: a source is a sphere of this radius (meters), and this
// many points of it are tested against the listener. Partial occlusion fades
// a sound round a wall edge instead of switching it.
const STEAM_AUDIO_OCCLUSION_RADIUS_M: f32 = 0.5;
const STEAM_AUDIO_OCCLUSION_SAMPLES: u32 = 16;
// A wall that comes between takes effect over this time constant, so a step
// behind it is a quick fade, not a cut. A new source takes its first result.
const STEAM_AUDIO_WALL_SECONDS: f32 = 0.050;

#[derive(Clone, Copy, Debug)]
pub enum SoundOrigin {
    Local,
    Entity([f32; 3]), // fallback position until an entity update arrives
    Fixed([f32; 3]),
}

#[derive(Clone, Debug)]
pub struct SoundRequest {
    pub qpath: String,
    pub entity: u16,
    pub channel: i32,
    pub origin: SoundOrigin,
}

/// One CGame `S_AddLoopingSound` call. CGame re-adds loops every frame, so
/// the origin is already this frame's position. `SoundOrigin::Local` means the
/// listener's own view origin (the local player's saber hum soundSpot).
#[derive(Clone, Debug)]
pub struct LoopRequest {
    /// Stable identity of the world emitter; EAL must not merge different rooms.
    pub emitter: u64,
    /// Authored engine playback multiplier. Some(1.0) still owns an independent emitter.
    pub pitch: Option<f32>,
    pub qpath: String,
    pub origin: SoundOrigin,
    /// 0..=1 level of this emitter (an ambient set's `masterVolume / 255`).
    pub volume: f32,
}
impl LoopRequest {
    fn is_river(&self) -> bool {
        self.emitter & (1u64 << 63) != 0 && is_river_loop_qpath(&self.qpath)
    }

    /// Where the water-filter test looks. A river sounds from its solved
    /// surface, which can lie a little under the map's water plane; that is no
    /// submerged source. It is heard in whichever medium the listener is in.
    fn water_origin(&self) -> SoundOrigin {
        if self.is_river() { SoundOrigin::Local } else { self.origin }
    }
}

impl SoundRequest {
    /// As `LoopRequest::water_origin`, for the river's drips.
    fn water_origin(&self) -> SoundOrigin {
        if is_river_drip(self) { SoundOrigin::Local } else { self.origin }
    }
}

#[derive(Clone, Copy)]
pub struct Listener {
    pub entity: u16,
    pub origin: [f32; 3],
    /// JKA-world unit vectors for the final audible camera orientation.
    pub ahead: [f32; 3],
    pub up: [f32; 3],
    pub left: [f32; 3],
}

#[derive(Clone)]
pub struct RegisteredSound {
    samples: Arc<[f32]>, // mono SFX, as in the legacy software sound path
    sample_rate: source::SampleRate,
    // WAV/MP3 game assets are eligible for the legacy PCM path. Generated,
    // compressed modern recordings and explicitly prepared ambience are not.
    legacy_asset: bool,
    // One cached rate per registered asset; never locked by the audio callback.
    legacy_pcm: Arc<Mutex<Option<Arc<LegacyPcm>>>>,
}

struct LegacyPcm {
    rate: u32,
    step: u64,
    /// Frames of silence at the head, as `s_trimSilence` skips them.
    lead: usize,
    samples: Box<[i16]>,
}
impl LegacyPcm {
    fn source_index(&self, frame: usize, source_len: usize) -> usize {
        (((frame as u64 * self.step) >> 8) as usize).min(source_len - 1)
    }
}

fn legacy_sample_count(samples: usize, source_rate: u32, mix_rate: u32) -> usize {
    (samples as f32 / (source_rate as f32 / mix_rate as f32)) as usize
}

fn legacy_paint_sample(pcm: i16, coefficient: u32) -> f32 {
    ((i64::from(pcm) * i64::from(coefficient)) >> 8) as f32 / 8388608.0
}

impl RegisteredSound {
    fn prepare_legacy_pcm(&self, rate: u32) -> Arc<LegacyPcm> {
        let mut cache = self.legacy_pcm.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pcm) = cache.as_ref().filter(|pcm| pcm.rate == rate) {
            return Arc::clone(pcm);
        }
        let step = (self.sample_rate.get() as f32 / rate as f32 * 256.0) as u64;
        let count = legacy_sample_count(self.samples.len(), self.sample_rate.get(), rate);
        let samples = (0..count).map(|frame| {
            let index = (((frame as u64 * step) >> 8) as usize).min(self.samples.len() - 1);
            (self.samples[index] * 32768.0).round().clamp(-32768.0, 32767.0) as i16
        }).collect::<Vec<_>>().into_boxed_slice();
        // Silent: more than 40 dB below the sound's peak. Keep the last
        // millisecond, so an attack is never cut into.
        let quiet = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0) / 100;
        let lead = samples.iter().position(|s| s.unsigned_abs() > quiet).unwrap_or(0).saturating_sub(rate as usize / 1000);
        let pcm = Arc::new(LegacyPcm { rate, step, lead, samples });
        *cache = Some(Arc::clone(&pcm));
        pcm
    }

    fn cache_cost(&self) -> usize {
        let extra = if self.legacy_asset {
            legacy_sample_count(self.samples.len(), self.sample_rate.get(), 48_000).div_ceil(2)
        } else { 0 };
        self.samples.len().saturating_add(extra)
    }

    /// A repeatable broadband probe, with 250 ms of silent acoustic preroll.
    pub fn acoustic_test_impulse() -> Arc<Self> {
        let mut pcm = vec![0.0; 48_000];
        pcm[12_000] = 0.8;
        Arc::new(Self::from_mono(pcm, 48_000).expect("valid probe"))
    }
    pub fn from_mono(samples: Vec<f32>, rate: u32) -> Option<Self> {
        if samples.is_empty() { return None; }
        Some(Self { samples: samples.into(), sample_rate: source::SampleRate::new(rate)?, legacy_asset: false, legacy_pcm: Default::default() })
    }
    /// The sound at the given absolute peak, as heard beside its source and from far off, where the air leaves only
    /// what lies under `cutoff` Hz.
    pub fn near_and_far(&self, cutoff: f32, peak: f32) -> Option<[Arc<Self>; 2]> {
        const STEP: usize = 4;
        let rate = self.sample_rate.get();
        // Two one-pole stages; what is left at the lower rate's limit is some 45 dB down.
        let k = 1.0 - (-std::f32::consts::TAU * cutoff / rate as f32).exp();
        let (mut a, mut b) = (0.0f32, 0.0f32);
        let far = self.samples.iter().enumerate().filter_map(|(i, sample)| {
            a += (sample - a) * k;
            b += (a - b) * k;
            (i % STEP == 0).then_some(b)
        }).collect();
        let near = Self::from_mono(self.samples.to_vec(), rate)?;
        Some([near, Self::from_mono(far, rate / STEP as u32)?].map(|sound| Arc::new(sound.normalized(peak))))
    }
    /// A loop at the given absolute peak, whole and with only what lies under `cutoff` Hz; both still join up.
    /// `drive` over 0 presses its loudest parts together, which makes all the rest louder.
    pub fn whole_and_deep(&self, cutoff: f32, peak: f32, drive: f32) -> Option<[Arc<Self>; 2]> {
        const STEP: usize = 4;
        let rate = self.sample_rate.get();
        let k = 1.0 - (-std::f32::consts::TAU * cutoff / rate as f32).exp();
        let (mut a, mut b) = (0.0f32, 0.0f32);
        let mut low = |sample: &f32| {
            a += (sample - a) * k;
            b += (a - b) * k;
            b
        };
        // Once round first: the filter then starts as it ends.
        for sample in self.samples.iter() { low(sample); }
        let deep: Vec<f32> = self.samples.iter().map(low).step_by(STEP).collect();
        Some([Self::from_mono(self.samples.to_vec(), rate)?, Self::from_mono(deep, rate / STEP as u32)?].map(|sound| {
            let sound = sound.normalized(1.0);
            let samples = sound.samples.iter().map(|sample| if drive > 0.0 { peak * (sample * drive).tanh() / drive.tanh() } else { sample * peak }).collect();
            Arc::new(Self { samples, ..sound })
        }))
    }
    /// Scale to the given absolute peak; silent input is returned unchanged.
    pub fn normalized(self, peak: f32) -> Self {
        let max = self.samples.iter().fold(0.0f32, |max, sample| max.max(sample.abs()));
        if max <= 0.0 { return self; }
        let scale = peak / max;
        Self { samples: self.samples.iter().map(|sample| sample * scale).collect(), sample_rate: self.sample_rate, legacy_asset: self.legacy_asset, legacy_pcm: Default::default() }
    }
}

/// Raw compressed SFX bytes staged by the game thread for CPU-only decoding on
/// the optional event worker pool. AssetSearchPath itself stays on its owning
/// thread because ZIP/VFS reads are mutable; only codec work crosses threads.
pub struct SoundDecodeJob {
    key: String,
    bytes: Vec<u8>,
}

#[derive(Clone)]
pub struct SoundDecodeResult {
    key: String,
    decoded: Result<RegisteredSound, String>,
}

impl SoundDecodeJob {
    pub fn from_emote(key: String, bytes: Vec<u8>) -> Self { Self { key: key.to_ascii_lowercase(), bytes } }
    pub fn byte_len(&self) -> usize { self.bytes.len() }

    /// Long mono wildlife recordings are much larger than ordinary one-shots.
    /// Decode one window on the worker and release it with the voice. A window
    /// is never registered under the original path in the shared SFX cache.
    pub fn marine_excerpt(self, variant: u32) -> Result<Arc<RegisteredSound>, String> {
        if !self.key.starts_with("sound/marine/") || !self.bytes.starts_with(b"OggS") {
            return Err("expected a marine Ogg recording".into());
        }
        let frames = jka_emotes::audio_frame_count(&self.bytes)?;
        let mut pcm = PcmDecoder::open(Cursor::new(self.bytes), Some("ogg"), true)?;
        let rate = pcm.sample_rate().get();
        if pcm.channels().get() != 1 || !(8000..=48000).contains(&rate) {
            return Err("unsupported marine recording format".into());
        }
        let count = frames.min(15 * u64::from(rate));
        let start = ((frames - count) * u64::from(variant)) >> 32;
        if start > 0 { pcm.seek_near(start)?; }
        let mut samples = Vec::with_capacity(count as usize);
        while samples.len() < count as usize {
            let Some(sample) = pcm.next_sample()? else { break };
            if !sample.is_finite() { return Err("non-finite marine recording".into()); }
            samples.push(sample);
        }
        let len = samples.len();
        let fade = (rate as usize).min(len / 2);
        for i in 0..fade {
            let t = i as f32 / fade as f32;
            let envelope = t * t * (3.0 - 2.0 * t);
            samples[i] *= envelope;
            samples[len - 1 - i] *= envelope;
        }
        RegisteredSound::from_mono(samples, rate).map(Arc::new).ok_or_else(|| "empty marine recording".into())
    }
    pub fn decode(self) -> SoundDecodeResult {
        let decoded = decode_asset(&self.key, self.bytes);
        SoundDecodeResult { key: self.key, decoded }
    }
}

pub struct SoundAssets {
    assets: AssetSearchPath,
    cache: HashMap<String, Arc<RegisteredSound>>,
    // Worker codec results wait here until their event reaches ordered dispatch.
    // This preserves cache-limit ordering relative to custom sounds.
    predecoded: HashMap<String, SoundDecodeResult>,
    // VFS failures found while staging are held until ordered dispatch, so the
    // first failure string and subsequent "previously failed" behavior match
    // the original synchronous SoundAssets::register path.
    predecode_errors: HashMap<String, String>,
    failed: HashSet<String>,
    cached_samples: usize,
    mixer_rate: u32,
    sample_rate_counts: HashMap<u32, usize>,
    emote_usage: HashMap<String, u64>,
    /// Last registration of every cached sound, for least-recently-used eviction.
    last_used: HashMap<String, u64>,
    cache_clock: u64,
}

impl SoundDecodeResult {
    pub fn memory_bytes(&self) -> usize { self.decoded.as_ref().map_or(0, |s| s.samples.len() * 4) }
}
impl SoundAssets {
    /// `(sounds, bytes)` retained by the SFX cache: f32 source samples plus
    /// any resampled legacy i16 PCM, for `memory_info`.
    pub fn cache_memory(&self) -> (usize, usize) {
        let bytes = self.cache.values().map(|sound| {
            let legacy = sound.legacy_pcm.lock().unwrap_or_else(|e| e.into_inner())
                .as_ref().map_or(0, |pcm| pcm.samples.len() * 2);
            sound.samples.len() * 4 + legacy
        }).sum();
        (self.cache.len(), bytes)
    }
    pub fn emote_cached(&self, path: &str) -> bool { self.cache.contains_key(&path.to_ascii_lowercase()) }
    pub fn prepared_emote(&mut self, path: &str) -> Result<Arc<RegisteredSound>, String> {
        let key = path.to_ascii_lowercase();
        self.cache_clock = self.cache_clock.wrapping_add(1);
        self.emote_usage.insert(key.clone(), self.cache_clock);
        self.cache.get(&key).cloned().ok_or_else(|| format!("emote audio not prepared: {path}"))
    }
    pub fn cache_emote_decode(&mut self, result: SoundDecodeResult) -> Result<(), String> {
        self.cache_clock = self.cache_clock.wrapping_add(1);
        self.emote_usage.insert(result.key.clone(), self.cache_clock);
        self.commit_decode(result)
    }
    /// CPU-only loader; the audio backend/device never leaves its owner.
    pub fn gameplay_media_source(&self) -> Self {
        let mut source = Self::new(self.assets.fork());
        source.mixer_rate = self.mixer_rate;
        source.cache = self.cache.clone();
        source.cached_samples = self.cached_samples;
        source.sample_rate_counts = self.sample_rate_counts.clone();
        source
    }

    /// Room for optional preloads (voices, ambience). The last eighth of the
    /// pool stays free, so sounds first heard in play do not evict each other.
    pub fn preload_room(&self) -> bool {
        self.cached_samples < MAX_CACHE_SAMPLES / 8 * 7
    }

    pub fn install_gameplay_media(&mut self, source: Self) -> bool {
        if self.assets.index_token() != source.assets.index_token()
            || self.assets.asset_overrides_allowed() != source.assets.asset_overrides_allowed()
            || self.assets.pbr_asset_overrides_allowed() != source.assets.pbr_asset_overrides_allowed()
            || self.mixer_rate != source.mixer_rate { return false; }
        for (key, sound) in source.cache {
            if self.cache.contains_key(&key) { continue; }
            if self.cached_samples.saturating_add(sound.cache_cost()) > MAX_CACHE_SAMPLES { continue; }
            self.cached_samples += sound.cache_cost();
            *self.sample_rate_counts.entry(sound.sample_rate.get()).or_insert(0) += 1;
            self.predecoded.remove(&key);
            self.predecode_errors.remove(&key);
            self.failed.remove(&key);
            self.touch(&key);
            self.cache.insert(key, sound);
        }
        true
    }

    pub fn new(assets: AssetSearchPath) -> Self {
        Self {
            assets,
            cache: HashMap::new(),
            predecoded: HashMap::new(),
            predecode_errors: HashMap::new(),
            failed: HashSet::new(),
            cached_samples: 0,
            mixer_rate: 44_100,
            sample_rate_counts: HashMap::new(),
            emote_usage: HashMap::new(),
            last_used: HashMap::new(),
            cache_clock: 0,
        }
    }

    /// Registration and decoding workers keep original PCM; prepare the
    /// selected legacy mix rate on the owner thread before voice admission.
    pub fn set_mixer_rate(&mut self, rate: u32) {
        if self.mixer_rate == rate { return; }
        self.mixer_rate = rate;
        for sound in self.cache.values() {
            *sound.legacy_pcm.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }

    fn prepare_registered(&self, sound: &RegisteredSound) {
        if sound.legacy_asset { sound.prepare_legacy_pcm(self.mixer_rate); }
    }

    /// Long ambience needs MP3 padding removed and a short overlap at its seam.
    /// Keep legacy one-shot decoding unchanged: some JKA clips have bad tags.
    pub fn register_ambient_loop(&mut self, qpath: &str) -> Result<Arc<RegisteredSound>, String> {
        let sound = decode_sound_with_gapless(self.load_bytes(qpath)?, true)?;
        Ok(Arc::new(prepare_ambient_loop(sound)))
    }

    pub fn register(&mut self, qpath: &str) -> Result<Arc<RegisteredSound>, String> {
        let key = qpath.replace('\\', "/").to_ascii_lowercase();
        if key.starts_with("emotes/.bundles/") {
            self.cache_clock = self.cache_clock.wrapping_add(1);
            self.emote_usage.insert(key.clone(), self.cache_clock);
        }
        if !self.predecoded.is_empty() {
            if let Some(result) = self.predecoded.remove(&key) {
                self.commit_decode(result)?;
            }
        }
        if let Some(sound) = self.cache.get(&key) {
            self.prepare_registered(sound);
            let sound = Arc::clone(sound);
            self.touch(&key);
            return Ok(sound);
        }
        if !self.predecode_errors.is_empty() {
            if let Some(error) = self.predecode_errors.remove(&key) {
                if self.failed.len() < 4096 { self.failed.insert(key); }
                return Err(error);
            }
        }
        if self.failed.contains(&key) { return Err(format!("sound previously failed: {key}")); }
        let result = self.load(&key);
        match result {
            Ok(sound) => {
                self.prepare_registered(&sound);
                let sound = Arc::new(sound);
                self.cached_samples += sound.cache_cost();
                *self.sample_rate_counts.entry(sound.sample_rate.get()).or_insert(0) += 1;
                self.touch(&key);
                self.cache.insert(key, Arc::clone(&sound));
                Ok(sound)
            }
            Err(error) => {
                if self.failed.len() < 4096 { self.failed.insert(key); }
                Err(error)
            }
        }
    }

    /// Raw bytes of a streamed music track (`S_StartBackgroundTrack`). Tracks are
    /// decoded on the audio thread as they play, not cached as samples.
    pub fn read_music(&mut self, qpath: &str) -> Result<Arc<[u8]>, String> {
        let stem = qpath.strip_suffix(".mp3").or_else(|| qpath.strip_suffix(".wav")).unwrap_or(qpath);
        for candidate in [qpath.to_owned(), format!("{stem}.mp3"), format!("{stem}.wav")] {
            if let Some(asset) = self.assets.read(&candidate, MAX_MUSIC_BYTES).map_err(|e| e.to_string())? {
                return Ok(Arc::from(asset.bytes));
            }
        }
        Err(format!("missing music {qpath}"))
    }

    /// Small text sidecar reader used by CGame media registration (for example
    /// models/players/<model>/sounds*.cfg). This deliberately bypasses the
    /// decoded-sound cache because the file is metadata, not an SFX.
    pub fn read_text(&mut self, qpath: &str, max_bytes: usize) -> Result<Option<String>, String> {
        let Some(asset) = self.assets.read(qpath, max_bytes).map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        Ok(Some(String::from_utf8_lossy(&asset.bytes).into_owned()))
    }

    /// Load an authored EAGLE map, following the usual PK3/loose-file search
    /// priority. Absence is normal (many custom maps have no EAL dataset).
    pub fn read_eal_map(&mut self, map: &str) -> Result<Option<(String, Arc<EalMap>)>, String> {
        read_eal_map(&mut self.assets, map)
    }

    /// Reader for Echofield ambience recordings on the acoustic worker.
    pub fn echo_ambience_reader(&self) -> AssetSearchPath { self.assets.fork() }

    /// Defer VFS read, parsing and BVH construction to the acoustic worker.
    pub fn echo_geometry_input(&self, map: &str) -> Option<crate::EchoGeometryInput> {
        let map = map.replace('\\', "/").to_ascii_lowercase();
        let map = map.strip_prefix("maps/").unwrap_or(&map);
        let map = map.strip_suffix(".bsp").unwrap_or(map);
        if map.split('/').any(|part| part.is_empty() || part == "." || part == "..")
            || map.contains(':')
        {
            return None;
        }
        let path = format!("maps/{map}.bsp");
        Some(crate::EchoGeometryInput::asset(self.assets.fork(), path))
    }

    /// Whether geometry prepared for `map` under this VFS is the BSP this
    /// reader would load. The override setting matters only when it changes
    /// which file the map's BSP resolves to.
    pub fn matches_echo_vfs(
        &self,
        map: &str,
        token: &jka_assets::pk3::VfsIndexToken,
        variant: Option<u8>,
        overrides: bool,
    ) -> bool {
        let map = map.trim().replace('\\', "/").to_ascii_lowercase();
        let map = map.strip_prefix("maps/").unwrap_or(&map);
        let map = map.strip_suffix(".bsp").unwrap_or(map);
        let bsp = format!("maps/{map}.bsp");
        let checks = (
            *token == self.assets.index_token(),
            variant == self.assets.jk2_version(),
            overrides == self.assets.asset_overrides_allowed() || self.assets.ordinary_read_ignores_overrides(&bsp),
        );
        if checks != (true, true, true) {
            eprintln!(
                "ACOUSTICS {bsp}: prepared geometry not reused: same VFS index {}, same JK2 version {}, same BSP file {} (overrides prepared {overrides}, sound {})",
                checks.0, checks.1, checks.2, self.assets.asset_overrides_allowed(),
            );
        }
        checks == (true, true, true)
    }

    /// Re-scan the underlying VFS and forget only failed registrations.
    /// Successfully decoded sounds remain cached so an explicit filesystem
    /// refresh does not glitch currently playing/looping audio.
    pub fn retry_failed_assets(&mut self) -> Result<usize, String> {
        self.assets
            .refresh()
            .map_err(|error| format!("SOUND ASSET REFRESH ERROR: {error}"))?;
        let retried = self.failed.len() + self.predecode_errors.len();
        self.failed.clear();
        self.predecode_errors.clear();
        self.predecoded.clear();
        Ok(retried)
    }

    pub fn sample_rate_summary(&self) -> String {
        if self.sample_rate_counts.is_empty() {
            return "none loaded".into();
        }
        let mut rates: Vec<_> = self.sample_rate_counts.iter().map(|(&rate, &count)| (rate, count)).collect();
        rates.sort_unstable_by_key(|&(rate, _)| rate);
        rates
            .into_iter()
            .map(|(rate, count)| format!("{rate}Hz x{count}"))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// A window of a long recording is independent of registrations of the full sound.
    pub fn stage_marine_excerpt(&mut self, path: &str) -> Option<SoundDecodeJob> {
        if !path.starts_with("sound/marine/") { return None; }
        Some(SoundDecodeJob { key: path.into(), bytes: self.load_bytes(path).ok()? })
    }

    /// Stage an uncached direct sound for worker decoding. This performs the
    /// VFS/ZIP read on the owning game thread but deliberately leaves WAV/MP3
    /// codec work for a worker. Cached/previously-failed assets return None.
    #[allow(dead_code)]
    pub fn stage_decode(&mut self, qpath: &str) -> Option<SoundDecodeJob> {
        self.stage_first_available(&[qpath.to_owned()])
    }

    /// Stage the first of `qpaths` that exists, mirroring the order in which
    /// ordered dispatch will `register()` them (custom voice profile fallback).
    /// Missing candidates record the same one-shot error `register()` would have
    /// produced, so the fallback candidate is what ends up decoded.
    pub fn stage_first_available(&mut self, qpaths: &[String]) -> Option<SoundDecodeJob> {
        for qpath in qpaths {
            let key = qpath.replace('\\', "/").to_ascii_lowercase();
            if self.cache.contains_key(&key) || self.predecoded.contains_key(&key) {
                return None;
            }
            if self.predecode_errors.contains_key(&key) || self.failed.contains(&key) {
                continue;
            }
            match self.load_bytes(&key) {
                Ok(bytes) => return Some(SoundDecodeJob { key, bytes }),
                Err(error) => {
                    self.predecode_errors.insert(key, error);
                }
            }
        }
        None
    }

    /// Read and decode the first available sound of every line on several
    /// threads. `register()` then takes the results in the caller's order, so
    /// cache limits, fallbacks and errors work as in a serial registration.
    /// The decoded samples are held until then: pass bounded batches.
    pub fn predecode(&mut self, lines: &[Vec<String>], cancel: &std::sync::atomic::AtomicBool) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).min(8).min(lines.len());
        if threads < 2 { return; }
        let next = AtomicUsize::new(0);
        let (cache, predecoded, predecode_errors, failed) =
            (&self.cache, &self.predecoded, &self.predecode_errors, &self.failed);
        let finished: Vec<_> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..threads).map(|_| {
                let mut worker = Self::new(self.assets.fork());
                worker.mixer_rate = self.mixer_rate;
                let next = &next;
                scope.spawn(move || {
                    let mut results = Vec::new();
                    while let Some(line) = lines.get(next.fetch_add(1, Ordering::Relaxed)) {
                        if cancel.load(Ordering::Relaxed) { break; }
                        for qpath in line {
                            let key = qpath.replace('\\', "/").to_ascii_lowercase();
                            if cache.contains_key(&key) || predecoded.contains_key(&key) { break; }
                            if predecode_errors.contains_key(&key) || failed.contains(&key) { continue; }
                            let Some(job) = worker.stage_decode(&key) else { continue };
                            let result = job.decode();
                            let usable = result.decoded.as_ref().map(|sound| worker.prepare_registered(sound)).is_ok();
                            results.push(result);
                            if usable { break; }
                        }
                    }
                    (results, worker.predecode_errors)
                })
            }).collect();
            workers.into_iter().filter_map(|worker| worker.join().ok()).collect()
        });
        for (results, errors) in finished {
            self.queue_predecoded(results);
            self.predecode_errors.extend(errors);
        }
    }

    /// Queue worker codec results without mutating the live cache yet.
    /// `register()` commits the matching result when its event reaches ordered
    /// dispatch, so worker preparation cannot reorder cache-limit decisions.
    pub fn queue_predecoded<I>(&mut self, results: I)
    where
        I: IntoIterator<Item = SoundDecodeResult>,
    {
        for result in results {
            if !self.cache.contains_key(&result.key)
                && !self.failed.contains(&result.key)
                && !self.predecode_errors.contains_key(&result.key)
                && !self.predecoded.contains_key(&result.key)
            {
                self.predecoded.insert(result.key.clone(), result);
            }
        }
    }

    fn commit_decode(&mut self, result: SoundDecodeResult) -> Result<(), String> {
        if self.cache.contains_key(&result.key) {
            return Ok(());
        }
        if self.failed.contains(&result.key) {
            return Err(format!("sound previously failed: {}", result.key));
        }
        match result.decoded {
            Ok(sound) => {
                self.reserve_sound_cache(sound.cache_cost())?;
                // Every idle sound is already evicted; everything left is playing.
                // Do not mark the sound failed: it can load once a voice ends.
                if self.cached_samples.saturating_add(sound.cache_cost()) > MAX_CACHE_SAMPLES {
                    return Err("SFX cache limit reached (192 MiB)".into());
                }
                self.prepare_registered(&sound);
                let sound = Arc::new(sound);
                self.cached_samples += sound.cache_cost();
                *self.sample_rate_counts.entry(sound.sample_rate.get()).or_insert(0) += 1;
                self.touch(&result.key);
                self.cache.insert(result.key, sound);
                Ok(())
            }
            Err(error) => {
                if self.failed.len() < 4096 {
                    self.failed.insert(result.key);
                }
                Err(error)
            }
        }
    }

    fn load_bytes(&mut self, qpath: &str) -> Result<Vec<u8>, String> {
        if let Some(bytes) = crate::host::read_emote_asset(qpath, MAX_SOUND_BYTES)? {
            return Ok(bytes);
        }
        // JKA commonly requests a .wav whose shipped asset is an .mp3.
        let stem = qpath.strip_suffix(".wav").or_else(|| qpath.strip_suffix(".mp3")).unwrap_or(qpath);
        let candidates = if qpath.ends_with(".ogg") || qpath.ends_with(".flac") {
            // Explicit compressed recordings must be read verbatim; do not
            // append .wav/.mp3 or silently substitute a different asset.
            vec![qpath.to_owned()]
        } else if qpath.ends_with(".wav") || qpath.ends_with(".mp3") {
            vec![qpath.to_owned(), format!("{stem}.wav"), format!("{stem}.mp3")]
        } else { vec![format!("{stem}.wav"), format!("{stem}.mp3")] };
        for candidate in candidates {
            if let Some(asset) = self.assets.read(&candidate, MAX_SOUND_BYTES).map_err(|e| e.to_string())? {
                return Ok(asset.bytes);
            }
        }
        Err(format!("missing sound {qpath}"))
    }

    /// `spawnspeaker`: any wav/mp3/ogg/flac in the VFS (loose folders and
    /// PK3s), read verbatim. Without an extension, `/play`'s `.wav` first and
    /// then the other formats. Music-size limit; never enters the SFX cache.
    pub fn read_test_sound(&mut self, qpath: &str) -> Result<Arc<RegisteredSound>, String> {
        let qpath = qpath.trim_start_matches(['/', '\\']).replace('\\', "/");
        let has_extension = qpath.rsplit('/').next().is_some_and(|name| name.contains('.'));
        let candidates = if has_extension {
            vec![qpath.clone()]
        } else {
            ["wav", "mp3", "ogg", "flac"].iter().map(|ext| format!("{qpath}.{ext}")).collect()
        };
        for candidate in &candidates {
            if let Some(asset) = self.assets.read(candidate, MAX_MUSIC_BYTES).map_err(|e| e.to_string())? {
                return decode_test_sound(asset.bytes);
            }
        }
        Err(format!("not found in the game folders/PK3s: {}", candidates.join(", ")))
    }

    fn load(&mut self, qpath: &str) -> Result<RegisteredSound, String> {
        let bytes = self.load_bytes(qpath)?;
        let sound = decode_asset(qpath, bytes)?;
        self.reserve_sound_cache(sound.cache_cost())?;
        if self.cached_samples.saturating_add(sound.cache_cost()) > MAX_CACHE_SAMPLES {
            return Err("SFX cache limit reached (192 MiB)".into());
        }
        Ok(sound)
    }
    fn reserve_sound_cache(&mut self, incoming: usize) -> Result<(), String> {
        let emote_samples: usize = self.emote_usage.keys().filter_map(|key| self.cache.get(key)).map(|s| s.cache_cost()).sum();
        let mut excess = (self.cached_samples.saturating_add(incoming)).saturating_sub(MAX_CACHE_SAMPLES)
            .max((emote_samples.saturating_add(incoming)).saturating_sub(MAX_EMOTE_SAMPLES));
        let mut candidates: Vec<_> = self.emote_usage.iter().filter(|(key, _)| self.cache.get(*key).is_some_and(|s| Arc::strong_count(s) == 1))
            .map(|(key, age)| (crate::host::favorite_emote_asset(key), *age, key.clone())).collect();
        candidates.sort_unstable(); // Ordinary emotes age out before favorites.
        for (_, _, key) in candidates {
            if excess == 0 { break; }
            excess = excess.saturating_sub(self.evict_cached(&key));
            self.emote_usage.remove(&key);
        }
        // OpenJK SND_FreeOldestSound: when the pool is full, free the least
        // recently used sounds that no channel is playing (cache holds the only Arc).
        let mut excess = self.cached_samples.saturating_add(incoming).saturating_sub(MAX_CACHE_SAMPLES);
        if excess > 0 {
            let mut idle: Vec<_> = self.cache.iter()
                .filter(|(key, sound)| Arc::strong_count(sound) == 1 && !self.emote_usage.contains_key(*key))
                .map(|(key, _)| (self.last_used.get(key).copied().unwrap_or(0), key.clone()))
                .collect();
            idle.sort_unstable();
            for (_, key) in idle {
                if excess == 0 { break; }
                excess = excess.saturating_sub(self.evict_cached(&key));
            }
        }
        if self.cached_samples.saturating_add(incoming) > MAX_CACHE_SAMPLES { return Err("SFX cache limit reached (192 MiB)".into()); }
        Ok(())
    }

    fn touch(&mut self, key: &str) {
        self.cache_clock = self.cache_clock.wrapping_add(1);
        match self.last_used.get_mut(key) {
            Some(stamp) => *stamp = self.cache_clock,
            None => { self.last_used.insert(key.to_owned(), self.cache_clock); }
        }
    }

    /// Removes one cached sound; returns its cache cost (0 if absent).
    fn evict_cached(&mut self, key: &str) -> usize {
        self.last_used.remove(key);
        let Some(sound) = self.cache.remove(key) else { return 0 };
        let cost = sound.cache_cost();
        self.cached_samples -= cost;
        if let Some(count) = self.sample_rate_counts.get_mut(&sound.sample_rate.get()) {
            *count -= 1;
            if *count == 0 { self.sample_rate_counts.remove(&sound.sample_rate.get()); }
        }
        cost
    }
}

/// Apply the menu ambience seam treatment to water recordings
/// once, before they enter the shared PCM cache. This is identical for the
/// software, Steam Audio and native acoustic playback routes.
fn prepare_ambient_loop(mut sound: RegisteredSound) -> RegisteredSound {
    sound.legacy_asset = false;
    let overlap = (sound.sample_rate.get() as usize / 20).min(sound.samples.len() / 4);
    if overlap > 1 {
        let mut samples = sound.samples[overlap..].to_vec();
        let tail = samples.len() - overlap;
        for i in 0..overlap {
            let t = i as f32 / (overlap - 1) as f32;
            let angle = t * std::f32::consts::FRAC_PI_2;
            samples[tail + i] = samples[tail + i] * angle.cos() + sound.samples[i] * angle.sin();
        }
        sound.samples = samples.into();
    }
    sound
}

fn decode_asset(qpath: &str, bytes: Vec<u8>) -> Result<RegisteredSound, String> {
    let mut sound = decode_sound(bytes)?;
    if qpath.starts_with("emotes/") { sound.legacy_asset = false; }
    Ok(if is_river_loop_qpath(qpath) || qpath == UNDERWATER_LOOP { prepare_ambient_loop(sound) } else { sound })
}

pub(crate) fn decode_sound(bytes: Vec<u8>) -> Result<RegisteredSound, String> {
    decode_sound_with_gapless(bytes, false)
}

fn decode_sound_with_gapless(bytes: Vec<u8>, gapless_mp3: bool) -> Result<RegisteredSound, String> {
    decode_sound_limited(bytes, gapless_mp3, MAX_DECODED_SAMPLES)
}

fn decode_sound_limited(bytes: Vec<u8>, gapless_mp3: bool, max_samples: usize) -> Result<RegisteredSound, String> {
    if bytes.starts_with(b"fLaC") || bytes.starts_with(b"OggS") { jka_emotes::validate_audio(&bytes)?; }
    let expected_frames = if bytes.starts_with(b"fLaC") || bytes.starts_with(b"OggS") { Some(jka_emotes::audio_frame_count(&bytes)?) } else { None };
    // Gapless playback trims the encoder delay/padding a
    // LAME/Xing header claims. JKA's short voice/SFX clips carry headers whose
    // claimed delay+padding exceeds the clip, so a gapless decode returns zero
    // samples ("empty sound") and every such sound - character voices, force
    // powers, weapon selects - was silent. The original engine (mpg123/minimp3)
    // ignores that trim, so decode the whole stream.
    // A requested .wav can actually resolve to MP3 in the VFS. Classify
    // from the loaded bytes, not the requested extension. TaystJK also
    // passes fully decoded MP3 effects through ResampleSfx; streamed MP3
    // music/voices are a different path, not emulated by this cache.
    let wav = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(&b"WAVE"[..]);
    let mp3 = bytes.starts_with(b"ID3") || bytes.first() == Some(&0xff)
        && bytes.get(1).is_some_and(|b| b & 0xe0 == 0xe0);
    let flac = bytes.starts_with(b"fLaC");
    let ogg = bytes.starts_with(b"OggS");
    // The identification packet is alone on the first page. Opus output
    // starts with `pre_skip` priming samples, trimmed here (the decoder
    // adapter does not), so it is opened without Symphonia's gapless trim.
    let opus_pre_skip = ogg.then(|| {
        let head = 27 + usize::from(*bytes.get(26)?);
        let id = bytes.get(head..head + 12)?;
        id.starts_with(b"OpusHead").then(|| usize::from(u16::from_le_bytes([id[10], id[11]])))
    }).flatten();
    let vorbis = ogg && opus_pre_skip.is_none();
    // Room for codec priming/padding that is trimmed after decoding.
    let slack = if vorbis { 8192 } else { opus_pre_skip.map_or(0, |n| n + 8192) };
    let hint = if flac { Some("flac") } else if ogg { Some("ogg") } else if wav { Some("wav") } else if mp3 { Some("mp3") } else { None };
    let mut decoder = PcmDecoder::open(Cursor::new(bytes), hint, vorbis || gapless_mp3)?;
    let sample_rate = decoder.sample_rate();
    let channels = usize::from(decoder.channels().get());
    if channels > 2 { return Err("SFX must be mono or stereo".into()); }
    let mut samples = Vec::new();
    while let Some(first) = decoder.next_sample()? {
        let sample = if channels == 2 { (first + decoder.next_sample()?.ok_or("incomplete stereo frame")?) * 0.5 } else { first };
        if !sample.is_finite() { return Err("non-finite sound sample".into()); }
        if samples.len() == max_samples + slack { return Err("decoded SFX size limit".into()); }
        samples.push(sample);
        if samples.len() > max_samples.max(MAX_SOUND_BYTES / 2) + slack {
            return Err("decoded sound exceeds sample limit".into());
        }
    }
    if let Some(pre_skip) = opus_pre_skip {
        samples.drain(..pre_skip.min(samples.len()));
        samples.truncate(expected_frames.unwrap() as usize);
    }
    if samples.is_empty() { return Err("empty sound".into()); }
    // Symphonia can return the complete final Vorbis transform block despite
    // gapless mode. The Ogg EOS granule declares the exact PCM endpoint. Trim
    // only bounded trailing block padding, never invent missing samples.
    if vorbis {
        let frames = expected_frames.unwrap() as usize;
        if samples.len() >= frames && samples.len() - frames <= 8192 { samples.truncate(frames); }
    }
    if expected_frames.is_some_and(|n| n != samples.len() as u64) { return Err(format!("decoded compressed sound length mismatch: expected {expected_frames:?}, got {}", samples.len())); }
    Ok(RegisteredSound { samples: samples.into(), sample_rate, legacy_asset: wav || mp3, legacy_pcm: Default::default() })
}

/// Per-frame spatialization targets written by the game thread. The audio
/// callback glides toward them; `stopping` requests a short fade-out.
struct Gains {
    eal_native_mix: AtomicU32,
    eal_local_wet: AtomicBool,
    ambience_full: AtomicU32,
    eal_owner: AtomicU64,
    target: [AtomicU32; 2],
    legacy_paint: AtomicU64, // packed left/right integer paint coefficients
    mono_target: AtomicU32,
    eal_track_position: AtomicBool,
    echo_max_distance: AtomicU32,
    ambience_gain_hf: AtomicU32,
    eal_position: AtomicU64,
    direction: [AtomicU32; 3],
    hrtf_spatializable: AtomicBool,
    /// World-space JKA source position used by the dedicated Steam Audio
    /// direct-simulation thread. Audio callbacks never touch scene queries.
    environment_source: [AtomicU32; 3],
    environment_source_valid: AtomicBool,
    /// Most recently published Steam Audio direct-path result. These atomics
    /// are read at the next fixed audio block without taking a mutex.
    environment_occlusion: AtomicU32,
    environment_visibility: AtomicU32,
    environment_transmission: [AtomicU32; 3],
    /// 0 = none, 1 = frequency independent, 2 = frequency dependent.
    environment_transmission_mode: AtomicU32,
    environment_result_valid: AtomicBool,
    /// Latest baked-path result for this source from the room worker: first
    /// order ambisonic direction (world space) and 3-band EQ of the way round
    /// the corners. Valid only while the source is hidden by walls.
    path_sh: [AtomicU32; 4],
    path_eq: [AtomicU32; 3],
    path_valid: AtomicBool,
    /// The level the path effect gets: the voice's mono level without the
    /// straight-line distance fade (the path's own length is faded instead).
    path_level: AtomicU32,
    /// The sound's own signal right now (peak envelope of what it plays,
    /// before distance and walls), for the debug view.
    signal: AtomicU32,
    /// Slot of reflections of its own the game thread gave this voice (-1: none).
    room_slot: std::sync::atomic::AtomicI32,
    /// How much faster the voice reads its sound (doppler), and what the air
    /// takes of its low/mid/high on its way (physical fades).
    doppler: AtomicU32,
    air: [AtomicU32; 3],
    air_valid: AtomicBool,
    /// A speaker playing a song (test source): box levelling, air absorption
    /// always, and `room_wet` times as much of it for the room.
    room_box: AtomicBool,
    room_wet: AtomicU32,
    stopping: AtomicBool,
}
fn pack_paint(value: [u32; 2]) -> u64 { u64::from(value[0]) | (u64::from(value[1]) << 32) }
impl Gains {
    fn new(value: [f32; 2]) -> Self {
        Self {
            eal_native_mix: AtomicU32::new(0.0f32.to_bits()),
            eal_local_wet: AtomicBool::new(false),
            ambience_full: AtomicU32::new(0),
            eal_owner: AtomicU64::new(0),
            target: value.map(|v| AtomicU32::new(v.to_bits())),
            legacy_paint: AtomicU64::new(pack_paint(value.map(|v| (v.clamp(0.0, 1.0) * 65536.0) as u32))),
            mono_target: AtomicU32::new(value[0].max(value[1]).to_bits()),
            eal_track_position: AtomicBool::new(false),
            echo_max_distance: AtomicU32::new(1506.0_f32.to_bits()),
            ambience_gain_hf: AtomicU32::new(0),
            eal_position: AtomicU64::new(f64::NAN.to_bits()),
            // Steam Audio listener-local convention: +X right, +Y up, +Z behind.
            // A centered/non-spatial source defaults to directly ahead (-Z).
            direction: [0.0_f32, 0.0, -1.0].map(|v| AtomicU32::new(v.to_bits())),
            hrtf_spatializable: AtomicBool::new(false),
            environment_source: [0.0_f32; 3].map(|v| AtomicU32::new(v.to_bits())),
            environment_source_valid: AtomicBool::new(false),
            environment_occlusion: AtomicU32::new(1.0_f32.to_bits()),
            environment_visibility: AtomicU32::new(1.0_f32.to_bits()),
            environment_transmission: [1.0_f32; 3].map(|v| AtomicU32::new(v.to_bits())),
            environment_transmission_mode: AtomicU32::new(0),
            environment_result_valid: AtomicBool::new(false),
            path_sh: [0.0_f32; 4].map(|v| AtomicU32::new(v.to_bits())),
            path_eq: [0.0_f32; 3].map(|v| AtomicU32::new(v.to_bits())),
            path_valid: AtomicBool::new(false),
            path_level: AtomicU32::new(0.0_f32.to_bits()),
            signal: AtomicU32::new(0.0_f32.to_bits()),
            room_slot: std::sync::atomic::AtomicI32::new(-1),
            doppler: AtomicU32::new(1.0_f32.to_bits()),
            air: [1.0_f32; 3].map(|v| AtomicU32::new(v.to_bits())),
            air_valid: AtomicBool::new(false),
            room_box: AtomicBool::new(false),
            room_wet: AtomicU32::new(1.0_f32.to_bits()),
            stopping: AtomicBool::new(false),
        }
    }
    fn ambience_attenuation(&self) -> Option<(f32, f32)> {
        (self.ambience_gain_hf.load(Ordering::Relaxed) != 0).then(|| (
            f32::from_bits(self.ambience_full.load(Ordering::Relaxed)),
            1.0 / f32::from_bits(self.echo_max_distance.load(Ordering::Relaxed)).max(1.0),
        ))
    }
    fn ambience_alpha(&self, rate: f32) -> f32 {
        let hf = f32::from_bits(self.ambience_gain_hf.load(Ordering::Relaxed));
        if hf <= 0.0 { return 1.0; }
        let cutoff = (700.0 + 18_000.0 * hf.clamp(0.0, 1.0)).min(rate * 0.45);
        1.0 - (-std::f32::consts::TAU * cutoff / rate).exp()
    }
    fn get(&self) -> [f32; 2] {
        std::array::from_fn(|i| f32::from_bits(self.target[i].load(Ordering::Relaxed)))
    }
    fn set(&self, value: [f32; 2]) {
        for (gain, value) in self.target.iter().zip(value) { gain.store(value.to_bits(), Ordering::Relaxed); }
    }
    fn set_legacy_paint(&self, channel: [u32; 2], master: f32) {
        let master = (master.clamp(0.0, 1.0) * 256.0) as u32;
        self.legacy_paint.store(pack_paint(channel.map(|v| v * master)), Ordering::Release);
    }
    fn legacy_paint(&self) -> [u32; 2] {
        let packed = self.legacy_paint.load(Ordering::Acquire);
        [packed as u32, (packed >> 32) as u32]
    }
    fn set_hrtf(&self, mono_gain: f32, direction: [f32; 3], spatializable: bool) {
        self.mono_target.store(mono_gain.to_bits(), Ordering::Relaxed);
        for (slot, value) in self.direction.iter().zip(direction) {
            slot.store(value.to_bits(), Ordering::Relaxed);
        }
        self.hrtf_spatializable.store(spatializable, Ordering::Relaxed);
    }
    fn hrtf(&self) -> (f32, [f32; 3], bool) {
        (
            f32::from_bits(self.mono_target.load(Ordering::Relaxed)),
            std::array::from_fn(|i| f32::from_bits(self.direction[i].load(Ordering::Relaxed))),
            self.hrtf_spatializable.load(Ordering::Relaxed),
        )
    }
    fn set_environment_source(&self, origin: [f32; 3], valid: bool) {
        for (slot, value) in self.environment_source.iter().zip(origin) {
            slot.store(value.to_bits(), Ordering::Relaxed);
        }
        self.environment_source_valid.store(valid, Ordering::Relaxed);
        if !valid {
            self.reset_environment_result();
        }
    }
    fn environment_source(&self) -> Option<[f32; 3]> {
        self.environment_source_valid
            .load(Ordering::Relaxed)
            .then(|| std::array::from_fn(|i| {
                f32::from_bits(self.environment_source[i].load(Ordering::Relaxed))
            }))
    }
    fn set_environment_result(
        &self,
        occlusion: f32,
        transmission_mode: u32,
        transmission: [f32; 3],
    ) {
        self.set_environment_result_with_visibility(occlusion, transmission_mode, transmission, occlusion);
    }
    fn set_environment_result_with_visibility(&self, occlusion: f32, transmission_mode: u32, transmission: [f32; 3], visibility: f32) {
        let finite_unit = |value: f32| if value.is_finite() { value.clamp(0.0, 1.0) } else { 1.0 };
        self.environment_visibility.store(finite_unit(visibility).to_bits(), Ordering::Relaxed);
        self.environment_occlusion
            .store(finite_unit(occlusion).to_bits(), Ordering::Relaxed);
        for (slot, value) in self.environment_transmission.iter().zip(transmission) {
            slot.store(finite_unit(value).to_bits(), Ordering::Relaxed);
        }
        self.environment_transmission_mode
            .store(transmission_mode.min(2), Ordering::Relaxed);
        self.environment_result_valid.store(true, Ordering::Release);
    }
    fn set_path(&self, sh: [f32; 4], eq: [f32; 3]) {
        let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
        for (slot, value) in self.path_sh.iter().zip(sh) { slot.store(finite(value).to_bits(), Ordering::Relaxed); }
        for (slot, value) in self.path_eq.iter().zip(eq) { slot.store(finite(value).clamp(0.0, 1.0).to_bits(), Ordering::Relaxed); }
        self.path_valid.store(true, Ordering::Release);
    }
    fn clear_path(&self) { self.path_valid.store(false, Ordering::Release); }
    fn path(&self) -> Option<([f32; 4], [f32; 3])> {
        self.path_valid.load(Ordering::Acquire).then(|| (
            std::array::from_fn(|i| f32::from_bits(self.path_sh[i].load(Ordering::Relaxed))),
            std::array::from_fn(|i| f32::from_bits(self.path_eq[i].load(Ordering::Relaxed))),
        ))
    }
    fn reset_environment_result(&self) {
        self.clear_path();
        self.environment_result_valid.store(false, Ordering::Release);
        self.environment_occlusion.store(1.0_f32.to_bits(), Ordering::Relaxed);
        self.environment_visibility.store(1.0_f32.to_bits(), Ordering::Relaxed);
        for slot in &self.environment_transmission {
            slot.store(1.0_f32.to_bits(), Ordering::Relaxed);
        }
        self.environment_transmission_mode.store(0, Ordering::Relaxed);
    }
    fn environment_params(&self) -> Option<DirectEffectParams> {
        if !self.environment_result_valid.load(Ordering::Acquire) {
            return None;
        }
        let transmission_values = Equalizer(std::array::from_fn(|i| {
            f32::from_bits(self.environment_transmission[i].load(Ordering::Relaxed))
        }));
        let transmission = match self.environment_transmission_mode.load(Ordering::Relaxed) {
            1 => Some(Transmission::FrequencyIndependent(transmission_values)),
            2 => Some(Transmission::FrequencyDependent(transmission_values)),
            _ => None,
        };
        Some(DirectEffectParams {
            // OpenJK's established distance/channel attenuation remains the
            // gameplay authority. Steam Audio contributes only wall effects.
            distance_attenuation: None,
            directivity: None,
            occlusion: Some(f32::from_bits(
                self.environment_occlusion.load(Ordering::Relaxed),
            )),
            air_absorption: ((steam_room::physical() || self.room_box.load(Ordering::Relaxed)) && self.air_valid.load(Ordering::Acquire))
                .then(|| Equalizer(std::array::from_fn(|i| f32::from_bits(self.air[i].load(Ordering::Relaxed))))),
            transmission,
        })
    }
    /// Latest published direct result for diagnostics: (occlusion, low/mid/high
    /// transmission). Transmission is 1 when the simulator returned none.
    fn environment_debug(&self) -> Option<(f32, [f32; 3])> {
        if !self.environment_result_valid.load(Ordering::Acquire) {
            return None;
        }
        let mode = self.environment_transmission_mode.load(Ordering::Relaxed);
        let transmission = std::array::from_fn(|i| {
            if mode == 0 { 1.0 } else { f32::from_bits(self.environment_transmission[i].load(Ordering::Relaxed)) }
        });
        Some((f32::from_bits(self.environment_occlusion.load(Ordering::Relaxed)), transmission))
    }
}

/// The direction a way round the corners arrives from: the first-order terms
/// of its spherical harmonics are proportional to (y, z, x) in Steam Audio
/// space (ACN order), turned back into JKA axes.
fn path_arrival(gains: &Gains) -> Option<([f32; 3], [f32; 3])> {
    let (sh, eq) = gains.path()?;
    let steam = [sh[3], sh[1], sh[2]];
    let length = steam.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length < 1e-6 { return None; }
    let steam = steam.map(|v| v / length);
    Some(([steam[0], -steam[2], steam[1]], eq))
}

/// Bounds of each brush model where the map has it, from its triangles.
fn mover_bounds(mesh: &AcousticMesh) -> HashMap<u32, ([f32; 3], [f32; 3])> {
    let mut out = HashMap::new();
    for submodel in &mesh.submodels {
        let (first, count) = (submodel.first as usize, submodel.count as usize);
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for triangle in mesh.triangles.get(first..first + count).unwrap_or(&[]) {
            for &index in triangle {
                let Some(v) = mesh.vertices.get(index as usize) else { continue };
                for axis in 0..3 { min[axis] = min[axis].min(v[axis]); max[axis] = max[axis].max(v[axis]); }
            }
        }
        if min[0].is_finite() { out.insert(submodel.model, (min, max)); }
    }
    out
}

/// A place inside the bounds of a brush model goes out of them along the line
/// to the listener: to where that line leaves them and 0.5 m on, but no
/// further than halfway to him. Not when the listener is inside them too.
fn out_of_brushes(origin: [f32; 3], listener: [f32; 3], movers: &[crate::steam_audio::SteamMover], bounds: &HashMap<u32, ([f32; 3], [f32; 3])>) -> [f32; 3] {
    const RADIUS_UNITS: f32 = STEAM_AUDIO_OCCLUSION_RADIUS_M * crate::steam_audio::JKA_UNITS_PER_METER;
    let mut out = origin;
    for mover in movers {
        let Some(&(min, max)) = bounds.get(&mover.model) else { continue };
        // Into the model's own space: p_local = R^T (p - origin).
        let local = |p: [f32; 3]| {
            let d = [p[0] - mover.origin[0], p[1] - mover.origin[1], p[2] - mover.origin[2]];
            std::array::from_fn::<f32, 3, _>(|c| mover.axis[c][0] * d[0] + mover.axis[c][1] * d[1] + mover.axis[c][2] * d[2])
        };
        let inside = |p: [f32; 3]| (0..3).all(|axis| p[axis] >= min[axis] && p[axis] <= max[axis]);
        let (from, to) = (local(out), local(listener));
        if !inside(from) || inside(to) { continue; }
        let delta = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if length < 1e-3 { continue; }
        let dir = delta.map(|c| c / length);
        let mut exit = f32::INFINITY;
        for axis in 0..3 {
            if dir[axis] > 1e-6 { exit = exit.min((max[axis] - from[axis]) / dir[axis]); }
            else if dir[axis] < -1e-6 { exit = exit.min((min[axis] - from[axis]) / dir[axis]); }
        }
        if !exit.is_finite() { continue; }
        let step = exit + RADIUS_UNITS.min((length - exit).max(0.0) * 0.5);
        let world_delta = [listener[0] - out[0], listener[1] - out[1], listener[2] - out[2]];
        let world_length = (world_delta.iter().map(|c| c * c).sum::<f32>()).sqrt().max(1e-3);
        out = std::array::from_fn(|axis| out[axis] + world_delta[axis] / world_length * step);
    }
    out
}

/// Reserved entity number of `spawnspeaker` sources (real entities are
/// below MAX_GENTITIES; river drips use u16::MAX).
pub const STEAM_AUDIO_TEST_ENTITY: u16 = u16::MAX - 1;

/// `AudioDebugVoice::flags`.
pub const STEAM_AUDIO_DEBUG_LOOP: u8 = 1;
/// Rendered by the Steam Audio source (HRTF/direct capable).
pub const STEAM_AUDIO_DEBUG_STEAM: u8 = 2;
/// HRTF currently has a direction for it.
pub const STEAM_AUDIO_DEBUG_HRTF: u8 = 4;
/// Submitted to the direct simulator (has one well-defined position).
pub const STEAM_AUDIO_DEBUG_DIRECT: u8 = 8;
/// A merged loop whose emitters have no single position: no occlusion.
pub const STEAM_AUDIO_DEBUG_MERGED: u8 = 16;
/// An `spawnspeaker` source.
pub const STEAM_AUDIO_DEBUG_TEST: u8 = 32;
/// The last room pass found a way round the corners for it.
pub const STEAM_AUDIO_DEBUG_PATHING: u8 = 64;
/// It holds a slot of reflections of its own.
pub const STEAM_AUDIO_DEBUG_OWN: u8 = 128;

#[derive(Clone, Debug)]
pub struct AudioDebugVoice {
    /// JKA world position of the emitter.
    pub origin: [f32; 3],
    pub name: String,
    /// Mono level fed to Steam Audio, with the game's distance fade.
    pub gain: f32,
    /// What the sound plays right now (peak envelope, 0..1 of full scale),
    /// before distance and walls.
    pub signal: f32,
    /// What the walls leave of it: 1 nothing in the way. None: no result yet.
    pub occlusion: Option<f32>,
    /// Of what is hidden, what comes through: low, mid, high.
    pub transmission: [f32; 3],
    pub flags: u8,
    /// Where the way round the corners arrives from, as a JKA direction
    /// from the listener (from the path's first-order ambisonics), and its
    /// 3-band level.
    pub path_arrival: Option<([f32; 3], [f32; 3])>,
    /// EAL/Echofield source: None none (dry), Some(false) held but still
    /// pre-rolling (dry), Some(true) rendered by OpenAL Soft with the reverb.
    pub eal_source: Option<bool>,
    /// Its EAL stream ID ([`crate::eal_native::EalDebugVoice::id`]); 0 none.
    pub eal_id: u64,
}

/// Which engine owns the positional sounds (`s_positionalAudio`, resolved for the level).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioDebugEngine {
    Sauerract,
    Vercidium,
    #[default]
    Off,
    Steam,
    /// Authored `.eal` reverb.
    Eal,
    /// Reverb from the map's walls.
    Echofield,
}

/// One Echofield soundscape source.
#[derive(Clone, Debug)]
pub struct AudioDebugSoundscape {
    pub origin: [f32; 3],
    pub kind: String,
    /// Level at the listener (distance fade, panning, volume), 0..1.
    pub gain: f32,
    /// The source's own level before distance, 0..1 of full scale.
    pub source_gain: f32,
    /// Audible range in JKA units.
    pub range: f32,
    pub looping: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AudioDebugSnapshot {
    pub listener: [f32; 3],
    pub voices: Vec<AudioDebugVoice>,
    /// Reflections and paths; None while the room does not run.
    pub room: Option<steam_room::RoomDebug>,
    pub room_error: Option<String>,
    /// Brush models (doors, lifts) in the acoustic scene, and how many the
    /// game placed this frame.
    pub movers_total: usize,
    pub movers_placed: usize,
    pub engine: AudioDebugEngine,
    pub soundscape: Vec<AudioDebugSoundscape>,
    /// What the native EAL/Echofield scene did in its latest block (only
    /// while `s_positionalAudioDebug` is on).
    pub eal: Option<Box<crate::eal_native::EalDebug>>,
    /// Echofield mode: the runtime's room profile and per-source traces.
    pub echo: Option<Arc<crate::EchoDebug>>,
    pub sauerract: Option<Arc<crate::sauerract::DebugSnapshot>>,
}

/// `spawnspeaker` decodes up to 10 minutes at 48 kHz (mono f32, ~110 MiB).
const MAX_TEST_SOUND_SAMPLES: usize = 10 * 60 * 48_000;

/// Decodes a sound for `spawnspeaker`: any wav/mp3/ogg/flac the mixer
/// accepts (mono or stereo, downmixed), song-length.
pub fn decode_test_sound(bytes: Vec<u8>) -> Result<Arc<RegisteredSound>, String> {
    let mut sound = decode_sound_limited(bytes, false, MAX_TEST_SOUND_SAMPLES)?;
    // A test source always takes the float Steam Audio path, never legacy PCM.
    sound.legacy_asset = false;
    Ok(Arc::new(sound))
}

// Gain/DSP adapters consumed by the owned software mixer.
fn loop_seam_sample(samples: &[f32], index: usize, start: usize, seam: usize) -> f32 {
    let sample = samples[index];
    if seam > 1 && index >= samples.len() - seam {
        let t = (index - (samples.len() - seam)) as f32 / (seam - 1) as f32;
        sample + (samples[start] - sample) * (t * t * (3.0 - 2.0 * t))
    } else { sample }
}
/// Virtual form of Raven's registration-time ResampleSfx table. The fixed
/// 8-bit fractional step and truncated output count are the same as TaystJK
/// and JK2MV; retaining the original PCM avoids a second cache and preserves
/// sample indices for the optional acoustic worker. MP3 PCM still comes from
/// the existing decoder, not Raven's MP3 stream implementation.
/// The live level of a voice for `s_positionalAudioDebug`: the same peak
/// envelope the Steam Audio source publishes (rises at once, falls ~60 ms a
/// step of 256 frames), read-only.
#[derive(Default)]
struct SignalMeter {
    peak: f32,
    frames: u32,
}
impl SignalMeter {
    fn push(&mut self, sample: f32, gains: &Gains) {
        self.peak = self.peak.max(sample.abs());
        self.frames += 1;
        if self.frames >= 256 {
            let held = f32::from_bits(gains.signal.load(Ordering::Relaxed)) * 0.985;
            gains.signal.store(self.peak.max(held).to_bits(), Ordering::Relaxed);
            self.peak = 0.0;
            self.frames = 0;
        }
    }
}

struct LegacySource {
    sound: Arc<RegisteredSound>,
    gains: Arc<Gains>,
    clock: Arc<AtomicU64>,
    mix_rate: source::SampleRate,
    pcm: Arc<LegacyPcm>,
    cursor: usize,
    looping: bool,
    started: bool,
    right: Option<f32>,
    native_dry: f32,
    dry_glide: f32,
    signal: SignalMeter,
    /// Frames of silence before it starts (sound travel, physical fades).
    delay: usize,
}
impl LegacySource {
    fn new(sound: Arc<RegisteredSound>, gains: Arc<Gains>, mixer: &Mixer, mix_rate: u32, looping: bool) -> Self {
        let pcm = sound.prepare_legacy_pcm(mix_rate);
        Self {
            pcm,
            clock: mixer.clock(),
            mix_rate: source::SampleRate::new(mix_rate).unwrap(),
            sound, gains, cursor: 0, looping, started: false, right: None,
            native_dry: 1.0, dry_glide: 1.0 - (-1.0 / (GAIN_GLIDE_SECONDS * mix_rate as f32)).exp(),
            signal: SignalMeter::default(),
            delay: 0,
        }
    }
    fn frames(&self) -> usize { self.pcm.samples.len() }
}
impl Iterator for LegacySource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() { return Some(right); }
        if self.frames() == 0 { return None; }
        if self.delay > 0 {
            if self.gains.stopping.load(Ordering::Acquire) { return None; }
            self.delay -= 1;
            self.right = Some(0.0);
            return Some(0.0);
        }
        if !self.started {
            self.started = true;
            if self.looping { self.cursor = (self.clock.load(Ordering::Acquire) % self.frames() as u64) as usize; }
        }
        if self.gains.stopping.load(Ordering::Acquire) { return None; }
        if self.cursor >= self.frames() {
            if !self.looping { return None; }
            self.cursor %= self.frames();
        }
        let pcm = self.pcm.samples[self.cursor];
        self.signal.push(pcm as f32 / 32768.0, &self.gains);
        if self.gains.eal_track_position.load(Ordering::Relaxed) {
            let index = self.pcm.source_index(self.cursor, self.sound.samples.len());
            self.gains.eal_position.store((index as f64).to_bits(), Ordering::Release);
        }
        self.cursor += 1;
        let dry = 1.0 - f32::from_bits(self.gains.eal_native_mix.load(Ordering::Acquire));
        self.native_dry += (dry - self.native_dry) * self.dry_glide;
        let [left, right] = self.gains.legacy_paint().map(|coefficient| {
            legacy_paint_sample(pcm, coefficient) * self.native_dry
        });
        self.right = Some(right);
        Some(left)
    }
}
impl Source for LegacySource {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> source::ChannelCount { std::num::NonZero::new(2).unwrap() }
    fn sample_rate(&self) -> source::SampleRate { self.mix_rate }
    fn total_duration(&self) -> Option<Duration> {
        (!self.looping).then(|| Duration::from_secs_f64((self.frames() + self.delay) as f64 / self.mix_rate.get() as f64))
    }
}

// Its callback only reads immutable PCM and atomics, never VFS or CGame state.
struct StereoSource {
    native_dry: f32,
    sound: Arc<RegisteredSound>,
    gains: Arc<Gains>,
    low_pass_alpha: f32,
    low_pass_state: [f32; 2],
    delay_samples_total: usize,
    delay_samples_remaining: usize,
    cursor: usize,
    current: [f32; 2],
    signal: SignalMeter,
    glide: f32,
    fade: f32,
    fade_step: f32,
    finished: bool,
    looping: bool,
    loop_start: usize,
    seam_frames: usize,
}
impl StereoSource {
    fn new(sound: Arc<RegisteredSound>, gains: Arc<Gains>) -> Self {
        let rate = sound.sample_rate.get() as f32;
        Self {
            native_dry: 1.0,
            low_pass_alpha: gains.ambience_alpha(rate),
            low_pass_state: [0.0; 2],
            delay_samples_total: 0,
            delay_samples_remaining: 0,
            current: gains.get(), // start at the spatialized level, no fade-in
            signal: SignalMeter::default(),
            glide: 1.0 - (-1.0 / (GAIN_GLIDE_SECONDS * rate)).exp(),
            fade: 1.0,
            fade_step: 1.0 / (STOP_FADE_SECONDS * rate).max(1.0),
            finished: false,
            looping: false,
            loop_start: 0,
            seam_frames: 0,
            sound,
            gains,
            cursor: 0,
        }
    }

    /// A merged loop channel. It starts `start_frame` into the sample (the
    /// shared loop clock) and glides in from silence, because joining a
    /// waveform mid-cycle at full level would itself be a click.
    fn looping(sound: Arc<RegisteredSound>, gains: Arc<Gains>, start_frame: usize) -> Self {
        let mut source = Self::new(sound, gains);
        source.looping = true;
        source.current = [0.0; 2];
        source.cursor = (start_frame % source.sound.samples.len()) * 2;
        source
    }

    /// Emit silence before playback without advancing the source cursor.
    fn delay(mut self, duration: Duration) -> Self {
        let samples = duration.as_secs_f64() * self.sound.sample_rate.get() as f64 * 2.0;
        self.delay_samples_total = samples.min(usize::MAX as f64) as usize;
        self.delay_samples_remaining = self.delay_samples_total;
        self
    }
}
impl Iterator for StereoSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.delay_samples_remaining > 0 {
            self.delay_samples_remaining -= 1;
            return Some(0.0);
        }
        if self.finished { return None; }
        if self.cursor % 2 == 0 {
            if self.cursor / 2 >= self.sound.samples.len() {
                if !self.looping {
                    self.finished = true;
                    return None;
                }
                self.cursor = self.loop_start * 2;
            }
            // Update the procedural filter every 64 frames, not per sample.
            if self.cursor % 128 == 0 {
                self.low_pass_alpha = self.gains.ambience_alpha(self.sound.sample_rate.get() as f32);
            }
            // Advance gains once per stereo frame so left/right stay aligned.
            let target = self.gains.get();
            let dry = 1.0-f32::from_bits(self.gains.eal_native_mix.load(Ordering::Acquire));
            self.native_dry += (dry-self.native_dry)*self.glide;
            for (current, target) in self.current.iter_mut().zip(target) {
                *current += (target - *current) * self.glide;
            }
            if self.gains.stopping.load(Ordering::Relaxed) {
                self.fade -= self.fade_step;
                if self.fade <= 0.0 {
                    self.finished = true;
                    return None;
                }
            }
        }
        let sample = loop_seam_sample(&self.sound.samples, self.cursor / 2, self.loop_start, self.seam_frames);
        let channel = self.cursor % 2;
        if channel == 0 { self.signal.push(sample, &self.gains); }
        self.low_pass_state[channel] += self.low_pass_alpha * (sample - self.low_pass_state[channel]);
        if self.cursor % 2 == 0 && self.gains.eal_track_position.load(Ordering::Relaxed) {
            self.gains.eal_position.store((self.cursor as f64 / 2.0).to_bits(), Ordering::Release);
        }
        let gain = self.current[channel] * self.fade;
        self.cursor += 1;
        Some(self.low_pass_state[channel] * gain * self.native_dry)
    }
}
fn emote_stereo_source(sound: Arc<RegisteredSound>, gains: Arc<Gains>, start: Option<usize>) -> StereoSource {
    let mut source = StereoSource::new(sound, gains);
    if let Some(start) = start {
        source.looping = true;
        source.loop_start = start;
        source.seam_frames = (source.sound.sample_rate.get() as usize / 200).min((source.sound.samples.len() - start) / 8);
    }
    source
}
impl Source for StereoSource {
    fn current_span_len(&self) -> Option<usize> {
        let ended = !self.looping && self.cursor / 2 >= self.sound.samples.len();
        if self.delay_samples_remaining == 0 && (self.finished || ended) { Some(0) } else { None }
    }
    fn channels(&self) -> source::ChannelCount { std::num::NonZero::new(2).unwrap() }
    fn sample_rate(&self) -> source::SampleRate { self.sound.sample_rate }
    fn total_duration(&self) -> Option<Duration> {
        if self.looping { return None; }
        let frames = self.sound.samples.len();
        let playback = frames as f64 / self.sound.sample_rate.get() as f64;
        let delay = self.delay_samples_total as f64 / (2.0 * self.sound.sample_rate.get() as f64);
        Some(Duration::from_secs_f64(playback + delay))
    }
}

struct SteamAudioSignalRuntime {
    context: SteamAudioContext,
    settings: SteamAudioSignalSettings,
    hrtf: Option<Hrtf>,
    hrtf_error: Option<String>,
}
impl SteamAudioSignalRuntime {
    fn new(sample_rate: u32) -> Self {
        let context = SteamAudioContext::default();
        let settings = SteamAudioSignalSettings {
            sampling_rate: sample_rate,
            frame_size: STEAM_AUDIO_HRTF_FRAME_SIZE,
        };
        let (hrtf, hrtf_error) = match Hrtf::try_new(&context, &settings, &HrtfSettings::default()) {
            Ok(hrtf) => (Some(hrtf), None),
            Err(error) => (
                None,
                Some(format!("could not create Steam Audio HRTF: {error}")),
            ),
        };
        Self { context, settings, hrtf, hrtf_error }
    }

    fn new_binaural_effect(&self) -> Result<Option<BinauralEffect>, String> {
        let Some(hrtf) = self.hrtf.as_ref() else { return Ok(None); };
        BinauralEffect::try_new(
            &self.context,
            &self.settings,
            &BinauralEffectSettings { hrtf: hrtf.clone() },
        )
        .map(Some)
        .map_err(|error| format!("could not create Steam Audio binaural effect: {error}"))
    }

    fn new_direct_effect(&self) -> Result<DirectEffect, String> {
        DirectEffect::try_new(
            &self.context,
            &self.settings,
            &DirectEffectSettings { num_channels: 1 },
        )
        .map_err(|error| format!("could not create Steam Audio direct effect: {error}"))
    }
}

#[derive(Clone)]
struct EnvironmentalSourceFrame {
    id: u64,
    origin: [f32; 3],
    channel: i32,
    gains: Arc<Gains>,
}
impl EnvironmentalSourceFrame {
    /// A far sound loses its highs in the air: with physical fades, and a box always.
    fn air(&self) -> bool { steam_room::physical() || self.gains.room_box.load(Ordering::Relaxed) }
}

struct EnvironmentalFrame {
    authored: Option<Arc<EalMap>>,
    listener: [f32; 3],
    sources: Vec<EnvironmentalSourceFrame>,
    /// Where the doors, lifts and other brush models are this frame.
    movers: Arc<[crate::steam_audio::SteamMover]>,
}

/// Direct occlusion/transmission scene queries are deliberately kept off both
/// the main thread and the real-time audio callback. The game thread publishes
/// at most one latest frame into this single-slot queue; the worker owns the
/// Steam Audio simulator and atomically publishes its newest per-source result.
struct SteamAudioEnvironmentalRuntime {
    sender: SyncSender<EnvironmentalFrame>,
    ready: Arc<AtomicBool>,
    update_count: Arc<AtomicU64>,
    source_count: Arc<AtomicU32>,
    last_micros: Arc<AtomicU64>,
    probe_timing: Arc<audiobench::StageTiming>,
    error: Arc<Mutex<Option<String>>>,
}
impl SteamAudioEnvironmentalRuntime {
    fn try_start(
        mesh: Arc<AcousticMesh>,
        bake: Option<Arc<SteamAudioBakeData>>,
        sample_rate: u32,
        benchmark: bool,
    ) -> Result<Self, String> {
        let (sender, receiver) = mpsc::sync_channel::<EnvironmentalFrame>(1);
        let ready = Arc::new(AtomicBool::new(false));
        let update_count = Arc::new(AtomicU64::new(0));
        let source_count = Arc::new(AtomicU32::new(0));
        let last_micros = Arc::new(AtomicU64::new(0));
        let probe_timing = Arc::new(audiobench::StageTiming::default());
        let thread_timing = Arc::clone(&probe_timing);
        let error = Arc::new(Mutex::new(None));

        let thread_ready = Arc::clone(&ready);
        let thread_updates = Arc::clone(&update_count);
        let thread_source_count = Arc::clone(&source_count);
        let thread_last_micros = Arc::clone(&last_micros);
        let thread_error = Arc::clone(&error);
        thread::Builder::new()
            .name("steam-audio-direct".into())
            .spawn(move || {
                let result = run_steam_audio_environment_thread(
                    mesh,
                    bake,
                    sample_rate,
                    receiver,
                    &thread_ready,
                    &thread_updates,
                    &thread_source_count,
                    &thread_last_micros,
                    benchmark.then_some(thread_timing.as_ref()),
                );
                thread_ready.store(false, Ordering::Release);
                thread_source_count.store(0, Ordering::Relaxed);
                if let Err(message) = result {
                    eprintln!("STEAM AUDIO DIRECT SIMULATION STOPPED: {message}");
                    if let Ok(mut slot) = thread_error.lock() { *slot = Some(message); }
                }
            })
            .map_err(|error| format!("could not start Steam Audio direct simulation thread: {error}"))?;

        Ok(Self { sender, ready, update_count, source_count, last_micros, probe_timing, error })
    }

    fn submit(&self, frame: EnvironmentalFrame) {
        match self.sender.try_send(frame) {
            Ok(()) | Err(TrySendError::Full(_)) => {}
            Err(TrySendError::Disconnected(_)) => {
                if let Ok(mut slot) = self.error.lock() {
                    if slot.is_none() {
                        *slot = Some("Steam Audio direct simulation thread disconnected".into());
                    }
                }
            }
        }
    }

    fn ready(&self) -> bool { self.ready.load(Ordering::Acquire) }
    fn update_count(&self) -> u64 { self.update_count.load(Ordering::Relaxed) }
    fn source_count(&self) -> usize { self.source_count.load(Ordering::Relaxed) as usize }
    fn last_ms(&self) -> f32 { self.last_micros.load(Ordering::Relaxed) as f32 / 1000.0 }
    fn error(&self) -> Option<String> { self.error.lock().ok().and_then(|slot| slot.clone()) }
}

fn run_steam_audio_environment_thread(
    mesh: Arc<AcousticMesh>,
    bake: Option<Arc<SteamAudioBakeData>>,
    sample_rate: u32,
    receiver: mpsc::Receiver<EnvironmentalFrame>,
    ready: &AtomicBool,
    update_count: &AtomicU64,
    source_count: &AtomicU32,
    last_micros: &AtomicU64,
    probe_timing: Option<&audiobench::StageTiming>,
) -> Result<(), String> {
    let context = SteamAudioContext::default();
    let (mut scene, scene_source) = if let Some(bake) = bake.filter(|bake| bake.runtime_validated) {
        let serialized_scene = SerializedObject::try_with_buffer(&context, bake.scene_bytes.to_vec())
            .map_err(|error| format!("could not wrap baked Steam Audio scene: {error}"))?;
        let scene = Scene::<DefaultRayTracer>::load(&context, &serialized_scene)
            .map_err(|error| format!("could not deserialize baked Steam Audio scene: {error}"))?;
        (scene, "serialized bake/cache scene")
    } else {
        (
            build_scene_from_acoustic_mesh(&context, &mesh)?,
            "prepared BSP acoustic mesh",
        )
    };
    let audio_settings = SteamAudioSignalSettings {
        sampling_rate: sample_rate,
        frame_size: STEAM_AUDIO_HRTF_FRAME_SIZE,
    };
    let simulation_settings = SimulationSettings::new(&audio_settings).with_direct(
        DirectSimulationSettings { max_num_occlusion_samples: STEAM_AUDIO_OCCLUSION_SAMPLES },
    );
    // Doors and lifts: instanced on top of the world, moved every frame, so a
    // shut door muffles a sound like a wall and an open one lets it through.
    let mut movers = crate::steam_audio::SteamMovers::build(&context, &mut scene, &mesh)?;
    let mut simulator = Simulator::try_new(&context, &simulation_settings)
        .map_err(|error| format!("could not create direct simulator: {error}"))?;
    simulator.set_scene(&scene);
    simulator.commit();

    let mut sources: HashMap<u64, SteamAudioSimulationSource<Direct>> = HashMap::new();
    // Smoothed (occlusion, low/mid/high transmission) per source; absent = fresh.
    let mut smoothed: HashMap<u64, (f32, [f32; 3])> = HashMap::new();
    let mut last_run: Option<Instant> = None;
    ready.store(true, Ordering::Release);
    devprintln!(
        1,
        "STEAM AUDIO DIRECT SIM: ready from {scene_source}: {} acoustic tris; {} Hz; volumetric occlusion ({} samples, {} m) + frequency-dependent transmission (up to {} surfaces); {} Hz updates",
        mesh.triangles.len(),
        sample_rate,
        STEAM_AUDIO_OCCLUSION_SAMPLES,
        STEAM_AUDIO_OCCLUSION_RADIUS_M,
        STEAM_AUDIO_TRANSMISSION_RAYS,
        STEAM_AUDIO_DIRECT_HZ,
    );

    while let Ok(mut frame) = receiver.recv() {
        // If the game thread got ahead while we were tracing, discard stale
        // positions and process only the newest available frame.
        while let Ok(newer) = receiver.try_recv() { frame = newer; }
        let authored_map = frame.authored.as_deref().filter(|_| steam_room::eal_obstruction());
        // A change goes into the scene only between runs of this simulator.
        if movers.update(&mut scene, &frame.movers) { scene.commit(); }
        let cycle_start=probe_timing.and_then(|_|audiobench::thread_cycles());
        let started = Instant::now();
        let wanted: HashSet<u64> = frame.sources.iter().map(|source| source.id).collect();
        let stale: Vec<u64> = sources.keys().copied().filter(|id| !wanted.contains(id)).collect();
        let mut membership_changed = false;
        for id in stale {
            if let Some(source) = sources.remove(&id) {
                simulator.remove_source(&source);
                membership_changed = true;
            }
            smoothed.remove(&id);
        }
        for source in &frame.sources {
            if !sources.contains_key(&source.id) {
                let sim_source = SteamAudioSimulationSource::<Direct>::try_new(&simulator)
                    .map_err(|error| format!("could not create direct source: {error}"))?;
                simulator.add_source(&sim_source);
                sources.insert(source.id, sim_source);
                membership_changed = true;
            }
        }
        if membership_changed { simulator.commit(); }

        let shared = SimulationSharedInputs::new(CoordinateSystem {
            origin: jka_to_steam_point(frame.listener),
            ..CoordinateSystem::default()
        });
        simulator
            .set_shared_direct_inputs(&shared)
            .map_err(|error| format!("invalid direct listener inputs: {error}"))?;

        let mut configured_sources = HashSet::with_capacity(frame.sources.len());
        for source in &frame.sources {
            let Some(sim_source) = sources.get(&source.id) else { continue; };
            let inputs = SimulationInputs {
                source: CoordinateSystem {
                    origin: jka_to_steam_point(source.origin),
                    ..CoordinateSystem::default()
                },
                parameters: SimulationParameters::new().with_direct(
                    if source.air() {
                        DirectSimulationParameters::new().with_air_absorption(audionimbus::AirAbsorptionModel::default())
                    } else {
                        DirectSimulationParameters::new()
                    }.with_occlusion(
                        Occlusion::new(OcclusionAlgorithm::Volumetric {
                            radius: STEAM_AUDIO_OCCLUSION_RADIUS_M,
                            num_occlusion_samples: STEAM_AUDIO_OCCLUSION_SAMPLES,
                        }).with_transmission(
                            TransmissionParameters {
                                num_transmission_rays: STEAM_AUDIO_TRANSMISSION_RAYS,
                            },
                        ),
                    ),
                ),
            };
            match sim_source.set_direct_inputs(&inputs) {
                Ok(()) => { configured_sources.insert(source.id); }
                Err(error) => {
                    source.gains.reset_environment_result();
                    eprintln!("STEAM AUDIO DIRECT INPUT WARNING: {error}");
                }
            }
        }

        simulator.run_direct();
        let elapsed = last_run.map_or(0.0, |at| at.elapsed().as_secs_f32());
        last_run = Some(started);
        let wall_step = 1.0 - (-elapsed / STEAM_AUDIO_WALL_SECONDS).exp();
        for source in &frame.sources {
            if !configured_sources.contains(&source.id) { continue; }
            let Some(sim_source) = sources.get(&source.id) else { continue; };
            match sim_source.get_direct_outputs() {
                Ok(params) => {
                    let occlusion = params.occlusion.unwrap_or(1.0);
                    // The simulator fills the three bands but leaves the type at
                    // its zero value (frequency independent); apply them per band
                    // so a wall muffles as well as attenuates.
                    let transmission = match params.transmission {
                        Some(Transmission::FrequencyIndependent(values) | Transmission::FrequencyDependent(values)) => values.0,
                        None => [1.0; 3],
                    };
                    match params.air_absorption {
                        Some(air) => {
                            for (slot, value) in source.gains.air.iter().zip(air.0) { slot.store(value.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed); }
                            source.gains.air_valid.store(true, Ordering::Release);
                        }
                        None => source.gains.air_valid.store(false, Ordering::Release),
                    }
                    let state = smoothed.entry(source.id).or_insert((occlusion, transmission));
                    state.0 += (occlusion - state.0) * wall_step;
                    for band in 0..3 {
                        state.1[band] += (transmission[band] - state.1[band]) * wall_step;
                    }
                    if let Some(limit) = authored_map.and_then(|map| steam_eal::obstruction(map, frame.listener, source.origin)) {
                        let (open, bands) = steam_eal::limit_direct(state.0, state.1, limit);
                        source.gains.set_environment_result_with_visibility(open, 2, bands, state.0);
                    } else {
                        source.gains.set_environment_result(state.0, 2, state.1);
                    }
                }
                Err(error) => {
                    source.gains.reset_environment_result();
                    eprintln!("STEAM AUDIO DIRECT OUTPUT WARNING: {error}");
                }
            }
        }

        source_count.store(frame.sources.len().min(u32::MAX as usize) as u32, Ordering::Relaxed);
        update_count.fetch_add(1, Ordering::Relaxed);
        let elapsed=started.elapsed().as_micros().min(u64::MAX as u128) as u64;
        last_micros.store(elapsed,Ordering::Relaxed);
        if let Some(timing)=probe_timing {timing.record(elapsed,audiobench::cycle_delta(cycle_start));}
    }
    Ok(())
}

/// Fixed-rate source used for every positional Steam-Audio-capable voice while
/// the master gate is enabled. It can independently A/B direct environmental
/// filtering and HRTF at block boundaries, so neither sub-feature needs a map
/// reload or a voice rebuild.
struct SteamAudioSource {
    native_dry: f32,
    legacy_pcm: Option<Arc<LegacyPcm>>,
    legacy_cursor: usize,
    legacy_block_start: usize,
    legacy_clock: Option<Arc<AtomicU64>>,
    sound: Arc<RegisteredSound>,
    gains: Arc<Gains>,
    runtime: Arc<SteamAudioSignalRuntime>,
    binaural_effect: Option<BinauralEffect>,
    direct_effect: DirectEffect,
    binaural_enabled: Arc<AtomicBool>,
    hrtf_interpolation: Arc<AtomicU8>,
    environmental_enabled: Arc<AtomicBool>,
    output_rate: source::SampleRate,
    source_position: f64,
    current_stereo: [f32; 2],
    current_mono: f32,
    glide: f32,
    fade: f32,
    fade_step: f32,
    looping: bool,
    loop_start: usize,
    seam_frames: usize,
    input_done: bool,
    finished: bool,
    last_block_hrtf: bool,
    direct_was_active: bool,
    direct_mix: f32,
    direct_mix_step: f32,
    last_direct_params: Option<DirectEffectParams>,
    hrtf_was_active: bool,
    finish_after_block: bool,
    input: Vec<f32>,
    direct: Vec<f32>,
    hrtf_input: Vec<f32>,
    left_gain: Vec<f32>,
    right_gain: Vec<f32>,
    mono_gain: Vec<f32>,
    deinterleaved: Vec<f32>,
    output: Vec<f32>,
    output_cursor: usize,
    output_valid: usize,
    /// The room (reverb send, way round the corners), when it runs; taken
    /// from `room_cell` each block, so a restarted room is followed.
    room: Option<Arc<RoomLink>>,
    room_cell: Option<Arc<RoomLinkCell>>,
    path: Option<VoicePath>,
    bus_pos: Option<u64>,
    send: Vec<f32>,
    /// Reflections of its own: the share of the voice that goes to its slot
    /// instead of the room of the listener, and that block.
    own_mix: f32,
    own: Vec<f32>,
    /// The thump of an explosion.
    shock: Option<steam_room::Shock>,
    ambience_filter: f32,
    /// Frames of silence before a sound that starts is heard (physical fades:
    /// the time it takes to get here).
    delay: usize,
    doppler: f64,
}

fn crossfade_direct_sample(dry: f32, wet: f32, mix: &mut f32, target: f32, step: f32) -> f32 {
    // Render with the previous mix first so the first sample after a dry/wet
    // transition is exactly continuous with the block that preceded it.
    let blend = *mix;
    if *mix < target {
        *mix = (*mix + step).min(target);
    } else if *mix > target {
        *mix = (*mix - step).max(target);
    }
    dry + (wet - dry) * blend
}

impl SteamAudioSource {
    fn new(
        sound: Arc<RegisteredSound>,
        gains: Arc<Gains>,
        runtime: Arc<SteamAudioSignalRuntime>,
        binaural_enabled: Arc<AtomicBool>,
        hrtf_interpolation: Arc<AtomicU8>,
        environmental_enabled: Arc<AtomicBool>,
        output_rate: source::SampleRate,
    ) -> Result<Self, String> {
        let binaural_effect = runtime.new_binaural_effect()?;
        let direct_effect = runtime.new_direct_effect()?;
        let frame_size = runtime.settings.frame_size as usize;
        let (mono, _, _) = gains.hrtf();
        let rate = output_rate.get() as f32;
        Ok(Self {
            native_dry: 1.0,
            legacy_pcm: None,
            legacy_cursor: 0,
            legacy_block_start: 0,
            legacy_clock: None,
            current_stereo: gains.get(),
            current_mono: mono,
            glide: 1.0 - (-1.0 / (GAIN_GLIDE_SECONDS * rate)).exp(),
            fade: 1.0,
            fade_step: 1.0 / (STOP_FADE_SECONDS * rate).max(1.0),
            looping: false,
            loop_start: 0,
            seam_frames: 0,
            input_done: false,
            finished: false,
            last_block_hrtf: false,
            direct_was_active: false,
            direct_mix: 0.0,
            direct_mix_step: 1.0 / (STEAM_AUDIO_DIRECT_CROSSFADE_SECONDS * rate).max(1.0),
            last_direct_params: None,
            hrtf_was_active: false,
            finish_after_block: false,
            input: vec![0.0; frame_size],
            direct: vec![0.0; frame_size],
            hrtf_input: vec![0.0; frame_size],
            left_gain: vec![0.0; frame_size],
            right_gain: vec![0.0; frame_size],
            mono_gain: vec![0.0; frame_size],
            deinterleaved: vec![0.0; frame_size * 2],
            output: vec![0.0; frame_size * 2],
            output_cursor: frame_size * 2,
            output_valid: frame_size * 2,
            room: None,
            room_cell: None,
            path: None,
            bus_pos: None,
            send: vec![0.0; frame_size],
            own_mix: 0.0,
            own: vec![0.0; frame_size],
            shock: None,
            ambience_filter: 0.0,
            delay: 0,
            doppler: 1.0,
            sound,
            gains,
            runtime,
            binaural_effect,
            direct_effect,
            binaural_enabled,
            hrtf_interpolation,
            environmental_enabled,
            output_rate,
            source_position: 0.0,
        })
    }

    fn looping(
        sound: Arc<RegisteredSound>,
        gains: Arc<Gains>,
        runtime: Arc<SteamAudioSignalRuntime>,
        binaural_enabled: Arc<AtomicBool>,
        hrtf_interpolation: Arc<AtomicU8>,
        environmental_enabled: Arc<AtomicBool>,
        output_rate: source::SampleRate,
        start_frame: usize,
    ) -> Result<Self, String> {
        let mut source = Self::new(
            sound,
            gains,
            runtime,
            binaural_enabled,
            hrtf_interpolation,
            environmental_enabled,
            output_rate,
        )?;
        source.looping = true;
        source.current_stereo = [0.0; 2];
        source.current_mono = 0.0;
        source.source_position = (start_frame % source.sound.samples.len()) as f64;
        Ok(source)
    }

    /// Sends into the room's reverb and renders the hidden part of the voice
    /// round the corners.
    fn attach_room(&mut self, cell: Arc<RoomLinkCell>) {
        if let Some(hrtf) = self.runtime.hrtf.as_ref() {
            match VoicePath::try_new(&self.runtime.context, &self.runtime.settings, hrtf) {
                Ok(path) => self.path = Some(path),
                Err(error) => eprintln!("STEAM AUDIO PATH EFFECT: {error}"),
            }
        }
        self.room = cell.current().flatten();
        self.room_cell = Some(cell);
    }

    /// Follows the room that runs now; a new one starts this voice's send and
    /// way round the corners afresh.
    fn follow_room(&mut self) {
        let Some(current) = self.room_cell.as_ref().and_then(|cell| cell.current()) else { return };
        let same = match (&self.room, &current) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if same { return; }
        self.room = current;
        self.bus_pos = None;
        self.own_mix = 0.0;
        if let Some(path) = self.path.as_mut() { path.reset(); }
    }

    /// An explosion gets its lows once more, to both ears alike.
    fn enable_shock(&mut self, qpath: &str) {
        if steam_room::is_shock_sound(qpath) { self.shock = Some(steam_room::Shock::new(self.output_rate.get())); }
    }

    fn use_legacy_pcm(&mut self, mixer: &Mixer) {
        self.legacy_pcm = Some(self.sound.prepare_legacy_pcm(self.output_rate.get()));
        if self.looping { self.legacy_clock = Some(mixer.clock()); }
    }

    fn next_source_sample(&mut self) -> Option<f32> {
        if self.delay > 0 {
            self.delay -= 1;
            return Some(0.0);
        }
        if let Some(pcm) = &self.legacy_pcm {
            let count = pcm.samples.len();
            if count == 0 { return None; }
            if self.legacy_cursor >= count && !self.looping { return None; }
            let sample = pcm.samples[self.legacy_cursor % count];
            self.legacy_cursor += 1;
            return Some(f32::from(sample) / 32768.0);
        }
        if self.sound.samples.is_empty() { return None; }
        let len = self.sound.samples.len();
        if !self.looping && self.source_position >= len as f64 { return None; }
        if self.looping && self.source_position >= len as f64 { self.source_position = self.loop_start as f64 + (self.source_position - len as f64) % (len - self.loop_start) as f64; }
        let i0 = self.source_position.floor() as usize;
        let frac = (self.source_position - i0 as f64) as f32;
        let i1 = if i0 + 1 < len { i0 + 1 } else if self.looping { self.loop_start } else { i0 };
        let a = loop_seam_sample(&self.sound.samples, i0.min(len - 1), self.loop_start, self.seam_frames);
        let b = loop_seam_sample(&self.sound.samples, i1.min(len - 1), self.loop_start, self.seam_frames);
        let sample = a + (b - a) * frac;
        self.source_position += self.sound.sample_rate.get() as f64 / self.output_rate.get() as f64 * self.doppler;
        Some(sample)
    }

    fn fill_tail_block(&mut self) -> bool {
        let Some(effect) = self.binaural_effect.as_mut() else {
            self.finished = true;
            return false;
        };
        self.deinterleaved.fill(0.0);
        let state = {
            let Ok(mut output) = AudioBufferMut::try_new(&mut self.deinterleaved[..], 2) else {
                self.finished = true;
                return false;
            };
            match effect.tail(&mut output) {
                Ok(state) => state,
                Err(_) => {
                    self.finished = true;
                    return false;
                }
            }
        };
        let n = self.input.len();
        for i in 0..n {
            self.output[i * 2] = self.deinterleaved[i];
            self.output[i * 2 + 1] = self.deinterleaved[n + i];
        }
        self.output_cursor = 0;
        self.output_valid = self.output.len();
        self.finish_after_block = state == AudioEffectState::TailComplete;
        true
    }

    fn fill_block(&mut self) -> bool {
        if self.finished { return false; }
        if self.finish_after_block {
            self.finished = true;
            return false;
        }
        if self.input_done {
            if self.last_block_hrtf { return self.fill_tail_block(); }
            self.finished = true;
            return false;
        }

        self.follow_room();
        self.input.fill(0.0);
        self.direct.fill(0.0);
        self.output.fill(0.0);
        // The doppler is read with the sound, before every effect, so what
        // the voice sends to the room stays on the mixer's time.
        self.doppler = f64::from(f32::from_bits(self.gains.doppler.load(Ordering::Relaxed))).clamp(0.25, 4.0);
        let (target_mono, direction, spatializable) = self.gains.hrtf();
        let direction_length = direction.iter().map(|value| value * value).sum::<f32>().sqrt();
        let direction = if direction_length > 0.0001 {
            direction.map(|component| component / direction_length)
        } else {
            [0.0, 0.0, -1.0]
        };
        let target_stereo = self.gains.get();
        let legacy_paint = self.legacy_pcm.as_ref().map(|_| self.gains.legacy_paint());
        if let Some(clock) = self.legacy_clock.take() {
            let count = self.legacy_pcm.as_ref().map_or(0, |pcm| pcm.samples.len());
            if count > 0 { self.legacy_cursor = (clock.load(Ordering::Acquire) % count as u64) as usize; }
        }
        self.legacy_block_start = self.legacy_cursor;

        let alpha = self.gains.ambience_alpha(self.output_rate.get() as f32);
        for i in 0..self.input.len() {
            for (current, target) in self.current_stereo.iter_mut().zip(target_stereo) {
                *current += (target - *current) * self.glide;
            }
            self.current_mono += (target_mono - self.current_mono) * self.glide;
            if self.gains.stopping.load(Ordering::Relaxed) {
                self.fade = (self.fade - self.fade_step).max(0.0);
                if self.fade <= 0.0 { self.input_done = true; }
            }
            let sample = if self.input_done {
                0.0
            } else if let Some(sample) = self.next_source_sample() {
                sample
            } else {
                self.input_done = true;
                0.0
            };
            self.ambience_filter += alpha * (sample - self.ambience_filter);
            self.input[i] = self.ambience_filter * self.fade;
            let stereo = legacy_paint.map_or(self.current_stereo, |paint| paint.map(|v| v as f32 / 65536.0));
            self.left_gain[i] = stereo[0];
            self.right_gain[i] = stereo[1];
            self.mono_gain[i] = self.current_mono;
        }
        // Peak envelope of the signal: rises at once, falls ~60 ms a step.
        let peak = self.input.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let held = f32::from_bits(self.gains.signal.load(Ordering::Relaxed)) * 0.985;
        self.gains.signal.store(peak.max(held).to_bits(), Ordering::Relaxed);

        let environment_params = if self.environmental_enabled.load(Ordering::Relaxed) && spatializable {
            self.gains.environment_params()
        } else {
            None
        };
        let direct_active = environment_params.is_some();
        if direct_active && !self.direct_was_active {
            // A re-enabled direct path must not resume stale filter history.
            // The wet crossfade below makes the reset itself inaudible.
            self.direct_effect.reset();
        }
        self.direct_was_active = direct_active;
        if let Some(params) = environment_params {
            self.last_direct_params = Some(params);
        }

        // During fade-out, keep rendering the last valid filtered signal until
        // the wet contribution reaches zero. During fade-in the Steam filter is
        // allowed to start at its requested target, but only enters the mix
        // gradually. This removes the dry -> occluded step when the 30 Hz
        // simulation worker publishes a new voice's first result.
        let should_process_direct = direct_active || self.direct_mix > 0.0;
        let direct_applied = if should_process_direct {
            if let Some(params) = self.last_direct_params.as_ref() {
                if let Ok(input) = AudioBufferRef::try_from(&self.input[..]) {
                    if let Ok(mut output) = AudioBufferMut::try_new(&mut self.direct[..], 1) {
                        self.direct_effect.apply(params, &input, &mut output).is_ok()
                    } else { false }
                } else { false }
            } else {
                false
            }
        } else {
            false
        };
        let direct_mix_target = if direct_active && direct_applied { 1.0 } else { 0.0 };
        for i in 0..self.input.len() {
            let wet = if direct_applied { self.direct[i] } else { self.input[i] };
            self.direct[i] = crossfade_direct_sample(
                self.input[i],
                wet,
                &mut self.direct_mix,
                direct_mix_target,
                self.direct_mix_step,
            );
        }

        // Build the exact legacy pan fallback from the smoothly direct-processed
        // mono block. Environmental acoustics therefore work even when HRTF is off.
        for i in 0..self.input.len() {
            let processed = self.direct[i];
            if let Some(paint) = legacy_paint.filter(|_| !should_process_direct) {
                let pcm = (self.input[i] * 32768.0) as i16;
                self.output[i * 2] = legacy_paint_sample(pcm, paint[0]);
                self.output[i * 2 + 1] = legacy_paint_sample(pcm, paint[1]);
            } else {
                self.output[i * 2] = processed * self.left_gain[i];
                self.output[i * 2 + 1] = processed * self.right_gain[i];
            }
        }

        self.last_block_hrtf = false;
        let use_hrtf = self.binaural_enabled.load(Ordering::Relaxed)
            && spatializable
            && self.runtime.hrtf.is_some()
            && self.binaural_effect.is_some();
        if use_hrtf != self.hrtf_was_active {
            if let Some(effect) = self.binaural_effect.as_mut() { effect.reset(); }
            self.hrtf_was_active = use_hrtf;
        }
        if use_hrtf {
            for i in 0..self.input.len() {
                self.hrtf_input[i] = self.direct[i] * self.mono_gain[i];
            }
            self.deinterleaved.fill(0.0);
            let applied = if let (Some(effect), Some(hrtf)) =
                (self.binaural_effect.as_mut(), self.runtime.hrtf.as_ref())
            {
                if let Ok(input) = AudioBufferRef::try_from(&self.hrtf_input[..]) {
                    if let Ok(mut output) = AudioBufferMut::try_new(&mut self.deinterleaved[..], 2) {
                        let interpolation = match self.hrtf_interpolation.load(Ordering::Relaxed) {
                            1 => HrtfInterpolation::Bilinear,
                            _ => HrtfInterpolation::Nearest,
                        };
                        let params = BinauralEffectParams {
                            direction: Direction::new(direction[0], direction[1], direction[2]),
                            interpolation,
                            spatial_blend: 1.0,
                            hrtf: hrtf.clone(),
                            peak_delays: None,
                        };
                        effect.apply(&params, &input, &mut output).is_ok()
                    } else { false }
                } else { false }
            } else { false };
            if applied {
                let n = self.input.len();
                for i in 0..n {
                    self.output[i * 2] = self.deinterleaved[i];
                    self.output[i * 2 + 1] = self.deinterleaved[n + i];
                }
                self.last_block_hrtf = true;
            }
        }
        if let Some(shock) = self.shock.as_mut() {
            // What the walls take from the lows of any sound behind them.
            let through = match self.last_direct_params.as_ref().filter(|_| direct_active) {
                Some(params) => {
                    let open = params.occlusion.unwrap_or(1.0);
                    let low = match &params.transmission {
                        Some(Transmission::FrequencyIndependent(values) | Transmission::FrequencyDependent(values)) => values.0[0],
                        None => 1.0,
                    };
                    open + (1.0 - open) * low
                }
                None => 1.0,
            };
            shock.add(&self.input, &self.mono_gain, through, &mut self.output);
        }
        if let Some(room) = self.room.as_ref() {
            let n = self.input.len();
            // The way round the corners, for as much of the sound as the walls
            // hide: what is in sight needs none. It arrives from the last
            // corner, faded by the game over the length of the way.
            let hidden = if direct_active {
                (1.0 - f32::from_bits(self.gains.environment_visibility.load(Ordering::Relaxed))).clamp(0.0, 1.0)
            } else { 0.0 };
            let mut pathed = false;
            if let Some(path) = self.path.as_mut() {
                let result = self.gains.path().filter(|_| steam_room::paths() && spatializable && direct_active);
                match result {
                    Some(result) => {
                        let level = f32::from_bits(self.gains.path_level.load(Ordering::Relaxed));
                        if path.render(&self.input, level, result, use_hrtf, room.listener.load()) {
                            let from = path.last_hidden;
                            for i in 0..n {
                                let through = from + (hidden - from) * i as f32 / n as f32;
                                path.left[i] *= through;
                                path.right[i] *= through;
                                self.output[i * 2] += path.left[i];
                                self.output[i * 2 + 1] += path.right[i];
                            }
                            path.last_hidden = hidden;
                            pathed = true;
                        }
                    }
                    None => if path.last_hidden != 0.0 { path.reset(); },
                }
            }
            // What got past the walls, and what came round them, is what the
            // room around the listener hears of this sound. A sound with
            // reflections of its own gives them the sound as it leaves it
            // instead: their impulse response has the walls in it. From the
            // one to the other within a block: a jump would click.
            let id = Arc::as_ptr(&self.gains) as usize as u64;
            let slot = self.gains.room_slot.load(Ordering::Relaxed);
            let own_target = if slot >= 0 && steam_room::reflections() && room.shared.slot_ready_for(slot as usize, id) { 1.0 } else { 0.0 };
            let own_from = self.own_mix;
            self.own_mix = own_target;
            // A box far away is heard as music across a hall: the room keeps
            // ringing from it as its straight way fades.
            let wet = f32::from_bits(self.gains.room_wet.load(Ordering::Relaxed));
            for i in 0..n {
                let mix = own_from + (own_target - own_from) * i as f32 / n as f32;
                let around = match (&self.path, pathed) {
                    (Some(path), true) => (path.left[i] + path.right[i]) * 0.5,
                    _ => 0.0,
                };
                self.send[i] = (self.direct[i] * self.mono_gain[i] + around) * (1.0 - mix) * wet;
                self.own[i] = self.input[i] * self.mono_gain[i] * mix * wet;
            }
            let clock = room.clock.load(Ordering::Acquire);
            let start = match self.bus_pos {
                Some(position) if position.abs_diff(clock) <= 4096 => position,
                _ => clock,
            };
            room.bus.add(start, &self.send);
            room.shared.capture_add(start, &self.output);
            if slot >= 0 && (own_from > 0.0 || own_target > 0.0) {
                if let Some(bus) = room.slot_buses.get(slot as usize) { bus.add(start, &self.own); }
            }
            self.bus_pos = Some(start + n as u64);
            room.shared.add_energy(&self.output, false);
        }
        self.output_cursor = 0;
        self.output_valid = if self.legacy_pcm.is_some() && !should_process_direct && !self.last_block_hrtf {
            (self.legacy_cursor - self.legacy_block_start).min(self.input.len()) * 2
        } else { self.output.len() };
        if self.output_valid == 0 { self.finished = true; return false; }
        true
    }
}
impl Iterator for SteamAudioSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.output_cursor >= self.output_valid && !self.fill_block() { return None; }
        if self.output_cursor % 2 == 0 {
            let dry = 1.0-f32::from_bits(self.gains.eal_native_mix.load(Ordering::Acquire));
            self.native_dry += (dry-self.native_dry)*self.glide;
        }
        let sample = self.output[self.output_cursor]*self.native_dry;
        if self.output_cursor % 2 == 0 && self.gains.eal_track_position.load(Ordering::Relaxed) {
            let remaining = (self.output.len() - self.output_cursor) as f64 / 2.0;
            let mut position = if let Some(pcm) = &self.legacy_pcm {
                if pcm.samples.is_empty() { 0.0 } else {
                    let frame = self.legacy_block_start.saturating_add(self.output_cursor / 2);
                    pcm.source_index(if self.looping { frame % pcm.samples.len() } else { frame.min(pcm.samples.len() - 1) }, self.sound.samples.len()) as f64
                }
            } else { self.source_position - remaining * self.sound.sample_rate.get() as f64 / self.output_rate.get() as f64 };
            if self.looping && !self.sound.samples.is_empty() { position = position.rem_euclid(self.sound.samples.len() as f64); }
            self.gains.eal_position.store(position.max(0.0).to_bits(), Ordering::Release);
        }
        self.output_cursor += 1;
        Some(sample)
    }
}
impl Source for SteamAudioSource {
    fn current_span_len(&self) -> Option<usize> { if self.finished { Some(0) } else { None } }
    fn channels(&self) -> source::ChannelCount { std::num::NonZero::new(2).unwrap() }
    fn sample_rate(&self) -> source::SampleRate { self.output_rate }
    fn total_duration(&self) -> Option<Duration> {
        if self.looping { return None; }
        Some(Duration::from_secs_f64(
            self.sound.samples.len() as f64 / self.sound.sample_rate.get() as f64,
        ))
    }
}

/// Shared state between the game thread and a streaming music source.
struct MusicControl {
    /// Target level (f32 bits), already `s_musicvolume * s_musicMult`.
    target: AtomicU32,
    stopping: AtomicBool,
    finished: AtomicBool,
}

impl MusicControl {
    fn new(target: f32) -> Arc<Self> {
        Arc::new(Self {
            target: AtomicU32::new(target.to_bits()),
            stopping: AtomicBool::new(false),
            finished: AtomicBool::new(false),
        })
    }
}

type MusicDecoder = PcmDecoder;

fn open_music_decoder(bytes: &Arc<[u8]>) -> Result<MusicDecoder, String> {
    // Not gapless: see `decode_sound`; preserve authored loop timing.
    PcmDecoder::open(Cursor::new(Arc::clone(bytes)), None, false)
}

/// A streamed, optionally looping music track: decodes lazily as the mixer pulls
/// samples, always emits stereo, and ramps its level linearly (fades).
struct MusicSource {
    bytes: Arc<[u8]>,
    decoder: MusicDecoder,
    looping: bool,
    channels: usize,
    rate: source::SampleRate,
    /// Right sample of a mono frame, waiting to be emitted after the left.
    pending: Option<f32>,
    control: Arc<MusicControl>,
    level: f32,
    step: f32,
    finished: bool,
}

impl MusicSource {
    fn new(bytes: Arc<[u8]>, looping: bool, control: Arc<MusicControl>) -> Result<Self, String> {
        let decoder = open_music_decoder(&bytes)?;
        let channels = usize::from(decoder.channels().get());
        if channels > 2 {
            return Err("music must be mono or stereo".into());
        }
        let rate = decoder.sample_rate();
        Ok(Self {
            bytes,
            decoder,
            looping,
            channels,
            rate,
            pending: None,
            control,
            level: 0.0,
            step: 1.0 / (rate.get() as f32 * MUSIC_FADE_SECONDS),
            finished: false,
        })
    }

    fn pull(&mut self) -> Option<f32> {
        match self.decoder.next_sample() {
            Ok(Some(sample)) => return Some(sample),
            Ok(None) => {},
            Err(_) => return None,
        }
        if !self.looping {
            return None;
        }
        // Restart the same file; an empty/broken stream ends the track instead of spinning.
        self.decoder = open_music_decoder(&self.bytes).ok()?;
        self.decoder.next_sample().ok().flatten()
    }
}

impl Iterator for MusicSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.finished {
            return None;
        }
        if let Some(sample) = self.pending.take() {
            return Some(sample * self.level);
        }
        let left = match self.pull() {
            Some(sample) if sample.is_finite() => sample,
            Some(_) => 0.0,
            None => {
                self.finished = true;
                self.control.finished.store(true, Ordering::Relaxed);
                return None;
            }
        };
        let right = if self.channels == 2 { self.pull().filter(|s| s.is_finite()).unwrap_or(left) } else { left };
        // One level update per stereo frame.
        let target = if self.control.stopping.load(Ordering::Relaxed) {
            0.0
        } else {
            f32::from_bits(self.control.target.load(Ordering::Relaxed))
        };
        if self.level < target {
            self.level = (self.level + self.step).min(target);
        } else if self.level > target {
            self.level = (self.level - self.step).max(target);
        }
        if self.control.stopping.load(Ordering::Relaxed) && self.level <= 0.0 {
            self.finished = true;
            self.control.finished.store(true, Ordering::Relaxed);
            return None;
        }
        self.pending = Some(right);
        Some(left * self.level)
    }
}

impl Source for MusicSource {
    fn current_span_len(&self) -> Option<usize> {
        if self.finished { Some(0) } else { None }
    }
    fn channels(&self) -> source::ChannelCount { std::num::NonZero::new(2).unwrap() }
    fn sample_rate(&self) -> source::SampleRate { self.rate }
    fn total_duration(&self) -> Option<Duration> { None }
}

/// The background track slot. `pending_loop` follows an intro that has finished.
struct MusicVoice {
    player: Player,
    control: Arc<MusicControl>,
    pending_loop: Option<Arc<[u8]>>,
}

struct Voice { loop_start: Option<usize>, player: Player, wet_player: Option<EalVoiceHandle>, sound: Arc<RegisteredSound>, gains: Arc<Gains>, request: SoundRequest, steam_audio_capable: bool, volume: f32, doppler: f32 }
struct LoopVoice { water_origin: Option<SoundOrigin>, pitch: f32, qpath: String, player: Player, wet_player: Option<EalVoiceHandle>, sound: Arc<RegisteredSound>, gains: Arc<Gains>, steam_audio_capable: bool, doppler: f32 }
impl LoopVoice {
    fn playback_ratio(&self) -> f32 { (self.pitch * self.doppler).clamp(0.25, 4.0) }
    fn apply_pitch(&self) {
        let ratio = self.playback_ratio();
        if self.steam_audio_capable {
            // SteamAudioSource resamples its source before applying binaural/room DSP.
            self.gains.doppler.store(ratio.to_bits(), Ordering::Relaxed);
        } else {
            self.player.set_speed(ratio);
        }
        if let Some(wet) = &self.wet_player { wet.set_speed(ratio); }
    }
}


/// Attach an already-constructed PCM/DSP source to the native transport.
fn connect_player<S: Source + Send + 'static>(mixer: &Mixer, source: S) -> Player {
    mixer.connect(source, false)
}

#[derive(Clone, Debug)]
pub struct AudioInfo {
    pub channels: u16,
    pub sample_rate: u32,
    pub sample_format: String,
    pub buffer_size: String,
    pub active_voices: usize,
    /// One-shot pool size (snd_local.h MAX_CHANNELS).
    pub max_voices: usize,
    /// Explicit same-entity/channel replacements, per the legacy mixer.
    pub channel_replacements: u64,
    /// New one-shots that displaced an old one because the voice pool was full.
    pub capacity_kicks: u64,
    pub last_capacity_kick: Option<String>,
    /// Merged loop channels (one per distinct looping sfx this frame).
    pub active_loops: usize,
    /// `S_AddLoopingSound` calls this frame, before per-sfx merging.
    pub loop_requests: usize,
    pub overload_samples: u64,
    pub peak_before_limiter: f32,
    /// Largest single-frame change of any voice's left/right target gain.
    /// Large values mean the listener/entity pan moved abruptly; those steps
    /// are what the per-sample gain glide smooths out.
    pub largest_gain_step: f32,
    /// Master Steam Audio gate. The map loader attaches the validated acoustic
    /// scene/bake; direct environmental simulation and HRTF are live sub-features.
    pub steam_audio_enabled: bool,
    pub steam_audio_scene_triangles: usize,
    pub steam_audio_bake_ready: bool,
    pub steam_audio_probe_count: usize,
    pub steam_audio_bake_bytes: usize,
    pub steam_audio_bake_cache_hit: bool,
    pub steam_audio_runtime_validated: bool,
    pub steam_audio_binaural_enabled: bool,
    pub steam_audio_binaural_active: bool,
    pub steam_audio_hrtf_voice_count: usize,
    pub steam_audio_hrtf_error: Option<String>,
    pub steam_audio_environmental_enabled: bool,
    pub steam_audio_environmental_active: bool,
    pub steam_audio_environment_voice_count: usize,
    pub steam_audio_environment_updates: u64,
    pub steam_audio_environment_last_ms: f32,
    pub steam_audio_environmental_error: Option<String>,
    /// EAGLE zones and the optional per-source OpenAL Soft EAX scene.
    pub eal_file: Option<String>,
    pub echo_field_selected: bool,
    pub echofield_ambience_sources: usize,
    pub echofield_diagnostics: Option<crate::EchoDiagnostics>,
    pub eal_environment: Option<String>,
    pub eal_preset_count: usize,
    pub eal_effects_active: bool,
    pub eal_effects_error: Option<String>,
    pub vercidium_ready: bool,
    pub sauerract_ready: bool,
    pub eal_enabled: bool,
    pub eal_debug_mode: u32,
    pub eal_queue_starves: u64,
    pub eal_restarts: u64,
    pub eal_multi_processed: u64,
    pub eal_buffer_reuse: u64,
    pub eal_input_edge_max: f32,
    pub eal_output_edge_max: f32,
    pub eal_callback_underfeed_samples: u64,
    pub eal_callback_dropped_samples: u64,
    pub eal_transport: u64,
    pub eal_hrtf_status: u64,
    pub eal_underruns: u64,
    pub eal_overflows: u64,
    pub eal_max_render_us: u64,
    pub eal_latency_ms: f32,
    pub eal_sources: u64,
    pub eal_rooms: u64,
    pub eal_filtered_sources: u64,
    pub eal_diffracted_sources: u64,
    pub eal_directional_rooms: u64,
    pub eal_hrtf: bool,
    pub eal_fallback_loops: usize,
    /// Game voices go to the EAL/Echofield reverb (else the worker, if it
    /// runs, plays the Echofield soundscape alone).
    pub echofield_reverb: bool,
    /// Peak envelope of what OpenAL Soft (EAL/Echofield) gives the mixer, 0..1.
    pub eal_output_level: f32,
}

/// Measure the pre-saturation mix, then perform Raven's final signed-16-bit
/// transfer. No compressor, soft knee, lookahead or gain recovery.
struct MasterTap {
    inner: MixerSource,
    overload_samples: Arc<AtomicU64>,
    peak_bits: Arc<AtomicU32>,
    /// Samples for a running `s_captureMix`, handed over in batches.
    capture: Vec<f32>,
    capture_generation: u64,
    next_left: bool,
    bench_capture: Option<bench_capture::Producer>,
    /// AUDIOBENCH offline mixer only: hand out the float mix without the
    /// signed-16 transfer so reverb tails and wall losses below ~-90 dBFS stay
    /// measurable. Gameplay, device and export paths always quantize.
    float_output: bool,
}
impl Iterator for MasterTap {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let sample = self.inner.next().unwrap_or(0.0);
        let left = self.next_left;
        self.next_left = !left;
        if MIX_CAPTURING.load(Ordering::Relaxed) && !MIX_CAPTURE_DONE.load(Ordering::Acquire) {
            let generation = MIX_CAPTURE_GENERATION.load(Ordering::Acquire);
            if generation != self.capture_generation {
                self.capture.clear();
                if left { self.capture_generation = generation; }
            }
            if self.capture_generation == generation { self.capture.push(sample); }
            if self.capture.len() >= 4096 {
                if let Ok(mut slot) = MIX_CAPTURE.try_lock() {
                    if generation == MIX_CAPTURE_GENERATION.load(Ordering::Acquire) {
                        if let Some((data, target, _, _, _)) = slot.as_mut() {
                            let room = target.saturating_sub(data.len());
                            data.extend(self.capture.iter().copied().take(room));
                            if data.len() == *target { MIX_CAPTURE_DONE.store(true, Ordering::Release); }
                        }
                    }
                } else {
                    MIX_CAPTURE_DROPPED.fetch_add(self.capture.len() as u64, Ordering::Relaxed);
                }
                self.capture.clear();
            }
        } else if !self.capture.is_empty() {
            self.capture.clear();
        }
        let magnitude = sample.abs();
        if magnitude > 1.0 {
            self.overload_samples.fetch_add(1, Ordering::Relaxed);
        }
        let bits = magnitude.to_bits();
        let mut current = self.peak_bits.load(Ordering::Relaxed);
        while bits > current {
            match self.peak_bits.compare_exchange_weak(
                current,
                bits,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual) => current = actual,
            }
        }
        let final_sample = if self.float_output { if sample.is_finite() { sample } else { 0.0 } } else { legacy_transfer(sample) };
        if let Some(capture) = &mut self.bench_capture { capture.sample(left, final_sample); }
        Some(final_sample)
    }
}
fn legacy_transfer(sample: f32) -> f32 {
    if !sample.is_finite() { return 0.0; }
    (sample * 32768.0).floor().clamp(-32768.0, 32767.0) / 32768.0
}
impl Source for MasterTap {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> source::ChannelCount { self.inner.channels() }
    fn sample_rate(&self) -> source::SampleRate { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { None }
}

pub struct AudioBackend {
    variometer: Option<variometer::Variometer>,
    voices: Vec<Voice>,
    channel_replacements: u64,
    capacity_kicks: u64,
    last_capacity_kick: Option<String>,
    loops: Vec<LoopRequest>,
    river_loops: Vec<(LoopRequest, Arc<RegisteredSound>)>,
    loop_voices: HashMap<String, LoopVoice>,
    // The game bus owns the sample clock used to synchronize legacy loops.
    mixer: Mixer,
    music_mixer: Mixer,
    underwater_control: UnderwaterControl,
    underwater_mode: u8,
    submerged_source_control: UnderwaterControl,
    source_water_query: Option<Box<dyn FnMut([f32; 3]) -> bool + Send>>,
    last_water_route_frame: Option<u64>,
    _device: Option<DeviceOutput>,
    listener: Listener,
    origins: HashMap<u16, [f32; 3]>,
    effects_volume: f32,
    emote_music_volume: f32,
    voice_volume: f32,
    separation: f32,
    /// JK2MV software-mixer behavior for JK2 sessions only. JKA remains unchanged.
    jk2_mode: bool,
    rate: f32,
    output_channels: u16,
    output_sample_rate: u32,
    output_sample_format: String,
    output_buffer_size: String,
    overload_samples: Arc<AtomicU64>,
    peak_bits: Arc<AtomicU32>,
    largest_gain_step: f32,
    /// `s_captureMix`: one line per voice per frame while it records.
    mix_log: Vec<String>,
    steam_audio_enabled: bool,
    steam_audio_binaural_enabled: bool,
    steam_audio_environmental_enabled: bool,
    steam_audio_binaural_switch: Arc<AtomicBool>,
    steam_audio_hrtf_interpolation: Arc<AtomicU8>,
    steam_audio_environmental_switch: Arc<AtomicBool>,
    steam_audio_signal_runtime: Option<Arc<SteamAudioSignalRuntime>>,
    steam_audio_hrtf_error: Option<String>,
    steam_audio_environmental_runtime: Option<SteamAudioEnvironmentalRuntime>,
    steam_audio_environmental_error: Option<String>,
    last_environment_submit: Instant,
    steam_audio_acoustic_mesh: Option<Arc<AcousticMesh>>,
    steam_audio_bake: Option<Arc<SteamAudioBakeData>>,
    /// Reflections (the reverb every sound goes through) and baked paths round
    /// corners, with the reverb source in the gameplay mixer and what voices
    /// need to send to it.
    steam_audio_room: Option<SteamRoomRuntime>,
    steam_audio_room_link: Option<Arc<RoomLink>>,
    /// What every Steam Audio voice reads its room from.
    steam_audio_room_cell: Arc<RoomLinkCell>,
    steam_audio_reverb_player: Option<Player>,
    steam_audio_room_error: Option<String>,
    steam_audio_listener: Arc<ListenerAtomics>,
    /// Which voice holds each slot of reflections of its own, and since when.
    steam_audio_room_slots: Vec<Option<(u64, Instant)>>,
    /// Brush models this frame, and their bounds where the map has them.
    steam_movers: Arc<[crate::steam_audio::SteamMover]>,
    steam_mover_bounds: HashMap<u32, ([f32; 3], [f32; 3])>,
    /// Doppler per voice: (distance, mixer frame, factor) of the last measure.
    /// Per voice: source position, player position, mixer frame, ratio.
    steam_doppler: HashMap<u64, ([f32; 3], [f32; 3], u64, f32)>,
    /// Player position of the last doppler update (jump detection).
    steam_doppler_listener: Option<[f32; 3]>,
    // Per-instance isolated benchmark override; regular audio retains global Doppler.
    bench_disable_doppler: bool,
    eal_map: Option<Arc<EalMap>>,
    echo_bsp: Option<crate::EchoGeometryInput>,
    echo_ambience_assets: Option<AssetSearchPath>,
    echo_active: bool,
    echo_settings: crate::EchoSettings,
    last_echo_movers: Option<Instant>,
    ambience: echofield::Ambience,
    eal_file: Option<String>,
    eal_environment: Option<String>,
    eal_environment_id: Option<i32>,
    eal_bus: Option<EalBus>,
    eal_wet_player: Option<Player>,
    eal_zone_switch: Arc<AtomicI32>,
    eal_effects_error: Option<String>,
    eal_enabled: Arc<AtomicBool>,
    /// Game voices, soundscape and early reflections go to the EAL/Echofield
    /// reverb (`s_positionalAudio`). Off with the worker running: the Echofield
    /// soundscape add-on alone.
    eal_reverb: bool,
    /// Echofield reverb from the walls even when the map has an authored `.eal`.
    eal_bsp_only: bool,
    echo_eal: bool,
    steam_eal: bool,
    vercidium: bool,
    sauerract: bool,
    vercidium_eal: bool,
    eal_hrtf_enabled: bool,
    eal_debug_mode: Arc<AtomicU32>,
    eal_worker_status: Option<Arc<WorkerStatus>>,
    music: Option<MusicVoice>,
    /// Tracks fading out after being replaced or stopped.
    music_retiring: Vec<(Player, Arc<MusicControl>)>,
    /// `s_musicvolume * s_musicMult`, fed to every track.
    music_level: f32,
}

// Construction-only output description; the backend retains its original fields.
struct BackendOutput {
    device: Option<DeviceOutput>,
    channels: u16,
    sample_rate: u32,
    sample_format: String,
    buffer_size: String,
    overload_samples: Arc<AtomicU64>,
    peak_bits: Arc<AtomicU32>,
}

impl AudioBackend {
    pub fn open(
        steam_audio_enabled: bool,
        steam_audio_binaural_enabled: bool,
        steam_audio_environmental_enabled: bool,
    ) -> Result<Self, String> {
        Self::open_at_rate(mix_rate_for_khz(0, false), steam_audio_enabled,
            steam_audio_binaural_enabled, steam_audio_environmental_enabled)
    }

    /// A fresh device, game clock, music bus and DSP state at the selected rate.
    pub fn open_at_rate(
        mix_rate: u32,
        steam_audio_enabled: bool,
        steam_audio_binaural_enabled: bool,
        steam_audio_environmental_enabled: bool,
    ) -> Result<Self, String> {
        Self::open_at_rate_inner(mix_rate, steam_audio_enabled, steam_audio_binaural_enabled,
            steam_audio_environmental_enabled, None)
    }

    /// Opt-in device-backed 48 kHz capture at the normal post-transfer mix tap.
    /// The caller owns capture draining and realtime event scheduling.
    pub fn open_bench_realtime(
        steam_audio_enabled: bool, steam_audio_binaural_enabled: bool,
        steam_audio_environmental_enabled: bool, target_frames: u64, ring_frames: usize,
    ) -> Result<(Self, BenchCapture), String> {
        let (capture, producer) = BenchCapture::new(target_frames, ring_frames)?;
        let backend = Self::open_at_rate_inner(48_000, steam_audio_enabled,
            steam_audio_binaural_enabled, steam_audio_environmental_enabled, Some(producer))?;
        Ok((backend, capture))
    }

    fn open_at_rate_inner(
        mix_rate: u32, steam_audio_enabled: bool, steam_audio_binaural_enabled: bool,
        steam_audio_environmental_enabled: bool, bench_capture: Option<bench_capture::Producer>,
    ) -> Result<Self, String> {
        let output_sample_rate = source::SampleRate::new(mix_rate)
            .ok_or_else(|| "audio mixer rate must be nonzero".to_owned())?;
        let device = DeviceConfig::default_output()?;
        let output_channels = device.channels();
        // The gameplay mix is independent of the OS format; only the final
        // already-mixed stereo stream is adapted to the device's native rate.
        let output_sample_format = format!("CPAL {} @ {} Hz device", device.format(), device.rate());
        let (master_mixer, mixed) = native_mixer::live_mixer(output_sample_rate);
        let (mixer, mut game_output) = native_mixer::live_mixer(output_sample_rate);
        game_output.enable_acoustic_stems();
        let (music_mixer, music_output) = native_mixer::live_mixer(output_sample_rate);
        let underwater_control = Arc::new(AtomicU32::new(0));
        let submerged_source_control = Arc::new(AtomicU32::new(0));
        game_output.enable_water_buses(Arc::clone(&underwater_control), Arc::clone(&submerged_source_control));
        master_mixer.add(DryMusicSource::new(game_output));
        master_mixer.add(DryMusicSource::new(music_output));
        let overload_samples = Arc::new(AtomicU64::new(0));
        let peak_bits = Arc::new(AtomicU32::new(0.0_f32.to_bits()));
        let tap = MasterTap {
            inner: mixed,
            overload_samples: Arc::clone(&overload_samples),
            peak_bits: Arc::clone(&peak_bits),
            capture: Vec::with_capacity(4096),
            capture_generation: 0,
            next_left: true,
            bench_capture,
            float_output: false,
        };
        let device = device.start(tap)?;
        let output_buffer_size = device.buffer().to_owned();

        Ok(Self::with_mixers(
            mixer, music_mixer, underwater_control, submerged_source_control,
            BackendOutput {
                device: Some(device), channels: output_channels,
                sample_rate: output_sample_rate.get(), sample_format: output_sample_format,
                buffer_size: output_buffer_size, overload_samples, peak_bits,
            },
            steam_audio_enabled, steam_audio_binaural_enabled, steam_audio_environmental_enabled,
        ))
    }

    fn from_mixer(master_mixer: Mixer, rate: source::SampleRate) -> Self {
        let (mixer, mut game_output) = native_mixer::mixer(rate);
        game_output.enable_acoustic_stems();
        let (music_mixer, music_output) = native_mixer::mixer(rate);
        let underwater_control = Arc::new(AtomicU32::new(0));
        let submerged_source_control = Arc::new(AtomicU32::new(0));
        game_output.enable_water_buses(Arc::clone(&underwater_control), Arc::clone(&submerged_source_control));
        master_mixer.add(DryMusicSource::new(game_output));
        master_mixer.add(DryMusicSource::new(music_output));
        Self::with_mixers(
            mixer, music_mixer, underwater_control, submerged_source_control,
            BackendOutput {
                device: None, channels: 2, sample_rate: rate.get(),
                sample_format: "offline f32 (48 kHz capture)".into(), buffer_size: "offline".into(),
                overload_samples: Arc::new(AtomicU64::new(0)),
                peak_bits: Arc::new(AtomicU32::new(0.0_f32.to_bits())),
            },
            false, true, true,
        )
    }

    // The buses and physical output are already configured. Initialize the
    // shared voice/acoustic state once, with the caller's Steam Audio policy.
    fn with_mixers(
        mixer: Mixer,
        music_mixer: Mixer,
        underwater_control: UnderwaterControl,
        submerged_source_control: UnderwaterControl,
        output: BackendOutput,
        steam_audio_enabled: bool,
        steam_audio_binaural_enabled: bool,
        steam_audio_environmental_enabled: bool,
    ) -> Self {
        // Build the fixed-block Steam Audio signal runtime whenever the master
        // feature is enabled. HRTF is optional inside this runtime; direct wall
        // filtering can still work on a device where HRTF creation fails.
        let steam_audio_binaural_switch = Arc::new(AtomicBool::new(false));
        let steam_audio_hrtf_interpolation = Arc::new(AtomicU8::new(0));
        let steam_audio_environmental_switch = Arc::new(AtomicBool::new(false));
        let (steam_audio_signal_runtime, steam_audio_hrtf_error) = if steam_audio_enabled {
            let runtime = SteamAudioSignalRuntime::new(output.sample_rate);
            let hrtf_error = runtime.hrtf_error.clone();
            if runtime.hrtf.is_some() {
                devprintln!(
                    1,
                    "STEAM AUDIO SIGNAL DSP: ready at {} Hz / {}-sample blocks (HRTF available)",
                    output.sample_rate,
                    runtime.settings.frame_size,
                );
                steam_audio_binaural_switch.store(steam_audio_binaural_enabled, Ordering::Relaxed);
            } else if let Some(error) = &hrtf_error {
                eprintln!("STEAM AUDIO HRTF UNAVAILABLE: {error}; direct environmental DSP remains available");
            }
            (Some(Arc::new(runtime)), hrtf_error)
        } else {
            (None, None)
        };

        Self {
            variometer: None,
            voices: Vec::new(),
            channel_replacements: 0,
            capacity_kicks: 0,
            last_capacity_kick: None,
            loops: Vec::new(),
            river_loops: Vec::new(),
            loop_voices: HashMap::new(),
            mixer,
            music_mixer,
            underwater_control,
            underwater_mode: 0,
            submerged_source_control,
            source_water_query: None,
            last_water_route_frame: None,
            _device: output.device,
            origins: HashMap::new(),
            listener: Listener { entity: 0, origin: [0.0; 3], ahead: [1.0, 0.0, 0.0], up: [0.0, 0.0, 1.0], left: [0.0, 1.0, 0.0] },
            effects_volume: 0.5,
            emote_music_volume: 0.5,
            voice_volume: 1.0,
            separation: 0.5,
            jk2_mode: false,
            rate: 1.0,
            output_channels: output.channels,
            output_sample_rate: output.sample_rate,
            output_sample_format: output.sample_format,
            output_buffer_size: output.buffer_size,
            overload_samples: output.overload_samples,
            peak_bits: output.peak_bits,
            largest_gain_step: 0.0,
            mix_log: Vec::new(),
            steam_audio_enabled,
            steam_audio_binaural_enabled,
            steam_audio_environmental_enabled,
            steam_audio_binaural_switch,
            steam_audio_hrtf_interpolation,
            steam_audio_environmental_switch,
            steam_audio_signal_runtime,
            steam_audio_hrtf_error,
            steam_audio_environmental_runtime: None,
            steam_audio_environmental_error: None,
            last_environment_submit: Instant::now(),
            steam_audio_acoustic_mesh: None,
            steam_audio_bake: None,
            steam_audio_room: None,
            steam_audio_room_link: None,
            steam_audio_room_cell: Arc::new(RoomLinkCell::default()),
            steam_audio_reverb_player: None,
            steam_audio_room_error: None,
            steam_audio_listener: Arc::new(ListenerAtomics::default()),
            steam_audio_room_slots: Vec::new(),
            steam_movers: Arc::from(Vec::new()),
            steam_mover_bounds: HashMap::new(),
            steam_doppler: HashMap::new(),
            steam_doppler_listener: None,
            bench_disable_doppler: false,
            eal_map: None,
            echo_bsp: None,
            echo_ambience_assets: None,
            echo_active: false,
            echo_settings: crate::EchoSettings::default(),
            last_echo_movers: None,
            ambience: echofield::Ambience::default(),
            eal_file: None,
            eal_environment: None,
            eal_environment_id: None,
            eal_bus: None,
            eal_wet_player: None,
            eal_zone_switch: Arc::new(AtomicI32::new(-1)),
            eal_effects_error: None,
            eal_enabled: Arc::new(AtomicBool::new(false)),
            eal_reverb: false,
            eal_bsp_only: false,
            echo_eal: false,
            steam_eal: false,
            vercidium: false,
            sauerract: false,
            vercidium_eal: false,
            eal_hrtf_enabled: false,
            eal_debug_mode: Arc::new(AtomicU32::new(0)),
            eal_worker_status: None,
            music: None,
            music_retiring: Vec::new(),
            music_level: 0.25,
        }
    }

    /// Fixed-format software mixer used by deterministic demo/movie export.
    /// It deliberately bypasses the physical output device: the caller advances
    /// the source explicitly, so wall-clock render/encode speed cannot affect A/V time.
    pub fn offline() -> (Self, OfflineOutput) {
        Self::offline_at_rate(mix_rate_for_khz(0, false))
    }

    pub fn offline_at_rate(rate: u32) -> (Self, OfflineOutput) {
        Self::offline_tap(rate, false)
    }

    /// AUDIOBENCH: offline mixer whose output skips the signed-16 transfer.
    pub(crate) fn offline_bench_float_at_rate(rate: u32) -> (Self, OfflineOutput) {
        Self::offline_tap(rate, true)
    }

    fn offline_tap(rate: u32, float_output: bool) -> (Self, OfflineOutput) {
        let rate = source::SampleRate::new(rate).unwrap();
        let (mixer, output) = native_mixer::mixer(rate);
        let backend = Self::from_mixer(mixer, rate);
        let output = OfflineOutput::new(MasterTap {
            inner: output,
            overload_samples: Arc::clone(&backend.overload_samples),
            peak_bits: Arc::clone(&backend.peak_bits),
            capture: Vec::with_capacity(4096),
            capture_generation: 0,
            next_left: true,
            bench_capture: None,
            float_output,
        });
        (backend, output)
    }

    /// Build the offline mixer with the audible mix controls of the current backend.
    /// Rebuild the DSP against the same immutable map inputs. Each mixer owns
    /// its own workers, voices and convolution history.
    pub fn offline_like(&self) -> (Self, OfflineOutput) {
        let (mut backend, output) = Self::offline_at_rate(self.output_sample_rate);
        backend.effects_volume = self.effects_volume;
        backend.emote_music_volume = self.emote_music_volume;
        backend.voice_volume = self.voice_volume;
        backend.separation = self.separation;
        backend.jk2_mode = self.jk2_mode;
        backend.music_level = self.music_level;
        backend.rate = 1.0;
        backend.set_underwater(self.underwater_mode, None);
        backend.echo_settings = self.echo_settings;
        backend.ambience.weather = self.ambience.weather;
        backend.echo_ambience_assets = self.echo_ambience_assets.as_ref().map(AssetSearchPath::fork);
        backend.set_steam_audio_binaural_enabled(self.steam_audio_binaural_enabled);
        backend.set_steam_audio_hrtf_interpolation(self.steam_audio_hrtf_interpolation.load(Ordering::Relaxed));
        backend.set_steam_audio_environmental_enabled(self.steam_audio_environmental_enabled);
        backend.set_steam_audio_enabled(self.steam_audio_enabled);
        backend.set_steam_audio_map(self.steam_audio_acoustic_mesh.clone(), self.steam_audio_bake.clone());
        backend.steam_movers = Arc::clone(&self.steam_movers);
        backend.set_eal_debug_mode(self.eal_debug_mode.load(Ordering::Relaxed) as u8);
        backend.set_eal_hrtf_enabled(self.eal_hrtf_enabled);
        backend.set_acoustic_map_routed(
            self.eal_file.clone(), self.eal_map.clone(), self.echo_bsp.clone(),
            AcousticEngines {
                echofield_reverb: self.eal_reverb,
                bsp_only: self.eal_bsp_only,
                echo_eal: self.echo_eal,
                steam_eal: self.steam_eal,
                vercidium: self.vercidium,
                sauerract: self.sauerract,
                vercidium_eal: self.vercidium_eal,
                ..AcousticEngines::default()
            },
        );
        (backend, output)
    }

    pub fn info(&self) -> AudioInfo {
        let environmental_runtime_error = self
            .steam_audio_environmental_runtime
            .as_ref()
            .and_then(SteamAudioEnvironmentalRuntime::error)
            .or_else(|| self.steam_audio_environmental_error.clone());
        AudioInfo {
            channels: self.output_channels,
            sample_rate: self.output_sample_rate,
            sample_format: self.output_sample_format.clone(),
            buffer_size: self.output_buffer_size.clone(),
            active_voices: self.voices.len(),
            max_voices: MAX_VOICES,
            channel_replacements: self.channel_replacements,
            capacity_kicks: self.capacity_kicks,
            last_capacity_kick: self.last_capacity_kick.clone(),
            active_loops: self.loop_voices.len(),
            loop_requests: self.loops.len(),
            overload_samples: self.overload_samples.load(Ordering::Relaxed),
            peak_before_limiter: f32::from_bits(self.peak_bits.load(Ordering::Relaxed)),
            largest_gain_step: self.largest_gain_step,
            steam_audio_enabled: self.steam_audio_enabled,
            steam_audio_scene_triangles: self
                .steam_audio_acoustic_mesh
                .as_ref()
                .map_or(0, |mesh| mesh.triangles.len()),
            steam_audio_bake_ready: self.steam_audio_bake.is_some(),
            steam_audio_probe_count: self
                .steam_audio_bake
                .as_ref()
                .map_or(0, |bake| bake.probe_count),
            steam_audio_bake_bytes: self
                .steam_audio_bake
                .as_ref()
                .map_or(0, |bake| bake.serialized_bytes()),
            steam_audio_bake_cache_hit: self
                .steam_audio_bake
                .as_ref()
                .is_some_and(|bake| bake.cache_hit),
            steam_audio_runtime_validated: self
                .steam_audio_bake
                .as_ref()
                .is_some_and(|bake| bake.runtime_validated),
            steam_audio_binaural_enabled: self.steam_audio_binaural_enabled,
            steam_audio_binaural_active: self.steam_audio_binaural_active(),
            steam_audio_hrtf_voice_count: self.voices.iter().filter(|voice| voice.steam_audio_capable && voice.gains.hrtf().2).count()
                + self.loop_voices.values().filter(|voice| voice.steam_audio_capable && voice.gains.hrtf().2).count(),
            steam_audio_hrtf_error: self.steam_audio_hrtf_error.clone(),
            steam_audio_environmental_enabled: self.steam_audio_environmental_enabled,
            steam_audio_environmental_active: self.steam_audio_environmental_active(),
            steam_audio_environment_voice_count: self.steam_audio_environmental_runtime.as_ref().map_or(0, SteamAudioEnvironmentalRuntime::source_count),
            steam_audio_environment_updates: self.steam_audio_environmental_runtime.as_ref().map_or(0, SteamAudioEnvironmentalRuntime::update_count),
            steam_audio_environment_last_ms: self.steam_audio_environmental_runtime.as_ref().map_or(0.0, SteamAudioEnvironmentalRuntime::last_ms),
            steam_audio_environmental_error: environmental_runtime_error,
            eal_file: self.eal_file.clone(),
            echo_field_selected: self.echo_active,
            echofield_ambience_sources: self.ambience.active(),
            echofield_diagnostics: self.eal_worker_status.as_ref().and_then(|worker| {
                worker.ambience.try_lock().ok()?.diagnostics
            }),
            eal_environment: self.eal_environment.clone(),
            eal_preset_count: self.eal_map.as_ref().map_or(0, |map| map.environments.len()),
            eal_effects_active: self.eal_enabled.load(Ordering::Relaxed) && self.eal_worker_status.as_ref().is_some_and(|status| status.running.load(Ordering::Acquire)),
            eal_effects_error: self.eal_worker_status.as_ref().and_then(|status| {
                status.error().or_else(|| status.vercidium_error.lock().unwrap_or_else(|err| err.into_inner()).clone())
                    .or_else(|| status.sauerract_error.lock().unwrap_or_else(|err| err.into_inner()).clone())
            }).or_else(|| self.eal_effects_error.clone()),
            sauerract_ready: self.sauerract && self.eal_worker_status.as_ref().is_some_and(|status| status.running.load(Ordering::Acquire) && status.sauerract_ready.load(Ordering::Acquire)),
            vercidium_ready: self.vercidium && self.eal_worker_status.as_ref().is_some_and(|status| {
                status.running.load(Ordering::Acquire) && status.vercidium_ready.load(Ordering::Acquire)
            }),
            eal_enabled: self.eal_enabled.load(Ordering::Relaxed),
            eal_debug_mode: self.eal_debug_mode.load(Ordering::Relaxed),
            eal_callback_underfeed_samples: self.eal_worker_status.as_ref().map_or(0, |s| s.callback_underfeed_samples.load(Ordering::Relaxed)),
            eal_callback_dropped_samples: self.eal_worker_status.as_ref().map_or(0, |s| s.callback_dropped_samples.load(Ordering::Relaxed)),
            eal_transport: self.eal_worker_status.as_ref().map_or(0, |s| s.transport.load(Ordering::Relaxed)),
            eal_hrtf_status: self.eal_worker_status.as_ref().map_or(0, |s| s.hrtf_status.load(Ordering::Relaxed)),
            eal_queue_starves: self.eal_worker_status.as_ref().map_or(0, |s| s.queue_starves.load(Ordering::Relaxed)),
            eal_restarts: self.eal_worker_status.as_ref().map_or(0, |s| s.restarts.load(Ordering::Relaxed)),
            eal_multi_processed: self.eal_worker_status.as_ref().map_or(0, |s| s.multi_processed.load(Ordering::Relaxed)),
            eal_buffer_reuse: self.eal_worker_status.as_ref().map_or(0, |s| s.buffer_reuse.load(Ordering::Relaxed)),
            eal_input_edge_max: self.eal_worker_status.as_ref().map_or(0.0, |s| f32::from_bits(s.input_edge_bits.load(Ordering::Relaxed) as u32)),
            eal_output_edge_max: self.eal_worker_status.as_ref().map_or(0.0, |s| f32::from_bits(s.output_edge_bits.load(Ordering::Relaxed) as u32)),
            eal_underruns: self.eal_worker_status.as_ref().map_or(0, |status| status.underruns.load(Ordering::Relaxed)),
            eal_overflows: self.eal_worker_status.as_ref().map_or(0, |status| status.overflows.load(Ordering::Relaxed)),
            eal_max_render_us: self.eal_worker_status.as_ref().map_or(0, |status| status.max_render_us.load(Ordering::Relaxed)),
            eal_sources: self.eal_worker_status.as_ref().map_or(0, |status| status.sources.load(Ordering::Relaxed)),
            eal_rooms: self.eal_worker_status.as_ref().map_or(0, |status| status.rooms.load(Ordering::Relaxed)),
            eal_filtered_sources: self.eal_worker_status.as_ref().map_or(0, |status| status.filtered_sources.load(Ordering::Relaxed)),
            eal_diffracted_sources: self.eal_worker_status.as_ref().map_or(0, |status| status.diffracted_sources.load(Ordering::Relaxed)),
            eal_directional_rooms: self.eal_worker_status.as_ref().map_or(0, |status| status.directional_rooms.load(Ordering::Relaxed)),
            eal_fallback_loops: if self.native_emitter_loops() { self.loop_voices.iter().filter(|(key,v)| **key == v.qpath).count() } else { 0 },
            echofield_reverb: self.eal_reverb,
            eal_output_level: self.eal_worker_status.as_ref()
                .map_or(0.0, |status| f32::from_bits(status.output_level.load(Ordering::Relaxed))),
            eal_hrtf: self.eal_worker_status.as_ref().is_some_and(|status| status.hrtf.load(Ordering::Relaxed)),
            eal_latency_ms: (LATENCY_BLOCKS + crate::eal_native::PREROLL_BLOCKS) as f32 * BLOCK_FRAMES as f32 * 1000.0 / self.output_sample_rate as f32,
        }
    }

    fn steam_audio_binaural_active(&self) -> bool {
        self.steam_audio_enabled && self.steam_audio_binaural_enabled
            && self.steam_audio_signal_runtime.as_ref().is_some_and(|runtime| runtime.hrtf.is_some())
            && self.steam_audio_binaural_switch.load(Ordering::Relaxed)
    }

    fn steam_audio_environmental_active(&self) -> bool {
        self.steam_audio_enabled && self.steam_audio_environmental_enabled
            && self.steam_audio_environmental_runtime.as_ref().is_some_and(SteamAudioEnvironmentalRuntime::ready)
            && self.steam_audio_environmental_switch.load(Ordering::Relaxed)
    }

    pub fn set_steam_audio_enabled(&mut self, enabled: bool) {
        let had_signal_runtime = self.steam_audio_signal_runtime.is_some();
        self.steam_audio_enabled = enabled;
        if !enabled {
            self.steam_audio_acoustic_mesh = None;
            self.steam_audio_bake = None;
            self.steam_audio_environmental_runtime = None;
        }
        self.refresh_steam_audio_signal_runtime();
        self.refresh_steam_audio_environmental_runtime();
        if had_signal_runtime != self.steam_audio_signal_runtime.is_some() {
            self.clear_echofield_ambience();
            self.drop_loop_players_for_steam_rebuild();
        }
    }

    pub fn set_steam_audio_binaural_enabled(&mut self, enabled: bool) {
        self.steam_audio_binaural_enabled = enabled;
        self.refresh_steam_audio_signal_runtime();
    }

    /// Select Steam Audio's HRTF direction interpolation live. Existing voices
    /// read this atomic once per 256-sample DSP block, so no voice/runtime rebuild
    /// is needed and the game/render thread never performs the interpolation work.
    pub fn set_steam_audio_hrtf_interpolation(&mut self, interpolation: u8) {
        self.steam_audio_hrtf_interpolation
            .store(interpolation.min(1), Ordering::Relaxed);
    }

    pub fn set_steam_audio_environmental_enabled(&mut self, enabled: bool) {
        self.steam_audio_environmental_enabled = enabled;
        if !enabled { self.reset_environment_results(); }
        self.refresh_steam_audio_environmental_runtime();
    }

    fn refresh_steam_audio_signal_runtime(&mut self) {
        if !self.steam_audio_enabled {
            self.steam_audio_binaural_switch.store(false, Ordering::Relaxed);
            self.steam_audio_environmental_switch.store(false, Ordering::Relaxed);
            self.steam_audio_signal_runtime = None;
            self.steam_audio_hrtf_error = None;
            return;
        }
        if self.steam_audio_signal_runtime.is_none() {
            let runtime = SteamAudioSignalRuntime::new(self.output_sample_rate);
            self.steam_audio_hrtf_error = runtime.hrtf_error.clone();
            self.steam_audio_signal_runtime = Some(Arc::new(runtime));
        }
        let hrtf_available = self.steam_audio_signal_runtime.as_ref().is_some_and(|runtime| runtime.hrtf.is_some());
        self.steam_audio_binaural_switch.store(self.steam_audio_binaural_enabled && hrtf_available, Ordering::Relaxed);
    }

    fn reset_environment_results(&self) {
        for voice in &self.voices { voice.gains.reset_environment_result(); }
        for voice in self.loop_voices.values() { voice.gains.reset_environment_result(); }
    }

    fn refresh_steam_audio_environmental_runtime(&mut self) {
        if !self.steam_audio_enabled || !self.steam_audio_environmental_enabled {
            self.steam_audio_environmental_switch.store(false, Ordering::Relaxed);
            self.steam_audio_environmental_runtime = None;
            self.steam_audio_environmental_error = None;
            self.reset_environment_results();
            self.stop_steam_audio_room();
            return;
        }
        let Some(mesh) = self.steam_audio_acoustic_mesh.as_ref().cloned() else {
            self.steam_audio_environmental_switch.store(false, Ordering::Relaxed);
            self.steam_audio_environmental_runtime = None;
            self.reset_environment_results();
            self.stop_steam_audio_room();
            return;
        };
        if self.steam_audio_environmental_runtime.is_none() {
            let bake = self.steam_audio_bake.as_ref().filter(|bake| bake.runtime_validated).cloned();
            match SteamAudioEnvironmentalRuntime::try_start(mesh, bake, self.output_sample_rate, self.bench_disable_doppler) {
                Ok(runtime) => {
                    self.steam_audio_environmental_runtime = Some(runtime);
                    self.steam_audio_environmental_error = None;
                }
                Err(error) => self.steam_audio_environmental_error = Some(error),
            }
        }
        let ready = self.steam_audio_environmental_runtime.as_ref().is_some_and(SteamAudioEnvironmentalRuntime::ready);
        self.steam_audio_environmental_switch.store(ready, Ordering::Relaxed);
        self.refresh_steam_audio_room();
    }

    /// Which sounds have reflections of their own:
    /// a sound that has them keeps them while it plays and gives them up only
    /// to one `REFLECT_KEEP` times as loud, never in its first `REFLECT_HOLD`;
    /// priority sounds get them first and keep them; free slots go to the
    /// loudest. Steam Audio sums a slot's passes while nothing moves and
    /// starts anew when it gets another sound, so slots must not flicker.
    fn choose_room_slots(&mut self, sources: &[EnvironmentalSourceFrame], priority: &std::collections::HashSet<u64>) -> Vec<Option<steam_room::RoomSlot>> {
        let count = self.steam_audio_room.as_ref().map_or(0, |room| room.slots as usize);
        self.steam_audio_room_slots.resize(count, None);
        // With the precalculated echo all sounds ring with the room of the listener.
        let echo_baked = self.steam_audio_room.as_ref().is_some_and(|room| room.shared().echo_baked() || room.shared().authored_active());
        let want = if steam_room::reflections() && !echo_baked { count } else { 0 };
        let present: HashMap<u64, (f32, [f32; 3])> = sources.iter()
            .map(|source| (source.id, (source.gains.hrtf().0, source.origin)))
            .collect();
        let slots = &mut self.steam_audio_room_slots;
        for (i, slot) in slots.iter_mut().enumerate() {
            if i >= want || slot.is_some_and(|(id, _)| !present.contains_key(&id)) { *slot = None; }
        }
        let held = |slots: &[Option<(u64, Instant)>], id: u64| slots.iter().flatten().any(|(holder, _)| *holder == id);
        let now = Instant::now();
        // Free slots: priority sounds first, then the loudest.
        let mut order: Vec<(u64, f32, bool)> = present.iter().map(|(id, (gain, _))| (*id, *gain, priority.contains(id))).collect();
        order.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.total_cmp(&a.1)).then(a.0.cmp(&b.0)));
        for (id, gain, first) in &order {
            if !*first && *gain <= 0.0 { break; }
            if held(slots, *id) { continue; }
            let Some(free) = slots.iter().take(want).position(Option::is_none) else { break };
            slots[free] = Some((*id, now));
        }
        // One much louder takes them from the quietest that had them long enough.
        for _ in 0..want {
            let Some(&(loud, loud_gain, _)) = order.iter().find(|(id, _, _)| !held(slots, *id)) else { break };
            let quiet = slots.iter().enumerate().take(want)
                .filter_map(|(i, slot)| slot.map(|(id, since)| (i, id, since)))
                .filter(|(_, id, since)| now.duration_since(*since) >= steam_room::REFLECT_HOLD && !priority.contains(id))
                .min_by(|a, b| present[&a.1].0.total_cmp(&present[&b.1].0));
            let Some((index, quiet_id, _)) = quiet else { break };
            if loud_gain <= steam_room::REFLECT_KEEP * present[&quiet_id].0 { break; }
            slots[index] = Some((loud, now));
        }
        for source in sources {
            let slot = slots.iter().position(|slot| slot.is_some_and(|(id, _)| id == source.id));
            source.gains.room_slot.store(slot.map_or(-1, |i| i as i32), Ordering::Relaxed);
        }
        slots.iter().map(|slot| slot.map(|(id, _)| steam_room::RoomSlot { id, origin: present[&id].1 })).collect()
    }

    /// Each Steam Audio voice measures how fast its distance to the listener
    /// shrinks, from frames at least `DOPPLER_FRAMES` of the mixer apart,
    /// smoothed, and reads its sound 1 + that speed / 343 m/s as fast (0.5 to
    /// 2). A jump of the listener (teleporter, view to another player) is no
    /// speed. Test sources and emote music have none, nor the own player.
    /// `s_doppler`, for every positional sound in every mode. `listener` is
    /// the ears (the camera: the direction to each sound); `motion` is where
    /// the player is. The listener's speed is the player's, so a third-person
    /// camera swinging round or zooming shifts no pitch. A Steam Audio voice
    /// reads its doppler from its gains; every other voice (and its EAL send)
    /// plays faster or slower.
    fn update_doppler(&mut self, listener: [f32; 3], motion: [f32; 3]) {
        const DOPPLER_FRAMES: u64 = 1024;
        const DOPPLER_SMOOTH: f32 = 0.5;
        const LISTENER_JUMP: f32 = 64.0;
        let scale = if self.bench_disable_doppler { 0.0 } else { steam_room::doppler_scale() };
        let jumped = self.steam_doppler_listener.is_some_and(|last| {
            (0..3).map(|i| (last[i] - motion[i]).powi(2)).sum::<f32>() > LISTENER_JUMP * LISTENER_JUMP
        });
        self.steam_doppler_listener = Some(motion);
        let now = self.mixer.frames();
        let rate = self.output_sample_rate.max(1) as f32;
        let game_rate = self.rate;
        let own_entity = self.listener.entity;
        let mut states = std::mem::take(&mut self.steam_doppler);
        let mut seen = std::collections::HashSet::new();
        // The ratio of one voice: 1 with no single place, or when excluded.
        let mut measure = |gains: &Arc<Gains>, excluded: bool| -> f32 {
            let id = Arc::as_ptr(gains) as usize as u64;
            let Some(origin) = gains.environment_source().filter(|_| !excluded && scale > 0.0) else { return 1.0 };
            seen.insert(id);
            let state = states.entry(id).or_insert((origin, motion, now, 1.0));
            if jumped { *state = (origin, motion, now, state.3); return state.3; }
            if now.saturating_sub(state.2) < DOPPLER_FRAMES { return state.3; }
            let seconds = (now - state.2) as f32 / rate;
            let to_source: [f32; 3] = std::array::from_fn(|i| origin[i] - listener[i]);
            let distance = to_source.iter().map(|v| v * v).sum::<f32>().sqrt();
            // Closing speed along the line from the ears to the sound: the
            // player's motion toward it less the sound's motion away.
            let approach = if distance > 1.0 {
                (0..3).map(|i| ((motion[i] - state.1[i]) - (origin[i] - state.0[i])) * to_source[i] / distance).sum::<f32>()
                    / crate::steam_audio::JKA_UNITS_PER_METER / seconds
            } else { 0.0 };
            let full = (1.0 + approach / steam_room::SPEED_OF_SOUND).clamp(0.5, 2.0);
            let target = 1.0 + (full - 1.0) * scale;
            let ratio = state.3 + (target - state.3) * DOPPLER_SMOOTH;
            *state = (origin, motion, now, ratio);
            ratio
        };
        for voice in &mut self.voices {
            // Music and test speakers keep their pitch; the player's own
            // sounds move with him.
            let excluded = voice.request.entity == STEAM_AUDIO_TEST_ENTITY || voice.request.channel == 14
                || voice.request.entity == own_entity;
            let ratio = measure(&voice.gains, excluded);
            if voice.steam_audio_capable {
                voice.gains.doppler.store(ratio.to_bits(), Ordering::Relaxed);
            } else if (voice.doppler - ratio).abs() > 1e-4 {
                voice.doppler = ratio;
                if game_rate > 0.0 {
                    voice.player.set_speed(game_rate * ratio);
                    if let Some(wet) = &voice.wet_player { wet.set_speed(game_rate * ratio); }
                }
            }
        }
        for voice in self.loop_voices.values_mut() {
            let ratio = measure(&voice.gains, false);
            if (voice.doppler - ratio).abs() > 1e-4 {
                voice.doppler = ratio;
                voice.apply_pitch();
            }
        }
        states.retain(|id, _| seen.contains(id));
        self.steam_doppler = states;
    }

    fn stop_steam_audio_room(&mut self) {
        if let Some(player) = self.steam_audio_reverb_player.take() { player.stop(); }
        self.steam_audio_room_link = None;
        self.steam_audio_room_cell.set(None);
        self.steam_audio_room_slots.clear();
        // Voices read the room from the cell every block: nothing to rebuild.
        self.steam_audio_room = None;
    }

    /// The room acoustics run whenever the direct simulation does: the
    /// reflections and paths read their own switches live, the ray count is
    /// the simulator's and restarts it.
    fn refresh_steam_audio_room(&mut self) {
        let wanted = self.steam_audio_enabled && self.steam_audio_environmental_enabled
            && self.steam_audio_acoustic_mesh.is_some()
            && self.steam_audio_signal_runtime.as_ref().is_some_and(|runtime| runtime.hrtf.is_some());
        if !wanted {
            if self.steam_audio_room.is_some() { self.stop_steam_audio_room(); }
            return;
        }
        let bake = self.steam_audio_bake.as_ref().filter(|bake| bake.runtime_validated).cloned();
        if let Some(room) = &self.steam_audio_room {
            if room.rays == steam_room::rays() && room.slots == steam_room::sources() && room.seconds == steam_room::room_seconds() && room.same_bake(&bake) { return; }
            self.stop_steam_audio_room();
        }
        if self.steam_audio_room_error.is_some() { return; }
        let (Some(mesh), Some(runtime)) = (self.steam_audio_acoustic_mesh.clone(), self.steam_audio_signal_runtime.clone()) else { return };
        let Some(hrtf) = runtime.hrtf.as_ref() else { return };
        let room = match SteamRoomRuntime::try_start(mesh, bake, self.output_sample_rate, self.bench_disable_doppler) {
            Ok(room) => room,
            Err(error) => {
                eprintln!("STEAM AUDIO ROOM: {error}");
                self.steam_audio_room_error = Some(error);
                return;
            }
        };
        let link = Arc::new(RoomLink {
            bus: Arc::new(ReverbBus::new()),
            slot_buses: (0..room.slots).map(|_| ReverbBus::new()).collect(),
            clock: self.mixer.clock(),
            listener: Arc::clone(&self.steam_audio_listener),
            shared: room.shared(),
        });
        match SteamReverbSource::try_new(
            Arc::clone(&link),
            &runtime.context,
            &runtime.settings,
            hrtf,
            Arc::clone(&self.steam_audio_binaural_switch),
            Arc::new(AtomicBool::new(false)),
        ) {
            Ok(reverb) => {
                let player = self.mixer.connect_part(reverb, false, native_mixer::MixPart::Wet);
                if self.rate == 0.0 { player.pause(); }
                self.steam_audio_reverb_player = Some(player);
            }
            Err(error) => {
                eprintln!("STEAM AUDIO ROOM: {error}");
                self.steam_audio_room_error = Some(error);
                return;
            }
        }
        self.steam_audio_room = Some(room);
        self.steam_audio_room_cell.set(Some(Arc::clone(&link)));
        self.steam_audio_room_link = Some(link);
    }

    /// A different positional-audio engine: the one-shot voices that keep
    /// playing (looping ones, and `spawnspeaker` speakers) start again on
    /// it, as the level's loops are rebuilt on it. Short one-shots finish where
    /// they started. Call after the new engine is in place.
    pub fn restart_continuing_voices(&mut self) {
        self.reap_finished_voices();
        let (restart, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.voices)
            .into_iter()
            .partition(|voice| !voice.player.empty() && (voice.loop_start.is_some() || voice.request.entity == STEAM_AUDIO_TEST_ENTITY));
        self.voices = keep;
        for voice in restart {
            let Voice { loop_start, player, wet_player, sound, gains, request, volume, .. } = voice;
            self.retire(player, wet_player, &gains);
            self.play_with_loop(request, sound, volume, loop_start);
        }
    }

    fn drop_loop_players_for_steam_rebuild(&mut self) {
        for (_, voice) in std::mem::take(&mut self.loop_voices) { self.retire(voice.player, voice.wet_player, &voice.gains); }
    }

    pub fn set_steam_audio_map(
        &mut self,
        mesh: Option<Arc<AcousticMesh>>,
        bake: Option<Arc<SteamAudioBakeData>>,
    ) {
        let same_scene = match (&self.steam_audio_acoustic_mesh, &mesh) {
            (Some(current), Some(next)) => Arc::ptr_eq(current, next),
            (None, None) => true,
            _ => false,
        };
        if !same_scene {
            self.steam_audio_environmental_switch.store(false, Ordering::Relaxed);
            self.steam_audio_environmental_runtime = None;
            self.reset_environment_results();
            self.stop_steam_audio_room();
            self.steam_audio_room_error = None;
        }
        if self.steam_audio_enabled {
            self.steam_mover_bounds = mesh.as_ref().map(|mesh| mover_bounds(mesh)).unwrap_or_default();
            if !same_scene { self.steam_movers = Arc::from(Vec::new()); }
            self.steam_audio_acoustic_mesh = mesh;
            self.steam_audio_bake = bake;
            if let Some(bake) = &self.steam_audio_bake {
                devprintln!(
                    1,
                    "STEAM AUDIO RUNTIME ASSETS: attached {} probes / {:.2} MiB / {}; audible DSP pending",
                    bake.probe_count,
                    bake.serialized_bytes() as f64 / (1024.0 * 1024.0),
                    if bake.runtime_validated { "validated" } else { "NOT validated" },
                );
            }
        } else {
            self.steam_audio_acoustic_mesh = None;
            self.steam_audio_bake = None;
        }
        self.refresh_steam_audio_environmental_runtime();
    }

    fn submit_environment_frame(&mut self) {
        if !self.steam_audio_environmental_active()
            || self.last_environment_submit.elapsed() < STEAM_AUDIO_DIRECT_MIN_INTERVAL
        {
            return;
        }
        let listener = self.listener;
        let jk2 = self.jk2_mode;
        let mut sources = Vec::with_capacity(self.voices.len() + self.loop_voices.len());
        let mut priority = std::collections::HashSet::new();
        let movers = Arc::clone(&self.steam_movers);
        let bounds = &self.steam_mover_bounds;
        let push = |gains: &Arc<Gains>, channel: i32, sources: &mut Vec<EnvironmentalSourceFrame>| {
            let Some(origin) = gains.environment_source() else { return };
            // The cgame puts the sounds of a door or a lift in its middle,
            // inside its own walls: the simulation takes them out of its bounds
            // toward the listener. Direction and distance fade stay the game's.
            let origin = out_of_brushes(origin, listener.origin, &movers, bounds);
            // The path effect gets the voice without its straight-line fade:
            // the length of the way round the corners is faded instead.
            let distance = (0..3).map(|i| (origin[i] - listener.origin[i]).powi(2)).sum::<f32>().sqrt();
            let fade = gains.ambience_attenuation().map_or_else(
                || steam_room::game_fade(distance, channel, jk2),
                |(full, attenuation)| steam_room::linear_fade(distance, full, attenuation),
            ).max(0.02);
            let level = (gains.hrtf().0 / fade).min(4.0);
            gains.path_level.store(level.to_bits(), Ordering::Relaxed);
            let wet = if gains.room_box.load(Ordering::Relaxed) { steam_room::box_wet(distance) } else { 1.0 };
            gains.room_wet.store(wet.to_bits(), Ordering::Relaxed);
            sources.push(EnvironmentalSourceFrame {
                id: Arc::as_ptr(gains) as usize as u64,
                origin,
                channel,
                gains: Arc::clone(gains),
            });
        };
        for voice in &self.voices {
            if voice.steam_audio_capable {
                push(&voice.gains, voice.request.channel, &mut sources);
                // A test source is like a speaker playing a song: it gets
                // reflections of its own first and never loses them.
                if voice.request.entity == STEAM_AUDIO_TEST_ENTITY || voice.request.channel == 14 { priority.insert(Arc::as_ptr(&voice.gains) as usize as u64); }
            }
        }
        for voice in self.loop_voices.values() {
            if voice.steam_audio_capable { push(&voice.gains, CHAN_AUTO, &mut sources); }
        }
        for gains in self.ambience.steam_gains() { push(gains, CHAN_AUTO, &mut sources); }
        let slots = self.choose_room_slots(&sources, &priority);
        if let Some(room) = &self.steam_audio_room {
            room.submit(RoomFrame {
                authored: self.eal_map.clone().filter(|_| self.steam_eal),
                listener,
                jk2,
                slots,
                movers: Arc::clone(&self.steam_movers),
                sources: sources.iter().map(|source| RoomPathSource {
                    id: source.id,
                    origin: source.origin,
                    channel: source.channel,
                    gains: Arc::clone(&source.gains),
                }).collect(),
            });
        }
        if let Some(runtime) = &self.steam_audio_environmental_runtime {
            runtime.submit(EnvironmentalFrame { authored: self.eal_map.clone().filter(|_| self.steam_eal), listener: self.listener.origin, sources, movers: Arc::clone(&self.steam_movers) });
            self.last_environment_submit = Instant::now();
        }
    }

    /// Reconfigure the authored reverb bus when a map changes. OpenAL is
    /// optional and loaded dynamically. A failure leaves Steam Audio intact.
    pub fn set_eal_map(&mut self, file: Option<String>, map: Option<Arc<EalMap>>) {
        self.set_acoustic_map(file,map,None);
    }
    /// Echofield recordings are read through this reader on the acoustic worker.
    pub fn set_echo_ambience_assets(&mut self, reader: AssetSearchPath) {
        if let Some(status) = &self.eal_worker_status {
            *status.ambience_assets.lock().unwrap_or_else(|error| error.into_inner()) = Some(reader.fork());
        }
        self.echo_ambience_assets = Some(reader);
    }
    /// Attach a level's acoustics with the routing `s_positionalAudio` resolved
    /// for it (see [`PositionalAudio::engines`]).
    pub fn set_acoustic_map_routed(&mut self, file: Option<String>, map: Option<Arc<EalMap>>, echo_bsp: Option<crate::EchoGeometryInput>, engines: AcousticEngines) {
        self.eal_reverb = engines.echofield_reverb;
        self.eal_bsp_only = engines.bsp_only;
        self.echo_eal = engines.echo_eal;
        self.steam_eal = engines.steam_eal;
        self.vercidium = engines.vercidium;
        self.sauerract = engines.sauerract;
        self.vercidium_eal = engines.vercidium_eal;
        let run = self.eal_reverb || self.vercidium || self.sauerract || (self.echo_settings.enhancements && echo_bsp.is_some());
        self.eal_enabled.store(run, Ordering::Release);
        self.set_acoustic_map(file, map, echo_bsp);
    }

    /// OpenAL serves world acoustics or the optional Echofield soundscape.
    fn native_worker_wanted(&self) -> bool {
        self.eal_reverb || self.vercidium || self.sauerract || (self.echo_settings.enhancements && self.echo_bsp.is_some())
    }

    /// Change the OpenAL route live and rebuild its worker when needed.
    pub fn set_acoustic_route(&mut self, engines: AcousticEngines) {
        let vercidium_changed = self.vercidium != engines.vercidium || self.sauerract != engines.sauerract;
        let echo_changed = (self.eal_reverb, self.eal_bsp_only, self.echo_eal) != (engines.echofield_reverb, engines.bsp_only, engines.echo_eal);
        self.eal_reverb = engines.echofield_reverb;
        self.eal_bsp_only = engines.bsp_only;
        self.echo_eal = engines.echo_eal;
        self.steam_eal = engines.steam_eal;
        self.vercidium = engines.vercidium;
        self.sauerract = engines.sauerract;
        self.vercidium_eal = engines.vercidium_eal;
        if let Some(status) = &self.eal_worker_status {
            status.vercidium_eal.store(self.vercidium_eal, Ordering::Relaxed);
        }
        let run = self.native_worker_wanted();
        if vercidium_changed || (echo_changed && self.eal_worker_status.is_some()) {
            self.eal_enabled.store(run, Ordering::Release);
            self.set_acoustic_map(self.eal_file.clone(), self.eal_map.clone(), self.echo_bsp.clone());
        } else {
            self.set_eal_running(run);
        }
    }
    pub fn set_acoustic_map(&mut self,file:Option<String>,map:Option<Arc<EalMap>>,echo_bsp:Option<crate::EchoGeometryInput>){
        self.clear_echofield_ambience();
        // The old wet processor must be removed before replacing its input bus.
        for voice in &mut self.voices {
            if let Some(player) = voice.wet_player.take() { player.stop(); }
            voice.gains.eal_track_position.store(false, Ordering::Release);
            voice.gains.eal_position.store(f64::NAN.to_bits(), Ordering::Release);
            voice.gains.eal_native_mix.store(0.0f32.to_bits(), Ordering::Release);
        }
        for voice in self.loop_voices.values_mut() {
            if let Some(player) = voice.wet_player.take() { player.stop(); }
            voice.gains.eal_track_position.store(true, Ordering::Release);
            voice.gains.eal_native_mix.store(0.0f32.to_bits(), Ordering::Release);
        }
        if let Some(player) = self.eal_wet_player.take() { player.stop(); }
        self.eal_bus = None;
        self.eal_map = map;
        self.echo_bsp = echo_bsp;
        self.echo_active = false;
        self.last_echo_movers = None;
        self.eal_file = file;
        self.eal_environment = None;
        self.eal_environment_id = None;
        self.eal_zone_switch = Arc::new(AtomicI32::new(-1));
        self.eal_effects_error = None;
        self.eal_worker_status = None;
        if self.eal_enabled.load(Ordering::Relaxed) { self.start_eal_bus(); }
    }

    /// Applies to the running audio callback and EAL worker without a map reload.
    pub fn set_eal_debug_mode(&mut self, mode: u8) {
        self.eal_debug_mode.store(u32::from(mode.min(9)), Ordering::Release);
    }

    /// Change OpenAL headphone HRTF without coupling it to Steam Audio.
    /// The listener flag is sent to the EAL worker on the next audio frame.
    pub fn set_eal_hrtf_enabled(&mut self, enabled: bool) {
        self.eal_hrtf_enabled = enabled;
        if let Some(bus) = &self.eal_bus {
            bus.update_listener(self.listener, enabled);
        }
    }

    /// Preserve the transport and source clocks while muted. First activation
    /// attaches continuing sounds at their actual PCM position, including loops.
    pub fn set_eal_enabled(&mut self, enabled: bool) {
        self.eal_reverb = enabled;
        let run = self.native_worker_wanted();
        self.set_eal_running(run);
    }

    fn set_eal_running(&mut self, enabled: bool) {
        self.eal_enabled.store(enabled, Ordering::Release);
        if !enabled {
            self.clear_echofield_ambience();
        }
        if enabled && self.eal_worker_status.as_ref().is_some_and(|status| !status.running.load(Ordering::Acquire)) {
            self.set_acoustic_map(self.eal_file.clone(),self.eal_map.clone(),self.echo_bsp.clone());
            return;
        }
        if enabled && self.eal_bus.is_none() { self.start_eal_bus(); }
        else if enabled { self.reconnect_eal_sends(); }
    }

    fn start_eal_bus(&mut self) {
        if self.eal_bus.is_some() { return; }
        let bsp = self.echo_bsp.clone();
        let offline = self._device.is_none();
        // The soundscape alone, or reverb from the walls: the Echofield worker.
        let authored_map = self.eal_map.clone().filter(|_| self.eal_reverb && !self.eal_bsp_only);
        let authored = authored_map.map(|map| {
            if bsp.is_some() {
                EalWorker::new_authored(self.output_sample_rate, map, bsp.clone(), offline)
            } else {
                EalWorker::new(self.output_sample_rate, map)
            }
        });
        let (using_echo, worker) = if self.sauerract {
            (false, EalWorker::new_sauerract(self.output_sample_rate, bsp, offline))
        } else if !self.eal_reverb && !self.vercidium && !self.sauerract {
            let Some(bsp) = bsp else { return; };
            (false, EalWorker::new_soundscape(self.output_sample_rate, bsp, offline))
        } else if self.vercidium {
            (false, EalWorker::new_vercidium(self.output_sample_rate, bsp, offline, self.eal_map.clone()))
        } else {
            match authored {
                Some(Ok(worker)) => (false, Ok(worker)),
                authored => if let Some(bsp) = bsp {
                    if let Some(Err(error)) = authored { eprintln!("EAL native initialization failed: {error}; trying EchoField"); }
                    (true, EalWorker::new_echo_guided(self.output_sample_rate, bsp, offline,
                        self.eal_map.clone().filter(|_| self.echo_eal)))
                } else if let Some(worker) = authored { (false, worker) } else { return; }
            }
        };
        let name = if self.sauerract { "Sauerract" } else if self.vercidium { "Vercidium 3D" } else if using_echo { "EchoField" } else if !self.eal_reverb { "Echofield Effects" } else { "EAL" };
        match worker {
            Ok(worker) => {
                self.echo_active=using_echo;
                *worker.status.weather.lock().unwrap_or_else(|error| error.into_inner()) = self.ambience.weather;
                *worker.status.echo_settings.lock().unwrap_or_else(|error| error.into_inner()) = self.echo_settings;
                *worker.status.ambience_assets.lock().unwrap_or_else(|error| error.into_inner()) = self.echo_ambience_assets.as_ref().map(AssetSearchPath::fork);
                worker.status.ambience_paused.store(self.rate == 0.0, Ordering::Relaxed);
                worker.status.vercidium_eal.store(self.vercidium_eal, Ordering::Relaxed);
                worker.status.software_underwater.store(self.underwater_mode != 0 && self.ambience.weather.submerged, Ordering::Relaxed);
                self.eal_worker_status = Some(Arc::clone(&worker.status));
                let (bus, wet) = EalBus::new(worker, self.listener, Arc::clone(&self.eal_enabled), Arc::clone(&self.eal_debug_mode), self.output_sample_rate, self._device.is_none());
                bus.update_listener(self.listener, self.eal_hrtf_enabled);
                self.eal_wet_player = Some(self.mixer.connect_part(wet, false, native_mixer::MixPart::Native));
                self.eal_bus = Some(bus);
                self.eal_effects_error = None;
                let requests: Vec<_> = self.loops.iter().filter_map(|r| self.loop_voices.values()
                    .find(|v| v.qpath == r.qpath).map(|v| (r.clone(),Arc::clone(&v.sound)))).collect();
                self.set_all_loops(requests);
                self.reconnect_eal_sends();
                println!("{name}: acoustic worker enabled; {:.1} ms scene latency", self.info().eal_latency_ms);
            },
            Err(err) => {
                self.eal_effects_error = Some(err.clone());
                eprintln!("{name} DSP unavailable: {err}");
            },
        }
    }

    /// One-shot voices currently holding a native EAL source.
    fn eal_oneshot_budget_left(&self) -> bool {
        self.voices.iter().filter(|voice| voice.wet_player.is_some()).count() < EAL_ONESHOT_SOURCES
    }

    fn reconnect_eal_sends(&mut self) {
        for i in 0..self.voices.len() {
            let voice = &self.voices[i];
            if voice.wet_player.is_some() || matches!(voice.request.channel, 8 | 11 | 14) || is_drowning_sound(&voice.request.qpath) ||
                ((matches!(voice.request.origin, SoundOrigin::Local) || voice.request.entity == self.listener.entity)
                    && is_local_water_recording(&voice.request.qpath)) ||
                !(matches!(voice.request.origin, SoundOrigin::Entity(_) | SoundOrigin::Fixed(_)) ||
                    ((self.vercidium || self.sauerract) && voice.gains.eal_local_wet.load(Ordering::Relaxed))) { continue; }
            if !self.eal_oneshot_budget_left() { break; }
            let send = self.eal_send(&voice.request.qpath, Arc::clone(&voice.sound), Arc::clone(&voice.gains), voice.loop_start.is_some(), voice.loop_start.unwrap_or(0), None);
            if let Some(send) = &send { send.set_speed(self.rate.max(0.0) * voice.doppler); }
            self.voices[i].wet_player = send;
        }
        let mut names: Vec<_> = self.loop_voices.keys().cloned().collect();
        names.sort_by_key(|name| name.starts_with(RIVER_LOOP_PREFIX));
        let mut wet_count = self.loop_voices.values().filter(|v| v.wet_player.is_some()).count();
        for name in names {
            let voice = &self.loop_voices[&name];
            if voice.wet_player.is_some() || ((self.vercidium || self.sauerract || self.eal_map.is_some() || self.echo_bsp.is_some()) && name == voice.qpath) { continue; }
            if name.starts_with(RIVER_LOOP_PREFIX) && wet_count >= crate::eal_native::MAX_SOURCES - EAL_ONESHOT_SOURCES { continue; }
            let send = self.eal_send(&voice.qpath, Arc::clone(&voice.sound), Arc::clone(&voice.gains), true, 0, None);
            wet_count += send.is_some() as usize;
            if let Some(send) = &send { send.set_speed(voice.playback_ratio()); }
            self.loop_voices.get_mut(&name).unwrap().wet_player = send;
        }
    }

    pub fn frame(&mut self, listener: Listener, origins: impl Iterator<Item = (u16, [f32; 3])>) {
        self.listener = listener;
        if let Some(bus) = &self.eal_bus { bus.update_listener(listener, self.eal_hrtf_enabled); }
        // This zone query is a small bounded BSP traversal, not a raycast and
        // not an audio-callback operation. Only retain a string when it changes.
        if let Some(map) = self.eal_map.as_ref().filter(|_| !self.vercidium && !self.sauerract) {
            let new_env = map.environment_at_jka(listener.origin)
                .map(|zone| (zone.id, zone.preset.name.as_str()));
            let new_id = new_env.map(|(id, _)| id);
            if new_id != self.eal_environment_id {
                self.eal_environment = new_env.map(|(id, name)| format!("{name} (ID {id})"));
                self.eal_environment_id = new_id;
                self.eal_zone_switch.store(new_id.unwrap_or(-1), Ordering::Relaxed);
            }
        }
        if self.eal_enabled.load(Ordering::Relaxed) && self.eal_bus.is_none()
            && (self.vercidium || self.sauerract || self.eal_map.is_some() || self.echo_bsp.is_some()) && self.eal_effects_error.is_none() {
            self.start_eal_bus();
        }
        self.origins.clear();
        self.origins.extend(origins);
        self.reap_finished_voices();
        for voice in &mut self.voices {
            if let SoundOrigin::Entity(ref mut origin) = voice.request.origin {
                if let Some(current) = self.origins.get(&voice.request.entity) { *origin = *current; }
            }
        }
        self.steam_audio_listener.store(&steam_room::listener_space(&listener));
        // Doppler moves with the player, not the camera (third person).
        let motion = self.origins.get(&listener.entity).copied().unwrap_or(listener.origin);
        if let Some(status) = &self.eal_worker_status {
            *status.listener_motion.lock().unwrap_or_else(|error| error.into_inner()) = Some(motion);
        }
        self.update_doppler(listener.origin, motion);
        self.finish_mix_capture();
        if let Some(room) = &self.steam_audio_room {
            if let Some(capture) = room.shared().finished_capture(self.mixer.frames()) {
                match capture.write_wav() {
                    Ok(()) => println!("s_steamAudioCapture: wrote {}", capture.path.display()),
                    Err(error) => eprintln!("s_steamAudioCapture: {error}"),
                }
            }
        }
        // Direct simulator initialization is asynchronous; this promotes its
        // live switch the first frame after the worker reports ready.
        self.refresh_steam_audio_environmental_runtime();
        self.refresh_voice_gains();
        self.refresh_water_routes();
        self.log_mix_frame();
        latency::report();
        #[cfg(windows)]
        if let Some((times, queued)) = low_latency::take_dry() {
            println!("s_lowLatency: output ran dry {times}x, now keeping {queued:.0} ms queued");
        }
        let mut ambience = std::mem::take(&mut self.ambience);
        ambience.frame(self);
        self.ambience = ambience;
        self.submit_environment_frame();
        self.update_music();
    }

    fn reap_finished_voices(&mut self) {
        self.mixer.reap_retired();
        self.music_mixer.reap_retired();
        for voice in &mut self.voices {
            if voice.player.empty() {
                // Native output is delayed. Let natural one-shots finish and
                // drain their final block rather than cancelling the send.
                if let Some(send) = voice.wet_player.take() { send.detach(); }
            }
        }
        self.voices.retain(|voice| !voice.player.empty());
    }

    /// `S_StartBackgroundTrack`: fade out whatever plays, then play `intro` once
    /// (when given) followed by `looped` forever.
    pub fn start_music(&mut self, intro: Option<Arc<[u8]>>, looped: Arc<[u8]>) -> Result<(), String> {
        let control = MusicControl::new(self.music_level);
        let (first, pending_loop) = match intro {
            Some(intro) => (MusicSource::new(intro, false, Arc::clone(&control))?, Some(looped)),
            None => (MusicSource::new(looped, true, Arc::clone(&control))?, None),
        };
        self.stop_music();
        let player = connect_player(&self.music_mixer, first);
        if self.rate == 0.0 {
            player.pause();
        }
        self.music = Some(MusicVoice { player, control, pending_loop });
        Ok(())
    }

    /// `S_StopBackgroundTrack`.
    pub fn stop_music(&mut self) {
        if let Some(voice) = self.music.take() {
            voice.control.stopping.store(true, Ordering::Relaxed);
            self.music_retiring.push((voice.player, voice.control));
        }
    }

    /// Music level after `s_musicvolume` and the unfocused mute.
    pub fn set_music_level(&mut self, level: f32) {
        self.music_level = level.clamp(0.0, 1.0);
        if let Some(voice) = &self.music {
            voice.control.target.store(self.music_level.to_bits(), Ordering::Relaxed);
        }
    }

    #[cfg(test)]
    pub fn music_playing(&self) -> bool {
        self.music.is_some()
    }

    /// Chain the loop after a finished intro and drop fully faded tracks.
    fn update_music(&mut self) {
        self.music_retiring.retain(|(player, control)| !control.finished.load(Ordering::Relaxed) && !player.empty());
        let Some(voice) = &mut self.music else { return };
        if !voice.control.finished.load(Ordering::Relaxed) {
            return;
        }
        let Some(looped) = voice.pending_loop.take() else {
            self.music = None;
            return;
        };
        let control = MusicControl::new(self.music_level);
        match MusicSource::new(looped, true, Arc::clone(&control)) {
            Ok(source) => {
                let player = connect_player(&self.music_mixer, source);
                if self.rate == 0.0 {
                    player.pause();
                }
                if let Some(voice) = &mut self.music {
                    voice.player = player;
                    voice.control = control;
                }
            }
            Err(error) => {
                eprintln!("AUDIO MUSIC LOOP FAILED: {error}");
                self.music = None;
            }
        }
    }

    pub fn update_variometer(&mut self, sample: Option<variometer::MotionSample>, volume: f32, style: u8) {
        if let Some(sample) = sample.filter(|_| volume > 0.0 && self.rate > 0.0) {
            self.variometer.get_or_insert_with(|| {
                variometer::Variometer::new(&self.mixer, self.output_sample_rate)
            }).update(sample, volume, style);
        } else if let Some(tone) = self.variometer.take() {
            tone.stop();
        }
    }

    /// Map-scoped classifier, called only on the control thread. The client
    /// supplies the existing collision world and authored ocean bounds.
    pub fn set_water_source_query(&mut self, query: Option<Box<dyn FnMut([f32; 3]) -> bool + Send>>) {
        self.source_water_query = query;
        self.last_water_route_frame = None;
    }

    fn source_is_submerged(&mut self, origin: SoundOrigin) -> bool {
        if self.underwater_mode == 0 || self.native_emitter_loops() { return false; }
        match origin {
            SoundOrigin::Local => self.ambience.weather.submerged,
            SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => self.source_water_query.as_mut().is_some_and(|query| query(p)),
        }
    }

    fn refresh_water_routes(&mut self) {
        if self.underwater_mode == 0 { return; }
        let frame = self.mixer.frames();
        if self.last_water_route_frame.is_some_and(|last| frame.saturating_sub(last) < u64::from(self.output_sample_rate) / 20) { return; }
        self.last_water_route_frame = Some(frame);
        // Native acoustic workers return a premixed stream; preserve Phase 1
        // for the entire route instead of mixing differently filtered copies.
        let native = self.native_emitter_loops();
        let local_wet = self.ambience.weather.submerged;
        let query = &mut self.source_water_query;
        for voice in &self.voices {
            if matches!(voice.request.channel, 8 | 11 | 14) { continue; }
            let wet = !native && !is_open_sea_loop(&voice.request.qpath) && match voice.request.water_origin() {
                SoundOrigin::Local => local_wet,
                SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => query.as_mut().is_some_and(|q| q(p)),
            };
            voice.player.set_source_water(wet);
        }
        for voice in self.loop_voices.values() {
            // Merged legacy loops without a unique source retain Phase 1.
            let wet = !native && match voice.water_origin {
                Some(SoundOrigin::Local) => local_wet,
                Some(SoundOrigin::Entity(p) | SoundOrigin::Fixed(p)) => query.as_mut().is_some_and(|q| q(p)),
                None => false,
            };
            voice.player.set_source_water(wet);
        }
    }

    /// The two gameplay buses share the same mixer clock; music is dry.
    /// Atomic targets update the audio-thread DSP without reallocating voices.
    pub fn set_underwater(&mut self, mode: u8, depth_metres: Option<f32>) {
        let listener_submerged = depth_metres.is_some();
        if self.ambience.weather.submerged != listener_submerged {
            self.ambience.weather.submerged = listener_submerged;
            self.publish_echofield_weather();
        }
        let next = if mode != 0 { 2 } else { 0 };
        let encoded = underwater::encode_depth(if next != 0 { depth_metres } else { None });
        let water = if next == 0 { 0 } else if listener_submerged { underwater::MILD_WATER } else { underwater::encode_depth(Some(0.0)) };
        if self.submerged_source_control.load(Ordering::Relaxed) != water {
            self.submerged_source_control.store(water, Ordering::Relaxed);
        }
        if self.underwater_control.load(Ordering::Relaxed) != encoded {
            self.underwater_control.store(encoded, Ordering::Relaxed);
        }
        if self.underwater_mode != next {
            self.underwater_mode = next;
            self.last_water_route_frame = None;
            if next == 0 {
                for voice in &self.voices { voice.player.set_source_water(false); }
                for voice in self.loop_voices.values() { voice.player.set_source_water(false); }
            }
        }
        if let Some(status) = &self.eal_worker_status {
            status.software_underwater.store(next != 0 && listener_submerged, Ordering::Relaxed);
        }
    }

    pub fn set_echofield_weather(&mut self, hour: f32, rains: bool, storm: bool, wind: f32, temperature: f32) {
        let weather = jka_echofield::soundscape::Weather {
            hour, raining: rains, storm, wind_metres_per_second: wind, temperature,
            submerged: self.ambience.weather.submerged,
        };
        if self.ambience.weather != weather {
            self.ambience.weather = weather;
            self.publish_echofield_weather();
        }
    }

    pub fn set_echofield_settings(&mut self, settings: crate::EchoSettings) {
        // Doppler is `s_doppler`'s, for every mode (`update_doppler`): the
        // worker does not work out one of its own.
        let settings = crate::EchoSettings { doppler: false, ..settings };
        if self.echo_settings == settings { return; }
        self.echo_settings = settings;
        if !settings.enhancements {
            self.clear_echofield_ambience();
        }
        if let Some(status) = &self.eal_worker_status {
            *status.echo_settings.lock().unwrap_or_else(|error| error.into_inner()) = settings;
        }
        // The soundscape add-on may be all that keeps the worker running.
        let run = self.native_worker_wanted();
        if run != self.eal_enabled.load(Ordering::Relaxed) { self.set_eal_running(run); }
    }

    fn publish_echofield_weather(&self) {
        if let Some(status) = &self.eal_worker_status {
            *status.weather.lock().unwrap_or_else(|error| error.into_inner()) = self.ambience.weather;
        }
    }

    pub fn set_echofield_movers(&mut self, movers: impl Iterator<Item = crate::EchoMover>) {
        let movers: Vec<crate::EchoMover> = movers.collect();
        if self.steam_audio_enabled {
            let steam: Vec<crate::steam_audio::SteamMover> = movers.iter().map(|mover| crate::steam_audio::SteamMover {
                model: mover.model as u32,
                origin: mover.origin,
                axis: mover.axis,
            }).collect();
            if steam[..] != self.steam_movers[..] { self.steam_movers = steam.into(); }
        }
        if !self.eal_enabled.load(Ordering::Relaxed) || self.echo_bsp.is_none() {
            return;
        }
        let Some(status) = &self.eal_worker_status else { return; };
        let now = Instant::now();
        if self._device.is_some() && self.last_echo_movers.is_some_and(|last| {
            now.saturating_duration_since(last) < Duration::from_millis(50)
        }) {
            return;
        }
        if let Ok(mut pending) = status.movers.try_lock() {
            if pending.as_ref() != movers.as_slice() { *pending = movers.into(); }
            self.last_echo_movers = Some(now);
        }
    }

    pub fn set_echofield_river_contacts(&self, origins: impl Iterator<Item = [f32; 3]>) {
        if self._device.is_none() || !self.eal_enabled.load(Ordering::Relaxed)
            || !self.echo_settings.enhancements
        {
            return;
        }
        let Some(status) = &self.eal_worker_status else { return; };
        if let Ok(mut contacts) = status.river_contacts.try_lock() {
            *contacts = Some((Instant::now(), origins.take(32)
                .map(jka_echofield::world::Contact::river).collect()));
        }
    }

    fn clear_echofield_ambience(&mut self) {
        let mut ambience = std::mem::take(&mut self.ambience);
        ambience.clear(self);
        self.ambience = ambience;
    }

    /// Select the reference mix semantics explicitly; do not infer game
    /// identity from a sound path, channel number, or the audio device.
    pub fn set_jk2_mode(&mut self, jk2: bool) {
        if self.jk2_mode != jk2 {
            self.jk2_mode = jk2;
            self.refresh_voice_gains();
        }
    }

    pub fn set_mix(&mut self, effects_volume: f32, voice_volume: f32, separation: f32) {
        self.effects_volume = effects_volume.clamp(0.0, 1.0);
        self.voice_volume = voice_volume.clamp(0.0, 1.0);
        self.separation = separation.clamp(0.0, 1.0);
        self.refresh_voice_gains();
    }

    pub fn set_emote_music_volume(&mut self, level: f32) {
        self.emote_music_volume = if level.is_finite() { level.clamp(0., 1.) } else { 0.5 };
        self.refresh_voice_gains();
    }

    fn refresh_voice_gains(&mut self) {
        let listener = self.listener;
        let effects = self.effects_volume;
        let voice = self.voice_volume;
        let separation = self.separation;
        let jk2 = self.jk2_mode;
        for item in &self.voices {
            let bus = if item.request.channel == 14 { self.emote_music_volume } else { effects };
            let mut spatial = sound_spatialization_mode(&item.request, listener, bus, voice, separation, jk2);
            spatial.stereo = spatial.stereo.map(|gain| gain * item.volume);
            spatial.mono *= item.volume;
            let is_box = item.request.entity == STEAM_AUDIO_TEST_ENTITY && !steam_room::neutral_comparison();
            item.gains.room_box.store(is_box, Ordering::Relaxed);
            if is_box {
                let scale = self.steam_box_scale(&item.request);
                spatial.stereo = spatial.stereo.map(|gain| gain * scale);
                spatial.mono *= scale;
            }
            for (previous, next) in item.gains.get().into_iter().zip(spatial.stereo) {
                self.largest_gain_step = self.largest_gain_step.max((previous - next).abs());
            }
            item.gains.set(spatial.stereo);
            if item.player.is_legacy() {
                set_legacy_oneshot_gain(&item.gains, &item.request, listener, effects, voice, separation, jk2, item.volume);
            }
            item.gains.set_hrtf(spatial.mono, spatial.direction, spatial.hrtf_spatializable);
            let environment_origin = match item.request.origin {
                SoundOrigin::Entity(origin) | SoundOrigin::Fixed(origin) => Some(origin),
                _ => None,
            };
            item.gains.set_environment_source(
                environment_origin.unwrap_or([0.0; 3]),
                environment_origin.is_some(),
            );
            item.gains.echo_max_distance.store(echo_max_distance(item.request.channel, jk2).to_bits(), Ordering::Relaxed);
        }
        self.refresh_loop_gains();
    }

    /// OpenJK S_AddLoopSounds: spatialize every loop request as CHAN_AUTO
    /// with full master volume, sum per sfx, clamp to SOUND_MAXVOL, then the
    /// paint pass applies s_volume. The listener-owned 0.75 scale of
    /// S_StartSound does not apply to loops.
    ///
    /// OpenJK intentionally merges every emitter using the same looping sfx
    /// into one channel. HRTF therefore cannot retain N independent directions
    /// without changing JKA channel semantics. For an all-positional merged
    /// loop we use a level-weighted mean direction; mixed head-locked + world
    /// emitters stay on the exact legacy stereo path.
    fn refresh_loop_gains(&mut self) {
        #[derive(Default)]
        struct LoopTotal {
            stereo: [f32; 2],
            legacy_channel: [u32; 2],
            mono: f32,
            direction_sum: [f32; 3],
            has_spatial: bool,
            has_nonspatial: bool,
            spatial_count: usize,
            environment_origin: Option<[f32; 3]>,
            source_origin: Option<[f32; 3]>,
            water_origin: Option<SoundOrigin>,
            emitter_count: usize,
            pitch: Option<f32>,
        }

        // Per-emitter loop voices (EAL routes or Steam Audio) keep OpenJK's
        // per-asset level cap.
        let split = self.per_emitter_loops();
        let mut asset_totals: HashMap<&str,[f32;2]> = HashMap::new();
        let mut asset_paint: HashMap<&str,[u32;2]> = HashMap::new();
        let mut totals: HashMap<String, LoopTotal> = HashMap::with_capacity(self.loop_voices.len());
        for request in &self.loops {
            let spatial = match request.origin {
                SoundOrigin::Local => Spatialization {
                    // Preserve the old call to spatialize(listener.origin): at
                    // distance zero dot=0, so each ear gets s_separation.
                    stereo: [if self.jk2_mode { 0.5 } else { self.separation }; 2],
                    mono: if self.jk2_mode { 0.5 } else { self.separation },
                    direction: [0.0, 0.0, -1.0],
                    hrtf_spatializable: false,
                },
                SoundOrigin::Entity(origin) | SoundOrigin::Fixed(origin) => {
                    spatialize_detail_mode(origin, self.listener, CHAN_AUTO, self.separation, self.jk2_mode)
                }
            };
            if split && !request.is_river() {
                let asset=asset_totals.entry(&request.qpath).or_default();
                for i in 0..2 { asset[i] += spatial.stereo[i]*request.volume; }
            }
            let key = self.loop_key(request);
            if (request.is_river() || request.pitch.is_some()) && !self.loop_voices.contains_key(&key) { continue; }
            let key = if self.loop_voices.contains_key(&key) { key } else { request.qpath.clone() };
            let total = totals.entry(key).or_default();
            total.pitch = request.pitch;
            total.emitter_count += 1;
            total.water_origin = (total.emitter_count == 1).then_some(request.water_origin());
            total.source_origin = Some(match request.origin { SoundOrigin::Local => self.listener.origin, SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => p });
            total.stereo[0] += spatial.stereo[0] * request.volume;
            total.stereo[1] += spatial.stereo[1] * request.volume;
            // Ordinary JK2MV loop emitters use 240; its distinct ambient
            // sphere (180) is not represented in the current LoopRequest.
            let full = if self.jk2_mode { 240.0 } else { 255.0 };
            for i in 0..2 {
                let channel = (spatial.stereo[i] * request.volume * full).clamp(0.0, 255.0) as u32;
                total.legacy_channel[i] = total.legacy_channel[i].saturating_add(channel);
                if split && !request.is_river() {
                    let asset = asset_paint.entry(&request.qpath).or_default();
                    asset[i] = asset[i].saturating_add(channel);
                }
            }
            total.mono += spatial.mono * request.volume;
            if spatial.hrtf_spatializable {
                total.has_spatial = true;
                total.spatial_count += 1;
                if total.spatial_count == 1 {
                    total.environment_origin = match request.origin {
                        SoundOrigin::Entity(origin) | SoundOrigin::Fixed(origin) => Some(origin),
                        SoundOrigin::Local => None,
                    };
                }
                for (sum, component) in total.direction_sum.iter_mut().zip(spatial.direction) {
                    *sum += component * spatial.mono;
                }
            } else {
                total.has_nonspatial = true;
            }
        }
        for (qpath, voice) in &mut self.loop_voices {
            let total = totals.get(qpath);
            voice.water_origin = total.and_then(|t| t.water_origin);
            let pitch = total.and_then(|t| t.pitch).filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.5, 2.0);
            if (voice.pitch - pitch).abs() > 1e-4 {
                voice.pitch = pitch;
                voice.apply_pitch();
            }
            let stereo = total.map_or([0.0; 2], |total| total.stereo);
            // Retain the legacy per-asset cap even when its emitters have
            // independent EAL routes. Splitting 100 identical torches must
            // not turn one clamped loop into 100 full-volume loops.
            let scale = if qpath.starts_with(RIVER_LOOP_PREFIX) { [1.;2] } else {
                asset_totals.get(voice.qpath.as_str()).map_or([1.;2],|sum|sum.map(|v|if v>1. {1./v} else {1.}))
            };
            let next = std::array::from_fn(|i|(stereo[i]*scale[i]).min(1.) * self.effects_volume);
            for (previous, next) in voice.gains.get().into_iter().zip(next) {
                self.largest_gain_step = self.largest_gain_step.max((previous - next).abs());
            }
            voice.gains.set(next);
            if voice.player.is_legacy() {
                let channel = total.map_or([0; 2], |t| std::array::from_fn(|i| {
                    let sum = asset_paint.get(voice.qpath.as_str()).map_or(0, |v| v[i]);
                    if sum > 255 { (u64::from(t.legacy_channel[i]) * 255 / u64::from(sum)) as u32 }
                    else { t.legacy_channel[i].min(255) }
                }));
                voice.gains.set_legacy_paint(channel, self.effects_volume);
            }

            let (mono, direction, spatializable) = if let Some(total) = total {
                let length = total.direction_sum.iter().map(|v| v * v).sum::<f32>().sqrt();
                // Match the level of the already-merged/clamped legacy stereo
                // channel. Summing pre-pan mono gains here can make a merged
                // Steam Audio loop substantially louder than JKA.
                let hrtf_level = stereo_rms_gain(next);
                if total.has_spatial && !total.has_nonspatial && length > 0.0001 {
                    (
                        hrtf_level,
                        total.direction_sum.map(|component| component / length),
                        true,
                    )
                } else {
                    (hrtf_level, [0.0, 0.0, -1.0], false)
                }
            } else {
                (0.0, [0.0, 0.0, -1.0], false)
            };
            voice.gains.set_hrtf(mono, direction, spatializable);
            // OpenJK merges all emitters of one looping sfx into one channel.
            // A single direct ray only has a well-defined source position when
            // exactly one positional emitter contributes to that merged loop.
            let environment_origin = total.and_then(|total| {
                (total.spatial_count == 1 && !total.has_nonspatial)
                    .then_some(total.environment_origin)
                    .flatten()
            });
            let environment_origin = if *qpath != voice.qpath { total.and_then(|t| t.source_origin) } else { environment_origin };
            voice.gains.set_environment_source(
                environment_origin.unwrap_or([0.0; 3]),
                environment_origin.is_some(),
            );
            voice.gains.echo_max_distance.store(echo_max_distance(CHAN_AUTO, self.jk2_mode).to_bits(), Ordering::Relaxed);
        }
    }

    /// Replace this frame's loop set (CGame's S_ClearLoopingSounds followed by
    /// its S_AddLoopingSound calls). Each request carries its registered sfx.
    fn loop_key(&self, request: &LoopRequest) -> String {
        if request.is_river() { format!("{RIVER_LOOP_PREFIX}{}\u{1f}{:016x}",request.qpath,request.emitter) }
        else if request.pitch.is_some() || self.per_emitter_loops() { format!("{}\u{1f}{:016x}",request.qpath,request.emitter) }
        else { request.qpath.clone() }
    }

    /// Native EAL routes need one voice per emitter, and so does Steam Audio:
    /// a merged loop has no single place to be hidden from or to come round
    /// a corner from.
    fn per_emitter_loops(&self) -> bool {
        self.native_emitter_loops()
            || (self.steam_audio_enabled && self.steam_audio_signal_runtime.is_some())
    }

    fn native_emitter_loops(&self) -> bool {
        self.eal_enabled.load(Ordering::Relaxed) && self.eal_bus.is_some()
            && (self.vercidium || self.sauerract || (self.eal_reverb && (self.eal_map.is_some() || self.echo_bsp.is_some())))
    }

    pub fn set_loops(&mut self, mut requests: Vec<(LoopRequest, Arc<RegisteredSound>)>) {
        requests.extend(self.river_loops.iter().cloned());
        self.set_all_loops(requests);
    }

    /// River controls arrive at 10 Hz independently of CGame's frame loops.
    pub fn set_river_loops(&mut self, requests: Vec<(LoopRequest, Arc<RegisteredSound>)>) {
        if requests.is_empty() && self.river_loops.is_empty() { return; }
        let requests: Vec<_> = requests.into_iter().filter(|(r,_)| r.is_river()).take(MAX_RIVER_LOOP_VOICES).collect();
        // Per-frame envelope changes need no player-set rebuild. Keep the
        // persisted requests current so CGame's next loop submission uses them.
        let same_voices = requests.len() == self.river_loops.len() && requests.iter().all(|(r, sound)| {
            self.river_loops.iter().any(|(old, old_sound)| {
                old.emitter == r.emitter && old.qpath == r.qpath && Arc::ptr_eq(sound, old_sound)
            }) && self.loop_voices.contains_key(&self.loop_key(r))
        });
        if same_voices {
            for (request, _) in &requests {
                if let Some(current) = self.loops.iter_mut().find(|r| r.is_river() && r.emitter == request.emitter && r.qpath == request.qpath) {
                    current.origin = request.origin;
                    current.volume = request.volume;
                }
            }
            self.river_loops = requests;
            self.refresh_loop_gains();
            return;
        }
        self.river_loops = requests;
        let legacy = self.loops.iter().filter(|r| !r.is_river()).filter_map(|r| {
            self.loop_voices.get(&self.loop_key(r)).or_else(|| self.loop_voices.get(&r.qpath))
                .map(|v| (r.clone(), Arc::clone(&v.sound)))
        }).collect();
        self.set_loops(legacy);
    }

    fn set_all_loops(&mut self, mut requests: Vec<(LoopRequest, Arc<RegisteredSound>)>) {
        self.loops.clear();
        let phases: HashMap<String, usize> = self.loop_voices.iter().filter(|(key, _)| !key.starts_with(RIVER_LOOP_PREFIX)).filter_map(|(_, v)| {
            let p = f64::from_bits(v.gains.eal_position.load(Ordering::Acquire));
            p.is_finite().then(|| (v.qpath.clone(),p.max(0.0) as usize))
        }).collect();
        let split = self.native_emitter_loops();
        let native_limit = crate::eal_native::MAX_SOURCES - EAL_ONESHOT_SOURCES;
        let per_emitter = self.per_emitter_loops();
        // Without EAL, Steam Audio's own emitters: the nearest, leaving room in
        // the loop pool for the merged overflow.
        let emitter_limit = if split { native_limit } else { STEAM_AUDIO_LOOP_EMITTERS };
        if per_emitter {
            let distance = |r:&LoopRequest| match r.origin {
                SoundOrigin::Local => 0.0,
                SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => p.iter().zip(self.listener.origin).map(|(a,b)|(a-b).powi(2)).sum::<f32>(),
            };
            requests.sort_by(|(a,_),(b,_)|a.is_river().cmp(&b.is_river()).then(distance(a).total_cmp(&distance(b))).then(a.emitter.cmp(&b.emitter)).then(a.qpath.cmp(&b.qpath)));
        }
        let mut selected = std::collections::HashSet::new();
        let mut wanted: HashMap<String, (String, Arc<RegisteredSound>, u64, bool)> = HashMap::new();
        for (request, sound) in requests {
            let mut key = self.loop_key(&request);
            if per_emitter && !selected.contains(&key) {
                if selected.len() < emitter_limit { selected.insert(key.clone()); }
                else if !request.is_river() && request.pitch.is_none() { key=request.qpath.clone(); }
            }
            // Legacy overflow merges by asset; river overflow stays spatial
            // and dry instead of collapsing different river regions.
            wanted.entry(key).or_insert((request.qpath.clone(),sound,request.emitter,request.pitch.is_some()));
            self.loops.push(request);
        }
        let stale: Vec<String> = self
            .loop_voices
            .keys()
            .filter(|qpath| !wanted.contains_key(*qpath))
            .cloned()
            .collect();
        for qpath in stale {
            if let Some(voice) = self.loop_voices.remove(&qpath) {
                self.retire(voice.player, voice.wet_player, &voice.gains);
            }
        }
        // Release river routes before admitting new legacy emitters. The river
        // players keep their independent dry spatial path and PCM clock.
        if split {
            for (key, voice) in &mut self.loop_voices {
                if key.starts_with(RIVER_LOOP_PREFIX) && !selected.contains(key) {
                    if let Some(wet) = voice.wet_player.take() { wet.stop(); }
                    voice.gains.eal_native_mix.store(0.0f32.to_bits(), Ordering::Release);
                }
            }
        }
        // HashMap iteration must not let river routes enter the native queue
        // ahead of legacy loops when both are created in the same frame.
        let mut wanted: Vec<_> = wanted.into_iter().collect();
        wanted.sort_by(|(a, _), (b, _)| {
            a.starts_with(RIVER_LOOP_PREFIX).cmp(&b.starts_with(RIVER_LOOP_PREFIX)).then(a.cmp(b))
        });
        let mixed_frames = self.mixer.frames();
        for (key, (qpath, sound, emitter, variable_pitch)) in wanted {
            let river = key.starts_with(RIVER_LOOP_PREFIX);
            let native = split && selected.contains(&key);
            if self.loop_voices.get(&key).is_some_and(|v| !v.player.empty()) { continue; }
            if let Some(old) = self.loop_voices.remove(&key) { self.retire(old.player, old.wet_player, &old.gains); }
            let count = self.loop_voices.iter().filter(|(k,v)| {
                if river { k.starts_with(RIVER_LOOP_PREFIX) }
                else { !k.starts_with(RIVER_LOOP_PREFIX) && (split && **k != v.qpath) == native }
            }).count();
            if count >= if river { MAX_RIVER_LOOP_VOICES } else if native { native_limit } else { MAX_LOOP_VOICES } { continue; }
            let clock = (u128::from(mixed_frames) * u128::from(sound.sample_rate.get()) / u128::from(self.output_sample_rate)) as usize;
            let phase = if river {
                // Stable decorrelated phase for a spatial region; all acoustic
                // backends receive exactly the same PCM start position.
                clock.wrapping_add((emitter as usize) % sound.samples.len().max(1))
            } else { phases.get(&qpath).copied().unwrap_or(clock) };
            let gains = Arc::new(Gains::new([0.0; 2]));
            gains.echo_max_distance.store(echo_max_distance(CHAN_AUTO,self.jk2_mode).to_bits(),Ordering::Relaxed);
            gains.eal_track_position.store(true, Ordering::Release);
            if let Some(request) = self.loops.iter().find(|r| self.loop_key(r) == key) {
                let origin = match request.origin { SoundOrigin::Local => self.listener.origin, SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => p };
                gains.set_environment_source(origin,true);
            }
            let wet_player = if split && !native { None } else {
                self.eal_send(&qpath, Arc::clone(&sound), Arc::clone(&gains), true, 0, Some(phase))
            };
            let retained_sound = Arc::clone(&sound);
            let legacy = sound.legacy_asset && !river && !variable_pitch;
            let fallback = || if legacy {
                self.mixer.connect(LegacySource::new(Arc::clone(&sound), Arc::clone(&gains), &self.mixer, self.output_sample_rate, true), true)
            } else { connect_player(&self.mixer, StereoSource::looping(Arc::clone(&sound), Arc::clone(&gains), phase)) };
            let (player, steam_audio_capable) = if self.steam_audio_enabled {
                if let Some(runtime) = self.steam_audio_signal_runtime.clone() {
                    match SteamAudioSource::looping(
                        Arc::clone(&sound),
                        Arc::clone(&gains),
                        runtime,
                        Arc::clone(&self.steam_audio_binaural_switch),
                        Arc::clone(&self.steam_audio_hrtf_interpolation),
                        Arc::clone(&self.steam_audio_environmental_switch),
                        source::SampleRate::new(self.output_sample_rate).expect("audio sample rate is non-zero"),
                        phase,
                    ) {
                        Ok(mut source) => {
                            if legacy && !steam_room::doppler() { source.use_legacy_pcm(&self.mixer); }
                            source.attach_room(Arc::clone(&self.steam_audio_room_cell));
                            (self.mixer.connect(source, legacy), true)
                        },
                        Err(error) => {
                            eprintln!("STEAM AUDIO LOOP FALLBACK: {error}");
                            (fallback(), false)
                        }
                    }
                } else {
                    (fallback(), false)
                }
            } else {
                (fallback(), false)
            };
            if self.rate == 0.0 { player.pause(); }
            let origin = {
                let mut origins = self.loops.iter().filter(|r| self.loop_key(r) == key).map(LoopRequest::water_origin);
                origins.next().filter(|_| origins.next().is_none())
            };
            if let Some(origin) = origin { player.set_source_water(self.source_is_submerged(origin)); }
            self.loop_voices.insert(key, LoopVoice { water_origin: origin, pitch: 1.0, qpath: qpath.clone(), player, wet_player, sound: retained_sound, gains, steam_audio_capable, doppler: 1.0 });
        }
        if split && !self.river_loops.is_empty() {
            for key in selected.iter().filter(|key| key.starts_with(RIVER_LOOP_PREFIX)) {
                let Some(v) = self.loop_voices.get(key) else { continue; };
                if v.wet_player.is_some() { continue; }
                let send = self.eal_send(&v.qpath, Arc::clone(&v.sound), Arc::clone(&v.gains), true, 0, None);
                self.loop_voices.get_mut(key).unwrap().wet_player = send;
            }
        }
        self.refresh_loop_gains();
    }

    /// Reference channel replacement is a hard stop for legacy voices.
    /// Optional acoustic/modern voices keep their existing short release.
    fn retire(&self, player: Player, wet: Option<EalVoiceHandle>, gains: &Gains) {
        if self.rate == 0.0 || player.is_legacy() {
            gains.stopping.store(true, Ordering::Release);
            player.stop();
            if let Some(wet) = wet { wet.stop(); }
        } else {
            gains.stopping.store(true, Ordering::Relaxed);
            if let Some(wet) = wet { wet.detach(); }
            player.detach(); // the source ends itself after the fade
        }
    }

    pub fn set_rate(&mut self, rate: f32) {
        let was_paused = self.rate == 0.0;
        self.rate = rate;
        let paused = rate == 0.0;
        if paused != was_paused {
            self.ambience.set_paused(paused);
            if let Some(status) = &self.eal_worker_status {
                status.ambience_paused.store(paused, Ordering::Relaxed);
                status.ambience.lock().unwrap_or_else(|error| error.into_inner()).triggered.clear();
            }
        }
        if rate == 0.0 {
            if let Some(tone) = self.variometer.take() { tone.stop(); }
        }
        for voice in &self.voices {
            if rate == 0.0 { voice.player.pause(); }
            else { voice.player.set_speed(rate * voice.doppler); voice.player.play(); }
            if let Some(wet) = &voice.wet_player {
                if rate == 0.0 { wet.pause(); } else { wet.set_speed(rate * voice.doppler); wet.play(); }
            }
        }
        // OpenJK loops follow the shared paint clock. Their pitch depends on
        // physical motion when Echofield is active, independent of demo rate.
        for voice in self.loop_voices.values() {
            if rate == 0.0 { voice.player.pause(); } else { voice.apply_pitch(); voice.player.play(); }
            if let Some(wet) = &voice.wet_player {
                if rate == 0.0 { wet.pause(); } else { wet.set_speed(voice.playback_ratio()); wet.play(); }
            }
        }
        if let Some(music) = &self.music {
            if rate == 0.0 { music.player.pause(); } else { music.player.play(); }
        }
        if let Some(reverb) = &self.steam_audio_reverb_player {
            if rate == 0.0 { reverb.pause(); } else { reverb.play(); }
        }
    }

    /// Current presentation rate. `snd_restart` uses this to rebuild the
    /// physical backend without unpausing or changing demo playback speed.
    pub fn rate(&self) -> f32 { self.rate }

    pub fn play(&mut self, request: SoundRequest, sound: Arc<RegisteredSound>) {
        self.play_scaled(request, sound, 1.0);
    }

    fn play_scaled(&mut self, request: SoundRequest, sound: Arc<RegisteredSound>, volume: f32) {
        self.play_with_loop(request, sound, volume, None);
    }
    pub fn play_emote(&mut self, request: SoundRequest, sound: Arc<RegisteredSound>, loop_start_sample: Option<u64>) {
        let start = loop_start_sample.and_then(|sample| usize::try_from(sample).ok()).filter(|&sample| sample < sound.samples.len());
        self.play_with_loop(request, sound, 1.0, start);
    }
    fn play_with_loop(&mut self, mut request: SoundRequest, sound: Arc<RegisteredSound>, volume: f32, loop_start: Option<usize>) {
        self.reap_finished_voices();
        let legacy = sound.legacy_asset && loop_start.is_none() && request.channel != 14
            && !request.qpath.starts_with("emotes/");
        // Silence to skip: in mixer frames, and in the sound's own.
        let cutoff = trim_silence();
        let (trim, trim_source) = if legacy && cutoff > 0 {
            let pcm = sound.prepare_legacy_pcm(self.output_sample_rate);
            if pcm.lead == 0 || pcm.lead as u64 * 1000 > u64::from(cutoff) * u64::from(pcm.rate) { (0, 0) }
            else { (pcm.lead, pcm.source_index(pcm.lead, sound.samples.len())) }
        } else { (0, 0) };
        if latency::enabled() { latency::begin_play(&request.qpath, request.entity, &sound.samples, sound.sample_rate.get(), trim_source); }
        // JK2MV's default software path replaces only the same channel.
        // TaystJK additionally merges the three voice variants and exempts
        // CHAN_LESS_ATTEN from replacement; preserve that JKA distinction.
        // Test sources (speakers) never replace each other.
        if request.channel != CHAN_AUTO && (self.jk2_mode || request.channel != 10) && request.entity != STEAM_AUDIO_TEST_ENTITY {
            // The common case replaces one voice. Remove it in place instead
            // of allocating two vectors and rebuilding the whole pool.
            while let Some(index) = self.voices.iter().position(|voice| {
                voice.request.entity == request.entity
                    && channels_stomp_mode(voice.request.channel, request.channel, self.jk2_mode)
            }) {
                let voice = self.voices.remove(index);
                self.channel_replacements += 1;
                self.retire(voice.player, voice.wet_player, &voice.gains);
            }
        }
        if self.voices.len() >= MAX_VOICES {
            // JK2MV/TaystJK software S_PickChannel: the oldest channel dies,
            // except that a non-listener sound skips the listener's own
            // channels. The reference never drops the incoming sound: if no
            // eligible channel exists it still kicks a slot. Loops have their
            // own pool here, matching TaystJK's `ch->loopSound` skip.
            let victim = pick_capacity_victim(&self.voices, &request, self.listener.entity);
            let voice = self.voices.remove(victim);
            self.capacity_kicks += 1;
            self.last_capacity_kick = Some(format!("{} replaced {}", request.qpath, voice.request.qpath));
            self.retire(voice.player, voice.wet_player, &voice.gains);
        }
        if let SoundOrigin::Entity(ref mut origin) = request.origin {
            if let Some(current) = self.origins.get(&request.entity) { *origin = *current; }
        }
        let mut spatial = sound_spatialization_mode(
            &request,
            self.listener,
            if request.channel == 14 { self.emote_music_volume } else { self.effects_volume },
            self.voice_volume,
            self.separation,
            self.jk2_mode,
        );
        spatial.stereo = spatial.stereo.map(|gain| gain * volume);
        spatial.mono *= volume;
        let is_box = request.entity == STEAM_AUDIO_TEST_ENTITY && !steam_room::neutral_comparison();
        if is_box {
            let scale = self.steam_box_scale(&request);
            spatial.stereo = spatial.stereo.map(|gain| gain * scale);
            spatial.mono *= scale;
        }
        let gains = Arc::new(Gains::new(spatial.stereo));
        gains.room_box.store(is_box, Ordering::Relaxed);
        gains.echo_max_distance.store(echo_max_distance(request.channel,self.jk2_mode).to_bits(),Ordering::Relaxed);
        gains.set_hrtf(spatial.mono, spatial.direction, spatial.hrtf_spatializable);

        let environment_origin = match request.origin {
            SoundOrigin::Entity(origin) | SoundOrigin::Fixed(origin) => Some(origin),
            _ => None,
        };
        gains.set_environment_source(
            environment_origin.unwrap_or([0.0; 3]),
            environment_origin.is_some(),
        );

        // Head-locked/local sounds retain JKA's legacy centered path. Every
        // remote world-positioned one-shot uses the fixed-block Steam Audio
        // source whenever the master feature is enabled, even if it begins
        // outside JKA's audible radius or both live sub-features are currently
        // off. That keeps HRTF/environmental A/B switching correct if either
        // the listener or an entity moves while the voice is still playing.
        let world_positional = matches!(request.origin, SoundOrigin::Entity(_) | SoundOrigin::Fixed(_))
            && request.entity != self.listener.entity;
        // Physical fades: a sound that starts is heard when it got here.
        let travel = match request.origin {
            SoundOrigin::Entity(origin) | SoundOrigin::Fixed(origin) if steam_room::physical() && loop_start.is_none() && world_positional =>
                (0..3).map(|i| (origin[i] - self.listener.origin[i]).powi(2)).sum::<f32>().sqrt()
                    / crate::steam_audio::JKA_UNITS_PER_METER / steam_room::SPEED_OF_SOUND,
            _ => 0.0,
        };
        // A delayed one-shot's EAL stream starts where the dry source is,
        // once that has waited out its travel.
        let eal_phase = (travel <= 0.0).then_some(trim_source);
        // A local UI/chat notification (8), legacy menu sound (11), or emote
        // music (14) must stay intelligible even when the camera is submerged.
        // Preserve Steam Audio's spatial treatment of positional emote music;
        // only its final routing bypasses the underwater gameplay bus.
        let water_recording_local = (matches!(request.origin, SoundOrigin::Local) || request.entity == self.listener.entity)
            && is_local_water_recording(&request.qpath);
        let is_dry_voice = matches!(request.channel, 8 | 11 | 14) || water_recording_local
            || is_drowning_sound(&request.qpath);
        let voice_mixer = if is_dry_voice { &self.music_mixer } else { &self.mixer };
        let own_send = !is_dry_voice && !world_positional && !is_open_sea_loop(&request.qpath) && !matches!(request.channel, 8 | 9 | 11 | 13 | 14)
            && matches!(request.origin, SoundOrigin::Local | SoundOrigin::Entity(_) | SoundOrigin::Fixed(_));
        gains.eal_local_wet.store(own_send, Ordering::Relaxed);
        let wet_player = if !is_dry_voice
            && (((self.vercidium || self.sauerract) && own_send) || matches!(request.origin, SoundOrigin::Entity(_) | SoundOrigin::Fixed(_)))
            && self.eal_oneshot_budget_left()
        {
            self.eal_send(&request.qpath, Arc::clone(&sound), Arc::clone(&gains), loop_start.is_some(), loop_start.unwrap_or(0), eal_phase)
        } else { None };
        if let Some(send) = &wet_player { send.set_speed(self.rate.max(0.0)); }
        let retained_sound = Arc::clone(&sound);
        if legacy {
            set_legacy_oneshot_gain(&gains, &request, self.listener, self.effects_volume, self.voice_volume, self.separation, self.jk2_mode, volume);
        }
        let fallback = || if legacy {
            let mut source = LegacySource::new(Arc::clone(&sound), Arc::clone(&gains), voice_mixer, self.output_sample_rate, false);
            source.cursor = trim;
            source.delay = (travel * self.output_sample_rate as f32) as usize;
            voice_mixer.connect(source, true)
        } else {
            let source = emote_stereo_source(Arc::clone(&sound), Arc::clone(&gains), loop_start);
            connect_player(voice_mixer, if travel > 0.0 { source.delay(Duration::from_secs_f32(travel)) } else { source })
        };
        let (player, steam_audio_capable) = if world_positional && self.steam_audio_enabled {
            if let Some(runtime) = self.steam_audio_signal_runtime.clone() {
                match SteamAudioSource::new(
                    Arc::clone(&sound),
                    Arc::clone(&gains),
                    runtime,
                    Arc::clone(&self.steam_audio_binaural_switch),
                    Arc::clone(&self.steam_audio_hrtf_interpolation),
                    Arc::clone(&self.steam_audio_environmental_switch),
                    source::SampleRate::new(self.output_sample_rate).expect("audio sample rate is non-zero"),
                ) {
                    Ok(mut source) => {
                        if let Some(start) = loop_start { source.looping = true; source.loop_start = start; source.seam_frames = (source.sound.sample_rate.get() as usize / 200).min((source.sound.samples.len() - start) / 8); }
                        // OpenJK's integer paint cannot follow a doppler.
                        if legacy && !steam_room::doppler() { source.use_legacy_pcm(voice_mixer); }
                        source.legacy_cursor = trim;
                        source.source_position = trim_source as f64;
                        source.delay = (travel * self.output_sample_rate as f32) as usize;
                        // The room bus runs on the gameplay mixer's clock.
                        // Emote music, like a speaker playing a song, rings with the
                        // room too; local UI channels never get here (not positional).
                        if !is_dry_voice || request.channel == 14 { source.attach_room(Arc::clone(&self.steam_audio_room_cell)); }
                        source.enable_shock(&request.qpath);
                        (voice_mixer.connect(source, legacy), true)
                    },
                    Err(error) => {
                        eprintln!("STEAM AUDIO VOICE FALLBACK: {error}");
                        (fallback(), false)
                    }
                }
            } else {
                (fallback(), false)
            }
        } else {
            (fallback(), false)
        };
        if self.rate == 0.0 { player.pause(); } else { player.set_speed(self.rate); }
        // The own player's sounds also ring with the room around him. Left
        // dry: the HUD (local sound), the announcer, the menus, music.
        if own_send && self.rate != 0.0 {
            if let Some(link) = &self.steam_audio_room_link {
                let send = steam_room::RoomSendSource::new(Arc::clone(&sound), Arc::clone(&gains), Arc::clone(link), self.output_sample_rate, loop_start, trim_source);
                // Detached: it ends with its sound or its fade (gains.stopping).
                self.mixer.connect(send, false).detach();
            }
        }
        if !is_dry_voice { player.set_source_water(!is_open_sea_loop(&request.qpath) && self.source_is_submerged(request.water_origin())); }
        self.voices.push(Voice { loop_start, player, wet_player, sound: retained_sound, gains, request, steam_audio_capable, volume, doppler: 1.0 });
    }

    /// Tidewater one-shots keep the authored sample-rate variation without
    /// changing the global timescale or allocating/copying decoded PCM.
    pub fn play_water_shot(&mut self, request: SoundRequest, sound: Arc<RegisteredSound>, volume: f32, pitch: f32, limit: usize) {
        self.reap_finished_voices();
        let group = request.qpath.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        if self.voices.len() >= MAX_VOICES - 8 || self.voices.iter().filter(|v| v.loop_start.is_none()
            && v.request.qpath.rsplit_once('/').is_some_and(|(p, _)| p == group)).count() >= limit { return; }
        let mut pitched = (*sound).clone();
        pitched.sample_rate = source::SampleRate::new((sound.sample_rate.get() as f32 * pitch.clamp(0.5, 2.0)).round() as u32).unwrap_or(sound.sample_rate);
        pitched.legacy_asset = false;
        pitched.legacy_pcm = Default::default();
        self.play_scaled(request, Arc::new(pitched), volume.clamp(0.0, 1.0));
    }

    /// Stable independent ambient beds. Existing gain smoothing and the
    /// mixer clock manage fades, pausing, time scale and device restart.
    pub fn set_water_bed(&mut self, path: &str, origin: SoundOrigin, sound: Arc<RegisteredSound>, volume: f32) {
        self.reap_finished_voices();
        let volume = volume.clamp(0.0, MAX_WATER_BED_GAIN);
        if let Some(v) = self.voices.iter_mut().find(|v| v.loop_start.is_some() && v.request.qpath == path) {
            v.request.origin = origin;
            v.volume = volume;
            return;
        }
        if self.voices.len() >= MAX_VOICES - 8 { return; }
        self.play_with_loop(SoundRequest { qpath: path.to_owned(), entity: 1023, channel: 0, origin }, sound, volume, Some(0));
    }
    pub fn stop_water_bed(&mut self, path: &str) {
        if let Some(i) = self.voices.iter().position(|v| v.loop_start.is_some() && v.request.qpath == path) {
            let v = self.voices.remove(i);
            self.retire(v.player, v.wet_player, &v.gains);
        }
    }
    pub fn stop_marine_shots(&mut self) {
        self.stop_water_voices(true);
    }
    pub fn clear_water_sounds(&mut self) {
        self.stop_water_voices(false);
    }
    fn stop_water_voices(&mut self, marine_shots_only: bool) {
        let mut i = 0;
        while i < self.voices.len() {
            let qpath = self.voices[i].request.qpath.as_str();
            // River loops and drips share the folder but belong to the river mixer.
            let stop = if marine_shots_only {
                qpath.starts_with("sound/marine/") && self.voices[i].loop_start.is_none()
            } else {
                qpath.starts_with("sound/marine/") || (qpath.starts_with("sound/japro/water/")
                    && !is_river_loop_qpath(qpath) && !RIVER_DRIP_PATHS.contains(&qpath))
            };
            if stop {
                let v = self.voices.remove(i);
                self.retire(v.player, v.wet_player, &v.gains);
            } else { i += 1; }
        }
    }

    /// Sparse river drop arrivals use the same positional route as other
    /// world SFX, but never evict a gameplay voice to enter the pool.
    pub fn try_play_river_drip(&mut self, qpath: &str, sound: Arc<RegisteredSound>, origin: [f32; 3], volume: f32) -> bool {
        if self.rate <= 0.0 || volume <= 0.0 || !RIVER_DRIP_PATHS.contains(&qpath) { return false; }
        self.reap_finished_voices();
        if self.voices.len() >= MAX_VOICES - 8
            || self.voices.iter().any(|voice| is_river_drip(&voice.request)) { return false; }
        self.play_ambient(SoundRequest {
            qpath: qpath.to_owned(), entity: RIVER_DRIP_ENTITY, channel: CHAN_AUTO,
            origin: SoundOrigin::Fixed(origin),
        }, sound, volume);
        true
    }

    pub fn clear_river_drips(&mut self) {
        if let Some(index) = self.voices.iter().position(|voice| is_river_drip(&voice.request)) {
            let voice = self.voices.remove(index);
            self.retire(voice.player, voice.wet_player, &voice.gains);
        }
    }

    /// How loud a box is at its distance from the listener, of its set
    /// volume, and how much louder a stream is than a sound in the same
    /// HRTF/panning (CHAN_VOICE_GLOBAL itself has no fade).
    fn steam_box_scale(&self, request: &SoundRequest) -> f32 {
        let origin = match request.origin { SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => p, SoundOrigin::Local => return 1.0 };
        let distance = (0..3).map(|i| (origin[i] - self.listener.origin[i]).powi(2)).sum::<f32>().sqrt();
        let stream = if self.steam_audio_binaural_active() { steam_room::BOX_GAIN_HRTF } else { steam_room::BOX_GAIN_PANNING };
        // With physical fades (s_positionalAudioPhysical) the speaker falls off as a
        // real one does, like every other sound: full volume as far as the
        // game has it for a sound (256 units), then 1/r, silent below -50 dB.
        // The reference never does this for a box: its range cut-off is where
        // its server stops sending it, which a local speaker does not have.
        let fade = if steam_room::physical() {
            let (full, attenuation) = attenuation_parameters(CHAN_AUTO, self.jk2_mode);
            steam_room::distance_fade(distance, full, attenuation)
        } else {
            steam_room::box_fade(distance)
        };
        fade * stream
    }

    /// `spawnspeaker`: an arbitrary sound at a fixed world point, played as
    /// a box of the boombox is: on CHAN_VOICE_GLOBAL (the game does not fade
    /// it), as loud as set times (1 - distance / 1536)^2, so its way round a
    /// corner arrives at that level whatever its length; the room gets more of
    /// it the farther it is; the air takes its highs; no doppler.
    /// It lives in the one-shot pool, so a full pool or a seek can evict it.
    pub fn play_steam_audio_test(&mut self, name: &str, sound: Arc<RegisteredSound>, origin: [f32; 3], volume: f32, looping: bool) {
        self.play_with_loop(
            SoundRequest {
                qpath: name.to_owned(),
                entity: STEAM_AUDIO_TEST_ENTITY,
                channel: if steam_room::neutral_comparison() { CHAN_AUTO } else { CHAN_VOICE_GLOBAL },
                origin: SoundOrigin::Fixed(origin),
            },
            sound,
            volume.clamp(0.0, 1.0),
            looping.then_some(0),
        );
    }

    /// `s_captureMix`: record `seconds` of the final game mix (everything the
    /// device plays: sounds, loops, music, Steam Audio) to stereo WAV.
    /// Float mode preserves pre-transfer samples; frame writes the completed capture.
    pub fn start_mix_capture(&mut self, seconds: f32, path: std::path::PathBuf, float: bool) {
        let samples = (seconds.clamp(0.1, 120.0) * self.output_sample_rate as f32) as usize * 2;
        if let Ok(mut slot) = MIX_CAPTURE.lock() {
            MIX_CAPTURING.store(false, Ordering::Release);
            MIX_CAPTURE_DROPPED.store(0, Ordering::Relaxed);
            MIX_CAPTURE_DONE.store(false, Ordering::Relaxed);
            MIX_CAPTURE_GENERATION.fetch_add(1, Ordering::Release);
            *slot = Some((Vec::with_capacity(samples), samples, self.output_sample_rate, path, float));
            self.mix_log.clear();
            self.mix_log.push("mix_frame,kind,qpath,entity,channel,x,y,z,paint_left,paint_right,listener_x,listener_y,listener_z,listener_left_x,listener_left_y".to_owned());
            MIX_CAPTURING.store(true, Ordering::Release);
        }
    }

    fn finish_mix_capture(&mut self) {
        if !MIX_CAPTURING.load(Ordering::Relaxed) || !MIX_CAPTURE_DONE.load(Ordering::Acquire) { return; }
        let Ok(mut slot) = MIX_CAPTURE.try_lock() else { return };
        if !slot.as_ref().is_some_and(|(data, target, _, _, _)| data.len() >= *target) { return; }
        MIX_CAPTURING.store(false, Ordering::Release);
        if let Some((data, _, rate, path, float)) = slot.take() {
            let dropped = MIX_CAPTURE_DROPPED.load(Ordering::Relaxed);
            if dropped != 0 {
                eprintln!("s_captureMix: INVALID capture, {dropped} dropped samples; discard and repeat");
                return;
            }
            let result = if float { write_wav_float(&path, rate, &data) } else { write_wav_stereo(&path, rate, &data) };
            match result {
                Ok(()) => println!("s_captureMix: wrote {}", path.display()),
                Err(error) => eprintln!("s_captureMix: {error}"),
            }
            let log = path.with_extension("csv");
            match std::fs::write(&log, std::mem::take(&mut self.mix_log).join("
")) {
                Ok(()) => println!("s_captureMix: wrote {}", log.display()),
                Err(error) => eprintln!("s_captureMix: could not write {}: {error}", log.display()),
            }
        }
    }

    /// While `s_captureMix` records: every voice's paint volumes, where it
    /// is and where the listener is, this frame, at the mixer clock.
    fn log_mix_frame(&mut self) {
        if !MIX_CAPTURING.load(Ordering::Relaxed) { return; }
        let clock = self.mixer.frames();
        let l = self.listener;
        let tail = format!("{:.2},{:.2},{:.2},{:.4},{:.4}", l.origin[0], l.origin[1], l.origin[2], l.left[0], l.left[1]);
        let at = |origin: &SoundOrigin| match origin {
            SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => format!("{:.2},{:.2},{:.2}", p[0], p[1], p[2]),
            SoundOrigin::Local => "local,,".to_owned(),
        };
        for voice in &self.voices {
            let [left, right] = voice.gains.legacy_paint();
            self.mix_log.push(format!("{clock},voice,{},{},{},{},{left},{right},{tail}",
                voice.request.qpath, voice.request.entity, voice.request.channel, at(&voice.request.origin)));
        }
        for request in &self.loops {
            let [left, right] = self.loop_voices.get(&request.qpath).map_or([0, 0], |voice| voice.gains.legacy_paint());
            self.mix_log.push(format!("{clock},loop,{},{},-1,{},{left},{right},{tail}",
                request.qpath, request.emitter, at(&request.origin)));
        }
    }

    /// `s_steamAudioCapture`: record `seconds` of what the Steam Audio voices
    /// and the reverb give the mixer, from now on, to a 16-bit stereo WAV at
    /// `path` (the own player's dry sounds, menus and music are not in it).
    pub fn start_steam_audio_capture(&mut self, seconds: f32, path: std::path::PathBuf) -> Result<(), String> {
        let Some(room) = &self.steam_audio_room else { return Err("Steam Audio's room acoustics are not running".into()) };
        let frames = (seconds.clamp(0.1, 120.0) * self.output_sample_rate as f32) as usize;
        room.shared().start_capture(self.mixer.frames(), frames, self.output_sample_rate, path);
        Ok(())
    }

    /// The acoustic mesh and where its brush models are now, for
    /// `s_steamAudioSaveScene`.
    pub fn steam_audio_scene(&self) -> Option<(Arc<AcousticMesh>, Arc<[crate::steam_audio::SteamMover]>)> {
        Some((Arc::clone(self.steam_audio_acoustic_mesh.as_ref()?), Arc::clone(&self.steam_movers)))
    }

    /// Removes every `spawnspeaker` source; returns how many played.
    pub fn clear_steam_audio_tests(&mut self) -> usize {
        let before = self.voices.len();
        self.mute(STEAM_AUDIO_TEST_ENTITY, -1);
        before.saturating_sub(self.voices.len())
    }

    /// What `s_positionalAudioDebug` draws: every positional voice and loop
    /// emitter with the latest result its engine published for it.
    pub fn audio_debug(&self) -> AudioDebugSnapshot {
        let flags_of = |gains: &Gains, capable: bool| {
            let mut flags = 0;
            if capable { flags |= STEAM_AUDIO_DEBUG_STEAM; }
            if capable && gains.hrtf().2 { flags |= STEAM_AUDIO_DEBUG_HRTF; }
            if capable && gains.environment_source().is_some() { flags |= STEAM_AUDIO_DEBUG_DIRECT; }
            if capable && gains.path().is_some() { flags |= STEAM_AUDIO_DEBUG_PATHING; }
            if capable && gains.room_slot.load(Ordering::Relaxed) >= 0 { flags |= STEAM_AUDIO_DEBUG_OWN; }
            flags
        };
        let mut voices = Vec::with_capacity(self.voices.len() + self.loops.len());
        for voice in &self.voices {
            let origin = match voice.request.origin {
                SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => p,
                SoundOrigin::Local => continue,
            };
            if voice.request.entity == self.listener.entity || voice.player.empty() { continue; }
            let mut flags = flags_of(&voice.gains, voice.steam_audio_capable);
            if voice.loop_start.is_some() { flags |= STEAM_AUDIO_DEBUG_LOOP; }
            if voice.request.entity == STEAM_AUDIO_TEST_ENTITY { flags |= STEAM_AUDIO_DEBUG_TEST; }
            let environment = voice.gains.environment_debug();
            voices.push(AudioDebugVoice {
                path_arrival: path_arrival(&voice.gains),
                eal_source: voice.wet_player.as_ref().map(|_| f32::from_bits(voice.gains.eal_native_mix.load(Ordering::Acquire)) > 0.5),
                eal_id: voice.wet_player.as_ref().map_or(0, |_| voice.gains.eal_owner.load(Ordering::Acquire)),
                origin,
                name: voice.request.qpath.clone(),
                gain: voice.gains.hrtf().0,
                signal: f32::from_bits(voice.gains.signal.load(Ordering::Relaxed)),
                occlusion: environment.map(|(occlusion, _)| occlusion),
                transmission: environment.map_or([1.0; 3], |(_, transmission)| transmission),
                flags,
            });
        }
        // One label per emitter request, even when OpenJK's per-sfx merge put
        // several emitters on one voice: that is what MERGED shows.
        for request in &self.loops {
            let origin = match request.origin {
                SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => p,
                SoundOrigin::Local => continue,
            };
            let Some(voice) = self.loop_voices.get(&self.loop_key(request))
                .or_else(|| self.loop_voices.get(&request.qpath)) else { continue };
            let mut flags = flags_of(&voice.gains, voice.steam_audio_capable) | STEAM_AUDIO_DEBUG_LOOP;
            if voice.steam_audio_capable && flags & STEAM_AUDIO_DEBUG_DIRECT == 0 { flags |= STEAM_AUDIO_DEBUG_MERGED; }
            let environment = voice.gains.environment_debug();
            voices.push(AudioDebugVoice {
                path_arrival: path_arrival(&voice.gains),
                eal_source: voice.wet_player.as_ref().map(|_| f32::from_bits(voice.gains.eal_native_mix.load(Ordering::Acquire)) > 0.5),
                eal_id: voice.wet_player.as_ref().map_or(0, |_| voice.gains.eal_owner.load(Ordering::Acquire)),
                origin,
                name: request.qpath.trim_start_matches(RIVER_LOOP_PREFIX).to_owned(),
                gain: voice.gains.hrtf().0,
                signal: f32::from_bits(voice.gains.signal.load(Ordering::Relaxed)),
                occlusion: environment.map(|(occlusion, _)| occlusion),
                transmission: environment.map_or([1.0; 3], |(_, transmission)| transmission),
                flags,
            });
        }
        AudioDebugSnapshot {
            listener: self.listener.origin,
            voices,
            room: self.steam_audio_room.as_ref().map(SteamRoomRuntime::debug),
            room_error: self.steam_audio_room_error.clone(),
            movers_total: self.steam_audio_acoustic_mesh.as_ref().map_or(0, |mesh| mesh.submodels.len()),
            movers_placed: self.steam_movers.iter().filter(|mover| self.steam_mover_bounds.contains_key(&mover.model)).count(),
            engine: if self.steam_audio_enabled {
                AudioDebugEngine::Steam
            } else if self.sauerract {
                AudioDebugEngine::Sauerract
            } else if self.vercidium {
                AudioDebugEngine::Vercidium
            } else if self.eal_reverb && self.eal_enabled.load(Ordering::Relaxed) {
                if self.echo_active || (self.eal_bsp_only || self.eal_map.is_none()) { AudioDebugEngine::Echofield } else { AudioDebugEngine::Eal }
            } else {
                AudioDebugEngine::Off
            },
            soundscape: self.ambience.debug_voices(),
            eal: self.eal_worker_status.as_ref()
                .filter(|_| self.eal_reverb || self.vercidium || self.sauerract)
                .and_then(|status| status.debug.try_lock().ok().and_then(|slot| slot.clone())),
            sauerract: self.eal_worker_status.as_ref().filter(|_| self.sauerract)
                .and_then(|status| status.sauerract_debug.try_lock().ok().and_then(|slot| slot.clone())),
            echo: self.eal_worker_status.as_ref()
                .filter(|_| self.eal_reverb && self.echo_active)
                .and_then(|status| status.echo_debug.try_lock().ok().and_then(|slot| slot.clone())),
        }
    }

    /// `S_StartAmbientSound`: a one-shot at `volume` (0..=1 of full).
    pub fn play_ambient(&mut self, request: SoundRequest, sound: Arc<RegisteredSound>, volume: f32) {
        self.play_scaled(request, sound, volume.clamp(0.0, 1.0));
    }

    fn eal_send(&self, name: &str, sound: Arc<RegisteredSound>, gains: Arc<Gains>, looping: bool, loop_start: usize, phase: Option<usize>) -> Option<EalVoiceHandle> {
        if !(self.eal_reverb || self.vercidium || self.sauerract) || !self.eal_enabled.load(Ordering::Relaxed) { return None; }
        let bus = self.eal_bus.as_ref()?;
        gains.eal_track_position.store(true, Ordering::Release);
        let local_wet = (self.vercidium || self.sauerract) && gains.eal_local_wet.load(Ordering::Relaxed);
        let handle = if local_wet { bus.add_local_wet(name, sound, gains, looping, loop_start, phase)? }
            else { bus.add(name, sound, gains, looping, loop_start, phase)? };
        if self.rate == 0.0 { handle.pause(); } else { handle.set_speed(if looping { 1.0 } else { self.rate }); }
        Some(handle)
    }

    /// OpenJK S_MuteSound: fade out an entity's one-shot voices on `channel`
    /// (all channels when negative). Real loops are owned by the presenter.
    pub fn mute(&mut self, entity: u16, channel: i32) {
        self.reap_finished_voices();
        let (muted, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.voices)
            .into_iter()
            .filter(|voice| !voice.player.empty())
            .partition(|voice| voice.request.entity == entity && (channel < 0 || voice.request.channel == channel));
        self.voices = kept;
        for voice in muted { self.retire(voice.player, voice.wet_player, &voice.gains); }
    }

    /// OpenJK S_GetVoiceVolume(entity) > 0: the entity is mid voice line.
    pub fn voice_active(&self, entity: u16) -> bool {
        self.voices.iter().any(|voice| {
            voice.request.entity == entity && is_voice_channel(voice.request.channel) && !voice.player.empty()
        })
    }

    pub fn clear(&mut self) {
        self.clear_echofield_ambience();
        self.last_echo_movers = None;
        if let Some(tone) = self.variometer.take() { tone.stop(); }
        for voice in std::mem::take(&mut self.voices) { self.retire(voice.player, voice.wet_player, &voice.gains); }
        self.channel_replacements = 0;
        self.capacity_kicks = 0;
        self.last_capacity_kick = None;
        for (_, voice) in std::mem::take(&mut self.loop_voices) { self.retire(voice.player, voice.wet_player, &voice.gains); }
        self.loops.clear();
        self.river_loops.clear();
        self.origins.clear();
        self.last_water_route_frame = None;
        // A seek/unload discards room history. Native teardown stays on its
        // worker; the next frame starts a fresh bus if requested.
        if let Some(player) = self.eal_wet_player.take() { player.stop(); }
        self.eal_bus = None;
        self.eal_worker_status = None;
        // Level changes and disconnects end the background track too.
        self.stop_music();
        for (player, _) in std::mem::take(&mut self.music_retiring) {
            player.detach(); // already told to stop; it ends after its fade
        }
    }
}
impl Drop for AudioBackend { fn drop(&mut self) { self.clear(); } }

/// The drowning gurgles of `P_WorldEffects`. They are already recorded as heard
/// underwater, and TaystJK's software mixer plays them unfiltered, so they skip
/// the underwater muffling that would leave them almost inaudible.
fn is_drowning_sound(qpath: &str) -> bool {
    let stem = qpath.rsplit_once('.').map_or(qpath, |(stem, _)| stem);
    stem.eq_ignore_ascii_case("sound/player/gurp1") || stem.eq_ignore_ascii_case("sound/player/gurp2")
}

fn is_voice_channel(channel: i32) -> bool { matches!(channel, 3 | 4 | 12) }

/// `ch->entnum == listener_number` in S_PickChannel. The references start
/// S_StartLocalSound (announcer, UI, local chat) on listener_number; this
/// client routes those as SoundOrigin::Local on entity 1023 or the viewed
/// client, so Local output counts as the listener's too.
fn is_listener_sound(request: &SoundRequest, listener_entity: u16) -> bool {
    request.entity == listener_entity || matches!(request.origin, SoundOrigin::Local)
}

/// JK2MV/TaystJK software S_PickChannel victim on a full pool. Voices are
/// only appended and removals keep order, so Vec order is `startSample`
/// order and index 0 is the oldest. A listener sound kicks the oldest of all
/// (the protection only filters non-listener requests); anything else kicks
/// the oldest non-listener voice, else falls back to a slot like the
/// reference's `firstToDie = &s_channels[0]` (here: the oldest).
fn pick_capacity_victim(voices: &[Voice], incoming: &SoundRequest, listener_entity: u16) -> usize {
    if is_listener_sound(incoming, listener_entity) {
        return 0;
    }
    voices.iter()
        .position(|voice| !is_listener_sound(&voice.request, listener_entity))
        .unwrap_or(0)
}

/// OpenJK S_CheckChannelStomp: the three voice channels mutually replace one
/// another for the same entity, while all other non-auto channels only replace
/// the identical channel.
fn channels_stomp_mode(a: i32, b: i32, jk2: bool) -> bool {
    // JK2MV snd_dma.cpp S_CheckChannelStomp: software mixer only
    // replaces the *same* numeric channel. JKA groups voice variants.
    a == b || (!jk2 && is_voice_channel(a) && is_voice_channel(b))
}

#[cfg(test)]
fn channels_stomp(a: i32, b: i32) -> bool { channels_stomp_mode(a, b, false) }

#[derive(Clone, Copy, Debug)]
struct Spatialization {
    stereo: [f32; 2],
    /// Mono level fed to Steam Audio. Keep its RMS equal to the legacy JKA
    /// stereo gains so enabling HRTF changes localization, not apparent level.
    mono: f32,
    /// Steam Audio listener-local direction: +X right, +Y up, +Z behind.
    direction: [f32; 3],
    hrtf_spatializable: bool,
}

#[inline]
fn stereo_rms_gain(stereo: [f32; 2]) -> f32 {
    ((stereo[0] * stereo[0] + stereo[1] * stereo[1]) * 0.5).sqrt()
}

/// OpenJK codemp/client/snd_dma.cpp S_SpatializeOrigin. Volume is applied
/// later in OpenJK's ChannelPaint; multiplying it here is algebraically the
/// same for our normalized floating-point samples. HRTF keeps the legacy
/// stereo RMS as its mono input level and replaces only the localization.
/// Separate channel and master gain exactly at the paint boundary, rather
/// than quantizing their already-multiplied float product. Retain the existing
/// listener classification/attenuation policy and the user's volume controls.
fn set_legacy_oneshot_gain(gains: &Gains, request: &SoundRequest, listener: Listener,
    effects: f32, voice: f32, separation: f32, jk2: bool, volume: f32) {
    let local = matches!(request.origin, SoundOrigin::Local) || request.entity == listener.entity;
    let full = if jk2 { 240.0 } else { 255.0 };
    let channel_master = (full * volume.clamp(0.0, 1.0) * if local && !jk2 && request.channel < 7 { 0.75 } else { 1.0 }) as u32;
    let channel = if local { [channel_master; 2] } else {
        let origin = match request.origin { SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => p, SoundOrigin::Local => unreachable!() };
        spatialize_detail_mode(origin, listener, request.channel, separation, jk2).stereo
            .map(|g| (g * channel_master as f32).max(0.0) as u32)
    };
    // Keep voice and effects sliders independent in both game modes.
    let master = if is_voice_channel(request.channel) { voice } else { effects };
    gains.set_legacy_paint(channel, master);
}

fn sound_spatialization_mode(
    request: &SoundRequest,
    listener: Listener,
    effects_volume: f32,
    voice_volume: f32,
    separation: f32,
    jk2: bool,
) -> Spatialization {
    // A test speaker sits on CHAN_VOICE_GLOBAL for its fade, but it is music,
    // not a voice: it follows the effects volume (the reference's boombox has
    // a volume of its own, never the voice chat's).
    let voice = is_voice_channel(request.channel) && request.entity != STEAM_AUDIO_TEST_ENTITY;
    let volume = if voice { voice_volume } else { effects_volume };
    if matches!(request.origin, SoundOrigin::Local) || request.entity == listener.entity {
        // JK2MV has the old 0.75 local sound reduction commented out.
        // Preserve JKA's existing local-player gain for JKA sessions.
        let local_scale = if !jk2 && request.channel < 7 { 0.75 } else { 1.0 };
        let gain = volume * local_scale;
        return Spatialization {
            stereo: [gain; 2],
            mono: gain,
            direction: [0.0, 0.0, -1.0],
            hrtf_spatializable: false,
        };
    }

    let origin = match request.origin {
        SoundOrigin::Entity(p) | SoundOrigin::Fixed(p) => p,
        SoundOrigin::Local => unreachable!(),
    };
    let mut spatial = if request.qpath == "sound/japro/water/ambience/surf_far.ogg" {
        spatialize_with_attenuation(origin, listener, separation, jk2, f32::MAX, 0.0, false)
    } else { spatialize_detail_mode(origin, listener, request.channel, separation, jk2) };
    spatial.stereo = spatial.stereo.map(|gain| gain * volume);
    spatial.mono *= volume;
    spatial
}

#[cfg(test)]
fn sound_spatialization(
    request: &SoundRequest, listener: Listener, effects: f32, voice: f32, separation: f32,
) -> Spatialization {
    sound_spatialization_mode(request, listener, effects, voice, separation, false)
}

#[cfg(test)]
fn sound_gains(
    request: &SoundRequest,
    listener: Listener,
    effects_volume: f32,
    voice_volume: f32,
    separation: f32,
) -> [f32; 2] {
    sound_spatialization(request, listener, effects_volume, voice_volume, separation).stereo
}

fn attenuation_parameters(channel:i32,jk2:bool)->(f32,f32){
    // JK2MV's software S_SpatializeOrigin uses SOUND_FULLVOLUME=80
    // and SOUND_ATTENUATE=0.0008 for *all* spatial channels. Its
    // channel-specific 256/768 distances belong to optional OpenAL.
    if jk2 {
        (80.0, 0.0008)
    } else { match channel {
        3 => (256.0 * 3.0, 0.0008),       // CHAN_VOICE
        4 => (256.0 * 1.35, 0.004),       // CHAN_VOICE_ATTEN
        10 => (256.0 * 8.0, 0.0008),      // CHAN_LESS_ATTEN
        12 => (f32::MAX, 0.0008),         // CHAN_VOICE_GLOBAL
        _ => (256.0, 0.0008),
    } }
}
/// Where the reverb send of a sound ends: where its fade does, linear or
/// physical (s_positionalAudioPhysical).
fn echo_max_distance(channel:i32,jk2:bool)->f32{
    let (full,atten)=attenuation_parameters(channel,jk2);
    if steam_room::physical() { steam_room::physical_range(full) } else { full+1.0/atten }
}

/// S_SpatializeOrigin with master_vol = 1 plus the listener-local direction
/// needed by Steam Audio. The legacy stereo result remains byte-for-byte the
/// same formula as before. HRTF consumes the RMS-equivalent legacy level plus
/// `direction`, avoiding the previous pre-pan gain boost for close sounds.
fn spatialize_detail_mode(origin: [f32; 3], listener: Listener, channel: i32, separation: f32, jk2: bool) -> Spatialization {
    let (full, attenuation) = attenuation_parameters(channel, jk2);
    spatialize_with_attenuation(origin, listener, separation, jk2, full, attenuation, true)
}

/// `game_fade`: a game sound (physical with s_positionalAudioPhysical); false
/// keeps the linear fade of an authored range (the soundscape).
fn spatialize_with_attenuation(
    origin: [f32; 3], listener: Listener, separation: f32, jk2: bool,
    full_volume_distance: f32, attenuation: f32, game_fade: bool,
) -> Spatialization {
    let delta = std::array::from_fn::<_, 3, _>(|i| origin[i] - listener.origin[i]);
    let distance = delta.iter().map(|v| v * v).sum::<f32>().sqrt();
    let source_dir = if distance > 0.0001 {
        delta.map(|component| component / distance)
    } else {
        [0.0; 3]
    };

    // The game's linear fade, or with physical fades 1/r.
    let distance_gain = if game_fade {
        steam_room::distance_fade(distance, full_volume_distance, attenuation)
    } else {
        steam_room::linear_fade(distance, full_volume_distance, attenuation)
    };

    // OpenJK: dot = -DotProduct(listener_axis[1], source_vec). The App listener
    // stores that same left axis, and s_separation defaults to 0.5.
    let dot = -listener.left.iter().zip(source_dir).map(|(a, b)| a * b).sum::<f32>();
    // JK2MV software has the configurable separation expression commented
    // out; hard-coded 0.5 is authoritative for the legacy mixer.
    let separation = if jk2 { 0.5 } else { separation.clamp(0.0, 1.0) };
    let right_scale = (separation + (1.0 - separation) * dot).max(0.0);
    let left_scale = (separation - (1.0 - separation) * dot).max(0.0);

    let direction = if distance > 0.0001 {
        // JKA listener axes: left/ahead/up. Steam Audio's local convention is
        // +X right, +Y up, +Z behind, so front is -Z.
        let right = listener.left.map(|value| -value);
        let x = right.iter().zip(source_dir).map(|(a, b)| a * b).sum::<f32>();
        let y = listener.up.iter().zip(source_dir).map(|(a, b)| a * b).sum::<f32>();
        let z = -listener.ahead.iter().zip(source_dir).map(|(a, b)| a * b).sum::<f32>();
        let length = (x * x + y * y + z * z).sqrt();
        if length > 0.0001 { [x / length, y / length, z / length] } else { [0.0, 0.0, -1.0] }
    } else {
        [0.0, 0.0, -1.0]
    };

    let stereo = [distance_gain * left_scale, distance_gain * right_scale];
    Spatialization {
        stereo,
        mono: stereo_rms_gain(stereo),
        direction,
        hrtf_spatializable: distance > 0.0001 && distance_gain > 0.0,
    }
}

#[cfg(test)]
fn spatialize_detail(origin: [f32; 3], listener: Listener, channel: i32, separation: f32) -> Spatialization {
    spatialize_detail_mode(origin, listener, channel, separation, false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn river_recordings_keep_exact_positional_loop_identity() {
        use super::*;
        let mut paths = std::collections::HashSet::new();
        for path in RIVER_LOOP_BANKS.iter().flat_map(|bank| bank.iter().copied()) {
            assert!(paths.insert(path), "one path must not belong to two hydraulic roles");
            assert!(is_river_loop_qpath(path));
        }
        assert_eq!(paths.len(), 13);
        for path in RIVER_DRIP_PATHS {
            assert!(!is_river_loop_qpath(path));
        }
        assert!(!is_river_loop_qpath("sound/japro/still.wav"));
        assert!(!is_river_loop_qpath("sound/japro/rain/rain_03.ogg"));
        let (backend, _output) = AudioBackend::offline_at_rate(48_000);
        let request = |emitter| LoopRequest { pitch: None,
            emitter, qpath: RIVER_LOOP_BANKS[1][0].into(),
            origin: SoundOrigin::Fixed([0.0; 3]), volume: 0.2,
        };
        assert!(request(1u64 << 63).is_river());
        assert!(!request(1).is_river());
        assert_ne!(backend.loop_key(&request(1u64 << 63)), backend.loop_key(&request((1u64 << 63) | 1)));
    }

    #[test]
    fn menu_rain_mp3_padding_and_loop_seam() {
        use super::*;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut assets = SoundAssets::new(AssetSearchPath::open(&path).unwrap());
        let qpath = "sound/japro/rain/rainloop_00.mp3";
        let bytes = assets.load_bytes(qpath).unwrap();
        let raw = decode_sound(bytes.clone()).unwrap();
        let gapless = decode_sound_with_gapless(bytes, true).unwrap();
        let prepared = assets.register_ambient_loop(qpath).unwrap();
        let overlap = gapless.sample_rate.get() as usize / 20;
        assert!(gapless.samples.len() < raw.samples.len(), "MP3 encoder padding must be removed");
        assert_eq!(prepared.samples.len(), gapless.samples.len() - overlap);
        // The wrap now joins adjacent samples from the original head, rather
        // than jumping from the recording's unrelated tail into its head.
        assert!((prepared.samples.last().unwrap() - gapless.samples[overlap - 1]).abs() < 0.000001);
        assert_eq!(prepared.samples[0], gapless.samples[overlap]);
        println!("Menu rain: removed {} MP3 padding frames ({:.1} ms), overlapped {} frames (50 ms)",
            raw.samples.len() - gapless.samples.len(),
            (raw.samples.len() - gapless.samples.len()) as f32 * 1000.0 / gapless.sample_rate.get() as f32,
            overlap);
    }

    #[test]
    #[ignore = "requires DJK_EMOTE_AUDIO_LIBRARY with compiled bundles"]
    fn emote_library_decodes_every_scheduled_track_to_its_declared_length() {
        let dir = std::path::PathBuf::from(std::env::var("DJK_EMOTE_AUDIO_LIBRARY").unwrap());
        let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("djk_fnemote"))).collect();
        paths.sort();
        let mut tracks = 0;
        let mut samples = 0u64;
        for (i, path) in paths.iter().enumerate() {
            let bundle = jka_emotes::Bundle::open_index(path).unwrap();
            let entries = jka_emotes::manifest::parse_manifest(&bundle.manifest).unwrap();
            let mut checked = HashSet::new();
            for event in entries.iter().flat_map(|e| e.audio.iter().chain(e.variants.iter().flat_map(|v| v.audio.iter()))) {
                if let Some(member) = &event.wav {
                    if !checked.insert(member) { continue; }
                    let bytes = bundle.read(member, jka_emotes::MAX_WAV_BYTES).unwrap();
                    let sound = decode_sound(bytes).unwrap_or_else(|e| panic!("{} / {member}: {e}", path.display()));
                    tracks += 1;
                    samples += sound.samples.len() as u64;
                }
            }
            if (i + 1) % 100 == 0 { println!("Decoded {} bundles, {tracks} tracks", i + 1); }
        }
        assert!(tracks > 0);
        println!("Verified {} bundles, {tracks} unique scheduled tracks, {samples} decoded samples", paths.len());
    }
    #[test]
    fn emote_flac_decodes_losslessly_and_bounds_expansion() {
        let raw: Vec<i16> = (0..8000).map(|i| ((i as f32 * 0.11).sin() * 30000.0) as i16).collect();
        let data: Vec<u8> = raw.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut wav = b"RIFF".to_vec();
        wav.extend(((data.len() + 36) as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(8000u32.to_le_bytes()); wav.extend(16000u32.to_le_bytes());
        wav.extend([2, 0, 16, 0]); wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes()); wav.extend(data);
        let flac = jka_emotes::compress_pcm16_mix(&wav).unwrap();
        assert!(flac.len() < wav.len());
        let decoded = decode_sound(flac.clone()).unwrap();
        assert_eq!(decoded.sample_rate.get(), 8000);
        assert_eq!(decoded.samples.len(), raw.len());
        for (a, b) in decoded.samples.iter().zip(raw) { assert!((*a - b as f32 / 32768.0).abs() < 1e-6); }
        let mut corrupt = flac;
        let word = u64::from_be_bytes(corrupt[18..26].try_into().unwrap()) | 0xf_ffff_ffff;
        corrupt[18..26].copy_from_slice(&word.to_be_bytes());
        assert!(decode_sound(corrupt).is_err());
    }
    #[test]
    fn emote_vorbis_is_gapless_and_preserves_declared_sample_count() {
        let raw: Vec<i16> = (0..24379).map(|n| ((n as f32 * 0.041).sin() * 20000.0) as i16).collect();
        let mut wav = b"RIFF".to_vec();
        wav.extend(((raw.len() * 2 + 36) as u32).to_le_bytes()); wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes()); wav.extend([1,0,1,0]);
        wav.extend(22050u32.to_le_bytes()); wav.extend(44100u32.to_le_bytes());
        wav.extend([2,0,16,0]); wav.extend(b"data"); wav.extend((raw.len() as u32 * 2).to_le_bytes());
        wav.extend(raw.iter().flat_map(|n| n.to_le_bytes()));
        let compressed = jka_emotes::compress_pcm16_vorbis(&wav).unwrap();
        assert!(compressed.len() < wav.len() / 4);
        assert_eq!(jka_emotes::audio_frame_count(&compressed).unwrap(), raw.len() as u64);
        let decoded = decode_sound(compressed.clone()).unwrap();
        assert_eq!(decoded.samples.len(), raw.len());
        assert_eq!(decoded.sample_rate.get(), 22050);
        let rms = (decoded.samples.iter().zip(&raw).map(|(a,b)| (*a - *b as f32 / 32768.0).powi(2)).sum::<f32>() / raw.len() as f32).sqrt();
        assert!(rms < 0.05, "encoding error: {rms}");
        assert!(decode_sound(compressed[..compressed.len()-1].to_vec()).is_err());
    }
    #[test]
    fn emote_loop_runs_on_samples_skips_intro_and_keeps_exact_period() {
        let sound = Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.7,0.8,0.1,0.2,0.3,0.4].into(), sample_rate: source::SampleRate::new(8000).unwrap() });
        let gains = Arc::new(Gains::new([1.0;2]));
        let mut source = emote_stereo_source(sound, gains, Some(2));
        assert!(source.total_duration().is_none());
        let frames: Vec<_> = (0..18).map(|_| { let left=source.next().unwrap(); assert_eq!(source.next().unwrap(),left); left }).collect();
        assert_eq!(&frames[..6], &[0.7,0.8,0.1,0.2,0.3,0.4]);
        for cycle in frames[6..].chunks_exact(4) { assert_eq!(cycle, &[0.1,0.2,0.3,0.4]); }
        let pcm = [0.4,0.5,0.6,-0.9,-0.8,-0.7,-0.6,-0.5];
        assert!((loop_seam_sample(&pcm,7,0,4) - pcm[0]).abs() < 1e-6);
        assert_eq!(loop_seam_sample(&pcm,3,0,4),pcm[3]);
    }
    #[test]
    fn emote_music_bus_is_independent_and_updates_playing_voices() {
        let (mut backend,_output)=AudioBackend::offline_at_rate(48_000);
        backend.set_mix(0.,0.5,0.5);backend.set_emote_music_volume(0.8);
        let mut song=request(14);song.origin=SoundOrigin::Local;
        backend.play_emote(song,fixture(),None);
        assert_eq!(backend.voices[0].gains.get(),[0.8;2]);
        backend.set_mix(0.1,0.5,0.5);
        assert_eq!(backend.voices[0].gains.get(),[0.8;2]);
        backend.set_emote_music_volume(0.2);
        assert_eq!(backend.voices[0].gains.get(),[0.2;2]);
        let mut foley=request(15);foley.origin=SoundOrigin::Local;
        backend.play_emote(foley,fixture(),None);
        assert_eq!(backend.voices[1].gains.get(),[0.1;2]);
    }
    #[test]
    fn emote_cache_evicts_nonfavorites_and_keeps_active_sounds() {
        let dir = std::env::temp_dir().join(format!("djk-emote-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut assets = SoundAssets::new(AssetSearchPath::open(&dir).unwrap());
        let prefix = "emotes/.bundles/favorite/";
        crate::host::install(crate::host::Host {
            favorite_emote_asset: |key| key.starts_with("emotes/.bundles/favorite/"),
            ..crate::host::Host::STANDALONE
        });
        let make = || Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.0; 1024].into(), sample_rate: source::SampleRate::new(22050).unwrap() });
        let favorite = format!("{prefix}a.flac");
        let ordinary = "emotes/.bundles/ordinary/a.flac".to_owned();
        let active = "emotes/.bundles/active/a.flac".to_owned();
        let held = make();
        assets.cache.insert(favorite.clone(), make());
        assets.cache.insert(ordinary.clone(), make());
        assets.cache.insert(active.clone(), held.clone());
        assets.emote_usage.extend([(favorite.clone(), 1), (ordinary.clone(), 2), (active.clone(), 0)]);
        assets.cached_samples = MAX_CACHE_SAMPLES - 512; // Account for the ordinary resident SFX pool.
        assets.sample_rate_counts.insert(22050, 3);
        assets.reserve_sound_cache(1000).unwrap();
        assert!(!assets.cache.contains_key(&ordinary));
        assert!(assets.cache.contains_key(&favorite));
        assert!(assets.cache.contains_key(&active));
        std::fs::remove_dir(dir).unwrap();
    }
    use super::*;

    #[cfg(windows)]
    #[test]
    fn eal_identical_loop_assets_keep_independent_emitters() {
        let (mut backend,_output)=AudioBackend::offline_at_rate(48_000);
        let (bus,_scene)=EalBus::mock(backend.listener,Arc::clone(&backend.eal_enabled));backend.eal_bus=Some(bus);
        backend.eal_map=Some(Arc::new(crate::eal_native::tests::fixture(false,0,0.,false,false,true)));
        let pcm=Arc::new(RegisteredSound {legacy_asset: false, legacy_pcm: Default::default(), samples:vec![0.2;1000].into(),sample_rate:std::num::NonZero::new(48000).unwrap()});
        backend.set_loops(vec![
            (LoopRequest{ pitch: None,emitter:1,qpath:"loop.wav".into(),origin:SoundOrigin::Fixed([10.,0.,0.]),volume:1.},pcm.clone()),
            (LoopRequest{ pitch: None,emitter:2,qpath:"loop.wav".into(),origin:SoundOrigin::Fixed([-10.,0.,0.]),volume:1.},pcm)]);
        assert_eq!(backend.loop_voices.len(),2);
        let mut positions=backend.loop_voices.values().map(|v|f32::from_bits(v.gains.environment_source[0].load(Ordering::Relaxed))).collect::<Vec<_>>();
        positions.sort_by(f32::total_cmp);assert_eq!(positions,[-10.,10.]);
    }

    #[cfg(windows)]
    #[test]
    fn eal_overflow_emitters_keep_merged_audio_instead_of_disappearing() {
        let (mut backend,_output)=AudioBackend::offline_at_rate(48_000);
        let (bus,_scene)=EalBus::mock(backend.listener,Arc::clone(&backend.eal_enabled));backend.eal_bus=Some(bus);
        backend.eal_map=Some(Arc::new(crate::eal_native::tests::fixture(false,0,0.,false,false,true)));
        let pcm=Arc::new(RegisteredSound {legacy_asset: false, legacy_pcm: Default::default(), samples:vec![0.2;1000].into(),sample_rate:std::num::NonZero::new(48000).unwrap()});
        backend.set_loops((0..66).map(|i|(LoopRequest{ pitch: None,emitter:i,qpath:"loop.wav".into(),origin:SoundOrigin::Fixed([10.+i as f32,0.,0.]),volume:1.},pcm.clone())).collect());
        assert_eq!(backend.loop_voices.len(),65);
        assert_eq!(backend.loop_voices.values().filter(|v|v.wet_player.is_some()).count(),64);
        let fallback=&backend.loop_voices["loop.wav"];
        assert!(fallback.wet_player.is_none());assert!(fallback.gains.get().iter().any(|g|*g>0.));
        assert_eq!(backend.info().eal_fallback_loops,1);
        for i in 0..2 { assert!(backend.loop_voices.values().map(|v|v.gains.get()[i]).sum::<f32>()<=backend.effects_volume+0.00001); }
        backend.reconnect_eal_sends();assert!(backend.loop_voices["loop.wav"].wet_player.is_none());
    }

    #[test]
    fn eal_loop_sends_keep_normal_pitch_through_timescale_and_pause() {
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        let (bus, _wet_output) = EalBus::mock(backend.listener, Arc::clone(&backend.eal_enabled));
        backend.eal_bus = Some(bus);
        backend.set_rate(0.25);
        backend.set_eal_enabled(true);
        let sound = Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.2; 1000].into(), sample_rate: std::num::NonZero::new(48000).unwrap() });
        backend.set_loops(vec![(LoopRequest { pitch: None, emitter: 0, qpath: "loop.wav".into(),
            origin: SoundOrigin::Fixed([100.0, 0.0, 0.0]), volume: 1.0 }, sound)]);
        let voice = &backend.loop_voices["loop.wav"];
        assert_eq!(voice.player.speed(), 1.0);
        assert_eq!(voice.wet_player.as_ref().unwrap().speed(), 1.0);
        backend.set_rate(0.5);
        assert_eq!(backend.loop_voices["loop.wav"].wet_player.as_ref().unwrap().speed(), 1.0);
        backend.set_rate(0.0);
        assert!(backend.loop_voices["loop.wav"].wet_player.as_ref().unwrap().is_paused());
        backend.set_rate(1.5);
        assert!(!backend.loop_voices["loop.wav"].wet_player.as_ref().unwrap().is_paused());
        assert_eq!(backend.loop_voices["loop.wav"].wet_player.as_ref().unwrap().speed(), 1.0);
    }

    #[test]
    fn eal_first_activation_reconnects_loop_and_toggle_preserves_its_clock() {
        let (mut backend, mut output) = AudioBackend::offline_at_rate(48_000);
        let sound = Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.2; 1000].into(), sample_rate: std::num::NonZero::new(48000).unwrap() });
        backend.set_loops(vec![(LoopRequest { pitch: None, emitter: 0, qpath: "loop.wav".into(),
            origin: SoundOrigin::Fixed([100.0, 0.0, 0.0]), volume: 1.0 }, sound)]);
        assert!(backend.loop_voices["loop.wav"].wet_player.is_none());
        let (bus, mut wet_output) = EalBus::mock(backend.listener, Arc::clone(&backend.eal_enabled));
        backend.eal_bus = Some(bus);
        backend.set_eal_enabled(true);
        assert!(backend.loop_voices["loop.wav"].wet_player.is_some());
        for _ in 0..2000 { output.next(); wet_output.next(); }
        let before = backend.loop_voices["loop.wav"].wet_player.as_ref().unwrap().get_pos();
        assert!(before > Duration::ZERO);
        backend.set_eal_enabled(false);
        for _ in 0..2000 { output.next(); wet_output.next(); }
        backend.set_eal_enabled(true);
        let after = backend.loop_voices["loop.wav"].wet_player.as_ref().unwrap().get_pos();
        assert!(after >= before, "toggle recreated/restarted the continuing loop");
        assert!(wet_output.by_ref().take(1000).any(|v| v.abs() > 0.001));
    }

    #[test]
    fn eal_late_send_waits_for_actual_pcm_position_and_local_sounds_have_no_send() {
        let sound = Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: (0..1000).map(|i| i as f32 / 1000.0).collect::<Vec<_>>().into(), sample_rate: std::num::NonZero::new(48000).unwrap() });
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        let (bus, _wet_output) = EalBus::mock(backend.listener, Arc::clone(&backend.eal_enabled));
        backend.eal_bus = Some(bus);
        backend.set_eal_enabled(true);
        let mut local = request(0); local.origin = SoundOrigin::Local;
        backend.play(local, sound);
        assert!(backend.voices[0].wet_player.is_none());
    }

    fn fixture() -> Arc<RegisteredSound> {
        // A real PCM WAV exercises decoding without copyrighted game assets.
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF"); wav.extend_from_slice(&40u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt "); wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&48000u32.to_le_bytes()); wav.extend_from_slice(&96000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes()); wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data"); wav.extend_from_slice(&4u32.to_le_bytes());
        wav.extend_from_slice(&16384i16.to_le_bytes()); wav.extend_from_slice(&(-16384i16).to_le_bytes());
        Arc::new(decode_sound(wav).unwrap())
    }

    fn request(channel: i32) -> SoundRequest {
        SoundRequest { qpath: "test.wav".into(), entity: 2, channel, origin: SoundOrigin::Entity([0.0, -100.0, 0.0]) }
    }

    #[test]
    fn wav_decode_and_openjk_attenuation_pan_and_local_rules() {
        let sound = fixture();
        assert_eq!(&*sound.samples, &[0.5, -0.5]);
        let listener = Listener { entity: 0, origin: [0.0; 3], ahead: [1.0, 0.0, 0.0], up: [0.0, 0.0, 1.0], left: [0.0, 1.0, 0.0] };
        assert_eq!(sound_gains(&request(0), listener, 1.0, 1.0, 0.5), [0.0, 1.0]);
        let mut req = request(0);
        req.origin = SoundOrigin::Entity([0.0, 100.0, 0.0]);
        assert_eq!(sound_gains(&req, listener, 1.0, 1.0, 0.5), [1.0, 0.0]);
        req.origin = SoundOrigin::Entity([2000.0, 0.0, 0.0]);
        assert_eq!(sound_gains(&req, listener, 1.0, 1.0, 0.5), [0.0, 0.0]);
        req.origin = SoundOrigin::Local;
        assert_eq!(sound_gains(&req, listener, 0.5, 1.0, 0.5), [0.375, 0.375]);
        req.origin = SoundOrigin::Entity([2000.0, 0.0, 0.0]); req.entity = 0;
        assert_eq!(sound_gains(&req, listener, 0.5, 1.0, 0.5), [0.375, 0.375]);
        assert!(decode_sound(b"bad wav".to_vec()).is_err());
    }

    #[test]
    fn steam_direct_filter_crossfade_is_sample_continuous() {
        let mut mix = 0.0;
        let step = 1.0 / (STEAM_AUDIO_DIRECT_CROSSFADE_SECONDS * 48_000.0);

        // An intentionally extreme dry/wet difference makes a hard switch easy
        // to detect. The first activation sample must remain exactly dry and
        // subsequent samples can move only by the configured ramp step.
        let first = crossfade_direct_sample(1.0, -1.0, &mut mix, 1.0, step);
        let second = crossfade_direct_sample(1.0, -1.0, &mut mix, 1.0, step);
        assert_eq!(first, 1.0);
        assert!((second - first).abs() <= 2.0 * step + f32::EPSILON);

        // The reverse transition also starts from the existing wet mix rather
        // than snapping back to dry at the block boundary.
        mix = 1.0;
        let first_fade_out = crossfade_direct_sample(1.0, -1.0, &mut mix, 0.0, step);
        assert_eq!(first_fade_out, -1.0);
        assert!(mix < 1.0);
    }

    #[test]
    fn environmental_result_is_atomically_published_without_steam_distance_attenuation() {
        let gains = Gains::new([0.5, 0.5]);
        assert!(gains.environment_params().is_none());
        gains.set_environment_source([10.0, 20.0, 30.0], true);
        assert_eq!(gains.environment_source(), Some([10.0, 20.0, 30.0]));
        gains.set_environment_result(0.25, 2, [0.9, 0.6, 0.2]);
        let params = gains.environment_params().expect("published direct params");
        assert!(params.distance_attenuation.is_none());
        assert!(params.air_absorption.is_none());
        assert!(params.directivity.is_none());
        assert_eq!(params.occlusion, Some(0.25));
        match params.transmission {
            Some(Transmission::FrequencyDependent(values)) => {
                assert_eq!(values.0, [0.9, 0.6, 0.2]);
            }
            other => panic!("unexpected transmission mode: {other:?}"),
        }
        gains.set_environment_source([0.0; 3], false);
        assert!(gains.environment_source().is_none());
        assert!(gains.environment_params().is_none());
    }

    #[test]
    fn hrtf_direction_uses_final_listener_axes_without_changing_openjk_gain() {
        let listener = Listener {
            entity: 0,
            origin: [0.0; 3],
            ahead: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            left: [0.0, 1.0, 0.0],
        };
        let right = spatialize_detail([0.0, -100.0, 0.0], listener, CHAN_AUTO, 0.5);
        assert_eq!(right.stereo, [0.0, 1.0]);
        assert!((right.mono - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert_eq!(right.direction, [1.0, 0.0, 0.0]);
        assert!(right.hrtf_spatializable);

        let front = spatialize_detail([100.0, 0.0, 0.0], listener, CHAN_AUTO, 0.5);
        assert_eq!(front.stereo, [0.5, 0.5]);
        assert_eq!(front.mono, 0.5);
        assert_eq!(front.direction, [0.0, 0.0, -1.0]);

        let above = spatialize_detail([0.0, 0.0, 100.0], listener, CHAN_AUTO, 0.5);
        assert_eq!(above.direction, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn openjk_voice_volume_separation_and_channel_stomp_rules() {
        let listener = Listener { entity: 0, origin: [0.0; 3], ahead: [1.0, 0.0, 0.0], up: [0.0, 0.0, 1.0], left: [0.0, 1.0, 0.0] };
        let mut voice = request(3);
        voice.origin = SoundOrigin::Local;
        assert_eq!(sound_gains(&voice, listener, 0.1, 0.8, 0.5), [0.6, 0.6]);

        let mut menu = request(11);
        menu.origin = SoundOrigin::Local;
        assert_eq!(sound_gains(&menu, listener, 0.5, 0.8, 0.5), [0.5, 0.5]);

        let positional = request(0);
        assert_eq!(sound_gains(&positional, listener, 1.0, 1.0, 1.0), [1.0, 1.0]);
        assert!(channels_stomp(3, 4));
        assert!(channels_stomp(4, 12));
        assert!(channels_stomp(2, 2));
        assert!(!channels_stomp(2, 3));
    }

    #[test]
    fn jk2mv_software_attenuation_local_gain_and_voice_slider() {
        let listener = Listener { entity: 0, origin: [0.0; 3], ahead: [1.0, 0.0, 0.0], up: [0.0, 0.0, 1.0], left: [0.0, 1.0, 0.0] };
        let mut weapon = request(2);
        weapon.origin = SoundOrigin::Local;
        assert_eq!(sound_spatialization_mode(&weapon, listener, 0.8, 0.4, 0.25, true).stereo, [0.8, 0.8]);
        let mut voice = request(3);
        voice.origin = SoundOrigin::Local;
        assert_eq!(sound_spatialization_mode(&voice, listener, 0.8, 0.4, 0.25, true).stereo, [0.4, 0.4]);
        // The legacy PCM path must also keep the voice slider independent.
        let gains = Gains::new([0.0; 2]);
        for jk2 in [false, true] {
            set_legacy_oneshot_gain(&gains, &voice, listener, 0.0, 0.5, 0.25, jk2, 1.0);
            let voice_paint = gains.legacy_paint();
            assert!(voice_paint[0] > 0);
            set_legacy_oneshot_gain(&gains, &voice, listener, 1.0, 0.5, 0.25, jk2, 1.0);
            assert_eq!(gains.legacy_paint(), voice_paint);
            set_legacy_oneshot_gain(&gains, &weapon, listener, 0.0, 1.0, 0.25, jk2, 1.0);
            assert_eq!(gains.legacy_paint(), [0; 2]);
        }
        // JK2MV software spatializes all positional channels alike.
        for channel in [0, 2, 3, 4, 10, 12] {
            let at_80 = spatialize_detail_mode([80.0, 0.0, 0.0], listener, channel, 0.8, true);
            assert_eq!(at_80.stereo, [0.5, 0.5]);
            let at_580 = spatialize_detail_mode([580.0, 0.0, 0.0], listener, channel, 0.8, true);
            assert!((at_580.stereo[0] - 0.3).abs() < 1e-6);
        }
        assert!(channels_stomp_mode(3, 3, true));
        assert!(!channels_stomp_mode(3, 4, true));
        assert!(channels_stomp_mode(3, 4, false));
    }

    /// A mono 16-bit PCM WAV of a constant value, `frames` long at 8 kHz.
    fn wav_bytes(value: i16, frames: u32) -> Arc<[u8]> {
        let data_len = frames * 2;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&8000u32.to_le_bytes());
        bytes.extend_from_slice(&16000u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for _ in 0..frames {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        Arc::from(bytes)
    }

    #[test]
    fn music_plays_its_intro_then_loops_and_fades_when_replaced() {
        let (mut backend, mut output) = AudioBackend::offline_at_rate(48_000);
        backend.set_music_level(1.0);
        backend.start_music(Some(wav_bytes(16384, 400)), wav_bytes(-16384, 400)).unwrap();
        assert!(backend.music_playing());
        // Fade in from silence, then the positive intro reaches the mixer.
        let intro: Vec<f32> = output.by_ref().take(2 * 48_000).collect();
        assert!(intro[0].abs() < 0.001, "starts (near) silent and fades in");
        assert!(intro.iter().any(|&sample| sample > 0.01), "intro audible");
        // 400 frames at 8 kHz is 50 ms: long finished. The loop must be chained on.
        backend.frame(backend.listener, std::iter::empty());
        assert!(backend.music.as_ref().is_some_and(|voice| voice.pending_loop.is_none()), "loop took over");
        let looped: Vec<f32> = output.by_ref().take(4 * 48_000).collect();
        assert!(looped.iter().any(|&sample| sample < -0.01), "loop audible and repeating past its own length");
        // Replacing the track fades the old one rather than cutting it.
        backend.stop_music();
        assert!(!backend.music_playing());
        assert!(backend.music_retiring.iter().all(|(_, control)| control.stopping.load(Ordering::Relaxed)));
    }

    #[test]
    fn offline_mixer_outputs_pcm_and_tracks_entity_movement() {
        let (mut backend, mut output) = AudioBackend::offline_at_rate(48_000);
        backend.set_mix(1.0, 1.0, 0.5);
        backend.play(request(0), fixture());
        let mixed: Vec<_> = output.by_ref().take(4).collect();
        assert_eq!(mixed, vec![0.0, 255.0 / 512.0, 0.0, -255.0 / 512.0]);
        backend.play(request(0), fixture());
        backend.frame(backend.listener, [(2, [0.0, 100.0, 0.0])].into_iter());
        assert_eq!(backend.voices.last().unwrap().gains.get(), [1.0, 0.0]);
        assert_eq!(backend.info().largest_gain_step, 1.0);
    }

    #[test]
    fn full_listener_pool_still_accepts_remote_sound_like_reference() {
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        let sound = Arc::new(RegisteredSound {
            legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.05; 48_000].into(), sample_rate: std::num::NonZero::new(48_000).unwrap(),
        });
        // Every voice is the listener's: the oldest is a SoundOrigin::Local
        // notification on the 1023 sentinel, the rest are on listener.entity.
        for i in 0..MAX_VOICES {
            let mut local = request(0);
            local.entity = if i == 0 { 1023 } else { backend.listener.entity };
            local.origin = if i == 0 { SoundOrigin::Local } else { SoundOrigin::Entity([0.0; 3]) };
            local.qpath = format!("local-{i}.wav");
            backend.play(local, Arc::clone(&sound));
        }
        assert_eq!(backend.voices.len(), MAX_VOICES);
        let mut remote = request(0);
        remote.qpath = "saberhitwall.wav".into();
        backend.play(remote, Arc::clone(&sound));
        // S_PickChannel never refuses a sound; with no eligible channel it
        // kicks firstToDie's initial slot (the oldest voice here).
        assert_eq!(backend.voices.len(), MAX_VOICES);
        assert_eq!(backend.info().capacity_kicks, 1);
        assert!(!backend.voices.iter().any(|voice| voice.request.qpath == "local-0.wav"));
        assert!(backend.voices.iter().any(|voice| voice.request.qpath == "saberhitwall.wav"));
    }

    #[test]
    fn full_pool_listener_sound_kicks_oldest_of_any_owner() {
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        let sound = Arc::new(RegisteredSound {
            legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.05; 48_000].into(), sample_rate: std::num::NonZero::new(48_000).unwrap(),
        });
        for i in 0..MAX_VOICES {
            let mut voice = request(0);
            // Oldest is the listener's own; the protection only filters
            // requests that do not belong to the listener.
            voice.entity = if i == 0 { backend.listener.entity } else { (i + 1) as u16 };
            voice.qpath = format!("voice-{i}.wav");
            backend.play(voice, Arc::clone(&sound));
        }
        let mut announcer = request(0);
        announcer.entity = 1023;
        announcer.origin = SoundOrigin::Local;
        announcer.qpath = "announcer.wav".into();
        backend.play(announcer, Arc::clone(&sound));
        assert!(!backend.voices.iter().any(|voice| voice.request.qpath == "voice-0.wav"));
        assert!(backend.voices.iter().any(|voice| voice.request.qpath == "voice-1.wav"));
        assert!(backend.voices.iter().any(|voice| voice.request.qpath == "announcer.wav"));
    }

    #[test]
    fn full_voice_pool_kicks_oldest_remote_before_any_local_voice() {
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        let sound = Arc::new(RegisteredSound {
            legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.05; 48_000].into(), sample_rate: std::num::NonZero::new(48_000).unwrap(),
        });
        let mut local = request(0);
        local.entity = 1023;
        local.origin = SoundOrigin::Local;
        local.qpath = "ui-notification.wav".into();
        backend.play(local, Arc::clone(&sound));
        for i in 0..MAX_VOICES - 1 {
            let mut remote = request(0);
            remote.entity = (i + 1) as u16;
            remote.qpath = format!("remote-{i}.wav");
            backend.play(remote, Arc::clone(&sound));
        }
        let mut incoming = request(0);
        incoming.entity = 600;
        incoming.qpath = "saberhitwall.wav".into();
        backend.play(incoming, Arc::clone(&sound));
        assert!(backend.voices.iter().any(|voice| voice.request.qpath == "ui-notification.wav"));
        assert!(!backend.voices.iter().any(|voice| voice.request.qpath == "remote-0.wav"));
        assert!(backend.voices.iter().any(|voice| voice.request.qpath == "saberhitwall.wav"));
        assert_eq!(backend.info().capacity_kicks, 1);
        assert_eq!(backend.info().last_capacity_kick.as_deref(), Some("saberhitwall.wav replaced remote-0.wav"));
        backend.clear();
        assert_eq!(backend.info().capacity_kicks, 0);
        assert_eq!(backend.info().last_capacity_kick, None);
    }

    #[test]
    fn saber_wall_hits_share_one_weapon_channel() {
        // S_StartSound(endpos, -1, CHAN_WEAPON) from every player's blade:
        // each wall hit stomps the previous one instead of stacking.
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        let sound = Arc::new(RegisteredSound {
            legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.05; 48_000].into(), sample_rate: std::num::NonZero::new(48_000).unwrap(),
        });
        for jk2 in [true, false] {
            backend.set_jk2_mode(jk2);
            backend.clear();
            for i in 0..10 {
                let hit = SoundRequest {
                    qpath: format!("sound/weapons/saber/saberhitwall{}.wav", i % 3 + 1),
                    entity: 1023,
                    channel: 2,
                    origin: SoundOrigin::Fixed([i as f32 * 16.0, 0.0, 0.0]),
                };
                backend.play(hit, Arc::clone(&sound));
            }
            assert_eq!(backend.voices.len(), 1, "jk2={jk2}");
            assert_eq!(backend.info().channel_replacements, 9, "jk2={jk2}");
        }
    }

    #[test]
    fn channel_replacement_and_chan_auto_overlap_remain_legacy_compatible() {
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        let sound = Arc::new(RegisteredSound {
            legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.05; 48_000].into(), sample_rate: std::num::NonZero::new(48_000).unwrap(),
        });
        backend.set_jk2_mode(true);
        backend.play(request(2), Arc::clone(&sound));
        backend.play(request(2), Arc::clone(&sound));
        assert_eq!(backend.voices.len(), 1);
        assert_eq!(backend.info().channel_replacements, 1);
        backend.play(request(0), Arc::clone(&sound));
        backend.play(request(0), Arc::clone(&sound));
        assert_eq!(backend.voices.len(), 3);
        assert_eq!(backend.info().channel_replacements, 1);
        assert_eq!(backend.info().capacity_kicks, 0);
    }

    #[test]
    fn channels_pause_speed_and_stop_have_explicit_lifetimes() {
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        backend.play(request(2), fixture());
        backend.play(request(2), fixture());
        assert_eq!(backend.voices.len(), 1);
        backend.play(request(0), fixture()); backend.play(request(0), fixture());
        assert_eq!(backend.voices.len(), 3);
        backend.play(request(10), fixture()); backend.play(request(10), fixture());
        assert_eq!(backend.voices.len(), 5);
        backend.set_rate(0.0);
        assert!(backend.voices.iter().all(|voice| voice.player.is_paused()));
        backend.set_rate(2.0);
        assert!(backend.voices.iter().all(|voice| !voice.player.is_paused() && voice.player.speed() == 2.0));
        backend.clear();
        assert!(backend.voices.is_empty());
    }

    #[test]
    fn selected_mixer_rate_is_the_legacy_pcm_clock() {
        assert_eq!(mix_rate_for_khz(0, false), 44_100);
        assert_eq!(mix_rate_for_khz(0, true), 44_100);
        for (khz, rate) in [(11, 11_025), (22, 22_050), (44, 44_100), (48, 48_000)] {
            for jk2 in [false, true] {
                assert_eq!(mix_rate_for_khz(khz, jk2), rate);
            }
        }
        // A real 22 kHz game bus consumes 22 kHz PCM once per frame,
        // with no intermediate 44 kHz duplicate-sample stage.
        let (mixer, mut output) = native_mixer::mixer(std::num::NonZero::new(22050).unwrap());
        let sound = Arc::new(RegisteredSound { legacy_asset: true, legacy_pcm: Default::default(),
            samples: vec![0.25, -0.25].into(), sample_rate: std::num::NonZero::new(22050).unwrap() });
        let _player = mixer.connect(LegacySource::new(sound, Arc::new(Gains::new([1.0, 0.0])),
            &mixer, 22_050, false), true);
        assert_eq!(output.by_ref().take(4).collect::<Vec<_>>(), [0.25, 0.0, -0.25, 0.0]);
        assert_eq!(mixer.frames(), 2);
        let (backend, _) = AudioBackend::offline_at_rate(22_050);
        assert_eq!(backend.info().sample_rate, 22_050);
        let (capture, _) = backend.offline_like();
        assert_eq!(capture.info().sample_rate, 22_050);
    }

    #[test]
    fn legacy_voice_eligibility_does_not_depend_on_acoustic_flags() {
        let (mut backend, _output) = AudioBackend::offline_at_rate(44_100);
        backend.steam_audio_enabled = true; // runtime deliberately unavailable
        backend.eal_enabled.store(true, Ordering::Relaxed);
        let sound = Arc::new(RegisteredSound { legacy_asset: true, legacy_pcm: Default::default(),
            samples: vec![0.25; 256].into(), sample_rate: std::num::NonZero::new(22050).unwrap() });
        backend.play(request(0), sound);
        assert!(backend.voices[0].player.is_legacy());
        assert!(!backend.voices[0].steam_audio_capable);
    }

    #[test]
    fn registered_legacy_pcm_is_shared_and_rebuilt_on_rate_change() {
        let sound = RegisteredSound { legacy_asset: true, legacy_pcm: Default::default(),
            samples: vec![0.25, -0.25, 0.5].into(), sample_rate: std::num::NonZero::new(22050).unwrap() };
        let a = sound.prepare_legacy_pcm(44_100);
        assert_eq!(&*a.samples, &[8192, 8192, -8192, -8192, 16384, 16384]);
        assert!(Arc::ptr_eq(&a, &sound.prepare_legacy_pcm(44_100)));
        let b = sound.prepare_legacy_pcm(22_050);
        assert_eq!(&*b.samples, &[8192, -8192, 16384]);
        assert!(!Arc::ptr_eq(&a, &b));
    }

    #[test]
    fn legacy_source_uses_fixed_point_wav_selection_and_hard_transfer() {
        let (mixer, mut output) = native_mixer::mixer(std::num::NonZero::new(44100).unwrap());
        let sound = Arc::new(RegisteredSound { legacy_asset: true, legacy_pcm: Default::default(), samples: vec![0.25, -0.25].into(), sample_rate: std::num::NonZero::new(22050).unwrap() });
        let gains = Arc::new(Gains::new([1.0, 0.0]));
        let player = mixer.connect(LegacySource::new(sound, gains, &mixer, 44100, false), true);
        let frames: Vec<_> = output.by_ref().take(8).collect();
        assert_eq!(frames, [0.25, 0.0, 0.25, 0.0, -0.25, 0.0, -0.25, 0.0]);
        player.stop();
        assert_eq!(output.next(), Some(0.0));
        assert_eq!(legacy_transfer(1.5), 32767.0 / 32768.0);
        assert_eq!(legacy_transfer(-1.5), -1.0);
    }

    #[test]
    fn hard_panned_voice_onset_is_not_read_as_mono_by_the_mixer() {
        // Regression: connect-then-append let the mixer size its converter from
        // the empty queue (mono), smearing the first 512 samples across L/R.
        let (mut backend, mut output) = AudioBackend::offline_at_rate(48_000);
        backend.set_mix(1.0, 1.0, 0.5);
        let sound = Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.25; 2048].into(), sample_rate: std::num::NonZero::new(48000).unwrap() });
        backend.play(request(0), sound); // entity at -Y: fully right at separation 0.5
        let mixed: Vec<f32> = output.by_ref().take(2048).collect();
        assert!(mixed.chunks(2).all(|frame| frame == [0.0, 0.25]), "onset leaked into left channel");
    }

    #[test]
    fn loops_merge_per_sfx_share_a_cycle_and_fade_when_dropped() {
        let (mut backend, _output) = AudioBackend::offline_at_rate(48_000);
        backend.set_mix(0.5, 1.0, 0.5);
        let hum = Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: vec![0.1; 4410].into(), sample_rate: std::num::NonZero::new(44100).unwrap() });
        let at = |qpath: &str, origin| (LoopRequest { pitch: None, emitter: 0, qpath: qpath.into(), origin, volume: 1.0 }, Arc::clone(&hum));
        // Two sabers humming at the listener plus one hard right: one channel.
        backend.set_loops(vec![
            at("hum.wav", SoundOrigin::Local),
            at("hum.wav", SoundOrigin::Local),
            at("hum.wav", SoundOrigin::Fixed([0.0, -100.0, 0.0])),
            at("mover.wav", SoundOrigin::Fixed([0.0, 100.0, 0.0])),
        ]);
        assert_eq!(backend.info().active_loops, 2);
        assert_eq!(backend.info().loop_requests, 4);
        // Local: dot 0 -> 0.5 per ear each; right source adds 1.0 right.
        // Sums clamp at SOUND_MAXVOL before s_volume (0.5) is applied, and
        // the listener-owned 0.75 one-shot scale does not apply.
        assert_eq!(backend.loop_voices["hum.wav"].gains.get(), [0.5, 0.5]);
        assert_eq!(backend.loop_voices["mover.wav"].gains.get(), [0.5, 0.0]);

        let dropped = Arc::clone(&backend.loop_voices["mover.wav"].gains);
        backend.set_loops(vec![at("hum.wav", SoundOrigin::Local)]);
        assert_eq!(backend.info().active_loops, 1);
        assert!(dropped.stopping.load(Ordering::Relaxed), "dropped loop must fade, not cut");
        assert_eq!(backend.loop_voices["hum.wav"].gains.get(), [0.25, 0.25]);

        backend.clear();
        assert_eq!(backend.info().active_loops, 0);
    }

    #[test]
    fn looping_source_wraps_on_frame_boundaries_and_glides_in() {
        let sound = Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: vec![1.0, 0.5, 0.25].into(), sample_rate: std::num::NonZero::new(48000).unwrap() });
        let gains = Arc::new(Gains::new([1.0, 1.0]));
        let mut source = StereoSource::looping(Arc::clone(&sound), Arc::clone(&gains), 4); // 4 % 3 = frame 1
        assert_eq!(source.current_span_len(), None);
        assert_eq!(source.total_duration(), None);
        let out: Vec<f32> = source.by_ref().take(2 * 3000).collect();
        assert!(out[0] > 0.0 && out[0] < 0.01, "loop must glide in, got {}", out[0]);
        // Stays stereo-aligned across many wraps: L == R every frame.
        assert!(out.chunks(2).all(|frame| frame[0] == frame[1]));
        assert!(source.next().is_some(), "a loop never ends on its own");
    }

    #[test]
    fn gain_changes_glide_and_stops_fade_instead_of_stepping() {
        let sound = Arc::new(RegisteredSound { legacy_asset: false, legacy_pcm: Default::default(), samples: vec![1.0; 4800].into(), sample_rate: std::num::NonZero::new(48000).unwrap() });
        let gains = Arc::new(Gains::new([1.0, 1.0]));
        let mut source = StereoSource::new(Arc::clone(&sound), Arc::clone(&gains));
        assert_eq!(source.by_ref().take(2).collect::<Vec<_>>(), vec![1.0, 1.0]);

        // A hard pan (one frame's target step of 1.0) must ramp, not jump.
        gains.set([0.0, 1.0]);
        let left: Vec<f32> = source.by_ref().take(4800).step_by(2).collect();
        assert!(left[0] > 0.99, "first sample after a step moved too far: {}", left[0]);
        assert!(left.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] < 0.01));
        assert!(*left.last().unwrap() < 0.02, "glide never approached target");

        // A stomp/steal fades out within STOP_FADE_SECONDS and then ends.
        gains.stopping.store(true, Ordering::Relaxed);
        let tail: Vec<f32> = source.by_ref().skip(1).step_by(2).collect();
        assert!(tail.len() <= (STOP_FADE_SECONDS * 48000.0) as usize + 1);
        assert!(tail.windows(2).all(|w| w[1] <= w[0]));
        assert_eq!(source.current_span_len(), Some(0));
    }

    /// Every stock `sound/` file must decode to at least one sample (regression
    /// for gapless trimming emptying short MP3s). Slow; ignored by default.
    #[test]
    #[ignore = "requires JKA_TEST_BASE with stock assets"]
    fn every_stock_sound_decodes_to_samples() {
        let base = std::env::var_os("JKA_TEST_BASE").expect("set JKA_TEST_BASE");
        let mut assets = AssetSearchPath::open(std::path::Path::new(&base)).unwrap();
        let names: Vec<String> = assets
            .names()
            .filter(|name| {
                let lower = name.to_ascii_lowercase();
                (lower.starts_with("sound/") || lower.starts_with("music/"))
                    && (lower.ends_with(".wav") || lower.ends_with(".mp3"))
            })
            .map(str::to_owned)
            .collect();
        let mut failures: Vec<String> = Vec::new();
        let mut ok = 0usize;
        for name in &names {
            let Ok(Some(asset)) = assets.read(name, MAX_SOUND_BYTES) else { continue };
            match decode_sound(asset.bytes) {
                Ok(_) => ok += 1,
                Err(error) => failures.push(format!("{name}: {error}")),
            }
        }
        println!("decoded {ok}/{} stock sounds; {} failures", names.len(), failures.len());
        for failure in failures.iter().take(40) {
            println!("  {failure}");
        }
        assert!(failures.len() * 200 < names.len(), "too many undecodable stock sounds");
    }

    #[test]
    #[ignore = "requires JKA_TEST_BASE with stock WAV/MP3 assets"]
    fn stock_wav_mp3_cache_and_mixer() {
        let base = std::env::var_os("JKA_TEST_BASE").expect("set JKA_TEST_BASE");
        let mut cache = SoundAssets::new(AssetSearchPath::open(std::path::Path::new(&base)).unwrap());
        let wav = cache.register("sound/weapons/saber/saberon.wav").unwrap();
        let again = cache.register("sound/weapons/saber/saberon.wav").unwrap();
        assert!(Arc::ptr_eq(&wav, &again));
        let mp3 = cache.register("sound/weapons/force/jump.mp3").unwrap();
        assert!(!mp3.samples.is_empty());
        let (mut backend, mut output) = AudioBackend::offline_at_rate(48_000);
        backend.play(SoundRequest { origin: SoundOrigin::Local, ..request(0) }, mp3);
        assert!(output.by_ref().take(48000).any(|sample| sample.abs() > 0.0001));
    }

    #[test]
    #[ignore = "opens the default audio device and plays 200ms of quiet stock SFX; needs JKA_TEST_BASE"]
    fn windows_audio_device_smoke() {
        let base = std::env::var_os("JKA_TEST_BASE").expect("set JKA_TEST_BASE");
        let mut cache = SoundAssets::new(AssetSearchPath::open(std::path::Path::new(&base)).unwrap());
        let sound = cache.register("sound/weapons/force/jump.mp3").unwrap();
        let mut backend = AudioBackend::open(false, true, true).expect("audio output device");
        backend.set_mix(0.02, 0.02, 0.5);
        backend.play(SoundRequest { origin: SoundOrigin::Local, ..request(0) }, sound);
        std::thread::sleep(Duration::from_millis(200));
        backend.clear();
    }
}
