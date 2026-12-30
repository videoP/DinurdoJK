//! Faithful client-game snapshot/entity state translated from OpenJK `codemp/cgame/cg_snapshot.c`
//! and `codemp/cgame/cg_ents.c`.
//!
//! This module intentionally sits downstream of the protocol decoder. Demo playback and a future
//! network source both feed the same decoded `Snapshot` values into this layer.

pub mod player_animation;

pub mod remote_smoothing;
#[allow(dead_code)]
pub mod player_state;
pub mod footsteps;
pub mod ragdoll;
pub mod cloth;
pub mod cloth_worker;
pub mod cloth_gpu;
pub mod jiggle_worker;
pub mod cloth_body;
pub mod cloth_remesh;
pub mod jiggle;
pub mod saber_throw;

pub mod item_presenter;
pub mod weapon_fx;
pub mod bleeding;
pub mod media_plan;
pub mod grapple;
pub mod saber_melt;
pub mod sound_presenter;
pub mod sound_tables;
pub mod ambient_sets;
pub mod stringed;
pub mod md3_lod;
pub mod static_impostor;
pub mod entity_presenter;
pub mod event_debug;
pub mod event_presenter;
pub mod event_workers;
pub mod player_presenter;
pub mod player_gore;
pub mod skin_gore;
pub mod view;
pub mod crosshair;
pub mod siege;

use std::collections::{BTreeMap, VecDeque};

use jka_assets::siege::{find_siege_class_visual, SiegeClassVisual};
use jka_movement::PlayerEntityView;
use jka_protocol::{
    entity_event::{EntityEvent, EV_EVENT_BITS},
    gamestate::{EntityState, ENTITY_FIELDS},
    server::{PlayerState, ServerCommand, Snapshot},
};


/// OpenJK AnglesToAxis: degrees (pitch, yaw, roll), basis [forward, left, up].
#[inline]
pub fn jka_angles_to_axis(angles: [f32; 3]) -> [[f32; 3]; 3] {
    jka_assets::angles::angles_to_axis(angles)
}

/// AngleVectors uses right (not model-left); retain that basis for FX.
#[inline]
pub fn jka_angle_vectors(angles: [f32; 3]) -> [[f32; 3]; 3] {
    jka_assets::angles::angle_vectors(angles)
}

/// Signed shortest turn from `from` to `to`, in [-180, 180).
#[inline]
pub fn signed_angle_delta(from: f32, to: f32) -> f32 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

#[cfg(test)]
mod wp17_math_tests {
    use super::{jka_angles_to_axis, signed_angle_delta};

    #[test]
    fn axis_is_forward_left_up() {
        for (angles, expected) in [
            ([0.0, 0.0, 0.0], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
            ([0.0, 90.0, 0.0], [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
            ([90.0, 0.0, 0.0], [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]),
            ([0.0, 0.0, 90.0], [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]]),
        ] {
            let actual = jka_angles_to_axis(angles);
            for i in 0..3 {
                for j in 0..3 {
                    assert!((actual[i][j] - expected[i][j]).abs() < 1.0e-5);
                }
            }
        }
    }

    #[test]
    fn signed_turn_wrap_and_half_turn() {
        assert_eq!(signed_angle_delta(350.0, 10.0), 20.0);
        assert_eq!(signed_angle_delta(10.0, 350.0), -20.0);
        assert_eq!(signed_angle_delta(0.0, 180.0), -180.0);
        assert_eq!(signed_angle_delta(180.0, 0.0), -180.0);
    }
}

/// Resolve the authored saber and blade style for both impact audio and FX.
fn impact_saber_definition(
    saber_definitions: &jka_assets::saber::SaberDefinitions,
    event: &PresentationEvent,
    game: &ClientGameState,
    siege_classes: &[SiegeClassVisual],
) -> Option<(jka_assets::saber::SaberDefinition, bool)> {
    let owner = event.state.field_i32("otherEntityNum2")?;
    if !(0..1023).contains(&owner) {
        return None;
    }
    let owner = u16::try_from(owner).ok()?;
    let info = game
        .entity_state(owner)
        .and_then(|state| {
            if state.field_i32("eType").unwrap_or(0) == ET_NPC {
                game.npc_client_info(state).ok()
            } else {
                game.client_info(usize::from(owner), siege_classes)
            }
        })
        .or_else(|| game.client_info(usize::from(owner), siege_classes))?;
    let saber_num = event.state.field_i32("weapon").unwrap_or(0);
    let saber_name = match saber_num {
        0 => &info.saber_name,
        1 => &info.saber2_name,
        _ => return None,
    };
    let definition = saber_definitions.get(saber_name)?.clone();
    let blade_num = event.state.field_i32("legsAnim").unwrap_or(0).max(0) as usize;
    let second_style = definition.blade_style2_start > 0
        && blade_num >= definition.blade_style2_start;
    Some((definition, second_style))
}

// OpenJK `bg_public.h` / q_shared configstring layout. CS_PLAYERS evaluates to 1131 in
// protocol 26 (CS_ICONS + MAX_ICONS). Keep these wire-visible indexes fixed.
pub const CS_SERVERINFO: u16 = 0;
pub const CS_MUSIC: u16 = 2;
pub const CS_WARMUP: u16 = 5;
pub const CS_SCORES1: u16 = 6;
pub const CS_SCORES2: u16 = 7;
pub const CS_LEVEL_START_TIME: u16 = 21;
pub const CS_INTERMISSION: u16 = 22;
pub const CS_FLAGSTATUS: u16 = 23;
pub const CS_SHADERSTATE: u16 = 24;
pub const CS_ITEMS: u16 = 27;
pub const CS_CLIENT_JEDIMASTER: u16 = 28;
pub const CS_CLIENT_DUELWINNER: u16 = 29;
pub const CS_CLIENT_DUELISTS: u16 = 30;
pub const CS_CLIENT_DUELHEALTHS: u16 = 31;
pub const CS_LEGACY_FIXES: u16 = 36;
pub const CS_SIEGE_STATE: u16 = 293;
pub const CS_SIEGE_OBJECTIVES: u16 = 294;
pub const CS_SIEGE_TIMEOVERRIDE: u16 = 295;
pub const CS_SIEGE_WINTEAM: u16 = 296;
// OpenJK/TaystJK protocol-26 configstring layout from bg_public.h. Keeping these
// in the cgame layer lets demos and a future live net source resolve the same
// model/sound/effect indexes without renderer-owned lookup tables.
pub const CS_MODELS: u16 = 298;
pub const CS_SOUNDS: u16 = 811;
pub const CS_PLAYERS: u16 = 1131;
/// CS_PLAYERS + MAX_CLIENTS + MAX_G2BONES in protocol 26.
pub const CS_LOCATIONS: u16 = 1227;
pub const CS_EFFECTS: u16 = 1355;
pub const CS_LIGHT_STYLES: u16 = CS_EFFECTS + 64;
pub const MAX_LIGHT_STYLE_CONFIGSTRINGS: u16 = 64 * 3;
pub use crate::cgame_shared::{GT_SIEGE, GT_TEAM, TEAM_BLUE, TEAM_RED};
pub const SABER_RED: i32 = 0;
pub const SABER_BLUE: i32 = 4;
pub const SABER_YELLOW: i32 = 2;
pub const SABER_PURPLE: i32 = 5;

/// Shared OpenJK `CG_SetNextSnap` interpolation break conditions. Camera sampling and entity
/// presentation must agree on these or the body/camera can interpolate across different players,
/// teleports, or map_restart boundaries.
pub fn snapshot_discontinuity(current: &Snapshot, next: &Snapshot) -> bool {
    let current_eflags = current.player_state.field_i32("eFlags").unwrap_or(0);
    let next_eflags = next.player_state.field_i32("eFlags").unwrap_or(0);
    let current_client = current.player_state.field_i32("clientNum").unwrap_or(-1);
    let next_client = next.player_state.field_i32("clientNum").unwrap_or(-1);
    ((current_eflags ^ next_eflags) & EF_TELEPORT_BIT) != 0
        || current_client != next_client
        || ((current.snap_flags ^ next.snap_flags) & SNAPFLAG_SERVERCOUNT) != 0
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcModelRequest {
    /// Ordinary client-style metadata still used by shared saber/sound/effect code.
    pub client_info: ClientInfo,
    /// Exact `CS_MODELS + modelindex` GLM after `CG_HandleAppendedSkin` strips `*skin`.
    pub model_qpath: String,
    /// Registered appended skin, if the model configstring actually supplied one.
    /// A missing skin is deliberately `None`: TaystJK initializes the Ghoul2 model
    /// with skin handle 0 rather than routing NPCs through player skin fallback.
    pub skin_qpath: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientInfo {
    pub client_num: usize,
    pub name: String,
    pub team: i32,
    pub gametype: i32,
    /// TaystJK serverinfo exception: team skin/saber forcing is disabled in Jedi-vs-Merc mode.
    pub jedi_v_merc: bool,
    /// Bucky MVSDK CT(F)3: TEAM_FREE is an actual yellow CTF side.
    pub jk2_ctf3: bool,
    /// BG_ValidateSkinForTeam's RGB/Jedi-model fallback tint. Zero/None means use customRGBA.
    pub team_color_override: Option<[u8; 3]>,
    /// CG_NewClientInfo's `ds` gender hint selects the missing-model fallback.
    pub female: bool,
    pub model_name: String,
    pub skin_name: String,
    pub siege_class: String,
    pub saber_name: String,
    pub saber2_name: String,
    /// OpenJK `CG_NewClientInfo` stores the protocol `c1`/`c2` values in
    /// `icolor1`/`icolor2`, and `CG_AddSaberBlade` uses those integers as the
    /// multiplayer saber colors (invalid/non-saber values fall back to blue).
    pub saber_color: i32,
    pub saber2_color: i32,
    /// Local cp_pluginDisable used when the final authored/client saber colour is
    /// chosen. Keeping it on ClientInfo also covers NPC definition blade colours.
    pub plugin_disable: i32,
    /// CG_AddSaberBlade for an NPC without `boltToPlayer` colors draws each
    /// blade in its saber definition's authored color instead of c1/c2.
    pub definition_saber_colors: bool,
    /// jaPRO `c5` (relayed `cp_cosmetics`): bit mask of worn cosmetics.
    pub cosmetics: u32,
    /// TaystJK global cosmetic suffixes decoded from c1/c2 (non-jaPRO).
    pub global_hat: String,
    pub global_cape: String,
    /// DinurdoJK v1 packed c1 cosmetics, independent of jaPRO's server c5.
    pub packed_cosmetics: Option<crate::profile_wire::PackedCosmetics>,
    pub fish_sling: crate::profile_wire::FishSling,
    /// Reversible, bounded and quantized body sliders from packed c2.
    pub body_wire: Option<crate::profile_wire::BodyWire>,
    /// Local viewer's settings are exact; remote wire settings are quantized.
    pub local_body: bool,
}

impl ClientInfo {
    /// Offline/local default matching the requested stock Kyle presentation.
    /// The presenter still consumes an ordinary ClientInfo so solo does not get
    /// a separate model-rendering path.
    pub fn solo_kyle() -> Self {
        Self {
            client_num: 0,
            name: "Kyle".to_owned(),
            team: 0,
            gametype: 0,
            jedi_v_merc: false,
            jk2_ctf3: false,
            team_color_override: None,
            female: false,
            model_name: "kyle".to_owned(),
            skin_name: "default".to_owned(),
            siege_class: String::new(),
            saber_name: String::new(),
            saber2_name: String::new(),
            saber_color: 4, // SABER_BLUE
            saber2_color: 4,
            plugin_disable: 1536,
            definition_saber_colors: false,
            cosmetics: 0,
            global_hat: String::new(),
            global_cape: String::new(),
            packed_cosmetics: None,
            fish_sling: Default::default(),
            body_wire: None,
            local_body: false,
        }
    }

    /// Offline/local model selection using the same model/skin split as the
    /// OpenJK clientinfo path below. Empty input retains the requested Kyle default.
    pub fn solo_model(value: &str) -> Self {
        let value = value.trim();
        let (model_name, skin_name) = if value.is_empty() {
            ("kyle".to_owned(), "default".to_owned())
        } else {
            split_model_skin(value)
        };
        Self { model_name, skin_name, ..Self::solo_kyle() }
    }

    pub fn model_cvar(&self) -> String {
        if self.skin_name.eq_ignore_ascii_case("default") {
            self.model_name.clone()
        } else {
            format!("{}/{}", self.model_name, self.skin_name)
        }
    }
    /// Team-aware portrait request shared by scoreboard and spectator cards.
    /// The avatar worker resolves this with BG_ValidateSkinForTeam against the
    /// active VFS, just like CG_LoadClientInfo. The raw configstring skin is
    /// *not* necessarily the skin displayed by the player renderer.
    pub fn model_icon_key(&self) -> String {
        format!(
            "@team-model-icon\t{}\t{}\t{}\t{}\t{}",
            self.model_name, self.skin_name, self.team, self.gametype,
            u8::from(self.jedi_v_merc),
        )
    }
    /// The exact skin-name construction used by OpenJK `CG_RegisterClientModelname`.
    pub fn skin_qpath(&self) -> String {
        if self.skin_name.contains('|')
            && self.skin_name.contains("head")
            && self.skin_name.contains("torso")
            && self.skin_name.contains("lower")
        {
            format!("models/players/{}/|{}", self.model_name, self.skin_name)
        } else {
            format!(
                "models/players/{}/model_{}.skin",
                self.model_name, self.skin_name
            )
        }
    }

    pub fn default_skin_qpath(&self) -> String {
        format!("models/players/{}/model_default.skin", self.model_name)
    }

    /// CG_LoadClientInfo registration failure policy (GT_TEAM == 6).
    /// Preserve client identity and equipment; only replace the visual asset choice.
    pub fn missing_model_fallback(&self) -> Self {
        Self {
            model_name: if self.female { "jan" } else { "kyle" }.to_owned(),
            skin_name: if self.gametype >= 6 {
                self.skin_name.clone()
            } else {
                "default".to_owned()
            },
            ..self.clone()
        }
    }

    pub fn model_qpath(&self) -> String {
        format!("models/players/{}/model.glm", self.model_name)
    }
}

const MAX_GENTITIES: usize = 1024;
const MAX_CLIENTS: usize = 32;
const EF_TELEPORT_BIT: i32 = 1 << 3;
pub const SNAPFLAG_SERVERCOUNT: u8 = 1 << 2;
const DEFAULT_GRAVITY: f32 = 800.0;
const CLASS_VEHICLE: i32 = 53;
/// teams.h `CLASS_RANCOR`: the only holder CG_OffsetThirdPersonView handles.
pub const CLASS_RANCOR: i32 = 54;
/// bg_public.h `EF2_HELD_BY_MONSTER`.
const EF2_HELD_BY_MONSTER: i32 = 1 << 0;

/// The entity holding this player: TaystJK's `eFlags2 & EF2_HELD_BY_MONSTER`
/// and `hasLookTarget` test, then `lookTarget`. playerState and entityState
/// share these field names, so pass either one's `field_i32`.
pub fn monster_holder(field: impl Fn(&str) -> Option<i32>) -> Option<u16> {
    if field("eFlags2")? & EF2_HELD_BY_MONSTER == 0 || field("hasLookTarget")? == 0 {
        return None;
    }
    u16::try_from(field("lookTarget")?).ok()
}
const GIB_HEALTH: i32 = -40;
const PM_SPECTATOR: i32 = 4;
pub const PM_INTERMISSION: i32 = 7;
const PERS_TEAM: usize = 3;
const PERS_PLAYEREVENTS: usize = 5;
const PERS_IMPRESSIVE_COUNT: usize = 9;
const PERS_EXCELLENT_COUNT: usize = 10;
const PERS_DEFEND_COUNT: usize = 11;
const PERS_ASSIST_COUNT: usize = 12;
const PERS_GAUNTLET_FRAG_COUNT: usize = 13;
const PERS_CAPTURES: usize = 14;
const PLAYEREVENT_DENIEDREWARD: i32 = 0x0001;
const PLAYEREVENT_GAUNTLETREWARD: i32 = 0x0002;
const TEAM_SPECTATOR: i32 = 3;
const EF_DEAD: i32 = 1 << 1;
const EF_SEEKERDRONE: i32 = 1 << 21;

pub use jka_protocol::entity_type::*;

const MAX_PS_EVENTS: i32 = 2;
const MAX_PREDICTED_EVENTS: usize = 16;
const EVENT_VALID_MSEC: i32 = 300;
const EF_PLAYER_EVENT: i32 = 1 << 5;

const TR_STATIONARY: i32 = 0;
const TR_INTERPOLATE: i32 = 1;
const TR_LINEAR: i32 = 2;
const TR_LINEAR_STOP: i32 = 3;
const TR_NONLINEAR_STOP: i32 = 4;
const TR_SINE: i32 = 5;
const TR_GRAVITY: i32 = 6;

#[derive(Debug, Clone)]
pub struct CEntity {
    pub current_state: Option<EntityState>,
    pub next_state: Option<EntityState>,
    pub current_valid: bool,
    pub interpolate: bool,
    pub snapshot_time: i32,
    pub previous_event: i32,
    pub lerp_origin: [f32; 3],
    pub lerp_angles: [f32; 3],
    /// OpenJK `cent->miscTime`; EV_ITEM_RESPAWN stamps it so CG_Item can
    /// fade the item back in.
    pub misc_time: i32,
}

impl Default for CEntity {
    fn default() -> Self {
        Self {
            current_state: None,
            next_state: None,
            current_valid: false,
            interpolate: false,
            snapshot_time: 0,
            previous_event: 0,
            lerp_origin: [0.0; 3],
            lerp_angles: [0.0; 3],
            misc_time: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PresentedEntity {
    pub number: u16,
    pub entity_type: i32,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    pub state: EntityState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityPresentationKind {
    General,
    Player,
    Item,
    Missile,
    Special,
    Holocron,
    Mover,
    Beam,
    Portal,
    Speaker,
    PushTrigger,
    TeleportTrigger,
    Invisible,
    Npc,
    Team,
    Body,
    Terrain,
    Fx,
    Event,
    Unknown,
}

// TaystJK cl_cgame.cpp CL_GetDefaultState / cg_main.c CG_TransitionPermanent:
// only baselines carrying EF_PERMANENT become persistent cgame entities.
const EF_PERMANENT: i32 = 1 << 7;

/// Cache permanent gamestate entities once per CGame lifetime. Baselines are
/// otherwise only delta-compression seeds, not a renderable entity list.
pub fn permanent_entities_from_baselines(
    baselines: &BTreeMap<u16, EntityState>,
) -> Vec<EntityState> {
    baselines
        .values()
        .filter(|state| state.field_i32("eFlags").unwrap_or(0) & EF_PERMANENT != 0)
        .cloned()
        .collect()
}

/// CG_AddPacketEntities adds `cg_permanents` after packet entities. Permanent
/// ET_MOVERS such as jaPRO misc_bsp holders are intentionally absent from all
/// snapshot entity lists, but still need their baseline model and transform
/// every frame. Run after prediction/remote smoothing: these are visual-only
/// entities, not additional authoritative network snapshots.
pub fn append_permanent_entities(
    presented: &mut Vec<PresentedEntity>,
    permanents: &[EntityState],
    time: i32,
) {
    for state in permanents {
        // Prefer a newer snapshot state if a server ever transmits this id.
        if presented.iter().any(|entity| entity.number == state.number) {
            continue;
        }
        let Some(origin) = evaluate_entity_trajectory(state, "pos", time) else {
            continue;
        };
        let Some(angles) = evaluate_entity_trajectory(state, "apos", time) else {
            continue;
        };
        if !origin.iter().chain(&angles).all(|value| value.is_finite()) {
            continue;
        }
        let entity_type = state.field_i32("eType").unwrap_or(0);
        if entity_type >= ET_EVENTS {
            continue;
        }
        presented.push(PresentedEntity {
            number: state.number,
            entity_type,
            origin,
            angles,
            state: state.clone(),
        });
    }
}

impl PresentedEntity {
    pub fn presentation_kind(&self) -> EntityPresentationKind {
        match self.entity_type {
            ET_GENERAL => EntityPresentationKind::General,
            ET_PLAYER => EntityPresentationKind::Player,
            ET_ITEM => EntityPresentationKind::Item,
            ET_MISSILE => EntityPresentationKind::Missile,
            ET_SPECIAL => EntityPresentationKind::Special,
            ET_HOLOCRON => EntityPresentationKind::Holocron,
            ET_MOVER => EntityPresentationKind::Mover,
            ET_BEAM => EntityPresentationKind::Beam,
            ET_PORTAL => EntityPresentationKind::Portal,
            ET_SPEAKER => EntityPresentationKind::Speaker,
            ET_PUSH_TRIGGER => EntityPresentationKind::PushTrigger,
            ET_TELEPORT_TRIGGER => EntityPresentationKind::TeleportTrigger,
            ET_INVISIBLE => EntityPresentationKind::Invisible,
            ET_NPC => EntityPresentationKind::Npc,
            ET_TEAM => EntityPresentationKind::Team,
            ET_BODY => EntityPresentationKind::Body,
            ET_TERRAIN => EntityPresentationKind::Terrain,
            ET_FX => EntityPresentationKind::Fx,
            e if e >= ET_EVENTS => EntityPresentationKind::Event,
            _ => EntityPresentationKind::Unknown,
        }
    }
}


/// Weapon/presentation capabilities advertised in jaPRO serverinfo.
/// TaystJK `bg_public.h` JAPRO_CINFO_* and JAPRO_CINFO2_*.
/// These masks do NOT advertise the independent WT_BOWCASTER_SPRD,
/// WT_FLECHETTE_SPRD, WT_FLECHETTE_ALT_SPRD, WT_STAKE_GUN,
/// WT_PROJECTILE_GRAVITY or g_projectileVelocityScale settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JaproWeaponFeatures {
    pub lightning_gun: bool,             // jcinfo 1 << 11; stun-baton alt hitscan
    pub unlagged_projectiles: bool,       // jcinfo 1 << 13
    pub screen_shake_disabled: bool,      // jcinfo 1 << 14
    pub unlagged_hitscan: bool,           // jcinfo 1 << 16
    pub shocklance: bool,                // jcinfo 1 << 17; stun-baton main hitscan
    pub gun_roll: bool,                  // jcinfo 1 << 18; movement, not a projectile
    pub pseudorandom_fire: bool,         // jcinfo 1 << 19; cmd.serverTime seed
    pub projectile_sniper: bool,         // jcinfo 1 << 29
    pub tribes_weapons: bool,            // jcinfo2 1 << 4
}

impl JaproWeaponFeatures {
    pub fn from_masks(jcinfo: i32, jcinfo2: i32) -> Self {
        let has = |mask: i32, bit: u32| (mask as u32 & (1u32 << bit)) != 0;
        Self {
            lightning_gun: has(jcinfo, 11),
            unlagged_projectiles: has(jcinfo, 13),
            screen_shake_disabled: has(jcinfo, 14),
            unlagged_hitscan: has(jcinfo, 16),
            shocklance: has(jcinfo, 17),
            gun_roll: has(jcinfo, 18),
            pseudorandom_fire: has(jcinfo, 19),
            projectile_sniper: has(jcinfo, 29),
            tribes_weapons: has(jcinfo2, 4),
        }
    }
}

pub use crate::cgame_shared::PresentationEvent;

/// Client-only receive queue for events that OpenJK-compatible snapshot /
/// playerstate discovery has already accepted. This does not change protocol
/// semantics: it only separates discovery from deterministic presentation.
#[derive(Debug)]
struct PresentationEventQueue {
    next_sequence: u64,
    events: VecDeque<PresentationEvent>,
}
impl Default for PresentationEventQueue {
    fn default() -> Self {
        Self {
            next_sequence: 1,
            events: VecDeque::new(),
        }
    }
}

impl PresentationEventQueue {
    fn clear(&mut self) {
        self.events.clear();
        self.next_sequence = 1;
    }

    fn push(&mut self, mut event: PresentationEvent) {
        event.receive_sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.wrapping_add(1);
        if self.next_sequence == 0 {
            self.next_sequence = 1;
        }
        self.events.push_back(event);
    }

    fn pop_front(&mut self) -> Option<PresentationEvent> {
        self.events.pop_front()
    }
}

/// Diagnostic result from the OpenJK-style `CG_CheckEvents` gate.  This is
/// deliberately separate from [`PresentationEvent`]: accepted events continue
/// into presentation/audio dispatch, while duplicates/zero events can be
/// surfaced by `cg_debugEvents` without changing game behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventCheckDisposition {
    Accepted,
    Duplicate,
    Zero,
    NoEvent,
}

#[derive(Debug, Clone)]
pub struct EventCheckTrace {
    pub source_entity_num: u16,
    pub entity_num: u16,
    pub entity_type: i32,
    pub server_time: i32,
    pub raw_event: i32,
    pub event: i32,
    pub previous_event: i32,
    pub event_only_entity: bool,
    pub disposition: EventCheckDisposition,
}

struct EventCheckOutcome {
    event: Option<PresentationEvent>,
    trace: EventCheckTrace,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct EntityTypeSummary {
    pub total: usize,
    pub players: usize,
    pub npcs: usize,
    pub movers: usize,
    pub missiles: usize,
    pub items: usize,
    pub event_entities: usize,
    pub other: usize,
}

/// One OpenJK `scores` client record. The wire command carries 14 integers
/// per client; keep the complete record here so presentation can evolve without
/// reparsing or changing protocol semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreEntry {
    pub client: i32,
    pub score: i32,
    pub ping: i32,
    pub time: i32,
    pub score_flags: i32,
    pub powerups: i32,
    pub accuracy: i32,
    pub impressive_count: i32,
    pub excellent_count: i32,
    pub gauntlet_count: i32,
    pub defend_count: i32,
    pub assist_count: i32,
    pub perfect: i32,
    pub captures: i32,
    /// jaPRO/JA+ cjp_client extension; absent on stock 14-field scores records.
    pub deaths: Option<i32>,
    pub name: String,
    pub team: i32,
    /// CS_PLAYERS `siegeclass`, used by the Siege scoreboard class slot.
    pub siege_class: String,
}

/// Reliable Ghoul2 lifecycle commands emitted by the OpenJK server.
///
/// These are presentation state, not UI notices: `ircg` is the authoritative
/// body-queue copy signal and `rcg` forces the live client Ghoul2 weapon state
/// to be reinitialized on respawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ghoul2ServerCommand {
    BodyQueueCopy {
        source_client: u16,
        body_entity: u16,
        known_weapon: i32,
        light_side: bool,
    },
    RestoreClient {
        source_client: u16,
    },
    /// TaystJK/OpenJK `kg2`: destroy a non-client Ghoul2 instance.
    KillEntity { entity: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamInfoEntry {
    pub client: u16,
    pub location: i32,
    pub health: i32,
    pub armor: i32,
    pub weapon: i32,
    pub powerups: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CosmeticUnlock {
    pub bitvalue: i32,
    pub mapname: String,
    pub style: i32,
    pub duration: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderRemap {
    pub from: String,
    pub to: String,
    pub time_offset: String,
}

impl ShaderRemap {
    /// C `atof` semantics used by R_RemapShader for the optional animation
    /// origin: consume the numeric prefix and fall back to zero.
    pub fn time_offset_seconds(&self) -> f32 {
        let text = self.time_offset.trim_start();
        let bytes = text.as_bytes();
        let mut index = 0usize;
        if matches!(bytes.get(index), Some(b'+' | b'-')) {
            index += 1;
        }

        let integer_start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        let mut saw_digit = index != integer_start;
        if bytes.get(index) == Some(&b'.') {
            index += 1;
            let fraction_start = index;
            while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
            saw_digit |= index != fraction_start;
        }
        if !saw_digit {
            return 0.0;
        }

        // `atof("1e+")` consumes the valid `1` prefix rather than failing the
        // whole conversion, so only commit the exponent when it has digits.
        let exponent_mark = index;
        if matches!(bytes.get(index), Some(b'e' | b'E')) {
            let mut exponent = index + 1;
            if matches!(bytes.get(exponent), Some(b'+' | b'-')) {
                exponent += 1;
            }
            let exponent_digits = exponent;
            while bytes.get(exponent).is_some_and(u8::is_ascii_digit) {
                exponent += 1;
            }
            if exponent != exponent_digits {
                index = exponent;
            } else {
                index = exponent_mark;
            }
        }

        text[..index]
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
            .unwrap_or(0.0)
    }
}

/// Reliable cgame side effects which belong outside pure snapshot state. The
/// first four compatibility passes intentionally preserve these commands even
/// where the final Siege/UI consumer is implemented later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderRemapSource {
    /// `CS_SHADERSTATE` parsed by CG_ShaderStateChanged. TaystJK cg_remaps=1
    /// filters models/players/* only on this path.
    ShaderState,
    /// Explicit reliable `remapShader old new time` server command. TaystJK
    /// gates this only on cg_remaps != 0.
    ServerCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CgameServerAction {
    KillLoopSounds { entities: Vec<u16> },
    ShaderRemap { remap: ShaderRemap, source: ShaderRemapSource },
    RestartMapMusic,
    LightStyleChanged { index: u16 },
    NewForceRank { rank: i32, open_menu: bool, team: i32 },
    SiegeBriefing { team: i32 },
    SiegeClassSelect,
    SiegeProfile,
    SiegeExtendedData(Vec<siege::SiegeExtendedDataEntry>),
    ClientLevelShot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ConfigStringState {
    jedi_master: i32,
    duel_winner: i32,
    duelists: [i32; 3],
    duelist_healths: [i32; 3],
    intermission: bool,
    flag_status: [i32; 3],
    flag_taken_since: [i32; 3],
    siege_state: Vec<u8>,
    siege_objectives: Vec<u8>,
    siege_time_override: i32,
    siege_win_team: i32,
    shader_remaps: BTreeMap<String, ShaderRemap>,
    /// CS_SHADERSTATE order matters because R_RemapShader writes the target
    /// shader's global timeOffset as it walks the string. Keep that order in
    /// addition to the keyed lookup used by diagnostics/tests.
    shader_remap_sequence: Vec<ShaderRemap>,
}

impl Default for ConfigStringState {
    fn default() -> Self {
        Self {
            jedi_master: -1,
            duel_winner: -1,
            duelists: [-1; 3],
            duelist_healths: [-1; 3],
            intermission: false,
            flag_status: [-1; 3],
            flag_taken_since: [0; 3],
            siege_state: Vec::new(),
            siege_objectives: Vec::new(),
            siege_time_override: 0,
            siege_win_team: 0,
            shader_remaps: BTreeMap::new(),
            shader_remap_sequence: Vec::new(),
        }
    }
}

/// Which server command produced a chat line; jaPRO's `cg_chatSounds` picks the
/// beep from it (CG_Chat_f).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatKind {
    /// `chat`
    Say,
    /// `tchat`
    Team,
    /// `lchat` / `ltchat`
    Located,
    /// A line synthesised client-side from a VGS event; the game makes no sound.
    Voice,
}

/// Text/output state from CG_ServerCommand for the console and HUD UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardKind {
    Capture,
    Impressive,
    Excellent,
    Humiliation,
    Defend,
    Assist,
    Denied,
    GauntletEvent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RewardBaseline {
    client_num: i32,
    team: i32,
    counts: [i32; 6],
    player_events: i32,
}

impl RewardBaseline {
    fn from_player_state(ps: &PlayerState) -> Self {
        Self {
            client_num: ps.field_i32("clientNum").unwrap_or(-1),
            team: ps.persistant[PERS_TEAM],
            counts: [
                ps.persistant[PERS_CAPTURES],
                ps.persistant[PERS_IMPRESSIVE_COUNT],
                ps.persistant[PERS_EXCELLENT_COUNT],
                ps.persistant[PERS_GAUNTLET_FRAG_COUNT],
                ps.persistant[PERS_DEFEND_COUNT],
                ps.persistant[PERS_ASSIST_COUNT],
            ],
            player_events: ps.persistant[PERS_PLAYEREVENTS],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CgameNotice {
    /// `print`: console text (may contain @@@ StringEd references).
    Print(Vec<u8>),
    /// `chat`/`tchat`/`lchat`/`ltchat`: a chat-box line.
    Chat {
        team: bool,
        kind: ChatKind,
        text: Vec<u8>,
        /// Sending client, when the server named it (client-side mutes).
        sender: Option<i32>,
        /// Byte offset in `text` where the message body starts, past the
        /// sender prefix and its colour code; `None` if not separable.
        body_start: Option<usize>,
    },
    /// `cp`: CG_CenterPrint.
    CenterPrint(Vec<u8>),
    /// `CG_DrawSiegeMessageNonMenu`: a Siege-authored objective message. A
    /// leading single `@` is a full StringEd reference, unlike server `@@@`.
    SiegeCenterPrint(Vec<u8>),
    /// `CG_DrawSiegeMessage(..., 0)`: the round-over Siege message surface.
    SiegeRoundMessage(Vec<u8>),
    /// TaystJK/jaPRO `cg_killMessage`, generated from EV_OBITUARY for the
    /// viewer's own non-suicide kills. Localisation/presentation stays app-side.
    KillMessage {
        target: String,
        /// Only available when the viewed client owns the recorded playerState.
        rank: Option<i32>,
        /// Only available when the viewed client owns the recorded playerState.
        score: Option<i32>,
        gametype: i32,
    },
    /// OpenJK `CG_Obituary` console line generated directly from EV_OBITUARY.
    /// Demos carry the event, not a separate server `print`, so this must live
    /// in cgame presentation to work identically live and during playback.
    Obituary {
        target: String,
        attacker: Option<String>,
        key: &'static str,
        /// Client numbers and means of death, for the kill feed.
        target_client: i32,
        attacker_client: Option<i32>,
        mod_: i32,
    },
    /// JKA/TaystJK playerState reward counter transition. The app chooses
    /// cg_drawRewards mode assets and owns the visual FIFO.
    Reward { kind: RewardKind, count: i32 },
    /// `scores`: OpenJK scoreboard response.
    Scores {
        team_scores: [i32; 2],
        entries: Vec<ScoreEntry>,
    },
    /// CS_PLAYERS changed after an earlier `scores` response. TaystJK draws
    /// each score row using current `cgs.clientinfo`, not the team captured
    /// when the score packet arrived. None indicates a disconnected slot.
    ScoreClientChanged {
        client: i32,
        name: Option<String>,
        team: Option<i32>,
    },
    /// `map_restart`.
    MapRestart,
    /// A client-generated StringEd message (`CG_GetStringEdString`), e.g. the
    /// CTF messages or BEGIN DUEL. `key` is `FILE_REFERENCE`.
    /// `CG_ItemPickup`'s "Picked up <item>" console line, for a bg_itemlist classname.
    ItemPickupLine { classname: String },
    StringEd {
        key: &'static str,
        /// Prefixed as `name^7 ` when set.
        player: Option<String>,
        /// Substituted for `%s` when set.
        team: Option<&'static str>,
        center: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationViewer {
    /// Ordinary OpenJK ownership: the current snapshot/playerState client.
    Snapshot,
    /// Presentation is following another client whose full playerState is not recorded.
    Client(i32),
    /// Free camera / no player owns local-only presentation.
    None,
}

/// Prediction state accepted from authoritative snapshots, independent of audio/FX queues.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PrivateDuelState {
    pub client_num: i32,
    pub duel_type: i32,
    pub message_num: i32,
    pub raw_event: i32,
    pub source_entity: i32,
    pub source: &'static str,
}

impl PrivateDuelState {
    fn accept(&mut self, client: i32, raw: i32, parm: i32, source: &'static str,
              source_entity: i32, message_num: i32) {
        if client == self.client_num && raw & !EV_EVENT_BITS == EntityEvent::EV_PRIVATE_DUEL.as_i32()
            && (0..=255).contains(&parm)
        {
            *self = Self { client_num: client, duel_type: parm, message_num, raw_event: raw,
                source_entity, source };
        }
    }

    fn observe_snapshot(&mut self, snapshot: &Snapshot, previous: Option<&Snapshot>) {
        let ps = &snapshot.player_state;
        let client = ps.field_i32("clientNum").unwrap_or(-1);
        let previous = previous.filter(|old| {
            old.player_state.field_i32("clientNum") == Some(client)
                && (old.snap_flags ^ snapshot.snap_flags) & SNAPFLAG_SERVERCOUNT == 0
        });
        if previous.is_none() {
            *self = Self { client_num: client, message_num: snapshot.message_num,
                source_entity: client, source: "reset", ..Self::default() };
        } else if previous.is_some_and(|old| old.player_state.field_i32("duelInProgress") == Some(1))
            && ps.field_i32("duelInProgress").unwrap_or(0) == 0
        {
            self.duel_type = 0;
            self.message_num = snapshot.message_num;
            self.raw_event = 0;
            self.source_entity = client;
            self.source = "duel-ended";
        }
        // Preserve the predictable route, but G_AddEvent(client, ...) actually writes
        // externalEvent, not this ring (TaystJK g_utils.c).
        let sequence = ps.field_i32("eventSequence").unwrap_or(0);
        let old_sequence = previous.map_or(0, |old| old.player_state.field_i32("eventSequence").unwrap_or(0));
        for index in old_sequence.max(sequence.saturating_sub(2)).max(0)..sequence {
            let slot = index & 1;
            self.accept(client, ps.field_i32(if slot == 0 { "events[0]" } else { "events[1]" }).unwrap_or(0),
                ps.field_i32(if slot == 0 { "eventParms[0]" } else { "eventParms[1]" }).unwrap_or(0),
                "ps-ring", client, snapshot.message_num);
        }
        let external = ps.field_i32("externalEvent").unwrap_or(0);
        let old_external = previous.map_or(0, |old| old.player_state.field_i32("externalEvent").unwrap_or(0));
        // Compare the raw ID including uniqueness bits, as CG_CheckPlayerstateEvents does.
        if external != 0 && external != old_external {
            self.accept(client, external, ps.field_i32("externalEventParm").unwrap_or(0),
                "ps-external", client, snapshot.message_num);
        }
    }
}

/// A snapshot-side G_AddEvent transition waiting for the next player-state
/// event dispatch. Prediction can consume several snapshots before rendering
/// a frame, or replay no movement command at all. Retain each transition,
/// including zeros (which reset the raw external-event uniqueness baseline).
struct PendingExternalPlayerEvent {
    player_state: PlayerState,
    server_time: i32,
}

pub struct ClientGameState {
    pub water_wetness: crate::water_wetness::WetnessTracker,
    private_duel: PrivateDuelState,
    entities: Vec<CEntity>,
    /// jaPRO `cg_entities[client].vChatTime`: until when a client's voice-chat
    /// icon shows (`EV_VOICECMD_SOUND` time + 1000).
    vchat_until: [i32; MAX_CLIENTS],
    notices: VecDeque<CgameNotice>,
    big_config: jka_protocol::commands::BigConfigString,
    configstrings: BTreeMap<u16, Vec<u8>>,
    vehicle_registration_order: Vec<String>,
    /// Effective player whose local-only HUD/audio/event feedback is being viewed.
    /// Demos may follow a client other than the one whose playerState was recorded.
    presentation_viewer: PresentationViewer,
    /// Local `cp_pluginDisable`, needed by client-only jaPRO presentation rules
    /// such as bit 3 (black-saber suppression). Server-consumed bits still
    /// travel through userinfo in `NetworkSettings`.
    plugin_disable: i32,
    combat_style_player: u32,
    queued_server_commands: VecDeque<ServerCommand>,
    executed_server_command: i32,
    current_snapshot: Option<Snapshot>,
    next_snapshot: Option<Snapshot>,
    frame_interpolation: f32,
    /// OpenJK cg.eventSequence / cg.predictableEvents. These track events
    /// already played from committed local prediction so later predicted
    /// corrections can be recognized without replaying every render frame.
    /// Unlike OpenJK's dispatch counter this holds one past the highest
    /// absolute playerState.eventSequence index stored in `predictable_events`,
    /// because `check_changed_predictable_events` compares it against absolute
    /// indices. See the note at its increment site.
    predicted_event_sequence: i32,
    predictable_events: [i32; MAX_PREDICTED_EVENTS],
    /// Highest committed-prediction eventSequence already played. This guards
    /// against duplicates across successive replays and snapshot corrections.
    /// See the predictable-event parity audit before changing this gate.
    predicted_event_high: Option<i32>,
    /// Snapshot external events are collected for the normal predicted-state
    /// transition, rather than being dispatched from CG_TransitionSnapshot.
    pending_external_player_events: VecDeque<PendingExternalPlayerEvent>,
    /// Last raw external event observed by the shared player-state dispatcher.
    /// Includes the EV_EVENT_BITS uniqueness tag and zero transitions.
    last_external_player_event: Option<(i32, i32)>,
    /// `cg_correctPredictedEvents`. Off by default, matching every JKA fork.
    correct_predicted_events: bool,
    /// Last authoritative/predicted playerState reward counters seen. This
    /// de-duplicates the same transition when both snapshot and prediction
    /// paths observe it while still making demos/follow views work.
    reward_baseline: Option<RewardBaseline>,
    presentation_events: PresentationEventQueue,
    pending_event_traces: VecDeque<EventCheckTrace>,
    pending_ghoul2_commands: VecDeque<Ghoul2ServerCommand>,
    /// TaystJK/OpenJK CG_ParseWeatherEffect payloads, with the leading `*`
    /// already stripped. Kept separate from ordinary server actions so the
    /// renderer compatibility path cannot consume Siege/UI events.
    pending_world_effect_commands: VecDeque<String>,
    /// TaystJK cg.coldBreathEffects: latched by CG_ParseWeatherEffect when
    /// server CS_EFFECTS supplies an eligible *world-effect command.
    cold_breath_effects: bool,
    pending_server_actions: VecDeque<CgameServerAction>,
    pending_audio_actions: VecDeque<CgameServerAction>,
    /// Model, sound, effect, ambient-set and player configstrings that changed
    /// since the last drain. Bounded by the configstring table.
    pending_media: std::collections::BTreeSet<u16>,
    team_info: Vec<TeamInfoEntry>,
    /// Count of parsed `tinfo` commands, so consumers can tell a fresh
    /// message with unchanged values from no message at all.
    team_info_sequence: u32,
    cosmetic_unlocks: Vec<CosmeticUnlock>,
    force_rank_change: Option<(i32, bool, i32)>,
    config_state: ConfigStringState,
}

/// Literal prefix exclusions from TaystJK CG_ParseWeatherEffect.
/// Input is the CS_EFFECTS value after removing its leading `*`.
fn breath_weather_command_enables_cold(command: &str) -> bool {
    let command = command.trim();
    !["die", "clear", "freeze", "zone", "acidrain", "spacedust", "sand",
      "outsideshake", "outsidepain"]
        .iter()
        .any(|excluded| command.get(..excluded.len()).is_some_and(|prefix| prefix.eq_ignore_ascii_case(excluded)))
}

impl Default for ClientGameState {
    fn default() -> Self {
        Self {
            water_wetness: Default::default(),
            private_duel: PrivateDuelState::default(),
            entities: vec![CEntity::default(); MAX_GENTITIES],
            vchat_until: [0; MAX_CLIENTS],
            notices: VecDeque::new(),
            big_config: jka_protocol::commands::BigConfigString::default(),
            configstrings: BTreeMap::new(),
            vehicle_registration_order: Vec::new(),
            presentation_viewer: PresentationViewer::Snapshot,
            plugin_disable: 1536,
            combat_style_player: 0,
            queued_server_commands: VecDeque::new(),
            executed_server_command: 0,
            current_snapshot: None,
            next_snapshot: None,
            frame_interpolation: 0.0,
            predicted_event_sequence: 0,
            predictable_events: [0; MAX_PREDICTED_EVENTS],
            predicted_event_high: None,
            pending_external_player_events: VecDeque::new(),
            last_external_player_event: None,
            correct_predicted_events: false,
            reward_baseline: None,
            presentation_events: PresentationEventQueue::default(),
            pending_event_traces: VecDeque::new(),
            pending_ghoul2_commands: VecDeque::new(),
            pending_world_effect_commands: VecDeque::new(),
            cold_breath_effects: false,
            pending_server_actions: VecDeque::new(),
            pending_audio_actions: VecDeque::new(),
            pending_media: std::collections::BTreeSet::new(),
            team_info: Vec::new(),
            team_info_sequence: 0,
            cosmetic_unlocks: Vec::new(),
            force_rank_change: None,
            config_state: ConfigStringState::default(),
        }
    }
}

impl ClientGameState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_plugin_disable(&mut self, bits: i32) {
        self.plugin_disable = bits;
    }

    /// Current local cp_pluginDisable bits used by TaystJK presentation.
    pub fn plugin_disable(&self) -> i32 { self.plugin_disable }

    /// `cg_correctPredictedEvents`: run the OpenJK correction gate that Raven
    /// left commented out. See `transition_predicted_player_state`.
    pub fn set_predicted_event_correction(&mut self, enabled: bool) {
        self.correct_predicted_events = enabled;
    }

    pub fn set_presentation_viewer(&mut self, viewer: PresentationViewer) {
        self.presentation_viewer = viewer;
    }

    /// Effective local/viewed client for presentation-only behavior. Live/local
    /// sessions use cg.snap->ps.clientNum; demos can explicitly follow a remote
    /// entity or have no player owner while in free camera.
    pub fn presentation_client_num(&self) -> Option<i32> {
        match self.presentation_viewer {
            PresentationViewer::Snapshot => self
                .current_snapshot
                .as_ref()
                .and_then(|snapshot| snapshot.player_state.field_i32("clientNum")),
            PresentationViewer::Client(client) => Some(client),
            PresentationViewer::None => None,
        }
    }

    /// A complete playerState exists only when the effective viewer is the
    /// playerState stored in the snapshot. Never expose the demo recorder's
    /// playerState while presentation is following a different client.
    pub fn presentation_player_state(&self) -> Option<&PlayerState> {
        let snapshot = self.current_snapshot.as_ref()?;
        let client = snapshot.player_state.field_i32("clientNum")?;
        (self.presentation_client_num() == Some(client)).then_some(&snapshot.player_state)
    }

    /// The authoritative duel used by CG_Player's snapshot-view styling.
    /// A reconstructed demo POV has no complete duelIndex; use the same
    /// recorded playerState as the model presenter rather than silently
    /// turning the event gate off when the camera changes.
    pub fn presentation_duel(&self) -> Option<(i32, i32)> {
        let ps = &self.current_snapshot.as_ref()?.player_state;
        if ps.field_i32("duelInProgress")? == 0 { return None; }
        let client = ps.field_i32("clientNum")?;
        let opponent = ps.field_i32("duelIndex")?;
        (client >= 0 && opponent >= 0 && client != opponent).then_some((client, opponent))
    }

    pub fn set_combat_style_player(&mut self, bits: u32) {
        self.combat_style_player = bits;
    }

    /// The snapshot's viewer is a detached free spectator (OpenJK: spectator team without PMF_FOLLOW).
    pub fn viewer_is_free_spectator(&self) -> bool {
        self.current_snapshot.as_ref().is_some_and(|snapshot| crate::japro_cg::is_free_spectator(&snapshot.player_state))
    }

    fn combat_viewer(&self) -> Option<crate::japro_cg::StyleViewer> {
        let ps = &self.current_snapshot.as_ref()?.player_state;
        Some(crate::japro_cg::viewer_style_from(ps, self.is_japro(), self.is_japlus(),
            self.japlus_duel_alpha().unwrap_or(0), self.plugin_disable(), self.combat_style_player))
    }

    fn combat_actor_bolt1(&self, actor: i32) -> Option<i32> {
        let cent = self.entities.get(usize::try_from(actor).ok()?)?;
        // Keep the last known dimension when the actor temporarily leaves PVS,
        // as CG_DuelCull reads cg_entities[owner].currentState.
        let state = cent.current_state.as_ref()?;
        (state.field_i32("eType") == Some(ET_PLAYER)).then(|| state.field_i32("bolt1").unwrap_or(0))
    }

    pub fn duel_hides_actor(&self, actor: i32) -> bool {
        let Some(viewer) = self.combat_viewer() else { return false; };
        self.actor_hidden_for(&viewer, actor)
    }

    fn actor_hidden_for(&self, viewer: &crate::japro_cg::StyleViewer, actor: i32) -> bool {
        if !(0..MAX_CLIENTS as i32).contains(&actor) { return false; }
        if viewer.free_spectator || actor == viewer.client_num { return false; }
        // CG_Player parity for effects attached to actors. Co-op partners are
        // explicitly exempt from race culling just as CG_DuelCull exempts them.
        if viewer.japro && viewer.racemode { return self.projectile_hidden_for(viewer, actor); }
        !crate::japro_cg::classify(viewer, actor, self.combat_actor_bolt1(actor).unwrap_or(0), false).visible
    }

    /// CG_Missile uses the *networked* s.owner only on jaPRO. Never read
    /// default owner=0 as an ownership claim on stock or JA+ missiles.
    pub fn missile_combat_owner(&self, state: &EntityState) -> Option<i32> {
        if !self.is_japro() { return None; }
        let owner = state.field_i32("owner")?;
        (0..MAX_CLIENTS as i32).contains(&owner).then_some(owner)
    }

    pub fn projectile_owner_hidden(&self, owner: i32) -> bool {
        let Some(viewer) = self.combat_viewer() else { return false; };
        self.projectile_hidden_for(&viewer, owner)
    }

    fn projectile_hidden_for(&self, viewer: &crate::japro_cg::StyleViewer, owner: i32) -> bool {
        if !viewer.japro || viewer.free_spectator || owner == viewer.client_num { return false; }
        // Local extension: CG_DuelCull admits unrelated private duelers.
        // When duelIndex is known, use the actual pair (same as CG_Player).
        if viewer.dueling && !viewer.racemode && viewer.duel_index >= 0 {
            return owner != viewer.duel_index;
        }
        let viewer_bolt1 = self.combat_actor_bolt1(viewer.client_num)
            .unwrap_or(if viewer.racemode { 2 } else if viewer.dueling { 1 } else { 0 });
        crate::japro_cg::duel_cull_projectile(viewer, viewer_bolt1, owner,
            self.combat_actor_bolt1(owner).unwrap_or(0))
    }

    pub fn duel_hides_missile(&self, entity: &PresentedEntity) -> bool {
        if entity.entity_type != ET_MISSILE { return false; }
        // TaystJK's JA+ grapple branch suppresses grapples in a private duel.
        if self.is_japlus() && entity.state.field_i32("weapon") == Some(1)
            && self.presentation_duel().is_some() { return true; }
        self.missile_combat_owner(&entity.state).is_some_and(|owner| self.projectile_owner_hidden(owner))
    }

    /// Each bit represents a client whose authored combat EFX must be retired.
    pub fn hidden_combat_owners(&self) -> u32 {
        let Some(viewer) = self.combat_viewer() else { return 0; };
        if viewer.free_spectator || (!viewer.dueling && viewer.style_player == 0) { return 0; }
        (0..MAX_CLIENTS as i32).fold(0, |mask, actor| {
            if self.actor_hidden_for(&viewer, actor) || self.projectile_hidden_for(&viewer, actor) { mask | (1u32 << actor) } else { mask }
        })
    }

    /// Semantic event ownership. Never interpret normal/map event defaults as
    /// jaPRO projectile ownership; client zero is a valid transmitted owner.
    fn combat_event_actors(&self, event: &PresentationEvent) -> (Option<i32>, Option<i32>) {
        use EntityEvent as E;
        let field = |name: &str| event.state.field_i32(name).filter(|id| (0..MAX_CLIENTS as i32).contains(id));
        let actor = Some(i32::from(event.entity_num)).filter(|id| (0..MAX_CLIENTS as i32).contains(id));
        match event.event {
            E::EV_SABER_HIT => (field("otherEntityNum2"), if event.parm != 0 { field("otherEntityNum") } else { None }),
            E::EV_SABER_BLOCK => (field("otherEntityNum2"), None),
            E::EV_PAIN | E::EV_GIB_PLAYER | E::EV_DEATH1 | E::EV_DEATH2 | E::EV_DEATH3
            | E::EV_FIRE_WEAPON | E::EV_ALT_FIRE | E::EV_VEH_FIRE
            | E::EV_SABER_ATTACK | E::EV_SABER_UNHOLSTER
            | E::EV_WEAPON_CHARGE | E::EV_WEAPON_CHARGE_ALT => (actor, None),
            E::EV_PLAYER_TELEPORT_IN | E::EV_PLAYER_TELEPORT_OUT => (field("clientNum"), None),
            E::EV_SHIELD_HIT | E::EV_GHOUL2_MARK => (field("otherEntityNum"), None),
            E::EV_FORCE_DRAINED | E::EV_CONC_ALT_IMPACT => (field("owner"), None),
            E::EV_MISSILE_HIT if !event.event_only_entity => (self.missile_combat_owner(&event.state), field("otherEntityNum")),
            E::EV_MISSILE_MISS | E::EV_MISSILE_MISS_METAL if !event.event_only_entity => (self.missile_combat_owner(&event.state), None),
            E::EV_DISRUPTOR_MAIN_SHOT | E::EV_DISRUPTOR_SNIPER_SHOT => (Some(event.parm).filter(|id| (0..MAX_CLIENTS as i32).contains(id)), None),
            _ => (None, None),
        }
    }

    pub fn combat_event_owner_mask(&self, event: &PresentationEvent) -> u32 {
        let (a,b) = self.combat_event_actors(event);
        a.into_iter().chain(b).fold(0, |mask, actor| mask | (1u32 << actor))
    }

    pub fn duel_hides_combat_event(&self, event: &PresentationEvent) -> bool {
        use EntityEvent as E;
        let (a,b) = self.combat_event_actors(event);
        if matches!(event.event, E::EV_MISSILE_HIT | E::EV_MISSILE_MISS | E::EV_MISSILE_MISS_METAL)
            && a.is_some_and(|owner| self.projectile_owner_hidden(owner)) { return true; }
        if a.into_iter().chain(b).any(|actor| self.duel_hides_actor(actor)) { return true; }
        // No wire owner exists for these temporary hitscan impacts. Keep the
        // original conservative isolated-duel behavior for these only; normal
        // wall impacts with a jaPRO owner are no longer blanket-suppressed.
        let isolated = self.combat_viewer().is_some_and(|v| v.dueling && !v.free_spectator
            && (v.japro || (v.japlus && v.japlus_duel_alpha >= 0
                && v.plugin_disable & crate::japro_cg::plugin_disable::DUEL_SEE_OTHERS == 0)
                || (!v.japlus && v.style_player & crate::japro_cg::style::HIDE_NONDUELERS != 0)));
        isolated && !self.is_japro() && matches!(event.event, E::EV_MISSILE_MISS | E::EV_MISSILE_MISS_METAL)
            && a.is_none() && b.is_none()
            || isolated && matches!(event.event, E::EV_DISRUPTOR_HIT | E::EV_DISRUPTOR_SNIPER_MISS
            | E::EV_SABER_CLASHFLARE)
            || isolated && event.event_only_entity && matches!(event.event, E::EV_MISSILE_HIT)
    }

    pub fn reset_gamestate(
        &mut self,
        configstrings: &BTreeMap<u16, Vec<u8>>,
        server_command_sequence: i32,
    ) {
        self.water_wetness.clear();
        self.private_duel = PrivateDuelState::default();
        self.entities.fill(CEntity::default());
        self.vchat_until = [0; MAX_CLIENTS];
        self.big_config = jka_protocol::commands::BigConfigString::default();
        self.configstrings.clone_from(configstrings);
        self.vehicle_registration_order.clear();
        // CG_RegisterGraphics registers the initial contiguous CS_MODELS list.
        for slot in 1..512 {
            if self.configstring(CS_MODELS + slot).is_none_or(|v| v.is_empty()) { break; }
            self.note_vehicle_registration(CS_MODELS + slot);
        }
        self.presentation_viewer = PresentationViewer::Snapshot;
        self.queued_server_commands.clear();
        self.executed_server_command = server_command_sequence;
        self.current_snapshot = None;
        self.next_snapshot = None;
        self.frame_interpolation = 0.0;
        self.predicted_event_sequence = 0;
        self.predictable_events = [0; MAX_PREDICTED_EVENTS];
        self.predicted_event_high = None;
        self.pending_external_player_events.clear();
        self.last_external_player_event = None;
        self.reward_baseline = None;
        self.presentation_events.clear();
        self.pending_event_traces.clear();
        self.pending_ghoul2_commands.clear();
        self.pending_world_effect_commands.clear();
        self.pending_server_actions.clear();
        self.pending_audio_actions.clear();
        self.pending_media.clear();
        self.team_info.clear();
        self.cosmetic_unlocks.clear();
        self.force_rank_change = None;
        self.rebuild_configstring_state();
    }

    pub fn drain_ghoul2_commands(&mut self) -> Vec<Ghoul2ServerCommand> {
        self.pending_ghoul2_commands.drain(..).collect()
    }

    /// Renderer world-effect commands produced by `CS_EFFECTS` entries whose
    /// value begins with `*`, matching TaystJK `CG_ParseWeatherEffect`.
    pub fn drain_world_effect_commands(&mut self) -> Vec<String> {
        self.pending_world_effect_commands.drain(..).collect()
    }

    pub fn drain_server_actions(&mut self) -> Vec<CgameServerAction> {
        self.pending_server_actions.drain(..).collect()
    }

    /// `nfr` (new force rank) notices as (rank, open menu, team).
    pub fn drain_new_force_ranks(&mut self) -> Vec<(i32, bool, i32)> {
        let mut ranks = Vec::new();
        self.pending_server_actions.retain(|action| match *action {
            CgameServerAction::NewForceRank { rank, open_menu, team } => {
                ranks.push((rank, open_menu, team));
                false
            }
            _ => true,
        });
        ranks
    }

    /// Drain only Siege UI/state actions. Shader remaps, force-rank changes and
    /// other server actions remain queued for their normal consumers.
    pub fn drain_siege_server_actions(&mut self) -> Vec<CgameServerAction> {
        let mut siege = Vec::new();
        let mut keep = VecDeque::with_capacity(self.pending_server_actions.len());
        while let Some(action) = self.pending_server_actions.pop_front() {
            match action {
                CgameServerAction::SiegeBriefing { .. }
                | CgameServerAction::SiegeClassSelect
                | CgameServerAction::SiegeProfile
                | CgameServerAction::SiegeExtendedData(_) => siege.push(action),
                other => keep.push_back(other),
            }
        }
        self.pending_server_actions = keep;
        siege
    }

    /// Drain only renderer shader-remap actions without consuming unrelated
    /// Siege/UI actions that still belong to their future consumers.
    pub fn drain_shader_remap_actions(&mut self) -> Vec<(ShaderRemapSource, ShaderRemap)> {
        let mut remaps = Vec::new();
        let mut keep = VecDeque::with_capacity(self.pending_server_actions.len());
        while let Some(action) = self.pending_server_actions.pop_front() {
            match action {
                CgameServerAction::ShaderRemap { remap, source } => remaps.push((source, remap)),
                other => keep.push_back(other),
            }
        }
        self.pending_server_actions = keep;
        remaps
    }

    /// Audio side effects have their own queue so unconsumed Siege/UI actions
    /// never get rescanned every frame.
    pub fn drain_audio_server_actions(&mut self) -> Vec<CgameServerAction> {
        self.pending_audio_actions.drain(..).collect()
    }

    /// Configstrings TaystJK's `CG_ConfigStringModified` would register now.
    pub fn drain_media_registrations(&mut self) -> std::collections::BTreeSet<u16> {
        std::mem::take(&mut self.pending_media)
    }

    pub fn team_info(&self) -> &[TeamInfoEntry] {
        &self.team_info
    }

    pub fn team_info_sequence(&self) -> u32 {
        self.team_info_sequence
    }

    pub fn cosmetic_unlocks(&self) -> &[CosmeticUnlock] {
        &self.cosmetic_unlocks
    }

    pub fn force_rank_change(&self) -> Option<(i32, bool, i32)> {
        self.force_rank_change
    }

    pub fn shader_remaps(&self) -> &BTreeMap<String, ShaderRemap> {
        &self.config_state.shader_remaps
    }

    pub fn shader_remaps_in_order(&self) -> &[ShaderRemap] {
        &self.config_state.shader_remap_sequence
    }

    pub fn duelists(&self) -> [i32; 3] { self.config_state.duelists }
    pub fn duelist_healths(&self) -> [i32; 3] { self.config_state.duelist_healths }
    pub fn jedi_master(&self) -> i32 { self.config_state.jedi_master }
    pub fn duel_winner(&self) -> i32 { self.config_state.duel_winner }
    pub fn flag_status(&self) -> [i32; 2] {
        [self.config_state.flag_status[0], self.config_state.flag_status[1]]
    }

    /// Bucky MVSDK's three-team CTF is a server opt-in, never a reinterpretation
    /// of TEAM_FREE on ordinary JK2 servers. See cg_servercmds.c CG_ParseServerinfo.
    pub fn jk2_ctf3_active(&self) -> bool {
        let name = self.serverinfo_value(b"gamename").unwrap_or_default();
        let name = name.trim().to_ascii_lowercase();
        (name.starts_with("< vvv >") || name.starts_with("cpt ][ mod"))
            && self.serverinfo_value(b"g_allowFreeTeam")
                .and_then(|value| value.trim().parse::<i32>().ok())
                .is_some_and(|value| value != 0)
    }

    /// Wire state: red, blue, and optional yellow/TEAM_FREE. 0=base, 1=taken,
    /// 4=dropped (the stock JK2/JKA flagStatus_t presentation value).
    pub fn jk2_ctf_flags(&self) -> [(i32, i32); 3] {
        std::array::from_fn(|i| {
            if i == 2 && !self.jk2_ctf3_active() { (-1, 0) }
            else { (self.config_state.flag_status[i], self.config_state.flag_taken_since[i]) }
        })
    }
    pub fn intermission_started(&self) -> bool { self.config_state.intermission }
    pub fn siege_state(&self) -> &[u8] { &self.config_state.siege_state }
    pub fn siege_round_state(&self, now: i32) -> siege::SiegeRoundState { siege::parse_round_state(&self.config_state.siege_state, now) }
    pub fn siege_objectives(&self) -> &[u8] { &self.config_state.siege_objectives }
    pub fn siege_objective_status(&self) -> siege::SiegeObjectiveStatus { siege::parse_objective_status(&self.config_state.siege_objectives) }
    pub fn siege_time_override(&self) -> i32 { self.config_state.siege_time_override }
    pub fn siege_win_team(&self) -> i32 { self.config_state.siege_win_team }

    pub fn push_notice(&mut self, notice: CgameNotice) {
        self.notices.push_back(notice);
    }

    pub fn drain_notices(&mut self) -> Vec<CgameNotice> {
        self.notices.drain(..).collect()
    }

    pub fn queue_server_command(&mut self, command: ServerCommand) {
        if command.sequence > self.executed_server_command {
            self.queued_server_commands.push_back(command);
        }
    }

    pub fn configstring(&self, index: u16) -> Option<&[u8]> {
        self.configstrings.get(&index).map(Vec::as_slice)
    }

    /// Client-visible configstring table, in protocol index order. This mirrors
    /// the client `gameState_t` backing TaystJK/OpenJK's `configstrings` command.
    pub fn configstrings(&self) -> &BTreeMap<u16, Vec<u8>> {
        &self.configstrings
    }

    /// Semantic configstring update used by non-wire sources such as the
    /// in-process local server. Network/demo paths still arrive through the
    /// normal `cs` server-command machinery.
    pub fn set_configstring(&mut self, index: u16, value: Vec<u8>) {
        self.configstrings.insert(index, value);
        self.configstring_modified(index);
    }

    /// Rust equivalent of TaystJK/OpenJK `CG_ConfigStringModified`: the wire
    /// table is already current when this runs, and this method performs the
    /// configstrings that have cgame side effects instead of treating every
    /// entry as passive lookup data. Asset registration is only queued here;
    /// the app loads it in the background (`drain_media_registrations`).
    fn configstring_modified(&mut self, index: u16) {
        self.note_vehicle_registration(index);
        let media = [(CS_MODELS, 512), (CS_SOUNDS, 256), (CS_EFFECTS, 64), (CS_PLAYERS, MAX_CLIENTS as u16),
            (ambient_sets::CS_AMBIENT_SET, CS_SIEGE_STATE - ambient_sets::CS_AMBIENT_SET)]
            .iter().any(|&(base, count)| (base..base + count).contains(&index));
        if (media || index == ambient_sets::CS_GLOBAL_AMBIENT_SET)
            && self.configstring(index).is_some_and(|value| !value.is_empty()) {
            self.pending_media.insert(index);
        }
        self.apply_configstring_state(index, true);
        if let Some(client) = index.checked_sub(CS_PLAYERS).filter(|&slot| usize::from(slot) < MAX_CLIENTS) {
            // An empty CS_PLAYERS slot is a disconnect, not a PVS exit.
            if self.configstring(index).is_none_or(|info| info.is_empty()) {
                self.water_wetness.reset_entity(client);
            }
            let info = self.configstring(index).filter(|info| !info.is_empty());
            let name = info.and_then(|info| info_value(info, b"n")).map(bytes_to_lossless_ascii);
            let team = info.map(|info| {
                info_value(info, b"t").and_then(parse_i32_ascii).unwrap_or(0)
            });
            self.notices.push_back(CgameNotice::ScoreClientChanged {
                client: i32::from(client), name, team,
            });
        }
    }

    /// Snapshot-ordered registration history, not a re-sort of current slots.
    pub fn vehicle_registration_order(&self) -> &[String] {
        &self.vehicle_registration_order
    }

    fn note_vehicle_registration(&mut self, index: u16) {
        if !(CS_MODELS..CS_MODELS + 512).contains(&index) { return; }
        let Some(name) = self.configstring(index).and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.strip_prefix('$')).and_then(|v| v.split('*').next())
            .filter(|v| !v.is_empty()) else { return; };
        if !self.vehicle_registration_order.iter().any(|v| v.eq_ignore_ascii_case(name)) {
            self.vehicle_registration_order.push(name.to_ascii_lowercase());
        }
    }

    fn rebuild_configstring_state(&mut self) {
        self.config_state = ConfigStringState::default();
        for index in [
            CS_CLIENT_JEDIMASTER,
            CS_CLIENT_DUELWINNER,
            CS_CLIENT_DUELISTS,
            CS_CLIENT_DUELHEALTHS,
            CS_INTERMISSION,
            CS_FLAGSTATUS,
            CS_SHADERSTATE,
            CS_SIEGE_STATE,
            CS_SIEGE_OBJECTIVES,
            CS_SIEGE_TIMEOVERRIDE,
            CS_SIEGE_WINTEAM,
        ] {
            self.apply_configstring_state(index, false);
        }
        // Tayst/OpenJK apply CS_SHADERSTATE during CGame initialization too.
        // Keep initialization otherwise side-effect-free, then enqueue only these
        // renderer actions in configstring order.
        for remap in self.config_state.shader_remap_sequence.clone() {
            self.pending_server_actions.push_back(CgameServerAction::ShaderRemap {
                remap,
                source: ShaderRemapSource::ShaderState,
            });
        }

        // R_InitWorldEffects/R_ShutdownWorldEffects brackets map changes in the
        // native renderer. Our renderer persists across map loads, so explicitly
        // reset its compatibility state, then replay the initial CS_EFFECTS table
        // in protocol order exactly as CG_RegisterEffects does.
        self.pending_world_effect_commands.push_back("die".to_owned());
        self.cold_breath_effects = false;
        for index in (CS_EFFECTS + 1)..(CS_EFFECTS + 64) {
            if let Some(command) = self.weather_effect_configstring(index) {
                self.register_cold_breath_weather(&command);
                self.pending_world_effect_commands.push_back(command);
            }
        }
    }

    fn apply_configstring_state(&mut self, index: u16, emit_actions: bool) {
        let value = self.configstring(index).unwrap_or_default().to_vec();
        let integer = parse_i32_ascii(&value).unwrap_or(0);
        match index {
            CS_MUSIC => {
                if emit_actions {
                    self.pending_audio_actions.push_back(CgameServerAction::RestartMapMusic);
                }
            }
            CS_CLIENT_JEDIMASTER => self.config_state.jedi_master = integer,
            CS_CLIENT_DUELWINNER => self.config_state.duel_winner = integer,
            CS_CLIENT_DUELISTS => self.config_state.duelists = parse_pipe_numbers::<3>(&value),
            CS_CLIENT_DUELHEALTHS => self.config_state.duelist_healths = parse_duelist_healths(&value),
            CS_INTERMISSION => self.config_state.intermission = integer != 0,
            CS_FLAGSTATUS => {
                // g_team.c transmits 0=at base, 1=taken, 2=dropped. CGame
                // remaps the compact wire digit back to flagStatus_t, where
                // FLAG_DROPPED is 4 because the one-flag states occupy 2/3.
                let decode = |byte: Option<&u8>| match byte.copied() {
                    Some(b'0') => 0,
                    Some(b'1') => 1,
                    Some(b'2') => 4,
                    _ => -1,
                };
                let next = [decode(value.first()), decode(value.get(1)), decode(value.get(2))];
                // MVSDK resets each time counter when a flag returns/drops and
                // restarts it when a new carrier takes the flag. The initial
                // gamestate can precede the first snapshot, hence timestamp 0.
                let now = self.current_snapshot.as_ref().map_or(0, |snap| snap.server_time);
                for (i, &status) in next.iter().enumerate() {
                    if status != self.config_state.flag_status[i] {
                        self.config_state.flag_taken_since[i] =
                            if status == 1 { now } else { 0 };
                    }
                }
                self.config_state.flag_status = next;
            }
            CS_SHADERSTATE => {
                self.config_state.shader_remaps.clear();
                self.config_state.shader_remap_sequence.clear();
                for remap in parse_shader_state(&value) {
                    if emit_actions {
                        self.pending_server_actions.push_back(CgameServerAction::ShaderRemap {
                            remap: remap.clone(),
                            source: ShaderRemapSource::ShaderState,
                        });
                    }
                    self.config_state.shader_remap_sequence.push(remap.clone());
                    self.config_state.shader_remaps.insert(remap.from.to_ascii_lowercase(), remap);
                }
            }
            CS_SIEGE_STATE => self.config_state.siege_state = value,
            CS_SIEGE_OBJECTIVES => self.config_state.siege_objectives = value,
            CS_SIEGE_TIMEOVERRIDE => self.config_state.siege_time_override = integer,
            CS_SIEGE_WINTEAM => self.config_state.siege_win_team = integer,
            index if (CS_EFFECTS + 1..CS_EFFECTS + 64).contains(&index) => {
                // TaystJK CG_ConfigStringModified: only strings beginning with
                // '*' are renderer world effects; normal .efx resources remain
                // lazy assets in the existing effect path.
                if emit_actions {
                    if let Some(command) = self.weather_effect_configstring(index) {
                        self.register_cold_breath_weather(&command);
                        self.pending_world_effect_commands.push_back(command);
                    }
                }
            }
            index if (CS_LIGHT_STYLES..CS_LIGHT_STYLES + MAX_LIGHT_STYLE_CONFIGSTRINGS).contains(&index) => {
                if emit_actions {
                    self.pending_server_actions.push_back(CgameServerAction::LightStyleChanged {
                        index: index - CS_LIGHT_STYLES,
                    });
                }
            }
            // Serverinfo, warmup, scores, votes, player configstrings and
            // resource configstrings are read directly from the current table
            // by their consumers. This is equivalent to TaystJK's assignment /
            // registration side effects without duplicating cache ownership.
            _ => {}
        }
    }

    pub fn cold_breath_effects(&self) -> bool {
        self.cold_breath_effects
    }

    fn register_cold_breath_weather(&mut self, command: &str) {
        // TaystJK CG_ParseWeatherEffect (cg_main.c): not a thermometer or
        // snowfall-only gate. Any command except the excluded prefixes latches
        // this true for the map (including wind, rain and fog). Clearing clouds
        // does NOT clear the flag; only CG_Init on the next map does.
        if crate::cgame::breath_weather_command_enables_cold(command) {
            self.cold_breath_effects = true;
        }
    }

    fn weather_effect_configstring(&self, index: u16) -> Option<String> {
        let value = self.configstring(index)?;
        let value = std::str::from_utf8(value).ok()?.trim();
        let command = value.strip_prefix('*')?.trim();
        (!command.is_empty()).then(|| command.to_owned())
    }

    pub fn model_qpath(&self, model_index: i32) -> Option<String> {
        // MVSDK SP_misc_shield_floor_unit registers its model as
        // "/models/items/a_shield_converter.md3". The virtual asset namespace
        // is package-relative, so discard the optional root separator before
        // passing a registered model to an asset reader. Keep the received
        // configstring unchanged for protocol/debugging purposes.
        configstring_resource(&self.configstrings, CS_MODELS, 512, model_index)
            .map(|qpath| qpath.trim_start_matches('/').to_owned())
    }

    pub fn sound_qpath(&self, sound_index: i32) -> Option<String> {
        configstring_resource(&self.configstrings, CS_SOUNDS, 256, sound_index)
    }

    pub fn effect_qpath(&self, effect_index: i32) -> Option<String> {
        configstring_resource(&self.configstrings, CS_EFFECTS, 64, effect_index)
    }

    /// OpenJK `CG_TransitionPlayerState` event portion for the local predicted
    /// player. Live callers supply the current and previous recorded-command
    /// predicted states; unsent render-frame Pmove is presentation-only and
    /// must not commit one-shot events. `predicted_event_high` guards against
    /// duplicate events across replay and presentation frames.
    pub fn transition_predicted_player_state(
        &mut self,
        ps: &PlayerState,
        ops: &PlayerState,
        server_time: i32,
    ) -> Result<(), String> {
        self.transition_player_state_events(ps, ops, server_time, false)
    }

    /// CG_TransitionSnapshot calls the very same dispatcher when prediction
    /// does not own player-state events (demo, follow, no-predict, local map).
    pub fn transition_snapshot_player_state(
        &mut self,
        ps: &PlayerState,
        ops: &PlayerState,
        server_time: i32,
    ) -> Result<(), String> {
        self.transition_player_state_events(ps, ops, server_time, true)
    }

    fn transition_player_state_events(
        &mut self,
        ps: &PlayerState,
        ops: &PlayerState,
        server_time: i32,
        snapshot_owned: bool,
    ) -> Result<(), String> {
        if ps.field_i32("clientNum") != ops.field_i32("clientNum") {
            self.pending_external_player_events.clear();
            self.last_external_player_event = None;
            // CG_TransitionPlayerState sets ops = ps when the followed client
            // changes, preventing old-player events from leaking across.
            return Ok(());
        }

        self.check_reward_notices(ps);
        self.check_playerstate_events(ps, ops, server_time, snapshot_owned)?;
        // Correction gate, `cg_correctPredictedEvents`. Every JKA lineage
        // (Raven/OpenJK, EternalJK, jaMME, jaPRO, TaystJK, and JKA single
        // player) ships the equivalent call commented out in
        // CG_PredictPlayerState; Quake 3 ran it. Off is therefore the
        // fork-parity default. On, it catches the one case the sequence
        // arithmetic above cannot see: committed prediction is re-derived from
        // the latest snapshot every frame, so a replay can change which event
        // occupies an absolute sequence index without moving the sequence
        // number. Comparing against `predictable_events` can only replace a
        // stored event, never duplicate one just dispatched, but it does mean
        // a corrected event plays a sound or effect that Raven's build never
        // played.
        if !self.correct_predicted_events {
            return Ok(());
        }
        self.check_changed_predictable_events(ps, server_time)
    }

    /// TaystJK `CG_CheckLocalSounds` reward-counter portion. Award ownership is
    /// server authoritative (`playerState.persistant[]`), so Excellent/spree
    /// timing is never guessed client-side.
    fn check_reward_notices(&mut self, ps: &PlayerState) {
        let next = RewardBaseline::from_player_state(ps);
        let Some(previous) = self.reward_baseline.replace(next) else {
            return;
        };

        // CG_TransitionPlayerState suppresses local sounds when changing the
        // followed client/team, in intermission, or while spectating. Keep the
        // baseline current but do not replay historical counters afterward.
        if next.client_num != previous.client_num
            || next.team != previous.team
            || next.team == TEAM_SPECTATOR
            || ps.field_i32("pm_type").unwrap_or(0) == PM_INTERMISSION
        {
            return;
        }

        let kinds = [
            RewardKind::Capture,
            RewardKind::Impressive,
            RewardKind::Excellent,
            RewardKind::Humiliation,
            RewardKind::Defend,
            RewardKind::Assist,
        ];
        for (index, kind) in kinds.into_iter().enumerate() {
            // Counter decreases are respawn/map/reset bookkeeping, not a new
            // award. Normal TaystJK transitions only ever increment here.
            if next.counts[index] > previous.counts[index] {
                self.notices.push_back(CgameNotice::Reward { kind, count: next.counts[index] });
            }
        }

        if next.player_events != previous.player_events {
            if (next.player_events & PLAYEREVENT_DENIEDREWARD)
                != (previous.player_events & PLAYEREVENT_DENIEDREWARD)
            {
                self.notices.push_back(CgameNotice::Reward { kind: RewardKind::Denied, count: 0 });
            } else if (next.player_events & PLAYEREVENT_GAUNTLETREWARD)
                != (previous.player_events & PLAYEREVENT_GAUNTLETREWARD)
            {
                self.notices.push_back(CgameNotice::Reward { kind: RewardKind::GauntletEvent, count: 0 });
            }
        }
    }

    /// CG_TransitionSnapshot retains `externalEvent` changes for the same
    /// `CG_CheckPlayerstateEvents` path used by normal prediction. This is
    /// necessary because multiple server snapshots may arrive between two
    /// predicted frames and their G_AddEvent values are not pmove events.
    pub fn queue_snapshot_playerstate_external_event(
        &mut self,
        ps: &PlayerState,
        ops: &PlayerState,
        server_time: i32,
        server_restarted: bool,
    ) {
        if server_restarted || ps.field_i32("clientNum") != ops.field_i32("clientNum") {
            self.pending_external_player_events.clear();
            self.last_external_player_event = None;
            return;
        }
        if ps.field_i32("externalEvent") != ops.field_i32("externalEvent") {
            self.pending_external_player_events.push_back(PendingExternalPlayerEvent {
                player_state: ps.clone(),
                server_time,
            });
        }
    }

    /// One dispatcher for authoritative and predicted player-state events.
    /// The raw uniqueness bits are included in the comparison, as in OpenJK.
    fn observe_external_player_event(
        &mut self,
        ps: &PlayerState,
        server_time: i32,
    ) -> Result<(), String> {
        let client = ps.field_i32("clientNum").unwrap_or(-1);
        let raw = ps.field_i32("externalEvent").unwrap_or(0);
        if self.last_external_player_event == Some((client, raw)) {
            return Ok(());
        }
        self.last_external_player_event = Some((client, raw));
        if raw != 0 {
            self.push_predicted_player_event(
                ps, raw, ps.field_i32("externalEventParm").unwrap_or(0), server_time,
            )?;
        }
        Ok(())
    }

    /// Deliver any authoritative transitions skipped by command replay.
    /// Also used when movement prediction returned no state this frame.
    pub fn flush_snapshot_playerstate_external_events(&mut self) -> Result<(), String> {
        while let Some(event) = self.pending_external_player_events.pop_front() {
            self.observe_external_player_event(&event.player_state, event.server_time)?;
        }
        Ok(())
    }

    /// OpenJK/TaystJK `CG_CheckPlayerstateEvents`: external events and the
    /// predictable ring are processed together. Snapshot transitions only
    /// stage missing external events; they do not independently play sounds.
    fn check_playerstate_events(
        &mut self,
        ps: &PlayerState,
        ops: &PlayerState,
        server_time: i32,
        snapshot_owned: bool,
    ) -> Result<(), String> {
        self.flush_snapshot_playerstate_external_events()?;
        let raw = ps.field_i32("externalEvent").unwrap_or(0);
        if raw != ops.field_i32("externalEvent").unwrap_or(0)
            && (raw != 0 || snapshot_owned)
        {
            // A speculative prediction's temporary zero must not re-arm a
            // voice/event already played from nextSnap. Only an authoritative
            // snapshot zero clears that baseline during live prediction.
            self.observe_external_player_event(ps, server_time)?;
        }

        let sequence = ps.field_i32("eventSequence").unwrap_or(0);
        let old_sequence = ops.field_i32("eventSequence").unwrap_or(0);
        // The provisional command can add or drop an event between frames, so
        // never replay below what was already played. A larger drop than the
        // ring holds is a real discontinuity (respawn, new map), not jitter.
        let played = match self.predicted_event_high {
            Some(high) if high <= sequence.saturating_add(MAX_PS_EVENTS) => high.max(old_sequence),
            _ => old_sequence,
        };
        self.predicted_event_high = Some(played.max(sequence));
        for index in sequence.saturating_sub(MAX_PS_EVENTS)..sequence {
            let slot = index & (MAX_PS_EVENTS - 1);
            let event = ps.field_i32(&format!("events[{slot}]")).unwrap_or(0);
            let old_event = ops.field_i32(&format!("events[{slot}]")).unwrap_or(0);
            if index >= played
                || (index < old_sequence
                    && index > old_sequence.saturating_sub(MAX_PS_EVENTS)
                    && event != old_event)
            {
                let parm = ps.field_i32(&format!("eventParms[{slot}]")).unwrap_or(0);
                self.push_predicted_player_event(ps, event, parm, server_time)?;
                self.predictable_events[index as usize & (MAX_PREDICTED_EVENTS - 1)] = event;
                // OpenJK does `cg.eventSequence++` here, which only counts
                // dispatches. Its sole consumer is
                // CG_CheckChangedPredictableEvents, which compares the count
                // against an absolute playerState.eventSequence index -- and
                // JKA gets away with the mismatch only because Raven commented
                // that call out. This port keeps the call live, so the marker
                // has to live in the same (absolute) domain as the ring index.
                self.predicted_event_sequence =
                    self.predicted_event_sequence.max(index.saturating_add(1));
            }
        }
        Ok(())
    }

    /// OpenJK `CG_CheckChangedPredictableEvents`: if the authoritative/replayed
    /// committed prediction changes one of the recent predictable events,
    /// dispatch the corrected event once and replace the ring entry.
    fn check_changed_predictable_events(
        &mut self,
        ps: &PlayerState,
        server_time: i32,
    ) -> Result<(), String> {
        let sequence = ps.field_i32("eventSequence").unwrap_or(0);
        for index in sequence.saturating_sub(MAX_PS_EVENTS)..sequence {
            if index >= self.predicted_event_sequence {
                continue;
            }
            if index <= self.predicted_event_sequence - MAX_PREDICTED_EVENTS as i32 {
                continue;
            }
            let slot = index & (MAX_PS_EVENTS - 1);
            let event = ps.field_i32(&format!("events[{slot}]")).unwrap_or(0);
            let ring = index as usize & (MAX_PREDICTED_EVENTS - 1);
            if event != self.predictable_events[ring] {
                let parm = ps.field_i32(&format!("eventParms[{slot}]")).unwrap_or(0);
                self.push_predicted_player_event(ps, event, parm, server_time)?;
                self.predictable_events[ring] = event;
            }
        }
        Ok(())
    }

    fn push_predicted_player_event(
        &mut self,
        ps: &PlayerState,
        raw_event: i32,
        parm: i32,
        server_time: i32,
    ) -> Result<(), String> {
        let event_num = raw_event & !EV_EVENT_BITS;
        if event_num == EntityEvent::EV_NONE.as_i32() {
            return Ok(());
        }
        let event = EntityEvent::try_from(event_num)
            .map_err(|unknown| format!("CG_EntityEvent: unknown event {unknown}"))?;
        let mut state = player_state_to_entity_state(ps)
            .ok_or_else(|| "CG_TransitionPlayerState: invalid predicted clientNum".to_owned())?;
        set_entity_i32(&mut state, "event", raw_event);
        set_entity_i32(&mut state, "eventParm", parm);
        let position = player_state_vec3(ps, "origin").unwrap_or([0.0; 3]);
        self.presentation_events.push(PresentationEvent {
            receive_sequence: 0,
            predicted_fire_command_time: if matches!(event, EntityEvent::EV_FIRE_WEAPON | EntityEvent::EV_ALT_FIRE) {
                ps.field_i32("commandTime")
            } else { None },
            source_entity_num: state.number,
            entity_num: state.number,
            event,
            raw_event,
            parm,
            position,
            event_only_entity: false,
            server_time,
            state,
        });
        Ok(())
    }

    /// jaPRO CG_EntityEvent `ci->team == ourTeam || isGlobalVGS(s)`: ourTeam is
    /// PERS_TEAM, but a follow-cam viewer counts as TEAM_SPECTATOR (the snapshot
    /// carries the followed player's PERS_TEAM and clientNum). Global VGS families
    /// bypass the team test. Both the chat line and the voice icon use it.
    fn voice_command_shown(&self, speaker: usize, sound: &str) -> bool {
        const PMF_FOLLOW: i32 = 4096;
        let Some(snapshot) = self.current_snapshot.as_ref() else { return false };
        let Some(speaker_team) = u16::try_from(speaker)
            .ok()
            .and_then(|speaker| CS_PLAYERS.checked_add(speaker))
            .and_then(|index| self.configstring(index))
            .and_then(|info| info_value(info, b"t"))
            .and_then(parse_i32_ascii)
        else {
            return false;
        };
        let player_state = &snapshot.player_state;
        let local_team = if player_state.field_i32("pm_flags").unwrap_or(0) & PMF_FOLLOW != 0 {
            TEAM_SPECTATOR
        } else {
            player_state.persistant[PERS_TEAM]
        };
        speaker_team == local_team || crate::vgs::is_global_vgs(sound)
    }

    /// jaPRO `vChatEnt->vChatTime = cg.time + 1000` for an audible voice command.
    fn note_voice_command(&mut self, event: &PresentationEvent) {
        if event.event != EntityEvent::EV_VOICECMD_SOUND {
            return;
        }
        let Some(speaker) = event.state.field_i32("groundEntityNum").and_then(|n| usize::try_from(n).ok()) else {
            return;
        };
        if speaker >= MAX_CLIENTS {
            return;
        }
        let Some(sound) = self.sound_qpath(event.parm) else { return };
        if self.voice_command_shown(speaker, &sound) {
            self.vchat_until[speaker] = event.server_time.saturating_add(1000);
        }
    }

    /// `cent->vChatTime` for a client; the icon shows while it is `> cg.time`.
    pub fn voice_chat_until(&self, client: i32) -> i32 {
        usize::try_from(client).ok().and_then(|client| self.vchat_until.get(client)).copied().unwrap_or(0)
    }

    /// TaystJK `EV_VOICECMD_SOUND`: the server only sends the accepted voice
    /// event.  The cgame turns that event into the teammate chat-box line; it
    /// is not a separate `chat`/`tchat` server command.
    fn vgs_chat_notice(&self, event: &PresentationEvent) -> Option<CgameNotice> {
        if event.event != EntityEvent::EV_VOICECMD_SOUND {
            return None;
        }

        let speaker = usize::try_from(event.state.field_i32("groundEntityNum")?).ok()?;
        if speaker >= MAX_CLIENTS {
            return None;
        }

        let sound = self.sound_qpath(event.parm)?;
        let description = crate::vgs::description_for_sound(&sound)?;

        if !self.voice_command_shown(speaker, &sound) {
            return None;
        }
        let speaker_info = self.configstring(CS_PLAYERS.checked_add(u16::try_from(speaker).ok()?)?)?;

        let speaker_name = info_value(speaker_info, b"n")?;
        if speaker_name.is_empty() {
            return None;
        }

        let mut text = Vec::with_capacity(speaker_name.len() + description.len() + 4);
        text.extend_from_slice(speaker_name);
        text.extend_from_slice(b"^7: ");
        text.extend_from_slice(description.as_bytes());
        Some(CgameNotice::Chat { team: true, kind: ChatKind::Voice, text, sender: i32::try_from(speaker).ok(), body_start: None })
    }

    pub fn presentation_event_count(&self) -> usize {
        self.presentation_events.events.len()
    }

    /// Current connection state, or a preview for nextSnap when prediction uses it.
    /// Previewing never commits a future event to the current snapshot's state.
    pub fn private_duel_state_for_snapshot(&self, snapshot: &Snapshot) -> PrivateDuelState {
        let mut state = self.private_duel;
        if self.current_snapshot.as_ref().is_none_or(|current| current.message_num != snapshot.message_num) {
            state.observe_snapshot(snapshot, self.current_snapshot.as_ref());
        }
        state
    }

    fn retain_private_duel_entity_event(&mut self, event: &PresentationEvent, message_num: i32) {
        self.private_duel.accept(i32::from(event.entity_num), event.raw_event, event.parm,
            if event.event_only_entity { "event-entity" } else { "entity" },
            i32::from(event.source_entity_num), message_num);
    }

    /// Pop one accepted event from the client receive queue in discovery order.
    /// Snapshot/playerstate parsing never performs presentation side effects;
    /// the caller drains this queue after state transitions are complete.
    pub fn pop_presentation_event(&mut self) -> Option<PresentationEvent> {
        let event = self.presentation_events.pop_front()?;
        self.note_voice_command(&event);
        if let Some(notice) = self.vgs_chat_notice(&event) {
            self.notices.push_back(notice);
        }
        Some(event)
    }

    /// Convenience bulk drain retained for tests/tools. The live app uses
    /// `pop_presentation_event` so no temporary Vec is allocated each frame.
    pub fn drain_presentation_events(&mut self) -> Vec<PresentationEvent> {
        let mut events = Vec::new();
        while let Some(event) = self.pop_presentation_event() {
            events.push(event);
        }
        events
    }

    pub fn drain_event_check_traces(&mut self) -> Vec<EventCheckTrace> {
        self.pending_event_traces.drain(..).collect()
    }

    /// True on a jaPRO server (`gamename`), where the jaPRO-only client rules apply.
    pub fn is_japro(&self) -> bool {
        self.configstring(CS_SERVERINFO).is_some_and(|info| {
            crate::net::mod_support::ServerMod::detect(info) == crate::net::mod_support::ServerMod::Japro
        })
    }

    pub fn is_base_enhanced(&self) -> bool {
        self.configstring(CS_SERVERINFO).is_some_and(|info| {
            crate::net::mod_support::ServerMod::detect(info) == crate::net::mod_support::ServerMod::BaseEnhanced
        })
    }

    /// TaystJK advertises cjp_client to both JA+ and jaPRO; those servers then
    /// append a 15th `deaths` integer to every scores record.
    pub fn supports_score_deaths(&self) -> bool {
        self.configstring(CS_SERVERINFO).is_some_and(|info| {
            matches!(
                crate::net::mod_support::ServerMod::detect(info),
                crate::net::mod_support::ServerMod::Japro | crate::net::mod_support::ServerMod::Japlus
            )
        })
    }

    /// TaystJK accepts RGB sabers on JA+/jaPRO and on any server explicitly
    /// advertising the RGB capability in `taystJKinfo`.
    pub fn rgb_sabers_supported(&self) -> bool {
        self.configstring(CS_SERVERINFO)
            .is_some_and(crate::net::mod_support::supports_rgb_sabers)
    }

    pub fn is_japlus(&self) -> bool {
        self.configstring(CS_SERVERINFO).is_some_and(|info| {
            crate::net::mod_support::ServerMod::detect(info) == crate::net::mod_support::ServerMod::Japlus
        })
    }

    /// TaystJK JAPLUS_SERVER_HAS: read jp_cinfo only on JA+.
    pub fn japlus_cinfo(&self) -> i32 {
        self.configstring(CS_SERVERINFO)
            .filter(|info| crate::net::mod_support::ServerMod::detect(info)
                == crate::net::mod_support::ServerMod::Japlus)
            .and_then(|info| info_value(info, b"jp_cinfo"))
            .and_then(parse_i32_ascii)
            .unwrap_or(0)
    }

    /// TaystJK jp_DuelAlpha, defaults to 0; sign controls non-opponent
    /// *visibility* during JA+ duels, not per-entity alpha.
    pub fn japlus_duel_alpha(&self) -> Option<i32> {
        self.configstring(CS_SERVERINFO)
            .filter(|info| crate::net::mod_support::ServerMod::detect(info)
                == crate::net::mod_support::ServerMod::Japlus)
            .and_then(|info| info_value(info, b"jp_duelalpha"))
            .and_then(parse_i32_ascii)
    }

    /// TaystJK `cgs.jcinfo` (jaPRO serverinfo feature mask).
    pub fn japro_cinfo(&self) -> i32 {
        self.configstring(CS_SERVERINFO)
            .filter(|_| self.is_japro())
            .and_then(|info| info_value(info, b"jcinfo"))
            .and_then(parse_i32_ascii)
            .unwrap_or(0)
    }

    /// `cgs.jcinfo2`; never accept spoofed jaPRO bits from other mods.
    pub fn japro_cinfo2(&self) -> i32 {
        self.configstring(CS_SERVERINFO)
            .filter(|_| self.is_japro())
            .and_then(|info| info_value(info, b"jcinfo2"))
            .and_then(parse_i32_ascii)
            .unwrap_or(0)
    }

    pub fn japro_weapon_features(&self) -> JaproWeaponFeatures {
        JaproWeaponFeatures::from_masks(self.japro_cinfo(), self.japro_cinfo2())
    }

    /// jaPRO `IsRacemode(&cg.predictedPlayerState)`: the viewer is in a timed race
    /// course (`STAT_RACEMODE`), where cgame skips shake, duel cues and similar.
    pub fn japro_racemode(&self) -> bool {
        const STAT_RACEMODE: usize = 11;
        self.is_japro()
            && self
                .current_snapshot()
                .is_some_and(|snapshot| snapshot.player_state.stats[STAT_RACEMODE] != 0)
    }

    /// `cgs.svfps`: `sv_fps` from serverinfo, 20 when it is absent or zero
    /// (`CG_ParseServerinfo`).
    pub fn server_fps(&self) -> i32 {
        self.configstring(CS_SERVERINFO)
            .and_then(|info| info_value(info, b"sv_fps"))
            .and_then(parse_i32_ascii)
            .filter(|fps| *fps != 0)
            .unwrap_or(20)
    }

    /// `g_synchronousClients`, a systeminfo cvar cgame mirrors (the lagometer labels it "snc").
    pub fn synchronous_clients(&self) -> bool {
        self.configstring(jka_protocol::session::CS_SYSTEMINFO)
            .and_then(|info| info_value(info, b"g_synchronousClients"))
            .and_then(parse_i32_ascii)
            .is_some_and(|value| value != 0)
    }

    pub fn gametype(&self) -> i32 {
        self.configstring(CS_SERVERINFO)
            .and_then(|info| info_value(info, b"g_gametype"))
            .and_then(parse_i32_ascii)
            .unwrap_or(0)
    }

    pub fn serverinfo_value(&self, key: &[u8]) -> Option<String> {
        self.configstring(CS_SERVERINFO)
            .and_then(|info| info_value(info, key))
            .map(bytes_to_lossless_ascii)
    }

    /// TaystJK `cgs.jediVmerc`, parsed from CS_SERVERINFO. Team presentation forcing is disabled there.
    pub fn jedi_v_merc(&self) -> bool {
        self.configstring(CS_SERVERINFO)
            .and_then(|info| info_value(info, b"g_jediVmerc"))
            .and_then(parse_i32_ascii)
            .unwrap_or(0)
            != 0
    }

    /// The `cgs.timelimit` / `fraglimit` / `levelStartTime` / `scores1` / `scores2`
    /// values `CG_ParseServerinfo` and `CG_ConfigStringModified` keep.
    pub fn match_limits(&self) -> MatchLimits {
        let info = |key: &[u8]| {
            self.configstring(CS_SERVERINFO)
                .and_then(|info| info_value(info, key))
                .and_then(parse_i32_ascii)
                .unwrap_or(0)
        };
        let cs = |index: u16| self.configstring(index).and_then(parse_i32_ascii).unwrap_or(0);
        MatchLimits {
            timelimit: info(b"timelimit"),
            fraglimit: info(b"fraglimit"),
            level_start_time: cs(CS_LEVEL_START_TIME),
            scores1: cs(CS_SCORES1),
            scores2: cs(CS_SCORES2),
        }
    }

    /// OpenJK `CS_ITEMS`: the server/game module tells cgame which item visuals
    /// are present on this level. `CG_RegisterItemVisuals` uses this bitstring
    /// during precache rather than inventing a client-side availability list.
    pub fn server_registers_item(&self, item_index: usize) -> bool {
        self.configstring(CS_ITEMS)
            .and_then(|items| items.get(item_index))
            .is_some_and(|value| *value == b'1')
    }

    /// Server-side weapon-disable rules determine what can be granted/spawned.
    /// The client should still trust snapshot/playerState weapon fields for what
    /// is actually equipped. This is exposed for OpenJK-compatible UI/precache
    /// decisions, not as a render-time visibility gate.
    pub fn weapon_disable_mask(&self) -> i32 {
        let info = match self.configstring(CS_SERVERINFO) {
            Some(info) => info,
            None => return 0,
        };
        let key: &[u8] = if matches!(self.gametype(), 3 | 4) {
            b"g_duelWeaponDisable"
        } else {
            b"g_weaponDisable"
        };
        info_value(info, key)
            .or_else(|| info_value(info, b"wdisable"))
            .and_then(parse_i32_ascii)
            .unwrap_or(0)
    }

    /// `cgs.clientinfo[client].name`: CG_NewClientInfo keeps the `n` key of the
    /// client's `CS_PLAYERS` configstring, which is all this reads.
    pub fn client_name(&self, client: usize) -> Option<String> {
        let index = CS_PLAYERS.checked_add(u16::try_from(client).ok()?)?;
        let name = info_value(self.configstring(index)?, b"n")?;
        Some(bytes_to_lossless_ascii(name))
    }

    /// TaystJK `CG_ClientList_f` uses the 32 slots in `cgs.clientinfo`,
    /// where a nonempty CS_PLAYERS configstring makes a client `infoValid`.
    /// Return the wire-backed data, not scoreboard entries (which can be stale
    /// or absent), so the command also works in demo playback.
    pub fn player_id_list(&self) -> Vec<(usize, i32, String, bool)> {
        (0..MAX_CLIENTS)
            .filter_map(|slot| {
                let index = CS_PLAYERS + slot as u16;
                let info = self.configstring(index)?;
                if info.is_empty() {
                    return None;
                }
                // Q_strncpyz(newInfo.name, ..., MAX_NETNAME): 35 bytes + NUL.
                let name = info_value(info, b"n")
                    .map(|value| bytes_to_lossless_ascii(&value[..value.len().min(35)]))
                    .unwrap_or_default();
                let team = info_value(info, b"t")
                    .map(jka_protocol::commands::atoi)
                    .unwrap_or(0);
                // CG_NewClientInfo: absent/empty `skill` => -1 (human);
                // any other atoi result is reported as a bot.
                let bot_skill = info_value(info, b"skill")
                    .filter(|skill| !skill.is_empty())
                    .map(jka_protocol::commands::atoi)
                    .unwrap_or(-1);
                Some((slot, team, name, bot_skill != -1))
            })
            .collect()
    }

    /// OpenJK `clientInfo_t.gender` source used by CG_Obituary. The protocol
    /// exposes it as the `ds` client-info key (`f`, `n`, otherwise male).
    pub fn client_gender(&self, client: usize) -> i32 {
        let Some(index) = u16::try_from(client).ok().and_then(|client| CS_PLAYERS.checked_add(client)) else {
            return 0;
        };
        match self
            .configstring(index)
            .and_then(|info| info_value(info, b"ds"))
            .and_then(|value| value.first().copied())
            .map(|byte| byte.to_ascii_lowercase())
        {
            Some(b'f') => 1,
            Some(b'n') => 2,
            _ => 0,
        }
    }

    /// Visual subset of OpenJK `CG_NewClientInfo` with `cg_forceModel == 0`. Siege model/skin
    /// overrides are applied from the same class definitions loaded by `BG_SiegeLoadClasses`.
    /// TaystJK CG_NewClientInfo: wins and losses are `w` / `l` in CS_PLAYERS.
    /// Unlike the transient `scores` command these remain valid without a
    /// scoreboard request (including for a duel between score pushes).
    pub fn client_duel_record(&self, client_num: usize) -> Option<(i32, i32)> {
        let index = u16::try_from(usize::from(CS_PLAYERS).checked_add(client_num)?).ok()?;
        let config = self.configstring(index)?;
        if config.is_empty() { return None; }
        let wins = info_value(config, b"w").and_then(parse_i32_ascii).unwrap_or(0);
        let losses = info_value(config, b"l").and_then(parse_i32_ascii).unwrap_or(0);
        Some((wins, losses))
    }

    pub fn client_info(
        &self,
        client_num: usize,
        siege_classes: &[SiegeClassVisual],
    ) -> Option<ClientInfo> {
        let index = usize::from(CS_PLAYERS).checked_add(client_num)?;
        let index = u16::try_from(index).ok()?;
        let configstring = self.configstring(index)?;
        if configstring.is_empty() {
            return None;
        }

        let name = info_value(configstring, b"n")
            .map(bytes_to_lossless_ascii)
            .unwrap_or_default();
        let team = info_value(configstring, b"t")
            .and_then(parse_i32_ascii)
            .unwrap_or(0);
        let model_value = info_value(configstring, b"model")
            .map(bytes_to_lossless_ascii)
            .unwrap_or_default();
        let (mut model_name, mut skin_name) = split_model_skin(&model_value);
        if team == 0 && self.jk2_ctf3_active() {
            // MVSDK three-team CTF uses default skins for the yellow side.
            skin_name = "default".to_owned();
        }
        let siege_class = info_value(configstring, b"siegeclass")
            .map(bytes_to_lossless_ascii)
            .unwrap_or_default();
        // OpenJK CG_NewClientInfo reads the equipped saber definition names from
        // the protocol-visible `st` / `st2` info-string keys before WP_SetSaber.
        let saber_name = info_value(configstring, b"st")
            .map(bytes_to_lossless_ascii)
            .unwrap_or_default();
        let saber2_name = info_value(configstring, b"st2")
            .map(bytes_to_lossless_ascii)
            .unwrap_or_default();
        // jaPRO relays `cp_sbRGB1/2` as c3/c4; they only apply to SABER_RGB.
        let rgb_capable = self.rgb_sabers_supported();
        let c1 = info_value(configstring, b"c1").unwrap_or(b"4");
        let c2 = info_value(configstring, b"c2").unwrap_or(b"4");
        // Detect our versioned values first, then faithfully fall back to the
        // TaystJK numeric-prefix/hat/cape convention, then saber colors only.
        let packed_cosmetics = crate::profile_wire::decode_received_cosmetics(c1);
        let body_wire = crate::profile_wire::BodyWire::decode(c2);
        let (color1_number, global_hat) = if let Some((color, _)) = packed_cosmetics {
            (color, String::new())
        } else { crate::global_cosmetics::decode_wire(c1) };
        let (color2_number, global_cape) = if let Some((color, _)) = &body_wire {
            (*color, String::new())
        } else { crate::global_cosmetics::decode_wire(c2) };
        let mut saber_color = resolve_saber_color(
            color1_number,
            info_value(configstring, b"c3").and_then(parse_i32_ascii).unwrap_or(0),
            rgb_capable,
        );
        let mut saber2_color = resolve_saber_color(
            color2_number,
            info_value(configstring, b"c4").and_then(parse_i32_ascii).unwrap_or(0),
            rgb_capable,
        );

        if self.gametype() == GT_SIEGE {
            if let Some(class) = find_siege_class_visual(siege_classes, &siege_class) {
                if !class.forced_model.is_empty() {
                    model_name.clone_from(&class.forced_model);
                }
                if !class.forced_skin.is_empty() {
                    skin_name.clone_from(&class.forced_skin);
                }
                if let Some(color) = class.forced_saber_color {
                    saber_color = color;
                }
                if let Some(color) = class.forced_saber2_color {
                    saber2_color = color;
                }
            }
        }

        Some(ClientInfo {
            client_num,
            name,
            team,
            gametype: self.gametype(),
            jedi_v_merc: self.jedi_v_merc(),
            jk2_ctf3: self.jk2_ctf3_active(),
            team_color_override: None,
            female: info_value(configstring, b"sex")
                .or_else(|| info_value(configstring, b"ds"))
                .is_some_and(|value| value.first().is_some_and(|byte| byte.eq_ignore_ascii_case(&b'f'))),
            model_name,
            skin_name,
            siege_class,
            saber_name,
            saber2_name,
            saber_color,
            saber2_color,
            plugin_disable: self.plugin_disable,
            definition_saber_colors: false,
            cosmetics: info_value(configstring, b"c5")
                .and_then(parse_i32_ascii)
                .map_or(0, |bits| bits as u32),
            global_hat,
            global_cape,
            packed_cosmetics: packed_cosmetics.map(|(_, value)| value),
            fish_sling: crate::profile_wire::decode_fish_sling(c1),
            body_wire: body_wire.map(|(_, value)| value),
            local_body: false,
        })
    }

    /// TaystJK `cent->npcClient` metadata.  Rendering must use
    /// [`Self::npc_model_request`] instead: unlike a multiplayer player, an NPC
    /// is allowed to reference a non-humanoid GLA and must not fall back to Kyle.
    pub fn npc_client_info(&self, npc: &EntityState) -> Result<ClientInfo, &'static str> {
        self.npc_model_request(npc).map(|request| request.client_info)
    }

    /// Port of TaystJK's `CG_G2AnimEntModelLoad` / `CG_HandleAppendedSkin` input
    /// contract.  The model identity comes straight from `CS_MODELS + modelindex`;
    /// it is intentionally not reconstructed as `models/players/<name>/model.glm`.
    pub fn npc_model_request(
        &self,
        npc: &EntityState,
    ) -> Result<NpcModelRequest, &'static str> {
        if field_i32(npc, "NPC_class") == CLASS_VEHICLE {
            return Err("npc-vehicle-uses-static-presenter");
        }
        let model_index = field_i32(npc, "modelindex");
        let configured = self
            .model_qpath(model_index)
            .ok_or("npc-model-configstring-missing")?;
        self.character_model_request(&configured, Some(npc))
    }

    /// The model part of [`Self::npc_model_request`] for one `CS_MODELS` value,
    /// so registration can load it before an NPC with that model appears.
    pub fn character_model_request(
        &self,
        configured: &str,
        npc: Option<&EntityState>,
    ) -> Result<NpcModelRequest, &'static str> {
        let (glm, appended_skin) = match configured.rsplit_once('*') {
            Some((glm, skin)) if !skin.is_empty() => (glm, Some(skin)),
            Some((glm, _)) => (glm, None),
            None => (configured, None),
        };
        if glm.is_empty() || !glm.to_ascii_lowercase().ends_with(".glm") {
            return Err("npc-model-configstring-not-glm");
        }
        let model_qpath = glm.replace('\\', "/");
        let directory = model_qpath
            .rsplit_once('/')
            .map(|(directory, _)| directory)
            .unwrap_or("");
        // `clientInfo_t::modelName` is still useful to shared NPC sound/saber
        // code.  For stock creature paths this yields e.g. `wampa`, but no
        // presentation decision is made from it.
        let model_name = directory
            .rsplit('/')
            .next()
            .filter(|name| !name.is_empty())
            .unwrap_or("npc")
            .to_owned();
        let skin_name = appended_skin.unwrap_or("default").to_owned();
        let skin_qpath = appended_skin.map(|skin| {
            // TaystJK CG_HandleAppendedSkin: multipart skins keep the leading
            // `|` form; ordinary skins resolve as model_<skin>.skin beside GLM.
            if skin.contains('|') {
                if directory.is_empty() {
                    format!("|{skin}")
                } else {
                    format!("{directory}/|{skin}")
                }
            } else if directory.is_empty() {
                format!("model_{skin}.skin")
            } else {
                format!("{directory}/model_{skin}.skin")
            }
        });

        let field = |name: &str| npc.map_or(0, |npc| field_i32(npc, name));
        let saber = |name: &str| -> String {
            let index = field(name);
            if index == 0 {
                return "none".to_owned();
            }
            self.model_qpath(index)
                .and_then(|name| name.strip_prefix('@').map(str::to_owned))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "none".to_owned())
        };
        let bolt_colors = field("boltToPlayer");
        Ok(NpcModelRequest {
            model_qpath,
            skin_qpath,
            client_info: ClientInfo {
                client_num: npc.map_or(MAX_CLIENTS, |npc| usize::from(npc.number)),
                name: String::new(),
                team: 0, // TEAM_FREE
                gametype: self.gametype(),
                jedi_v_merc: self.jedi_v_merc(),
                jk2_ctf3: self.jk2_ctf3_active(),
                team_color_override: None,
                female: false,
                model_name,
                skin_name,
                siege_class: String::new(),
                saber_name: saber("npcSaber1"),
                saber2_name: saber("npcSaber2"),
                saber_color: (bolt_colors & 0x07) - 1,
                saber2_color: ((bolt_colors & 0x38) >> 3) - 1,
                plugin_disable: self.plugin_disable,
                definition_saber_colors: bolt_colors == 0,
                cosmetics: 0,
                global_hat: String::new(),
                global_cape: String::new(),
                packed_cosmetics: None,
                fish_sling: Default::default(),
                body_wire: None,
                local_body: false,
            },
        })
    }

    /// OpenJK `CG_SetInitialSnapshot`, limited to the snapshot/entity responsibilities that exist
    /// in this Rust client today. Rendering/Ghoul2 side effects are deliberately not fabricated.
    pub fn set_initial_snapshot(&mut self, snapshot: &Snapshot) -> Result<(), String> {
        self.pending_external_player_events.clear();
        self.last_external_player_event = None;
        self.private_duel.observe_snapshot(snapshot, None);
        self.reward_baseline = Some(RewardBaseline::from_player_state(&snapshot.player_state));
        self.current_snapshot = Some(snapshot.clone());
        self.next_snapshot = None;
        self.execute_server_commands(snapshot.server_command_num)?;

        for entity in &snapshot.entities {
            let outcome = {
                let cent = self.entity_mut(entity.number)?;
                cent.current_state = Some(entity.clone());
                cent.next_state = None;
                cent.interpolate = false;
                cent.current_valid = true;
                reset_entity_lerp(cent, snapshot.server_time, snapshot.server_time)?;
                check_entity_event(cent, entity, snapshot.server_time)?
            };
            self.pending_event_traces.push_back(outcome.trace);
            if let Some(event) = outcome.event {
                self.retain_private_duel_entity_event(&event, snapshot.message_num);
                self.presentation_events.push(event);
            }
        }
        Ok(())
    }

    /// OpenJK `CG_SetNextSnap`: copy entity nextState and decide whether interpolation is legal.
    pub fn set_next_snapshot(&mut self, snapshot: Option<&Snapshot>) -> Result<(), String> {
        self.next_snapshot = snapshot.cloned();
        let Some(snapshot) = snapshot else {
            for cent in &mut self.entities {
                cent.next_state = None;
                cent.interpolate = false;
            }
            return Ok(());
        };

        for entity in &snapshot.entities {
            let cent = self.entity_mut(entity.number)?;
            let teleport = cent
                .current_state
                .as_ref()
                .is_some_and(|current| {
                    ((field_i32(current, "eFlags") ^ field_i32(entity, "eFlags"))
                        & EF_TELEPORT_BIT)
                        != 0
                });
            cent.next_state = Some(entity.clone());
            cent.interpolate = cent.current_valid && !teleport;
        }
        Ok(())
    }

    /// OpenJK `CG_TransitionSnapshot` + `CG_TransitionEntity` state movement.
    pub fn transition_snapshot(&mut self, render_time: i32) -> Result<(), String> {
        let next = self
            .next_snapshot
            .clone()
            .ok_or_else(|| "CG_TransitionSnapshot: NULL next snapshot".to_owned())?;
        let current = self
            .current_snapshot
            .clone()
            .ok_or_else(|| "CG_TransitionSnapshot: NULL current snapshot".to_owned())?;
        if next.server_time < current.server_time {
            return Err("CG_ProcessSnapshots: server time went backwards".to_owned());
        }

        // Reliable body-copy commands must transfer the old history before
        // snapshot-based fallback respawn detection clears the source slot.
        self.execute_server_commands(next.server_command_num)?;
        if (current.snap_flags ^ next.snap_flags) & SNAPFLAG_SERVERCOUNT != 0 {
            self.water_wetness.clear();
        }
        let previous_ps = &current.player_state;
        let next_ps = &next.player_state;
        // A spectator target change is not a respawn. Compare the same
        // authoritative playerState owner and never the interpolated camera.
        if previous_ps.field_i32("clientNum") == next_ps.field_i32("clientNum")
            && previous_ps.persistant[4] != next_ps.persistant[4] // PERS_SPAWN_COUNT
        {
            if let Some(client) = next_ps.field_i32("clientNum").and_then(|id| u16::try_from(id).ok()) {
                self.water_wetness.reset_entity(client);
            }
        }
        // Fallback for servers without the reliable restore command. The old
        // centity state survives PVS exits; an ordinary teleport is not death.
        for state in &next.entities {
            if state.field_i32("eType") == Some(ET_PLAYER)
                && state.field_i32("eFlags").is_some_and(|flags| flags & EF_DEAD == 0)
                && self.entities.get(usize::from(state.number))
                    .and_then(|cent| cent.current_state.as_ref())
                    .is_some_and(|old| old.field_i32("eType") == Some(ET_PLAYER)
                        && old.field_i32("eFlags").is_some_and(|flags| flags & EF_DEAD != 0))
            {
                self.water_wetness.reset_entity(state.number);
            }
        }
        self.check_reward_notices(&next.player_state);
        self.private_duel.observe_snapshot(&next, Some(&current));

        // OpenJK clears currentValid for every entity in the old snapshot first.
        for entity in &current.entities {
            self.entity_mut(entity.number)?.current_valid = false;
        }

        self.current_snapshot = Some(next.clone());
        self.next_snapshot = None;

        for state in &next.entities {
            let outcome = {
                let cent = self.entity_mut(state.number)?;
                let next_state = cent
                    .next_state
                    .take()
                    .unwrap_or_else(|| state.clone());
                cent.current_state = Some(next_state.clone());
                cent.current_valid = true;
                if !cent.interpolate {
                    reset_entity_lerp(cent, next.server_time, render_time)?;
                }
                cent.interpolate = false;
                cent.snapshot_time = next.server_time;
                check_entity_event(cent, &next_state, next.server_time)?
            };
            self.pending_event_traces.push_back(outcome.trace);
            if let Some(event) = outcome.event {
                self.retain_private_duel_entity_event(&event, next.message_num);
                self.presentation_events.push(event);
            }
        }
        Ok(())
    }

    /// `cg_entities[number].miscTime` (0 when never stamped).
    pub fn entity_misc_time(&self, number: u16) -> i32 {
        self.entities.get(usize::from(number)).map_or(0, |cent| cent.misc_time)
    }

    /// Current centity state for presentation-side systems such as custom
    /// player/NPC sound resolution.
    pub fn entity_state(&self, number: u16) -> Option<&EntityState> {
        self.entities
            .get(usize::from(number))
            .and_then(|cent| cent.current_state.as_ref())
    }

    pub fn current_snapshot(&self) -> Option<&Snapshot> {
        self.current_snapshot.as_ref()
    }

    /// The `ET_WATERSPOUT` of a server with jaPRO's sailing (CG_WaterspoutState) and its loop sound. On others the
    /// number is that of an event entity, which has no such dimensions.
    pub fn waterspout(&self, time: i32) -> Option<(jka_movement::SailingWaterspout, Option<String>)> {
        let read = |state: &EntityState| {
            if field_i32(state, "eType") != ET_WATERSPOUT { return None; }
            let value = |name: &str| state.field_f32(name).filter(|value| value.is_finite());
            let spout = jka_movement::SailingWaterspout {
                origin: evaluate_entity_trajectory(state, "pos", time)?,
                radius: value("origin2[0]")?, core_radius: value("origin2[1]")?, height: value("origin2[2]")?,
                tangential_speed: value("angles2[0]")?, inflow_speed: value("angles2[1]")?, lift_speed: value("angles2[2]")?,
                intensity: value("speed")?.clamp(0.0, 1.0),
                seed: field_i32(state, "time") as u32,
            };
            (spout.core_radius > 0.0 && spout.radius >= spout.core_radius && spout.height > 0.0
                && spout.origin.iter().all(|value| value.is_finite())).then_some(spout)
        };
        let (state, mut spout) = self.current_snapshot.as_ref()?.entities.iter().find_map(|state| Some((state, read(state)?)))?;
        if let Some(next) = self.next_snapshot.as_ref()
            .and_then(|next| next.entities.iter().find(|entity| entity.number == state.number)).and_then(read) {
            let part = self.frame_interpolation.clamp(0.0, 1.0);
            let blend = |from: &mut f32, to: f32| *from += (to - *from) * part;
            for axis in 0..3 { blend(&mut spout.origin[axis], next.origin[axis]); }
            blend(&mut spout.radius, next.radius);
            blend(&mut spout.core_radius, next.core_radius);
            blend(&mut spout.height, next.height);
            blend(&mut spout.tangential_speed, next.tangential_speed);
            blend(&mut spout.inflow_speed, next.inflow_speed);
            blend(&mut spout.lift_speed, next.lift_speed);
            blend(&mut spout.intensity, next.intensity);
        }
        let sound = field_i32(state, "loopSound");
        Some((spout, (sound != 0).then(|| self.sound_qpath(sound)).flatten()))
    }

    /// TaystJK `CG_AddCEntity` keys its intermission presentation gate from
    /// `cg.predictedPlayerState.pm_type`. The current snapshot is the
    /// authoritative base for that predicted state in this client.
    pub fn rendering_intermission(&self) -> bool {
        self.current_snapshot.as_ref().is_some_and(|snapshot| {
            snapshot.player_state.field_i32("pm_type").unwrap_or(0) == PM_INTERMISSION
        })
    }

    /// OpenJK `CG_AddPacketEntities` frame interpolation + `CG_CalcEntityLerpPositions`.
    #[cfg(test)]
    pub fn present_entities(&mut self, time: i32) -> Result<Vec<PresentedEntity>, String> {
        self.present_entities_at(f64::from(time))
    }

    /// High-resolution presentation variant. Snapshot transitions/events remain
    /// on integer JKA server time, while visual interpolation may sample between
    /// integer milliseconds (important when rendering demos at very high FPS).
    pub fn present_entities_at(&mut self, time_ms: f64) -> Result<Vec<PresentedEntity>, String> {
        self.present_entities_at_with_smoothing(time_ms, remote_smoothing::mode() == 1)
    }

    /// TaystJK's cg_smoothClients=1 is a CGame trajectory choice, not a
    /// buffered history resampler. Native modes apply to live and demo paths;
    /// experimental history modes use the native mode-0 base before resampling.
    pub fn present_entities_at_with_smoothing(
        &mut self, time_ms: f64, tayst_smooth_clients: bool,
    ) -> Result<Vec<PresentedEntity>, String> {
        let current = self
            .current_snapshot
            .as_ref()
            .ok_or_else(|| "CG_AddPacketEntities: no current snapshot".to_owned())?
            .clone();
        let next = self.next_snapshot.clone();

        self.frame_interpolation = match &next {
            Some(next) if next.server_time != current.server_time => {
                ((time_ms - f64::from(current.server_time))
                    / f64::from(next.server_time - current.server_time)) as f32
            }
            _ => 0.0,
        };

        let frame_interpolation = self.frame_interpolation;
        // TaystJK CG_CalcEntityLerpPositions suppresses smoothClients when
        // IsRacemode && movement style is not MV_COOP_JKA. Use the same
        // authoritative playerState stats, and never apply to other mods.
        let race_forces_interpolation = self.is_japro()
            && current.player_state.stats[crate::japro_cg::STAT_RACEMODE] != 0
            && current.player_state.stats[crate::japro_cg::STAT_MOVEMENTSTYLE]
                != crate::japro_cg::MV_COOP_JKA;
        let local_client = current.player_state.field_i32("clientNum").unwrap_or(-1);
        let local_vehicle = current.player_state.field_i32("m_iVehicleNum").unwrap_or(0);
        let adjust_movers = current.player_state.persistant[PERS_TEAM] != TEAM_SPECTATOR
            && current.player_state.field_i32("pm_flags").unwrap_or(0) & 4096 == 0;
        let mut presented = Vec::with_capacity(current.entities.len());
        for state in &current.entities {
            // The local/followed player is synthesized separately from playerState.
            if i32::from(state.number) == local_client {
                continue;
            }
            let piloted_vehicle = local_vehicle != 0
                && i32::from(state.number) == local_vehicle
                && field_i32(state, "eType") == ET_NPC
                && field_i32(state, "NPC_class") == CLASS_VEHICLE
                && field_i32(state, "owner") == local_client;
            let cent = self.entity_mut(state.number)?;
            let piloted = (local_vehicle != 0 && i32::from(state.number) == local_vehicle)
                .then(|| presented_piloted_vehicle(&current, next.as_ref(), state, time_ms)).flatten();
            let current_state = if let Some(vehicle) = piloted {
                // CG_AddPacketEntities + CG_CalcEntityLerpPositions: the pilot's
                // interpolated vps already IS this frame's vehicle pose. Do not
                // interpolate it a second time against the packet nextState.
                cent.lerp_origin = vehicle.origin;
                cent.lerp_angles = vehicle.angles;
                vehicle.state
            } else {
                calc_entity_lerp_positions(cent, time_ms, frame_interpolation,
                    current.server_time, next.as_ref().map(|s| s.server_time),
                    tayst_smooth_clients, race_forces_interpolation, piloted_vehicle,
                    || if adjust_movers { tayst_mover_delta(&current, state, time_ms) } else { [0.0; 3] })?;
                cent.current_state.clone().unwrap_or_else(|| state.clone())
            };
            let entity_type = field_i32(&current_state, "eType");
            // As in CG_AddCEntity, event-only entities have already served their transition/event
            // purpose and are not persistent scene geometry.
            if entity_type >= ET_EVENTS {
                continue;
            }
            // Match the renderer's NaN-entity rejection before downstream
            // model, effect and collision consumers see an invalid transform.
            if !cent.lerp_origin.iter().chain(&cent.lerp_angles).all(|v| v.is_finite()) {
                log::warn!("Skipping non-finite presented entity {}: origin={:?} angles={:?}",
                    current_state.number, cent.lerp_origin, cent.lerp_angles);
                continue;
            }
            presented.push(PresentedEntity {
                number: current_state.number,
                entity_type,
                origin: cent.lerp_origin,
                angles: cent.lerp_angles,
                state: current_state,
            });
        }
        Ok(presented)
    }

    /// Read-only snapshot interpolation for the independent physics benchmark.
    /// This must not update centity lerps, prediction, events or remote smoothing.
    pub fn physics_reference_entities(&self, time_ms: f64) -> Result<Vec<PresentedEntity>, String> {
        let current = self.current_snapshot.as_ref().ok_or("reference: no snapshot")?;
        let next = self.next_snapshot.as_ref();
        let fraction = next.filter(|n| n.server_time > current.server_time).map_or(0.0, |n| {
            ((time_ms - f64::from(current.server_time)) / f64::from(n.server_time - current.server_time)) as f32
        });
        let local = current.player_state.field_i32("clientNum").unwrap_or(-1);
        let mut result = Vec::new();
        let local_vehicle = current.player_state.field_i32("m_iVehicleNum").unwrap_or(0);
        for state in &current.entities {
            if i32::from(state.number) == local { continue; }
            if local_vehicle != 0 && i32::from(state.number) == local_vehicle {
                if let Some(vehicle) = presented_piloted_vehicle(current, next, state, time_ms) {
                    result.push(vehicle);
                    continue;
                }
            }
            let Some(source) = self.entities.get(usize::from(state.number)) else { continue; };
            let mut cent = source.clone();
            let reference = cent.current_state.as_ref()
                .ok_or_else(|| "reference: missing currentState".to_owned())?;
            let pos = trajectory(reference, "pos");
            if cent.interpolate && (pos.kind == TR_INTERPOLATE
                || usize::from(reference.number) < MAX_CLIENTS
                || field_i32(reference, "eType") == ET_NPC)
            {
                interpolate_entity_position(&mut cent, fraction, current.server_time,
                    next.map(|n| n.server_time).ok_or_else(|| "reference: missing next snapshot".to_owned())?, false)?;
            } else {
                cent.lerp_origin = evaluate_trajectory_at(pos, time_ms)?;
                cent.lerp_angles = evaluate_trajectory_at(trajectory(reference, "apos"), time_ms)?;
            }
            let entity_type = field_i32(state, "eType");
            if entity_type >= ET_EVENTS || !cent.lerp_origin.iter().chain(&cent.lerp_angles).all(|v| v.is_finite()) { continue; }
            result.push(PresentedEntity { number: state.number, entity_type,
                origin: cent.lerp_origin, angles: cent.lerp_angles, state: state.clone() });
        }
        result.sort_unstable_by_key(|e| e.number);
        Ok(result)
    }

    pub fn physics_reference_player_state(&self, time_ms: f64) -> Option<PlayerState> {
        Some(player_state::interpolate_player_state_at(self.current_snapshot.as_ref()?, self.next_snapshot.as_ref(), time_ms))
    }

    pub fn physics_reference_next_time(&self) -> Option<i32> {
        self.next_snapshot.as_ref().map(|s| s.server_time)
    }

    /// Test fixture adapter. Production constructs this entity from the session's
    /// cached presented_player_state, with no downstream interpolation.
    #[cfg(test)]
    pub fn present_followed_player(&self, time: i32) -> Option<PresentedEntity> {
        let ps = player_state::interpolate_player_state_at(
            self.current_snapshot.as_ref()?,
            self.next_snapshot.as_ref(),
            f64::from(time),
        );
        presented_player_state_entity(&ps)
    }

    pub fn summarize_entities(&self) -> EntityTypeSummary {
        let mut summary = EntityTypeSummary::default();
        let Some(snapshot) = self.current_snapshot.as_ref() else {
            return summary;
        };
        for entity in &snapshot.entities {
            summary.total += 1;
            match field_i32(entity, "eType") {
                ET_PLAYER => summary.players += 1,
                ET_NPC => summary.npcs += 1,
                ET_MOVER => summary.movers += 1,
                ET_MISSILE => summary.missiles += 1,
                ET_ITEM => summary.items += 1,
                e if e >= ET_EVENTS => summary.event_entities += 1,
                _ => summary.other += 1,
            }
        }
        summary
    }

    fn entity_mut(&mut self, number: u16) -> Result<&mut CEntity, String> {
        self.entities
            .get_mut(usize::from(number))
            .ok_or_else(|| format!("entity number {} outside MAX_GENTITIES", number))
    }

    fn execute_server_commands(&mut self, target_sequence: i32) -> Result<(), String> {
        while self
            .queued_server_commands
            .front()
            .is_some_and(|command| command.sequence <= target_sequence)
        {
            let command = self.queued_server_commands.pop_front().expect("front checked");
            if command.sequence <= self.executed_server_command {
                continue;
            }
            self.execute_server_command(&command)?;
            self.executed_server_command = command.sequence;
        }
        Ok(())
    }

    fn execute_server_command(&mut self, command: &ServerCommand) -> Result<(), String> {
        // CL_GetServerCommand reassembles bcs0/bcs1/bcs2 into one `cs`.
        use jka_protocol::commands::BigConfigOutcome;
        let assembled;
        let text: &[u8] = match self.big_config.feed(&command.text) {
            BigConfigOutcome::PassThrough => &command.text,
            BigConfigOutcome::Pending => return Ok(()),
            BigConfigOutcome::Complete(text) => {
                assembled = text;
                &assembled
            }
            BigConfigOutcome::Overflow => {
                return Err(format!("bcs exceeded BIG_INFO_STRING at server command #{}", command.sequence))
            }
        };
        // OpenJK routes this through CG_ServerCommand. `cs` updates must not
        // become visible until the snapshot's serverCommandSequence reaches them.
        // JKA network strings are byte strings, not UTF-8. Chat and names
        // commonly contain legacy high bytes. Only the command/index are ASCII.
        let parts = server_command_tokens(text);
        let name = parts.first().copied().unwrap_or_default();
        let arg = |index: usize| parts.get(index).copied().unwrap_or_default().to_vec();
        // CG_RemoveChatEscapeChar
        let strip_escape = |mut text: Vec<u8>| {
            text.retain(|&byte| byte != 0x19);
            text
        };
        if name.eq_ignore_ascii_case(b"print") {
            self.notices.push_back(CgameNotice::Print(arg(1)));
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"cp") {
            self.notices.push_back(CgameNotice::CenterPrint(arg(1)));
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"chat") || name.eq_ignore_ascii_case(b"tchat") {
            let team = name.eq_ignore_ascii_case(b"tchat");
            let kind = if team { ChatKind::Team } else { ChatKind::Say };
            // OpenJK G_SayTo appends the sender's client number after the text.
            let sender = parts.get(2).copied().and_then(parse_i32_ascii);
            let body_start = chat_body_start(&arg(1));
            self.notices.push_back(CgameNotice::Chat { team, kind, text: strip_escape(arg(1)), sender, body_start });
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"lchat") || name.eq_ignore_ascii_case(b"ltchat") {
            if parts.len() < 4 {
                return Ok(());
            }
            // "%s^7<%s> ^%s%s": name, location, colour, message.
            let text = [arg(1), b"^7<".to_vec(), arg(2), b"> ^".to_vec(), arg(3), arg(4)].concat();
            // The message is its own argument here; everything before it is prefix.
            let body_start = Some(strip_escape(text[..text.len() - arg(4).len()].to_vec()).len());
            let team = name.eq_ignore_ascii_case(b"ltchat");
            let sender = parts.get(5).copied().and_then(parse_i32_ascii);
            self.notices.push_back(CgameNotice::Chat { team, kind: ChatKind::Located, text: strip_escape(text), sender, body_start });
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"cps") {
            // CG_CenterPrintSE_f takes a direct StringEd key (optionally with
            // one leading @). Re-express it through the same @@@ translation
            // path already used by ordinary server text.
            let key_arg = arg(1);
            let key = key_arg.as_slice().strip_prefix(b"@").unwrap_or(key_arg.as_slice());
            self.notices.push_back(CgameNotice::CenterPrint([b"@@@".as_slice(), key].concat()));
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"tinfo") {
            // TaystJK CG_ParseTeamInfo: six integers per sorted team member.
            const FIELDS: usize = 6;
            let count = parts.get(1).copied().and_then(parse_i32_ascii).unwrap_or(0).clamp(0, MAX_CLIENTS as i32) as usize;
            let mut entries = Vec::with_capacity(count);
            for i in 0..count {
                let base = 2 + i * FIELDS;
                if parts.len() < base + FIELDS { break; }
                let number = |offset: usize| parts.get(base + offset).copied().and_then(parse_i32_ascii).unwrap_or(0);
                let client = number(0);
                if !(0..MAX_CLIENTS as i32).contains(&client) { continue; }
                entries.push(TeamInfoEntry {
                    client: client as u16,
                    location: number(1),
                    health: number(2),
                    armor: number(3),
                    weapon: number(4),
                    powerups: number(5),
                });
            }
            self.team_info = entries;
            self.team_info_sequence = self.team_info_sequence.wrapping_add(1);
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"cosmetics") {
            // jaPRO/TaystJK sends colon/newline/tab delimited quadruples in
            // argv(1): bitvalue, mapname, style, duration.
            let text = arg(1);
            let fields: Vec<&[u8]> = text
                .split(|b| matches!(*b, b':' | b'\n' | b'\t'))
                .filter(|field| !field.is_empty())
                .collect();
            self.cosmetic_unlocks.clear();
            for row in fields.chunks_exact(4).take(64) {
                self.cosmetic_unlocks.push(CosmeticUnlock {
                    bitvalue: parse_i32_ascii(row[0]).unwrap_or(0),
                    mapname: bytes_to_lossless_ascii(row[1]),
                    style: parse_i32_ascii(row[2]).unwrap_or(0),
                    duration: parse_i32_ascii(row[3]).unwrap_or(0),
                });
            }
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"scores") {
            // OpenJK CG_ParseScores / g_cmds.c DeathmatchScoreboardMessage:
            // argv(1) count, argv(2..=3) red/blue totals, then a fixed number
            // of integer fields for each client. Stock is 14; jaPRO appends a
            // 15th (deaths) for clients that send cjp_client. DinurdoJK, like
            // TaystJK, advertises that userinfo key to JA+/jaPRO. A wrong stride
            // shifts every record and scrambles the client numbers (hence names).
            const MAX_SCORE_CLIENTS: usize = 32;
            let integer = |index: usize| {
                parts.get(index).copied().and_then(parse_i32_ascii).unwrap_or(0)
            };
            let count = integer(1).clamp(0, MAX_SCORE_CLIENTS as i32) as usize;
            let team_scores = [integer(2), integer(3)];
            let score_offset = score_record_stride(self.supports_score_deaths(), count, parts.len());
            let mut entries = Vec::with_capacity(count);
            for score_index in 0..count {
                let base = 4 + score_index * score_offset;
                if parts.len() < base + SCORE_FIELDS {
                    break;
                }
                let client = integer(base).clamp(0, (MAX_SCORE_CLIENTS - 1) as i32);
                let player_info = u16::try_from(client)
                    .ok()
                    .and_then(|client| CS_PLAYERS.checked_add(client))
                    .and_then(|index| self.configstring(index));
                let name = player_info
                    .and_then(|info| info_value(info, b"n"))
                    .map(bytes_to_lossless_ascii)
                    .unwrap_or_else(|| format!("CLIENT {client}"));
                let team = player_info
                    .and_then(|info| info_value(info, b"t"))
                    .and_then(parse_i32_ascii)
                    .unwrap_or(0);
                let siege_class = player_info
                    .and_then(|info| info_value(info, b"siegeclass"))
                    .map(bytes_to_lossless_ascii)
                    .unwrap_or_default();
                entries.push(ScoreEntry {
                    client,
                    score: integer(base + 1),
                    ping: integer(base + 2),
                    time: integer(base + 3),
                    score_flags: integer(base + 4),
                    powerups: integer(base + 5),
                    accuracy: integer(base + 6),
                    impressive_count: integer(base + 7),
                    excellent_count: integer(base + 8),
                    gauntlet_count: integer(base + 9),
                    defend_count: integer(base + 10),
                    assist_count: integer(base + 11),
                    perfect: integer(base + 12),
                    captures: integer(base + 13),
                    deaths: (score_offset == SCORE_FIELDS_JAPRO).then(|| integer(base + 14)),
                    name,
                    team,
                    siege_class,
                });
            }
            self.notices.push_back(CgameNotice::Scores { team_scores, entries });
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"clientLevelShot") {
            self.pending_server_actions.push_back(CgameServerAction::ClientLevelShot);
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"loaddefered") {
            // Intentionally a no-op: DinurdoJK never defers player models; its
            // async asset workers are the equivalent of the completed load.
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"nfr") {
            // TaystJK checks for rank + menu and reads the team with CG_Argv(3),
            // which yields an empty/zero argument when older servers omit it.
            if parts.len() >= 3 {
                let rank = parts.get(1).copied().and_then(parse_i32_ascii).unwrap_or(0);
                let open_menu = parts.get(2).copied().and_then(parse_i32_ascii).unwrap_or(0) != 0;
                let team = parts.get(3).copied().and_then(parse_i32_ascii).unwrap_or(0);
                self.force_rank_change = Some((rank, open_menu, team));
                self.pending_server_actions.push_back(CgameServerAction::NewForceRank { rank, open_menu, team });
            }
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"kg2") {
            for value in parts.iter().skip(1).copied() {
                let Some(entity) = parse_i32_ascii(value) else { continue; };
                if entity < MAX_CLIENTS as i32 {
                    // CG_KillGhoul2_f refuses to destroy client Ghoul2.
                    return Ok(());
                }
                if (0..MAX_GENTITIES as i32).contains(&entity) {
                    self.water_wetness.reset_entity(entity as u16);
                    self.pending_ghoul2_commands.push_back(Ghoul2ServerCommand::KillEntity { entity: entity as u16 });
                }
            }
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"kls") {
            let entities = parts
                .iter()
                .skip(1)
                .take(2)
                .copied()
                .filter_map(parse_i32_ascii)
                .filter(|entity| (0..MAX_GENTITIES as i32).contains(entity))
                .map(|entity| entity as u16)
                .collect::<Vec<_>>();
            if !entities.is_empty() {
                self.pending_audio_actions.push_back(CgameServerAction::KillLoopSounds { entities });
            }
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"remapShader") {
            if parts.len() == 4 {
                let remap = ShaderRemap {
                    from: bytes_to_lossless_ascii(parts[1]),
                    to: bytes_to_lossless_ascii(parts[2]),
                    time_offset: bytes_to_lossless_ascii(parts[3]),
                };
                self.config_state.shader_remaps.insert(remap.from.to_ascii_lowercase(), remap.clone());
                self.pending_server_actions.push_back(CgameServerAction::ShaderRemap {
                    remap,
                    source: ShaderRemapSource::ServerCommand,
                });
            }
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"sb") {
            let team = parts.get(1).copied().and_then(parse_i32_ascii).unwrap_or(0);
            self.pending_server_actions.push_back(CgameServerAction::SiegeBriefing { team });
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"scl") {
            self.pending_server_actions.push_back(CgameServerAction::SiegeClassSelect);
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"spc") {
            self.pending_server_actions.push_back(CgameServerAction::SiegeProfile);
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"sxd") {
            let entries = parts.iter().skip(1).filter_map(|value| siege::parse_extended_data_entry(value)).collect();
            self.pending_server_actions.push_back(CgameServerAction::SiegeExtendedData(entries));
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"map_restart") {
            self.water_wetness.clear();
            self.notices.push_back(CgameNotice::MapRestart);
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"ircg") {
            // OpenJK CG_RestoreClientGhoul_f: ircg <client> <body> <weapon> <side>.
            // Keep this byte/token parser aligned with the protocol command; do
            // not reconstruct corpse equipment from snapshot guesses.
            let source_client = parts.get(1).copied().and_then(parse_i32_ascii);
            let body_entity = parts.get(2).copied().and_then(parse_i32_ascii);
            let known_weapon = parts.get(3).copied().and_then(parse_i32_ascii);
            let light_side = parts.get(4).copied().and_then(parse_i32_ascii).unwrap_or(0) != 0;
            let (Some(source_client), Some(body_entity), Some(known_weapon)) =
                (source_client, body_entity, known_weapon)
            else {
                return Ok(());
            };
            if !(0..MAX_CLIENTS as i32).contains(&source_client)
                || !(0..MAX_GENTITIES as i32).contains(&body_entity)
            {
                return Ok(());
            }
            self.water_wetness.body_queue_copy(source_client as u16, body_entity as u16);
            self.pending_ghoul2_commands.push_back(Ghoul2ServerCommand::BodyQueueCopy {
                source_client: source_client as u16,
                body_entity: body_entity as u16,
                known_weapon,
                light_side,
            });
            return Ok(());
        }
        if name.eq_ignore_ascii_case(b"rcg") {
            // Same OpenJK handler without a body-copy target. It still resets
            // clent->weapon / clent->ghoul2weapon so respawn reattaches cleanly.
            let Some(source_client) = parts.get(1).copied().and_then(parse_i32_ascii) else {
                return Ok(());
            };
            if !(0..MAX_CLIENTS as i32).contains(&source_client) {
                return Ok(());
            }
            self.water_wetness.reset_entity(source_client as u16);
            self.pending_ghoul2_commands.push_back(Ghoul2ServerCommand::RestoreClient {
                source_client: source_client as u16,
            });
            return Ok(());
        }
        if !name.eq_ignore_ascii_case(b"cs") {
            return Ok(());
        }
        let index_text = parts
            .get(1)
            .ok_or_else(|| format!("malformed cs server command #{}", command.sequence))?;
        let index = parse_i32_ascii(index_text)
            .filter(|index| (0..i32::from(jka_protocol::gamestate::MAX_CONFIGSTRINGS)).contains(index))
            .ok_or_else(|| format!("invalid cs index in server command #{}", command.sequence))? as u16;
        // CL_ConfigstringModified consumes Cmd_ArgsFrom(2): join tokens with a
        // single space while preserving every byte inside quoted arguments.
        let value = parts.get(2..).unwrap_or_default().join(&b' ');
        self.set_configstring(index, value);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchLimits {
    pub timelimit: i32,
    pub fraglimit: i32,
    pub level_start_time: i32,
    pub scores1: i32,
    pub scores2: i32,
}

fn parse_pipe_numbers<const N: usize>(value: &[u8]) -> [i32; N] {
    let mut out = [-1; N];
    for (slot, field) in out.iter_mut().zip(value.split(|byte| *byte == b'|')) {
        if let Some(number) = parse_i32_ascii(field) {
            *slot = number;
        }
    }
    out
}

fn parse_duelist_healths(value: &[u8]) -> [i32; 3] {
    let mut fields = value.split(|byte| *byte == b'|');
    let first = fields.next().and_then(parse_i32_ascii).unwrap_or(0);
    let second = fields.next().and_then(parse_i32_ascii).unwrap_or(0);
    let third = fields.next().map_or(-1, |field| {
        if field.first() == Some(&b'!') { -1 } else { parse_i32_ascii(field).unwrap_or(0) }
    });
    [first, second, third]
}

fn parse_shader_state(value: &[u8]) -> Vec<ShaderRemap> {
    // CS_SHADERSTATE is `old=new:time@old2=new2:time2@...`. Shader qpaths and
    // time offsets are protocol ASCII; preserving malformed entries by simply
    // ignoring them matches CG_ShaderStateChanged's break/continue behavior.
    value
        .split(|byte| *byte == b'@')
        .filter_map(|entry| {
            if entry.is_empty() { return None; }
            let equals = entry.iter().position(|byte| *byte == b'=')?;
            let tail = &entry[equals + 1..];
            let colon = tail.iter().position(|byte| *byte == b':')?;
            let from = bytes_to_lossless_ascii(&entry[..equals]);
            let to = bytes_to_lossless_ascii(&tail[..colon]);
            let time_offset = bytes_to_lossless_ascii(&tail[colon + 1..]);
            (!from.is_empty() && !to.is_empty()).then_some(ShaderRemap { from, to, time_offset })
        })
        .collect()
}

fn info_value<'a>(info: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let mut fields = info.split(|&byte| byte == b'\\');
    if info.first() == Some(&b'\\') {
        let _ = fields.next();
    }
    loop {
        let candidate = fields.next()?;
        let value = fields.next()?;
        if candidate.eq_ignore_ascii_case(key) {
            return Some(value);
        }
    }
}

fn configstring_resource(
    configstrings: &BTreeMap<u16, Vec<u8>>,
    base: u16,
    count: i32,
    index: i32,
) -> Option<String> {
    if index <= 0 || index >= count {
        return None;
    }
    let key = u16::try_from(i32::from(base) + index).ok()?;
    let value = configstrings.get(&key)?;
    if value.is_empty() {
        return None;
    }
    Some(bytes_to_lossless_ascii(value).replace('\\', "/"))
}

fn parse_i32_ascii(value: &[u8]) -> Option<i32> {
    std::str::from_utf8(value).ok()?.parse().ok()
}

/// jaPRO `SABER_RGB`: the blade colour comes from `cp_sbRGB1/2` (`c3/c4`).
pub const SABER_RGB: i32 = 6;
/// jaPRO/TaystJK `SABER_BLACK`.
pub const SABER_BLACK: i32 = 11;
/// Set on a resolved blade colour that carries a packed `0xBBGGRR` in its low 24
/// bits, so every blade/trail/light path can take one integer as before.
pub const SABER_CUSTOM_RGB: i32 = 1 << 24;

/// RGB of a resolved custom blade colour (`SABER_CUSTOM_RGB`), if it is one.
pub fn custom_saber_rgb(color: i32) -> Option<[u8; 3]> {
    (color & SABER_CUSTOM_RGB != 0).then(|| [(color & 255) as u8, ((color >> 8) & 255) as u8, ((color >> 16) & 255) as u8])
}

/// jaPRO ClampSaberColor + CG_NewClientInfo's rgb handling: the effective blade
/// colour for the protocol `c1`/`c2` value and its `c3`/`c4` RGB.
pub fn resolve_saber_color(color: i32, packed_rgb: i32, rgb_capable: bool) -> i32 {
    let color = color.rem_euclid(12);
    match color {
        // Flame/electric variants draw as tinted RGB blades in jaPRO too.
        SABER_RGB..=10 if rgb_capable => {
            // CG_NewClientInfo: an unset colour is 255, i.e. pure red.
            let packed = if packed_rgb & 0xFF_FFFF == 0 { 255 } else { packed_rgb & 0xFF_FFFF };
            SABER_CUSTOM_RGB | packed
        }
        // Servers without RGB support roll the extended colours back to the base six.
        SABER_RGB..=10 => color - SABER_RGB,
        _ => color,
    }
}

/// TaystJK `ClampSaberColor`: jaPRO plugin-disable bit 3 makes a black saber
/// render as orange. The server does not consume this bit; it is purely a
/// client presentation preference.
pub fn apply_plugin_saber_color(color: i32, plugin_disable: i32) -> i32 {
    if color == SABER_BLACK
        && plugin_disable & crate::japro_cg::plugin_disable::BLACK_SABERS_DISABLE != 0
    {
        1 // SABER_ORANGE
    } else {
        color
    }
}

pub use crate::cgame_shared::{is_valid_character_model, MAX_QPATH};

pub use crate::cgame_shared::validate_skin_for_team;
/// TaystJK `CG_AddSaberBlade` team-color normalization. With cg_saberTeamColors=0,
/// vanilla still rejects the opposing base color and extended/custom colors.
pub fn team_saber_color(info: &ClientInfo, color: i32, saber_team_colors: bool) -> i32 {
    if info.gametype < GT_TEAM || info.gametype == GT_SIEGE || info.jedi_v_merc {
        return color;
    }
    match info.team {
        0 if info.jk2_ctf3 => SABER_YELLOW,
        TEAM_RED if saber_team_colors || color == SABER_BLUE || color > SABER_PURPLE => SABER_RED,
        TEAM_BLUE if saber_team_colors || color == SABER_RED || color > SABER_PURPLE => SABER_BLUE,
        _ => color,
    }
}

/// Integer fields every `scores` record carries (stock OpenJK layout).
const SCORE_FIELDS: usize = 14;
/// jaPRO's extended record adds a trailing deaths field.
const SCORE_FIELDS_JAPRO: usize = 15;

/// Per-client stride of a `scores` command (`token_count` includes the command
/// name). The mod decides it, as in jaPRO's CG_ParseScores. When the token
/// count exactly fits only the other layout - e.g. a mod that sends the extended
/// record to a client it did not detect as jaPRO - trust the wire instead.
fn score_record_stride(extended_deaths: bool, count: usize, token_count: usize) -> usize {
    let (preferred, other) = if extended_deaths {
        (SCORE_FIELDS_JAPRO, SCORE_FIELDS)
    } else {
        (SCORE_FIELDS, SCORE_FIELDS_JAPRO)
    };
    let body = token_count.saturating_sub(4);
    if count == 0 || body == count * preferred || body != count * other {
        preferred
    } else {
        other
    }
}

/// Where the message body of a `chat`/`tchat` line starts, as a byte offset
/// into the line after CG_RemoveChatEscapeChar. G_Say ends the sender prefix
/// with the escape char `\x19` and ": " (`name^7\x19: ^2text`), which players
/// cannot type, so its first occurrence is the boundary. The colour code that
/// follows belongs to the prefix.
fn chat_body_start(raw: &[u8]) -> Option<usize> {
    let separator = raw.windows(3).position(|window| window == b"\x19: ")? + 3;
    let mut start = separator - raw[..separator].iter().filter(|&&byte| byte == 0x19).count();
    let stripped: Vec<u8> = raw.iter().copied().filter(|&byte| byte != 0x19).collect();
    if stripped.get(start) == Some(&b'^') && stripped.get(start + 1).is_some_and(|&byte| byte != b'^') {
        start += 2;
    }
    Some(start.min(stripped.len()))
}

pub fn bytes_to_lossless_ascii(value: &[u8]) -> String {
    value.iter().map(|&byte| byte as char).collect()
}

pub use crate::cgame_shared::text_to_jka_bytes;
/// Unicode characters Windows produces for the old no-leading-zero ALT codes.
/// JKA itself is byte-indexed, so map those semantic CP437 characters back to
/// the exact 0x80..0xFF byte the original client would have queued. This is
/// deliberately only for *typed/pasted input*; strings decoded from the JKA
/// protocol already use U+00xx as a lossless raw-byte container.
const CP437_HIGH_UNICODE: [u32; 128] = [
    0x00C7, 0x00FC, 0x00E9, 0x00E2, 0x00E4, 0x00E0, 0x00E5, 0x00E7, 0x00EA, 0x00EB, 0x00E8, 0x00EF, 0x00EE, 0x00EC, 0x00C4, 0x00C5,
    0x00C9, 0x00E6, 0x00C6, 0x00F4, 0x00F6, 0x00F2, 0x00FB, 0x00F9, 0x00FF, 0x00D6, 0x00DC, 0x00A2, 0x00A3, 0x00A5, 0x20A7, 0x0192,
    0x00E1, 0x00ED, 0x00F3, 0x00FA, 0x00F1, 0x00D1, 0x00AA, 0x00BA, 0x00BF, 0x2310, 0x00AC, 0x00BD, 0x00BC, 0x00A1, 0x00AB, 0x00BB,
    0x2591, 0x2592, 0x2593, 0x2502, 0x2524, 0x2561, 0x2562, 0x2556, 0x2555, 0x2563, 0x2551, 0x2557, 0x255D, 0x255C, 0x255B, 0x2510,
    0x2514, 0x2534, 0x252C, 0x251C, 0x2500, 0x253C, 0x255E, 0x255F, 0x255A, 0x2554, 0x2569, 0x2566, 0x2560, 0x2550, 0x256C, 0x2567,
    0x2568, 0x2564, 0x2565, 0x2559, 0x2558, 0x2552, 0x2553, 0x256B, 0x256A, 0x2518, 0x250C, 0x2588, 0x2584, 0x258C, 0x2590, 0x2580,
    0x03B1, 0x00DF, 0x0393, 0x03C0, 0x03A3, 0x03C3, 0x00B5, 0x03C4, 0x03A6, 0x0398, 0x03A9, 0x03B4, 0x221E, 0x03C6, 0x03B5, 0x2229,
    0x2261, 0x00B1, 0x2265, 0x2264, 0x2320, 0x2321, 0x00F7, 0x2248, 0x00B0, 0x2219, 0x00B7, 0x221A, 0x207F, 0x00B2, 0x25A0, 0x00A0,
];

pub fn unicode_input_char_to_jka_char(ch: char) -> char {
    let code = ch as u32;
    if code < 0x80 {
        return ch;
    }
    if let Some(index) = CP437_HIGH_UNICODE.iter().position(|&candidate| candidate == code) {
        return char::from(0x80u8 + index as u8);
    }
    // Leading-zero Windows ALT codes and Latin-1 paste paths can already carry
    // the desired raw 8-bit value. Preserve those when CP437 has no match.
    u8::try_from(code).map(char::from).unwrap_or(ch)
}

/// Count the actual bytes if text is sent as an old JKA byte where possible,
/// and UTF-8 only for characters outside the legacy glyph range.
pub fn unicode_input_wire_len(text: &str) -> usize {
    text.chars().map(|ch| if ch as u32 <= 0xff { 1 } else { ch.len_utf8() }).sum()
}

/// A Unicode-aware byte stream is appropriate only for chat commands, not
/// userinfo, configstrings or arbitrary engine commands.
pub fn unicode_chat_wire_bytes(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        if let Ok(byte) = u8::try_from(ch as u32) {
            out.push(byte);
        } else {
            let mut utf8 = [0u8; 4];
            out.extend_from_slice(ch.encode_utf8(&mut utf8).as_bytes());
        }
    }
    out
}

/// Decode only the message body; sender names retain their stock byte glyphs.
/// Offsets refer to characters in the original lossless wire text. Records,
/// translation input, logs and demo indexing keep that original text.
pub fn received_chat_for_display(value: &str, body_start: Option<usize>) -> String {
    let start = body_start.and_then(|start| value.char_indices().nth(start).map(|(at, _)| at))
        .unwrap_or_else(|| if body_start.is_some() { value.len() } else { 0 });
    let (prefix, body) = value.split_at(start);
    // Translated/censored text may already be genuine Unicode.
    if body.chars().any(|ch| ch as u32 > 0xff) { return value.to_owned(); }
    let bytes = text_to_jka_bytes(body);
    if let Ok(utf8) = std::str::from_utf8(&bytes) { return format!("{prefix}{utf8}"); }
    // The chat wire can mix legacy bytes (including TaystJK's 0xB0 percent
    // substitution) with UTF-8. Preserve invalid bytes individually when
    // valid UTF-8 spans contain wide glyphs; never insert U+FFFD.
    let mut mixed = String::with_capacity(body.len());
    let mut rest = bytes.as_slice();
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(valid) => { mixed.push_str(valid); break; }
            Err(error) => {
                let valid = error.valid_up_to();
                mixed.push_str(std::str::from_utf8(&rest[..valid]).expect("validated UTF-8 prefix"));
                let end = valid + error.error_len().unwrap_or(rest.len() - valid);
                mixed.extend(rest[valid..end].iter().copied().map(char::from));
                rest = &rest[end..];
            }
        }
    }
    if mixed.chars().any(|ch| ch as u32 > 0xff) {
        return format!("{prefix}{mixed}");
    }
    let decoded = crate::chat_translation::text::decode(
        &bytes, crate::chat_translation::text::Codepage::Auto,
    );
    if decoded.chars().filter(|ch| ('\u{0400}'..='\u{052f}').contains(ch)).count() >= 2 {
        format!("{prefix}{decoded}")
    } else {
        value.to_owned()
    }
}

pub fn unicode_input_to_jka_text(value: &str) -> String {
    value.chars().map(unicode_input_char_to_jka_char).collect()
}

fn split_model_skin(value: &str) -> (String, String) {
    if let Some((model, skin)) = value.split_once('/') {
        (model.to_owned(), skin.to_owned())
    } else {
        (value.to_owned(), "default".to_owned())
    }
}


/// DinurdoJK compact forced-player-model setting. This deliberately compresses
/// TaystJK's cg_forceModel/cg_forceAllyModel/cg_forceEnemyModel UX into one cvar:
/// `0` = off, `model[/skin]` = force every *other* player to one model,
/// `allyModel,enemyModel` = use separate same-team/enemy models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForcedPlayerModels {
    pub ally: String,
    pub enemy: String,
    /// Preserve whether the user selected the explicit ally/enemy form even
    /// when both sides currently happen to name the same model.
    pub split: bool,
}

impl ForcedPlayerModels {
    pub fn parse(value: &str) -> Result<Option<Self>, String> {
        let value = value.trim();
        if value.is_empty() || value == "0" {
            return Ok(None);
        }
        if value.chars().any(|ch| ch == '\\' || ch == '\n' || ch == '\r' || ch == '"') {
            return Err("cg_forceModel: model names may not contain quotes, backslashes, or newlines".to_owned());
        }
        let mut parts = value.split(',').map(str::trim);
        let first = parts.next().unwrap_or_default();
        let second = parts.next();
        if parts.next().is_some() {
            return Err("cg_forceModel: expected 0, model[/skin], or allyModel,enemyModel".to_owned());
        }
        if first.is_empty() || second.is_some_and(str::is_empty) {
            return Err("cg_forceModel: forced model names may not be empty".to_owned());
        }
        for spec in [Some(first), second].into_iter().flatten() {
            let (model, skin) = spec.split_once('/').unwrap_or((spec, "default"));
            if model.trim().is_empty() || skin.trim().is_empty() || skin.contains('/') {
                return Err("cg_forceModel: expected model or model/skin on each side".to_owned());
            }
        }
        Ok(Some(match second {
            Some(enemy) => Self {
                ally: first.to_owned(),
                enemy: enemy.to_owned(),
                split: true,
            },
            None => Self {
                ally: first.to_owned(),
                enemy: first.to_owned(),
                split: false,
            },
        }))
    }

    pub fn serialize(&self) -> String {
        if self.split {
            format!("{},{}", self.ally, self.enemy)
        } else {
            self.ally.clone()
        }
    }

    /// Apply TaystJK-style ally/enemy model forcing at the client-presentation
    /// layer without mutating the protocol CS_PLAYERS identity. The local/viewed
    /// player keeps their own model; in non-team modes every other player is an
    /// enemy. In team modes, TEAM_RED/TEAM_BLUE equality determines allies.
    pub fn apply_to(&self, info: &mut ClientInfo, viewer: Option<&ClientInfo>) {
        if viewer.is_some_and(|viewer| viewer.client_num == info.client_num) {
            return;
        }
        let ally = viewer.is_some_and(|viewer| {
            info.gametype >= 6
                && matches!(viewer.team, 1 | 2)
                && viewer.team == info.team
        });
        let forced = if ally { &self.ally } else { &self.enemy };
        let (model_name, skin_name) = if let Some((model, skin)) = forced.split_once('/') {
            (model.trim().to_owned(), skin.trim().to_owned())
        } else {
            // TaystJK keeps the target's team skin when cg_forceModel is active,
            // then the ally/enemy override replaces only modelName. Preserve that
            // useful behavior in team games; the compact arbitrary-model form uses
            // default outside team modes because it has no separate base model skin.
            let skin = if info.gametype >= 6 {
                info.skin_name.clone()
            } else {
                "default".to_owned()
            };
            (forced.trim().to_owned(), skin)
        };
        info.model_name = model_name;
        info.skin_name = skin_name;
    }
}

/// Bounded byte-oriented Cmd_TokenizeString2 semantics, including comments
/// and quoted strings. Like OpenJK, backslash does not escape a quote.
fn server_command_tokens(mut text: &[u8]) -> Vec<&[u8]> {
    text = &text[..text.iter().position(|&byte| byte == 0).unwrap_or(text.len())];
    let mut tokens = Vec::new();
    while !text.is_empty() && tokens.len() < 1024 {
        let whitespace = text.iter().take_while(|&&byte| byte <= b' ').count();
        text = &text[whitespace..];
        if text.is_empty() || text.starts_with(b"//") { break; }
        if text.starts_with(b"/*") {
            let Some(end) = text.windows(2).position(|pair| pair == b"*/") else { break; };
            text = &text[end + 2..];
            continue;
        }
        if text[0] == b'"' {
            text = &text[1..];
            let end = text.iter().position(|&byte| byte == b'"').unwrap_or(text.len());
            tokens.push(&text[..end]);
            text = &text[(end + 1).min(text.len())..];
        } else {
            let end = (0..text.len()).find(|&index| {
                text[index] <= b' ' || text[index] == b'"'
                    || text[index..].starts_with(b"//") || text[index..].starts_with(b"/*")
            }).unwrap_or(text.len());
            tokens.push(&text[..end]);
            text = &text[end..];
        }
    }
    tokens
}

fn reset_entity_lerp(
    cent: &mut CEntity,
    server_time: i32,
    render_time: i32,
) -> Result<(), String> {
    // OpenJK CG_ResetEntity allows an old entity slot to fire the same event
    // again after its EVENT_VALID_MSEC window has expired.
    if cent.snapshot_time < render_time.saturating_sub(EVENT_VALID_MSEC) {
        cent.previous_event = 0;
    }
    let state = cent
        .current_state
        .as_ref()
        .ok_or_else(|| "CG_ResetEntity without currentState".to_owned())?;
    cent.lerp_origin = entity_vec3(state, "origin").unwrap_or_else(|| trajectory(state, "pos").base);
    cent.lerp_angles = entity_vec3(state, "angles").unwrap_or_else(|| trajectory(state, "apos").base);
    cent.snapshot_time = server_time;
    Ok(())
}

fn check_entity_event(
    cent: &mut CEntity,
    state: &EntityState,
    server_time: i32,
) -> Result<EventCheckOutcome, String> {
    let entity_type = field_i32(state, "eType");
    let previous_event = cent.previous_event;
    let event_only_entity = entity_type > ET_EVENTS;
    let raw_event = if event_only_entity {
        entity_type - ET_EVENTS
    } else {
        field_i32(state, "event")
    };
    let event = raw_event & !EV_EVENT_BITS;
    let entity_num = if event_only_entity && (field_i32(state, "eFlags") & EF_PLAYER_EVENT) != 0 {
        u16::try_from(field_i32(state, "otherEntityNum")).unwrap_or(state.number)
    } else {
        state.number
    };

    let trace = |disposition| EventCheckTrace {
        source_entity_num: state.number,
        entity_num,
        entity_type,
        server_time,
        raw_event,
        event,
        previous_event,
        event_only_entity,
        disposition,
    };

    if event_only_entity {
        // OpenJK event-only entities fire exactly once for that centity slot.
        if cent.previous_event != 0 {
            return Ok(EventCheckOutcome {
                event: None,
                trace: trace(EventCheckDisposition::Duplicate),
            });
        }
        cent.previous_event = 1;
    } else {
        if raw_event == 0 && cent.previous_event == 0 {
            return Ok(EventCheckOutcome {
                event: None,
                trace: trace(EventCheckDisposition::NoEvent),
            });
        }
        if raw_event == cent.previous_event {
            return Ok(EventCheckOutcome {
                event: None,
                trace: trace(EventCheckDisposition::Duplicate),
            });
        }
        cent.previous_event = raw_event;
    }

    if event == EntityEvent::EV_NONE.as_i32() {
        return Ok(EventCheckOutcome {
            event: None,
            trace: trace(EventCheckDisposition::Zero),
        });
    }
    let event = EntityEvent::try_from(event)
        .map_err(|unknown| format!("CG_EntityEvent: unknown event {unknown}"))?;
    // CG_EntityEvent EV_ITEM_RESPAWN: `cent->miscTime = cg.time`.
    if event == EntityEvent::EV_ITEM_RESPAWN && !event_only_entity {
        cent.misc_time = server_time;
    }
    let position = evaluate_trajectory(trajectory(state, "pos"), server_time)?;
    Ok(EventCheckOutcome {
        event: Some(PresentationEvent {
            receive_sequence: 0,
            predicted_fire_command_time: None,
            source_entity_num: state.number,
            entity_num,
            event,
            raw_event,
            parm: field_i32(state, "eventParm"),
            position,
            event_only_entity,
            server_time,
            state: state.clone(),
        }),
        trace: trace(EventCheckDisposition::Accepted),
    })
}

/// Port of CG_AdjustPositionForMover's positional delta for the TaystJK
/// trajectory fallback. No per-frame heap, no edits to gameplay snapshots.
fn tayst_mover_delta(snapshot: &Snapshot, entity: &EntityState, time_ms: f64) -> [f32; 3] {
    let ground = field_i32(entity, "groundEntityNum");
    if ground <= 0 || ground >= (MAX_GENTITIES as i32 - 2) { return [0.0; 3]; }
    let Some(mover) = snapshot.entities.iter().find(|entity|
        i32::from(entity.number) == ground && field_i32(entity, "eType") == ET_MOVER)
    else { return [0.0; 3]; };
    let movement = trajectory(mover, "pos");
    match (evaluate_trajectory_at(movement, f64::from(snapshot.server_time)),
        evaluate_trajectory_at(movement, time_ms)) {
        (Ok(before), Ok(after)) => std::array::from_fn(|axis| after[axis] - before[axis]),
        _ => [0.0; 3],
    }
}

fn calc_entity_lerp_positions(
    cent: &mut CEntity,
    time_ms: f64,
    frame_interpolation: f32,
    current_server_time: i32,
    next_server_time: Option<i32>,
    tayst_smooth_clients: bool,
    race_forces_interpolation: bool,
    piloted_vehicle: bool,
    mover_offset: impl FnOnce() -> [f32; 3],
) -> Result<(), String> {
    let current = cent
        .current_state
        .as_ref()
        .ok_or_else(|| "CG_CalcEntityLerpPositions without currentState".to_owned())?;
    let mut current_pos = trajectory(current, "pos");
    let current_apos = trajectory(current, "apos");
    let client_slot = usize::from(current.number) < MAX_CLIENTS;
    let is_vehicle_npc = field_i32(current, "eType") == ET_NPC
        && field_i32(current, "NPC_class") == CLASS_VEHICLE;

    // TaystJK CG_CalcEntityLerpPositions (active implementation): override
    // position types only for client slots, not ordinary NPCs. Do not mutate
    // the network state or angle trajectories. This also holds the raw base
    // when the next snapshot is absent or interpolation was disabled.
    let force_interpolate = client_slot && (!tayst_smooth_clients || race_forces_interpolation);
    if force_interpolate {
        current_pos.kind = TR_INTERPOLATE;
    }

    // The locally piloted vehicle bypasses snapshot interpolation and mover
    // compensation. The current presentation path precedes local prediction;
    // evaluate the available current trajectory rather than invent a pose.
    if piloted_vehicle && is_vehicle_npc {
        cent.lerp_origin = evaluate_trajectory_at(current_pos, time_ms)?;
        cent.lerp_angles = evaluate_trajectory_at(current_apos, time_ms)?;
        return Ok(());
    }

    if cent.interpolate && (current_pos.kind == TR_INTERPOLATE
        || (current_pos.kind == TR_LINEAR_STOP && client_slot)
        || is_vehicle_npc)
    {
        interpolate_entity_position(
            cent,
            frame_interpolation,
            current_server_time,
            next_server_time.ok_or_else(|| "interpolating entity without next snapshot".to_owned())?,
            force_interpolate,
        )?;
        return Ok(());
    }

    cent.lerp_origin = evaluate_trajectory_at(current_pos, time_ms)?;
    cent.lerp_angles = evaluate_trajectory_at(current_apos, time_ms)?;
    // TaystJK applies mover translation only on the trajectory fallback,
    // for non-POV entities of any type, independent of smoothClients.
    let offset = mover_offset();
    for axis in 0..3 { cent.lerp_origin[axis] += offset[axis]; }
    Ok(())
}

fn interpolate_entity_position(
    cent: &mut CEntity,
    fraction: f32,
    current_server_time: i32,
    next_server_time: i32,
    force_interpolate: bool,
) -> Result<(), String> {
    let current = cent
        .current_state
        .as_ref()
        .ok_or_else(|| "CG_InterpolateEntityPosition without currentState".to_owned())?;
    let next = cent
        .next_state
        .as_ref()
        .ok_or_else(|| "CG_InterpolateEntityPosition without nextState".to_owned())?;
    let mut current_pos = trajectory(current, "pos");
    let mut next_pos = trajectory(next, "pos");
    if force_interpolate {
        current_pos.kind = TR_INTERPOLATE;
        next_pos.kind = TR_INTERPOLATE;
    }
    let current_origin = evaluate_trajectory(current_pos, current_server_time)?;
    let next_origin = evaluate_trajectory(next_pos, next_server_time)?;
    let current_angles = evaluate_trajectory(trajectory(current, "apos"), current_server_time)?;
    let next_angles = evaluate_trajectory(trajectory(next, "apos"), next_server_time)?;
    for axis in 0..3 {
        cent.lerp_origin[axis] = current_origin[axis] + fraction * (next_origin[axis] - current_origin[axis]);
        cent.lerp_angles[axis] = lerp_angle(current_angles[axis], next_angles[axis], fraction);
    }
    Ok(())
}

/// A `trajectory_t`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Trajectory {
    pub kind: i32,
    pub time: i32,
    pub duration: i32,
    pub base: [f32; 3],
    pub delta: [f32; 3],
}

impl Trajectory {
    /// BG_EvaluateTrajectory; a trajectory OpenJK would `Com_Error` on stays at its base.
    pub fn evaluate(self, at_time: i32) -> [f32; 3] {
        evaluate_trajectory(self, at_time).unwrap_or(self.base)
    }

    /// The `pos` or `apos` trajectory of an entity state.
    pub fn of(entity: &EntityState, prefix: &str) -> Self {
        trajectory(entity, prefix)
    }
}

fn trajectory(entity: &EntityState, prefix: &str) -> Trajectory {
    Trajectory {
        kind: field_i32(entity, &format!("{prefix}.trType")),
        time: field_i32(entity, &format!("{prefix}.trTime")),
        duration: field_i32(entity, &format!("{prefix}.trDuration")),
        base: entity_vec3(entity, &format!("{prefix}.trBase")).unwrap_or([0.0; 3]),
        delta: entity_vec3(entity, &format!("{prefix}.trDelta")).unwrap_or([0.0; 3]),
    }
}

fn evaluate_trajectory(tr: Trajectory, at_time: i32) -> Result<[f32; 3], String> {
    evaluate_trajectory_at(tr, f64::from(at_time))
}

/// BG_EvaluateTrajectory of an entity's `pos` or `apos` at `time`. `None` for a
/// trajectory type OpenJK would `Com_Error` on.
pub fn evaluate_entity_trajectory(state: &EntityState, prefix: &str, time: i32) -> Option<[f32; 3]> {
    evaluate_trajectory(trajectory(state, prefix), time).ok()
}

fn evaluate_trajectory_at(tr: Trajectory, mut at_time_ms: f64) -> Result<[f32; 3], String> {
    let mut result = tr.base;
    let tr_time = f64::from(tr.time);
    let tr_duration = f64::from(tr.duration);
    match tr.kind {
        TR_STATIONARY | TR_INTERPOLATE => {}
        TR_LINEAR => {
            let delta_time = ((at_time_ms - tr_time) * 0.001) as f32;
            vector_ma(&mut result, delta_time, tr.delta);
        }
        TR_SINE => {
            if tr.duration == 0 {
                return Err("BG_EvaluateTrajectory: TR_SINE with zero duration".to_owned());
            }
            let delta_time = ((at_time_ms - tr_time) / tr_duration) as f32;
            let phase = (delta_time * std::f32::consts::TAU).sin();
            vector_ma(&mut result, phase, tr.delta);
        }
        TR_LINEAR_STOP => {
            let stop_time = f64::from(tr.time.saturating_add(tr.duration));
            if at_time_ms > stop_time {
                at_time_ms = stop_time;
            }
            let delta_time = (((at_time_ms - tr_time) * 0.001) as f32).max(0.0);
            vector_ma(&mut result, delta_time, tr.delta);
        }
        TR_NONLINEAR_STOP => {
            let stop_time = f64::from(tr.time.saturating_add(tr.duration));
            if at_time_ms > stop_time {
                at_time_ms = stop_time;
            }
            let elapsed = at_time_ms - tr_time;
            let delta_time = if elapsed > tr_duration || elapsed <= 0.0 || tr.duration == 0 {
                0.0
            } else {
                let degrees = 90.0 - 90.0 * elapsed as f32 / tr.duration as f32;
                tr.duration as f32 * 0.001 * degrees.to_radians().cos()
            };
            vector_ma(&mut result, delta_time, tr.delta);
        }
        TR_GRAVITY => {
            let delta_time = ((at_time_ms - tr_time) * 0.001) as f32;
            vector_ma(&mut result, delta_time, tr.delta);
            result[2] -= 0.5 * DEFAULT_GRAVITY * delta_time * delta_time;
        }
        other => return Err(format!("BG_EvaluateTrajectory: unknown trType {other}")),
    }
    Ok(result)
}

/// TaystJK `CG_AddCEntity` intermission visibility gate. Keep this shared by
/// the generic entity and Ghoul2 player presenters so the Rust split does not
/// accidentally render something that the original single dispatcher skipped.
pub fn suppressed_during_intermission(
    intermission: bool,
    entity: &PresentedEntity,
) -> bool {
    intermission
        && match entity.entity_type {
            ET_GENERAL | ET_PLAYER | ET_INVISIBLE => true,
            ET_NPC => entity.state.field_i32("NPC_class").unwrap_or(0) == CLASS_VEHICLE,
            _ => false,
        }
}

fn vector_ma(base: &mut [f32; 3], scale: f32, delta: [f32; 3]) {
    for axis in 0..3 {
        base[axis] += scale * delta[axis];
    }
}

fn lerp_angle(from: f32, mut to: f32, fraction: f32) -> f32 {
    if to - from > 180.0 {
        to -= 360.0;
    }
    if to - from < -180.0 {
        to += 360.0;
    }
    from + fraction * (to - from)
}

/// Presentation-relevant port of OpenJK `BG_PlayerStateToEntityState` from
/// codemp/game/bg_misc.c. Predictable-event ring consumption is intentionally
/// left to the later CG_CheckEvents port because protocol PlayerState does not
/// carry cgame's local `entityEventSequence` cursor.
/// Local/offline equivalent of the network player bridge. The native
/// `PlayerEntityView` was produced by OpenJK `BG_PlayerStateToEntityState`;
/// this function only maps that already-computed state into the protocol
/// EntityState container consumed by the shared player presenter.
pub fn presented_openjk_player(view: PlayerEntityView) -> Option<PresentedEntity> {
    let number = u16::try_from(view.number).ok()?;
    let mut state = EntityState { number, fields: [0; ENTITY_FIELDS.len()] };
    set_entity_i32(&mut state, "eType", view.entity_type);
    set_entity_i32(&mut state, "pos.trType", TR_INTERPOLATE);
    set_entity_vec3(&mut state, "pos.trBase", view.origin);
    set_entity_vec3(&mut state, "pos.trDelta", view.velocity);
    set_entity_i32(&mut state, "apos.trType", TR_INTERPOLATE);
    set_entity_vec3(&mut state, "apos.trBase", view.angles);
    set_entity_i32(&mut state, "trickedentindex", view.trickedentindex);
    set_entity_i32(&mut state, "trickedentindex2", view.trickedentindex2);
    set_entity_i32(&mut state, "trickedentindex3", view.trickedentindex3);
    set_entity_i32(&mut state, "trickedentindex4", view.trickedentindex4);
    set_entity_i32(&mut state, "forceFrame", view.force_frame);
    set_entity_i32(&mut state, "emplacedOwner", view.emplaced_owner);
    set_entity_f32(&mut state, "speed", view.speed);
    set_entity_i32(&mut state, "genericenemyindex", view.generic_enemy_index);
    set_entity_i32(&mut state, "activeForcePass", view.active_force_pass);
    set_entity_f32(&mut state, "angles2[1]", view.movement_dir as f32);
    set_entity_i32(&mut state, "legsAnim", view.legs_anim);
    set_entity_i32(&mut state, "torsoAnim", view.torso_anim);
    set_entity_i32(&mut state, "legsFlip", view.legs_flip);
    set_entity_i32(&mut state, "torsoFlip", view.torso_flip);
    set_entity_i32(&mut state, "clientNum", view.client_num);
    set_entity_i32(&mut state, "eFlags", view.e_flags);
    set_entity_i32(&mut state, "eFlags2", view.e_flags2);
    set_entity_i32(&mut state, "saberInFlight", view.saber_in_flight);
    set_entity_i32(&mut state, "saberEntityNum", view.saber_entity_num);
    set_entity_i32(&mut state, "saberMove", view.saber_move);
    set_entity_i32(&mut state, "forcePowersActive", view.force_powers_active);
    set_entity_i32(&mut state, "bolt1", view.bolt1);
    set_entity_i32(&mut state, "otherEntityNum2", view.other_entity_num2);
    set_entity_i32(&mut state, "saberHolstered", view.saber_holstered);
    set_entity_i32(&mut state, "event", view.event);
    set_entity_i32(&mut state, "eventParm", view.event_parm);
    set_entity_i32(&mut state, "weapon", view.weapon);
    set_entity_i32(&mut state, "groundEntityNum", view.ground_entity_num);
    set_entity_i32(&mut state, "powerups", view.powerups);
    set_entity_i32(&mut state, "loopSound", view.loop_sound);
    set_entity_i32(&mut state, "generic1", view.generic1);
    set_entity_i32(&mut state, "modelindex2", view.modelindex2);
    set_entity_i32(&mut state, "constantLight", view.constant_light);
    set_entity_vec3(&mut state, "origin2", view.origin2);
    set_entity_i32(&mut state, "isJediMaster", view.is_jedi_master);
    set_entity_i32(&mut state, "time2", view.time2);
    set_entity_i32(&mut state, "fireflag", view.fireflag);
    set_entity_i32(&mut state, "heldByClient", view.held_by_client);
    set_entity_i32(&mut state, "ragAttach", view.rag_attach);
    set_entity_i32(&mut state, "iModelScale", view.model_scale);
    set_entity_i32(&mut state, "brokenLimbs", view.broken_limbs);
    set_entity_i32(&mut state, "hasLookTarget", view.has_look_target);
    set_entity_i32(&mut state, "lookTarget", view.look_target);
    for index in 0..4 {
        set_entity_i32(&mut state, &format!("customRGBA[{index}]"), view.custom_rgba[index]);
    }
    set_entity_i32(&mut state, "m_iVehicleNum", view.vehicle_num);
    Some(PresentedEntity {
        number,
        entity_type: view.entity_type,
        origin: view.origin,
        angles: view.angles,
        state,
    })
}

pub fn player_state_to_entity_state(ps: &PlayerState) -> Option<EntityState> {
    let client_num = ps.field_i32("clientNum")?;
    let number = u16::try_from(client_num).ok()?;
    let mut state = EntityState {
        number,
        fields: [0; ENTITY_FIELDS.len()],
    };

    let pm_type = ps.field_i32("pm_type").unwrap_or(0);
    let health = ps.stats[0];
    let entity_type = if pm_type == PM_INTERMISSION
        || pm_type == PM_SPECTATOR
        || health <= GIB_HEALTH
    {
        ET_INVISIBLE
    } else {
        ET_PLAYER
    };
    set_entity_i32(&mut state, "eType", entity_type);
    set_entity_i32(&mut state, "pos.trType", TR_INTERPOLATE);
    copy_player_vec3(ps, &mut state, "origin", "pos.trBase");
    copy_player_vec3(ps, &mut state, "velocity", "pos.trDelta");
    set_entity_i32(&mut state, "apos.trType", TR_INTERPOLATE);
    copy_player_vec3(ps, &mut state, "viewangles", "apos.trBase");

    copy_player_i32(ps, &mut state, "fd.forceMindtrickTargetIndex", "trickedentindex");
    copy_player_i32(ps, &mut state, "fd.forceMindtrickTargetIndex2", "trickedentindex2");
    copy_player_i32(ps, &mut state, "fd.forceMindtrickTargetIndex3", "trickedentindex3");
    copy_player_i32(ps, &mut state, "fd.forceMindtrickTargetIndex4", "trickedentindex4");
    copy_player_i32(ps, &mut state, "saberLockFrame", "forceFrame");
    copy_player_i32(ps, &mut state, "electrifyTime", "emplacedOwner");
    copy_player_f32(ps, &mut state, "speed", "speed");
    copy_player_i32(ps, &mut state, "genericEnemyIndex", "genericenemyindex");
    copy_player_i32(ps, &mut state, "activeForcePass", "activeForcePass");
    if let Some(movement_dir) = ps.field_i32("movementDir") {
        set_entity_f32(&mut state, "angles2[1]", movement_dir as f32);
    }
    copy_player_i32(ps, &mut state, "legsAnim", "legsAnim");
    copy_player_i32(ps, &mut state, "torsoAnim", "torsoAnim");
    copy_player_i32(ps, &mut state, "legsFlip", "legsFlip");
    copy_player_i32(ps, &mut state, "torsoFlip", "torsoFlip");
    set_entity_i32(&mut state, "clientNum", client_num);

    let mut eflags = ps.field_i32("eFlags").unwrap_or(0);
    if ps.field_i32("genericEnemyIndex").unwrap_or(-1) != -1 {
        eflags |= EF_SEEKERDRONE;
    }
    if health <= 0 {
        eflags |= EF_DEAD;
    } else {
        eflags &= !EF_DEAD;
    }
    set_entity_i32(&mut state, "eFlags", eflags);
    copy_player_i32(ps, &mut state, "eFlags2", "eFlags2");

    copy_player_i32(ps, &mut state, "saberInFlight", "saberInFlight");
    copy_player_i32(ps, &mut state, "saberEntityNum", "saberEntityNum");
    copy_player_i32(ps, &mut state, "saberMove", "saberMove");
    copy_player_i32(ps, &mut state, "fd.forcePowersActive", "forcePowersActive");
    set_entity_i32(
        &mut state,
        "bolt1",
        i32::from(ps.field_i32("duelInProgress").unwrap_or(0) != 0),
    );
    copy_player_i32(ps, &mut state, "emplacedIndex", "otherEntityNum2");
    copy_player_i32(ps, &mut state, "saberHolstered", "saberHolstered");

    if ps.field_i32("externalEvent").unwrap_or(0) != 0 {
        copy_player_i32(ps, &mut state, "externalEvent", "event");
        copy_player_i32(ps, &mut state, "externalEventParm", "eventParm");
    }

    copy_player_i32(ps, &mut state, "weapon", "weapon");
    copy_player_i32(ps, &mut state, "groundEntityNum", "groundEntityNum");
    let mut powerups = 0i32;
    for (index, &expiry) in ps.powerups.iter().enumerate() {
        if expiry != 0 {
            powerups |= 1i32 << index;
        }
    }
    set_entity_i32(&mut state, "powerups", powerups);
    copy_player_i32(ps, &mut state, "loopSound", "loopSound");
    copy_player_i32(ps, &mut state, "generic1", "generic1");
    copy_player_i32(ps, &mut state, "weaponstate", "modelindex2");
    copy_player_i32(ps, &mut state, "weaponChargeTime", "constantLight");
    copy_player_vec3(ps, &mut state, "lastHitLoc", "origin2");
    copy_player_i32(ps, &mut state, "isJediMaster", "isJediMaster");
    copy_player_i32(ps, &mut state, "holocronBits", "time2");
    copy_player_i32(ps, &mut state, "fd.saberAnimLevel", "fireflag");
    copy_player_i32(ps, &mut state, "heldByClient", "heldByClient");
    copy_player_i32(ps, &mut state, "ragAttach", "ragAttach");
    copy_player_i32(ps, &mut state, "iModelScale", "iModelScale");
    copy_player_i32(ps, &mut state, "brokenLimbs", "brokenLimbs");
    copy_player_i32(ps, &mut state, "hasLookTarget", "hasLookTarget");
    copy_player_i32(ps, &mut state, "lookTarget", "lookTarget");
    for index in 0..4 {
        copy_player_i32(
            ps,
            &mut state,
            &format!("customRGBA[{index}]"),
            &format!("customRGBA[{index}]"),
        );
    }
    copy_player_i32(ps, &mut state, "m_iVehicleNum", "m_iVehicleNum");
    Some(state)
}

/// Every entityState_t field TaystJK `BG_PlayerStateToEntityState` writes
/// (bg_misc.c); fields absent here keep the entity's snapshot value.
const PLAYER_STATE_ENTITY_FIELDS: &[&str] = &[
    "eType", "pos.trType", "pos.trBase[0]", "pos.trBase[1]", "pos.trBase[2]",
    "pos.trDelta[0]", "pos.trDelta[1]", "pos.trDelta[2]",
    "apos.trType", "apos.trBase[0]", "apos.trBase[1]", "apos.trBase[2]",
    "trickedentindex", "trickedentindex2", "trickedentindex3", "trickedentindex4",
    "forceFrame", "emplacedOwner", "speed", "genericenemyindex", "activeForcePass",
    "angles2[1]", "legsAnim", "torsoAnim", "legsFlip", "torsoFlip", "clientNum",
    "eFlags", "eFlags2", "saberInFlight", "saberEntityNum", "saberMove",
    "forcePowersActive", "bolt1", "otherEntityNum2", "saberHolstered",
    "weapon", "groundEntityNum", "powerups", "loopSound", "generic1",
    "modelindex2", "constantLight", "origin2[0]", "origin2[1]", "origin2[2]",
    "isJediMaster", "time2", "fireflag", "heldByClient", "ragAttach", "iModelScale",
    "brokenLimbs", "hasLookTarget", "lookTarget",
    "customRGBA[0]", "customRGBA[1]", "customRGBA[2]", "customRGBA[3]", "m_iVehicleNum",
];

/// TaystJK CG_AddPacketEntities for the vehicle this client pilots:
/// `BG_PlayerStateToEntityState(&cg.predictedVehicleState, &veh->currentState,
/// qfalse); veh->currentState.eType = ET_NPC; pos.trType = TR_INTERPOLATE`.
/// The conversion writes into the vehicle's existing currentState, so the
/// fields it does not touch (modelindex, NPC_class, owner, solid, trTime...)
/// stay from the snapshot. CG_CalcEntityLerpPositions then evaluates the
/// TR_INTERPOLATE trajectories at their bases: the vps origin and viewangles.
/// The predictable-event cursor (`entityEventSequence`) is cgame-local and not
/// carried here, as for the predicted player entity.
pub fn vehicle_entity_from_player_state(packet: &EntityState, vps: &PlayerState) -> Option<PresentedEntity> {
    let converted = player_state_to_entity_state(vps)?;
    let origin = player_state_vec3(vps, "origin")?;
    let angles = player_state_vec3(vps, "viewangles")?;
    if !origin.iter().chain(&angles).all(|v| v.is_finite()) {
        return None;
    }
    let mut state = packet.clone();
    for name in PLAYER_STATE_ENTITY_FIELDS {
        if let Some(index) = entity_field_index(name) {
            state.fields[index] = converted.fields[index];
        }
    }
    // `s->event` only changes when the playerState carries an external event.
    if vps.field_i32("externalEvent").unwrap_or(0) != 0 {
        copy_player_i32(vps, &mut state, "externalEvent", "event");
        copy_player_i32(vps, &mut state, "externalEventParm", "eventParm");
    }
    // s->number = ps->clientNum: the vehicle playerState's clientNum is the
    // vehicle entity itself (checked by the callers).
    set_entity_i32(&mut state, "eType", ET_NPC);
    set_entity_i32(&mut state, "pos.trType", TR_INTERPOLATE);
    Some(PresentedEntity { number: packet.number, entity_type: ET_NPC, origin, angles, state })
}

/// Demo playback, follow and cg_noPredict: CG_InterpolateVehiclePlayerState
/// supplies cg.predictedVehicleState, which CG_AddPacketEntities converts
/// exactly as the predicted one.
fn presented_piloted_vehicle(
    current: &Snapshot,
    next: Option<&Snapshot>,
    packet: &EntityState,
    time_ms: f64,
) -> Option<PresentedEntity> {
    let vps = player_state::interpolate_piloted_vehicle_at(current, next, packet, time_ms)?;
    vehicle_entity_from_player_state(packet, &vps)
}

impl ClientGameState {
    /// CG_AddPacketEntities with a predicted cg.predictedVehicleState: replace
    /// the piloted vehicle's presented entity. Ownership as in CG_Piloting.
    pub fn present_predicted_vehicle(
        &self,
        presented: &mut [PresentedEntity],
        predicted_player: &PlayerState,
        vps: &PlayerState,
    ) {
        let number = predicted_player.field_i32("m_iVehicleNum").unwrap_or(0);
        let client = predicted_player.field_i32("clientNum").unwrap_or(-1);
        let Ok(number) = u16::try_from(number) else { return };
        if number == 0 || vps.field_i32("clientNum") != Some(i32::from(number)) {
            return;
        }
        let Some(packet) = self.entity_state(number) else { return };
        if packet.field_i32("owner") != Some(client)
            || packet.field_i32("eType") != Some(ET_NPC)
            || packet.field_i32("NPC_class") != Some(CLASS_VEHICLE)
        {
            return;
        }
        let Some(vehicle) = vehicle_entity_from_player_state(packet, vps) else { return };
        if let Some(slot) = presented.iter_mut().find(|entity| entity.number == number) {
            *slot = vehicle;
        }
    }
}

/// cg.predictedPlayerEntity: CG_PlayerStateToEntityState of the predicted state.
pub fn presented_player_state_entity(ps: &PlayerState) -> Option<PresentedEntity> {
    presented_player_state(ps)
}

/// TaystJK CG_AddPacketEntities sends cg.predictedPlayerEntity through
/// CG_AddCEntity. Only ET_PLAYER dispatches CG_Player: ET_INVISIBLE (including
/// PM_SPECTATOR, PM_INTERMISSION and gibbed playerState) must not queue local
/// Ghoul2 geometry, sprites, saber FX or a first-person weapon.
///
/// This is an entity-type dispatch gate, NOT an EF_NODRAW check. A custom mod
/// can leave eFlags=0 while using PM_SPECTATOR to hide its controlling player.
pub fn predicted_player_dispatches_cg_player(entity: &PresentedEntity) -> bool {
    entity.entity_type == ET_PLAYER
}

/// Presentation-only interpolation for auxiliary playerState sources such as
/// race ghosts. This intentionally reuses the exact predicted-player conversion
/// instead of maintaining a second animation/state translation table.
pub fn presented_player_state_interpolated(
    current: &PlayerState,
    next: Option<&PlayerState>,
    alpha: f32,
) -> Option<PresentedEntity> {
    let mut entity = presented_player_state_entity(current)?;
    if let Some(next) =
        next.filter(|next| next.field_i32("clientNum") == current.field_i32("clientNum"))
    {
        if let Some(origin) = player_state_vec3(next, "origin") {
            for axis in 0..3 {
                entity.origin[axis] += (origin[axis] - entity.origin[axis]) * alpha;
            }
        }
        if let Some(angles) = player_state_vec3(next, "viewangles") {
            for axis in 0..3 {
                entity.angles[axis] = lerp_angle(entity.angles[axis], angles[axis], alpha);
            }
        }
    }
    set_entity_vec3(&mut entity.state, "pos.trBase", entity.origin);
    set_entity_vec3(&mut entity.state, "apos.trBase", entity.angles);
    Some(entity)
}

fn presented_player_state(current: &PlayerState) -> Option<PresentedEntity> {
    // OpenJK CG_AddCEntity: the locally predicted free spectator is not
    // presented at all when PERS_TEAM == TEAM_SPECTATOR. Follow mode is
    // unaffected because SpectatorClientEndFrame copies the followed player's
    // playerState (including its non-spectator PERS_TEAM) and adds PMF_FOLLOW.
    if current.persistant[PERS_TEAM] == TEAM_SPECTATOR {
        return None;
    }
    let mut state = player_state_to_entity_state(current)?;
    let origin = player_state_vec3(current, "origin")?;
    let angles = player_state_vec3(current, "viewangles")?;
    set_entity_vec3(&mut state, "pos.trBase", origin);
    set_entity_vec3(&mut state, "apos.trBase", angles);
    Some(PresentedEntity {
        number: state.number,
        entity_type: field_i32(&state, "eType"),
        origin,
        angles,
        state,
    })
}

fn player_state_vec3(state: &PlayerState, prefix: &str) -> Option<[f32; 3]> {
    Some([
        state.field_f32(&format!("{prefix}[0]"))?,
        state.field_f32(&format!("{prefix}[1]"))?,
        state.field_f32(&format!("{prefix}[2]"))?,
    ])
}

fn entity_field_index(name: &str) -> Option<usize> {
    ENTITY_FIELDS
        .iter()
        .position(|(candidate, _)| *candidate == name)
}

fn set_entity_i32(entity: &mut EntityState, name: &str, value: i32) {
    if let Some(index) = entity_field_index(name) {
        entity.fields[index] = value as u32;
    }
}

fn set_entity_f32(entity: &mut EntityState, name: &str, value: f32) {
    if let Some(index) = entity_field_index(name) {
        entity.fields[index] = value.to_bits();
    }
}

fn set_entity_vec3(entity: &mut EntityState, prefix: &str, value: [f32; 3]) {
    for (axis, value) in value.into_iter().enumerate() {
        set_entity_f32(entity, &format!("{prefix}[{axis}]"), value);
    }
}

fn copy_player_i32(ps: &PlayerState, entity: &mut EntityState, source: &str, target: &str) {
    if let Some(value) = ps.field_i32(source) {
        set_entity_i32(entity, target, value);
    }
}

fn copy_player_f32(ps: &PlayerState, entity: &mut EntityState, source: &str, target: &str) {
    if let Some(value) = ps.field_f32(source) {
        set_entity_f32(entity, target, value);
    }
}

fn copy_player_vec3(ps: &PlayerState, entity: &mut EntityState, source: &str, target: &str) {
    if let Some(value) = player_state_vec3(ps, source) {
        set_entity_vec3(entity, target, value);
    }
}
fn field_i32(entity: &EntityState, name: &str) -> i32 {
    entity.field_i32(name).unwrap_or(0)
}

fn entity_vec3(entity: &EntityState, prefix: &str) -> Option<[f32; 3]> {
    Some([
        entity.field_f32(&format!("{prefix}[0]"))?,
        entity.field_f32(&format!("{prefix}[1]"))?,
        entity.field_f32(&format!("{prefix}[2]"))?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote_entity(kind: i32, x: f32, velocity: f32) -> EntityState {
        let mut state = EntityState { number: 2, fields: [0; ENTITY_FIELDS.len()] };
        set_entity_i32(&mut state, "eType", ET_PLAYER);
        set_entity_i32(&mut state, "pos.trType", kind);
        set_entity_vec3(&mut state, "pos.trBase", [x, 0.0, 0.0]);
        set_entity_vec3(&mut state, "pos.trDelta", [velocity, 0.0, 0.0]);
        set_entity_i32(&mut state, "pos.trTime", 100);
        set_entity_i32(&mut state, "pos.trDuration", 100);
        state
    }

    #[test]
    fn tayst_mode_interpolates_linear_stop_without_extra_buffer() {
        let mut cent = CEntity { current_state: Some(remote_entity(TR_LINEAR_STOP, 0.0, 100.0)),
            next_state: Some(remote_entity(TR_LINEAR_STOP, 20.0, 100.0)),
            interpolate: true, ..CEntity::default() };
        calc_entity_lerp_positions(&mut cent, 112.5, 0.25, 100, Some(150),
            true, false, false, || [0.0; 3]).unwrap();
        // TaystJK samples trajectory endpoints at snapshot time, then lerps.
        assert!((cent.lerp_origin[0] - 6.25).abs() < 0.001);
    }

    #[test]
    fn tayst_mode_extrapolates_native_linear_stop_when_no_next_snapshot() {
        let mut cent = CEntity { current_state: Some(remote_entity(TR_LINEAR_STOP, 0.0, 100.0)),
            ..CEntity::default() };
        calc_entity_lerp_positions(&mut cent, 175.0, 0.0, 100, None,
            true, false, false, || [0.0; 3]).unwrap();
        assert!((cent.lerp_origin[0] - 7.5).abs() < 0.001);
        // TR_LINEAR_STOP is bounded at 200ms; no invented 35ms cap.
        calc_entity_lerp_positions(&mut cent, 300.0, 0.0, 100, None,
            true, false, false, || [0.0; 3]).unwrap();
        assert!((cent.lerp_origin[0] - 10.0).abs() < 0.001);
    }

    #[test]
    fn tayst_mode_race_forces_interpolate_except_coop() {
        let mut cent = CEntity { current_state: Some(remote_entity(TR_LINEAR_STOP, 0.0, 100.0)),
            next_state: Some(remote_entity(TR_LINEAR_STOP, 20.0, 100.0)),
            interpolate: true, ..CEntity::default() };
        calc_entity_lerp_positions(&mut cent, 112.5, 0.25, 100, Some(150),
            true, true, false, || [0.0; 3]).unwrap();
        assert!((cent.lerp_origin[0] - 5.0).abs() < 0.001);
    }

    #[test]
    fn tayst_mode_zero_uses_snapshot_bases_and_holds_without_next() {
        let mut cent = CEntity { current_state: Some(remote_entity(TR_LINEAR_STOP, 0.0, 100.0)),
            next_state: Some(remote_entity(TR_LINEAR_STOP, 20.0, 100.0)),
            interpolate: true, ..CEntity::default() };
        calc_entity_lerp_positions(&mut cent, 112.5, 0.25, 100, Some(150),
            false, false, false, || panic!("no mover adjustment on interpolation")).unwrap();
        assert!((cent.lerp_origin[0] - 5.0).abs() < 0.001);
        cent.interpolate = false;
        cent.next_state = None;
        calc_entity_lerp_positions(&mut cent, 175.0, 0.0, 100, None,
            false, false, false, || [0.0; 3]).unwrap();
        assert_eq!(cent.lerp_origin[0], 0.0);
        assert_eq!(trajectory(cent.current_state.as_ref().unwrap(), "pos").kind, TR_LINEAR_STOP);
    }

    #[test]
    fn tayst_npc_linear_stop_is_not_a_client_slot_or_vehicle() {
        let npc = |x| {
            let mut state = remote_entity(TR_LINEAR_STOP, x, 100.0);
            state.number = 80;
            set_entity_i32(&mut state, "eType", ET_NPC);
            state
        };
        let mut cent = CEntity { current_state: Some(npc(0.0)), next_state: Some(npc(20.0)),
            interpolate: true, ..CEntity::default() };
        for smooth in [false, true] {
            calc_entity_lerp_positions(&mut cent, 112.5, 0.25, 100, Some(150),
                smooth, false, false, || [2.0, 0.0, 0.0]).unwrap();
            assert!((cent.lerp_origin[0] - 3.25).abs() < 0.001);
        }
        // A vehicle NPC interpolates even with a non-TR_INTERPOLATE trajectory.
        set_entity_i32(cent.current_state.as_mut().unwrap(), "NPC_class", CLASS_VEHICLE);
        set_entity_i32(cent.next_state.as_mut().unwrap(), "NPC_class", CLASS_VEHICLE);
        calc_entity_lerp_positions(&mut cent, 112.5, 0.25, 100, Some(150),
            true, false, false, || panic!("no mover adjustment on interpolation")).unwrap();
        assert!((cent.lerp_origin[0] - 6.25).abs() < 0.001);
        calc_entity_lerp_positions(&mut cent, 112.5, 0.25, 100, Some(150),
            true, false, true, || panic!("no mover adjustment on piloted vehicle")).unwrap();
        assert!((cent.lerp_origin[0] - 1.25).abs() < 0.001);
    }

    #[test]
    fn unicode_chat_display_preserves_names_and_decodes_only_the_body() {
        let prefix = "\u{e9}\u{c3}\u{a9}^7: ^2";
        let start = Some(prefix.chars().count());
        let utf8 = bytes_to_lossless_ascii("Привет Ёжик".as_bytes());
        assert_eq!(received_chat_for_display(&format!("{prefix}{utf8}"), start),
            format!("{prefix}Привет Ёжик"));
        let cp1251 = bytes_to_lossless_ascii(&[0xcf, 0xf0, 0xe8, 0xe2, 0xe5, 0xf2]);
        assert_eq!(received_chat_for_display(&format!("{prefix}{cp1251}"), start),
            format!("{prefix}Привет"));
        let mixed = unicode_chat_wire_bytes("Привет \u{b0}/.!");
        assert_eq!(received_chat_for_display(&bytes_to_lossless_ascii(&mixed), None), "Привет \u{b0}/.!");
        assert_eq!(received_chat_for_display("hi \u{b0}", None), "hi \u{b0}");
        assert_eq!(received_chat_for_display("Жук", None), "Жук");
        assert_eq!(unicode_input_char_to_jka_char('Ж'), 'Ж');
        assert_eq!(unicode_input_char_to_jka_char('é'), '\u{82}');
        assert_eq!(unicode_input_wire_len("A\u{b0}Ж你"), 7);
        assert_eq!(text_to_jka_bytes("AЖ"), b"A?");
    }

    #[test]
    fn japro_weapon_feature_bits_are_read_from_the_correct_mask() {
        let bits = JaproWeaponFeatures::from_masks(
            (1 << 11) | (1 << 13) | (1 << 14) | (1 << 16) | (1 << 17)
                | (1 << 18) | (1 << 19) | (1 << 29),
            1 << 4,
        );
        assert!(bits.lightning_gun && bits.unlagged_projectiles);
        assert!(bits.screen_shake_disabled && bits.unlagged_hitscan);
        assert!(bits.shocklance && bits.gun_roll && bits.pseudorandom_fire);
        assert!(bits.projectile_sniper && bits.tribes_weapons);
        let wrong_mask = JaproWeaponFeatures::from_masks(1 << 4, 1 << 19);
        assert!(!wrong_mask.tribes_weapons && !wrong_mask.pseudorandom_fire);
    }

    #[test]
    fn chat_body_starts_after_the_escaped_separator_and_colour() {
        // G_Say: say, say_team and tell prefixes.
        let say = b"Na:me^7\x19: ^2hi: there";
        let start = chat_body_start(say).unwrap();
        let stripped: Vec<u8> = say.iter().copied().filter(|&byte| byte != 0x19).collect();
        assert_eq!(&stripped[start..], b"hi: there");
        let team = b"\x19(Bob^7\x19)\x19: ^5go";
        let stripped: Vec<u8> = team.iter().copied().filter(|&byte| byte != 0x19).collect();
        assert_eq!(&stripped[chat_body_start(team).unwrap()..], b"go");
        assert_eq!(chat_body_start(b"server: no escape"), None);
    }

    /// `oktry2.dm_26` (TaystJK recording): vehicle #112 has modelindex=4,
    /// and the same snapshot's server commands register both the actual GLM
    /// at CS_MODELS+2 and the `$tie-fighter` identity at CS_MODELS+4.
    /// The cgame renderer must see the latter, not confuse modelindex with the
    /// pre-registration GLM or require the configstring at demo gamestate.
    #[test]
    fn taystjk_tie_fighter_dynamic_model_registration() {
        let mut game = ClientGameState::new();
        game.queue_server_command(ServerCommand {
            sequence: 19,
            text: br#"cs 300 "models/players/tie_fighter/model.glm""#.to_vec(),
        });
        game.queue_server_command(ServerCommand {
            sequence: 20,
            text: br#"cs 302 "$tie-fighter""#.to_vec(),
        });
        assert_eq!(game.model_qpath(4), None);
        game.execute_server_commands(19).unwrap();
        assert_eq!(game.model_qpath(2).as_deref(), Some("models/players/tie_fighter/model.glm"));
        assert_eq!(game.model_qpath(4), None);
        game.execute_server_commands(20).unwrap();
        assert_eq!(game.model_qpath(4).as_deref(), Some("$tie-fighter"));
        assert_eq!(game.model_qpath(3), None);
    }

    #[test]
    fn legacy_server_command_bytes_preserve_configstrings_and_sequence() {
        let mut game = ClientGameState::new();
        game.queue_server_command(ServerCommand { sequence: 72, text: b"chat \"^1\xd8hello\xff\"".to_vec() });
        game.queue_server_command(ServerCommand { sequence: 73, text: b"  cs\t 1133  \"\\n\\\xd8Player\\model\\kyle\"".to_vec() });
        game.execute_server_commands(72).unwrap();
        assert_eq!(game.executed_server_command, 72);
        assert!(game.configstring(1133).is_none());
        game.execute_server_commands(73).unwrap();
        assert_eq!(game.configstring(1133), Some(b"\\n\\\xd8Player\\model\\kyle".as_slice()));
        assert_eq!(game.executed_server_command, 73);
        game.execute_server_command(&ServerCommand { sequence: 74, text: b"cs 1133 \"\"".to_vec() }).unwrap();
        assert_eq!(game.configstring(1133), Some(b"".as_slice()));
        assert!(game.execute_server_command(&ServerCommand { sequence: 75, text: b"cs 1700 invalid".to_vec() }).is_err());
    }

    #[test]
    fn command_tokenization_uses_openjk_byte_and_quote_rules() {
        assert_eq!(server_command_tokens(b" /* comment */ cs 1 \"a  \xff // b\" // end"),
            vec![b"cs".as_slice(), b"1", b"a  \xff // b"]);
        assert_eq!(server_command_tokens(b"cs 1 \"a\\\"b"), vec![b"cs".as_slice(), b"1", b"a\\", b"b"]);
        assert_eq!(server_command_tokens(b"cs 1 abc\0ignored"), vec![b"cs".as_slice(), b"1", b"abc"]);
    }

    #[test]
    fn ghoul2_body_queue_server_commands_follow_openjk_ircg_rcg() {
        let mut game = ClientGameState::new();
        game.execute_server_command(&ServerCommand {
            sequence: 76,
            text: b"ircg 7 71 3 1".to_vec(),
        })
        .unwrap();
        game.execute_server_command(&ServerCommand {
            sequence: 77,
            text: b"rcg 7".to_vec(),
        })
        .unwrap();

        assert_eq!(
            game.drain_ghoul2_commands(),
            vec![
                Ghoul2ServerCommand::BodyQueueCopy {
                    source_client: 7,
                    body_entity: 71,
                    known_weapon: 3,
                    light_side: true,
                },
                Ghoul2ServerCommand::RestoreClient { source_client: 7 },
            ]
        );
    }

    #[test]
    fn tayst_server_command_table_preserves_team_ghoul_audio_and_remap_state() {
        let mut game = ClientGameState::new();
        game.execute_server_command(&ServerCommand {
            sequence: 78,
            text: b"tinfo 2 3 11 100 50 3 4 7 22 75 25 5 8".to_vec(),
        })
        .unwrap();
        assert_eq!(
            game.team_info(),
            &[
                TeamInfoEntry { client: 3, location: 11, health: 100, armor: 50, weapon: 3, powerups: 4 },
                TeamInfoEntry { client: 7, location: 22, health: 75, armor: 25, weapon: 5, powerups: 8 },
            ]
        );

        game.execute_server_command(&ServerCommand { sequence: 79, text: b"kg2 71 72".to_vec() }).unwrap();
        assert_eq!(
            game.drain_ghoul2_commands(),
            vec![Ghoul2ServerCommand::KillEntity { entity: 71 }, Ghoul2ServerCommand::KillEntity { entity: 72 }]
        );

        game.execute_server_command(&ServerCommand { sequence: 80, text: b"kls 71 72".to_vec() }).unwrap();
        assert_eq!(
            game.drain_audio_server_actions(),
            vec![CgameServerAction::KillLoopSounds { entities: vec![71, 72] }]
        );

        game.execute_server_command(&ServerCommand {
            sequence: 81,
            text: b"remapShader textures/old textures/new 1250".to_vec(),
        })
        .unwrap();
        assert_eq!(game.shader_remaps()["textures/old"].to, "textures/new");
        assert_eq!(
            game.drain_server_actions(),
            vec![CgameServerAction::ShaderRemap { remap: ShaderRemap {
                from: "textures/old".to_owned(),
                to: "textures/new".to_owned(),
                time_offset: "1250".to_owned(),
            }, source: ShaderRemapSource::ServerCommand }]
        );
    }

    #[test]
    fn siege_server_actions_parse_extended_rows_and_preserve_renderer_actions() {
        let mut game = ClientGameState::new();
        for (sequence, command) in [
            "sb 2",
            "remapShader textures/old textures/new 1250",
            "sxd 7|83|100|12 8|90|100|45 malformed",
            "scl",
            "spc",
        ].into_iter().enumerate() {
            game.execute_server_command(&ServerCommand {
                sequence: sequence as i32,
                text: command.as_bytes().to_vec(),
            }).unwrap();
        }
        assert_eq!(game.drain_siege_server_actions(), vec![
            CgameServerAction::SiegeBriefing { team: 2 },
            CgameServerAction::SiegeExtendedData(vec![
                siege::SiegeExtendedDataEntry { client: 7, health: 83, max_health: 100, ammo: 12 },
                siege::SiegeExtendedDataEntry { client: 8, health: 90, max_health: 100, ammo: 45 },
            ]),
            CgameServerAction::SiegeClassSelect,
            CgameServerAction::SiegeProfile,
        ]);
        assert!(game.drain_siege_server_actions().is_empty());
        assert!(matches!(game.drain_server_actions().as_slice(),
            [CgameServerAction::ShaderRemap { .. }]));
    }

    #[test]
    fn configstring_modified_tracks_duel_siege_shader_and_music_state() {
        let mut game = ClientGameState::new();
        game.set_configstring(CS_CLIENT_JEDIMASTER, b"9".to_vec());
        game.set_configstring(CS_CLIENT_DUELWINNER, b"4".to_vec());
        game.set_configstring(CS_CLIENT_DUELISTS, b"4|8|12".to_vec());
        game.set_configstring(CS_CLIENT_DUELHEALTHS, b"100|67|!".to_vec());
        game.set_configstring(CS_FLAGSTATUS, b"20".to_vec());
        game.set_configstring(CS_SIEGE_STATE, b"round-live".to_vec());
        game.set_configstring(CS_SIEGE_OBJECTIVES, b"obj-data".to_vec());
        game.set_configstring(CS_SIEGE_TIMEOVERRIDE, b"45000".to_vec());
        game.set_configstring(CS_SIEGE_WINTEAM, b"2".to_vec());
        game.set_configstring(
            CS_SHADERSTATE,
            b"textures/a=textures/b:0@textures/c=textures/d:1.5@".to_vec(),
        );
        game.set_configstring(CS_MUSIC, b"music/intro.mp3 music/loop.mp3".to_vec());

        assert_eq!(game.jedi_master(), 9);
        assert_eq!(game.duel_winner(), 4);
        assert_eq!(game.duelists(), [4, 8, 12]);
        assert_eq!(game.duelist_healths(), [100, 67, -1]);
        assert_eq!(game.flag_status(), [4, 0]);
        assert_eq!(game.siege_state(), b"round-live");
        assert_eq!(game.siege_objectives(), b"obj-data");
        assert_eq!(game.siege_time_override(), 45000);
        assert_eq!(game.siege_win_team(), 2);
        assert_eq!(game.shader_remaps().len(), 2);
        assert_eq!(game.shader_remaps()["textures/c"].time_offset, "1.5");

        let audio = game.drain_audio_server_actions();
        assert_eq!(audio, vec![CgameServerAction::RestartMapMusic]);
        let remaining = game.drain_server_actions();
        assert_eq!(
            remaining.iter().filter(|action| matches!(action, CgameServerAction::ShaderRemap { .. })).count(),
            2
        );
    }

    #[test]
    fn mvsdk_ctf3_requires_mod_identity_and_explicit_server_opt_in() {
        let mut game = ClientGameState::new();
        game.set_configstring(CS_FLAGSTATUS, b"120".to_vec());
        assert_eq!(game.flag_status(), [1, 4]);
        assert_eq!(game.jk2_ctf_flags()[2], (-1, 0));
        game.set_configstring(CS_SERVERINFO,
            br"\gamename\< VvV >\g_allowFreeTeam\0\g_gametype\8".to_vec());
        assert!(!game.jk2_ctf3_active());
        game.set_configstring(CS_SERVERINFO,
            br"\gamename\< VvV >\g_allowFreeTeam\1\g_gametype\8".to_vec());
        assert!(game.jk2_ctf3_active());
        assert_eq!(game.jk2_ctf_flags()[2], (0, 0));
        let yellow = ClientInfo { team: 0, gametype: 8, jk2_ctf3: true, ..ClientInfo::solo_kyle() };
        assert_eq!(team_saber_color(&yellow, SABER_BLUE, false), SABER_YELLOW);
        let regular_ffa = ClientInfo { jk2_ctf3: false, ..yellow };
        assert_eq!(team_saber_color(&regular_ffa, SABER_BLUE, false), SABER_BLUE);
    }

    #[test]
    fn show_player_id_uses_active_configstring_slots_and_tayst_bot_skill() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(CS_PLAYERS, br"\n\^1Red\t\1\skill\5".to_vec());
        game.configstrings.insert(CS_PLAYERS + 2, br"\n\^4Blue\t\2\skill\-1".to_vec());
        game.configstrings.insert(CS_PLAYERS + 17, br"\n\Spectator\t\3".to_vec());
        game.configstrings.insert(CS_PLAYERS + 31, br"\n\Free\t\0\skill\0".to_vec());
        game.configstrings.insert(CS_PLAYERS + 7, Vec::new());
        game.configstrings.insert(CS_PLAYERS + 32, br"\n\Not a client\t\0".to_vec());
        assert_eq!(game.player_id_list(), vec![
            (0, 1, "^1Red".to_owned(), true),
            (2, 2, "^4Blue".to_owned(), false),
            (17, 3, "Spectator".to_owned(), false),
            (31, 0, "Free".to_owned(), true),
        ]);
        game.configstrings.remove(&CS_PLAYERS);
        assert_eq!(game.player_id_list().len(), 3);
    }

    #[test]
    fn scores_server_command_parses_openjk_14_int_records() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(
            CS_PLAYERS + 2,
            br"\n\^1Red Jawa\t\1\model\jawa/default".to_vec(),
        );
        game.execute_server_command(&ServerCommand {
            sequence: 80,
            text: b"scores 1 17 9 2 42 55 7 3 4 88 5 6 7 8 9 1 11".to_vec(),
        })
        .unwrap();

        let notices = game.drain_notices();
        let CgameNotice::Scores { team_scores, entries } = &notices[0] else {
            panic!("expected scores notice");
        };
        assert_eq!(*team_scores, [17, 9]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].client, 2);
        assert_eq!(entries[0].name, "^1Red Jawa");
        assert_eq!(entries[0].team, 1);
        assert_eq!(entries[0].score, 42);
        assert_eq!(entries[0].ping, 55);
        assert_eq!(entries[0].time, 7);
        assert_eq!(entries[0].captures, 11);
        assert_eq!(entries[0].deaths, None);
    }

    #[test]
    fn live_scoreboard_team_changes_arrive_between_score_responses() {
        let mut game = ClientGameState::new();
        game.set_configstring(CS_PLAYERS + 5, br"\n\starty\t\2".to_vec());
        game.drain_notices();
        game.execute_server_command(&ServerCommand {
            sequence: 80,
            text: b"scores 1 0 0 5 0 31 0 0 0 0 0 0 0 0 0 0 0".to_vec(),
        }).unwrap();
        let notices = game.drain_notices();
        let CgameNotice::Scores { entries, .. } = &notices[0] else { panic!("expected scores"); };
        assert_eq!(entries[0].team, TEAM_BLUE);

        // A team switch has its own reliable `cs` command; the server need
        // not send another `scores` for the clientinfo change to take effect.
        game.execute_server_command(&ServerCommand {
            sequence: 81,
            text: b"cs 1136 \"\\n\\starty\\t\\3\"".to_vec(),
        }).unwrap();
        let notices = game.drain_notices();
        assert_eq!(notices, vec![CgameNotice::ScoreClientChanged {
            client: 5, name: Some("starty".to_owned()), team: Some(TEAM_SPECTATOR),
        }]);
    }

    #[test]
    fn japro_scores_use_15_int_records_with_trailing_deaths() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(CS_SERVERINFO, br"\gamename\japro 1.4".to_vec());
        game.configstrings.insert(CS_PLAYERS + 2, br"\n\Alice\t\0".to_vec());
        game.configstrings.insert(CS_PLAYERS + 5, br"\n\Bob\t\0".to_vec());
        game.execute_server_command(&ServerCommand {
            sequence: 81,
            text: b"scores 2 0 0 \
                    2 42 55 7 0 0 0 0 0 0 0 0 0 0 9 \
                    5 10 30 3 0 0 0 0 0 0 0 0 0 0 4"
                .to_vec(),
        })
        .unwrap();

        let notices = game.drain_notices();
        let CgameNotice::Scores { entries, .. } = &notices[0] else {
            panic!("expected scores notice");
        };
        assert_eq!(entries.len(), 2);
        assert_eq!((entries[0].client, entries[0].name.as_str(), entries[0].score), (2, "Alice", 42));
        assert_eq!((entries[1].client, entries[1].name.as_str(), entries[1].score), (5, "Bob", 10));
        assert_eq!(entries[0].deaths, Some(9));
        assert_eq!(entries[1].deaths, Some(4));
    }

    #[test]
    fn rgb_saber_colours_resolve_like_japro_client_info() {
        // 0x0000FF packed = pure red channel 255.
        let rgb = SABER_CUSTOM_RGB | 0x00_FF80;
        assert_eq!(resolve_saber_color(6, 0x00_FF80, true), rgb);
        assert_eq!(custom_saber_rgb(rgb), Some([0x80, 0xFF, 0x00]));
        // An unset colour reads as pure red, like CG_NewClientInfo.
        assert_eq!(custom_saber_rgb(resolve_saber_color(6, 0, true)), Some([255, 0, 0]));
        // Stock colours pass through; servers without RGB roll back to the base six.
        assert_eq!(resolve_saber_color(3, 123, true), 3);
        assert_eq!(resolve_saber_color(6, 123, false), 0);
        assert_eq!(resolve_saber_color(9, 123, false), 3);

        let mut game = ClientGameState::new();
        game.configstrings.insert(CS_SERVERINFO, br"\gamename\japro 1.4".to_vec());
        game.configstrings.insert(CS_PLAYERS, br"\n\Rgb\t\0\c1\6\c2\4\c3\65280\c4\0".to_vec());
        let info = game.client_info(0, &[]).unwrap();
        assert_eq!(custom_saber_rgb(info.saber_color), Some([0, 255, 0]));
        assert_eq!(info.saber2_color, 4);
        game.configstrings.insert(CS_SERVERINFO, br"\gamename\basejka".to_vec());
        assert_eq!(game.client_info(0, &[]).unwrap().saber_color, 0);
    }

    #[test]
    fn client_name_tracks_the_players_configstring() {
        let mut game = ClientGameState::new();
        assert_eq!(game.client_name(3), None);
        game.configstrings.insert(CS_PLAYERS + 3, br"\n\^1Old\t\0".to_vec());
        assert_eq!(game.client_name(3).as_deref(), Some("^1Old"));
        // A configstring update is visible on the next read, no rescan needed.
        game.configstrings.insert(CS_PLAYERS + 3, br"\n\New\t\0".to_vec());
        assert_eq!(game.client_name(3).as_deref(), Some("New"));
    }

    #[test]
    fn score_stride_follows_wire_when_mod_guess_does_not_fit() {
        assert_eq!(score_record_stride(true, 3, 4 + 3 * 15), 15);
        assert_eq!(score_record_stride(false, 3, 4 + 3 * 14), 14);
        // Extended records from a server that was not detected as jaPRO.
        assert_eq!(score_record_stride(false, 3, 4 + 3 * 15), 15);
        // Truncated command: fall back to the mod's layout.
        assert_eq!(score_record_stride(true, 20, 4 + 7 * 15), 15);
        assert_eq!(score_record_stride(false, 0, 4), 14);
    }

    #[test]
    #[ignore = "requires JKA_TEST_BASE and demos/cheezyVsource.dm_26"]
    fn cheezy_demo_server_commands_reach_eof() {
        use jka_protocol::{demo::DemoReader, server::{Decoder, Event}};
        let base = std::env::var_os("JKA_TEST_BASE").expect("set JKA_TEST_BASE");
        let mut assets = jka_assets::pk3::AssetSearchPath::open(std::path::Path::new(&base)).unwrap();
        let bytes = assets.read("demos/cheezyVsource.dm_26", 64 * 1024 * 1024).unwrap().unwrap().bytes;
        let mut reader = DemoReader::new(std::io::Cursor::new(bytes));
        let mut decoder = Decoder::new();
        let mut game = ClientGameState::new();
        let mut snapshots = 0;
        let mut saw_72 = false;
        let mut legacy_commands = 0;
        let mut last_time = 0;
        while let Some(record) = reader.next_record().unwrap() {
            for event in decoder.parse_packet(record.sequence, &record.payload).unwrap().events {
                match event {
                    Event::Gamestate { server_command_sequence, .. } => {
                        game.reset_gamestate(&decoder.configstrings, server_command_sequence);
                    }
                    Event::ServerCommand(command) => {
                        if std::str::from_utf8(&command.text).is_err() { legacy_commands += 1; }
                        if command.sequence == 72 {
                            saw_72 = true;
                            println!("COMMAND 72 bytes={:?}", command.text);
                        }
                        game.queue_server_command(command);
                    }
                    Event::Snapshot { .. } => {
                        let snapshot = decoder.latest_snapshot().unwrap();
                        if snapshots == 0 {
                            game.set_initial_snapshot(snapshot).unwrap();
                        } else {
                            game.set_next_snapshot(Some(snapshot)).unwrap();
                            game.transition_snapshot(snapshot.server_time).unwrap();
                        }
                        snapshots += 1;
                        last_time = snapshot.server_time;
                        game.drain_presentation_events();
                        game.drain_event_check_traces();
                    }
                    _ => {}
                }
            }
        }
        println!("DEMO EOF snapshots={snapshots} lastTime={last_time} executedCommand={} legacyCommands={legacy_commands}", game.executed_server_command);
        assert!(saw_72 && legacy_commands > 0 && snapshots > 100);
        assert!(game.executed_server_command > 72);
    }
    use jka_protocol::gamestate::ENTITY_FIELDS;

    fn entity(number: u16, values: &[(&str, u32)]) -> EntityState {
        let mut entity = EntityState { number, fields: [0; ENTITY_FIELDS.len()] };
        for (name, value) in values {
            let index = ENTITY_FIELDS.iter().position(|(candidate, _)| candidate == name).unwrap();
            entity.fields[index] = *value;
        }
        entity
    }

    fn predicted_ps(client: i32, sequence: i32, event0: i32, parm0: i32, event1: i32, parm1: i32) -> PlayerState {
        // Protocol-26 PLAYER_FIELDS indices. The field_i32 assertions make this
        // helper fail loudly if the schema order ever changes underneath it.
        const EVENT_SEQUENCE: usize = 19;
        const EVENTS_0: usize = 27;
        const EVENTS_1: usize = 28;
        const CLIENT_NUM: usize = 43;
        const EVENT_PARMS_1: usize = 60;
        const EVENT_PARMS_0: usize = 65;
        let mut ps = PlayerState::default();
        ps.fields[EVENT_SEQUENCE] = sequence as u32;
        ps.fields[EVENTS_0] = event0 as u32;
        ps.fields[EVENTS_1] = event1 as u32;
        ps.fields[CLIENT_NUM] = client as u32;
        ps.fields[EVENT_PARMS_0] = parm0 as u32;
        ps.fields[EVENT_PARMS_1] = parm1 as u32;
        assert_eq!(ps.field_i32("eventSequence"), Some(sequence));
        assert_eq!(ps.field_i32("events[0]"), Some(event0));
        assert_eq!(ps.field_i32("events[1]"), Some(event1));
        assert_eq!(ps.field_i32("clientNum"), Some(client));
        assert_eq!(ps.field_i32("eventParms[0]"), Some(parm0));
        assert_eq!(ps.field_i32("eventParms[1]"), Some(parm1));
        ps
    }

    #[test]
    fn free_spectator_has_no_predicted_player_presentation() {
        let mut ps = PlayerState::default();
        assert!(presented_player_state_entity(&ps).is_some());
        ps.persistant[PERS_TEAM] = TEAM_SPECTATOR;
        assert!(presented_player_state_entity(&ps).is_none());
    }

    /// `demo2026-10-15_16-49-33.dm_26` recorded client #4 controlling a
    /// rancor with pm_type=4, m_iVehicleNum=0 and frequently eFlags=0.
    /// Vanilla dispatches that predicted player as ET_INVISIBLE, not CG_Player.
    /// Importantly PERS_TEAM is still the playing team, so this must NOT be
    /// conflated with the separate free-spectator team gate.
    #[test]
    fn rancor_control_pm_spectator_predicted_entity_never_dispatches_cg_player() {
        let mut ps = PlayerState::default();
        assert!(ps.set_field_bits("clientNum", 4));
        assert!(ps.set_field_bits("m_iVehicleNum", 0));
        assert!(ps.set_field_bits("eFlags", 0));
        assert!(ps.set_field_bits("pm_type", PM_SPECTATOR as u32));
        ps.stats[0] = 100;
        ps.persistant[PERS_TEAM] = 0; // Still playing, not TEAM_SPECTATOR.

        let entity = presented_player_state_entity(&ps).expect("playing-team player state");
        assert_eq!(entity.number, 4);
        assert_eq!(entity.state.field_i32("eType"), Some(ET_INVISIBLE));
        assert_eq!(entity.entity_type, ET_INVISIBLE);
        assert!(!predicted_player_dispatches_cg_player(&entity));

        // Control released: do not leave the avatar hidden after returning to
        // PM_NORMAL. Vehicle/mounted players remain ordinary ET_PLAYER here.
        assert!(ps.set_field_bits("pm_type", 0));
        let entity = presented_player_state_entity(&ps).unwrap();
        assert_eq!(entity.entity_type, ET_PLAYER);
        assert!(predicted_player_dispatches_cg_player(&entity));
        assert!(ps.set_field_bits("m_iVehicleNum", 112));
        assert!(predicted_player_dispatches_cg_player(
            &presented_player_state_entity(&ps).unwrap()
        ));
    }

    #[test]
    fn intermission_and_gibbed_predicted_player_skip_cg_player() {
        let mut ps = PlayerState::default();
        ps.stats[0] = 100;
        assert!(ps.set_field_bits("pm_type", PM_INTERMISSION as u32));
        let entity = presented_player_state_entity(&ps).unwrap();
        assert_eq!(entity.entity_type, ET_INVISIBLE);
        assert!(!predicted_player_dispatches_cg_player(&entity));

        assert!(ps.set_field_bits("pm_type", 0));
        ps.stats[0] = GIB_HEALTH;
        assert!(!predicted_player_dispatches_cg_player(
            &presented_player_state_entity(&ps).unwrap()
        ));
        ps.stats[0] = GIB_HEALTH + 1;
        assert!(predicted_player_dispatches_cg_player(
            &presented_player_state_entity(&ps).unwrap()
        ));
    }

    #[test]
    fn intermission_entity_suppression_matches_taystjk_dispatch() {
        let presented = |entity_type: i32, npc_class: i32| {
            let state = entity(
                1,
                &[("eType", entity_type as u32), ("NPC_class", npc_class as u32)],
            );
            PresentedEntity {
                number: 1,
                entity_type,
                origin: [0.0; 3],
                angles: [0.0; 3],
                state,
            }
        };

        assert!(suppressed_during_intermission(true, &presented(ET_GENERAL, 0)));
        assert!(suppressed_during_intermission(true, &presented(ET_PLAYER, 0)));
        assert!(suppressed_during_intermission(true, &presented(ET_INVISIBLE, 0)));
        assert!(suppressed_during_intermission(true, &presented(ET_NPC, CLASS_VEHICLE)));
        assert!(!suppressed_during_intermission(true, &presented(ET_NPC, 0)));
        assert!(!suppressed_during_intermission(true, &presented(ET_MOVER, 0)));
        assert!(!suppressed_during_intermission(false, &presented(ET_PLAYER, 0)));
    }

    #[test]
    fn presentation_event_queue_preserves_same_snapshot_discovery_order() {
        let player_state = PlayerState::default();
        let first = entity(70, &[("eType", (ET_EVENTS + EntityEvent::EV_JUMP.as_i32()) as u32)]);
        let second = entity(71, &[("eType", (ET_EVENTS + EntityEvent::EV_ROLL.as_i32()) as u32)]);
        let snapshot = Snapshot {
            server_time: 1_000,
            message_num: 1,
            delta_num: -1,
            snap_flags: 0,
            ping: 0,
            server_command_num: 0,
            area_mask: [0; 32],
            player_state,
            vehicle_player_state: None,
            entities: vec![first, second],
        };

        let mut game = ClientGameState::new();
        game.set_initial_snapshot(&snapshot).unwrap();

        let first = game.pop_presentation_event().expect("first queued event");
        let second = game.pop_presentation_event().expect("second queued event");
        assert_eq!(first.receive_sequence, 1);
        assert_eq!(first.source_entity_num, 70);
        assert_eq!(first.event, EntityEvent::EV_JUMP);
        assert_eq!(second.receive_sequence, 2);
        assert_eq!(second.source_entity_num, 71);
        assert_eq!(second.event, EntityEvent::EV_ROLL);
        assert!(game.pop_presentation_event().is_none());
    }

    fn duel_snapshot(message: i32, raw: i32, parm: i32) -> Snapshot {
        let mut ps = PlayerState::default();
        for (name, value) in [("clientNum", 3), ("duelInProgress", 1), ("duelIndex", 4),
            ("externalEvent", raw), ("externalEventParm", parm)]
        {
            assert!(ps.set_field_bits(name, value as u32));
        }
        Snapshot { server_time: message * 50, message_num: message, delta_num: -1,
            snap_flags: 0, ping: 0, server_command_num: 0, area_mask: [0; 32],
            player_state: ps, vehicle_player_state: None, entities: Vec::new() }
    }

    #[test]
    fn private_duel_combat_events_use_owners_not_temporary_entity_numbers() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(CS_SERVERINFO, br"\gamename\japro 1.4".to_vec());
        game.set_initial_snapshot(&duel_snapshot(1, 0, 0)).unwrap();
        let mut hit = PresentationEvent {
            receive_sequence: 0, predicted_fire_command_time: None,
            source_entity_num: 70, entity_num: 70,
            event: EntityEvent::EV_SABER_HIT,
            raw_event: EntityEvent::EV_SABER_HIT.as_i32(), parm: 1,
            position: [0.0; 3], event_only_entity: true, server_time: 50,
            state: entity(70, &[("otherEntityNum", 4), ("otherEntityNum2", 3)]),
        };
        assert!(!game.duel_hides_combat_event(&hit));
        game.set_presentation_viewer(PresentationViewer::Client(4));
        assert!(!game.duel_hides_combat_event(&hit));
        hit.state = entity(70, &[("otherEntityNum", 4), ("otherEntityNum2", 5)]);
        assert!(game.duel_hides_combat_event(&hit));
        hit.state = entity(70, &[("otherEntityNum", 5), ("otherEntityNum2", 3)]);
        assert!(game.duel_hides_combat_event(&hit));
        hit.event = EntityEvent::EV_PAIN;
        hit.entity_num = 5;
        assert!(game.duel_hides_combat_event(&hit));
        hit.entity_num = 4;
        assert!(!game.duel_hides_combat_event(&hit));
        hit.event = EntityEvent::EV_PLAY_EFFECT;
        hit.entity_num = 70;
        assert!(!game.duel_hides_combat_event(&hit));
    }

    #[test]
    fn japro_missile_owner_controls_wall_impacts_and_client_zero_is_valid() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(CS_SERVERINFO, br"\gamename\japro 1.4".to_vec());
        game.set_initial_snapshot(&duel_snapshot(1, 0, 0)).unwrap();
        let mut e = PresentationEvent {
            receive_sequence: 0, predicted_fire_command_time: None,
            source_entity_num: 70, entity_num: 70,
            event: EntityEvent::EV_MISSILE_MISS,
            raw_event: EntityEvent::EV_MISSILE_MISS.as_i32(), parm: 1,
            position: [0.0; 3], event_only_entity: false, server_time: 50,
            state: entity(70, &[("owner", 3)]),
        };
        assert!(!game.duel_hides_combat_event(&e));
        assert_eq!(game.combat_event_owner_mask(&e), 1 << 3);
        e.state = entity(70, &[("owner", 4)]);
        assert!(!game.duel_hides_combat_event(&e));
        e.state = entity(70, &[("owner", 0)]);
        assert!(game.duel_hides_combat_event(&e));
        assert_eq!(game.combat_event_owner_mask(&e), 1);
        e.state = entity(70, &[("owner", 5)]);
        assert!(game.duel_hides_combat_event(&e));
        game.configstrings.insert(CS_SERVERINFO, br"\gamename\basejk".to_vec());
        assert_eq!(game.missile_combat_owner(&e.state), None);
    }

    #[test]
    fn private_duel_external_event_survives_queue_drain_and_intermediate_snapshots() {
        let mut game = ClientGameState::new();
        let first = duel_snapshot(1, 0, 0);
        game.set_initial_snapshot(&first).unwrap();
        // Actual G_AddEvent(client) shape: externalEvent, empty ring, no local entity.
        let opening = duel_snapshot(2, 0x100 | EntityEvent::EV_PRIVATE_DUEL.as_i32(), 1);
        game.set_next_snapshot(Some(&opening)).unwrap();
        assert_eq!(game.private_duel_state_for_snapshot(&opening).duel_type, 1);
        assert_eq!(game.private_duel_state_for_snapshot(&first).duel_type, 0, "nextSnap preview must not commit");
        game.transition_snapshot(100).unwrap();
        game.drain_presentation_events();
        // No predictor ran while these snapshots were consumed; external event has expired.
        let later = duel_snapshot(3, 0, 0);
        game.set_next_snapshot(Some(&later)).unwrap();
        game.transition_snapshot(150).unwrap();
        let state = game.private_duel_state_for_snapshot(&later);
        assert_eq!((state.client_num, state.duel_type, state.source, state.message_num), (3, 1, "ps-external", 2));
        assert_eq!(state.raw_event, 0x10f);
        assert_eq!(later.player_state.field_i32("eventSequence"), Some(0));
        // A new FF duel can change only the uniqueness bits and eventParm.
        let ff = duel_snapshot(4, 0x200 | EntityEvent::EV_PRIVATE_DUEL.as_i32(), 2);
        game.set_next_snapshot(Some(&ff)).unwrap();
        assert_eq!(game.private_duel_state_for_snapshot(&ff).duel_type, 2);
        assert_eq!(game.private_duel_state_for_snapshot(&later).duel_type, 1);
        game.transition_snapshot(200).unwrap();
        assert_eq!(game.private_duel_state_for_snapshot(&ff).duel_type, 2);
    }

    #[test]
    fn private_duel_end_and_connection_boundaries_clear_retained_type() {
        let mut game = ClientGameState::new();
        let opening = duel_snapshot(1, 0x10f, 1);
        game.set_initial_snapshot(&opening).unwrap();
        let mut ended = duel_snapshot(2, 0x10f, 1); // old opening still in externalEvent
        assert!(ended.player_state.set_field_bits("duelInProgress", 0));
        game.set_next_snapshot(Some(&ended)).unwrap();
        game.transition_snapshot(100).unwrap();
        assert_eq!(game.private_duel_state_for_snapshot(&ended).duel_type, 0, "stale event must not revive ended duel");
        let cancelled = duel_snapshot(3, 0x20f, 0);
        game.set_next_snapshot(Some(&cancelled)).unwrap();
        game.transition_snapshot(150).unwrap();
        assert_eq!(game.private_duel_state_for_snapshot(&cancelled).duel_type, 0);
        game.set_initial_snapshot(&opening).unwrap();
        let mut followed = duel_snapshot(2, 0, 0);
        assert!(followed.player_state.set_field_bits("clientNum", 4));
        assert_eq!(game.private_duel_state_for_snapshot(&followed).duel_type, 0);
        let mut restarted = duel_snapshot(2, 0, 0);
        restarted.snap_flags ^= SNAPFLAG_SERVERCOUNT;
        assert_eq!(game.private_duel_state_for_snapshot(&restarted).duel_type, 0);
        game.reset_gamestate(&BTreeMap::new(), 0);
        game.set_initial_snapshot(&duel_snapshot(1, 0, 0)).unwrap();
        assert_eq!(game.private_duel.duel_type, 0);
    }

    #[test]
    fn private_duel_countdown_and_player_event_entity_use_authoritative_owner() {
        let mut game = ClientGameState::new();
        let mut opening = duel_snapshot(1, 0x10f, 1);
        assert!(opening.player_state.set_field_bits("duelInProgress", 0));
        game.set_initial_snapshot(&opening).unwrap();
        let mut countdown = duel_snapshot(2, 0, 0);
        assert!(countdown.player_state.set_field_bits("duelInProgress", 0));
        game.set_next_snapshot(Some(&countdown)).unwrap();
        game.transition_snapshot(100).unwrap();
        assert_eq!(game.private_duel.duel_type, 1);
        let mut snapshot = duel_snapshot(3, 0, 0);
        snapshot.entities = vec![entity(70, &[
            ("eType", (ET_EVENTS + EntityEvent::EV_PRIVATE_DUEL.as_i32()) as u32),
            ("eFlags", EF_PLAYER_EVENT as u32), ("otherEntityNum", 3), ("eventParm", 2),
        ])];
        game.set_next_snapshot(Some(&snapshot)).unwrap();
        game.transition_snapshot(150).unwrap();
        game.drain_presentation_events();
        assert_eq!((game.private_duel.duel_type, game.private_duel.source_entity), (2, 70));
        let mut other = duel_snapshot(4, 0, 0);
        other.entities = vec![entity(71, &[
            ("eType", (ET_EVENTS + EntityEvent::EV_PRIVATE_DUEL.as_i32()) as u32),
            ("eFlags", EF_PLAYER_EVENT as u32), ("otherEntityNum", 4), ("eventParm", 1),
        ])];
        game.set_next_snapshot(Some(&other)).unwrap();
        game.transition_snapshot(200).unwrap();
        assert_eq!(game.private_duel.duel_type, 2, "other player's duel cannot change local prediction");
    }

    #[test]
    fn predicted_events_share_the_same_monotonic_receive_queue() {
        let mut game = ClientGameState::new();
        let old = predicted_ps(3, 0, 0, 0, 0, 0);
        let next = predicted_ps(
            3,
            2,
            EntityEvent::EV_JUMP.as_i32(),
            7,
            EntityEvent::EV_ROLL.as_i32(),
            9,
        );

        game.transition_predicted_player_state(&next, &old, 1_000).unwrap();
        let first = game.pop_presentation_event().expect("first predicted event");
        let second = game.pop_presentation_event().expect("second predicted event");
        assert_eq!((first.receive_sequence, first.event, first.parm), (1, EntityEvent::EV_JUMP, 7));
        assert_eq!((second.receive_sequence, second.event, second.parm), (2, EntityEvent::EV_ROLL, 9));
        assert!(game.pop_presentation_event().is_none());
    }

    #[test]
    fn snapshot_death_event_is_delivered_by_normal_prediction_transition() {
        let mut game = ClientGameState::new();
        let old = predicted_ps(3, 0, 0, 0, 0, 0);
        let mut death = old.clone();
        let raw_death = 0x100 | EntityEvent::EV_DEATH2.as_i32();
        assert!(death.set_field_bits("externalEvent", raw_death as u32));
        game.queue_snapshot_playerstate_external_event(&death, &old, 1_000, false);
        // No sound is dispatched from the snapshot transition itself.
        assert!(game.drain_presentation_events().is_empty());
        // A later prediction can be based on a snapshot where externalEvent
        // has already cleared. The queued event still reaches CHAN_VOICE.
        game.transition_predicted_player_state(&old, &old, 1_016).unwrap();
        let received = game.drain_presentation_events();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].event, EntityEvent::EV_DEATH2);
        assert_eq!(received[0].raw_event, raw_death);
        assert_eq!(received[0].server_time, 1_000);
        game.transition_predicted_player_state(&old, &old, 1_024).unwrap();
        assert!(game.drain_presentation_events().is_empty());
    }

    #[test]
    fn multiple_snapshot_external_events_survive_one_prediction_frame() {
        let mut game = ClientGameState::new();
        let base = predicted_ps(3, 0, 0, 0, 0, 0);
        let mut first = base.clone();
        first.set_field_bits("externalEvent", (0x100 | EntityEvent::EV_DEATH1.as_i32()) as u32);
        let mut clear = first.clone();
        clear.set_field_bits("externalEvent", 0);
        let mut second = clear.clone();
        second.set_field_bits("externalEvent", (0x200 | EntityEvent::EV_DEATH3.as_i32()) as u32);
        game.queue_snapshot_playerstate_external_event(&first, &base, 1_000, false);
        game.queue_snapshot_playerstate_external_event(&clear, &first, 1_008, false);
        game.queue_snapshot_playerstate_external_event(&second, &clear, 1_016, false);
        // Predictable movement and both death voices are resolved by one path.
        let jump = predicted_ps(3, 1, EntityEvent::EV_JUMP.as_i32(), 0, 0, 0);
        game.transition_predicted_player_state(&jump, &base, 1_024).unwrap();
        let received = game.drain_presentation_events();
        assert_eq!(received.len(), 3);
        assert_eq!(received.iter().map(|ev| ev.event).collect::<Vec<_>>(), vec![
            EntityEvent::EV_DEATH1, EntityEvent::EV_DEATH3, EntityEvent::EV_JUMP,
        ]);
        assert_eq!((received[0].server_time, received[1].server_time), (1_000, 1_016));
    }

    #[test]
    fn early_predicted_external_event_is_not_replayed_when_snapshot_arrives() {
        let mut game = ClientGameState::new();
        let old = predicted_ps(3, 0, 0, 0, 0, 0);
        let mut death = old.clone();
        death.set_field_bits("externalEvent", (0x100 | EntityEvent::EV_DEATH2.as_i32()) as u32);
        // OpenJK prediction may run from nextSnap before it is committed.
        game.transition_predicted_player_state(&death, &old, 1_000).unwrap();
        assert_eq!(game.drain_presentation_events().len(), 1);
        game.queue_snapshot_playerstate_external_event(&death, &old, 1_008, false);
        game.transition_predicted_player_state(&death, &old, 1_016).unwrap();
        assert!(game.drain_presentation_events().is_empty());
        let mut clear = death.clone();
        clear.set_field_bits("externalEvent", 0);
        game.queue_snapshot_playerstate_external_event(&clear, &death, 1_024, false);
        // Repeating the same raw event after an authoritative zero is new.
        game.queue_snapshot_playerstate_external_event(&death, &clear, 1_032, false);
        game.flush_snapshot_playerstate_external_events().unwrap();
        assert_eq!(game.drain_presentation_events().len(), 1);
    }

    #[test]
    fn predicted_external_event_jitter_does_not_repeat_death_voice() {
        let mut game = ClientGameState::new();
        let old = predicted_ps(3, 0, 0, 0, 0, 0);
        let mut death = old.clone();
        death.set_field_bits("externalEvent", (0x100 | EntityEvent::EV_DEATH1.as_i32()) as u32);
        game.transition_predicted_player_state(&death, &old, 1_000).unwrap();
        assert_eq!(game.drain_presentation_events().len(), 1);
        // Re-prediction may temporarily revert to the earlier snapshot;
        // only a snapshot-owned zero can allow the voice again.
        game.transition_predicted_player_state(&old, &death, 1_008).unwrap();
        game.transition_predicted_player_state(&death, &old, 1_016).unwrap();
        assert!(game.drain_presentation_events().is_empty());
        game.transition_snapshot_player_state(&old, &death, 1_024).unwrap();
        game.transition_predicted_player_state(&death, &old, 1_032).unwrap();
        assert_eq!(game.drain_presentation_events().len(), 1);
    }

    #[test]
    fn missing_prediction_frame_still_flushes_authoritative_death() {
        let mut game = ClientGameState::new();
        let old = predicted_ps(3, 0, 0, 0, 0, 0);
        let mut death = old.clone();
        death.set_field_bits("externalEvent", (0x200 | EntityEvent::EV_DEATH1.as_i32()) as u32);
        game.queue_snapshot_playerstate_external_event(&death, &old, 1_000, false);
        game.flush_snapshot_playerstate_external_events().unwrap();
        assert_eq!(game.drain_presentation_events().len(), 1);
        game.transition_predicted_player_state(&death, &old, 1_008).unwrap();
        assert!(game.drain_presentation_events().is_empty());
        // Follow-client and server restart boundaries must not retain queued audio.
        game.queue_snapshot_playerstate_external_event(&death, &old, 1_016, false);
        game.queue_snapshot_playerstate_external_event(&old, &death, 1_024, true);
        game.flush_snapshot_playerstate_external_events().unwrap();
        assert!(game.drain_presentation_events().is_empty());
    }

    #[test]
    fn predicted_player_event_is_emitted_once_from_committed_transition() {
        let mut game = ClientGameState::new();
        let old = predicted_ps(3, 0, 0, 0, 0, 0);
        let next = predicted_ps(3, 1, EntityEvent::EV_JUMP.as_i32(), 7, 0, 0);

        game.transition_predicted_player_state(&next, &old, 1_000).unwrap();
        let events = game.drain_presentation_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event, EntityEvent::EV_JUMP);
        assert_eq!(events[0].parm, 7);

        // Re-presenting the same committed state must not replay its event.
        game.transition_predicted_player_state(&next, &next, 1_008).unwrap();
        assert!(game.drain_presentation_events().is_empty());
    }

    #[test]
    fn reprediction_jitter_does_not_replay_a_played_event() {
        let mut game = ClientGameState::new();
        let base = predicted_ps(3, 0, 0, 0, 0, 0);
        let stepped = predicted_ps(3, 1, EntityEvent::EV_STEP_8.as_i32(), 0, 0, 0);
        game.transition_predicted_player_state(&stepped, &base, 1_000).unwrap();
        assert_eq!(game.drain_presentation_events().len(), 1);

        // The next provisional command does not reproduce the event, the one
        // after does again: the presented state flickers, the event played once.
        game.transition_predicted_player_state(&base, &stepped, 1_004).unwrap();
        game.transition_predicted_player_state(&stepped, &base, 1_008).unwrap();
        assert!(game.drain_presentation_events().is_empty());
    }

    #[test]
    fn changed_predicted_event_replaces_ring_without_double_dispatch() {
        let mut game = ClientGameState::new();
        let old = predicted_ps(3, 0, 0, 0, 0, 0);
        let first = predicted_ps(3, 1, EntityEvent::EV_JUMP.as_i32(), 1, 0, 0);
        game.transition_predicted_player_state(&first, &old, 1_000).unwrap();
        let first_events = game.drain_presentation_events();
        assert_eq!(first_events.len(), 1);
        assert_eq!(first_events[0].event, EntityEvent::EV_JUMP);

        // Same eventSequence, but replay/authority corrected the recent slot.
        let corrected = predicted_ps(3, 1, EntityEvent::EV_ROLL.as_i32(), 3, 0, 0);
        game.transition_predicted_player_state(&corrected, &first, 1_008).unwrap();
        let corrected_events = game.drain_presentation_events();
        assert_eq!(corrected_events.len(), 1);
        assert_eq!(corrected_events[0].event, EntityEvent::EV_ROLL);
        assert_eq!(corrected_events[0].parm, 3);

        game.transition_predicted_player_state(&corrected, &corrected, 1_016).unwrap();
        assert!(game.drain_presentation_events().is_empty());
    }

    #[test]
    fn corrected_event_is_recognized_when_joining_at_a_nonzero_event_sequence() {
        // Connecting mid-session starts the playerState well past zero. The
        // ring is written at the absolute index, so the marker that guards
        // `check_changed_predictable_events` has to be absolute too, or every
        // correction in the session is skipped.
        let mut game = ClientGameState::new();
        game.set_predicted_event_correction(true);
        let old = predicted_ps(3, 300, 0, 0, 0, 0);
        let played = predicted_ps(
            3,
            302,
            EntityEvent::EV_JUMP.as_i32(),
            1,
            EntityEvent::EV_ROLL.as_i32(),
            2,
        );
        game.transition_predicted_player_state(&played, &old, 1_000).unwrap();
        assert_eq!(game.drain_presentation_events().len(), 2);

        // A replay swapped the event at absolute index 300. The sequence number
        // did not move and `ops` already carries the correction, so only the
        // stored ring can still see it.
        let corrected = predicted_ps(
            3,
            302,
            EntityEvent::EV_STEP_8.as_i32(),
            5,
            EntityEvent::EV_ROLL.as_i32(),
            2,
        );
        game
            .transition_predicted_player_state(&corrected, &corrected, 1_008)
            .unwrap();
        let events = game.drain_presentation_events();
        assert_eq!(events.len(), 1);
        assert_eq!((events[0].event, events[0].parm), (EntityEvent::EV_STEP_8, 5));

        game
            .transition_predicted_player_state(&corrected, &corrected, 1_016)
            .unwrap();
        assert!(game.drain_presentation_events().is_empty());
    }

    #[test]
    fn event_sequence_regression_then_recovery_keeps_the_corrected_event() {
        // A prediction miss can replay fewer events, dropping eventSequence,
        // and the next replay can put a different event back at the same
        // absolute index. `predicted_event_high` suppresses the identical
        // replay; only the ring comparison can tell the changed one apart.
        let mut game = ClientGameState::new();
        game.set_predicted_event_correction(true);
        let old = predicted_ps(3, 10, 0, 0, 0, 0);
        let played = predicted_ps(
            3,
            12,
            EntityEvent::EV_JUMP.as_i32(),
            1,
            EntityEvent::EV_ROLL.as_i32(),
            2,
        );
        game.transition_predicted_player_state(&played, &old, 1_000).unwrap();
        assert_eq!(game.drain_presentation_events().len(), 2);

        // Regression: the replay no longer produces those events.
        let regressed = predicted_ps(3, 10, 0, 0, 0, 0);
        game
            .transition_predicted_player_state(&regressed, &played, 1_008)
            .unwrap();
        assert!(game.drain_presentation_events().is_empty());

        // Recovery with a different event at index 10 and the same event at
        // index 11: exactly one dispatch, and no replay of the unchanged one.
        let recovered = predicted_ps(
            3,
            12,
            EntityEvent::EV_STEP_8.as_i32(),
            7,
            EntityEvent::EV_ROLL.as_i32(),
            2,
        );
        game
            .transition_predicted_player_state(&recovered, &regressed, 1_016)
            .unwrap();
        let events = game.drain_presentation_events();
        assert_eq!(events.len(), 1);
        assert_eq!((events[0].event, events[0].parm), (EntityEvent::EV_STEP_8, 7));
    }

    #[test]
    fn correction_gate_is_off_until_cg_correctpredictedevents_is_set() {
        // Raven/OpenJK parity: a changed event at an already played absolute
        // index is left alone unless the gate is explicitly enabled.
        let mut game = ClientGameState::new();
        let old = predicted_ps(3, 300, 0, 0, 0, 0);
        let played = predicted_ps(3, 302, EntityEvent::EV_JUMP.as_i32(), 1, 0, 0);
        game.transition_predicted_player_state(&played, &old, 1_000).unwrap();
        assert_eq!(game.drain_presentation_events().len(), 1);

        let corrected = predicted_ps(3, 302, EntityEvent::EV_STEP_8.as_i32(), 5, 0, 0);
        game
            .transition_predicted_player_state(&corrected, &corrected, 1_008)
            .unwrap();
        assert!(game.drain_presentation_events().is_empty());

        // Same state, gate on: the stored ring entry is now corrected once.
        game.set_predicted_event_correction(true);
        game
            .transition_predicted_player_state(&corrected, &corrected, 1_016)
            .unwrap();
        let events = game.drain_presentation_events();
        assert_eq!(events.len(), 1);
        assert_eq!((events[0].event, events[0].parm), (EntityEvent::EV_STEP_8, 5));
    }

    #[test]
    fn predicted_transition_does_not_leak_events_across_followed_clients() {
        let mut game = ClientGameState::new();
        let old = predicted_ps(2, 0, 0, 0, 0, 0);
        let next = predicted_ps(4, 1, EntityEvent::EV_JUMP.as_i32(), 0, 0, 0);
        game.transition_predicted_player_state(&next, &old, 1_000).unwrap();
        assert!(game.drain_presentation_events().is_empty());
    }

    #[test]
    fn trajectory_linear_matches_openjk_units() {
        let tr = Trajectory {
            kind: TR_LINEAR,
            time: 1_000,
            duration: 0,
            base: [10.0, 20.0, 30.0],
            delta: [100.0, -50.0, 20.0],
        };
        assert_eq!(evaluate_trajectory(tr, 1_500).unwrap(), [60.0, -5.0, 40.0]);
    }

    #[test]
    fn configstring_resources_use_protocol_ranges() {
        let mut cg = ClientGameState::new();
        cg.configstrings
            .insert(CS_MODELS + 7, b"models/map_objects/test.md3".to_vec());
        cg.configstrings
            .insert(CS_SOUNDS + 3, b"sound/test.wav".to_vec());
        cg.configstrings
            .insert(CS_EFFECTS + 2, b"effects/test.efx".to_vec());
        assert_eq!(cg.model_qpath(7).as_deref(), Some("models/map_objects/test.md3"));
        // MVSDK's misc_shield_floor_unit includes a leading slash in
        // CS_MODELS. It is a virtual root, not part of the PK3 asset name.
        cg.configstrings.insert(
            CS_MODELS + 8,
            b"/models/items/a_shield_converter.md3".to_vec(),
        );
        assert_eq!(
            cg.model_qpath(8).as_deref(),
            Some("models/items/a_shield_converter.md3"),
        );
        assert_eq!(
            cg.configstring(CS_MODELS + 8),
            Some(b"/models/items/a_shield_converter.md3".as_slice()),
        );
        assert_eq!(cg.sound_qpath(3).as_deref(), Some("sound/test.wav"));
        assert_eq!(cg.effect_qpath(2).as_deref(), Some("effects/test.efx"));
        assert!(cg.model_qpath(0).is_none());
    }

    #[test]
    fn initial_weather_effect_configstrings_queue_renderer_commands() {
        let mut cg = ClientGameState::new();
        let mut configstrings = BTreeMap::new();
        configstrings.insert(CS_EFFECTS + 1, b"*rain".to_vec());
        configstrings.insert(CS_EFFECTS + 2, b"effects/test.efx".to_vec());
        configstrings.insert(CS_EFFECTS + 3, b"*constantwind ( 100 200 0 )".to_vec());
        cg.reset_gamestate(&configstrings, 0);
        assert_eq!(
            cg.drain_world_effect_commands(),
            vec![
                "die".to_owned(),
                "rain".to_owned(),
                "constantwind ( 100 200 0 )".to_owned(),
            ]
        );
    }

    #[test]
    fn runtime_weather_effect_configstring_uses_same_renderer_command_path() {
        let mut cg = ClientGameState::new();
        cg.set_configstring(CS_EFFECTS + 4, b"*heavyrain".to_vec());
        assert_eq!(cg.drain_world_effect_commands(), vec!["heavyrain".to_owned()]);

        cg.set_configstring(CS_EFFECTS + 4, b"effects/not_weather.efx".to_vec());
        assert!(cg.drain_world_effect_commands().is_empty());
    }

    #[test]
    fn entity_event_is_emitted_once_and_masks_sequence_bits() {
        let mut cent = CEntity::default();
        let state = entity(
            12,
            &[
                ("eType", ET_GENERAL as u32),
                ("event", (0x200 | EntityEvent::EV_DISRUPTOR_SNIPER_MISS.as_i32()) as u32),
                ("eventParm", 9),
            ],
        );
        let outcome = check_entity_event(&mut cent, &state, 1000).unwrap();
        assert_eq!(outcome.trace.disposition, EventCheckDisposition::Accepted);
        let event = outcome.event.unwrap();
        assert_eq!(event.event, EntityEvent::EV_DISRUPTOR_SNIPER_MISS);
        assert_eq!(event.raw_event, 0x200 | EntityEvent::EV_DISRUPTOR_SNIPER_MISS.as_i32());
        assert_eq!(event.parm, 9);
        let duplicate = check_entity_event(&mut cent, &state, 1000).unwrap();
        assert!(duplicate.event.is_none());
        assert_eq!(duplicate.trace.disposition, EventCheckDisposition::Duplicate);
    }

    #[test]
    fn player_event_entity_reports_other_entity_num() {
        let mut cent = CEntity::default();
        let state = entity(
            70,
            &[
                ("eType", (ET_EVENTS + EntityEvent::EV_WATER_CLEAR.as_i32()) as u32),
                ("eFlags", EF_PLAYER_EVENT as u32),
                ("otherEntityNum", 4),
            ],
        );
        let outcome = check_entity_event(&mut cent, &state, 2500).unwrap();
        assert_eq!(outcome.trace.disposition, EventCheckDisposition::Accepted);
        let event = outcome.event.unwrap();
        assert!(event.event_only_entity);
        assert_eq!(event.source_entity_num, 70);
        assert_eq!(event.entity_num, 4);
        assert_eq!(event.event, EntityEvent::EV_WATER_CLEAR);
        let duplicate = check_entity_event(&mut cent, &state, 2500).unwrap();
        assert!(duplicate.event.is_none());
        assert_eq!(duplicate.trace.disposition, EventCheckDisposition::Duplicate);
    }

    fn swoop_snapshot(time: i32, x: f32, yaw: f32) -> Snapshot {
        let mut ps = PlayerState::default();
        ps.set_field_bits("clientNum", 2);
        ps.set_field_bits("m_iVehicleNum", 173);
        ps.set_field_bits("origin[0]", x.to_bits());
        ps.set_field_bits("origin[2]", 2.8f32.to_bits());
        let mut vps = PlayerState::default();
        vps.set_field_bits("clientNum", 173);
        vps.set_field_bits("origin[0]", x.to_bits());
        vps.set_field_bits("viewangles[1]", yaw.to_bits());
        vps.set_field_bits("velocity[0]", 1600.0f32.to_bits());
        let mut swoop = entity(173, &[("eType", ET_NPC as u32),
            ("NPC_class", CLASS_VEHICLE as u32), ("owner", 2),
            ("modelindex", 7), ("iModelScale", 120), ("legsAnim", 42),
            ("pos.trType", TR_LINEAR_STOP as u32), ("pos.trTime", (time - 25) as u32),
            ("pos.trDuration", 50), ("pos.trBase[0]", x.to_bits()),
            ("pos.trDelta[0]", 1600.0f32.to_bits())]);
        set_entity_vec3(&mut swoop, "apos.trBase", [0.0, yaw, 0.0]);
        Snapshot { server_time: time, message_num: time, delta_num: -1,
            snap_flags: 0, ping: 0, server_command_num: 0, area_mask: [0; 32],
            player_state: ps, vehicle_player_state: Some(vps), entities: vec![swoop] }
    }

    #[test]
    fn piloted_swoop_uses_vps_once_and_preserves_packet_metadata() {
        let first = swoop_snapshot(100, 0.0, 350.0);
        let next = swoop_snapshot(125, 40.0, 10.0);
        let mut cg = ClientGameState::new();
        cg.set_initial_snapshot(&first).unwrap();
        cg.set_next_snapshot(Some(&next)).unwrap();
        for smooth in [false, true] {
            let presented = cg.present_entities_at_with_smoothing(112.5, smooth).unwrap();
            assert_eq!(presented.len(), 1);
            let vehicle = &presented[0];
            let rider = player_state::interpolate_player_state_at(&first, Some(&next), 112.5);
            assert_eq!(vehicle.origin, [20.0, 0.0, 0.0]);
            assert_eq!(vehicle.origin[0], rider.field_f32("origin[0]").unwrap());
            assert!(vehicle.angles[1].rem_euclid(360.0).abs() < 0.001);
            assert_eq!(vehicle.state.field_i32("pos.trType"), Some(TR_INTERPOLATE));
            // BG_PlayerStateToEntityState leaves these packet fields alone...
            for field in ["modelindex", "owner", "NPC_class"] {
                assert_eq!(vehicle.state.field_i32(field), first.entities[0].field_i32(field));
            }
            // ...and writes these from the vehicle playerState.
            for field in ["iModelScale", "legsAnim"] {
                assert_eq!(vehicle.state.field_i32(field), Some(0));
            }
            assert_eq!(cg.entity_state(173).unwrap().field_i32("pos.trType"), Some(TR_LINEAR_STOP));
        }
        cg.set_next_snapshot(None).unwrap();
        assert_eq!(cg.present_entities(160).unwrap()[0].origin[0], 0.0);
    }

    #[test]
    fn piloted_swoop_rejects_wrong_owner_and_holds_on_mount_change_or_teleport() {
        let first = swoop_snapshot(100, 0.0, 0.0);
        let mut next = swoop_snapshot(125, 40.0, 0.0);
        next.player_state.set_field_bits("m_iVehicleNum", 0);
        assert_eq!(presented_piloted_vehicle(&first, Some(&next), &first.entities[0], 112.5).unwrap().origin[0], 0.0);
        next = swoop_snapshot(125, 40.0, 0.0);
        next.player_state.set_field_bits("eFlags", EF_TELEPORT_BIT as u32);
        assert_eq!(presented_piloted_vehicle(&first, Some(&next), &first.entities[0], 112.5).unwrap().origin[0], 0.0);
        let mut passenger = first.clone();
        set_entity_i32(&mut passenger.entities[0], "owner", 3);
        assert!(presented_piloted_vehicle(&passenger, None, &passenger.entities[0], 100.0).is_none());
        let mut missing = first.clone();
        missing.vehicle_player_state = None;
        assert!(presented_piloted_vehicle(&missing, None, &missing.entities[0], 100.0).is_none());
    }

    #[test]
    fn set_next_snap_disables_interpolation_on_teleport_toggle() {
        let first_entity = entity(4, &[("eType", ET_PLAYER as u32), ("eFlags", 0)]);
        let next_entity = entity(4, &[("eType", ET_PLAYER as u32), ("eFlags", EF_TELEPORT_BIT as u32)]);
        let player_state = jka_protocol::server::PlayerState::default();
        let first = Snapshot {
            server_time: 100,
            message_num: 1,
            delta_num: -1,
            snap_flags: 0,
            ping: 0,
            server_command_num: 0,
            area_mask: [0; 32],
            player_state: player_state.clone(),
            vehicle_player_state: None,
            entities: vec![first_entity],
        };
        let next = Snapshot { server_time: 133, message_num: 2, entities: vec![next_entity], ..first.clone() };
        let mut cg = ClientGameState::new();
        cg.set_initial_snapshot(&first).unwrap();
        cg.set_next_snapshot(Some(&next)).unwrap();
        assert!(!cg.entities[4].interpolate);
    }

    #[test]
    fn non_finite_remote_entity_is_skipped_until_a_valid_snapshot_arrives() {
        let bad = entity(4, &[("eType", ET_PLAYER as u32), ("pos.trBase[0]", f32::NAN.to_bits())]);
        let good = entity(5, &[("eType", ET_PLAYER as u32)]);
        let first = Snapshot {
            server_time: 100, message_num: 1, delta_num: -1, snap_flags: 0, ping: 0,
            server_command_num: 0, area_mask: [0; 32], player_state: PlayerState::default(),
            vehicle_player_state: None, entities: vec![bad, good],
        };
        let mut game = ClientGameState::new();
        game.set_initial_snapshot(&first).unwrap();
        let presented = game.present_entities(100).unwrap();
        assert_eq!(presented.iter().map(|entity| entity.number).collect::<Vec<_>>(), vec![5]);
        assert!(game.current_snapshot().unwrap().entities[0].field_f32("pos.trBase[0]").unwrap().is_nan());
        let next = Snapshot {
            server_time: 133, message_num: 2,
            entities: vec![entity(4, &[("eType", ET_PLAYER as u32), ("eFlags", EF_TELEPORT_BIT as u32)])],
            ..first
        };
        game.set_next_snapshot(Some(&next)).unwrap();
        game.transition_snapshot(133).unwrap();
        assert_eq!(game.present_entities(133).unwrap()[0].number, 4);
    }
}

#[cfg(test)]
mod client_info_tests {
    use super::*;
    use jka_protocol::gamestate::ENTITY_FIELDS;

    fn npc_entity(number: u16, modelindex: i32) -> EntityState {
        let mut entity = EntityState {
            number,
            fields: [0; ENTITY_FIELDS.len()],
        };
        let model_index = ENTITY_FIELDS
            .iter()
            .position(|(name, _)| name == &"modelindex")
            .expect("protocol-26 modelindex field");
        entity.fields[model_index] = modelindex as u32;
        entity
    }

    #[test]
    fn npc_model_request_preserves_exact_configstring_glm_without_player_fallback() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(
            CS_MODELS + 17,
            b"models/players/wampa/model.glm".to_vec(),
        );
        let request = game.npc_model_request(&npc_entity(80, 17)).unwrap();
        assert_eq!(request.model_qpath, "models/players/wampa/model.glm");
        assert_eq!(request.skin_qpath, None);
        assert_eq!(request.client_info.model_name, "wampa");
        assert_eq!(request.client_info.skin_name, "default");
    }

    #[test]
    fn npc_model_request_matches_taystjk_appended_skin_rules() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(
            CS_MODELS + 18,
            b"models/players/wampa/model.glm*red".to_vec(),
        );
        game.configstrings.insert(
            CS_MODELS + 19,
            b"models/players/jedi_hm/model.glm*head_a1|torso_a1|lower_a1".to_vec(),
        );

        let ordinary = game.npc_model_request(&npc_entity(81, 18)).unwrap();
        assert_eq!(
            ordinary.skin_qpath.as_deref(),
            Some("models/players/wampa/model_red.skin")
        );
        let multipart = game.npc_model_request(&npc_entity(82, 19)).unwrap();
        assert_eq!(
            multipart.skin_qpath.as_deref(),
            Some("models/players/jedi_hm/|head_a1|torso_a1|lower_a1")
        );
    }

    #[test]
    fn plugin_disable_black_saber_clamps_only_black_to_orange() {
        use crate::japro_cg::plugin_disable;

        assert_eq!(apply_plugin_saber_color(SABER_BLACK, 0), SABER_BLACK);
        assert_eq!(
            apply_plugin_saber_color(SABER_BLACK, plugin_disable::BLACK_SABERS_DISABLE),
            1
        );
        assert_eq!(
            apply_plugin_saber_color(2, plugin_disable::BLACK_SABERS_DISABLE),
            2
        );
    }

    #[test]
    fn missing_model_fallback_uses_gender_and_gametype_without_changing_identity() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(
            CS_PLAYERS + 2,
            br"\n\Opponent\t\2\ds\f\model\missing/blue\st\dual_2\st2\none".to_vec(),
        );
        let info = game.client_info(2, &[]).unwrap();
        let fallback = info.missing_model_fallback();
        assert_eq!(fallback.model_cvar(), "jan");
        assert_eq!(fallback.client_num, 2);
        assert_eq!(fallback.name, "Opponent");
        assert_eq!(fallback.saber_name, "dual_2");
        assert_eq!(fallback.saber2_name, "none");
        assert_eq!(info.model_cvar(), "missing/blue");

        game.configstrings.insert(CS_SERVERINFO, br"\g_gametype\6".to_vec());
        let mut info = game.client_info(2, &[]).unwrap();
        assert_eq!(info.missing_model_fallback().model_cvar(), "jan/blue");
        info.female = false;
        assert_eq!(info.missing_model_fallback().model_cvar(), "kyle/blue");
        info.gametype = 3; // Duel is not a team mode, even with a team hint.
        assert_eq!(info.missing_model_fallback().model_cvar(), "kyle");
    }

    #[test]
    fn ui_portrait_request_preserves_the_team_for_skin_validation() {
        let mut info = ClientInfo::solo_model("night elf/blue");
        info.gametype = 8; // JK2 CTF
        info.team = TEAM_RED;
        assert_eq!(info.model_icon_key(),
            "@team-model-icon\tnight elf\tblue\t1\t8\t0");
        let fallback = info.missing_model_fallback();
        assert_eq!(fallback.model_icon_key(),
            "@team-model-icon\tkyle\tblue\t1\t8\t0");
    }

    #[test]
    fn new_client_info_model_and_skin_match_openjk_split() {
        let mut game = ClientGameState::new();
        game.configstrings.insert(
            CS_PLAYERS,
            br"\n\Player\t\1\model\jedi_hm/head_a1|torso_a1|lower_a1".to_vec(),
        );
        let info = game.client_info(0, &[]).unwrap();
        assert_eq!(info.model_name, "jedi_hm");
        assert_eq!(info.skin_name, "head_a1|torso_a1|lower_a1");
    }

    #[test]
    fn compact_force_model_parses_single_and_team_split_forms() {
        assert!(ForcedPlayerModels::parse("0").unwrap().is_none());
        let all = ForcedPlayerModels::parse("kyle").unwrap().unwrap();
        assert_eq!(all.ally, "kyle");
        assert_eq!(all.enemy, "kyle");
        assert!(!all.split);
        assert_eq!(all.serialize(), "kyle");
        let split = ForcedPlayerModels::parse("rebel/default,stormtrooper/default").unwrap().unwrap();
        assert_eq!(split.ally, "rebel/default");
        assert_eq!(split.enemy, "stormtrooper/default");
        assert!(split.split);
        assert_eq!(split.serialize(), "rebel/default,stormtrooper/default");
        assert_eq!(ForcedPlayerModels::parse("kyle,kyle").unwrap().unwrap().serialize(), "kyle,kyle");
        assert!(ForcedPlayerModels::parse("rebel,,stormtrooper").is_err());
        assert!(ForcedPlayerModels::parse("/default").is_err());
        assert!(ForcedPlayerModels::parse("kyle/").is_err());
    }

    #[test]
    fn compact_force_model_uses_team_relation_and_preserves_viewer_model() {
        let forced = ForcedPlayerModels::parse("rebel,stormtrooper").unwrap().unwrap();
        let viewer = ClientInfo { client_num: 1, team: 1, gametype: 6, ..ClientInfo::solo_kyle() };
        let ally = ClientInfo { client_num: 2, team: 1, gametype: 6, skin_name: "red".to_owned(), ..ClientInfo::solo_kyle() };
        let enemy = ClientInfo { client_num: 3, team: 2, gametype: 6, skin_name: "blue".to_owned(), ..ClientInfo::solo_kyle() };
        let mut preserved_viewer = viewer.clone();
        forced.apply_to(&mut preserved_viewer, Some(&viewer));
        assert_eq!(preserved_viewer.model_cvar(), "kyle");

        let mut forced_ally = ally;
        forced.apply_to(&mut forced_ally, Some(&viewer));
        assert_eq!(forced_ally.model_cvar(), "rebel/red");

        let mut forced_enemy = enemy;
        forced.apply_to(&mut forced_enemy, Some(&viewer));
        assert_eq!(forced_enemy.model_cvar(), "stormtrooper/blue");

        let mut ffa_enemy = ClientInfo { client_num: 4, team: 0, gametype: 0, ..ClientInfo::solo_kyle() };
        forced.apply_to(&mut ffa_enemy, Some(&viewer));
        assert_eq!(ffa_enemy.model_cvar(), "stormtrooper");
    }

    #[test]
    fn team_skin_validation_matches_openjk_fallbacks() {
        let mut skin = "default".to_owned();
        assert_eq!(validate_skin_for_team("kyle", &mut skin, TEAM_RED, |_| true), None);
        assert_eq!(skin, "red");

        let mut skin = "custom".to_owned();
        assert_eq!(validate_skin_for_team("reelo", &mut skin, TEAM_BLUE, |path| {
            path.ends_with("model_custom_blue.skin")
        }), None);
        assert_eq!(skin, "custom_blue");

        let mut skin = "rgb_default".to_owned();
        assert_eq!(
            validate_skin_for_team("custom", &mut skin, TEAM_BLUE, |_| false),
            Some([0, 0, 255])
        );
        assert_eq!(skin, "rgb_default");

        let mut skin = "head_a1|torso_a1|lower_a1".to_owned();
        assert_eq!(
            validate_skin_for_team("jedi_hm", &mut skin, TEAM_RED, |_| false),
            Some([255, 0, 0])
        );
        assert_eq!(skin, "head_a1|torso_a1|lower_a1");
    }

    #[test]
    fn team_saber_colors_match_taystjk_rules_and_exceptions() {
        let red = ClientInfo {
            team: TEAM_RED,
            gametype: GT_TEAM,
            ..ClientInfo::solo_kyle()
        };
        assert_eq!(team_saber_color(&red, SABER_BLUE, true), SABER_RED);
        assert_eq!(team_saber_color(&red, 3, true), SABER_RED);
        assert_eq!(team_saber_color(&red, SABER_BLUE, false), SABER_RED);
        assert_eq!(team_saber_color(&red, 3, false), 3);

        let siege = ClientInfo { gametype: GT_SIEGE, ..red.clone() };
        assert_eq!(team_saber_color(&siege, SABER_BLUE, true), SABER_BLUE);
        let jedi_v_merc = ClientInfo { jedi_v_merc: true, ..red };
        assert_eq!(team_saber_color(&jedi_v_merc, SABER_BLUE, true), SABER_BLUE);
    }

    #[test]
    fn siege_class_forces_model_and_skin() {
        let mut game = ClientGameState::new();
        game.configstrings
            .insert(CS_SERVERINFO, br"\g_gametype\7".to_vec());
        game.configstrings.insert(
            CS_PLAYERS + 3,
            br"\n\Player\t\2\model\kyle/default\siegeclass\Jedi Guardian".to_vec(),
        );
        let classes = vec![SiegeClassVisual {
            name: "jedi guardian".to_owned(),
            forced_model: "jedi_hm".to_owned(),
            forced_skin: "head_a1|torso_a1|lower_a1".to_owned(),
            forced_saber_color: Some(0),
            forced_saber2_color: Some(4),
        }];
        let info = game.client_info(3, &classes).unwrap();
        assert_eq!(info.model_name, "jedi_hm");
        assert_eq!(info.skin_name, "head_a1|torso_a1|lower_a1");
        assert_eq!(info.saber_color, SABER_RED);
        assert_eq!(info.saber2_color, SABER_BLUE);
        assert_eq!(
            info.skin_qpath(),
            "models/players/jedi_hm/|head_a1|torso_a1|lower_a1"
        );
    }
}

#[cfg(test)]
mod breath_weather_port_tests {
    use super::{breath_weather_command_enables_cold, ClientGameState, CS_EFFECTS};
    use std::collections::BTreeMap;

    #[test]
    fn server_weather_latches_cold_breath_until_next_map() {
        let mut game = ClientGameState::new();
        assert!(!game.cold_breath_effects());
        game.set_configstring(CS_EFFECTS + 1, b"*snow".to_vec());
        assert!(game.cold_breath_effects());
        game.set_configstring(CS_EFFECTS + 1, b"*clear".to_vec());
        assert!(game.cold_breath_effects(), "CG_ParseWeatherEffect does not clear this latch");
        game.reset_gamestate(&BTreeMap::new(), 0);
        assert!(!game.cold_breath_effects());
        game.set_configstring(CS_EFFECTS + 1, b"*acidrain".to_vec());
        assert!(!game.cold_breath_effects());
    }

    #[test]
    fn tayst_cold_breath_weather_prefixes() {
        for command in ["die", "clear", "freeze", "zone ( 0 0 0 )", "acidrain",
            "spacedust", "sand", "outsideshake", "outsidepain", "CLEAR"] {
            assert!(!breath_weather_command_enables_cold(command), "{command}");
        }
        for command in ["snow", "heavyrain", "rain", "lightrain", "fog",
            "wind", "constantwind ( 0 800 0 )", "gustingwind"] {
            assert!(breath_weather_command_enables_cold(command), "{command}");
        }
    }
}

#[cfg(test)]
mod permanent_baseline_tests {
    use super::*;

    fn baseline(number: u16, flags: i32, origin: [f32; 3]) -> EntityState {
        let mut state = EntityState {
            number,
            fields: [0; ENTITY_FIELDS.len()],
        };
        let mut set = |field: &str, bits: u32| {
            let index = ENTITY_FIELDS.iter().position(|(name, _)| *name == field).unwrap();
            state.fields[index] = bits;
        };
        set("eType", ET_MOVER as u32);
        set("eFlags", flags as u32);
        set("solid", 0x00ff_ffff);
        set("modelindex", 9);
        for (axis, value) in origin.into_iter().enumerate() {
            set(&format!("pos.trBase[{axis}]"), value.to_bits());
        }
        state
    }

    #[test]
    fn misc_bsp_permanent_baseline_renders_without_snapshot_entity() {
        let permanent = baseline(41, EF_PERMANENT, [20_000.0, -20_000.0, -20_000.0]);
        let ordinary = baseline(42, 0, [10.0, 20.0, 30.0]);
        let baselines = BTreeMap::from([(41, permanent), (42, ordinary)]);
        let saved = permanent_entities_from_baselines(&baselines);
        assert_eq!(saved.len(), 1);
        let mut presented = Vec::new(); // The real demo has no entity 41 in any snapshot.
        append_permanent_entities(&mut presented, &saved, 251_500);
        assert_eq!(presented.len(), 1);
        assert_eq!(presented[0].number, 41);
        assert_eq!(presented[0].origin, [20_000.0, -20_000.0, -20_000.0]);
        assert_eq!(presented[0].state.field_i32("modelindex"), Some(9));
        // Subsequent frame / an explicit network update cannot duplicate it.
        append_permanent_entities(&mut presented, &saved, 251_750);
        assert_eq!(presented.len(), 1);
    }
}
