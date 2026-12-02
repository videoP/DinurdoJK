//! Static BSP EchoField fallback. Only the geometry worker performs queries.
use crate::audio::{decode_sound, RegisteredSound};
use crate::eal_native::{EchoFrame, EchoPath, EchoVoice, SceneFrame, ECHO_PATHS, MAX_SOURCES};
use jka_echofield::{
    geometry::{from_upstream, to_upstream, JKA_UNITS_PER_METER},
    motion::doppler_ratio,
    procedural::Category,
    profile::{self, Profiler},
    propagation::{self, Config, Source},
    reverb,
    soundscape::{self, Soundscape},
    world::{BspWorld, Contact},
};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

// SPR's default updateMovingSounds is false. New voices still require an
// evaluation. Cap the host's work per tick without reducing rays or bounces.
const NEW_VOICES_PER_TICK: usize = 8;
#[derive(Clone, Copy, Default)]
struct Voice {
    id: u64,
    position: [f32; 3],
    max_distance: f32,
}
/// `s_positionalAudioDebug` in Echofield mode, in JKA units: what the
/// runtime traced for the room around the listener and for each source.
#[derive(Clone, Copy, Debug, Default)]
pub struct EchoDebugTap {
    pub position: [f32; 3],
    pub energy: f32,
    /// Bounce: 1 the first wall a ray from the listener met.
    pub order: i32,
    /// 0 hard, 1 soft, 2 foliage, 3 wood, 4 default.
    pub material: u8,
}
#[derive(Clone, Debug, Default)]
pub struct EchoDebugVoice {
    pub id: u64,
    /// Wall it went through on the straight way (blocks, upstream units).
    pub occlusion: f32,
    /// Where it is heard from when rerouted round a corner.
    pub heard_from: Option<[f32; 3]>,
    pub paths: Vec<EchoDebugPath>,
    pub arrival_candidates: usize,
    pub direction_candidates: usize,
    pub reused_bridges: usize,
    /// Raw accepted paths, independent of the native playback budget.
    pub contributions: Arc<[EchoDebugContribution]>,
    pub guided_rays: usize,
    pub rays: Arc<[EchoDebugRay]>,
    /// Where the straight way to the listener meets walls, with material.
    pub walls: Vec<([f32; 3], u8)>,
    /// What OpenAL Soft gets for it: direct gain and highs, and its send to
    /// each of the four reverb slots.
    pub direct_gain: f32,
    pub direct_cutoff: f32,
    pub send_gain: [f32; 4],
}
#[derive(Clone, Debug)]
pub struct EchoDebugPath {
    /// Playback direction displayed at the sound's distance.
    pub from: [f32; 3],
    pub gain: f32,
    pub delay: f32,
}
#[derive(Clone, Debug)]
pub struct EchoDebugContribution {
    pub weight: f64,
    pub is_direct: bool,
    pub contributes_direction: bool,
    pub selected_route: bool,
    /// Exact source/bounces/listener from the cached geometry evaluation.
    pub route: Box<[[f32; 3]]>,
}
#[derive(Clone, Debug)]
pub struct EchoDebugRay {
    pub points: Vec<[f32; 3]>,
    pub guided: bool,
    pub escaped: bool,
}
#[derive(Clone, Debug)]
pub struct EchoDebugProbe {
    pub origin: [f32; 3],
    pub hits: Vec<EchoDebugTap>,
    pub escaped_to: Option<[f32; 3]>,
    pub tick: u64,
}
fn debug_probe(probe: &profile::ProbeRay) -> EchoDebugProbe {
    let mut energy = 1.0;
    EchoDebugProbe {
        origin: debug_point(probe.origin),
        hits: probe.hits.iter().flatten().enumerate().map(|(i, hit)| {
            energy *= hit.material.reflectivity.clamp(0., 1.);
            EchoDebugTap { position: debug_point(hit.position), energy, order: i as i32 + 1,
                material: debug_material(hit.material.spectral) }
        }).collect(),
        escaped_to: probe.escaped_to.map(debug_point), tick: probe.tick,
    }
}
/// One of Echofield's four reverb slots.
#[derive(Clone, Copy, Debug, Default)]
pub struct EchoDebugSlot {
    pub gain: f32,
    pub decay_time: f32,
    pub reflections_gain: f32,
    pub late_gain: f32,
}
#[derive(Clone, Debug, Default)]
pub struct EchoDebug {
    pub listener: [f32; 3],
    pub taps: Vec<EchoDebugTap>,
    pub completed_probes: Vec<EchoDebugProbe>,
    pub accumulating_probes: Vec<EchoDebugProbe>,
    pub last_probe_tick: u64,
    pub profile_progress: (usize, usize),
    pub reusable_targets: usize,
    /// 0 unused, 1 shared fresh bridge, 2 reused EAP chains.
    pub bridge_mode: u8,
    pub voices: Vec<EchoDebugVoice>,
    pub rays: usize,
    pub enclosure: f32,
    pub average_return_m: f32,
    pub scatter: f32,
    pub rt60: f32,
    pub absorption: f32,
    pub spectral: [f32; 3],
    pub balance: f32,
    pub wind_exposure: f32,
    pub canopy: f32,
    /// JKA direction of the most open sky.
    pub open_sky: [f32; 3],
    pub critical_distance_m: f32,
    pub volume_m3: f32,
    pub slots: [EchoDebugSlot; 4],
}
fn debug_material(category: jka_echofield::profile::SpectralCategory) -> u8 {
    use jka_echofield::profile::SpectralCategory as C;
    match category { C::Hard => 0, C::Soft => 1, C::Foliage => 2, C::Wood => 3, C::Default => 4 }
}
fn debug_point(v: [f64; 3]) -> [f32; 3] { from_upstream(v).map(|x| x as f32) }

#[derive(Clone, Copy)]
struct Request {
    sequence: u64,
    tick: u64,
    queued: Instant,
    listener: [f32; 3],
    ahead: [f32; 3],
    hrtf: bool,
    voices: [Voice; MAX_SOURCES],
}
#[derive(Default)]
struct Mailbox {
    request: Mutex<Option<Request>>,
    result: Mutex<Option<Result<(u64, u64, EchoFrame), String>>>,
    result_ready: Condvar,
    stop: AtomicBool,
}
pub(crate) struct AmbienceVoice {
    pub voice: soundscape::Voice,
    pub sound: Arc<RegisteredSound>,
}

#[derive(Default)]
pub(crate) struct AmbienceScene {
    pub loops: Option<Vec<AmbienceVoice>>,
    pub triggered: VecDeque<AmbienceVoice>,
    pub diagnostics: Option<Diagnostics>,
}

#[derive(Clone, Copy, Debug)]
pub struct Diagnostics {
    pub movers: usize,
    pub contacts: usize,
    pub room_taps: usize,
    pub evaluated_voices: usize,
    pub enclosure: f32,
    pub wind_exposure: f32,
    pub rt60: f32,
    pub queue_ms: f32,
    pub compute_ms: f32,
}

const AMBIENCE_CACHE_LIMIT: usize = 72;
const MAX_RECORDING_BYTES: usize = 2 * 1024 * 1024;
/// Recordings packed in `DinurdoJK/shared/echofieldassets.pk3`, numbered from 1.
const RECORDING_ROOT: &str = "sound/japro";
const MAX_RECORDINGS_PER_SET: usize = 16;
/// Recordings are leveled to the procedural buffers' peak.
const RECORDING_PEAK: f32 = 0.75;

struct AmbienceBank {
    clips: HashMap<soundscape::Clip, (Arc<RegisteredSound>, u64)>,
    /// Game VFS reader handed over by the audio backend through WorkerStatus.
    reader: Option<jka_assets::pk3::AssetSearchPath>,
    recordings: HashMap<soundscape::Clip, Vec<String>>,
}

/// Packed recording set, then stock JKA sounds, per clip. A clip with neither
/// falls back to synthesis only where `Clip::generate` provides it.
fn recording_sources(clip: soundscape::Clip) -> Option<(&'static str, &'static [&'static str])> {
    use soundscape::Clip;
    Some(match clip {
        Clip::Excitation(jka_echofield::excitation::Kind::Wind) => {
            ("", &["sound/ambience/outdoor/windy1_lp.wav"])
        }
        Clip::Emitter(Category::WaterFlow, _) => (
            "flow",
            &["sound/ambience/water_med_lp.wav", "sound/ambience/water_fast_lp.wav"],
        ),
        Clip::Emitter(Category::WaterStill, _) => ("still", &[]),
        Clip::Emitter(Category::WaterDrip, _) => (
            "drip",
            &[
                "sound/ambience/yavin/drops2.mp3",
                "sound/ambience/yavin/drops3.mp3",
                "sound/ambience/yavin/drops4.mp3",
            ],
        ),
        Clip::Emitter(Category::WaterRain, _) => ("rain", &[]),
        Clip::Emitter(Category::Lava, _) => ("", &["sound/ambience/artus/artus_lava.wav"]),
        _ => return None,
    })
}

impl AmbienceBank {
    fn new() -> Self {
        Self {
            clips: HashMap::new(),
            reader: None,
            recordings: HashMap::new(),
        }
    }

    fn take_reader(&mut self, status: &crate::eal_worker::WorkerStatus) {
        if self.reader.is_none() {
            self.reader = status
                .ambience_assets
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
        }
    }

    fn read_recording(&mut self, clip: soundscape::Clip) -> Option<RegisteredSound> {
        let (set, stock) = recording_sources(clip)?;
        let reader = self.reader.as_mut()?;
        // Category-level key: every variant of a clip shares one path list.
        let key = match clip {
            soundscape::Clip::Emitter(category, _) => soundscape::Clip::Emitter(category, 0),
            clip => clip,
        };
        let paths = self.recordings.entry(key).or_insert_with(|| {
            let mut paths: Vec<String> = if set.is_empty() {
                Vec::new()
            } else {
                (1..=MAX_RECORDINGS_PER_SET)
                    .map(|index| format!("{RECORDING_ROOT}/{set}/{set}_{index:02}.ogg"))
                    .take_while(|path| reader.contains_qpath(path))
                    .collect()
            };
            if paths.is_empty() {
                paths = stock
                    .iter()
                    .filter(|path| reader.contains_qpath(path))
                    .map(|path| (*path).to_owned())
                    .collect();
            }
            paths
        });
        if paths.is_empty() {
            return None;
        }
        let index = match clip {
            soundscape::Clip::Emitter(category, variant) if category.info().2 => variant / 4,
            soundscape::Clip::Emitter(_, variant) => variant,
            _ => 0,
        };
        let path = paths[usize::from(index) % paths.len()].clone();
        let asset = reader.read(&path, MAX_RECORDING_BYTES).ok().flatten()?;
        decode_sound(asset.bytes)
            .ok()
            .map(|sound| sound.normalized(RECORDING_PEAK))
    }

    fn prepare(&mut self, voice: soundscape::Voice, tick: u64) -> Option<AmbienceVoice> {
        let sound = if let Some((sound, used)) = self.clips.get_mut(&voice.clip) {
            *used = tick;
            Arc::clone(sound)
        } else {
            let sound = Arc::new(
                self.read_recording(voice.clip)
                    .or_else(|| RegisteredSound::from_mono(voice.clip.generate()?, 44_100))?,
            );
            if self.clips.len() >= AMBIENCE_CACHE_LIMIT {
                if let Some((&oldest, _)) = self.clips.iter().min_by_key(|(_, (_, used))| *used) {
                    self.clips.remove(&oldest);
                }
            }
            self.clips.insert(voice.clip, (Arc::clone(&sound), tick));
            sound
        };
        Some(AmbienceVoice { voice, sound })
    }
}
pub struct EchoRuntime {
    mailbox: Arc<Mailbox>,
    thread: thread::Thread,
    latest: EchoFrame,
    last_tick: Option<u64>,
    latest_tick: Option<u64>,
    benchmark_join: Option<thread::JoinHandle<()>>,
    status: Arc<crate::eal_worker::WorkerStatus>,
    ready: bool,
    rate: u32,
    offline: bool,
}
fn empty_frame() -> EchoFrame {
    EchoFrame::new(reverb::base_slots(1., 1., 1.))
}
impl EchoRuntime {
    pub fn new(
        rate: u32,
        geometry: GeometryInput,
        static_reverb: bool,
        offline: bool,
        status: Arc<crate::eal_worker::WorkerStatus>,
        eal_hints: Option<Arc<crate::eal::EalMap>>,
    ) -> Result<Self, String> {
        let mailbox = Arc::new(Mailbox::default());
        let shared = Arc::clone(&mailbox);
        let runtime_status = Arc::clone(&status);
        let handle = thread::Builder::new()
            .name("echofield-geometry".into())
            .spawn(move || {
                let cancelled = || shared.stop.load(Ordering::Acquire);
                let world = (|| -> Result<BspWorld, String> {
                    let (bsp, mesh) = geometry.load(&cancelled)?;
                    BspWorld::build_cancellable(bsp, mesh, &cancelled).map_err(str::to_owned)
                })();
                let mut world = match world {
                    Ok(w) => w,
                    Err(e) => {
                        if !cancelled() {
                            *shared.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(Err(e));
                            shared.result_ready.notify_one();
                        }
                        return;
                    }
                };
                let mut profiler = Profiler::default();
                let empty_contributions: Arc<[EchoDebugContribution]> = Arc::from([]);
                let empty_rays: Arc<[EchoDebugRay]> = Arc::from([]);
                let mut cache: [_; MAX_SOURCES] = std::array::from_fn(|_| (
                    0_u64,
                    propagation::Environment::default(),
                    0_u64,
                    [0.0_f32; 3],
                    Arc::clone(&empty_contributions),
                    Arc::clone(&empty_rays),
                ));
                let mut route_cache: [propagation::RouteCache; MAX_SOURCES] =
                    std::array::from_fn(|_| propagation::RouteCache::default());
                let mut geometry_revision = 1_u64;
                let mut previous_settings = crate::EchoSettings::default();
                let mut previous_debug_paths = false;
                let mut had_guide_targets = false;
                let mut had_complete_probe_cycle = false;
                let mut had_eal_profile = false;
                let mut movers = Vec::new();
                let mut previous_submerged = false;
                let mut previous_software_underwater = false;
                let mut path_listener = None;
                let mut previous_listener = None;
                let mut authored_room_active = false;
                let mut previous_motion = None;
                let mut previous_tick = None;
                let mut motion = [(0_u64, [0.0; 3], 1.0_f32); MAX_SOURCES];
                let mut previous_hrtf = false;
                let mut round_robin = 0;
                let mut next_scan = 0;
                let mut contacts = Vec::<Contact>::new();
                let mut soundscape = Soundscape::default();
                let mut bank = AmbienceBank::new();
                let mut direct_reverb = reverb::DrProcessor::default();
                while !cancelled() {
                    let req = shared
                        .request
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .take();
                    let Some(req) = req else {
                        thread::park();
                        continue;
                    };
                    let cycle_start = status.benchmark.as_ref().and_then(|_| crate::audio::audiobench::thread_cycles());
                    let started = Instant::now();
                    let queue_ms =
                        started.saturating_duration_since(req.queued).as_secs_f32() * 1000.0;
                    let listener = to_upstream(req.listener.map(f64::from));
                    let ahead = to_upstream(req.ahead.map(f64::from));
                    let settings = *status
                        .echo_settings
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    // The player's position: the listener's doppler speed.
                    // The camera (`listener`) only gives the direction to each
                    // sound, so a third-person camera swinging round or
                    // zooming shifts no pitch.
                    let motion_now = status
                        .listener_motion
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .map_or(listener, |motion| to_upstream(motion.map(f64::from)));
                    if settings.acoustic_enhancements && settings.doppler {
                        let mut pitch = HashMap::new();
                        if let Some((last_motion, last_tick)) =
                            previous_motion.zip(previous_tick)
                        {
                            let seconds = req.tick.saturating_sub(last_tick) as f64 / 20.0;
                            // The camera as if it had moved only as the player did.
                            let moved = profile::sub(motion_now, last_motion);
                            let last_listener = profile::sub(listener, moved);
                            for (voice, sample) in req.voices.iter().zip(&mut motion) {
                                let position = to_upstream(voice.position.map(f64::from));
                                let ratio = if voice.id != 0 && voice.id == sample.0 {
                                    let target = doppler_ratio(
                                        last_listener,
                                        listener,
                                        sample.1,
                                        position,
                                        seconds,
                                    );
                                    let smoothed = sample.2 + (target - sample.2) * 0.5;
                                    if (smoothed - 1.0).abs() < 0.0005 {
                                        1.0
                                    } else {
                                        smoothed
                                    }
                                } else {
                                    1.0
                                };
                                if ratio != 1.0 {
                                    pitch.insert(voice.id, ratio);
                                }
                                *sample = (voice.id, position, ratio);
                            }
                        }
                        *status.doppler.lock().unwrap_or_else(|e| e.into_inner()) = Some(pitch);
                    } else if previous_settings.doppler && previous_settings.acoustic_enhancements {
                        *status.doppler.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(HashMap::new());
                        motion.fill((0, [0.0; 3], 1.0));
                    }
                    previous_tick = Some(req.tick);
                    previous_motion = Some(motion_now);
                    if settings != previous_settings {
                        for routes in &mut route_cache {
                            routes.clear();
                        }
                        previous_settings = settings;
                        geometry_revision = geometry_revision.wrapping_add(1);
                        next_scan = 0;
                    }
                    let debug_paths = static_reverb && crate::eal_worker::echo_debug_paths();
                    if debug_paths != previous_debug_paths {
                        previous_debug_paths = debug_paths;
                        if !debug_paths {
                            for entry in &mut cache {
                                entry.4 = Arc::clone(&empty_contributions);
                                entry.5 = Arc::clone(&empty_rays);
                            }
                        }
                        geometry_revision = geometry_revision.wrapping_add(1);
                    }
                    let pending = status
                        .movers
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .take();
                    if let Some(pending) = pending.filter(|pending| *pending != movers) {
                        world.set_movers(&pending);
                        for routes in &mut route_cache {
                            routes.clear();
                        }
                        profiler.geometry_changed();
                        had_eal_profile = false;
                        had_complete_probe_cycle = false;
                        movers = pending;
                        geometry_revision = geometry_revision.wrapping_add(1);
                    }
                    let eal_guidance = static_reverb && eal_hints.is_some() && settings.eal_guidance;
                    let probe_guidance = static_reverb && (settings.probe_reuse || eal_guidance);
                    let route_reuse = static_reverb && settings.route_reuse && settings.bridge && settings.diffraction;
                    if (!movers.is_empty() || settings.resample_moving_sources || probe_guidance || route_reuse)
                        && path_listener
                            .is_none_or(|old| profile::length(profile::sub(listener, old)) > 0.5)
                    {
                        path_listener = Some(listener);
                        geometry_revision = geometry_revision.wrapping_add(1);
                    }
                    let teleported = previous_listener
                        .is_some_and(|old| profile::length(profile::sub(listener, old)) > 32.);
                    if previous_hrtf != req.hrtf || teleported {
                        profiler.invalidate();
                        had_eal_profile = false;
                        had_complete_probe_cycle = false;
                        cache.fill_with(|| (0, propagation::Environment::default(), 0, [0.0; 3],
                            Arc::clone(&empty_contributions), Arc::clone(&empty_rays)));
                        for routes in &mut route_cache {
                            routes.clear();
                        }
                        direct_reverb.clear();
                    }
                    previous_listener = Some(listener);
                    previous_hrtf = req.hrtf;
                    // Keep incremental EAP profiling running during ordinary movement.
                    let completed = profiler.tick(&mut world, listener, req.tick);
                    let profile = profiler.current(req.tick);
                    // EAP first hits are only direction hints (source rays still
                    // check live geometry). Do not guide from distant old samples.
                    let guide_hits: Vec<_> = if probe_guidance {
                        profiler.reusable_probes().filter(|p| profile::length(profile::sub(p.origin, listener)) <= 0.5)
                            .filter_map(|p| p.hits[0]).collect()
                    } else { Vec::new() };
                    let guide_targets: Vec<_> = guide_hits.iter().map(|hit| hit.position).collect();
                    if had_guide_targets != !guide_targets.is_empty() {
                        had_guide_targets = !guide_targets.is_empty();
                        geometry_revision = geometry_revision.wrapping_add(1);
                    }
                    let complete_probe_cycle = probe_guidance && profiler.has_complete_probe_cycle(listener);
                    // EAL guidance can also use a completed moving-listener profile;
                    // only fresh first hits are passed to the adapter. Refresh on
                    // first completion after reset without invalidating every cycle.
                    if eal_guidance && completed && !had_eal_profile {
                        had_eal_profile = true;
                        geometry_revision = geometry_revision.wrapping_add(1);
                    }
                    // Refresh existing voices once when full coverage becomes available,
                    // not on every completed profiling cycle at a stationary listener.
                    if complete_probe_cycle && !had_complete_probe_cycle {
                        geometry_revision = geometry_revision.wrapping_add(1);
                    }
                    had_complete_probe_cycle = complete_probe_cycle;
                    let mut shared_bridge: Option<Vec<propagation::BridgePoint>> = None;
                    let mut bridge_mode = 0;
                    let mut bridge_seed_checked = false;
                    if teleported {
                        soundscape = Soundscape::default();
                        status
                            .ambience
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .triggered
                            .clear();
                    }
                    if (settings.enhancements || (static_reverb && settings.acoustic_enhancements)) && (req.tick >= next_scan || teleported) {
                        contacts = world.ambience_contacts(listener);
                        let river = status
                            .river_contacts
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        if let Some((at, regions)) = river.as_ref() {
                            if at.elapsed() < Duration::from_millis(650) {
                                contacts.extend(regions.iter().copied().filter(|contact| {
                                    profile::length(profile::sub(contact.position, listener)) < 32.0
                                }));
                            }
                        }
                        drop(river);
                        let terrain = if settings.enhancements && settings.terrain {
                            world.terrain_features(
                                listener,
                                &contacts,
                                f64::from(settings.terrain_range),
                            )
                        } else {
                            Vec::new()
                        };
                        soundscape.scan(listener, &profile, &contacts, terrain, settings);
                        next_scan = req.tick + 40;
                    }
                    let mut weather = *status.weather.lock().unwrap_or_else(|e| e.into_inner());
                    weather.submerged |= world.submerged(listener);
                    let software_underwater = status.software_underwater.load(Ordering::Relaxed);
                    if previous_submerged != weather.submerged
                        || previous_software_underwater != software_underwater
                    {
                        geometry_revision = geometry_revision.wrapping_add(1);
                        previous_submerged = weather.submerged;
                        previous_software_underwater = software_underwater;
                    }
                    bank.take_reader(&status);
                    let ambience =
                        soundscape.tick(req.tick, listener, &profile, &contacts, weather, settings);
                    let loops = ambience
                        .loops
                        .into_iter()
                        .filter_map(|voice| bank.prepare(voice, req.tick))
                        .collect();
                    let new_triggers: Vec<_> = ambience
                        .triggered
                        .into_iter()
                        .filter_map(|voice| bank.prepare(voice, req.tick))
                        .collect();
                    {
                        let mut latest = status.ambience.lock().unwrap_or_else(|e| e.into_inner());
                        latest.loops = Some(loops);
                        latest.triggered.extend(new_triggers);
                        while latest.triggered.len() > 16 {
                            latest.triggered.pop_front();
                        }
                    }
                    direct_reverb.cleanup(req.tick);
                    let yaw = (-ahead[0]).atan2(ahead[2]).to_degrees() as f32;
                    let mut result = empty_frame();
                    result.direction_smoothing = settings.direction_smoothing.clamp(0., 2.);
                    world.set_wall_per_crossing(settings.wall_per_crossing);
                    result.disable_authored_diffraction =
                        u32::from(settings.acoustic_enhancements && !settings.diffraction);
                    let authored_room = eal_hints.as_ref().and_then(|map| map.authored_environment_at_jka(req.listener))
                        .and_then(|env| crate::eal::authored::RoomPreset::decode(env.preset))
                        .and_then(|preset| preset.efx(result.slots[0]));
                    if authored_room.is_some() != authored_room_active {
                        authored_room_active = authored_room.is_some();
                        geometry_revision = geometry_revision.wrapping_add(1);
                    }
                    if let Some(room) = authored_room {
                        // One authored room, not four copies of the same tail.
                        result.slots[0] = room;
                        for slot in &mut result.slots[1..] { slot.gain = 0.; }
                    } else if static_reverb && req.hrtf && settings.acoustic_enhancements {
                        result.slots = reverb::override_slots(&profile, yaw, result.slots);
                    }
                    for ((v, c), routes) in req.voices.iter().zip(&mut cache).zip(&mut route_cache) {
                        if v.id != c.0 {
                            c.0 = 0;
                            c.1 = propagation::Environment::default();
                            c.4 = Arc::clone(&empty_contributions);
                            c.5 = Arc::clone(&empty_rays);
                            routes.clear();
                        }
                    }
                    let early_reflection_paths = settings.early_reflection_paths.min(crate::EchoSettings::MAX_EARLY_REFLECTION_PATHS) as usize;
                    let early_reflections = if weather.submerged { 0. } else { settings.reflection_intensity.clamp(0., 1.) };
                    let early_reflection_window_ms = settings.early_reflection_window_ms.clamp(1, crate::EchoSettings::MAX_EARLY_REFLECTION_MS);
                    if static_reverb && early_reflection_paths > 0 && early_reflections > 0. {
                        result.early_reflection_window_ms = early_reflection_window_ms;
                    }
                    let mut budget = NEW_VOICES_PER_TICK;
                    for offset in 0..MAX_SOURCES {
                        if cancelled() {
                            return;
                        }
                        let i = (round_robin + offset) % MAX_SOURCES;
                        let v = req.voices[i];
                        let moved = settings.resample_moving_sources
                            && v.position
                                .iter()
                                .zip(cache[i].3)
                                .any(|(now, old)| (now - old).abs() > 1.0);
                        if v.id == 0
                            || (cache[i].0 == v.id && cache[i].2 == geometry_revision && !moved)
                        {
                            continue;
                        }
                        if v.position != cache[i].3 {
                            route_cache[i].clear();
                        }
                        let pos = to_upstream(v.position.map(f64::from));
                        let source_underwater = !software_underwater && world.submerged(pos);
                        let listener_underwater = !software_underwater && weather.submerged;
                        let mut authored_guides_count = 0;
                        let mut env = if static_reverb {
                            let source = Source {
                                position: pos,
                                max_distance: v.max_distance / JKA_UNITS_PER_METER as f32,
                                underwater: source_underwater,
                                block_sound: false,
                                voicechat: false,
                                aux_only: false,
                            };
                            let config = Config {
                                block_absorption: if settings.transmission { 1.0 } else { 0.0 },
                                direction_evaluation: settings.diffraction,
                                rays: settings.rays.clamp(8, 512) as usize,
                                bounces: settings.source_bounces.clamp(1, crate::EchoSettings::MAX_SOURCE_BOUNCES) as usize,
                                early_reflection_paths,
                                early_reflections,
                                early_reflection_window_ms,
                                wall_loss_db: if settings.transmission { settings.wall_loss_db } else { 0.0 },
                                sealed_sends: settings.transmission && settings.sealed_sends,
                                bridge_rays: if settings.bridge { 32 } else { 0 },
                                bridge_bounces: settings.listener_bounces.clamp(1, crate::EchoSettings::MAX_LISTENER_BOUNCES) as usize,
                                debug_paths,
                                ..Config::default()
                            };
                            if probe_guidance && config.bridge_rays > 0 && !bridge_seed_checked {
                                bridge_seed_checked = true;
                                shared_bridge = propagation::bridge_from_probes(profiler.reusable_probes(), listener, config.bridge_rays, config.bridge_bounces);
                                if shared_bridge.is_some() { bridge_mode = 2; }
                            }
                            let guides = if eal_guidance && settings.diffraction {
                                eal_hints.as_ref().map(|map| crate::echo_eal::guides(map, v.position, req.listener, &guide_hits)).unwrap_or_default()
                            } else { Vec::new() };
                            authored_guides_count = guides.iter().filter(|guide| guide.waypoint).count();
                            propagation::evaluate_with_probes(
                                &mut world,
                                source,
                                listener,
                                listener_underwater,
                                config,
                                if settings.probe_reuse { &guide_targets } else { &[] },
                                &guides,
                                (settings.probe_reuse || eal_hints.is_some()).then_some(&mut shared_bridge),
                                route_reuse.then_some(&mut route_cache[i]),
                            )
                        } else if settings.acoustic_enhancements && settings.transmission {
                            // The native authored renderer arbitrates ownership.
                            // Here we describe moving geometry and liquid only.
                            let occlusion = world.dynamic_occlusion(pos, listener);
                            let mut cutoff = (-3.0 * occlusion).exp() as f32;
                            if source_underwater || listener_underwater {
                                cutoff *= 0.1;
                            }
                            propagation::Environment {
                                direct_cutoff: cutoff,
                                direct_gain: cutoff.powf(0.1),
                                ..propagation::Environment::default()
                            }
                        } else {
                            propagation::Environment::default()
                        };
                        // Later conflict-free upstream change: blend only at evaluation,
                        // not continuously for every cached voice on every listener tick.
                        if static_reverb && req.hrtf && settings.acoustic_enhancements && authored_room.is_none() {
                            propagation::blend_profile(&mut env, &profile);
                        }
                        // Store a direction, not an absolute stale world position. The
                        // native worker reconstructs it at the current listener/range.
                        env.redirected_position = env
                            .redirected_position
                            .map(|p| profile::normalize(profile::sub(p, listener)));
                        let contributions = if env.debug_contributions.is_empty() {
                            Arc::clone(&empty_contributions)
                        } else {
                            std::mem::take(&mut env.debug_contributions)
                                .into_iter().map(|path| EchoDebugContribution {
                                    weight: path.weight,
                                    is_direct: path.is_direct,
                                    contributes_direction: path.contributes_direction,
                                    selected_route: path.selected_route,
                                    route: path.route.iter().copied().map(debug_point).collect(),
                                }).collect::<Vec<_>>().into()
                        };
                        let rays = if env.debug_rays.is_empty() {
                            Arc::clone(&empty_rays)
                        } else {
                            std::mem::take(&mut env.debug_rays).into_iter().map(|ray| EchoDebugRay {
                                points: ray.points.into_iter().map(debug_point).collect(),
                                guided: ray.guided, escaped: ray.escaped,
                            }).collect::<Vec<_>>().into()
                        };
                        if let Some(bench) = &status.benchmark {
                            bench.record(req.sequence, req.tick, "acoustics", serde_json::json!({
                                "occlusion":env.occlusion,"ray_count":env.source_rays,
                                "extensions":{"echo_evaluation":{"native_stream_id":v.id,"geometry_revision":geometry_revision,
                                    "arrival_candidates":env.arrival_candidates,"direction_candidates":env.direction_candidates,
                                    "reused_bridges":env.reused_bridges,"guided_rays":env.guided_rays,
                                    "authored_guides_offered":authored_guides_count,"route_reuse_enabled":route_reuse,
                                    "authored_routes_accepted":null,
                                    "accepted_reflection_paths":env.paths.len(),"direct_direction_contributes":env.direct_direction_contributes}}}));
                        }
                        cache[i] = (v.id, env, geometry_revision, v.position, contributions, rays);
                        budget -= 1;
                        if budget == 0 {
                            round_robin = (i + 1) % MAX_SOURCES;
                            break;
                        }
                    }
                    let mut path_start = 0;
                    let path_budget = ECHO_PATHS;
                    let wanted_paths = |env: &propagation::Environment| {
                        if early_reflections == 0. {
                            0
                        } else {
                            env.paths.len().min(early_reflection_paths)
                        }
                    };
                    let (mut paths_remaining, mut voices_with_paths) = cache.iter()
                        .filter(|entry| entry.0 != 0)
                        .map(|entry| wanted_paths(&entry.1))
                        .fold((0, 0), |(paths, voices), count| {
                            (paths + count, voices + usize::from(count != 0))
                        });
                    for (i, v) in req.voices.iter().enumerate() {
                        if v.id == 0 || cache[i].0 != v.id {
                            continue;
                        }
                        let env = &cache[i].1;
                        let mut send_gain = env.send_gain;
                        if static_reverb
                            && req.hrtf
                            && settings.acoustic_enhancements
                            && settings.per_source_dr
                        {
                            let pos = to_upstream(v.position.map(f64::from));
                            let distance = profile::length(profile::sub(pos, listener)) as f32;
                            if let Some(multiplier) = direct_reverb.update(
                                v.id,
                                distance,
                                profile.critical_distance(),
                                req.tick,
                            ) {
                                send_gain = send_gain.map(|gain| gain * multiplier);
                            }
                        }
                        let mut send_cutoff = env.send_cutoff;
                        if authored_room.is_some() {
                            let best = (0..4).max_by(|&a,&b| send_gain[a].total_cmp(&send_gain[b])).unwrap_or(0);
                            send_gain = [send_gain[best], 0., 0., 0.];
                            send_cutoff = [send_cutoff[best], 1., 1., 1.];
                        }
                        let [air_gain, air_cutoff] = if static_reverb
                            && settings.air_absorption
                            && settings.acoustic_enhancements
                            && !weather.submerged
                        {
                            let distance = profile::length(profile::sub(
                                to_upstream(v.position.map(f64::from)),
                                listener,
                            )) as f32;
                            let humidity = if settings.humidity > 0.0 {
                                settings.humidity
                            } else if weather.raining
                                || contacts.iter().any(|contact| contact.water())
                            {
                                75.0
                            } else if weather.temperature > 1.2 {
                                25.0
                            } else {
                                50.0
                            };
                            jka_echofield::acoustic::lowpass_parameters(distance, humidity)
                        } else {
                            [1., 1.]
                        };
                        let wanted = wanted_paths(env);
                        let available = path_budget - path_start;
                        // Reserve one delayed reflection for each sound
                        // and share the remaining slots proportionally.
                        let path_count = if wanted != 0 && paths_remaining > available {
                            1 + (wanted - 1) * (available - voices_with_paths)
                                / (paths_remaining - voices_with_paths)
                        } else {
                            wanted.min(available)
                        };
                        paths_remaining -= wanted;
                        voices_with_paths -= usize::from(wanted != 0);
                        let path_end = path_start + path_count;
                        for (out, path) in result.paths[path_start..path_end]
                            .iter_mut().zip(&env.paths)
                        {
                            *out = EchoPath {
                                direction: from_upstream(path.direction).map(|x| (x / JKA_UNITS_PER_METER) as f32),
                                gain: path.gain * air_gain,
                                cutoff: path.cutoff * air_cutoff,
                                delay: path.delay,
                            };
                        }
                        let direction = env
                            .redirected_position
                            .map(|p| from_upstream(p).map(|x| (x / JKA_UNITS_PER_METER) as f32))
                            .unwrap_or([0.; 3]);
                        result.voices[i] = EchoVoice {
                            id: v.id,
                            position: direction,
                            redirected: u32::from(env.redirected_position.is_some()),
                            direct_gain: env.direct_gain * air_gain,
                            direct_cutoff: env.direct_cutoff * air_cutoff,
                            send_gain,
                            send_cutoff,
                            paths: path_count as u32,
                            path_start: path_start as u32,
                            source_rays: env.source_rays as u32,
                        };
                        path_start = path_end;
                    }
                    if bridge_mode == 0 && shared_bridge.is_some() { bridge_mode = 1; }
                    if let Some(bench) = &status.benchmark {
                        bench.record(req.sequence, req.tick, "acoustics", serde_json::json!({
                            "pos_gu":req.listener,"reverb_rt60_s":profile.rt60,
                            "eal_used":if authored_room.is_some() {Some(true)} else if eal_hints.is_none() {Some(false)} else {None},
                            "extensions":{"echo_profile":{"epoch_unit":"20hz_tick","geometry_revision":geometry_revision,
                                "eap_sampler":"fixed golden direction","progress":profiler.progress(),
                                "last_probe_tick":profiler.last_probe_tick(),"complete_probe_cycle":complete_probe_cycle,
                                "enclosure":profile.enclosure,"tap_count":profile.taps.len(),"wind_exposure":profile.wind_exposure,
                                "bridge_mode":bridge_mode,"source_budget":NEW_VOICES_PER_TICK,
                                "evaluated_sources":NEW_VOICES_PER_TICK-budget,"delayed_voice_requests":path_start,
                                "eal_guidance_enabled":eal_guidance,"authored_room_used":authored_room.is_some(),
                                "eal_dataset_present":eal_hints.is_some(),"queue_ms":queue_ms,
                                "compute_ms":started.elapsed().as_secs_f32()*1000.0}}}));
                    }
                    // s_positionalAudioDebug only: off, this is one atomic load.
                    if static_reverb && crate::eal_worker::debug_enabled() {
                        use jka_echofield::profile::AcousticWorld as _;
                        let latest = profiler.latest();
                        let mut debug = EchoDebug {
                            listener: debug_point(listener),
                            rays: profiler.completed_probes().len(),
                            completed_probes: profiler.completed_probes().iter().map(debug_probe).collect(),
                            accumulating_probes: profiler.accumulating_probes().iter().map(debug_probe).collect(),
                            last_probe_tick: profiler.last_probe_tick(),
                            profile_progress: profiler.progress(),
                            reusable_targets: guide_targets.len(),
                            bridge_mode,
                            enclosure: latest.enclosure,
                            average_return_m: latest.average_return_distance,
                            scatter: latest.scatter,
                            rt60: latest.rt60,
                            absorption: latest.absorption,
                            spectral: latest.spectral,
                            balance: latest.balance,
                            wind_exposure: latest.wind_exposure,
                            canopy: latest.canopy,
                            open_sky: {
                                let d = from_upstream(latest.most_open_sky);
                                let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
                                d.map(|x| (x / l) as f32)
                            },
                            critical_distance_m: latest.critical_distance(),
                            volume_m3: latest.volume(),
                            slots: result.slots.map(|slot| EchoDebugSlot {
                                gain: slot.gain,
                                decay_time: slot.decay_time,
                                reflections_gain: slot.reflections_gain,
                                late_gain: slot.late_gain,
                            }),
                            ..EchoDebug::default()
                        };
                        debug.taps = latest.taps.iter().map(|tap| EchoDebugTap {
                            position: debug_point(tap.position),
                            energy: tap.energy as f32,
                            order: tap.order,
                            material: debug_material(tap.material.spectral),
                        }).collect();
                        for (i, v) in req.voices.iter().enumerate() {
                            if v.id == 0 || cache[i].0 != v.id {
                                continue;
                            }
                            let env = &cache[i].1;
                            let pos = to_upstream(v.position.map(f64::from));
                            let distance = profile::length(profile::sub(pos, listener));
                            let heard_from = env.redirected_position.map(|dir| {
                                debug_point(std::array::from_fn(|k| listener[k] + dir[k] * distance))
                            });
                            let voice = &result.voices[i];
                            let start = voice.path_start as usize;
                            let end = start + voice.paths as usize;
                            let paths = env.paths.iter().zip(&result.paths[start..end])
                                .map(|(path, rendered)| EchoDebugPath {
                                    from: debug_point(std::array::from_fn(|c| listener[c] + path.direction[c] * distance)),
                                    gain: rendered.gain,
                                    delay: rendered.delay,
                                })
                                .collect();
                            // Where the straight way meets walls (bounded).
                            let mut walls = Vec::new();
                            let mut from = pos;
                            for _ in 0..6 {
                                let Some(hit) = world.cast(from, listener) else { break };
                                walls.push((debug_point(hit.position), debug_material(hit.material.spectral)));
                                let rest = profile::sub(listener, hit.position);
                                let left = profile::length(rest);
                                if left < 0.1 {
                                    break;
                                }
                                from = std::array::from_fn(|k| hit.position[k] + rest[k] / left * 0.05);
                            }
                            debug.voices.push(EchoDebugVoice {
                                id: v.id,
                                occlusion: env.occlusion as f32,
                                heard_from,
                                paths,
                                arrival_candidates: env.arrival_candidates,
                                direction_candidates: env.direction_candidates,
                                reused_bridges: env.reused_bridges,
                                contributions: Arc::clone(&cache[i].4),
                                guided_rays: env.guided_rays,
                                rays: Arc::clone(&cache[i].5),
                                walls,
                                direct_gain: result.voices[i].direct_gain,
                                direct_cutoff: result.voices[i].direct_cutoff,
                                send_gain: result.voices[i].send_gain,
                            });
                        }
                        if let Ok(mut slot) = status.echo_debug.try_lock() {
                            *slot = Some(Arc::new(debug));
                        }
                    }
                    if status.benchmark.is_some() {
                        status.benchmark_echo_timing.record(started.elapsed().as_micros() as u64, crate::audio::audiobench::cycle_delta(cycle_start));
                    }
                    if !cancelled() {
                        status
                            .ambience
                            .lock()
                            .unwrap_or_else(|error| error.into_inner())
                            .diagnostics = Some(Diagnostics {
                            movers: movers.len(),
                            contacts: contacts.len(),
                            room_taps: profile.taps.len(),
                            evaluated_voices: NEW_VOICES_PER_TICK - budget,
                            enclosure: profile.enclosure,
                            wind_exposure: profile.wind_exposure,
                            rt60: profile.rt60,
                            queue_ms,
                            compute_ms: started.elapsed().as_secs_f32() * 1000.0,
                        });
                        *shared.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ok((req.tick, req.sequence, result)));
                        shared.result_ready.notify_one();
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let thread = handle.thread().clone();
        Ok(Self {
            mailbox,
            thread,
            latest: empty_frame(),
            last_tick: None,
            latest_tick: None,
            benchmark_join: runtime_status.benchmark.is_some().then_some(handle),
            status: runtime_status,
            ready: false,
            rate,
            offline,
        })
    }
    pub fn is_ready(&self) -> bool {
        self.ready
    }
    pub fn latest(&self) -> &EchoFrame {
        &self.latest
    }
    pub fn update(
        &mut self,
        sequence: u64,
        frame: &SceneFrame,
        verified_hrtf: bool,
        soundscape_only: bool,
    ) -> Result<&EchoFrame, String> {
        let tick = sequence
            .saturating_mul(crate::eal_native::FRAMES as u64)
            .saturating_mul(20)
            / u64::from(self.rate.max(1));
        // Live playback overwrites stale work. Offline capture consumes each
        // tick before its next sample block, independent of render speed.
        if self.last_tick != Some(tick) {
            let pending = if self.offline {
                Some(
                    self.mailbox
                        .request
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()),
                )
            } else {
                self.mailbox.request.try_lock().ok()
            };
            if let Some(mut pending) = pending {
                *pending = Some(Request {
                    sequence,
                    tick,
                    queued: Instant::now(),
                    listener: frame.listener,
                    ahead: frame.ahead,
                    hrtf: frame.hrtf != 0 && verified_hrtf,
                    voices: std::array::from_fn(|i| {
                        let v = &frame.voices[i];
                        Voice {
                            id: if !soundscape_only && v.active != 0 { v.id } else { 0 },
                            position: v.position,
                            max_distance: v.max_distance,
                        }
                    }),
                });
                self.last_tick = Some(tick);
                self.thread.unpark();
                drop(pending);
                if self.offline {
                    let result = self
                        .mailbox
                        .result
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    let (mut result, _) = self
                        .mailbox
                        .result_ready
                        .wait_timeout_while(result, Duration::from_secs(4), |result| {
                            !result.as_ref().is_some_and(|result| match result {
                                Ok((epoch, _, _)) => *epoch == tick,
                                Err(_) => true,
                            })
                        })
                        .unwrap_or_else(|e| e.into_inner());
                    let (epoch, result_sequence, frame) = result.take().ok_or("Echofield offline geometry timed out")??;
                    if epoch != tick { return Err("Echofield offline geometry returned stale epoch".into()); }
                    self.latest = frame;
                    self.latest_tick = Some(epoch);
                    if self.status.benchmark.is_some() {
                        self.status.benchmark_echo_epoch.store(epoch.saturating_add(1), Ordering::Relaxed);
                        self.status.benchmark_echo_sequence.store(result_sequence.saturating_add(1), Ordering::Relaxed);
                    }
                    self.ready = true;
                    return Ok(&self.latest);
                }
            }
        }
        if let Ok(mut result) = self.mailbox.result.try_lock() {
            if let Some(frame) = result.take() {
                let (epoch, result_sequence, frame) = frame?;
                if crate::eal_worker::benchmark::accepts_epoch(self.latest_tick, epoch, tick) {
                    self.latest = frame;
                    self.latest_tick = Some(epoch);
                    if self.status.benchmark.is_some() {
                        self.status.benchmark_echo_epoch.store(epoch.saturating_add(1), Ordering::Relaxed);
                        self.status.benchmark_echo_sequence.store(result_sequence.saturating_add(1), Ordering::Relaxed);
                    }
                    self.ready = true;
                }
            }
        }
        Ok(&self.latest)
    }
}
impl Drop for EchoRuntime {
    fn drop(&mut self) {
        self.mailbox.stop.store(true, Ordering::Release);
        self.thread.unpark();
        if let Some(handle) = self.benchmark_join.take() { let _ = handle.join(); }
    }
}

/// Prepared map data shares the original parse and mesh. The deferred asset
/// variant is the live-enable/restart path without a preparation snapshot.
#[derive(Clone)]
pub enum VercidiumSolids {
    Prepared(Arc<jka_assets::bsp::AcousticMesh>),
    Deferred(Arc<dyn Fn() -> Result<Option<Arc<jka_assets::bsp::AcousticMesh>>, String> + Send + Sync>),
}

#[derive(Clone)]
pub enum GeometryInput {
    Asset {
        reader: Arc<Mutex<jka_assets::pk3::AssetSearchPath>>,
        path: String,
        /// Vercidium 3D: the loaded level's clip-map solids, when known.
        solids: Option<VercidiumSolids>,
    },
    /// Collision, the BSP acoustic mesh, and (Vercidium 3D only) the clip
    /// map's solid brushes as closed shells with their brush indices.
    Prepared(
        Arc<jka_assets::bsp::AcousticCollision>,
        Arc<jka_assets::bsp::AcousticMesh>,
        Option<VercidiumSolids>,
    ),
}
impl GeometryInput {
    pub(crate) fn asset(reader: jka_assets::pk3::AssetSearchPath, path: String) -> Self {
        Self::Asset {
            reader: Arc::new(Mutex::new(reader)),
            path,
            solids: None,
        }
    }

    /// Attaches the level's clip-map solids (they come from the collision
    /// world the game plays on, not from the sound VFS).
    pub fn with_solids(mut self, solids: Option<VercidiumSolids>) -> Self {
        if let (Self::Asset { solids: slot, .. } | Self::Prepared(_, _, slot)) = &mut self {
            if slot.is_none() {
                *slot = solids;
            }
        }
        self
    }

    /// The clip map's solid brushes, where the level prepared them.
    pub fn solids(&self) -> Option<VercidiumSolids> {
        match self {
            Self::Prepared(_, _, solids) | Self::Asset { solids, .. } => solids.clone(),
        }
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    pub(crate) fn load_mesh(
        self,
        cancelled: &impl Fn() -> bool,
    ) -> Result<Arc<jka_assets::bsp::AcousticMesh>, String> {
        match self {
            Self::Prepared(_, mesh, _) => Ok(mesh),
            Self::Asset { reader, path, .. } => Ok(Arc::new(
                Self::read_bsp(&reader, &path, cancelled)?
                    .world_acoustic_mesh_cancellable(4, cancelled)
                    .map_err(|error| error.to_string())?,
            )),
        }
    }

    fn read_bsp(
        reader: &Mutex<jka_assets::pk3::AssetSearchPath>,
        path: &str,
        cancelled: &impl Fn() -> bool,
    ) -> Result<jka_assets::bsp::Bsp, String> {
        let mut reader = reader.lock().unwrap_or_else(|e| e.into_inner()).fork();
        let asset = reader
            .read(path, jka_assets::bsp::MAX_FILE_BYTES)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Acoustic BSP not found: {path}"))?;
        if cancelled() {
            return Err("Acoustic BSP load cancelled".into());
        }
        jka_assets::bsp::Bsp::parse(&asset.bytes).map_err(|e| e.to_string())
    }

    fn load(
        self,
        cancelled: &impl Fn() -> bool,
    ) -> Result<
        (
            Arc<jka_assets::bsp::AcousticCollision>,
            Arc<jka_assets::bsp::AcousticMesh>,
        ),
        String,
    > {
        if cancelled() {
            return Err("EchoField cancelled".into());
        }
        match self {
            Self::Prepared(collision, mesh, _) => Ok((collision, mesh)),
            Self::Asset { reader, path, .. } => {
                let bsp = Self::read_bsp(&reader, &path, cancelled)?;
                if cancelled() {
                    return Err("EchoField cancelled".into());
                }
                let mesh = Arc::new(
                    bsp.world_acoustic_mesh_cancellable(4, cancelled)
                        .map_err(|e| e.to_string())?,
                );
                let collision = Arc::new(bsp.acoustic_collision().map_err(|e| e.to_string())?);
                Ok((collision, mesh))
            }
        }
    }
}
