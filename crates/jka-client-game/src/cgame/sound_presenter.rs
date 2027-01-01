//! CG_EntityEvent sound semantics, separated from the device/mixer implementation.
use crate::audio::{
    AudioBackend, AudioInfo, Listener, LoopRequest, SoundAssets, SoundDecodeJob,
    SoundDecodeResult, SoundOrigin, SoundRequest,
};
use crate::steam_audio::SteamAudioBakeData;
#[path = "river_ambience.rs"]
pub mod river_ambience;
#[path = "marine_audio.rs"]
mod marine_audio;
#[path = "water_soundscape.rs"]
pub mod water_soundscape;
pub use water_soundscape::WaterSoundSettings;
use jka_protocol::entity_event::EntityEvent;
use jka_assets::{
    bsp::AcousticMesh,
    pk3::AssetSearchPath,
    saber::{load_saber_definitions, SaberDefinitions},
    siege::SiegeClassVisual,
    vehicle::{load_vehicle_definitions, VehicleDefinitions, VehicleWeaponTable},
};
use std::{collections::{HashMap, HashSet, VecDeque}, sync::Arc};
use super::impact_saber_definition;
use super::{
    ambient_sets::{AmbientFrame, AmbientRuntime, AmbientSets, AMBIENT_SET_FILENAME, BMS_MID, CS_AMBIENT_SET, CS_GLOBAL_AMBIENT_SET},
    event_presenter::EventDispatchResult,
    player_presenter::saber_name_is_removed,
    sound_tables::{self as tables, *},
    ClientGameState, PresentationEvent, PresentedEntity, EF_DEAD, ET_MISSILE, ET_NPC, ET_PLAYER,
};

const MAX_CLIENTS: u16 = 32;
const SOLID_BMODEL: i32 = 0x00ff_ffff;
const WP_SABER: i32 = 3;
const EF_ALT_FIRING: i32 = 1 << 10;
const EF_JETPACK_ACTIVE: i32 = 1 << 11;
const EF_JETPACK: i32 = 1 << 29;
const EF_JETPACK_FLAMING: i32 = 1 << 30;
const CLASS_VEHICLE: i32 = 53;
const GT_CTY: i32 = 9;
/// jaPRO `RS_TIMER_START` (`eFlags2`, `cg_raceSounds`): the race start-trigger sound.
const RS_TIMER_START: i32 = 1 << 0;
const DUEL_MUSIC: &str = "music/mp/duel.mp3";
const CS_MUSIC: u16 = 2;
const ENTITYNUM_NONE: i32 = 1023;
const FRAG_SOUND: &str = "sound/frag/frag.wav";
const FRAG_MIDAIR_SOUND: &str = "sound/frag/middy.wav";
const HIT_SOUNDS: [&str; 4] = [
    "sound/effects/hitsound.wav",
    "sound/effects/hitsound2.wav",
    "sound/effects/hitsound3.wav",
    "sound/effects/hitsound4.wav",
];
const HIT_TEAM_SOUND: &str = "sound/effects/hitsoundteam.wav";
const GT_CTF: i32 = 8;
const GT_TEAM: i32 = 6;
const GT_SIEGE: i32 = 7;
const GT_DUEL: i32 = 3;
const GT_POWERDUEL: i32 = 4;
const MAX_SOUNDBUFFER: usize = 20;
/// Gap `CG_PlayBufferedSounds` leaves between queued announcer lines.
const SOUNDBUFFER_SPACING_MS: i32 = 750;
/// `cgAnnouncerTime` hold-off after a timelimit/fraglimit line.
const ANNOUNCER_HOLD_MS: i32 = 3000;
const ONE_MINUTE_SOUND: &str = "sound/chars/protocol/misc/40MOM004";
const FIVE_MINUTE_SOUND: &str = "sound/chars/protocol/misc/40MOM005";
const ONE_FRAG_SOUND: &str = "sound/chars/protocol/misc/40MOM001";
const TWO_FRAG_SOUND: &str = "sound/chars/protocol/misc/40MOM002";
const THREE_FRAG_SOUND: &str = "sound/chars/protocol/misc/40MOM003";
const TIED_LEAD_SOUND: &str = "sound/chars/protocol/misc/40MOM032";
const IT_TEAM: i32 = 8;
const PS_WEAPON_READY: i32 = 0;
const MAX_SOUND_CONFIG_BYTES: usize = 4096;
const MAX_ENTITY_LOOPS: usize = 16; // MAX_CG_LOOPSOUNDS
const MAX_AMBIENT_SET_BYTES: usize = 4 * 1024 * 1024;
const PMF_FOLLOW: i32 = 4096;
const TEAM_SPECTATOR: i32 = 3;

/// `CG_CheckPlayerG2Weapons` remembers the *equipped* weapon, not the selected
/// weapon or EV_CHANGE_WEAPON. Its saber-on/off sounds are independent of the
/// generic weapon-select event and the EV_SABER_UNHOLSTER animation event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LocalEquippedWeapon {
    client: u16,
    spawn_count: i32,
    weapon: i32,
    saber_holstered: i32,
    saber_in_flight: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SaberWeaponSound { On, Off }

fn saber_weapon_transition(previous: LocalEquippedWeapon, current: LocalEquippedWeapon) -> Option<SaberWeaponSound> {
    if previous.client != current.client || previous.spawn_count != current.spawn_count {
        return None;
    }
    if previous.weapon != WP_SABER && current.weapon == WP_SABER
        && !previous.saber_in_flight && !current.saber_in_flight
    {
        Some(SaberWeaponSound::On)
    } else if previous.weapon == WP_SABER && current.weapon != WP_SABER
        && current.saber_holstered == 0
    {
        Some(SaberWeaponSound::Off)
    } else {
        None
    }
}

fn saber_weapon_sound_paths(
    definitions: &SaberDefinitions,
    info: &super::ClientInfo,
    effect: SaberWeaponSound,
) -> Vec<String> {
    let path = |name: &str| {
        let definition = definitions.definition_or_default(name);
        match effect {
            SaberWeaponSound::On => definition.sound_on,
            SaberWeaponSound::Off => definition.sound_off,
        }
    };
    let mut sounds = vec![path(&info.saber_name)];
    // Both authored sabers light on equip; a removed secondary is silent.
    if !info.saber2_name.is_empty() && !saber_name_is_removed(&info.saber2_name) {
        sounds.push(path(&info.saber2_name));
    }
    sounds
}

#[derive(Clone, Debug)]
struct CustomSoundProfile {
    /// The explicit sounds.cfg first line, if supplied. No config means the
    /// original engines both look under `chars/<model>/misc`.
    sound_dir: Option<String>,
    female: bool,
}

/// Match the two original multiplayer `sounds.cfg` conventions:
/// - JK2 (MVSDK CG_LoadClientInfo): the first line is a directory relative to
///   `sound/`, e.g. `chars/jan/misc`.
/// - JKA (OpenJK CG_LoadCISounds): the first line names a soundset under
///   `sound/chars/<name>/misc/`, e.g. `jan`.
/// When a config is absent, both games first try the player's model directory.
/// A missing sound falls back to the gender-specific generic voice bank.
fn player_custom_sound_candidates(
    profile: &CustomSoundProfile,
    model_name: &str,
    stem: &str,
    jk2: bool,
) -> Vec<String> {
    let mut candidates = Vec::with_capacity(2);
    if let Some(sound_dir) = profile.sound_dir.as_deref().filter(|dir| !dir.is_empty()) {
        if jk2 {
            candidates.push(format!("sound/{sound_dir}/{stem}"));
        } else {
            candidates.push(format!("sound/chars/{sound_dir}/misc/{stem}"));
        }
    } else if !model_name.is_empty() {
        // Both MVSDK and OpenJK try this when no usable sounds.cfg path exists.
        candidates.push(format!("sound/chars/{model_name}/misc/{stem}"));
    }
    let generic = if profile.female { "mp_generic_female" } else { "mp_generic_male" };
    candidates.push(format!("sound/chars/{generic}/misc/{stem}"));
    candidates
}

/// Immutable data event workers read while preparing sounds. It is loaded on
/// the owner thread (VFS) and only borrowed by workers.
#[derive(Default)]
pub struct SoundPrepData {
    pub saber_definitions: SaberDefinitions,
    pub ambient_sets: AmbientSets,
    pub vehicle_definitions: VehicleDefinitions,
    pub game_sounds: crate::config::GameOptions,
    /// The actual network-owned client slot for a live remote session. This is
    /// deliberately separate from `presentation_client_num()`: while following
    /// another player as a spectator, presentation ownership becomes the followed
    /// player but locally-originated VGS still belongs to the connected client.
    pub connection_client_num: Option<u16>,
    /// Our own latest taunt only carried an emote or a fishing cast.
    pub own_taunt_replaced: bool,
}

/// Ordered-dispatch conditions that need per-entity presenter state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundGate {
    None,
    /// CG_PainEvent: at most one pain sound per 500 ms per entity.
    Pain,
    /// EV_JUMP: silent while the entity is mid voice line or just after pain/fall.
    Jump,
    /// EV_ITEM_PICKUP: `cg_entities[item].weapon` double-pickup guard (item entity).
    ItemPickup(i32),
}

/// Persistent sound state changes (the `CG_S_*` calls that outlive one event).
#[derive(Clone, Debug)]
pub enum SoundOp {
    /// CG_S_AddRealLoopingSound: keep `request.qpath` looping on the entity.
    LoopStart { entity: u16, request: SoundRequest },
    /// CG_S_StopLoopingSound(entity, -1).
    LoopStop { entity: u16 },
    /// S_MuteSound(entity, channel).
    Mute { entity: u16, channel: i32 },
    /// `S_StartBackgroundTrack("music/mp/duel.mp3", ...)`.
    DuelMusic,
    /// `CG_StartMusic(qtrue)`: back to the level's `CS_MUSIC` track.
    MapMusic,
    /// `CGCam_SetMusicMult(0.3, 5000)`: duck the music (dramatic failure / Jedi Master).
    MusicDip,
}

/// Everything one CG_EntityEvent asks of the sound system, decided purely from
/// event/game data so it can run on the event worker pool.
#[derive(Clone, Debug)]
pub struct PreparedSound {
    /// One-shot sounds in start order; `plays[0]` is the primary.
    pub plays: Vec<SoundRequest>,
    /// Replays the primary's resolved sound from another source (VGS radio copy).
    pub mirror: Option<SoundRequest>,
    /// Custom sound tried when the primary cannot be resolved (EV_TAUNT).
    pub fallback: Option<String>,
    pub gate: SoundGate,
    /// DoFall's `cent->pe.painTime = cg.time`.
    pub sets_pain_time: bool,
    pub ops: Vec<SoundOp>,
    /// `CG_AddBufferedSound`: queue the primary behind other announcer lines
    /// instead of starting it now.
    pub buffered: bool,
    /// (qpath, replacement) used when a play cannot be resolved (`*roll` -> `*jump1`).
    pub alt_qpaths: Vec<(String, String)>,
    pub result: EventDispatchResult,
}

impl PreparedSound {
    fn new(plays: Vec<SoundRequest>) -> Self {
        Self {
            plays,
            mirror: None,
            fallback: None,
            gate: SoundGate::None,
            sets_pain_time: false,
            ops: Vec::new(),
            buffered: false,
            alt_qpaths: Vec::new(),
            result: EventDispatchResult::Handled("SOUND_PLAYED"),
        }
    }

    fn with_ops(ops: Vec<SoundOp>) -> Self {
        let mut sound = Self::new(Vec::new());
        sound.ops = ops;
        sound
    }

    /// Every asset the owner thread should stage for worker decoding.
    pub fn requests(&self) -> impl Iterator<Item = &SoundRequest> {
        self.plays.iter().chain(self.ops.iter().filter_map(|op| match op {
            SoundOp::LoopStart { request, .. } => Some(request),
            _ => None,
        }))
    }
}

impl From<SoundRequest> for PreparedSound {
    fn from(request: SoundRequest) -> Self {
        Self::new(vec![request])
    }
}

pub type PreparedSoundEvent = Result<Option<PreparedSound>, &'static str>;

pub fn prepare_sound_event(
    event: &PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    prep: &SoundPrepData,
) -> PreparedSoundEvent {
    if game.duel_hides_combat_event(event) { return Ok(None); }
    let definitions = &prep.saber_definitions;
    match event.event {
        EntityEvent::EV_SABER_ATTACK => {
            saber_attack_request(definitions, event, game, siege_classes).map(|r| Some(r.into()))
        }
        EntityEvent::EV_SABER_HIT
        | EntityEvent::EV_SABER_BLOCK
        | EntityEvent::EV_SABER_CLASHFLARE => {
            saber_impact_request(definitions, event, game, siege_classes, prep.game_sounds.hit).map(|r| r.map(Into::into))
        }
        EntityEvent::EV_SABER_UNHOLSTER => Ok(saber_unholster_sounds(definitions, event, game, siege_classes)),
        _ => match complex_sound_event(event, game, siege_classes, prep) {
            Some(prepared) => prepared,
            None => sound_request(event, game).map(|r| r.map(Into::into)),
        },
    }
}

/// Local simulated-water contact sounds. Like OpenJK PM_WaterEvents,
/// only transitions from dry to wet (and back) cause entry/exit sounds.
/// Missing async samples never masquerade as a dry result.
#[derive(Default)]
struct RiverFootContact {
    previous: Option<bool>,
    last_sound: Option<std::time::Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RiverFootSound { Enter, Leave }

impl RiverFootContact {
    fn update(&mut self, foot_wet: Option<bool>, bsp_foot_wet: bool,
        discontinuity: bool, now: std::time::Instant) -> Option<RiverFootSound>
    {
        if discontinuity {
            self.previous = foot_wet;
            self.last_sound = None;
            return None;
        }
        let current = foot_wet?;
        let previous = self.previous.replace(current)?;
        if previous == current || bsp_foot_wet ||
            self.last_sound.is_some_and(|last| now.duration_since(last) < std::time::Duration::from_millis(350)) {
            return None;
        }
        self.last_sound = Some(now);
        Some(if current { RiverFootSound::Enter } else { RiverFootSound::Leave })
    }
}

pub struct SoundPresenter {
    vehicle_weapon_table: VehicleWeaponTable,
    emote_warmup: Option<std::sync::mpsc::Receiver<SoundDecodeResult>>,
    assets: SoundAssets,
    backend: Option<AudioBackend>,
    /// Selected at construction/restart; also used if device-less capture is needed.
    mix_rate: u32,
    eal_map: Option<Arc<crate::eal::EalMap>>,
    eal_file: Option<String>,
    /// `s_positionalAudio` / `s_ealFallback`, and what they resolve to on
    /// this level (whether it has an authored `.eal` decides the fallback).
    positional: jka_audio::audio::PositionalAudio,
    eal_fallback: jka_audio::audio::EalFallback,
    acoustic_data_eal: bool,
    engines: jka_audio::audio::AcousticEngines,
    /// The level's Steam Audio scene, kept while another engine owns the
    /// level, so switching to Steam attaches it again.
    steam_mesh: Option<Arc<AcousticMesh>>,
    steam_bake: Option<Arc<SteamAudioBakeData>>,
    echo_bsp: Option<jka_audio::EchoGeometryInput>,
    echofield_settings: jka_audio::EchoSettings,
    eal_hrtf_enabled: bool,
    eal_debug_mode: u8,
    underwater_mode: u8,
    listener_depth_metres: Option<f32>,
    river_foot_contact: RiverFootContact,
    river_ambience: river_ambience::RiverAmbience,
    water_sounds: water_soundscape::WaterSoundscape,
    /// Authored BSP/server oceans; ordinary waterbrush contents are queried
    /// from the authoritative collision world by the session.
    underwater_oceans: Vec<([f32; 3], [f32; 3], f32)>,
    audio_water_collision: Option<jka_movement::CollisionWorld>,
    /// Physical-device backend parked while deterministic demo export owns an
    /// offline software mixer. None during ordinary gameplay.
    offline_restore_backend: Option<AudioBackend>,
    offline_capture_active: bool,
    warnings: HashSet<String>,
    custom_sound_profiles: HashMap<String, CustomSoundProfile>,
    /// Last audible EV_PAIN per entity (CG_PainEvent's 500ms throttle).
    pain_times: HashMap<u16, i32>,
    prep: SoundPrepData,
    /// `cg_entities[item].weapon` pickup debounce (item entity -> expiry time).
    item_pickup_until: HashMap<i32, i32>,
    last_local_equipped_weapon: Option<LocalEquippedWeapon>,
    /// `cent->loopingSound[]` from CG_S_AddRealLoopingSound: persistent
    /// per-entity loops (resolved qpath) until EV_STOPLOOPINGSOUND / EV_MUTE_SOUND.
    event_loops: HashMap<u16, Vec<String>>,
    /// Reliable `kls` commands stop all loops for an entity immediately. The
    /// suppression lasts through the next CG_AddCEntity-style loop rebuild so
    /// a stale snapshot loopSound cannot be re-submitted in the same frame.
    killed_loop_entities: HashSet<u16>,
    inline_model_midpoints: Arc<[[f32; 3]]>,
    tornado: Option<TornadoSound>,
    tornado_layers: Option<TornadoLayers>,
    /// Where the listener last was.
    ears: Option<[f32; 3]>,
    announcer: Announcer,
    /// The `CS_MUSIC` value the level track was last started from.
    map_music: Option<String>,
    ambient: AmbientRuntime,
    /// `s_ambientVolume`.
    ambient_volume: f32,
    epoch: std::time::Instant,
    /// `s_musicMult`: 1 normally, dipped by `MusicDip` and recovering 0.1 per 200 ms.
    music_mult: f32,
    music_mult_time: i32,
    music_dip_until: i32,
    /// `s_musicvolume` (after the unfocused mute).
    music_base: f32,
}

/// `cg.soundBuffer` plus the `cgAnnouncerTime` / limit-warning flags of
/// `CG_CheckLocalSounds`.
#[derive(Default)]
struct Announcer {
    queue: VecDeque<(SoundRequest, Arc<crate::audio::RegisteredSound>)>,
    /// `cg.soundTime`: earliest start of the next queued line.
    sound_time: i32,
    /// `cgAnnouncerTime`: no limit warning before this.
    announcer_time: i32,
    timelimit_warnings: u8,
    fraglimit_warnings: u8,
    /// Warnings restart with each level (CG_MapRestart).
    level_start_time: i32,
    /// (PERS_HITS, PERS_TEAM, viewed client) at the previous snapshot.
    last_hits: Option<(i32, i32, i32)>,
}

/// What the sound of a tornado needs of it, in the map's frame and units.
#[derive(Clone, Debug, PartialEq)]
pub struct TornadoSound {
    /// The entity's own loop.
    pub noise: String,
    pub foot: [f32; 3],
    /// From there to the cloud.
    pub height: f32,
    pub radius: f32,
    /// 0..1 as it forms.
    pub level: f32,
}

/// Hz under which its rumble lies: what carries.
const TORNADO_DEEP: f32 = 220.0;
const TORNADO_DRIVE: f32 = 2.5;
const TORNADO_HOWL: &str = "sound/ambience/outdoor/windy1_lp.wav";
/// Units from the listener its layers are placed at: within the full volume of any loop, JK2's 80 too.
const TORNADO_BESIDE: f32 = 60.0;

struct TornadoLayer {
    name: &'static str,
    volume: f32,
    pitch: f32,
    /// How far up from the listener's height toward the cloud it comes from.
    up: f32,
    /// Distance from the column at which half of it is left, in heights of it.
    half: f32,
}
const TORNADO_LAYERS: [TornadoLayer; 3] = [
    TornadoLayer { name: "rumble", volume: 1.0, pitch: 0.8, up: 0.2, half: 1.0 },
    TornadoLayer { name: "roar", volume: 1.0, pitch: 0.9, up: 0.0, half: 0.35 },
    TornadoLayer { name: "howl", volume: 0.8, pitch: 0.75, up: 0.5, half: 0.5 },
];

struct TornadoLayers { noise: String, sounds: [Option<Arc<crate::audio::RegisteredSound>>; 3] }

impl TornadoSound {
    /// Where a layer is placed for a listener, and its level.
    fn heard(&self, ears: [f32; 3], layer: &TornadoLayer) -> ([f32; 3], f32) {
        let top = self.foot[2] + self.height;
        let level = ears[2].clamp(self.foot[2], top);
        let length = |v: [f32; 3]| v.iter().map(|v| v * v).sum::<f32>().sqrt();
        let to = |z: f32| [self.foot[0] - ears[0], self.foot[1] - ears[1], z - ears[2]];
        let away = (length(to(level)) - self.radius).max(0.0) / self.height.max(1.0);
        let source = to(level + (top - level) * layer.up);
        let far = length(source);
        // In the middle of it, it is all around.
        let beside = TORNADO_BESIDE * (far / self.radius.max(1.0)).min(1.0) / far.max(1.0);
        (std::array::from_fn(|i| ears[i] + source[i] * beside), self.level * layer.volume / (1.0 + away / layer.half))
    }
}

fn emote_owner(connection: Option<u16>, listener: &Listener, entities: &[PresentedEntity], followed: Option<&PresentedEntity>) -> (u16,[f32;3]) {
    let id=connection.unwrap_or(listener.entity);
    let origin=entities.iter().chain(followed.into_iter()).find(|entity|entity.number==id)
        .map(|entity|entity.origin).unwrap_or(listener.origin);
    (id,origin)
}

impl SoundPresenter {
    /// `(sounds, bytes)` held by this presenter's SFX cache.
    pub fn sound_cache_memory(&self) -> (usize, usize) { self.assets.cache_memory() }
    pub fn new(mut assets: AssetSearchPath, mix_khz: u8, steam_audio_enabled: bool, steam_audio_binaural_enabled: bool, steam_audio_environmental_enabled: bool) -> Self {
        let saber_definitions = load_saber_definitions(&mut assets).unwrap_or_else(|error| {
            eprintln!("AUDIO SABER DEFINITIONS UNAVAILABLE (default hum only): {error}");
            SaberDefinitions::default()
        });
        let vehicle_definitions = load_vehicle_definitions(&mut assets).unwrap_or_default();
        let jk2 = jka_assets::pk3::active_jk2().is_some();
        let mix_rate = jka_audio::audio::mix_rate_for_khz(mix_khz, jk2);
        let backend = match AudioBackend::open_at_rate(mix_rate, steam_audio_enabled, steam_audio_binaural_enabled, steam_audio_environmental_enabled) {
            Ok(mut backend) => {
                backend.set_jk2_mode(jk2);
                let info = backend.info();
                // Always logged: the first thing to check when a player hears nothing.
                eprintln!(
                    "AUDIO READY: {}ch device | {} Hz internal mixer | {} | buffer={} | legacy output saturation",
                    info.channels, info.sample_rate, info.sample_format, info.buffer_size
                );
                Some(backend)
            }
            Err(error) => { eprintln!("AUDIO DISABLED: {error}"); None }
        };
        let mut assets = SoundAssets::new(assets);
        assets.set_mixer_rate(mix_rate);
        let ambient_sets = load_ambient_sets(&mut assets);
        Self {
            vehicle_weapon_table: VehicleWeaponTable::default(),
            assets,
            emote_warmup: None,
            backend,
            mix_rate,
            eal_map: None,
            eal_file: None,
            positional: Default::default(),
            eal_fallback: Default::default(),
            acoustic_data_eal: true,
            engines: Default::default(),
            steam_mesh: None,
            steam_bake: None,
            echo_bsp: None,
            echofield_settings: jka_audio::EchoSettings::default(),
            eal_hrtf_enabled: false,
            eal_debug_mode: 0,
            underwater_mode: 2,
            listener_depth_metres: None,
            river_foot_contact: RiverFootContact::default(),
            river_ambience: river_ambience::RiverAmbience::default(),
            water_sounds: Default::default(),
            underwater_oceans: Vec::new(),
            audio_water_collision: None,
            offline_restore_backend: None,
            offline_capture_active: false,
            warnings: HashSet::new(),
            custom_sound_profiles: HashMap::new(),
            pain_times: HashMap::new(),
            prep: SoundPrepData {
                saber_definitions,
                ambient_sets,
                vehicle_definitions,
                game_sounds: Default::default(),
                connection_client_num: None,
                own_taunt_replaced: false,
            },
            item_pickup_until: HashMap::new(),
            last_local_equipped_weapon: None,
            event_loops: HashMap::new(),
            killed_loop_entities: HashSet::new(),
            inline_model_midpoints: Arc::from(Vec::new()),
            tornado: None,
            tornado_layers: None,
            ears: None,
            announcer: Announcer::default(),
            map_music: None,
            ambient: AmbientRuntime::default(),
            ambient_volume: 1.0,
            epoch: std::time::Instant::now(),
            music_mult: 1.0,
            music_mult_time: 0,
            music_dip_until: 0,
            music_base: 0.25,
        }
    }

    pub fn set_tornado(&mut self, tornado: Option<TornadoSound>) { self.tornado = tornado; }

    /// The tornado is heard from its whole column and for kilometres, past any range of the game's own loops. Each
    /// layer therefore plays right beside the listener, on the side it comes from, at the level left of it there.
    fn tornado_loops(&mut self) -> Vec<(LoopRequest, Arc<crate::audio::RegisteredSound>)> {
        let Some(tornado) = self.tornado.clone() else {
            self.tornado_layers = None;
            return Vec::new();
        };
        if self.tornado_layers.as_ref().is_none_or(|layers| layers.noise != tornado.noise) {
            let assets = &mut self.assets;
            let mut layer = |qpath: &str| assets.register(qpath).map(|sound| sound.whole_and_deep(TORNADO_DEEP, 0.95, TORNADO_DRIVE));
            let (noise, howl) = (layer(&tornado.noise), layer(TORNADO_HOWL));
            for (qpath, result) in [(tornado.noise.as_str(), &noise), (TORNADO_HOWL, &howl)] {
                if let Err(error) = result { self.warn_once(qpath, error); }
            }
            let [roar, rumble] = noise.ok().flatten().map_or([None, None], |sounds| sounds.map(Some));
            let howl = howl.ok().flatten().map(|[howl, _]| howl);
            self.tornado_layers = Some(TornadoLayers { noise: tornado.noise.clone(), sounds: [rumble, roar, howl] });
        }
        let (Some(ears), Some(layers)) = (self.ears, &self.tornado_layers) else { return Vec::new() };
        TORNADO_LAYERS.iter().zip(&layers.sounds).enumerate().filter_map(|(i, (layer, sound))| {
            let (origin, volume) = tornado.heard(ears, layer);
            // Past every entity's own emitters; named apart, so that none counts against another's level.
            (volume > 0.002).then_some(LoopRequest { pitch: Some(layer.pitch), emitter: (1 << 20) + i as u64,
                qpath: format!("{}*{}", tornado.noise, layer.name), origin: SoundOrigin::Fixed(origin), volume }).zip(sound.clone())
        }).collect()
    }

    /// OpenJK `cgs.inlineModelMidpoints` for the loaded BSP.
    pub fn set_inline_model_midpoints(&mut self, midpoints: Arc<[[f32; 3]]>) {
        self.inline_model_midpoints = midpoints;
    }

    /// `S_StartBackgroundTrack`: an optional intro followed by a looping track,
    /// streamed from the asset path. An empty intro stops the music.
    pub fn start_background_track(&mut self, intro: &str, looped: &str) {
        let Some(backend) = &mut self.backend else { return };
        let intro = intro.trim();
        if intro.is_empty() {
            backend.stop_music();
            return;
        }
        let looped = if looped.trim().is_empty() { intro } else { looped.trim() };
        let load = |assets: &mut SoundAssets, qpath: &str| assets.read_music(qpath);
        let looped_bytes = match load(&mut self.assets, looped) {
            Ok(bytes) => bytes,
            Err(error) => return self.warn_once(looped, &error),
        };
        // An intro identical to the loop is just the loop.
        let intro_bytes = if intro.eq_ignore_ascii_case(looped) {
            None
        } else {
            match load(&mut self.assets, intro) {
                Ok(bytes) => Some(bytes),
                Err(error) => {
                    self.warn_once(intro, &error);
                    None
                }
            }
        };
        if let Some(backend) = &mut self.backend {
            if let Err(error) = backend.start_music(intro_bytes, looped_bytes) {
                self.warn_once(intro, &error);
            }
        }
    }

    /// `CG_StartMusic`: start the level's `CS_MUSIC` track ("intro loop"). Unless
    /// `force`, an unchanged value keeps whatever plays (a duel track, say).
    fn start_map_music(&mut self, game: &ClientGameState, force: bool) {
        let value = game
            .configstring(CS_MUSIC)
            .map(|bytes| super::bytes_to_lossless_ascii(bytes))
            .unwrap_or_default();
        if !force && self.map_music.as_deref() == Some(value.as_str()) {
            return;
        }
        self.map_music = Some(value.clone());
        let mut words = value.split_whitespace().map(|word| word.trim_matches('"'));
        let intro = words.next().unwrap_or("");
        let looped = words.next().unwrap_or("");
        self.start_background_track(intro, looped);
    }

    /// Reliable `cs CS_MUSIC` side effect from CG_ConfigStringModified.
    pub fn restart_map_music(&mut self, game: &ClientGameState) {
        self.start_map_music(game, true);
    }

    /// TaystJK/OpenJK `kls`: stop looping sound state for this entity now and
    /// prevent the current packet entity from immediately re-adding it.
    pub fn kill_looping_sound(&mut self, entity: u16) {
        self.event_loops.remove(&entity);
        self.killed_loop_entities.insert(entity);
    }

    pub fn set_music_volume(&mut self, level: f32) {
        self.music_base = level;
        self.apply_music_level();
    }

    pub fn set_emote_music_volume(&mut self, level: f32) {
        if let Some(backend) = &mut self.backend { backend.set_emote_music_volume(level); }
    }

    fn apply_music_level(&mut self) {
        if let Some(backend) = &mut self.backend {
            backend.set_music_level(self.music_base * self.music_mult);
        }
    }

    /// CG_SE_UpdateMusic: once the dip time has passed the multiplier climbs back by 0.1 every 200 ms.
    fn update_music_mult(&mut self) {
        if self.music_mult >= 1.0 {
            return;
        }
        let now = self.epoch.elapsed().as_millis().min(i32::MAX as u128) as i32;
        if now < self.music_mult_time {
            return;
        }
        self.music_mult = (self.music_mult + 0.1).min(1.0);
        self.music_mult_time = now + 200;
        self.apply_music_level();
    }

    pub fn game_sounds(&self) -> crate::config::GameOptions {
        self.prep.game_sounds
    }

    pub fn set_game_sounds(&mut self, options: crate::config::GameOptions) {
        self.prep.game_sounds = options;
    }

    /// Set the real client slot owned by the current live network connection.
    /// Spectator follow changes only presentation ownership and must not rewrite
    /// this identity. Demos/local sessions leave it unset.
    pub fn set_connection_client_num(&mut self, client: Option<u16>) {
        self.prep.connection_client_num = client;
    }

    pub fn set_own_taunt_replaced(&mut self, replaced: bool) {
        self.prep.own_taunt_replaced = replaced;
    }

    pub fn prep_data(&self) -> &SoundPrepData {
        &self.prep
    }

    pub fn retry_failed_assets(&mut self) -> Result<usize, String> {
        let retried = self.assets.retry_failed_assets()?;
        self.river_ambience.retry_assets();
        self.water_sounds.retry();
        self.warnings.clear();
        self.custom_sound_profiles.clear();
        self.prep.ambient_sets = load_ambient_sets(&mut self.assets);
        Ok(retried)
    }

    /// OpenJK/TaystJK `CG_CheckPlayerG2Weapons`: play a saber's authored
    /// soundOn/soundOff when the locally equipped weapon changes. The generic
    /// EV_CHANGE_WEAPON deliberately does not emit a saber selection sound.
    /// Only presented, living, non-follow playerStates own this side effect.
    fn update_local_saber_weapon_sound(
        &mut self,
        ps: Option<&jka_protocol::server::PlayerState>,
        player: Option<&PresentedEntity>,
        game: &ClientGameState,
        siege_classes: &[SiegeClassVisual],
        reset: bool,
    ) {
        let Some((ps, player)) = ps.zip(player).filter(|(ps, player)| {
            ps.field_i32("pm_flags").unwrap_or(0) & PMF_FOLLOW == 0
                && ps.persistant[3] != TEAM_SPECTATOR
                && player.entity_type == ET_PLAYER
                && player.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD == 0
                && ps.field_i32("clientNum") == Some(i32::from(player.number))
        }) else {
            self.last_local_equipped_weapon = None;
            return;
        };
        let current = LocalEquippedWeapon {
            client: player.number,
            spawn_count: ps.persistant[4], // PERS_SPAWN_COUNT
            weapon: player.state.field_i32("weapon").unwrap_or(0),
            saber_holstered: player.state.field_i32("saberHolstered").unwrap_or(0),
            saber_in_flight: player.state.field_i32("saberInFlight").unwrap_or(0) != 0,
        };
        let previous = self.last_local_equipped_weapon.replace(current);
        if reset { return; } // new spawn/teleport/seek must not manufacture ignition
        let Some(effect) = previous.and_then(|previous| saber_weapon_transition(previous, current)) else {
            return;
        };
        let paths = if jka_assets::pk3::active_jk2().is_some() {
            // MVSDK cg_players.c: saber equip/unequip uses the original
            // fixed samples, not JKA .sab soundOn/soundOff definitions.
            vec![match effect {
                SaberWeaponSound::On => "sound/weapons/saber/saberon.wav".to_owned(),
                SaberWeaponSound::Off => "sound/weapons/saber/saberoffquick.wav".to_owned(),
            }]
        } else {
            let Some(info) = game.client_info(usize::from(current.client), siege_classes) else {
                return;
            };
            saber_weapon_sound_paths(&self.prep.saber_definitions, &info, effect)
        };
        for qpath in paths {
            match self.assets.register(&qpath) {
                Ok(sound) => {
                    if let Some(backend) = &mut self.backend {
                        backend.play(SoundRequest {
                            qpath,
                            entity: current.client,
                            channel: CHAN_AUTO,
                            origin: SoundOrigin::Entity(player.origin),
                        }, sound);
                    }
                }
                Err(error) => self.warn_once(&qpath, &error),
            }
        }
    }

    /// This frame's looping sounds, as CGame submits them from CG_AddCEntity:
    /// the CG_EntityEffects `loopSound` pass for every entity plus CG_Player's
    /// saber hum. The backend merges and spatializes them per sfx.
    pub fn update_loops(
        &mut self,
        game: &ClientGameState,
        siege_classes: &[SiegeClassVisual],
        entities: &[PresentedEntity],
        followed_entity: Option<&PresentedEntity>,
        listener_entity: u16,
        listener_origin: [f32; 3],
        server_time: i32,
        local_ps: Option<&jka_protocol::server::PlayerState>,
        reset_local_weapon: bool,
    ) {
        if self.backend.is_none() { return; }
        self.update_local_saber_weapon_sound(local_ps, followed_entity, game, siege_classes, reset_local_weapon);
        let mut requests = Vec::new();
        let ambient = self.update_ambient(game, entities, followed_entity, listener_origin, server_time);
        requests.extend(ambient.loops.into_iter().map(|looped| LoopRequest { pitch: None, emitter: looped.emitter,
            qpath: looped.qpath,
            // TaystJK cg_view.c:3100-3104 passes cg.refdef.vieworg to both
            // S_UpdateAmbientSet and S_Respatialize, whose S_AddLoopSounds
            // (snd_dma.cpp:2753) spatializes after listener_origin is set:
            // distance 0, centred. A fixed copy of the eye,
            // submitted before the camera listener, sat a fraction of a unit
            // off it and hard-panned the loop between those two updates.
            origin: if looped.emitter == super::ambient_sets::GLOBAL_AMBIENT_EMITTER {
                SoundOrigin::Local
            } else {
                SoundOrigin::Fixed(looped.origin)
            },
            volume: f32::from(looped.volume) / 255.0 * self.ambient_volume,
        }));
        for shot in ambient.shots {
            match self.assets.register(&shot.qpath) {
                Ok(sound) => {
                    if let Some(backend) = &mut self.backend {
                        backend.play_ambient(
                            SoundRequest {
                                qpath: shot.qpath,
                                entity: shot.entity,
                                channel: CHAN_AMBIENT,
                                origin: SoundOrigin::Fixed(shot.origin),
                            },
                            sound,
                            f32::from(shot.volume) / 255.0 * self.ambient_volume,
                        );
                    }
                }
                Err(error) => self.warn_once(&shot.qpath, &error),
            }
        }
        self.vehicle_weapon_table.sync(&self.prep.vehicle_definitions, game.vehicle_registration_order());
        for entity in audio_entities(entities, followed_entity) {
            if game.duel_hides_missile(entity) { continue; }
            let killed = self.killed_loop_entities.contains(&entity.number);
            if !killed {
                if let Some(mut request) = entity_loop(entity, game, &self.prep.ambient_sets, &self.inline_model_midpoints) {
                    request.pitch = pod_engine_pitch(entity, game, &self.prep.vehicle_definitions);
                    requests.push(request);
                }
                if entity.entity_type == ET_MISSILE {
                    // CG_Missile custom effects suppress stock missile loops.
                    let other = entity.state.field_i32("otherEntityNum2").unwrap_or(0);
                    let flags = entity.state.field_i32("eFlags").unwrap_or(0);
                    if jka_assets::pk3::active_jk2().is_none() && other != 0 && entity.state.field_i32("weapon") != Some(WP_SABER) {
                        if flags & (1 << 11) != 0 {
                            if let Some(weapon) = self.vehicle_weapon_table.get(&self.prep.vehicle_definitions, other)
                                .filter(|w| w.shot_fx.is_some() || w.model.is_some()) {
                                if let Some(qpath) = &weapon.loop_sound {
                                    requests.push(LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 3,
                                        qpath: qpath.clone(), origin: SoundOrigin::Fixed(entity.origin), volume: 1.0 });
                                }
                            }
                        }
                    } else if let Some(request) = missile_loop(entity) {
                        requests.push(request);
                    }
                }
                if let Some(loops) = self.event_loops.get(&entity.number) {
                    let origin = SoundOrigin::Fixed(loop_origin(entity, &self.inline_model_midpoints));
                    requests.extend(loops.iter().map(|qpath| LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 1, qpath: qpath.clone(), origin, volume: 1.0 }));
                }
            }
            if entity.entity_type == ET_PLAYER {
                // `kls` targets entity loop sounds, not the player's separately
                // submitted saber hum path.
                saber_hum_loops(entity, game, siege_classes, &self.prep.saber_definitions, listener_entity, &mut requests);
            }
            if entity.entity_type == ET_PLAYER || entity.entity_type == ET_NPC {
                // CG_Player's jetpack path is also used for Ghoul2 NPCs (for
                // example Boba-style NPCs), so do not restrict the loops to
                // client slots only.
                jetpack_loops(entity, game, listener_entity, &mut requests);
            }
        }
        self.killed_loop_entities.clear();
        let mut resolved = self.tornado_loops();
        for request in requests {
            match self.assets.register(&request.qpath) {
                Ok(sound) => resolved.push((request, sound)),
                Err(error) => self.warn_once(&request.qpath, &error),
            }
        }
        if let Some(backend) = &mut self.backend {
            backend.set_loops(resolved);
        }
    }

    /// `S_UpdateAmbientSet` for the worldspawn set plus `S_AddLocalSet` for every
    /// entity carrying a `soundSetIndex` (movers use theirs for door sounds only).
    /// Source audio and animation are scheduled by crate::emotes from the
    /// same monotonic clock. World sounds travel through the normal Steam Audio
    /// spatialization; preview sounds are head-locked 1P sources.
    pub fn play_emote_sound(
        &mut self, qpath: &str,
        lane: crate::emotes::AudioLane,
        mode: crate::emotes::AudioMode,
        source: Option<(u16, [f32; 3])>,
        loop_start_sample: Option<u64>,
    ) {
        self.poll_emote_warmup();
        const CHAN_EMOTE_MUSIC: i32 = 14;
        const CHAN_EMOTE_FOLEY: i32 = 15;
        if self.backend.is_none() { return; }
        let (entity, origin) = match mode {
            crate::emotes::AudioMode::Preview => (1023, SoundOrigin::Local),
            crate::emotes::AudioMode::World => {
                let Some((entity, position)) = source else { return; };
                (entity, SoundOrigin::Entity(position))
            }
        };
        let channel = match lane {
            crate::emotes::AudioLane::Music => CHAN_EMOTE_MUSIC,
            crate::emotes::AudioLane::Foley => CHAN_EMOTE_FOLEY,
        };
        let prepared = if qpath.starts_with("emotes/.bundles/") { self.assets.prepared_emote(qpath) } else { self.assets.register(qpath) };
        match prepared {
            Ok(sound) => {
                if let Some(backend) = &mut self.backend {
                    backend.mute(entity, channel);
                    backend.play_emote(SoundRequest {
                        qpath: qpath.to_owned(), entity, channel, origin,
                    }, sound, loop_start_sample);
                }
            }
            Err(error) => self.warn_once(qpath, &error),
        }
    }

    /// Predecode a bounded set of favorite tracks while the hold wheel is open.
    pub fn warm_emote_audio(&mut self, paths: &[String]) {
        self.poll_emote_warmup();
        if self.emote_warmup.is_some() || self.backend.is_none() { return; }
        let mut seen = HashSet::new();
        let paths: Vec<_> = paths.iter().filter(|p| !self.assets.emote_cached(p) && seen.insert((*p).clone()))
            .take(8).cloned().collect();
        if paths.is_empty() { return; }
        let (tx, rx) = std::sync::mpsc::sync_channel(2);
        if std::thread::Builder::new().name("emote-audio-cache".into()).spawn(move || {
            let mut budget = 8 * 1024 * 1024;
            for path in paths {
                // Bundle I/O and decoding both happen on this worker.
                let Ok(Some(bytes)) = crate::emotes::read_asset(&path, budget) else { continue; };
                budget -= bytes.len();
                let job = crate::audio::SoundDecodeJob::from_emote(path, bytes);
                if tx.send(job.decode()).is_err() { break; }
            }
        }).is_ok() { self.emote_warmup = Some(rx); }
    }
    fn poll_emote_warmup(&mut self) {
        let Some(rx) = self.emote_warmup.as_ref() else { return; };
        let mut done = false;
        loop {
            match rx.try_recv() {
                Ok(result) => { let _ = self.assets.cache_emote_decode(result); }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => { done = true; break; }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
        if done { self.emote_warmup = None; }
    }

    pub fn stop_emote_sound(
        &mut self, entity: Option<u16>, lane: Option<crate::emotes::AudioLane>,
    ) {
        if let Some(backend) = &mut self.backend {
            let number = entity.unwrap_or(1023);
            if lane.is_none() || lane == Some(crate::emotes::AudioLane::Music) {
                backend.mute(number, 14);
            }
            if lane.is_none() || lane == Some(crate::emotes::AudioLane::Foley) {
                backend.mute(number, 15);
            }
        }
    }

    fn update_ambient(
        &mut self,
        game: &ClientGameState,
        entities: &[PresentedEntity],
        followed_entity: Option<&PresentedEntity>,
        listener_origin: [f32; 3],
        server_time: i32,
    ) -> AmbientFrame {
        let mut frame = AmbientFrame::default();
        if !self.prep.game_sounds.ambient {
            return frame;
        }
        let now = self.epoch.elapsed().as_millis().min(i32::MAX as u128) as i32;
        let global = game
            .configstring(CS_GLOBAL_AMBIENT_SET)
            .map(super::bytes_to_lossless_ascii)
            .filter(|name| !name.trim().is_empty());
        if let Some(name) = global {
            self.ambient.update_global(&self.prep.ambient_sets, &name, listener_origin, now, &mut frame);
        }
        for entity in audio_entities(entities, followed_entity) {
            let index = entity.state.field_i32("soundSetIndex").unwrap_or(0);
            if index == 0 || entity.entity_type == super::ET_MOVER {
                continue;
            }
            let Some(name) = u16::try_from(index)
                .ok()
                .and_then(|index| CS_AMBIENT_SET.checked_add(index))
                .and_then(|cs| game.configstring(cs))
                .map(super::bytes_to_lossless_ascii)
                .filter(|name| !name.trim().is_empty())
            else {
                continue;
            };
            self.ambient.update_local(
                &self.prep.ambient_sets,
                &name,
                listener_origin,
                entity.origin,
                entity.number,
                server_time,
                &mut frame,
            );
        }
        frame
    }

    /// An authored FX `sound` primitive or a manually emitted blade/world
    /// contact sound, retaining the call-site entity and channel semantics.
    pub fn play_fx_sound(&mut self, qpath: &str, origin: [f32; 3], entity: u16, channel: i32) {
        if self.replace_water_path(qpath, entity, origin) { return ; }
        if self.backend.is_none() {
            return;
        }
        match self.assets.register(qpath) {
            Ok(sound) => {
                if let Some(backend) = &mut self.backend {
                    backend.play(
                        SoundRequest { qpath: qpath.to_owned(), entity, channel, origin: SoundOrigin::Fixed(origin) },
                        sound,
                    );
                }
            }
            Err(error) => self.warn_once(qpath, &error),
        }
    }

    /// `S_StartSound(origin, entnum, channel, sfx)` from predicted BG code. A
    /// NULL origin follows the entity, starting from `position`.
    pub fn play_entity_sound(&mut self, qpath: &str, entity: u16, channel: i32, position: [f32; 3], fixed: bool) {
        if self.replace_water_path(qpath, entity, position) { return ; }
        if self.backend.is_none() {
            return;
        }
        match self.assets.register(qpath) {
            Ok(sound) => {
                if let Some(backend) = &mut self.backend {
                    let origin = if fixed { SoundOrigin::Fixed(position) } else { SoundOrigin::Entity(position) };
                    backend.play(SoundRequest { qpath: qpath.to_owned(), entity, channel, origin }, sound);
                }
            }
            Err(error) => self.warn_once(qpath, &error),
        }
    }

    /// `S_StartSound(NULL, clientNum, CHAN_BODY, sfx)`: one footstep of player
    /// `entity`, from `position` until the mixer knows where that player is.
    /// Whether the sound was handed to the backend (`false`: no backend, or the
    /// sample could not be registered, which is also warned about once).
    pub fn play_footstep(&mut self, qpath: &str, entity: u16, position: [f32; 3]) -> bool {
        if self.replace_water_path(qpath, entity, position) { return true; }
        const CHAN_BODY: i32 = 6;
        if self.backend.is_none() {
            return false;
        }
        match self.assets.register(qpath) {
            Ok(sound) => {
                if let Some(backend) = &mut self.backend {
                    backend.play(
                        SoundRequest { qpath: qpath.to_owned(), entity, channel: CHAN_BODY, origin: SoundOrigin::Entity(position) },
                        sound,
                    );
                }
                true
            }
            Err(error) => {
                self.warn_once(qpath, &error);
                false
            }
        }
    }

    /// `S_StartLocalSound(sfx, CHAN_LOCAL_SOUND)`: a head-locked interface sound.
    pub fn play_local_sound(&mut self, candidates: &[&str]) -> bool {
        self.play_local_channel(candidates, 8)
    }

    /// CHAN_AUTO keeps short effects independent of subsequent interface clicks.
    pub fn play_local_effect(&mut self, candidates: &[&str]) -> bool {
        self.play_local_channel(candidates, 0)
    }

    /// A sound the caller prepared itself, all around the listener.
    pub fn play_prepared(&mut self, qpath: &str, sound: Arc<crate::audio::RegisteredSound>, volume: f32) {
        if let Some(backend) = &mut self.backend {
            backend.play_ambient(
                SoundRequest { qpath: qpath.to_owned(), entity: 1023, channel: 0, origin: SoundOrigin::Local }, sound, volume);
        }
    }

    fn play_local_channel(&mut self, candidates: &[&str], channel:i32) -> bool {
        if self.backend.is_none() {
            return false;
        }
        for qpath in candidates {
            match self.assets.register(qpath) {
                Ok(sound) => {
                    if let Some(backend) = &mut self.backend {
                        backend.play(
                            SoundRequest { qpath: (*qpath).to_owned(), entity: 1023, channel, origin: SoundOrigin::Local },
                            sound,
                        );
                        return true;
                    }
                    return false;
                }
                Err(error) => self.warn_once(qpath, &error),
            }
        }
        false
    }

    /// `spawnspeaker`: a VFS sound of any supported format, uncached.
    pub fn gameplay_media_source(&self) -> SoundAssets { self.assets.gameplay_media_source() }

    pub fn install_gameplay_media(&mut self, source: SoundAssets, profiles: VoiceProfiles) -> bool {
        if !self.assets.install_gameplay_media(source) { return false; }
        for (key, profile) in profiles.0 { self.custom_sound_profiles.entry(key).or_insert(profile); }
        true
    }

    /// Voices of `clients` and `npc_banks` (`*$dir` entries of CS_SOUNDS) and
    /// the waves of the ambient sets named by these configstrings.
    pub fn voice_plan(&self, game: &ClientGameState, siege: &[SiegeClassVisual],
        clients: &[usize], npc_banks: Vec<String>, ambient_sets: &[u16]) -> VoicePlan {
        let mut ambient = Vec::new();
        for &index in ambient_sets {
            let Some(name) = game.configstring(index).map(super::bytes_to_lossless_ascii) else { continue; };
            let name = name.trim();
            if name.is_empty() || index == CS_GLOBAL_AMBIENT_SET && name.eq_ignore_ascii_case("default") { continue; }
            let Some((bmodel, waves)) = self.prep.ambient_sets.waves(name) else { continue; };
            if bmodel || self.prep.game_sounds.ambient { ambient.extend(waves.map(str::to_owned)); }
        }
        let jk2 = jka_assets::pk3::active_jk2().is_some();
        VoicePlan {
            ambient,
            npc_banks,
            clients: clients.iter().filter_map(|&client| game.client_info(client, siege)).collect(),
            team_voices: !jk2 && game.gametype() >= super::GT_TEAM,
            jk2,
        }
    }

    pub fn register_test_sound(&mut self, qpath: &str) -> Result<Arc<crate::audio::RegisteredSound>, String> {
        self.assets.read_test_sound(qpath)
    }

    pub fn play_steam_audio_test(&mut self, name: &str, sound: Arc<crate::audio::RegisteredSound>, origin: [f32; 3], volume: f32, looping: bool) -> bool {
        let Some(backend) = &mut self.backend else { return false };
        backend.play_steam_audio_test(name, sound, origin, volume, looping);
        true
    }

    pub fn clear_steam_audio_tests(&mut self) -> usize {
        self.backend.as_mut().map_or(0, crate::audio::AudioBackend::clear_steam_audio_tests)
    }

    pub fn start_mix_capture(&mut self, seconds: f32, path: std::path::PathBuf, float: bool) -> bool {
        let Some(backend) = self.backend.as_mut() else { return false };
        backend.start_mix_capture(seconds, path, float);
        true
    }

    pub fn start_steam_audio_capture(&mut self, seconds: f32, path: std::path::PathBuf) -> Result<(), String> {
        self.backend.as_mut().ok_or_else(|| "no game sound system".to_owned())?.start_steam_audio_capture(seconds, path)
    }

    pub fn steam_audio_scene(&self) -> Option<(Arc<jka_assets::bsp::AcousticMesh>, Arc<[crate::steam_audio::SteamMover]>)> {
        self.backend.as_ref()?.steam_audio_scene()
    }

    /// The level's authored `.eal` (zones, presets, obstacles), if it has one.
    pub fn eal_map(&self) -> Option<&Arc<crate::eal::EalMap>> { self.eal_map.as_ref() }

    pub fn audio_debug(&self) -> Option<crate::audio::AudioDebugSnapshot> {
        self.backend.as_ref().map(crate::audio::AudioBackend::audio_debug)
    }

    /// `S_StartLocalSound(sfx, CHAN_ANNOUNCER)`: head-locked reward/announcer
    /// audio. The first registered candidate wins, matching the existing local
    /// UI-sound fallback behavior without bypassing SoundPresenter.
    pub fn play_announcer_sound(&mut self, candidates: &[&str]) {
        if self.backend.is_none() {
            return;
        }
        for qpath in candidates {
            let resolved = tables::announcer_asset_path(
                qpath, jka_assets::pk3::active_jk2().is_some(),
            );
            match self.assets.register(&resolved) {
                Ok(sound) => {
                    if let Some(backend) = &mut self.backend {
                        backend.play(
                            SoundRequest { qpath: resolved.into_owned(), entity: 1023, channel: CHAN_ANNOUNCER, origin: SoundOrigin::Local },
                            sound,
                        );
                    }
                    return;
                }
                Err(error) => self.warn_once(&resolved, &error),
            }
        }
    }

    fn warn_once(&mut self, qpath: &str, error: &str) {
        if self.warnings.len() < 4096 && self.warnings.insert(qpath.to_owned()) {
            eprintln!("AUDIO ASSET WARNING: {qpath}: {error}");
        }
    }

    pub fn recorded_player_frame(&mut self, listener:Listener, ghost_entity:u16, entity:&PresentedEntity, game:&ClientGameState, audible:bool) {
        let mut recorded=entity.clone();
        recorded.number=listener.entity;recorded.state.number=listener.entity;
        let mut requests=Vec::new();
        if audible {
            saber_hum_loops(&recorded,game,&[],&self.prep.saber_definitions,listener.entity,&mut requests);
            jetpack_loops(&recorded,game,listener.entity,&mut requests);
        }
        let mut resolved=Vec::new();
        for request in requests {
            match self.assets.register(&request.qpath) {
                Ok(sound)=>resolved.push((request,sound)),
                Err(error)=>self.warn_once(&request.qpath,&error),
            }
        }
        if let Some(backend)=&mut self.backend {
            backend.set_loops(resolved);
            backend.frame(listener,[(listener.entity,entity.origin),(ghost_entity,entity.origin)].into_iter());
        }
    }

    pub fn play_recorded_player_event(&mut self, event:&PresentationEvent, game:&ClientGameState, siege_classes:&[SiegeClassVisual]) {
        let prepared=prepare_sound_event(event,game,siege_classes,&self.prep);
        self.dispatch_prepared(event,game,siege_classes,event.server_time,prepared);
    }

    /// Set the independent river ambience level without restarting audio.
    pub fn set_ambient_volume(&mut self, volume: f32) {
        self.ambient_volume = volume.clamp(0.0, 1.0);
    }

    pub fn set_river_volume(&mut self, volume: f32) {
        self.river_ambience.set_volume(volume, self.backend.as_mut());
    }

    /// Set the archived listener-only effect live. No backend restart.
    pub fn set_underwater_mode(&mut self, mode: u8) {
        self.underwater_mode = if mode == 0 { 0 } else { 2 };
        if let Some(backend) = &mut self.backend {
            backend.set_underwater(self.underwater_mode, self.listener_depth_metres);
        }
    }

    pub fn underwater_enabled(&self) -> bool { self.underwater_mode != 0 || self.engines.echofield_reverb || self.water_sounds.settings.enabled }

    pub fn set_water_sound_settings(&mut self, settings: WaterSoundSettings) {
        if self.water_sounds.settings.enabled != settings.enabled { self.water_sounds.reset(); }
        self.water_sounds.settings = settings;
        if !settings.enabled {
            if let Some(backend) = &mut self.backend { backend.clear_water_sounds(); }
        }
    }

    /// The Tidewater sea the open-sea beds follow, each frame: the wind speeds of its
    /// ocean and wind loops (none without that sea) and the map water it replaces.
    pub fn set_open_sea(&mut self, winds: Option<[f32; 2]>, promoted: &[crate::ocean::appearance::PromotedOcean]) {
        self.water_sounds.sea_winds = winds;
        // Render space to JKA: Y is up and Z is negative JKA Y.
        let pools = promoted.iter().map(|pool| {
            let s = pool.surface;
            ([s.minimum[0], -s.maximum[1], s.plane_height], [s.maximum[0], -s.minimum[1], s.plane_height], s.plane_height)
        });
        if !pools.clone().eq(self.water_sounds.sea_pools.iter().copied()) {
            self.water_sounds.sea_pools = pools.collect();
        }
    }

    pub fn stop_marine_sounds(&mut self) {
        self.water_sounds.marine = Default::default();
        if let Some(backend) = &mut self.backend { backend.stop_marine_shots(); }
    }

    pub fn marine_sound(&mut self, event: crate::renderer::MarineSound) {
        let settings = self.water_sounds.settings;
        if !settings.enabled || (self.listener_depth_metres.is_none()
            && event.cue != crate::renderer::MarineCue::Splash) { return; }
        if let Some(backend) = &mut self.backend {
            self.water_sounds.marine.request(&mut self.assets, backend, settings, event);
        }
    }

    /// Vehicles at the sea, as the renderer's wake simulation has them.
    pub fn vehicle_water_sounds(&mut self, sounds: &[crate::vehicle_fx::WaterSound]) {
        if self.backend.is_some() { self.water_sounds.report_vehicles(sounds); }
    }

    fn water_at(&mut self, p: [f32; 3]) -> bool {
        use jka_movement::{TraceWorld, ENTITY_NONE};
        self.underwater_oceans.iter().any(|(lo, hi, z)| p[0]>=lo[0] && p[0]<=hi[0] && p[1]>=lo[1] && p[1]<=hi[1] && p[2]>=lo[2] && p[2]<=*z)
            || self.audio_water_collision.as_mut().is_some_and(|world| world.point_contents(p, ENTITY_NONE)&4 != 0)
    }

    fn water_shot(&mut self, kind: &str, entity: u16, origin: [f32;3], strength: f32) -> bool {
        if !self.water_sounds.settings.enabled { return false; }
        self.backend.as_mut().is_some_and(|b| self.water_sounds.shot(b, kind, entity, SoundOrigin::Entity(origin), strength))
    }

    fn replace_water_path(&mut self, path: &str, entity: u16, origin: [f32;3]) -> bool {
        if !self.water_sounds.settings.enabled { return false; }
        let kind = match path {
            "sound/player/watr_in.wav" => "soft_splash",
            "sound/player/watr_out.wav" => "emerge",
            "sound/player/watr_un.wav" => "submerge",
            _ if path.starts_with("sound/player/footsteps/water_run") => {
                if self.water_at([origin[0], origin[1], origin[2]+24.0]) { "uw_swim" } else { "step_water" }
            }
            _ => return false,
        };
        self.water_shot(kind, entity, origin, 0.5)
    }

    fn replace_water_event(&mut self, event: &PresentationEvent) -> bool {
        if !self.water_sounds.settings.enabled { return false; }
        use EntityEvent::*;
        let p = event.position;
        let speed = super::entity_vec3(&event.state, "pos.trDelta").map_or(0.0, |v| -v[2]);
        let strength = (speed / (12.0 * crate::ocean::OCEAN_UNITS_PER_METER)).clamp(0.2, 1.0);
        let kind = match event.event {
            EV_FOOTSPLASH | EV_FOOTWADE => "step_water",
            EV_SWIM => if self.water_at([p[0],p[1],p[2]+24.0]) { "uw_swim" } else { "swim" },
            EV_WATER_TOUCH => if strength >= 0.6 { "splash" } else { "soft_splash" },
            EV_WATER_UNDER => "submerge",
            EV_WATER_LEAVE => "emerge",
            EV_WATER_CLEAR => { self.water_shot("emerge", event.entity_num, p, 1.0); return false; } // retain stock gasp
            _ => return false,
        };
        self.water_shot(kind, event.entity_num, p, strength)
    }

    pub fn set_echofield_weather(&mut self, hour: f32, rains: bool, storm: bool, wind: f32, temperature: f32) {
        if let Some(backend) = &mut self.backend {
            backend.set_echofield_weather(hour, rains, storm, wind, temperature);
        }
    }

    pub fn set_echofield_settings(&mut self, settings: jka_audio::EchoSettings) {
        self.echofield_settings = settings;
        if let Some(backend) = &mut self.backend {
            backend.set_echofield_settings(settings);
        }
    }

    /// Client-only counterpart of JKA EV_WATER_TOUCH / EV_WATER_LEAVE.
    /// BSP-liquid events remain server-authoritative; never double-play when
    /// the player's foot is already inside a normal water volume. Splash
    /// sounds work even with s_underwater 0 (that cvar controls only filtering).
    pub fn update_river_foot_contact(&mut self, foot_wet: Option<bool>,
        bsp_foot_wet: bool, player_origin: [f32; 3], player: u16, discontinuity: bool)
    {
        let transition = self.river_foot_contact.update(foot_wet, bsp_foot_wet,
            discontinuity, std::time::Instant::now());
        let Some(transition) = transition else { return; };
        let sound = match transition {
            RiverFootSound::Enter => "sound/player/watr_in.wav",
            RiverFootSound::Leave => "sound/player/watr_out.wav",
        };
        self.play_fx_sound(sound, player_origin, player, CHAN_AUTO);
    }

    pub fn set_underwater_oceans(&mut self, oceans: &[crate::ocean::authoring::AuthoredOcean]) {
        self.water_sounds.reset();
        self.underwater_oceans.clear();
        self.underwater_oceans.extend(oceans.iter().map(|o| (o.mins, o.maxs, o.height)));
        self.install_water_source_query();
    }

    fn install_water_source_query(&mut self) {
        use jka_movement::{TraceWorld, ENTITY_NONE};
        let mut collision = self.audio_water_collision.clone();
        let oceans = self.underwater_oceans.clone();
        if let Some(backend) = &mut self.backend {
            backend.set_water_source_query(Some(Box::new(move |p| {
                oceans.iter().any(|(mins, maxs, height)| {
                    p[0] >= mins[0] && p[0] <= maxs[0] && p[1] >= mins[1] && p[1] <= maxs[1]
                        && p[2] >= mins[2] && p[2] <= *height
                }) || collision.as_mut().is_some_and(|world| world.point_contents(p, ENTITY_NONE) & 0x4 != 0)
            })));
        }
    }

    pub fn frame(
        &mut self,
        listener: Listener,
        entities: &[PresentedEntity],
        followed_entity: Option<&PresentedEntity>,
        water_depth_metres: Option<f32>,
    ) {
        self.ears = Some(listener.origin);
        // The waterHeight plane is in JKA Z, unlike renderer Y. Unlike an
        // infinite ocean plane, check the authored map brush bounds too.
        let authored_depth = self.underwater_oceans.iter().filter_map(|(mins, maxs, height)| {
            let p = listener.origin;
            (p[0] >= mins[0] && p[0] <= maxs[0] &&
             p[1] >= mins[1] && p[1] <= maxs[1] &&
             p[2] >= mins[2] && p[2] <= *height)
                .then(|| (*height - p[2]) / crate::ocean::OCEAN_UNITS_PER_METER)
        }).reduce(f32::max);
        self.listener_depth_metres = water_depth_metres.into_iter().chain(authored_depth).reduce(f32::max);
        // Offline sessions have no connection ID; first-person presentation may
        self.poll_emote_warmup();
        for result in crate::emotes::poll_prepared_audio() { let _ = self.assets.cache_emote_decode(result); }
        // also omit the local body from entities. The listener is still valid.
        let owner = Some(emote_owner(self.prep.connection_client_num, &listener, entities, followed_entity));
        let commands = if self.backend.is_some() { crate::emotes::poll_audio() } else { Vec::new() };
        for command in commands {
            match command {
                crate::emotes::AudioCommand::StopAll => {
                    self.stop_emote_sound(Some(1023), None);
                    if let Some((entity, _)) = owner {
                        self.stop_emote_sound(Some(entity), None);
                    }
                }
                crate::emotes::AudioCommand::StopLane(lane) => {
                    self.stop_emote_sound(Some(1023), Some(lane));
                    if let Some((entity, _)) = owner {
                        self.stop_emote_sound(Some(entity), Some(lane));
                    }
                }
                crate::emotes::AudioCommand::Play { wav, lane, mode, loop_start_sample } => {
                    self.play_emote_sound(&wav, lane, mode, owner, loop_start_sample);
                }
            }
        }
        let (decoded, commands) = crate::emotes::network::poll_audio();
        for result in decoded { let _ = self.assets.cache_emote_decode(result); }
        for (entity, command) in commands {
            let source = entities.iter().chain(followed_entity).find(|e| e.number == entity)
                .map(|e| (entity, e.origin));
            match command {
                crate::emotes::AudioCommand::StopAll => self.stop_emote_sound(Some(entity), None),
                crate::emotes::AudioCommand::StopLane(lane) => self.stop_emote_sound(Some(entity), Some(lane)),
                crate::emotes::AudioCommand::Play { wav, lane, mode, loop_start_sample } => {
                    self.play_emote_sound(&wav, lane, mode, source, loop_start_sample);
                }
            }
        }
        if let Some(backend) = &mut self.backend {
            backend.set_underwater(self.underwater_mode, self.listener_depth_metres);
            self.river_ambience.update(&mut self.assets, backend, listener.origin);
            backend.set_echofield_movers(audio_entities(entities, followed_entity).filter_map(|entity| {
                if entity.state.field_i32("solid") != Some(SOLID_BMODEL) {
                    return None;
                }
                let model = usize::try_from(entity.state.field_i32("modelindex")?).ok()?;
                (model > 0).then(|| jka_audio::EchoMover {
                    entity: entity.number,
                    model,
                    origin: entity.origin,
                    axis: crate::cgame::weapon_fx::angles_to_axis(entity.angles),
                })
            }));
            // CG_SetEntitySoundPosition: a brush model (door, lift) sounds
            // from its middle, not its origin (the map origin for most).
            let midpoints = &self.inline_model_midpoints;
            backend.frame(
                listener,
                audio_entities(entities, followed_entity)
                    .map(|entity| (entity.number, loop_origin(entity, midpoints))),
            );
            self.water_sounds.update(&mut self.assets, backend, listener, self.listener_depth_metres,
                &self.underwater_oceans, self.audio_water_collision.as_mut());
        }
    }
    /// `CG_PlayBufferedSounds` and the timelimit/fraglimit announcer warnings of
    /// `CG_CheckLocalSounds`, run once per presentation frame at snapshot time.
    pub fn update_announcer(&mut self, game: &ClientGameState, siege_classes: &[SiegeClassVisual], now: i32) {
        if self.backend.is_none() {
            return;
        }
        self.update_hit_feedback(game, siege_classes);
        self.update_music_mult();
        self.start_map_music(game, false);
        let limits = game.match_limits();
        if limits.level_start_time != self.announcer.level_start_time {
            self.announcer.level_start_time = limits.level_start_time;
            self.announcer.timelimit_warnings = 0;
            self.announcer.fraglimit_warnings = 0;
        }
        let gametype = game.gametype();
        let mut warning = None; // (qpath, buffered)
        if self.announcer.announcer_time < now && limits.timelimit > 0 {
            let msec = now - limits.level_start_time;
            let warnings = self.announcer.timelimit_warnings;
            if warnings & 4 == 0 && msec > (limits.timelimit * 60 + 2) * 1000 {
                self.announcer.timelimit_warnings |= 1 | 2 | 4;
                warning = Some((TIED_LEAD_SOUND, false));
            } else if warnings & 2 == 0 && msec > (limits.timelimit - 1) * 60 * 1000 {
                self.announcer.timelimit_warnings |= 1 | 2;
                warning = Some((ONE_MINUTE_SOUND, false));
                self.announcer.announcer_time = now + ANNOUNCER_HOLD_MS;
            } else if limits.timelimit > 5 && warnings & 1 == 0 && msec > (limits.timelimit - 5) * 60 * 1000 {
                self.announcer.timelimit_warnings |= 1;
                warning = Some((FIVE_MINUTE_SOUND, false));
                self.announcer.announcer_time = now + ANNOUNCER_HOLD_MS;
            }
        }
        if warning.is_none()
            && limits.fraglimit > 0
            && gametype < GT_CTF
            && !matches!(gametype, GT_DUEL | GT_POWERDUEL | GT_SIEGE)
            && self.announcer.announcer_time < now
        {
            let mut high_score = limits.scores1;
            if gametype == GT_TEAM && limits.scores2 > high_score {
                high_score = limits.scores2;
            }
            let warnings = self.announcer.fraglimit_warnings;
            if warnings & 4 == 0 && high_score == limits.fraglimit - 1 {
                self.announcer.fraglimit_warnings |= 1 | 2 | 4;
                warning = Some((ONE_FRAG_SOUND, true));
            } else if limits.fraglimit > 2 && warnings & 2 == 0 && high_score == limits.fraglimit - 2 {
                self.announcer.fraglimit_warnings |= 1 | 2;
                warning = Some((TWO_FRAG_SOUND, true));
            } else if limits.fraglimit > 3 && warnings & 1 == 0 && high_score == limits.fraglimit - 3 {
                self.announcer.fraglimit_warnings |= 1;
                warning = Some((THREE_FRAG_SOUND, true));
            }
            if warning.is_some() {
                self.announcer.announcer_time = now + ANNOUNCER_HOLD_MS;
            }
        }
        if let (Some((qpath, buffered)), Some(entity)) = (warning, game.current_snapshot()
            .and_then(|snapshot| snapshot.player_state.field_i32("clientNum"))
            .and_then(|value| u16::try_from(value).ok()))
        {
            let mut request = SoundRequest { qpath: qpath.to_owned(), entity, channel: CHAN_ANNOUNCER, origin: SoundOrigin::Local };
            match self.register_request(game, siege_classes, &mut request) {
                Ok(found) if buffered => {
                    if self.announcer.queue.len() + 1 >= MAX_SOUNDBUFFER {
                        self.announcer.queue.pop_front();
                    }
                    self.announcer.queue.push_back((request, found));
                }
                Ok(found) => {
                    if let Some(backend) = &mut self.backend {
                        backend.play(request, found);
                    }
                }
                Err(error) => self.warn_once(&request.qpath, &error),
            }
        }
        // CG_PlayBufferedSounds.
        if self.announcer.sound_time < now {
            if let Some((request, found)) = self.announcer.queue.pop_front() {
                if let Some(backend) = &mut self.backend {
                    backend.play(request, found);
                }
                self.announcer.sound_time = now + SOUNDBUFFER_SPACING_MS;
            }
        }
    }

    /// `CG_CheckLocalSounds` hit changes (cg_hitsounds): a rise in PERS_HITS is a
    /// hit on an enemy, a fall is a hit on a teammate.
    fn update_hit_feedback(&mut self, game: &ClientGameState, siege_classes: &[SiegeClassVisual]) {
        const PERS_HITS: usize = 1;
        const PERS_TEAM: usize = 3;
        let Some(ps) = game.presentation_player_state() else {
            // A reconstructed demo POV has no complete playerState, so hit
            // counters belong to the recorder and must not leak into this view.
            self.announcer.last_hits = None;
            return;
        };
        let (hits, team) = (ps.persistant[PERS_HITS], ps.persistant[PERS_TEAM]);
        let previous = self.announcer.last_hits.replace((hits, team, ps.field_i32("clientNum").unwrap_or(-1)));
        let Some((old_hits, old_team, old_client)) = previous else { return };
        // A team change or a different viewed client resets the comparison.
        if old_team != team || old_client != ps.field_i32("clientNum").unwrap_or(-1) || hits == old_hits {
            return;
        }
        let level = self.prep.game_sounds.hit;
        let qpath = if hits > old_hits {
            match level {
                1..=4 => HIT_SOUNDS[usize::from(level) - 1],
                _ => return,
            }
        } else if level > 0 {
            HIT_TEAM_SOUND
        } else {
            return;
        };
        let Some(entity) = u16::try_from(ps.field_i32("clientNum").unwrap_or(-1)).ok() else { return };
        let mut request = SoundRequest { qpath: qpath.to_owned(), entity, channel: CHAN_LOCAL, origin: SoundOrigin::Local };
        match self.register_request(game, siege_classes, &mut request) {
            Ok(found) => {
                if let Some(backend) = &mut self.backend {
                    backend.play(request, found);
                }
            }
            Err(error) => self.warn_once(&request.qpath, &error),
        }
    }

    /// Route presentation audio into a caller-drained 48 kHz stereo software
    /// source. The physical backend is cleared and parked so export never plays
    /// sped-up/offline audio through the user's speakers.
    pub fn begin_offline_capture(
        &mut self,
        game: &ClientGameState,
    ) -> Result<jka_audio::audio::OfflineOutput, String> {
        if self.offline_capture_active {
            return Err("offline audio capture is already active".into());
        }
        let mut live = self.backend.take();
        let (offline, output) = if let Some(backend) = live.as_ref() {
            backend.offline_like()
        } else {
            AudioBackend::offline_at_rate(self.mix_rate)
        };
        if let Some(backend) = live.as_mut() {
            backend.clear();
        }
        self.offline_restore_backend = live;
        self.offline_capture_active = true;
        self.backend = Some(offline);
        self.install_water_source_query();
        if let Some(backend) = &mut self.backend {
            backend.set_jk2_mode(jka_assets::pk3::active_jk2().is_some());
            backend.set_underwater(self.underwater_mode, self.listener_depth_metres);
            if self.offline_restore_backend.is_none() {
                backend.set_eal_hrtf_enabled(self.eal_hrtf_enabled);
                backend.set_echofield_settings(self.echofield_settings);
                backend.set_echo_ambience_assets(self.assets.echo_ambience_reader());
                backend.set_acoustic_map_routed(
                    self.eal_file.clone(),
                    self.eal_map.clone(),
                    self.echo_bsp.clone(),
                    self.engines,
                );
            }
        }
        self.map_music = None;
        self.start_map_music(game, true);
        Ok(output)
    }

    /// Restore the physical audio backend after demo export. Persistent map music
    /// is restarted; normal CGame frames rebuild looping sounds on the next tick.
    pub fn end_offline_capture(&mut self, game: &ClientGameState) {
        if !self.offline_capture_active {
            return;
        }
        self.offline_capture_active = false;
        if let Some(offline) = self.backend.as_mut() {
            offline.clear();
        }
        self.backend = self.offline_restore_backend.take();
        if let Some(backend) = &mut self.backend {
            backend.set_echofield_settings(self.echofield_settings);
        }
        self.map_music = None;
        if self.backend.is_some() {
            self.start_map_music(game, true);
        }
    }

    /// After a vid_restart, restore the audio scene retained by CGame without
    /// reopening the physical sound device. AudioBackend::clear() dismantles
    /// the native EAL wet bus in addition to voices, so it must be reattached.
    pub fn resume_after_video_restart(&mut self, game: &ClientGameState) {
        if let Some(backend) = self.backend.as_mut() {
            backend.set_eal_hrtf_enabled(self.eal_hrtf_enabled);
            backend.set_echo_ambience_assets(self.assets.echo_ambience_reader());
            backend.set_acoustic_map_routed(
                self.eal_file.clone(),
                self.eal_map.clone(),
                self.echo_bsp.clone(),
                self.engines,
            );
            backend.set_eal_debug_mode(self.eal_debug_mode);
        }
        self.restart_map_music(game);
    }

    pub fn set_rate(&mut self, rate: f32) { if let Some(b) = &mut self.backend { b.set_rate(rate); } }
    pub fn clear(&mut self) {
        self.event_loops.clear();
        self.killed_loop_entities.clear();
        self.pain_times.clear();
        self.item_pickup_until.clear();
        self.last_local_equipped_weapon = None;
        self.river_foot_contact = RiverFootContact::default();
        self.water_sounds.reset();
        jka_river::river_ambience::invalidate();
        self.river_ambience.clear(self.backend.as_mut());
        self.announcer = Announcer::default();
        self.map_music = None;
        self.music_mult = 1.0;
        self.ambient.reset();
        if let Some(b) = &mut self.backend { b.clear(); }
    }
    pub fn update_variometer(&mut self, sample: Option<crate::audio::variometer::MotionSample>, volume: f32, style: u8) {
        if let Some(backend) = &mut self.backend {
            backend.update_variometer(sample, volume, style);
        }
    }

    /// TaystJK trap->S_GetVoiceVolume(entity) > 0, using the same OpenJK
    /// channel test already used by our EV_JUMP suppression.
    pub fn voice_active(&self, entity: u16) -> bool {
        self.backend.as_ref().is_some_and(|backend| backend.voice_active(entity))
    }

    pub fn set_mix(&mut self, effects_volume: f32, voice_volume: f32, separation: f32) {
        if let Some(backend) = &mut self.backend {
            backend.set_jk2_mode(jka_assets::pk3::active_jk2().is_some());
            backend.set_mix(effects_volume, voice_volume, separation);
        }
    }
    /// `s_positionalAudio` / `s_ealFallback`: resolve which engine owns this
    /// level and switch the backend to it.
    pub fn set_positional_audio(
        &mut self,
        mode: jka_audio::audio::PositionalAudio,
        fallback: jka_audio::audio::EalFallback,
        acoustic_data_eal: bool,
        collision: Option<&jka_movement::CollisionWorld>,
    ) {
        self.positional = mode;
        self.eal_fallback = fallback;
        self.acoustic_data_eal = acoustic_data_eal;
        let previous = self.engines;
        self.engines = self.positional.engines(self.eal_fallback, self.acoustic_data_eal && self.eal_map.is_some());
        let geometry_changed = self.engines.vercidium && self.prepare_vercidium_solids(collision);
        if let Some(backend) = &mut self.backend {
            backend.set_steam_audio_enabled(self.engines.steam);
            backend.set_steam_audio_map(self.steam_mesh.clone(), self.steam_bake.clone());
            if geometry_changed {
                backend.set_acoustic_map_routed(
                    self.eal_file.clone(), self.eal_map.clone(), self.echo_bsp.clone(), self.engines,
                );
            } else {
                backend.set_acoustic_route(self.engines);
            }
            // What keeps playing (a test speaker, a looping one-shot) would
            // otherwise stay on the engine it started on.
            let current_voice_route = jka_audio::audio::AcousticEngines {
                steam_eal: previous.steam_eal,
                vercidium_eal: previous.vercidium_eal,
                ..self.engines
            };
            if previous != current_voice_route {
                backend.restart_continuing_voices();
            }
        }
    }

    /// Capture the loaded map's collision world. Only Vercidium's simulation
    /// worker exports it, and reusing the input after snd_restart reuses the mesh.
    pub fn prepare_vercidium_solids(&mut self, collision: Option<&jka_movement::CollisionWorld>) -> bool {
        let (Some(collision), Some(input)) = (collision, self.echo_bsp.as_mut()) else {
            return false;
        };
        if input.solids().is_some() {
            return false;
        }
        let collision = collision.clone();
        let mesh = std::sync::OnceLock::new();
        let loader = move || mesh.get_or_init(|| {
            crate::scene::vercidium_solid_mesh(&collision).transpose()
                .map(|mesh| mesh.map(Arc::new))
        }).clone();
        *input = input.clone().with_solids(Some(jka_audio::VercidiumSolids::Deferred(Arc::new(loader))));
        true
    }

    pub fn set_vercidium_viewer(&mut self, enabled: bool) -> Result<(), String> {
        if self.offline_capture_active {
            return Err("finish offline audio capture before changing the viewer".into());
        }
        let Some(backend) = self.backend.as_mut().filter(|_| self.engines.vercidium && self.echo_bsp.is_some()) else {
            return Err("load a BSP map with s_positionalAudio 4 first".into());
        };
        jka_audio::eal_worker::set_vercidium_viewer(enabled)?;
        backend.set_acoustic_map_routed(
            self.eal_file.clone(), self.eal_map.clone(), self.echo_bsp.clone(), self.engines,
        );
        Ok(())
    }

    /// Steam Audio owns this level (its scene is needed).
    pub fn steam_engine_active(&self) -> bool { self.engines.steam }

    pub fn set_steam_audio_binaural_enabled(&mut self, enabled: bool) {
        if let Some(backend) = &mut self.backend {
            backend.set_steam_audio_binaural_enabled(enabled);
        }
    }

    pub fn set_steam_audio_hrtf_interpolation(&mut self, interpolation: u8) {
        if let Some(backend) = &mut self.backend {
            backend.set_steam_audio_hrtf_interpolation(interpolation);
        }
    }

    pub fn set_steam_audio_environmental_enabled(&mut self, enabled: bool) {
        if let Some(backend) = &mut self.backend {
            backend.set_steam_audio_environmental_enabled(enabled);
        }
    }
    pub fn set_eal_debug_mode(&mut self, mode: u8) {
        self.eal_debug_mode = mode.min(9);
        if let Some(backend) = &mut self.backend {
            backend.set_eal_debug_mode(self.eal_debug_mode);
        }
    }

    pub fn set_eal_hrtf_enabled(&mut self, enabled: bool) {
        self.eal_hrtf_enabled = enabled;
        if let Some(backend) = &mut self.backend {
            backend.set_eal_hrtf_enabled(enabled);
        }
    }

    pub fn set_eal_map(&mut self, name: &str) {
        self.set_prepared_eal_map(name, None, None);
    }

    pub fn matches_echo_vfs(
        &self,
        map: &str,
        token: &jka_assets::pk3::VfsIndexToken,
        variant: Option<u8>,
        overrides: bool,
    ) -> bool {
        self.assets.matches_echo_vfs(map, token, variant, overrides)
    }

    /// The level's BSP acoustics read through this presenter's own VFS.
    pub fn echo_geometry_input(&self, name: &str) -> Option<jka_audio::EchoGeometryInput> {
        self.assets.echo_geometry_input(name)
    }

    /// Attach authored EAGLE data and a deferred static BSP fallback.
    pub fn set_prepared_eal_map(
        &mut self,
        name: &str,
        prepared: Option<jka_audio::EchoGeometryInput>,
        collision: Option<&jka_movement::CollisionWorld>,
    ) {
        self.eal_file = None;
        self.eal_map = None;
        match self.assets.read_eal_map(name) {
            Ok(Some((path, map))) => {
                devprintln!(1, "EAL ZONES: {path}: {} environment presets, {} geometry sets",
                    map.environments.len(), map.geometry_sets.len());
                self.eal_file = Some(path);
                self.eal_map = Some(map);
            }
            Ok(None) => (),
            Err(error) => eprintln!("EAL ZONES: {error}; disabled for this map"),
        }
        self.echo_bsp = prepared.or_else(|| self.assets.echo_geometry_input(name));
        self.water_sounds.reset();
        self.audio_water_collision = collision.cloned();
        self.install_water_source_query();
        // Whether the level has an `.eal` decides the EAL fallback engine.
        self.engines = self.positional.engines(self.eal_fallback, self.acoustic_data_eal && self.eal_map.is_some());
        if self.engines.vercidium {
            self.prepare_vercidium_solids(collision);
        }
        if let Some(backend) = &mut self.backend {
            backend.set_steam_audio_enabled(self.engines.steam);
            backend.set_steam_audio_map(self.steam_mesh.clone(), self.steam_bake.clone());
            backend.set_eal_hrtf_enabled(self.eal_hrtf_enabled);
            backend.set_echo_ambience_assets(self.assets.echo_ambience_reader());
            backend.set_acoustic_map_routed(
                self.eal_file.clone(),
                self.eal_map.clone(),
                self.echo_bsp.clone(),
                self.engines,
            );
            backend.set_eal_debug_mode(self.eal_debug_mode);
        }
    }

    pub fn set_steam_audio_map(
        &mut self,
        mesh: Option<Arc<AcousticMesh>>,
        bake: Option<Arc<SteamAudioBakeData>>,
    ) {
        self.steam_mesh = mesh.clone();
        self.steam_bake = bake.clone();
        if let Some(backend) = &mut self.backend {
            backend.set_steam_audio_map(mesh, bake);
        }
    }

    /// TaystJK/OpenJK-style `snd_restart`: destroy and recreate the physical
    /// sound backend, then restore the live mixer controls and map music. The
    /// presenter-level caches/state deliberately survive; CGame will repopulate
    /// looping/ambient submissions on the following frame just like the legacy
    /// engine does after S_Shutdown/S_Init.
    pub fn restart_backend(
        &mut self,
        mix_khz: u8,
        steam_audio_binaural_enabled: bool,
        steam_audio_environmental_enabled: bool,
        steam_audio_hrtf_interpolation: u8,
        effects_volume: f32,
        voice_volume: f32,
        separation: f32,
        music_volume: f32,
        acoustic_mesh: Option<Arc<AcousticMesh>>,
        bake: Option<Arc<SteamAudioBakeData>>,
    ) -> Result<AudioInfo, String> {
        if self.offline_capture_active {
            return Err("cannot restart sound while offline demo audio capture is active".into());
        }

        let rate = self.backend.as_ref().map_or(1.0, AudioBackend::rate);
        if let Some(mut old) = self.backend.take() {
            old.clear();
        }

        let jk2 = jka_assets::pk3::active_jk2().is_some();
        let mix_rate = jka_audio::audio::mix_rate_for_khz(mix_khz, jk2);
        let mut backend = AudioBackend::open_at_rate(
            mix_rate,
            self.engines.steam,
            steam_audio_binaural_enabled,
            steam_audio_environmental_enabled,
        )?;
        backend.set_steam_audio_hrtf_interpolation(steam_audio_hrtf_interpolation);
        backend.set_jk2_mode(jk2);
        backend.set_mix(effects_volume, voice_volume, separation);
        backend.set_music_level((music_volume * self.music_mult).clamp(0.0, 1.0));
        backend.set_rate(rate);
        backend.set_underwater(self.underwater_mode, self.listener_depth_metres);
        self.steam_mesh = acoustic_mesh.clone();
        self.steam_bake = bake.clone();
        backend.set_steam_audio_map(acoustic_mesh, bake);
        backend.set_eal_hrtf_enabled(self.eal_hrtf_enabled);
        backend.set_echofield_settings(self.echofield_settings);
        backend.set_echo_ambience_assets(self.assets.echo_ambience_reader());
        backend.set_acoustic_map_routed(
            self.eal_file.clone(),
            self.eal_map.clone(),
            self.echo_bsp.clone(),
            self.engines,
        );
        backend.set_eal_debug_mode(self.eal_debug_mode);
        let info = backend.info();
        self.backend = Some(backend);
        self.install_water_source_query();
        self.mix_rate = mix_rate;
        self.assets.set_mixer_rate(mix_rate);
        self.music_base = music_volume;

        // S_RestartMusic equivalent, but retain the exact CS_MUSIC string we
        // were already presenting so this does not depend on a gamestate borrow.
        if let Some(value) = self.map_music.clone() {
            let mut words = value.split_whitespace().map(|word| word.trim_matches('"'));
            let intro = words.next().unwrap_or("");
            let looped = words.next().unwrap_or("");
            self.start_background_track(intro, looped);
        }

        Ok(info)
    }
    pub fn info(&self) -> Option<AudioInfo> { self.backend.as_ref().map(AudioBackend::info) }
    pub fn source_rate_summary(&self) -> String { self.assets.sample_rate_summary() }

    /// Stage SFX referenced by an already-pure event preparation batch. VFS
    /// reads stay here on the owner thread; the returned compressed bytes are
    /// decoded by event workers. Custom `*voice` sounds resolve through the
    /// (cached) model sound profile first, so pain/death/taunt lines decode
    /// off-thread like every other sound.
    pub fn stage_prepared_asset_decodes<'a, I>(
        &mut self,
        sounds: I,
        game: &ClientGameState,
        siege_classes: &[SiegeClassVisual],
    ) -> Vec<SoundDecodeJob>
    where
        I: IntoIterator<Item = &'a PreparedSoundEvent>,
    {
        let mut seen = HashSet::new();
        let mut jobs = Vec::new();
        for prepared in sounds {
            let Ok(Some(sound)) = prepared else { continue };
            for request in sound.requests() {
                let candidates = if request.qpath.starts_with('*') {
                    match self.custom_sound_candidates(game, siege_classes, request.entity, &request.qpath) {
                        Ok(candidates) => candidates,
                        Err(_) => continue, // dispatch reports the same failure
                    }
                } else {
                    vec![tables::announcer_asset_path(
                        &request.qpath, jka_assets::pk3::active_jk2().is_some(),
                    ).into_owned()]
                };
                let key = candidates.join("|").replace('\\', "/").to_ascii_lowercase();
                if !seen.insert(key) {
                    continue;
                }
                if let Some(job) = self.assets.stage_first_available(&candidates) {
                    jobs.push(job);
                }
            }
        }
        jobs
    }

    pub fn queue_predecoded_assets<I>(&mut self, results: I)
    where
        I: IntoIterator<Item = SoundDecodeResult>,
    {
        self.assets.queue_predecoded(results);
    }

    /// Resolve one request to a decoded sound; custom `*` names are rewritten
    /// to the file that was actually found.
    fn register_request(
        &mut self,
        game: &ClientGameState,
        siege_classes: &[SiegeClassVisual],
        request: &mut SoundRequest,
    ) -> Result<Arc<crate::audio::RegisteredSound>, String> {
        if request.qpath.starts_with('*') {
            let (resolved_qpath, sound) =
                self.register_custom_sound(game, siege_classes, request.entity, &request.qpath)?;
            request.qpath = resolved_qpath;
            Ok(sound)
        } else {
            // Event preparation is game-independent; resolve cgame announcer
            // paths here on the owner thread and retain the resolved qpath for
            // playback/diagnostics. Staging uses the same conversion above.
            if let std::borrow::Cow::Owned(path) = tables::announcer_asset_path(
                &request.qpath, jka_assets::pk3::active_jk2().is_some(),
            ) {
                request.qpath = path;
            }
            self.assets.register(&request.qpath)
        }
    }

    /// Persistent state changes from an event (loops, mutes), applied in
    /// receive order even when the one-shot part of the event is stale.
    fn apply_sound_ops(&mut self, ops: &[SoundOp], game: &ClientGameState, siege_classes: &[SiegeClassVisual]) {
        for op in ops {
            match op {
                SoundOp::LoopStart { entity, request } => {
                    let mut request = request.clone();
                    match self.register_request(game, siege_classes, &mut request) {
                        Ok(_) => {
                            let loops = self.event_loops.entry(*entity).or_default();
                            if !loops.contains(&request.qpath) && loops.len() < MAX_ENTITY_LOOPS {
                                loops.push(request.qpath);
                            }
                        }
                        Err(error) => self.warn_once(&request.qpath, &error),
                    }
                }
                SoundOp::LoopStop { entity } => {
                    self.event_loops.remove(entity);
                }
                SoundOp::Mute { entity, channel } => {
                    if let Some(backend) = &mut self.backend {
                        backend.mute(*entity, *channel);
                    }
                }
                SoundOp::DuelMusic => self.start_background_track(DUEL_MUSIC, DUEL_MUSIC),
                SoundOp::MapMusic => self.start_map_music(game, true),
                SoundOp::MusicDip => {
                    self.music_dip_until = self.epoch.elapsed().as_millis().min(i32::MAX as u128) as i32 + 5000;
                    self.music_mult = 0.3;
                    self.music_mult_time = self.music_dip_until;
                    self.apply_music_level();
                }
            }
        }
    }

    pub fn dispatch_prepared(
        &mut self,
        event: &PresentationEvent,
        game: &ClientGameState,
        siege_classes: &[SiegeClassVisual],
        now: i32,
        prepared: PreparedSoundEvent,
    ) -> Option<EventDispatchResult> {
        let mut sound = match prepared {
            Ok(Some(sound)) => sound,
            Ok(None) => return None,
            Err(reason) => return Some(EventDispatchResult::Partial(reason)),
        };
        if self.backend.is_none() {
            return Some(EventDispatchResult::Partial("AUDIO_DEVICE_UNAVAILABLE"));
        }
        self.apply_sound_ops(&sound.ops, game, siege_classes);
        if sound.plays.is_empty() {
            return Some(sound.result);
        }
        // Avoid a burst of old sounds after a stalled frame or fast-forward.
        if now.saturating_sub(event.server_time) > 250 {
            return Some(EventDispatchResult::Partial("SOUND_SKIPPED_CATCHUP"));
        }

        if self.replace_water_event(event) { return Some(sound.result); }
        let entity = sound.plays[0].entity;
        let recent_pain = |presenter: &Self| {
            presenter
                .pain_times
                .get(&entity)
                .is_some_and(|&last| (0..500).contains(&event.server_time.saturating_sub(last)))
        };
        match sound.gate {
            SoundGate::None => {}
            SoundGate::Pain => {
                // CG_PainEvent: no more than two pain sounds a second per entity.
                if recent_pain(self) {
                    return Some(EventDispatchResult::Partial("PAIN_SOUND_THROTTLED"));
                }
            }
            SoundGate::Jump => {
                // EV_JUMP: "don't play over other sounds" / "not right after pain or a fall".
                if recent_pain(self) || self.backend.as_ref().is_some_and(|b| b.voice_active(entity)) {
                    return Some(EventDispatchResult::Partial("JUMP_SOUND_SUPPRESSED"));
                }
            }
            SoundGate::ItemPickup(item) => {
                // rww's double-pickup hack: the item entity is deaf for 500 ms.
                if self.item_pickup_until.get(&item).is_some_and(|&until| until >= event.server_time) {
                    return Some(EventDispatchResult::Partial("ITEM_PICKUP_DEBOUNCED"));
                }
                self.item_pickup_until.insert(item, event.server_time + 500);
            }
        }
        if sound.gate == SoundGate::Pain || sound.sets_pain_time {
            self.pain_times.insert(entity, event.server_time);
        }

        let mut resolved: Vec<(SoundRequest, Arc<crate::audio::RegisteredSound>)> = Vec::with_capacity(sound.plays.len());
        let mut primary_sound = None;
        for (index, mut request) in std::mem::take(&mut sound.plays).into_iter().enumerate() {
            let mut result = self.register_request(game, siege_classes, &mut request);
            if result.is_err() {
                if let Some((_, alt)) = sound.alt_qpaths.iter().find(|(from, _)| *from == request.qpath) {
                    let mut alt_request = SoundRequest { qpath: alt.clone(), ..request.clone() };
                    if let Ok(found) = self.register_request(game, siege_classes, &mut alt_request) {
                        request = alt_request;
                        result = Ok(found);
                    }
                }
            }
            if result.is_err() && index == 0 {
                if let Some(fallback) = sound.fallback.take() {
                    // The chosen anger/taunt/gloat variant may not exist for this model.
                    let mut fallback_request = SoundRequest { qpath: fallback, ..request.clone() };
                    if let Ok(found) = self.register_request(game, siege_classes, &mut fallback_request) {
                        request = fallback_request;
                        result = Ok(found);
                    }
                }
            }
            match result {
                Ok(found) => {
                    if index == 0 {
                        primary_sound = Some(Arc::clone(&found));
                    }
                    resolved.push((request, found));
                }
                Err(error) if error == "NPC_SOUND_UNREGISTERED" => {} // upstream sound handle 0 is silent
                Err(error) => self.warn_once(&request.qpath, &error),
            }
        }
        if resolved.is_empty() {
            return Some(EventDispatchResult::Partial("SOUND_ASSET_UNAVAILABLE"));
        }

        if sound.buffered {
            if let Some(line) = resolved.into_iter().next() {
                if self.announcer.queue.len() + 1 >= MAX_SOUNDBUFFER {
                    self.announcer.queue.pop_front(); // the ring overwrites the oldest line
                }
                self.announcer.queue.push_back(line);
            }
            return Some(sound.result);
        }
        if let Some(backend) = &mut self.backend {
            if let (Some(mirror), Some(found)) = (sound.mirror.take(), primary_sound) {
                backend.play(mirror, found);
            }
            for (request, found) in resolved {
                backend.play(request, found);
            }
        }
        Some(sound.result)
    }

    /// TaystJK has two independent custom-sound registration paths:
    /// - players: CG_LoadCISounds (model sounds.cfg + generic voice fallback)
    /// - NPCs: CG_HandleNPCSounds (snapshot csSounds_* -> CS_SOUNDS `*$dir`),
    ///   with *no* fallback if that NPC's bank was never registered.
    /// See codemp/cgame/cg_servercmds.c and cg_players.c in TaystJK.
    fn custom_sound_candidates(
        &mut self,
        game: &ClientGameState,
        siege_classes: &[SiegeClassVisual],
        entity: u16,
        custom_name: &str,
    ) -> Result<Vec<String>, String> {
        let without_marker = custom_name.strip_prefix('*').unwrap_or(custom_name);
        let stem = without_marker
            .strip_suffix(".wav")
            .or_else(|| without_marker.strip_suffix(".mp3"))
            .unwrap_or(without_marker);

        // CG_CustomSound uses cg_entities[n].npcClient for NPC entity slots,
        // never cgs.clientinfo[n]. A missing NPC state/bank is silent; treating
        // it as a player is how a Gonk picked up Kyle's generic pain sounds.
        let state = game.entity_state(entity);
        let is_npc = entity >= MAX_CLIENTS
            || state.is_some_and(|state| state.field_i32("eType") == Some(ET_NPC));
        if is_npc && !crate::vgs::is_vgs_sound(custom_name) {
            return Ok(state.map_or_else(Vec::new, |state| npc_sound_candidates(game, state, stem)));
        }

        let info = if is_npc {
            state.and_then(|state| game.npc_client_info(state).ok())
        } else {
            game.client_info(usize::from(entity), siege_classes)
        }
        .ok_or_else(|| format!("custom sound {custom_name}: no client/NPC info for entity {entity}"))?;

        let profile = self.custom_sound_profile(&info)?;
        // TaystJK uses a global gender-specific VGS sound table, not an NPC
        // sound bank or a player model voice directory.
        if crate::vgs::is_vgs_sound(custom_name) {
            let generic = if profile.female { "mp_generic_female" } else { "mp_generic_male" };
            return Ok(vec![format!("sound/chars/{generic}/misc/{stem}")]);
        }

        // JK2's sounds.cfg provides a path relative to sound/; JKA's supplies
        // only the soundset name. Keep the gender fallback player-only (NPCs
        // use the separate snapshot-registered sound banks above).
        Ok(player_custom_sound_candidates(
            &profile,
            &info.model_name,
            stem,
            jka_assets::pk3::active_jk2().is_some(),
        ))
    }

    fn register_custom_sound(
        &mut self,
        game: &ClientGameState,
        siege_classes: &[SiegeClassVisual],
        entity: u16,
        custom_name: &str,
    ) -> Result<(String, Arc<crate::audio::RegisteredSound>), String> {
        let candidates = self.custom_sound_candidates(game, siege_classes, entity, custom_name)?;
        if candidates.is_empty() {
            // TaystJK CG_CustomSound returns sound handle 0 for an unregistered
            // NPC bank; CG_PainEvent then simply has nothing to play.
            return Err("NPC_SOUND_UNREGISTERED".to_owned());
        }
        let mut last_error = String::new();
        for qpath in candidates {
            match self.assets.register(&qpath) {
                Ok(sound) => return Ok((qpath, sound)),
                Err(error) => last_error = error,
            }
        }
        let (model, skin) = game
            .client_info(usize::from(entity), siege_classes)
            .map(|info| (info.model_name, info.skin_name))
            .unwrap_or_default();
        Err(format!("custom sound {custom_name} for {model}/{skin} unavailable: {last_error}"))
    }

    fn custom_sound_profile(&mut self, info: &crate::cgame::ClientInfo) -> Result<CustomSoundProfile, String> {
        let key = custom_sound_profile_key(info, jka_assets::pk3::active_jk2().is_some());
        if let Some(profile) = self.custom_sound_profiles.get(&key) {
            return Ok(profile.clone());
        }

        let profile = read_custom_sound_profile(&mut self.assets, info);
        self.custom_sound_profiles.insert(key, profile.clone());
        Ok(profile)
    }

}

/// CG_LoadCISounds: the voice set and gender a player's `sounds.cfg` names.
fn read_custom_sound_profile(assets: &mut SoundAssets, info: &crate::cgame::ClientInfo) -> CustomSoundProfile {
    let model = info.model_name.as_str();
    let skin = info.skin_name.as_str();
    let config_paths = if skin.is_empty() || skin.eq_ignore_ascii_case("default") {
        vec![
            format!("models/players/{model}/sounds.cfg"),
            format!("models/players/{model}/sounds_default.cfg"),
        ]
    } else {
        vec![
            format!("models/players/{model}/sounds_{skin}.cfg"),
            format!("models/players/{model}/sounds.cfg"),
        ]
    };

    let mut profile = CustomSoundProfile {
        sound_dir: None,
        female: info.female,
    };
    for config in config_paths {
        // An empty model (JK2 team server without `team_model`) makes an
        // unopenable path; trap_FS_FOpenFile just finds no file there.
        if let Ok(Some(text)) = assets.read_text(&config, MAX_SOUND_CONFIG_BYTES) {
            let mut lines = text.lines();
            if let Some(first) = lines.next() {
                let first = first.trim();
                if !first.is_empty() {
                    profile.sound_dir = Some(first.to_owned());
                }
            }
            // OpenJK scans the last line for an 'f' gender marker.
            if text.lines().last().is_some_and(|line| line.contains('f') || line.contains('F')) {
                profile.female = true;
            }
            break;
        }
    }
    profile
}

fn custom_sound_profile_key(info: &crate::cgame::ClientInfo, jk2: bool) -> String {
    format!("{}|{}|{jk2}", info.model_name, info.skin_name).to_ascii_lowercase()
}

/// Voices and ambience registered after the essential sounds, and only while
/// [`SoundAssets::preload_room`] lasts: ambient set waves (CG_AS_Register),
/// NPC banks (CG_PrecacheNPCSounds) and player voices (CG_LoadCISounds).
#[derive(Default)]
pub struct VoicePlan {
    ambient: Vec<String>,
    npc_banks: Vec<String>,
    clients: Vec<crate::cgame::ClientInfo>,
    /// Team games also register the siege/VGS voice lines.
    team_voices: bool,
    jk2: bool,
}

/// `sounds.cfg` results read by the worker, handed back with the sounds.
#[derive(Default)]
pub struct VoiceProfiles(HashMap<String, CustomSoundProfile>);

/// Sounds decoded ahead of their registration by the media worker.
pub const PREDECODE_BATCH: usize = 64;

impl VoicePlan {
    pub fn is_empty(&self) -> bool {
        self.ambient.is_empty() && self.npc_banks.is_empty() && self.clients.is_empty()
    }

    /// Runs on the media worker. Returns the number of sounds now resident.
    pub fn register(&self, assets: &mut SoundAssets, cancel: &std::sync::atomic::AtomicBool,
        progress: impl Fn(usize, usize)) -> (VoiceProfiles, usize) {
        let mut profiles = VoiceProfiles::default();
        // Each entry is one sound: the first candidate that exists.
        let mut lines: Vec<Vec<String>> = self.ambient.iter().map(|path| vec![path.clone()]).collect();
        for bank in &self.npc_banks {
            // CG_HandleNPCSounds never registers the duel set for an NPC.
            for stem in BASIC.iter().chain(COMBAT).chain(EXTRA).chain(JEDI) {
                lines.push(vec![format!("sound/chars/{bank}/misc/{stem}")]);
            }
        }
        let mut genders = [false; 2];
        for info in &self.clients {
            let profile = profiles.0.entry(custom_sound_profile_key(info, self.jk2))
                .or_insert_with(|| read_custom_sound_profile(assets, info));
            genders[usize::from(profile.female)] = true;
            for stem in BASIC.iter().chain(DUEL) {
                lines.push(player_custom_sound_candidates(profile, &info.model_name, stem, self.jk2));
            }
        }
        if self.team_voices {
            for (generic, _) in [("mp_generic_male", genders[0]), ("mp_generic_female", genders[1])]
                .into_iter().filter(|(_, used)| *used) {
                lines.extend(crate::vgs::SOUND_NAMES.iter()
                    .map(|name| vec![format!("sound/chars/{generic}/misc/{}", name.trim_start_matches('*'))]));
            }
        }
        let mut seen = HashSet::new();
        lines.retain(|line| seen.insert(line.clone()));
        let mut count = 0;
        for (index, line) in lines.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) || !assets.preload_room() { break; }
            if index % PREDECODE_BATCH == 0 {
                assets.predecode(&lines[index..lines.len().min(index + PREDECODE_BATCH)], cancel);
            }
            if line.iter().any(|path| assets.register(path).is_ok()) { count += 1; }
            progress(index + 1, lines.len());
        }
        (profiles, count)
    }
}


// The custom sound tables of cg_players.c.
const BASIC: &[&str] = &[
    "death1", "death2", "death3", "jump1", "pain25", "pain50", "pain75", "pain100",
    "falling1", "choke1", "choke2", "choke3", "gasp", "land1", "taunt", "roll",
];
const DUEL: &[&str] = &[
    "anger1", "anger2", "anger3", "victory1", "victory2", "victory3",
    "taunt1", "taunt2", "taunt3", "deflect1", "deflect2", "deflect3",
    "gloat1", "gloat2", "gloat3",
];
const COMBAT: &[&str] = &[
    "anger1", "anger2", "anger3", "victory1", "victory2", "victory3",
    "confuse1", "confuse2", "confuse3", "pushed1", "pushed2", "pushed3",
    "choke1", "choke2", "choke3", "ffwarn", "ffturn",
];
const EXTRA: &[&str] = &[
    "chase1", "chase2", "chase3", "cover1", "cover2", "cover3", "cover4", "cover5",
    "detected1", "detected2", "detected3", "detected4", "detected5", "lost1",
    "outflank1", "outflank2", "escaping1", "escaping2", "escaping3",
    "giveup1", "giveup2", "giveup3", "giveup4", "look1", "look2",
    "sight1", "sight2", "sight3", "sound1", "sound2", "sound3",
    "suspicious1", "suspicious2", "suspicious3", "suspicious4", "suspicious5",
];
const JEDI: &[&str] = &[
    "combat1", "combat2", "combat3", "jdetected1", "jdetected2", "jdetected3",
    "taunt1", "taunt2", "taunt3", "jchase1", "jchase2", "jchase3",
    "jlost1", "jlost2", "jlost3", "deflect1", "deflect2", "deflect3",
    "gloat1", "gloat2", "gloat3", "pushfail",
];

// Exact CG_CustomSound lookup family priority (cg_players.c). Basic sounds
// precede duel sounds, which precede NPC combat/extra/jedi sounds. The latter
// are only registered when the corresponding NPC snapshot csSounds_* is set.
// The duel bank is separate from the NPC's four sound banks; NPCs do not get
// one via CG_HandleNPCSounds, so overlapping *anger/*taunt1 names stay silent.
fn npc_sound_bank_field(stem: &str) -> Option<&'static str> {
    if BASIC.contains(&stem) { Some("csSounds_Std") }
    else if DUEL.contains(&stem) { None } // NPC duelSounds[] is not registered by CG_HandleNPCSounds
    else if COMBAT.contains(&stem) { Some("csSounds_Combat") }
    else if EXTRA.contains(&stem) { Some("csSounds_Extra") }
    else if JEDI.contains(&stem) { Some("csSounds_Jedi") }
    else { None } // CG_CustomSound returns zero for unknown custom sounds
}

/// Pure lookup equivalent of TaystJK CG_HandleNPCSounds + CG_CustomSound.
/// A zero bank or absent configstring intentionally produces no candidates;
/// there is no model/sounds.cfg or generic-male fallback for NPCs.
fn npc_sound_candidates(
    game: &ClientGameState,
    state: &jka_protocol::gamestate::EntityState,
    stem: &str,
) -> Vec<String> {
    let Some(field) = npc_sound_bank_field(stem) else { return Vec::new() };
    let bank_index = state.field_i32(field).unwrap_or(0);
    if bank_index <= 0 { return Vec::new() }
    let Some(config) = game.sound_qpath(bank_index) else { return Vec::new() };
    let Some(directory) = config.strip_prefix("*$").filter(|dir| !dir.is_empty()) else {
        return Vec::new();
    };
    vec![format!("sound/chars/{directory}/misc/{stem}")]
}

fn load_ambient_sets(assets: &mut SoundAssets) -> AmbientSets {
    match assets.read_text(AMBIENT_SET_FILENAME, MAX_AMBIENT_SET_BYTES) {
        Ok(Some(text)) => AmbientSets::parse(&text),
        Ok(None) => AmbientSets::default(),
        Err(error) => {
            eprintln!("AUDIO AMBIENT SETS UNAVAILABLE (door/mover sound sets silent): {error}");
            AmbientSets::default()
        }
    }
}


/// OpenJK EV_SABER_HIT / EV_SABER_BLOCK / EV_SABER_CLASHFLARE audio.
fn saber_impact_request(
    saber_definitions: &SaberDefinitions,
    event: &PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    hit_sounds: u8,
) -> Result<Option<SoundRequest>, &'static str> {
    let origin = SoundOrigin::Fixed(
        super::entity_vec3(&event.state, "origin").unwrap_or(event.position),
    );
    match event.event {
        EntityEvent::EV_SABER_HIT if jka_assets::pk3::active_jk2().is_some() => {
            // MVSDK cg_event.c: every saber hit, including eventParm=0
            // (world contact), plays the original unnumbered hit sample.
            Ok(Some(SoundRequest {
                qpath: "sound/weapons/saber/saberhit.wav".to_owned(),
                entity: event.entity_num,
                channel: CHAN_AUTO,
                origin,
            }))
        }
        EntityEvent::EV_SABER_HIT => {
            // OpenJK EV_SABER_HIT only starts hitSound for flesh/special hits.
            if event.parm == 0 {
                return Ok(None);
            }
            // cg_hitsounds 5: always the plain saberhit; 6: any of the four; else 1..=3.
            let variant = match hit_sounds {
                5 => 0,
                6 => event_variant(event, 4),
                _ => event_variant(event, 3) + 1,
            };
            let mut qpath = if variant == 0 {
                "sound/weapons/saber/saberhit.wav".to_owned()
            } else {
                format!("sound/weapons/saber/saberhit{variant}.wav")
            };
            if let Some((definition, second_style)) =
                impact_saber_definition(saber_definitions, event, game, siege_classes)
            {
                let sounds = if second_style {
                    &definition.hit2_sounds
                } else {
                    &definition.hit_sounds
                };
                if sounds[0].is_some() {
                    if let Some(custom) = sounds[event_variant(event, 3)]
                        .clone()
                        .or_else(|| sounds[0].clone())
                    {
                        qpath = custom;
                    }
                }
            }
            Ok(Some(SoundRequest {
                qpath,
                entity: event.entity_num,
                channel: 0, // CHAN_AUTO
                origin,
            }))
        }
        EntityEvent::EV_SABER_BLOCK => {
            if event.parm == 0 {
                return Ok(None); // projectile deflect sound is authored by the EFX
            }
            let mut qpath = format!(
                "sound/weapons/saber/saberblock{}.wav",
                event_variant(event, 9) + 1
            );
            if jka_assets::pk3::active_jk2().is_some() {
                // MVSDK: always one of saberblock1..9, without .sab overrides.
                return Ok(Some(SoundRequest {
                    qpath,
                    entity: event.entity_num,
                    channel: CHAN_AUTO,
                    origin,
                }));
            }
            if let Some((definition, second_style)) =
                impact_saber_definition(saber_definitions, event, game, siege_classes)
            {
                let sounds = if second_style {
                    &definition.block2_sounds
                } else {
                    &definition.block_sounds
                };
                if sounds[0].is_some() {
                    if let Some(custom) = sounds[event_variant(event, 3)]
                        .clone()
                        .or_else(|| sounds[0].clone())
                    {
                        qpath = custom;
                    }
                }
            }
            Ok(Some(SoundRequest {
                qpath,
                entity: event.entity_num,
                channel: 0, // CHAN_AUTO
                origin,
            }))
        }
        EntityEvent::EV_SABER_CLASHFLARE => Ok(Some(SoundRequest {
            qpath: format!(
                "sound/weapons/saber/saberhitwall{}.wav",
                event_variant(event, 3) + 1
            ),
            entity: 1023, // ENTITYNUM_NONE
            channel: 2,  // CHAN_WEAPON
            origin,
        })),
        _ => Ok(None),
    }
}

fn saber_attack_request(
    saber_definitions: &SaberDefinitions,
    event: &PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
) -> Result<SoundRequest, &'static str> {
    if jka_assets::pk3::active_jk2().is_some() {
        // JK2 has no JKA .sab swing override; MVSDK always picks saberhup1..8.
        return Ok(SoundRequest {
            qpath: format!("sound/weapons/saber/saberhup{}.wav", event_variant(event, 8) + 1),
            entity: event.entity_num,
            channel: CHAN_WEAPON,
            origin: super::entity_vec3(&event.state, "pos.trBase")
                .map(SoundOrigin::Fixed)
                .unwrap_or(SoundOrigin::Fixed(event.position)),
        });
    }
    let info = if event.state.field_i32("eType").unwrap_or(ET_PLAYER) == ET_NPC {
        game.npc_client_info(&event.state).ok()
    } else {
        game.client_info(usize::from(event.entity_num), siege_classes)
    };
    let variant3 = event_variant(event, 3);
    let qpath = info
        .as_ref()
        .and_then(|info| saber_definitions.get(&info.saber_name))
        .filter(|definition| definition.swing_sounds[0].is_some())
        .and_then(|definition| {
            definition.swing_sounds[variant3]
                .clone()
                .or_else(|| definition.swing_sounds[0].clone())
        })
        .unwrap_or_else(|| {
            format!(
                "sound/weapons/saber/saberhup{}.wav",
                event_variant(event, 8) + 1
            )
        });
    let origin = super::entity_vec3(&event.state, "pos.trBase")
        .map(SoundOrigin::Fixed)
        .unwrap_or(SoundOrigin::Fixed(event.position));
    Ok(SoundRequest { qpath, entity: event.entity_num, channel: 2, origin })
}

fn sound_request(event: &PresentationEvent, game: &ClientGameState) -> Result<Option<SoundRequest>, &'static str> {
    let mut entity = event.entity_num;
    let variant4 = event_variant(event, 4) + 1;
    // JK2 cg_event.c: landings and water steps pick boot / clank / splash 1-4 and never look at a material.
    let jk2_step = |kind| (super::footsteps::jk2_step_sound(kind, variant4 - 1), 6, SoundOrigin::Entity(event.position));
    let jk2 = jka_assets::pk3::active_jk2().is_some();
    let (qpath, channel, origin) = match event.event {
        EntityEvent::EV_FOOTSTEP if jk2 => jk2_step(super::footsteps::Jk2StepKind::Boot),
        EntityEvent::EV_FOOTSTEP_METAL if jk2 => jk2_step(super::footsteps::Jk2StepKind::Metal),
        EntityEvent::EV_FOOTSPLASH | EntityEvent::EV_FOOTWADE | EntityEvent::EV_SWIM if jk2 => {
            jk2_step(super::footsteps::Jk2StepKind::Splash)
        }
        EntityEvent::EV_FOOTSTEP => { // eventParm is the Raven material type.
            let material = u32::try_from(event.parm).unwrap_or(0);
            let path = super::footsteps::material_step(material).sound.path(false, variant4 - 1);
            (path, 6, SoundOrigin::Entity(event.position))
        }
        EntityEvent::EV_FOOTSTEP_METAL => (format!("sound/player/footsteps/metal_step{variant4}.wav"), 6, SoundOrigin::Entity(event.position)), // EV_FOOTSTEP_METAL
        // OpenJK maps splash, wade and swim events to FOOTSTEP_SPLASH here.
        EntityEvent::EV_FOOTSPLASH | EntityEvent::EV_FOOTWADE | EntityEvent::EV_SWIM => (format!("sound/player/footsteps/water_run{variant4}.wav"), 6, SoundOrigin::Entity(event.position)),
        EntityEvent::EV_FALL => { // DoFall. Hard falls also get *land1 via companion above.
            let path = if event.parm > 44 { "sound/player/fallsplat.wav" } else { "sound/player/land1.wav" };
            (path.to_owned(), 0, SoundOrigin::Entity(event.position))
        }
        EntityEvent::EV_JUMP => ("*jump1.wav".to_owned(), 3, SoundOrigin::Entity(event.position)), // EV_JUMP / CHAN_VOICE
        EntityEvent::EV_ROLL => ("sound/player/roll1.wav".to_owned(), 6, SoundOrigin::Entity(event.position)), // EV_ROLL / CHAN_BODY
        EntityEvent::EV_WATER_TOUCH => ("sound/player/watr_in.wav".to_owned(), 0, SoundOrigin::Entity(event.position)),
        EntityEvent::EV_WATER_LEAVE => ("sound/player/watr_out.wav".to_owned(), 0, SoundOrigin::Entity(event.position)),
        EntityEvent::EV_WATER_UNDER => ("sound/player/watr_un.wav".to_owned(), 0, SoundOrigin::Entity(event.position)),
        EntityEvent::EV_WATER_CLEAR => ("*gasp.wav".to_owned(), 0, SoundOrigin::Entity(event.position)),
        EntityEvent::EV_VOICECMD_SOUND => {
            entity = u16::try_from(event.state.field_i32("groundEntityNum").unwrap_or(-1))
                .ok()
                .filter(|&number| number < MAX_CLIENTS)
                .ok_or("VOICE_SOUND_INVALID_CLIENT")?;
            let path = game.sound_qpath(event.parm).ok_or("SOUND_RESOURCE_MISSING")?;
            (path, 3, SoundOrigin::Entity(event.position)) // CHAN_VOICE
        }
        EntityEvent::EV_GENERAL_SOUND | EntityEvent::EV_GLOBAL_SOUND | EntityEvent::EV_ENTITY_SOUND => {
            let channel = match event.event {
                // MVSDK uses saberEntityNum as a loop tracker only; ordinary
                // EV_GENERAL_SOUND plays on CHAN_VOICE.
                EntityEvent::EV_GENERAL_SOUND if jk2 => CHAN_VOICE,
                EntityEvent::EV_GENERAL_SOUND => event.state.field_i32("saberEntityNum").unwrap_or(0),
                EntityEvent::EV_GLOBAL_SOUND if jk2 => CHAN_AUTO,
                EntityEvent::EV_GLOBAL_SOUND => CHAN_MENU1, // positioned at the listener's head
                _ => {
                    // MVSDK EV_ENTITY_SOUND uses weapon for the caller entity,
                    // while the JKA presenter has used clientNum.
                    let entity_field = if jk2 { "weapon" } else { "clientNum" };
                    entity = u16::try_from(event.state.field_i32(entity_field).unwrap_or(-1))
                        .ok().filter(|&n| n < 1024).ok_or("SOUND_INVALID_ENTITY")?;
                    event.state.field_i32("trickedentindex").unwrap_or(0)
                }
            };
            if channel < 0 { return Err("SOUND_INVALID_CHANNEL"); }
            let path = game.sound_qpath(event.parm).ok_or("SOUND_RESOURCE_MISSING")?;
            let origin = if event.event == EntityEvent::EV_GLOBAL_SOUND {
                entity = game.presentation_client_num()
                    .and_then(|n| u16::try_from(n).ok()).unwrap_or(entity);
                SoundOrigin::Local
            } else { SoundOrigin::Entity(event.position) };
            (path, channel, origin)
        }
        EntityEvent::EV_PREDEFSOUND => {
            let path = tables::predefined_sound(event.parm).ok_or("PREDEFINED_SOUND_UNKNOWN")?;
            // EV_PREDEFSOUND explicitly supplies es->origin, not pos.trBase.
            let origin = super::entity_vec3(&event.state, "origin").unwrap_or(event.position);
            (path.to_owned(), CHAN_AUTO, SoundOrigin::Fixed(origin))
        }
        EntityEvent::EV_GLOBAL_TEAM_SOUND => return Err("GLOBAL_TEAM_SOUND_PENDING"), // enum, never a CS_SOUNDS index
        // CG_PainEvent: health (eventParm) selects the pain bucket. The
        // two-per-second throttle needs per-entity state and lives in dispatch.
        EntityEvent::EV_PAIN => {
            let name = match event.parm {
                ..=24 => "pain25",
                25..=49 => "pain50",
                50..=74 => "pain75",
                _ => "pain100",
            };
            (format!("*{name}.wav"), 3, SoundOrigin::Entity(event.position))
        }
        EntityEvent::EV_TAUNT => (taunt_custom_sound(event), 3, SoundOrigin::Entity(event.position)),
        other => match voice_event_custom_sound(other) {
            // CG_TryPlayCustomSound / EV_DEATHx: entity-relative CHAN_VOICE.
            Some(qpath) => (qpath, 3, SoundOrigin::Entity(event.position)),
            None => return Ok(None),
        },
    };
    Ok(Some(SoundRequest { qpath, entity, channel, origin }))
}

/// `*name.wav` for the fixed-index custom voice events (EV_DEATHx and the
/// NPC/player bark families), mirroring CG_EntityEvent's `event - EV_X1 + 1`.
pub(super) fn voice_event_custom_sound(event: EntityEvent) -> Option<String> {
    use EntityEvent as E;
    let families: &[(EntityEvent, &str)] = &[
        (E::EV_DEATH1, "death"), (E::EV_ANGER1, "anger"), (E::EV_VICTORY1, "victory"),
        (E::EV_CONFUSE1, "confuse"), (E::EV_PUSHED1, "pushed"), (E::EV_CHOKE1, "choke"),
        (E::EV_CHASE1, "chase"), (E::EV_COVER1, "cover"), (E::EV_DETECTED1, "detected"),
        (E::EV_GIVEUP1, "giveup"), (E::EV_LOOK1, "look"), (E::EV_OUTFLANK1, "outflank"),
        (E::EV_ESCAPING1, "escaping"), (E::EV_SIGHT1, "sight"), (E::EV_SOUND1, "sound"),
        (E::EV_SUSPICIOUS1, "suspicious"), (E::EV_COMBAT1, "combat"),
        (E::EV_JDETECTED1, "jdetected"), (E::EV_TAUNT1, "taunt"), (E::EV_JCHASE1, "jchase"),
        (E::EV_JLOST1, "jlost"), (E::EV_DEFLECT1, "deflect"), (E::EV_GLOAT1, "gloat"),
    ];
    // Family lengths are what separates adjacent enum runs.
    let lengths = [3, 3, 3, 3, 3, 3, 3, 5, 5, 4, 2, 2, 3, 3, 3, 5, 3, 3, 3, 3, 3, 3, 3];
    let value = event.as_i32();
    for ((first, name), len) in families.iter().zip(lengths) {
        let offset = value - first.as_i32();
        if (0..len).contains(&offset) {
            return Some(format!("*{name}{}.wav", offset + 1));
        }
    }
    match event {
        E::EV_FFWARN => Some("*ffwarn.wav".to_owned()),
        E::EV_FFTURN => Some("*ffturn.wav".to_owned()),
        E::EV_LOST1 => Some("*lost1.wav".to_owned()),
        E::EV_PUSHFAIL => Some("*pushfail.wav".to_owned()),
        _ => None,
    }
}

/// A taunt that only carries a DinurdoJK emote or fishing cast has no voice line.
/// The event keeps the raw server angles, so other players' taunts show their ID.
/// Emotes and casts are only presented on live connections, as is this.
fn taunt_replaced(event: &PresentationEvent, prep: &SoundPrepData) -> bool {
    let Some(own) = prep.connection_client_num else { return false };
    if event.entity_num == own && prep.own_taunt_replaced {
        return true;
    }
    event.state.field_f32("apos.trBase[1]").zip(event.state.field_f32("apos.trBase[0]"))
        .and_then(|(yaw, pitch)| crate::emote_net_codec::decode_snapshot_angles(yaw, pitch))
        .is_some_and(|id| id != crate::emotes::network::STOP_ID)
}

/// TaystJK EV_TAUNT sound choice (eventParm = taunt type). The original tries
/// alternatives with fallbacks; the primary pick is made here and dispatch
/// falls back to plain `*taunt.wav` if the model lacks it.
fn taunt_custom_sound(event: &PresentationEvent) -> String {
    let n = event_variant(event, 3) + 1;
    let alt = event_variant(event, 2) == 0;
    match event.parm {
        3 => { // TAUNT_FLOURISH
            let family = if alt { "deflect" } else { "gloat" };
            format!("*{family}{n}.wav")
        }
        4 => format!("*victory{n}.wav"), // TAUNT_GLOAT
        1 | 2 => "*taunt.wav".to_owned(), // TAUNT_BOW / TAUNT_MEDITATE have no sound of their own
        _ => match event_variant(event, 4) {
            0 => "*taunt.wav".to_owned(),
            num => format!("*{}{num}.wav", if alt { "anger" } else { "taunt" }),
        },
    }
}

/// cg_jumpSounds / cg_rollSounds: 1 everyone, 2 other players, 3 only yourself.
fn own_or_other_allowed(option: u8, own: bool) -> bool {
    match option {
        1 => true,
        2 => !own,
        3 => own,
        _ => false,
    }
}

pub(super) fn local_client(game: &ClientGameState) -> Option<u16> {
    game.presentation_client_num()
        .and_then(|value| u16::try_from(value).ok())
}

/// A field of the viewed player's complete playerState. Reconstructed demo POVs
/// deliberately return 0 rather than borrowing the recorder's playerState.
pub(super) fn local_ps(game: &ClientGameState, field: &str) -> i32 {
    game.presentation_player_state()
        .and_then(|ps| ps.field_i32(field))
        .unwrap_or(0)
}

/// `cg.predictedPlayerState.duelInProgress && clientNum != c && duelIndex != c`:
/// the event belongs to someone outside the viewer's duel.
pub(super) fn duel_hides(game: &ClientGameState, client: i32) -> bool {
    game.duel_hides_actor(client)
}

fn local_sound(game: &ClientGameState, qpath: &str, channel: i32) -> Option<SoundRequest> {
    let entity = local_client(game)?;
    Some(SoundRequest { qpath: qpath.to_owned(), entity, channel, origin: SoundOrigin::Local })
}

/// BG_InKnockDownOnly(legsAnim): BOTH_KNOCKDOWN1..5.
fn in_knockdown_only(anim: i32) -> bool {
    jka_movement::animation_name(anim).is_some_and(|name| {
        name.strip_prefix("BOTH_KNOCKDOWN")
            .and_then(|suffix| suffix.parse::<i32>().ok())
            .is_some_and(|n| (1..=5).contains(&n))
    })
}

/// CG_EntityEvent DoFall: the landing sound(s) for `eventParm` fall delta, and
/// whether the entity's pain time is stamped (suppressing an immediate pain/jump voice).
fn fall_sounds(event: &PresentationEvent, ski: bool) -> (Vec<SoundRequest>, bool) {
    const ANIM_TOGGLEBIT: i32 = 2048;
    let delta = event.parm;
    let origin = SoundOrigin::Entity(event.position);
    let sound = |qpath: &str, channel: i32| SoundRequest {
        qpath: qpath.to_owned(),
        entity: event.entity_num,
        channel,
        origin,
    };
    let flags = event.state.field_i32("eFlags").unwrap_or(0);
    let legs = event.state.field_i32("legsAnim").unwrap_or(0) & !ANIM_TOGGLEBIT;
    if flags & EF_DEAD != 0 {
        // Corpses crack into the ground.
        (vec![sound(if delta > 25 { FALL_SOUND } else { OBJECT_HIT_SOUND }, CHAN_AUTO)], false)
    } else if in_knockdown_only(legs) {
        (vec![sound(if delta > 14 { FALL_SOUND } else { OBJECT_HIT_SOUND }, CHAN_AUTO)], false)
    } else if delta > 44 {
        (vec![sound(FALL_SOUND, CHAN_AUTO), sound("*land1.wav", CHAN_VOICE)], true)
    } else if delta == 1 && ski {
        // jaPRO tribes ski landing.
        (vec![sound("sound/player/ski_soft.wav", CHAN_AUTO)], false)
    } else {
        (vec![sound(LAND_SOUND, CHAN_AUTO)], false)
    }
}

/// `CG_InClientBitflags`: the 64-client mask packed into trickedentindex[1-4].
fn in_client_bitflags(state: &jka_protocol::gamestate::EntityState, client: i32) -> bool {
    let (field, sub) = match client {
        48.. => ("trickedentindex4", 48),
        32..=47 => ("trickedentindex3", 32),
        16..=31 => ("trickedentindex2", 16),
        _ => ("trickedentindex", 0),
    };
    state.field_i32(field).unwrap_or(0) & (1 << (client - sub)) != 0
}

/// CS_AMBIENT_SET name of an entity's `soundSetIndex`, resolved to its BMS stage sound.
fn bmodel_stage_sound(
    state: &jka_protocol::gamestate::EntityState,
    game: &ClientGameState,
    prep: &SoundPrepData,
    stage: i32,
) -> Option<String> {
    let index = u16::try_from(state.field_i32("soundSetIndex").unwrap_or(0)).ok().filter(|&i| i != 0)?;
    let set = game.configstring(CS_AMBIENT_SET.checked_add(index)?)?;
    let set = String::from_utf8_lossy(set);
    let set = set.trim();
    if set.is_empty() {
        return None;
    }
    prep.ambient_sets.bmodel_sound(set, stage).map(str::to_owned)
}

fn saber_unholster_sounds(
    definitions: &SaberDefinitions,
    event: &PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
) -> Option<PreparedSound> {
    if jka_assets::pk3::active_jk2().is_some() {
        // MVSDK cg_event.c EV_SABER_UNHOLSTER: one fixed sample, CHAN_AUTO.
        return Some(PreparedSound::from(SoundRequest {
            qpath: "sound/weapons/saber/saberon.wav".to_owned(),
            entity: event.entity_num,
            channel: CHAN_AUTO,
            origin: SoundOrigin::Entity(event.position),
        }));
    }
    let info = if event.state.field_i32("eType").unwrap_or(ET_PLAYER) == ET_NPC {
        game.npc_client_info(&event.state).ok()
    } else if event.entity_num < MAX_CLIENTS {
        game.client_info(usize::from(event.entity_num), siege_classes)
    } else {
        None
    }?;
    let request = |qpath: String| SoundRequest {
        qpath,
        entity: event.entity_num,
        channel: CHAN_AUTO,
        origin: SoundOrigin::Entity(event.position),
    };
    let mut plays = vec![request(definitions.definition_or_default(&info.saber_name).sound_on)];
    if !info.saber2_name.is_empty() && !saber_name_is_removed(&info.saber2_name) {
        plays.push(request(definitions.definition_or_default(&info.saber2_name).sound_on));
    }
    Some(PreparedSound::new(plays))
}

/// Events whose sound needs more than one `SoundRequest`, gating on presenter
/// state, persistent loops, or viewer state. `None` means the event is a plain
/// one-shot handled by `sound_request`.
fn complex_sound_event(
    event: &PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    prep: &SoundPrepData,
) -> Option<PreparedSoundEvent> {
    use EntityEvent as E;
    let es = &event.state;
    let entity = event.entity_num;
    let at_entity = SoundOrigin::Entity(event.position);
    let client_num = es.field_i32("clientNum").unwrap_or(-1);
    let number = i32::from(event.entity_num);
    let none: Option<PreparedSoundEvent> = Some(Ok(None));
    let one = |request: SoundRequest| -> Option<PreparedSoundEvent> { Some(Ok(Some(request.into()))) };
    let play = |qpath: &str, channel: i32| SoundRequest { qpath: qpath.to_owned(), entity, channel, origin: at_entity };
    // A plain sound_request-mapped sound with edits.
    let simple = |edit: &dyn Fn(&mut PreparedSound)| -> Option<PreparedSoundEvent> {
        Some(sound_request(event, game).map(|request| {
            request.map(|request| {
                let mut sound = PreparedSound::from(request);
                edit(&mut sound);
                sound
            })
        }))
    };

    match event.event {
        E::EV_CLIENTJOIN => {
            // "Force a local reinit of client entity on join": drop stale loops.
            let joined = u16::try_from(event.parm).ok()?;
            Some(Ok(Some(PreparedSound::with_ops(vec![SoundOp::LoopStop { entity: joined }]))))
        }
        E::EV_PAIN => {
            simple(&|sound| sound.gate = SoundGate::Pain)
        }
        E::EV_JUMP => {
            if !own_or_other_allowed(prep.game_sounds.jump, local_client(game) == Some(entity)) {
                return none;
            }
            if duel_hides(game, client_num) {
                return none;
            }
            simple(&|sound| sound.gate = SoundGate::Jump)
        }
        E::EV_TAUNT => {
            if prep.game_sounds.no_taunt || duel_hides(game, client_num) || taunt_replaced(event, prep) {
                return none;
            }
            simple(&|sound| sound.fallback = Some("*taunt.wav".to_owned()))
        }
        E::EV_DEATH1 | E::EV_DEATH2 | E::EV_DEATH3 => {
            let dramatic = event.parm != 0 && local_client(game) == Some(entity);
            let dramatic_failure = local_sound(game, DRAMATIC_FAILURE, CHAN_LOCAL);
            simple(&|sound| {
                if dramatic {
                    sound.plays.extend(dramatic_failure.clone());
                    sound.ops.push(SoundOp::MusicDip);
                }
            })
        }
        E::EV_FALL | E::EV_ROLL => {
            if local_client(game) == Some(entity) && local_ps(game, "fallingToDeath") != 0 {
                return none;
            }
            if duel_hides(game, client_num) {
                return none;
            }
            let mut plays = Vec::new();
            let mut pain_time = false;
            if event.event == E::EV_FALL || event.parm != 0 {
                // A fall-roll-in-one EV_ROLL also runs DoFall.
                let ski = game.japro_weapon_features().tribes_weapons;
                let (fall, stamps_pain) = fall_sounds(event, ski);
                plays = fall;
                pain_time = stamps_pain;
            }
            let mut alt_qpaths = Vec::new();
            if event.event == E::EV_ROLL {
                // cg_rollSounds gates the voice in both games.
                if own_or_other_allowed(prep.game_sounds.roll, local_client(game) == Some(entity)) {
                    if jka_assets::pk3::active_jk2().is_some() {
                        // JK2 cg_event.c: the roll voice is *jump1.wav.
                        plays.push(play("*jump1.wav", CHAN_VOICE));
                    } else {
                        // A model without its own roll voice reuses its jump voice.
                        plays.push(play("*roll.wav", CHAN_VOICE));
                        alt_qpaths.push(("*roll.wav".to_owned(), "*jump1.wav".to_owned()));
                    }
                }
                plays.push(play(ROLL_SOUND, CHAN_BODY));
            }
            let mut sound = PreparedSound::new(plays);
            sound.alt_qpaths = alt_qpaths;
            sound.sets_pain_time = pain_time;
            Some(Ok(Some(sound)))
        }
        E::EV_FOOTSTEP | E::EV_FOOTSTEP_METAL | E::EV_FOOTSPLASH | E::EV_FOOTWADE | E::EV_SWIM => {
            // cg_footsteps 0 silences every footstep event; only EV_FOOTSTEP honours duels.
            if prep.game_sounds.footsteps == 0 || (event.event == E::EV_FOOTSTEP && duel_hides(game, client_num)) {
                return none;
            }
            simple(&|_| {})
        }
        E::EV_FIRE_WEAPON | E::EV_ALT_FIRE => {
            let alt = event.event == E::EV_ALT_FIRE;
            let is_npc = es.field_i32("eType").unwrap_or(0) == ET_NPC;
            let weapon = es.field_i32("weapon").unwrap_or(0);
            // Turret fire is FX only; vehicles do nothing client-side; emplaced
            // guns only make a sound for NPC primary fire.
            if (entity >= MAX_CLIENTS && !is_npc)
                || (is_npc && es.field_i32("NPC_class").unwrap_or(0) == CLASS_VEHICLE)
                || weapon <= 0
                || (weapon == 17 && (alt || !is_npc))
                || duel_hides(game, number)
            {
                return none;
            }
            let sounds = tables::active_weapon_sounds(weapon);
            match if alt { sounds.alt_flash } else { sounds.flash } {
                Some(qpath) => one(play(qpath, CHAN_WEAPON)),
                None => none,
            }
        }
        E::EV_CHANGE_WEAPON => {
            if duel_hides(game, number) {
                return none;
            }
            // JK2 cg_event.c: cgs.media.selectSound for every weapon, saber included.
            if jka_assets::pk3::active_jk2().is_some() {
                return one(play(SELECT_SOUND, CHAN_AUTO));
            }
            let qpath = match tables::weapon_sounds(event.parm).select {
                Some(select) => select,
                None if event.parm != WP_SABER => SELECT_SOUND, // saber has its own turn-on
                None => return none,
            };
            one(play(qpath, CHAN_AUTO))
        }
        E::EV_WEAPON_CHARGE | E::EV_WEAPON_CHARGE_ALT => {
            if duel_hides(game, number) {
                return none;
            }
            // JK2 sends its own weapon number here; look it up as presented.
            let weapon = if jka_assets::pk3::active_jk2().is_some() {
                jka_protocol::jk2::presentation::presented_weapon(event.parm).unwrap_or(0)
            } else {
                event.parm
            };
            let sounds = tables::active_weapon_sounds(weapon);
            let qpath = if event.event == E::EV_WEAPON_CHARGE {
                sounds.charge.or((weapon == WP_DISRUPTOR).then_some(DISRUPTOR_ZOOM_LOOP))
            } else {
                sounds.alt_charge
            };
            match qpath {
                Some(qpath) => one(play(qpath, CHAN_WEAPON)),
                None => none,
            }
        }
        E::EV_ITEM_PICKUP => {
            if local_ps(game, "duelInProgress") != 0 {
                return none;
            }
            let item_entity = event.parm;
            let state = u16::try_from(item_entity).ok().and_then(|n| game.entity_state(n))?;
            let index = state.field_i32("modelindex").unwrap_or(0);
            if index < 1 && state.field_i32("isJediMaster").unwrap_or(0) != 0 {
                return one(play(HOLOCRON_PICKUP_SOUND, CHAN_AUTO)); // a holocron most likely
            }
            let item = crate::items::item(index);
            let pickup = item.filter(|item| item.item_type != IT_TEAM).and_then(|_| crate::items::item_pickup_sound(index));
            match pickup {
                Some(qpath) => {
                    let mut sound = PreparedSound::from(play(&qpath, CHAN_AUTO));
                    sound.gate = SoundGate::ItemPickup(item_entity);
                    Some(Ok(Some(sound)))
                }
                None => none,
            }
        }
        E::EV_GLOBAL_ITEM_PICKUP => {
            if local_ps(game, "duelInProgress") != 0 {
                return none;
            }
            match crate::items::item_pickup_sound(event.parm) {
                Some(qpath) => local_sound(game, &qpath, CHAN_AUTO).and_then(one),
                None => none,
            }
        }
        E::EV_ITEM_POP => one(play(RESPAWN_SOUND, CHAN_AUTO)),
        E::EV_ITEM_RESPAWN => {
            if local_ps(game, "duelInProgress") != 0 {
                return none;
            }
            one(play(RESPAWN_SOUND, CHAN_AUTO))
        }
        use_item if (E::EV_USE_ITEM0.as_i32()..=E::EV_USE_ITEM15.as_i32()).contains(&use_item.as_i32()) => {
            let item_num = use_item.as_i32() - E::EV_USE_ITEM0.as_i32();
            match item_num {
                HI_SEEKER => one(play(DEPLOY_SEEKER_SOUND, CHAN_AUTO)),
                HI_MEDPAC | HI_MEDPAC_BIG => one(play(MEDKIT_SOUND, CHAN_AUTO)),
                HI_BINOCULARS => {
                    // CG_ToggleBinoculars: only the viewer's own, weapon-ready toggle.
                    if local_client(game) != Some(entity) || local_ps(game, "weaponstate") != PS_WEAPON_READY {
                        return none;
                    }
                    let zoom = match event.parm {
                        2 => 0,
                        1 => 2,
                        _ => local_ps(game, "zoomMode"),
                    };
                    match zoom {
                        0 => local_sound(game, ZOOM_START_SOUND, CHAN_AUTO).and_then(one),
                        2 => local_sound(game, ZOOM_END_SOUND, CHAN_AUTO).and_then(one),
                        _ => none,
                    }
                }
                _ => none,
            }
        }
        E::EV_TEAM_POWER => {
            let qpath = if event.parm == 1 { TEAM_HEAL_SOUND } else { TEAM_REGEN_SOUND };
            let plays: Vec<SoundRequest> = (0..i32::from(MAX_CLIENTS))
                .filter(|&client| in_client_bitflags(es, client))
                .map(|client| SoundRequest {
                    qpath: qpath.to_owned(),
                    entity: client as u16,
                    channel: CHAN_AUTO,
                    origin: at_entity,
                })
                .collect();
            if plays.is_empty() {
                return none;
            }
            Some(Ok(Some(PreparedSound::new(plays))))
        }
        E::EV_FORCE_DRAINED => {
            let owner = u16::try_from(es.field_i32("owner").unwrap_or(-1)).ok()?;
            one(SoundRequest { qpath: DRAIN_SOUND.to_owned(), entity: owner, channel: CHAN_AUTO, origin: at_entity })
        }
        E::EV_GIB_PLAYER => {
            if prep.game_sounds.blood > 0 {
                one(play(GIB_SOUND, CHAN_BODY))
            } else if es.field_i32("eFlags").unwrap_or(0) & EF_DEAD == 0 {
                // cg_blood 0: a living victim just yells.
                let death = format!("*death{}.wav", event.receive_sequence % 3 + 1);
                one(play(&death, CHAN_VOICE))
            } else {
                none
            }
        }
        E::EV_PLAYER_TELEPORT_IN | E::EV_PLAYER_TELEPORT_OUT => {
            let qpath = if event.event == E::EV_PLAYER_TELEPORT_IN { TELE_IN_SOUND } else { TELE_OUT_SOUND };
            one(play(qpath, CHAN_AUTO))
        }
        E::EV_OBITUARY => {
            // jaPRO cg_killSounds: your own kill (not a suicide).
            let target = es.field_i32("otherEntityNum").unwrap_or(-1);
            let attacker = es.field_i32("otherEntityNum2").unwrap_or(-1);
            let level = prep.game_sounds.kill;
            if level == 0 || attacker == target || local_client(game).map(i32::from) != Some(attacker) {
                return none;
            }
            // MOD_SABER, MOD_BOWCASTER, MOD_REPEATER_ALT, MOD_ROCKET, MOD_CONC.
            let airborne_weapon = matches!(event.parm, 3 | 11 | 13 | 19 | 29);
            let airborne = u16::try_from(target)
                .ok()
                .and_then(|number| game.entity_state(number))
                .is_some_and(|state| state.field_i32("groundEntityNum").unwrap_or(0) == ENTITYNUM_NONE);
            let qpath = if level > 1 && airborne && airborne_weapon { FRAG_MIDAIR_SOUND } else { FRAG_SOUND };
            local_sound(game, qpath, CHAN_LOCAL).and_then(one)
        }
        E::EV_NOAMMO => {
            // A saber "out of ammo" flashes the force HUD with the noforce sound.
            if local_client(game) == Some(entity)
                && local_ps(game, "weapon") == WP_SABER
                && !duel_hides(game, number)
            {
                local_sound(game, "sound/weapons/force/noforce", CHAN_LOCAL).and_then(one)
            } else {
                none
            }
        }
        E::EV_GENERAL_SOUND
            if game.is_japro()
                && es.field_i32("eFlags2").unwrap_or(0) & RS_TIMER_START != 0
                && prep.game_sounds.race_sounds & RS_TIMER_START as u8 == 0 =>
        {
            none // cg_raceSounds: the race start-trigger sound is switched off
        }
        E::EV_DEBRIS => {
            // CG_Chunks' breaking sound, chosen by material_t (`trickedentindex`).
            let owner = u16::try_from(es.field_i32("owner").unwrap_or(-1)).unwrap_or(entity);
            let pick = event.receive_sequence as usize;
            let spark;
            let qpath: &str = match es.field_i32("trickedentindex").unwrap_or(8) {
                1 | 6 => "sound/weapons/explosions/glassbreak1",
                12 => "sound/effects/grate_destroy",
                2 => {
                    spark = format!("sound/ambience/spark{}.wav", pick % 6 + 1);
                    &spark
                }
                4 | 5 | 9 | 15 | 16 => "sound/effects/wall_smash",
                11 | 14 => ["sound/weapons/explosions/crateBust1", "sound/weapons/explosions/crateBust2"][pick % 2],
                0 | 3 | 7 | 10 => "sound/weapons/explosions/glasslcar",
                _ => return none, // MAT_NONE, MAT_ROPE
            };
            let mut sound = PreparedSound::from(SoundRequest {
                qpath: qpath.to_owned(),
                entity: owner,
                channel: CHAN_BODY,
                origin: SoundOrigin::Fixed(super::entity_vec3(es, "origin").unwrap_or(event.position)),
            });
            sound.result = EventDispatchResult::Handled("SOUND_PLAYED");
            Some(Ok(Some(sound)))
        }
        E::EV_GLASS_SHATTER => {
            // CG_DoGlass: glassbreak1 at the damage point.
            let origin = super::entity_vec3(es, "origin").unwrap_or(event.position);
            let mut sound = PreparedSound::from(SoundRequest {
                qpath: "sound/effects/glassbreak1.wav".to_owned(),
                entity,
                channel: CHAN_AUTO,
                origin: SoundOrigin::Fixed(origin),
            });
            sound.result = EventDispatchResult::Handled("SOUND_PLAYED");
            Some(Ok(Some(sound)))
        }
        E::EV_DISRUPTOR_ZOOMSOUND => {
            if duel_hides(game, client_num) || local_client(game) != Some(entity) {
                return none;
            }
            let qpath = if local_ps(game, "zoomMode") != 0 { DISRUPTOR_ZOOM_START } else { DISRUPTOR_ZOOM_END };
            local_sound(game, qpath, CHAN_AUTO).and_then(one)
        }
        E::EV_BECOME_JEDIMASTER => {
            let plays = vec![play(JEDI_MASTER_SABER_ON, CHAN_AUTO)];
            let mut sound = PreparedSound::new(plays);
            if local_client(game) == Some(entity) {
                sound.plays.extend(local_sound(game, HAPPY_MUSIC, CHAN_LOCAL));
                sound.ops.push(SoundOp::MusicDip);
            }
            Some(Ok(Some(sound)))
        }
        E::EV_GLOBAL_DUEL => {
            let local = i32::from(local_client(game)?);
            let involved = ["otherEntityNum", "otherEntityNum2", "groundEntityNum"]
                .iter()
                .any(|field| es.field_i32(field) == Some(local));
            if involved {
                local_sound(game, COUNT_FIGHT_SOUND, CHAN_ANNOUNCER).and_then(one)
            } else {
                none
            }
        }
        E::EV_PRIVATE_DUEL => {
            if local_client(game) != Some(entity) {
                return none;
            }
            if event.parm == 0 {
                // The duel ended: the level music returns.
                return Some(Ok(Some(PreparedSound::with_ops(vec![SoundOp::MapMusic]))));
            }
            if prep.game_sounds.duel != 0 && event.parm == 2 && !game.japro_racemode() {
                // Duel begin counts down (the BEGIN DUEL text is not drawn yet).
                if matches!(prep.game_sounds.duel, 1 | 2) {
                    local_sound(game, COUNT_FIGHT_SOUND, CHAN_ANNOUNCER).and_then(one)
                } else {
                    none
                }
            } else if prep.game_sounds.duel_music {
                Some(Ok(Some(PreparedSound::with_ops(vec![SoundOp::DuelMusic]))))
            } else {
                none
            }
        }
        E::EV_GLOBAL_TEAM_SOUND => {
            match tables::global_team_sound(event.parm, game.gametype() == GT_CTY) {
                Some(qpath) => local_sound(game, qpath, CHAN_ANNOUNCER).map(|request| {
                    let mut sound = PreparedSound::from(request);
                    sound.buffered = true;
                    Ok(Some(sound))
                }),
                None => none,
            }
        }
        E::EV_PREDEFSOUND if event.parm == 3 => simple(&|sound| {
            // Absorb-hit also needs a visual team-power effect.
            sound.result = EventDispatchResult::Handled("SOUND_PLAYED_ABSORB_SHELL");
        }),
        E::EV_VOICECMD_SOUND => {
            let voice_client = u16::try_from(es.field_i32("groundEntityNum").unwrap_or(-1)).ok();
            let viewed_client = local_client(game);
            // A live spectator may be following another player while their own VGS
            // still originates from the network-owned spectator client. The primary
            // sound remains attached to that speaker entity, which can be far from
            // the followed camera, so mirror our own accepted VGS at the listener.
            // Never use the followed player's clientNum as proof that the VGS is ours.
            let own_follow_copy = prep.connection_client_num.zip(voice_client).and_then(|(own, speaker)| {
                (own == speaker && viewed_client != Some(speaker)).then(|| SoundRequest {
                    qpath: String::new(),
                    entity: viewed_client.unwrap_or(own),
                    channel: CHAN_MENU1,
                    origin: SoundOrigin::Local,
                })
            });
            // Preserve the existing TaystJK-style teammate radio copy relative
            // to the current presentation viewer for VGS from other players.
            let teammate_copy = viewed_client.zip(voice_client).and_then(|(local, speaker)| {
                let source = game.client_info(usize::from(speaker), siege_classes)?;
                let listener = game.client_info(usize::from(local), siege_classes)?;
                (local != speaker && source.team == listener.team).then(|| SoundRequest {
                    qpath: String::new(),
                    entity: local,
                    channel: CHAN_MENU1, // radio/head copy
                    origin: SoundOrigin::Local,
                })
            });
            let mirror = own_follow_copy.or(teammate_copy);
            simple(&|sound| {
                sound.mirror = mirror.clone().map(|mut radio| {
                    radio.qpath = sound.plays[0].qpath.clone();
                    radio
                });
                sound.result = EventDispatchResult::Partial("VOICE_SOUND_PLAYED_CHAT_TEXT_PENDING");
            })
        }
        E::EV_GENERAL_SOUND => {
            let channel = es.field_i32("saberEntityNum").unwrap_or(0);
            if !matches!(channel, TRACK_CHANNEL_2 | TRACK_CHANNEL_3 | TRACK_CHANNEL_5) {
                return None; // ordinary one-shot
            }
            // Force speed/rage/sight: a real looping sound tracked on the entity.
            let Some(qpath) = game.sound_qpath(event.parm) else { return Some(Err("SOUND_RESOURCE_MISSING")) };
            Some(Ok(Some(PreparedSound::with_ops(vec![SoundOp::LoopStart {
                entity,
                request: SoundRequest { qpath, entity, channel, origin: at_entity },
            }]))))
        }
        E::EV_STARTLOOPINGSOUND => {
            let Some(qpath) = game.sound_qpath(event.parm) else { return Some(Err("SOUND_RESOURCE_MISSING")) };
            Some(Ok(Some(PreparedSound::with_ops(vec![SoundOp::LoopStart {
                entity,
                request: SoundRequest { qpath, entity, channel: CHAN_AUTO, origin: at_entity },
            }]))))
        }
        E::EV_STOPLOOPINGSOUND => Some(Ok(Some(PreparedSound::with_ops(vec![SoundOp::LoopStop { entity }])))),
        E::EV_MUTE_SOUND => {
            let muted = u16::try_from(es.field_i32("trickedentindex2").unwrap_or(-1)).ok()?;
            let channel = es.field_i32("trickedentindex").unwrap_or(-1);
            Some(Ok(Some(PreparedSound::with_ops(vec![
                SoundOp::Mute { entity: muted, channel },
                SoundOp::LoopStop { entity: muted },
            ]))))
        }
        E::EV_BMODEL_SOUND => match bmodel_stage_sound(es, game, prep, event.parm) {
            Some(qpath) => one(play(&qpath, CHAN_AUTO)),
            None => none,
        },
        E::EV_PLAYDOORSOUND => match bmodel_stage_sound(es, game, prep, event.parm) {
            Some(qpath) => one(play(&qpath, CHAN_AUTO)),
            None => none,
        },
        E::EV_PLAYDOORLOOPSOUND => match bmodel_stage_sound(es, game, prep, BMS_MID) {
            Some(qpath) => Some(Ok(Some(PreparedSound::with_ops(vec![SoundOp::LoopStart {
                entity,
                request: SoundRequest { qpath, entity, channel: CHAN_AUTO, origin: at_entity },
            }])))),
            None => none,
        },
        _ => None,
    }
}

/// Presentational replacement for OpenJK's rand()/Q_irand selection. The exact
/// PRNG stream is not gameplay state; hashing immutable event data preserves the
/// same variant ranges without making render-frame order affect the choice.
fn event_variant(event: &PresentationEvent, count: usize) -> usize {
    debug_assert!(count > 0);
    let mixed = (event.server_time as u32)
        .wrapping_mul(0x9E37_79B9)
        ^ (u32::from(event.entity_num).wrapping_mul(0x85EB_CA6B))
        ^ (event.raw_event as u32).rotate_left(13)
        ^ (event.parm as u32).rotate_left(23);
    mixed as usize % count
}


fn audio_entities<'a>(
    entities: &'a [PresentedEntity],
    followed_entity: Option<&'a PresentedEntity>,
) -> impl Iterator<Item = &'a PresentedEntity> {
    let followed_number = followed_entity.map(|entity| entity.number);
    entities
        .iter()
        .filter(move |entity| Some(entity.number) != followed_number)
        .chain(followed_entity.into_iter())
}

/// OpenJK CG_EntityEffects "add loop sound". Brush models sit at their
/// inline-model midpoint offset by the mover's lerpOrigin; ET_SPEAKER takes
/// the ordinary S_AddLoopingSound path in MP (S_AddRealLoopingSound is
/// commented out there).
/// `cent->lerpOrigin`, shifted to the inline-model midpoint for brush models
/// (doors and other movers have a "crazy origin", per rww).
fn loop_origin(entity: &PresentedEntity, midpoints: &[[f32; 3]]) -> [f32; 3] {
    if entity.state.field_i32("solid").unwrap_or(0) == SOLID_BMODEL {
        let midpoint = usize::try_from(entity.state.field_i32("modelindex").unwrap_or(0))
            .ok()
            .and_then(|index| midpoints.get(index))
            .copied()
            .unwrap_or([0.0; 3]);
        std::array::from_fn(|i| entity.origin[i] + midpoint[i])
    } else {
        entity.origin
    }
}

/// Direct RPM pitch sweep. Use the vehicle entity's presented speed, which is
/// predicted for the local vehicle and networked for remote vehicles. Unlike
/// jaPRO's loop velocity trick, this works with spatial Doppler disabled too.
fn pod_engine_pitch(entity: &PresentedEntity, game: &ClientGameState, definitions: &VehicleDefinitions) -> Option<f32> {
    if entity.entity_type != ET_NPC || entity.state.field_i32("NPC_class") != Some(CLASS_VEHICLE)
        || entity.state.field_i32("eFlags").unwrap_or(0) & EF_DEAD != 0
        || entity.state.field_i32("loopIsSoundset").unwrap_or(0) != 0 { return None; }
    let request = game.model_qpath(entity.state.field_i32("modelindex")?)?;
    let name = request.split('*').next()?.strip_prefix('$')?;
    let pod = definitions.get(name)?.podracer()?;
    let speed = entity.state.field_f32("speed").unwrap_or(0.0);
    if !speed.is_finite() { return Some(1.0); }
    let top = pod.top_speed(entity.state.field_i32("iModelScale").unwrap_or(0));
    Some(1.0 + 0.6 * (speed.abs() / top).clamp(0.0, 1.25))
}

fn entity_loop(
    entity: &PresentedEntity,
    game: &ClientGameState,
    ambient: &AmbientSets,
    midpoints: &[[f32; 3]],
) -> Option<LoopRequest> {
    let state = &entity.state;
    let loop_sound = state.field_i32("loopSound").unwrap_or(0);
    let soundset = state.field_i32("loopIsSoundset").unwrap_or(0) != 0 && entity.number >= MAX_CLIENTS;
    if loop_sound == 0 && !soundset { return None; }
    let qpath = if soundset {
        // loopSound selects BMS_START/MID/END of CS_AMBIENT_SET + soundSetIndex.
        let index = u16::try_from(state.field_i32("soundSetIndex").unwrap_or(0)).ok()?;
        let set = game.configstring(CS_AMBIENT_SET.checked_add(index)?)?;
        let set = String::from_utf8_lossy(set);
        ambient.bmodel_sound(set.trim(), loop_sound)?.to_owned()
    } else {
        let qpath = game.sound_qpath(loop_sound)?;
        if qpath.starts_with('*') { return None; } // custom player sounds never loop
        qpath
    };
    Some(LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 2, qpath, origin: SoundOrigin::Fixed(loop_origin(entity, midpoints)), volume: 1.0 })
}

/// CG_Missile "add missile sound": the weapon's (alt) missile hum follows the missile.
fn missile_loop(entity: &PresentedEntity) -> Option<LoopRequest> {
    let state = &entity.state;
    let weapon = state.field_i32("weapon").unwrap_or(0);
    let sounds = tables::active_weapon_sounds(weapon);
    let alt = state.field_i32("eFlags").unwrap_or(0) & EF_ALT_FIRING != 0;
    let qpath = if alt { sounds.alt_missile } else { sounds.missile }?;
    Some(LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 3, qpath: qpath.to_owned(), origin: SoundOrigin::Fixed(entity.origin), volume: 1.0 })
}

/// TaystJK CG_Player jetpack loop sounds. The visual presenter owns the
/// bolted GLM and EFX; audio remains here so all persistent loops are merged by
/// entity/sfx in one place.
fn jetpack_loops(
    entity: &PresentedEntity,
    game: &ClientGameState,
    listener_entity: u16,
    out: &mut Vec<LoopRequest>,
) {
    let e_flags = entity.state.field_i32("eFlags").unwrap_or(0);
    if e_flags & EF_JETPACK == 0
        || e_flags & EF_DEAD != 0
        || e_flags & EF_JETPACK_ACTIVE == 0
    {
        return;
    }
    let origin = if entity.number == listener_entity {
        SoundOrigin::Local
    } else {
        SoundOrigin::Fixed(entity.origin)
    };
    if game.japro_weapon_features().tribes_weapons {
        out.push(LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 4,
            qpath: "sound/effects/thrust.wav".to_owned(),
            origin,
            volume: 1.0,
        });
    } else if e_flags & EF_JETPACK_FLAMING != 0 {
        out.push(LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 5,
            qpath: "sound/effects/fire_lp".to_owned(),
            origin,
            volume: 1.0,
        });
    }
    // TaystJK adds JETHOVER for both the Boba and WTTRIBES branches while the
    // pack is active.
    out.push(LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 6,
        qpath: "sound/boba/JETHOVER".to_owned(),
        origin,
        volume: 1.0,
    });
}

fn saber_hum_loops(
    entity: &PresentedEntity,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
    definitions: &SaberDefinitions,
    listener_entity: u16,
    out: &mut Vec<LoopRequest>,
) {
    let state = &entity.state;
    let holstered = state.field_i32("saberHolstered").unwrap_or(0);
    if state.field_i32("weapon").unwrap_or(0) != WP_SABER
        || holstered >= 2
        || state.field_i32("eFlags").unwrap_or(0) & EF_DEAD != 0
    {
        return;
    }
    let Some(info) = game.client_info(usize::from(entity.number), siege_classes) else { return };
    let origin = if entity.number == listener_entity {
        SoundOrigin::Local
    } else {
        SoundOrigin::Fixed(entity.origin)
    };
    let sound_loop = |name: &str| {
        definitions
            .get(name)
            .map(|definition| definition.sound_loop.clone())
            .unwrap_or_else(|| jka_assets::saber::SaberDefinition::openjk_default(name).sound_loop)
    };

    let mut first = None;
    if state.field_i32("saberInFlight").unwrap_or(0) == 0 {
        let qpath = base_hilt_hum(sound_loop(&info.saber_name), &info.saber_name);
        out.push(LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 7, qpath: qpath.clone(), origin, volume: 1.0 });
        first = Some(qpath);
    }
    // A dual saber's second blade is off at saberHolstered 1.
    if !info.saber2_name.is_empty() && !saber_name_is_removed(&info.saber2_name) && holstered == 0 {
        let qpath = sound_loop(&info.saber2_name);
        if first.as_deref() != Some(qpath.as_str()) {
            out.push(LoopRequest { pitch: None, emitter: (u64::from(entity.number) << 8) | 8, qpath, origin, volume: 1.0 });
        }
    }
}

/// Based on TaystJK/jaPRO `CG_NewClientInfo`, which swaps a first saber's
/// base-hilt `saberhum4` for `saberhum{clientNum % 5 + 1}` so merged loops of
/// one sfx don't stack. Deliberate divergence: the variant is picked from a
/// hilt name's last character instead, so a hilt always hums the same. Only
/// saber[0] is swapped, as upstream. `S_RegisterSound` matches
/// case-insensitively without the extension.
fn base_hilt_hum(qpath: String, saber_name: &str) -> String {
    let stem = qpath.strip_suffix(".wav").or_else(|| qpath.strip_suffix(".WAV")).unwrap_or(&qpath);
    if !stem.eq_ignore_ascii_case("sound/weapons/saber/saberhum4") {
        return qpath;
    }
    let last = saber_name.bytes().last().map_or(0, |byte| byte.to_ascii_lowercase());
    format!("sound/weapons/saber/saberhum{}.wav", last % 5 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jka_protocol::gamestate::{EntityState, ENTITY_FIELDS};

    #[test]
    fn offline_emote_sound_has_an_owner_without_a_presented_local_body() {
        let listener=Listener { entity:7,origin:[1.0,2.0,3.0],ahead:[1.0,0.0,0.0],up:[0.0,0.0,1.0],left:[0.0,1.0,0.0] };
        assert_eq!(emote_owner(None,&listener,&[],None),(7,[1.0,2.0,3.0]));
        assert_eq!(emote_owner(Some(9),&listener,&[],None),(9,[1.0,2.0,3.0]));
    }

    fn event(event: EntityEvent, parm: i32) -> PresentationEvent {
        let mut state = EntityState { number: 3, fields: [0; ENTITY_FIELDS.len()] };
        if let Some(index) = ENTITY_FIELDS.iter().position(|(name, _)| *name == "eType") {
            state.fields[index] = ET_PLAYER as u32;
        }
        PresentationEvent {
            receive_sequence: 0,
            predicted_fire_command_time: None,
            source_entity_num: 3,
            entity_num: 3,
            event,
            raw_event: event.as_i32(),
            parm,
            position: [1.0, 2.0, 3.0],
            event_only_entity: false,
            server_time: 1_000,
            state,
        }
    }

    #[test]
    fn jk2_sounds_cfg_uses_directory_relative_to_sound_root() {
        // Original JK2 Jan sounds.cfg: `chars/jan/misc\r\nf`.
        let jan = CustomSoundProfile { sound_dir: Some("chars/jan/misc".to_owned()), female: true };
        assert_eq!(
            player_custom_sound_candidates(&jan, "jan", "jump1", true),
            vec!["sound/chars/jan/misc/jump1", "sound/chars/mp_generic_female/misc/jump1"],
        );
        // Without sounds.cfg, MVSDK tries the model's standard sound directory.
        let no_cfg = CustomSoundProfile { sound_dir: None, female: false };
        assert_eq!(
            player_custom_sound_candidates(&no_cfg, "kyle", "jump1", true),
            vec!["sound/chars/kyle/misc/jump1", "sound/chars/mp_generic_male/misc/jump1"],
        );
    }

    #[test]
    fn jka_sounds_cfg_uses_soundset_name() {
        let jan = CustomSoundProfile { sound_dir: Some("jan".to_owned()), female: true };
        assert_eq!(
            player_custom_sound_candidates(&jan, "jan", "jump1", false),
            vec!["sound/chars/jan/misc/jump1", "sound/chars/mp_generic_female/misc/jump1"],
        );
        // JKA's missing-config model fallback still uses chars/<model>/misc.
        let no_cfg = CustomSoundProfile { sound_dir: None, female: false };
        assert_eq!(
            player_custom_sound_candidates(&no_cfg, "kyle", "jump1", false),
            vec!["sound/chars/kyle/misc/jump1", "sound/chars/mp_generic_male/misc/jump1"],
        );
    }

    #[test]
    fn npc_pain_requires_snapshot_registered_bank_not_kyle_fallback() {
        let mut game = ClientGameState::new();
        let mut gonk = EntityState { number: 90, fields: [0; ENTITY_FIELDS.len()] };
        let field = |name| ENTITY_FIELDS.iter().position(|(field, _)| *field == name).unwrap();
        gonk.fields[field("eType")] = ET_NPC as u32;
        assert_eq!(npc_sound_bank_field("pain25"), Some("csSounds_Std"));
        // TaystJK CG_HandleNPCSounds: no standard bank means sounds[] = 0.
        assert!(npc_sound_candidates(&game, &gonk, "pain25").is_empty());
        assert!(npc_sound_candidates(&game, &gonk, "death1").is_empty());

        // Even if a sound bank is assigned, it comes from the CS_SOUNDS
        // `*$` directory, NOT from models/players/gonk/sounds.cfg.
        gonk.fields[field("csSounds_Std")] = 5;
        game.configstrings.insert(super::super::CS_SOUNDS + 5, b"*$gnkvoice".to_vec());
        assert_eq!(npc_sound_candidates(&game, &gonk, "pain50"),
            vec!["sound/chars/gnkvoice/misc/pain50"]);
        // Unregistered voices cannot fall back to a human bank.
        game.configstrings.insert(super::super::CS_SOUNDS + 5, b"sound/chars/kyle/misc/pain50".to_vec());
        assert!(npc_sound_candidates(&game, &gonk, "pain50").is_empty());
    }

    #[test]
    fn npc_custom_sound_families_respect_taystjk_bank_separation() {
        let mut game = ClientGameState::new();
        let mut npc = EntityState { number: 80, fields: [0; ENTITY_FIELDS.len()] };
        let field = |name| ENTITY_FIELDS.iter().position(|(field, _)| *field == name).unwrap();
        npc.fields[field("eType")] = ET_NPC as u32;
        for (bank, index, dir) in [
            ("csSounds_Combat", 1, "rebel"),
            ("csSounds_Extra", 2, "stormtrooper"),
            ("csSounds_Jedi", 3, "jedi"),
        ] {
            npc.fields[field(bank)] = index as u32;
            game.configstrings.insert(super::super::CS_SOUNDS + index, format!("*${dir}").into_bytes());
        }
        assert_eq!(npc_sound_candidates(&game, &npc, "pushed2"), vec!["sound/chars/rebel/misc/pushed2"]);
        assert_eq!(npc_sound_candidates(&game, &npc, "cover5"), vec!["sound/chars/stormtrooper/misc/cover5"]);
        assert_eq!(npc_sound_candidates(&game, &npc, "combat3"), vec!["sound/chars/jedi/misc/combat3"]);
        // TaystJK CG_CustomSound looks at basic sounds before combat, even
        // though *choke1 also appears in its combat sound table.
        assert!(npc_sound_candidates(&game, &npc, "choke1").is_empty());
        // Duel sounds precede NPC combat/Jedi tables in CG_CustomSound; the
        // server's four NPC banks do not populate duelSounds[].
        assert!(npc_sound_candidates(&game, &npc, "anger1").is_empty());
        assert!(npc_sound_candidates(&game, &npc, "gloat1").is_empty());
        assert!(npc_sound_candidates(&game, &npc, "unknown").is_empty());
    }

    #[test]
    fn followed_player_is_present_in_audio_entity_stream_once() {
        let make = |number| PresentedEntity {
            number,
            entity_type: ET_PLAYER,
            origin: [number as f32, 0.0, 0.0],
            angles: [0.0; 3],
            state: EntityState { number, fields: [0; ENTITY_FIELDS.len()] },
        };
        let packet_entities = vec![make(7), make(0)];
        let followed = make(0);
        let numbers: Vec<_> = audio_entities(&packet_entities, Some(&followed))
            .map(|entity| entity.number)
            .collect();
        assert_eq!(numbers, vec![7, 0]);
    }

    #[test]
    fn movement_events_use_openjk_channels_and_assets() {
        let game = ClientGameState::new();

        let jump = sound_request(&event(EntityEvent::EV_JUMP, 0), &game).unwrap().unwrap();
        assert_eq!(jump.qpath, "*jump1.wav");
        assert_eq!(jump.channel, 3); // CHAN_VOICE

        let hard_fall = sound_request(&event(EntityEvent::EV_FALL, 50), &game).unwrap().unwrap();
        assert_eq!(hard_fall.qpath, "sound/player/fallsplat.wav");
        assert_eq!(hard_fall.channel, 0); // CHAN_AUTO

        let roll = sound_request(&event(EntityEvent::EV_ROLL, 0), &game).unwrap().unwrap();
        assert_eq!(roll.qpath, "sound/player/roll1.wav");
        assert_eq!(roll.channel, 6); // CHAN_BODY
    }

    #[test]
    fn voice_events_map_to_custom_voice_sounds_on_chan_voice() {
        let game = ClientGameState::new();
        let cases = [
            (EntityEvent::EV_PAIN, 10, "*pain25.wav"),
            (EntityEvent::EV_PAIN, 30, "*pain50.wav"),
            (EntityEvent::EV_PAIN, 60, "*pain75.wav"),
            (EntityEvent::EV_PAIN, 100, "*pain100.wav"),
            (EntityEvent::EV_DEATH1, 0, "*death1.wav"),
            (EntityEvent::EV_DEATH3, 0, "*death3.wav"),
            (EntityEvent::EV_PUSHED2, 0, "*pushed2.wav"),
            (EntityEvent::EV_CHOKE3, 0, "*choke3.wav"),
            (EntityEvent::EV_COVER5, 0, "*cover5.wav"),
            (EntityEvent::EV_GIVEUP4, 0, "*giveup4.wav"),
            (EntityEvent::EV_LOST1, 0, "*lost1.wav"),
            (EntityEvent::EV_OUTFLANK2, 0, "*outflank2.wav"),
            (EntityEvent::EV_GLOAT3, 0, "*gloat3.wav"),
            (EntityEvent::EV_PUSHFAIL, 0, "*pushfail.wav"),
        ];
        for (ev, parm, expected) in cases {
            let request = sound_request(&event(ev, parm), &game).unwrap().unwrap();
            assert_eq!(request.qpath, expected, "{ev:?}");
            assert_eq!(request.channel, 3, "{ev:?} must use CHAN_VOICE");
        }
        let taunt = sound_request(&event(EntityEvent::EV_TAUNT, 0), &game).unwrap().unwrap();
        assert!(taunt.qpath.starts_with('*') && taunt.qpath.ends_with(".wav"));
    }

    fn set_field(event: &mut PresentationEvent, name: &str, value: i32) {
        let index = ENTITY_FIELDS.iter().position(|(field, _)| *field == name).unwrap();
        event.state.fields[index] = value as u32;
    }

    #[test]
    fn own_vgs_is_mirrored_locally_while_following_another_player() {
        let mut game = ClientGameState::new();
        game.presentation_viewer = super::super::PresentationViewer::Client(7);
        game.configstrings.insert(super::super::CS_SOUNDS + 1, b"*attack.wav".to_vec());

        let mut voice = event(EntityEvent::EV_VOICECMD_SOUND, 1);
        set_field(&mut voice, "groundEntityNum", 3);

        let mut prep = SoundPrepData::default();
        prep.connection_client_num = Some(3);
        let sound = prepare_sound_event(&voice, &game, &[], &prep)
            .unwrap()
            .expect("VGS should prepare a sound");
        let mirror = sound.mirror.expect("own VGS needs a listener-local copy while following");
        assert_eq!(mirror.entity, 7);
        assert_eq!(mirror.channel, CHAN_MENU1);
        assert!(matches!(mirror.origin, SoundOrigin::Local));

        game.presentation_viewer = super::super::PresentationViewer::Client(3);
        let sound = prepare_sound_event(&voice, &game, &[], &prep)
            .unwrap()
            .expect("VGS should prepare a sound");
        assert!(sound.mirror.is_none(), "do not double-play own VGS outside follow spectate");
    }

    fn prepared(event: &PresentationEvent) -> PreparedSound {
        let game = ClientGameState::new();
        prepare_sound_event(event, &game, &[], &SoundPrepData::default())
            .unwrap()
            .expect("event should prepare a sound")
    }

    #[test]
    fn equipped_saber_change_plays_once_not_on_weapon_selection_or_respawn() {
        let gun = LocalEquippedWeapon { client: 2, spawn_count: 7, weapon: WP_BLASTER,
            saber_holstered: 0, saber_in_flight: false };
        let saber = LocalEquippedWeapon { weapon: WP_SABER, ..gun };
        assert_eq!(saber_weapon_transition(gun, saber), Some(SaberWeaponSound::On));
        assert_eq!(saber_weapon_transition(saber, saber), None);
        assert_eq!(saber_weapon_transition(saber, gun), Some(SaberWeaponSound::Off));
        assert_eq!(saber_weapon_transition(gun, gun), None);
        assert_eq!(saber_weapon_transition(gun, LocalEquippedWeapon { spawn_count: 8, ..saber }), None);
        assert_eq!(saber_weapon_transition(gun, LocalEquippedWeapon { client: 3, ..saber }), None);
        assert_eq!(saber_weapon_transition(LocalEquippedWeapon { saber_in_flight: true, ..gun }, saber), None);
        assert_eq!(saber_weapon_transition(saber, LocalEquippedWeapon { saber_holstered: 2, ..gun }), None);
    }

    #[test]
    fn equipped_saber_sound_uses_authored_hilt_sounds_for_single_and_dual() {
        let definitions = SaberDefinitions::default();
        let mut info = super::super::ClientInfo::solo_kyle();
        info.saber_name = "single_1".into();
        assert_eq!(saber_weapon_sound_paths(&definitions, &info, SaberWeaponSound::On),
            vec!["sound/weapons/saber/enemy_saber_on.wav"]);
        info.saber2_name = "single_2".into();
        assert_eq!(saber_weapon_sound_paths(&definitions, &info, SaberWeaponSound::On).len(), 2);
        info.saber2_name = "none".into();
        assert_eq!(saber_weapon_sound_paths(&definitions, &info, SaberWeaponSound::On).len(), 1);
    }

    #[test]
    fn weapon_events_use_register_weapon_sounds() {
        let mut fire = event(EntityEvent::EV_FIRE_WEAPON, 0);
        set_field(&mut fire, "weapon", WP_BLASTER);
        let sound = prepared(&fire);
        assert_eq!(sound.plays[0].qpath, "sound/weapons/blaster/fire.wav");
        assert_eq!(sound.plays[0].channel, CHAN_WEAPON);

        let mut alt = event(EntityEvent::EV_ALT_FIRE, 0);
        set_field(&mut alt, "weapon", WP_BOWCASTER);
        assert_eq!(prepared(&alt).plays[0].qpath, "sound/weapons/bowcaster/fire.wav");

        // Saber fire is silent; switching to it plays no select sound (it has its own turn-on).
        let game = ClientGameState::new();
        let mut saber = event(EntityEvent::EV_FIRE_WEAPON, 0);
        set_field(&mut saber, "weapon", WP_SABER);
        let none = prepare_sound_event(&saber, &game, &[], &SoundPrepData::default()).unwrap();
        assert!(none.is_none());
        let change_saber = event(EntityEvent::EV_CHANGE_WEAPON, WP_SABER);
        assert!(prepare_sound_event(&change_saber, &game, &[], &SoundPrepData::default()).unwrap().is_none());
        assert_eq!(prepared(&event(EntityEvent::EV_CHANGE_WEAPON, WP_BLASTER)).plays[0].qpath, "sound/weapons/blaster/select.wav");
        assert_eq!(prepared(&event(EntityEvent::EV_CHANGE_WEAPON, WP_MELEE)).plays[0].qpath, SELECT_SOUND);

        assert_eq!(prepared(&event(EntityEvent::EV_WEAPON_CHARGE, WP_BOWCASTER)).plays[0].qpath, "sound/weapons/bowcaster/altcharge.wav");
        assert_eq!(prepared(&event(EntityEvent::EV_WEAPON_CHARGE, WP_DISRUPTOR)).plays[0].qpath, DISRUPTOR_ZOOM_LOOP);
        assert_eq!(prepared(&event(EntityEvent::EV_WEAPON_CHARGE_ALT, WP_DEMP2)).plays[0].qpath, "sound/weapons/demp2/altCharge.wav");
    }

    #[test]
    fn falls_and_rolls_layer_voice_and_body_sounds() {
        let hard = prepared(&event(EntityEvent::EV_FALL, 60));
        assert_eq!(hard.plays[0].qpath, FALL_SOUND);
        assert_eq!(hard.plays[1].qpath, "*land1.wav");
        assert!(hard.sets_pain_time);

        let soft = prepared(&event(EntityEvent::EV_FALL, 10));
        assert_eq!(soft.plays.len(), 1);
        assert_eq!(soft.plays[0].qpath, LAND_SOUND);
        assert!(!soft.sets_pain_time);

        let roll = prepared(&event(EntityEvent::EV_ROLL, 0));
        assert_eq!(roll.plays[0].qpath, "*roll.wav");
        assert_eq!(roll.alt_qpaths, [("*roll.wav".to_owned(), "*jump1.wav".to_owned())]);
        assert_eq!(roll.plays[1].qpath, ROLL_SOUND);
        let fall_roll = prepared(&event(EntityEvent::EV_ROLL, 60));
        assert_eq!(fall_roll.plays[0].qpath, FALL_SOUND);
        assert_eq!(fall_roll.plays.last().unwrap().qpath, ROLL_SOUND);

        let mut corpse = event(EntityEvent::EV_FALL, 30);
        set_field(&mut corpse, "eFlags", EF_DEAD);
        assert_eq!(prepared(&corpse).plays[0].qpath, FALL_SOUND);
    }

    #[test]
    fn pain_jump_and_pickup_events_are_gated_for_dispatch() {
        assert_eq!(prepared(&event(EntityEvent::EV_PAIN, 10)).gate, SoundGate::Pain);
        assert_eq!(prepared(&event(EntityEvent::EV_JUMP, 0)).gate, SoundGate::Jump);
        let taunt = prepared(&event(EntityEvent::EV_TAUNT, 0));
        assert_eq!(taunt.fallback.as_deref(), Some("*taunt.wav"));
    }

    #[test]
    fn loop_and_mute_events_produce_persistent_ops() {
        let stop = prepared(&event(EntityEvent::EV_STOPLOOPINGSOUND, 0));
        assert!(stop.plays.is_empty());
        assert!(matches!(stop.ops[0], SoundOp::LoopStop { entity: 3 }));

        let mut mute = event(EntityEvent::EV_MUTE_SOUND, 0);
        set_field(&mut mute, "trickedentindex2", 7);
        set_field(&mut mute, "trickedentindex", 52);
        let sound = prepared(&mute);
        assert!(matches!(sound.ops[0], SoundOp::Mute { entity: 7, channel: 52 }));
        assert!(matches!(sound.ops[1], SoundOp::LoopStop { entity: 7 }));
    }

    #[test]
    fn client_bitflags_span_all_four_words() {
        let mut ev = event(EntityEvent::EV_TEAM_POWER, 1);
        set_field(&mut ev, "trickedentindex", 1 << 3);
        set_field(&mut ev, "trickedentindex2", 1 << 1);
        set_field(&mut ev, "trickedentindex3", 1 << 1);
        assert!(in_client_bitflags(&ev.state, 3));
        assert!(in_client_bitflags(&ev.state, 33));
        assert!(!in_client_bitflags(&ev.state, 4));
        let sound = prepared(&ev);
        // Only the first 32 clients are audible (MAX_CLIENTS); the higher words exist for the wire format.
        assert_eq!(sound.plays.iter().map(|p| p.entity).collect::<Vec<_>>(), vec![3, 17]);
    }

    /// Every hard-coded sound path must exist in the stock assets. Run with
    /// `JKA_TEST_BASE=<base> cargo test -p DinurdoJK stock_sound_tables -- --ignored`.
    #[test]
    #[ignore = "needs JKA_TEST_BASE"]
    fn stock_sound_tables_resolve_in_stock_assets() {
        let base = std::env::var_os("JKA_TEST_BASE").expect("set JKA_TEST_BASE");
        let mut assets = AssetSearchPath::open(std::path::Path::new(&base)).unwrap();
        let ambient = load_ambient_sets(&mut SoundAssets::new(AssetSearchPath::open(std::path::Path::new(&base)).unwrap()));
        let mut cache = SoundAssets::new(AssetSearchPath::open(std::path::Path::new(&base)).unwrap());
        let _ = &mut assets;
        let mut paths: Vec<String> = Vec::new();
        for weapon in 1..=18 {
            let w = tables::weapon_sounds(weapon);
            for q in [w.select, w.flash, w.alt_flash, w.charge, w.alt_charge, w.missile, w.alt_missile].into_iter().flatten() {
                paths.push(q.to_owned());
            }
        }
        paths.extend(
            [
                SELECT_SOUND, FALL_SOUND, LAND_SOUND, OBJECT_HIT_SOUND, ROLL_SOUND, GIB_SOUND, TELE_IN_SOUND,
                TELE_OUT_SOUND, RESPAWN_SOUND, HOLOCRON_PICKUP_SOUND, ZOOM_START_SOUND, ZOOM_END_SOUND,
                DISRUPTOR_ZOOM_START, DISRUPTOR_ZOOM_END, DISRUPTOR_ZOOM_LOOP, DEPLOY_SEEKER_SOUND, MEDKIT_SOUND,
                TEAM_HEAL_SOUND, TEAM_REGEN_SOUND, DRAIN_SOUND, COUNT_FIGHT_SOUND, JEDI_MASTER_SABER_ON,
                HAPPY_MUSIC, DRAMATIC_FAILURE,
            ]
            .map(str::to_owned),
        );
        for index in 1..80 {
            if let Some(q) = crate::items::item_pickup_sound(index) {
                paths.push(q);
            }
        }
        for parm in 1..=6 {
            paths.push(tables::predefined_sound(parm).unwrap().to_owned());
        }
        // Character voices (bare-FFFB MP3s with a Xing header that gapless decoding trimmed to nothing).
        for name in ["pain25", "pain100", "death1", "jump1", "land1", "taunt", "gasp", "anger1", "pushed1", "choke1"] {
            paths.push(format!("sound/chars/mp_generic_male/misc/{name}"));
            paths.push(format!("sound/chars/kyle/misc/{name}"));
        }
        for parm in 2..=10 {
            paths.extend(tables::global_team_sound(parm, false).map(str::to_owned));
        }
        paths.sort();
        paths.dedup();
        let missing: Vec<_> = paths
            .iter()
            .filter_map(|q| cache.register(q).err().map(|error| format!("{q} ({error})")))
            .collect();
        let door = ambient.bmodel_sound("impdoor1", BMS_MID).expect("sound.txt bmodelSet impdoor1");
        assert_eq!(door, "sound/movers/doors/door1move.wav");
        assert!(cache.register(door).is_ok(), "door set sound must decode");
        println!("checked {} sound paths", paths.len());
        // Sounds stock JKA itself never shipped (the engine plays silence for them too).
        const ABSENT_IN_STOCK: [&str; 7] = [
            "sound/player/gibsplt1.wav",
            "sound/weapons/rocket/rocklf1a.wav",
            "misc/gasp",
            "misc/anger1",
            "misc/pushed1",
            "sound/weapons/bowcaster/altfire.wav",
            "protocol/misc/40MOM",
        ];
        let unexpected: Vec<_> = missing.iter().filter(|q| !ABSENT_IN_STOCK.iter().any(|a| q.contains(a))).collect();
        assert!(unexpected.is_empty(), "missing stock sounds: {unexpected:?} (all missing: {missing:?})");
    }

    #[test]
    fn footstep_material_selects_openjk_pool() {
        let game = ClientGameState::new();
        let metal = sound_request(&event(EntityEvent::EV_FOOTSTEP, 3), &game).unwrap().unwrap();
        assert!(metal.qpath.starts_with("sound/player/footsteps/metal_step"));
        assert!(metal.qpath.ends_with(".wav"));
        assert_eq!(metal.channel, 6);

        let wood = sound_request(&event(EntityEvent::EV_FOOTSTEP, 1), &game).unwrap().unwrap();
        assert!(wood.qpath.starts_with("sound/player/footsteps/wood_walk"));
        assert_eq!(wood.channel, 6);
    }

    #[test]
    fn event_variant_is_stable_for_same_event() {
        let event = event(EntityEvent::EV_SABER_ATTACK, 7);
        assert_eq!(event_variant(&event, 8), event_variant(&event, 8));
        assert!(event_variant(&event, 8) < 8);
    }

    #[test]
    fn japro_voice_options_gate_jump_roll_and_taunt() {
        let with = |edit: &dyn Fn(&mut crate::config::GameOptions), event: &PresentationEvent| {
            let mut prep = SoundPrepData::default();
            edit(&mut prep.game_sounds);
            prepare_sound_event(event, &ClientGameState::new(), &[], &prep).unwrap()
        };
        // No viewer snapshot, so every mover counts as "someone else".
        let jump = event(EntityEvent::EV_JUMP, 0);
        assert!(with(&|o| o.jump = 0, &jump).is_none());
        assert!(with(&|o| o.jump = 1, &jump).is_some());
        assert!(with(&|o| o.jump = 2, &jump).is_some());
        assert!(with(&|o| o.jump = 3, &jump).is_none());

        let roll = event(EntityEvent::EV_ROLL, 0);
        let plays = |o: u8| with(&|s| s.roll = o, &roll).unwrap().plays.len();
        assert_eq!(plays(0), 1, "only the body roll sound remains");
        assert_eq!(plays(1), 2);
        assert_eq!(plays(3), 1);

        let taunt = event(EntityEvent::EV_TAUNT, 0);
        assert!(with(&|o| o.no_taunt = true, &taunt).is_none());
        assert!(with(&|o| o.no_taunt = false, &taunt).is_some());
    }

    #[test]
    fn taunts_carrying_an_emote_or_cast_have_no_voice() {
        let heard = |own: Option<u16>, replaced: bool, id: Option<u16>| {
            let mut taunt = event(EntityEvent::EV_TAUNT, 0);
            if let Some(id) = id {
                let mut angles = [2048, 16384, 0];
                assert!(crate::emote_net_codec::encode_cmd_angles(&mut angles, [0; 3], id));
                for (name, short) in [("apos.trBase[0]", angles[0]), ("apos.trBase[1]", angles[1])] {
                    let index = ENTITY_FIELDS.iter().position(|(field, _)| *field == name).unwrap();
                    taunt.state.fields[index] = (short as f32 * (360.0 / 65536.0)).to_bits();
                }
            }
            let prep = SoundPrepData { connection_client_num: own, own_taunt_replaced: replaced, ..Default::default() };
            prepare_sound_event(&taunt, &ClientGameState::new(), &[], &prep).unwrap().is_some()
        };
        let cast = crate::emote_net_codec::FISH_CAST_BASE;
        // The event's player is client 3.
        assert!(heard(Some(5), true, None), "another player's ordinary taunt");
        assert!(!heard(Some(5), false, Some(42)), "another player's emote");
        assert!(!heard(Some(5), false, Some(cast)), "another player's cast");
        assert!(heard(Some(5), false, Some(crate::emotes::network::STOP_ID)));
        assert!(heard(Some(3), false, None), "our ordinary taunt");
        assert!(!heard(Some(3), true, None), "our emote or cast");
        assert!(heard(None, false, Some(42)), "demos do not show emotes");
    }
}

#[cfg(test)]
mod river_foot_audio_tests {
    use super::*;
    #[test]
    fn only_real_contact_transitions_play_jka_water_sounds() {
        let mut state = RiverFootContact::default();
        let time = std::time::Instant::now();
        let later = |ms| time + std::time::Duration::from_millis(ms);
        assert_eq!(state.update(Some(false), false, false, time), None);
        assert_eq!(state.update(None, false, false, later(1)), None);
        assert_eq!(state.update(Some(true), false, false, later(2)), Some(RiverFootSound::Enter));
        assert_eq!(state.update(Some(true), false, false, later(3)), None);
        assert_eq!(state.update(Some(false), false, false, later(400)), Some(RiverFootSound::Leave));
        assert_eq!(state.update(Some(true), false, false, later(500)), None); // ripple debounce
    }
    #[test]
    fn ignores_bsp_overlap_and_teleports() {
        let mut state = RiverFootContact::default();
        let time = std::time::Instant::now();
        let later = |ms| time + std::time::Duration::from_millis(ms);
        assert_eq!(state.update(Some(false), false, false, time), None);
        assert_eq!(state.update(Some(true), true, false, later(400)), None);
        assert_eq!(state.update(Some(false), false, true, later(800)), None);
        assert_eq!(state.update(Some(true), false, false, later(1200)), Some(RiverFootSound::Enter));
        assert_eq!(state.update(None, false, true, later(1400)), None);
        assert_eq!(state.update(Some(true), false, false, later(1600)), None);
    }
}
