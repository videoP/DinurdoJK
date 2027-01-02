//! cgame::player_presenter module facade. Implementations are grouped by responsibility.
pub mod source_player;
pub mod swim_tilt;
pub mod swing_transition;
pub use swing_transition::{arm_blend_mode, set_arm_blend_mode, jump_blend_fix, set_jump_blend_fix, animation_blend_enabled, set_animation_blend, saber_swing_fix, set_saber_swing_fix, jk2_angle_debug, set_jk2_angle_debug};
pub mod move_lean;
pub mod source_vtf;
pub mod assets;
pub use assets::types::EMOTE_GROUND_SHIFT_MAX;
pub use assets::loading::{GameplayModelRequest, PlayerMediaSource, PlayerMediaPrepared};
pub mod attachments;
pub mod breath;
pub mod bodies;
pub mod cloth;
pub mod cloak;
pub mod cosmetics;
pub mod disintegration;
pub mod dynamic_gibs;
pub use dynamic_gibs::DynamicGib;
pub mod diagnostics;
pub mod effects;
pub mod events;
pub mod physics;
mod ragdoll_tools;
pub mod physics_reference;
pub use physics_reference::{physics_reference_enabled, set_physics_reference_enabled};
pub mod pose;
pub mod powerups;
pub mod presentation;
pub use presentation::collision_world_equipment_texture;
pub mod previews;
pub mod studio_camera;
mod profile_highlight;
pub use studio_camera::ProfileAttachmentFrame;
pub mod emote_props;
pub mod emote_effects;
pub mod emote_taunt;
pub mod sabers;
mod force_absorb;
mod force_boon;
pub use force_boon::BOON_POWERUPS;
mod force_protect;
mod force_rage;
mod force_grip;
mod force_vitals;
pub use force_vitals::ForceReserve;
mod speed_smear;
mod speed_trail;
pub mod state;
pub mod submission;
pub mod surface_materials;
pub mod vehicles;
mod vehicle_fx;
pub mod view;
#[cfg(test)]
use assets::loading::{material_layers, resolved_stage, stage_uv_xform};
use assets::loading::{
    environment_uv, specular_alpha, wave_value, ModelLoadShared, ModelResolution, StageFrame,
};
pub(in crate::cgame) use assets::loading::stage_uv_affine;
use assets::types::{
    fpls_surface_hidden, Ghoul2GpuMeshSource, PlayerModelAsset, PlayerSurfaceAsset,
    ResolvedMaterial, ResolvedStage, SaberModelAsset, SurfaceOverlay,
};
#[cfg(test)]
use attachments::WP_MELEE;
use attachments::{
    body_queue_model1_weapon, reset_remote_player_saber_attachment, update_weapon_attachment,
    DEFAULT_PLAYER_MAXS, DEFAULT_PLAYER_MINS, DEFAULT_SABER_BLADE_LENGTH_MAX, DEFAULT_VIEWHEIGHT,
    EF_BODYPUSH, EF_JETPACK, FORCE_LEVEL_2, FORCE_LEVEL_3, FP_ABSORB, FP_GRIP, FP_PROTECT, FP_RAGE, FP_SEE, FP_SPEED,
    MAX_CLIENTS, MAX_GRIP_DISTANCE, MAX_SABER_BLADES, PUSH_BONE_NAMES, PW_DISINT_4, TEAM_SPECTATOR,
};
pub use attachments::{CosmeticDraw, PlayerFxRequest};
use cloak::{CloakState, CloakVisual};
use bodies::dismemberment::{
    dismember_source_entity, dismember_source_ready, source_dismember_surface_set,
    BodyQueueCopyState, DetachedLimbVisual, DismemberPart, DismemberSourceSnap,
};
pub use cosmetics::apply_profile_studio_light;
use cosmetics::{cosmetic_draws_for_mask, global_cosmetic_draw, model_bolt_matrix_timed,
    saber_attachment_bolt_name, saber_hand_bolt_matrix_timed, VehicleSnap};
pub use diagnostics::Ghoul2PerfStats;
use diagnostics::{record_motion_pose_eval, record_pose_eval};
#[cfg(test)]
use effects::glm_indices_for_wgpu;
use effects::{
    angles_to_axis, blade_color, entity_is_mind_tricked, flatten_matrix3x4, force_grip_target_alive,
    force_grip_target_still_valid, impulse_weapon_is_explosive, infer_force_grip_target,
    normalize_vec3, openjk_look_target_origin, openjk_player_entity_needs_reset,
    smooth_head_look_yaw,
    player_angle_entity, player_entity_rgb, presented_entity_in_knockdown,
    presented_entity_velocity, saber_blade_fx_request, transform_jka_model_point,
    transform_jka_model_vector, transform_model_normal, transform_model_point, viewer_style_from,
    weapon_world_model,
};
pub(super) use effects::{blend_for_alpha, openjk_vectoangles, saber_name_is_removed};
#[cfg(test)]
use effects::{custom_rgba_tint, head_sprite_shader, ray_default_player_box_entry};
use physics::{ActiveImpulseRagdoll, ExplosionImpulsePulse, PendingImpulseRagdoll, ANIM_TOGGLEBIT};
use pose::{foot_bolts_timed, model_bolt_origin_timed, skin_surface_timed};
use sabers::state::{EntityPlayerState, SaberBladeLengthKey, SaberBladeLengthState};
use state::resolve_vehicle_model_request;
use submission::fold_shade::BodyFolds;
use submission::mesh::{
    build_lod_gpu_meshes, BodyBake, gpu_bones_with_heat_sources, is_asset_pending,
    sibling_default_skin_qpath, static_model_key, ASSET_PENDING,
};
use view::{
    ghoul2_entity_radius, ghoul2_lod_for_view, ghoul2_model_scale, ghoul2_render_origin,
    ghoul2_render_transform, BLOB_SHADOW_DISTANCE, BLOB_SHADOW_DROID_RADIUS, BLOB_SHADOW_MAXS,
    BLOB_SHADOW_MINS, BLOB_SHADOW_RADIUS, CLASS_REMOTE, CLASS_SEEKER, EF2_SHIP_DEATH, EF_DEAD,
    EF_DISINTEGRATION, EF_NODRAW, EF_RAG, EF_TELEPORT_BIT, G2_MODELPART_HEAD, G2_MODELPART_LARM, G2_MODELPART_LLEG,
    G2_MODELPART_RARM, G2_MODELPART_RHAND, G2_MODELPART_RLEG, G2_MODELPART_WAIST, G2_MODEL_PART,
    MASK_PLAYERSOLID, MAX_GLA_BYTES, MAX_GLM_BYTES, MAX_SKIN_BYTES, PW_CLOAKED,
    WP_BRYAR_PISTOL, WP_SABER,
};
pub use view::{Ghoul2PresentationView, ViewerAnimDebug};
pub use studio_camera::SABER_TIP_ANCHOR;

// Shared JKA player visual presentation for snapshot, followed, and local players.
//
// The data flow mirrors OpenJK's multiplayer cgame path: `ET_PLAYER` resolves
// `clientInfo_t` from `CS_PLAYERS`, registers `model.glm` + skin, runs the
// humanoid animation state, then submits Ghoul2 surfaces through the selected
// CPU/worker/GPU skinning backend. Snapshot ownership stays in `cgame.rs` so a
// network, demo, and local/offline sources use this exact same presentation code.

use super::cloth::{
    ClothCapsule, ClothConfig, ClothMotion, ClothOutput, ClothSurfaceFrame, ClothSystem,
};
use super::cloth_worker::AsyncClothSystem;
use super::footsteps::{self, FootstepImpact, FootstepStages};
use super::jiggle_worker::AsyncJiggleSystem;
use super::jiggle::{JiggleProfile, JiggleRemeshTuning};
use super::player_animation::PlayerAnimationState;
use super::ragdoll::{
    DetachedLimbGeneration, DetachedLimbSpawn, PhysicsMapMesh, RagdollConfig, RagdollMode,
    RagdollWorld,
};
use super::saber_throw::{blade_angles, SaberThrowState};
use crate::{
    asset_jobs::{self, AssetPriority, AssetRegistry, AssetSource, AssetState, Requested},
    cgame::{
        suppressed_during_intermission, ClientGameState, ForcedPlayerModels, Ghoul2ServerCommand,
        PresentationEvent, PresentedEntity, ET_BODY, ET_GENERAL, ET_NPC, ET_PLAYER, GT_SIEGE,
    },
    materials::{self, TextureData, Textures},
    renderer::{
        DynamicModelAlphaMode, DynamicModelSurface, DynamicModelVertex, DynamicWireframeClass,
        FxGpuSpriteInstance, FxGpuSprites, Ghoul2GpuBone, Ghoul2GpuSkinning, Ghoul2GpuVertex,
        SourceMaterialParams,
    },
    scene,
    ui::Ghoul2SkinningMode,
};
use glam::Vec3;
use jka_assets::{
    animation::{animation_index, is_death_animation, load_humanoid_animations, AnimationSet},
    ghoul2::{
        model_bolt_matrix, multiply_3x4, openjk_default_gla, parse_gla,
        skin_glm_surface, smooth_ghoul2_pose, Ghoul2Animator, Ghoul2SkinnedSurface, GlaAnimation,
        GlmModel, GlmSurface, Matrix3x4, BONE_ANIM_OVERRIDE_FREEZE, BONE_ANIM_OVERRIDE_LOOP,
        OPENJK_DEFAULT_GLA_NAME,
    },
    pk3::AssetSearchPath,
    saber::{
        load_saber_animation_scales, load_saber_definitions, SaberAnimationScales, SaberDefinition,
        SaberDefinitions,
    },
    shader::{AlphaGen, RgbGen, Shader, Stage, TcGen, TcMod, Wave, WaveFunc},
    siege::find_siege_class_visual,
    vehicle::{load_vehicle_definitions, VehicleDefinition, VehicleDefinitions},
};
use jka_movement::{
    bg_g2_player_angles, jk2_g2_player_angles, CollisionWorld, PlayerAngleEntity, PlayerAngleState, TraceQuery,
    BONE_ANGLES_POSTMULT,
};
use jka_protocol::entity_event::EntityEvent;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex, OnceLock},
    time::Instant,
};

/// TaystJK CG_Player: when the viewer bit is in an entity's mind-trick masks,
/// fade its Ghoul2 body at 0.5 alpha bytes/ms and ultimately suppress the
/// draw. When unmasked, restore alpha at 1 byte/ms. Track *server/game* time
/// so high render FPS and 26 demo replay speed do not affect the transition.
#[derive(Clone, Copy, Debug)]
struct MindTrickFade {
    alpha: f32,
    time: i32,
}

impl MindTrickFade {
    fn advance(prior: Option<Self>, time: i32, hidden: bool) -> Self {
        let Some(prior) = prior.filter(|prior| time >= prior.time) else {
            // When a demo begins inside an existing mind trick/JA+ dimension,
            // mirror CG_Player's initial `iwantout` behavior: invisible, not
            // a briefly fully-visible model.
            return Self { alpha: if hidden { 1.0 } else { 255.0 }, time };
        };
        let elapsed = (i64::from(time) - i64::from(prior.time)) as f32;
        Self {
            alpha: if hidden {
                (prior.alpha - elapsed * 0.5).max(1.0)
            } else {
                (prior.alpha + elapsed).min(255.0)
            },
            time,
        }
    }
}

/// Asset/runtime state corresponding to the player-model subset of OpenJK cgame.
/// Models and textures are cached by qpath; animation state is kept per entity,
/// matching the persistent `centity_t` ownership in the original client.
/// The other clip of a smoothed Render Studio transition.
#[derive(Clone, Debug)]
pub struct StudioPoseBlend {
    pub animation_name: String,
    pub time_ms: i32,
    pub emote: Option<crate::emotes::Preview>,
    pub frame_range: Option<(i32, i32)>,
    /// Weight of this sample in the blend (0 = current clip only).
    pub weight: f32,
}

/// Full animated saber grip in render space (world units, Y up). Axes are
/// the native Ghoul2 hand matrix columns transformed by the player model axis.
#[derive(Clone, Copy, Debug)]
pub struct SaberGrip {
    pub origin: [f32; 3],
    pub axes: [[f32; 3]; 3],
}

#[derive(Clone, Copy)]
pub struct FishAnchor {
    pub point: [f32;3],
    pub forward: [f32;3],
    pub speed:f32,
    pub slots:crate::profile_wire::FishSling,
}

pub struct PlayerPresenter {
    /// This frame's force-power FX requests (drained by the caller).
    fx_requests: Vec<PlayerFxRequest>,
    /// Hook owners only; pose their right-hand bolt on demand (not all players).
    grapple_owners: HashSet<u16>,
    grapple_hands: HashMap<u16, [f32; 3]>,
    fishing_owner: Option<u16>,
    fishing_hand: Option<SaberGrip>,
    fishing_portrait: bool,
    /// Replaces the torso pose of `fishing_owner`.
    fishing_torso: Option<&'static str>,
    fishing_portrait_hand: Option<[f32;3]>,
    remote_fishing_owners:u32,
    remote_fishing_hands: HashMap<u16,(SaberGrip,[f32;3],i32)>,
    fish_sling_local: Option<(u16,crate::profile_wire::FishSling)>,
    fish_sling_remote: bool,
    fish_sling_anchors: HashMap<u16,FishAnchor>,
    breath_puff_times: HashMap<u16, breath::BreathTiming>,
    /// A first-person body can still be posed for sabers or portal views.
    breath_first_person: Option<u16>,
    /// Per-entity S_GetVoiceVolume > 0, sampled from the existing audio backend.
    breath_talking: HashSet<u16>,
    /// CG_ParseWeatherEffect's map-latched flag, mirrored from CGame.
    cold_breath_effects: bool,
    /// cg.refdef.viewContents sampled at the camera rather than the target's
    /// mouth (that is how TaystJK chooses underwater bubbles).
    breath_view_contents: i32,
    /// `animevents.cfg` of the stock humanoid skeleton: where footsteps fall in
    /// each animation.
    anim_events: jka_assets::animevents::AnimEvents,
    /// Which `cg_footsteps` stages are on; nothing is traced while all are off.
    footstep_stages: FootstepStages,
    /// Opt-in CG_Trace for ground footfalls (no changes to movement prediction).
    footstep_trace: bool,
    /// Rebuilt for JK2's native CG_Trace footsteps, or JKA's optional A/B.
    presentation_solids: Vec<crate::net::SolidEntity>,
    /// This frame's footfalls that found ground (drained by the caller).
    footsteps: Vec<FootstepImpact>,
    /// This frame's JK2 footfalls (`CG_FootStep`): sound only, no dust or prints.
    jk2_footsteps: Vec<footsteps::Jk2Footstep>,
    /// `cg_footstepDebug` stage counters for JK2 footstep candidates.
    jk2_footstep_diag: footsteps::Jk2FootstepDiag,
    /// `Q_irand(0, 99)` for footsteps that only play some of the time.
    footstep_rng: u32,
    /// Snapshot time of the current presentation pass: the clock of shader
    /// `tcMod scroll` on player stages.
    stage_time_ms: i32,
    /// Viewer position (JKA space) for `alphaGen lightingSpecular` stages.
    stage_view_position: Option<[f32; 3]>,
    perf: Ghoul2PerfStats,
    /// Viewer (cg.snap->ps) client and duel state for shells like the duel bubble.
    viewer_client: i32,
    viewer_dueling: bool,
    /// Force Seeing is read from cg.snap->ps.fd.forcePowersActive, never the target.
    viewer_force_see: bool,
    /// TaystJK centity_t::cloaked/uncloaking, retained across frames.
    cloak_states: HashMap<u16, CloakState>,
    force_refractions: HashMap<u16, cloak::ForceRefractionState>,
    /// CG_Player's local Force Seeing state; sourced from cg.snap->ps.fd,
    /// not the target entity's forcePowersActive.
    force_sight_level: i32,
    force_sight_team: i32,
    force_sight_gametype: i32,
    /// The viewer's `*l_leg_foot` / `*r_leg_foot` in model space from its last
    /// posed frame: `pmove_t::ghoul2` for prediction's leg-dangle slope anims.
    viewer_foot_bolts: Option<[[f32; 3]; 2]>,
    /// Render Studio only: real bone coordinates of selected demo players.
    studio_bone_masks: HashMap<u16,u8>,
    studio_bones: HashMap<u16,[Option<[f32;3]>;6]>,
    /// Render Studio "Saber tip" anchor: requested clients and their blade-1
    /// tips (renderer space) from this frame's saber pass.
    studio_saber_clients: Vec<u16>,
    /// Render Studio first-person views of a demo player (victim POV, player
    /// eyes): apply cg_fpls to that player instead of hiding it entirely.
    pub studio_fpls: bool,
    /// TaystJK cg_fpls for the first-person saber/melee player: 1 hides the head,
    /// 2 and 3 the whole body. 1 and 2 put the camera on the head bolt.
    pub fpls_mode: i32,
    /// The cg_fpls player drawn this frame and its head bolt (JKA coordinates).
    fpls_view_origin: Option<(u16, [f32; 3])>,
    studio_saber_tips: HashMap<u16,([f32;3],[f32;3])>,
    /// What the viewer's model was told to play and the lerp frames it is on, for
    /// the `hitchmark` recorder.
    viewer_anim_debug: Option<ViewerAnimDebug>,
    pub river_ninja_bones: Option<HashMap<u16, [Option<jka_river::river_ninja::RiverBone>; jka_river::river_ninja::RIVER_BONE_COUNT]>>,
    pub ninja_fire_pose: Option<crate::ninja_fire_debug::PlayerPose>,
    /// jaPRO client options (`cg_stylePlayer`, cosmetics switches).
    japro: crate::japro_cg::JaproCgame,
    /// The viewer's state as `CG_Player` reads it to cull and restyle others.
    viewer_style: crate::japro_cg::StyleViewer,
    /// CG_Player `cent->trickAlpha` and `trickAlphaTime`, keyed by network entity.
    /// The supplied JA+ demo masks a player from our viewer using the
    /// per-client trickedentindex flags, despite having no advertised
    /// EF_ALT_DIM / jp_cinfo capability.
    mind_trick_fades: HashMap<u16, MindTrickFade>,
    /// Appearance of the player currently being presented (set per entity).
    look: crate::japro_cg::Appearance,
    /// jaPRO `jcinfo2` feature bits used by CG_Player presentation. In
    /// particular WTTRIBES swaps the stock Boba jet nozzles for the Tribes
    /// thrust presentation.
    japro_cinfo2: i32,
    /// cg_headLook (0 off, 1 exact OpenJK, 2 extra visual smoothing).
    head_look_mode: u8,
    /// cg_swimTilt, client-side visual strength.
    swim_tilt: f32,
    /// cg_swimTurnBank, bank into the curvature of swim velocity (max 60Â°).
    swim_turn_bank: f32,
    /// cg_moveLean (0..1): airborne acceleration-first cosmetic lean.
    move_lean: f32,
    /// cg_jk2LeanFix: JK2 1.02-only, player-relative velocity pitch.
    jk2_lean_fix: bool,
    /// TaystJK cg_saberTeamColors (archive, default 1). Skin forcing is unconditional
    /// in ordinary team games; this only controls saber normalization.
    saber_team_colors: bool,
    /// TaystJK cg_saberStaffMultiColor (archive, default 0).
    saber_staff_multi_color: bool,
    /// cg_speedTrail: 0 off, 1 TaystJK afterimages (default), 2 smear. Cosmetic only.
    speed_trail: i32,
    /// Per-player frame-minus-one/two origins while Force Speed is active.
    speed_trail_history: HashMap<u16, speed_trail::SpeedTrail>,
    speed_smear_history: HashMap<u16, speed_smear::SpeedSmear>,
    /// cg_forceProtectStyle: 0 stock shader, 1 web, 2 plasma, 3 Dune. Cosmetic only.
    force_protect_style: i32,
    protect_shells: HashMap<u16, force_protect::ProtectShell>,
    /// Shared by the modern Force styles: what is about to end, and who was just hurt.
    force_vitals: HashMap<u16, force_vitals::ForceVitals>,
    force_absorb_style: i32,
    absorbed_force: HashMap<u16, force_absorb::AbsorbedForce>,
    /// `cg_alwaysShowAbsorb`, and whether this server lets it apply (per frame).
    always_show_absorb: bool,
    show_held_absorb: bool,
    force_rage_style: i32,
    force_grip_style: i32,
    rage_pulses: HashMap<u16, force_rage::RagePulse>,
    rage_flames: Vec<(f32, crate::ninja_fire_debug::PlayerLayer)>,
    /// cg_forceBoonStyle: 0 the stock shells, 1 Living Force.
    force_boon_style: i32,
    boon_fields: HashMap<u16, [force_boon::BoonField; 3]>,
    /// Glow brightness (0..1) of the private-duel shell while the viewer duels.
    duel_shell_gray: Option<f32>,
    /// Cosmetic MD3s bolted to players this frame (drained by the caller).
    cosmetic_draws: Vec<CosmeticDraw>,
    /// Baked emote particles for this frame (drained into the FX frame).
    emote_fx: emote_effects::EmoteEffectFrame,
    /// `cp_cosmetics` of this client in a local (solo) game, which has no `c5`.
    local_cosmetics: u32,
    /// Local choice used when a solo session has no player configstring relay.
    local_global_hat: String,
    local_global_cape: String,
    /// Cached TaystJK `.cosmetic` offsets, keyed per model + skin.
    global_cosmetic_offsets: HashMap<(u8, String, String, String), [f32; 3]>,
    /// Packed cosmetics map stable 20-bit hashes to locally installed MD3s.
    /// None indicates a collision; it must not resolve to an arbitrary model.
    packed_cosmetic_assets: Option<HashMap<(u8, u32), Option<String>>>,
    /// `cp_cosmetics` this client last sent a jaPRO server, to spot the server
    /// relaying (`c5`) something else, e.g. after stripping locked cosmetics.
    sent_cosmetics: u32,
    cosmetic_mismatch_logged: Option<(u32, u32)>,
    /// `cent->teamPowerEffectTime` / `teamPowerType`: (expiry time, type) per
    /// client. Types: 0 regen, 1 heal, 2 drain, 3 absorb hit.
    team_power: HashMap<u16, (i32, u8)>,
    /// `cent->bodyFadeTime` start per corpse (EV_BODYFADE): the body turns
    /// transparent and is gone after about 3.2 s.
    body_fade: HashMap<u16, i32>,
    /// TaystJK centity dustTrailTime, scoped to the current entity life.
    disintegration_start: HashMap<u16, i32>,
    disintegration_smoke_last: HashMap<u16, i32>,
    /// `cg_ghoul2Marks`: burn marks kept per model (0 disables them).
    gore_limit: usize,
    /// 0 off / 1 legacy / 2 upstream SkinGore damage maps.
    skin_gore_enabled: bool,
    skin_gore: crate::cgame::skin_gore::SkinGoreMaps,
    /// Entities with a confirmed bleeding hit this life. Follows `skin_gore`'s
    /// lifetime; only these ragdolls and corpses leave blood.
    wounded: HashSet<u16>,
    gore: Vec<super::player_gore::Gore>,
    pending_gore: Vec<super::player_gore::PendingGore>,
    skin_gore_pains: Vec<(u16, i32, i32)>,
    saber_gore_hits: HashMap<u16, bodies::gore::SaberGoreHit>,
    saber_gore_blades: Vec<bodies::gore::SaberGoreBlade>,
    gore_next_id: u32,
    /// GPU-skinned body surfaces of each player's last presented frame.
    last_gpu: HashMap<u16, Vec<super::player_gore::GpuSnap>>,
    /// The last presented pose of each vehicle: muzzle bolts for EV_VEH_FIRE.
    vehicle_snaps: HashMap<u16, VehicleSnap>,
    /// Monsters holding a player this frame, and where they hold them once
    /// posed (BG_AttachToRancor). Rebuilt by every present_snapshot_players.
    monster_holds: HashMap<u16, Option<[f32; 3]>>,
    /// Persistent TaystJK CG_PlayerAnimation state for animal/vehicle NPCs.
    vehicle_animations: HashMap<u16, vehicles::VehicleAnimationRuntime>,
    vehicle_fx: vehicle_fx::VehicleFx,
    assets: AssetSearchPath,
    pbr: bool,
    shaders: Arc<BTreeMap<String, Shader>>,
    /// Runtime renderer-style shader redirects. Updated only when a remap changes;
    /// registered model/material caches are invalidated at that point, so normal
    /// presentation does not pay a per-draw remap lookup.
    shader_remaps: crate::scene::ShaderRemapState,
    textures: Textures,
    texture_arcs: HashMap<usize, Arc<TextureData>>,
    animations: AnimationSet,
    saber_scales: SaberAnimationScales,
    saber_definitions: SaberDefinitions,
    vehicle_definitions: VehicleDefinitions,
    models: HashMap<String, Arc<PlayerModelAsset>>,
    saber_models: HashMap<String, Arc<SaberModelAsset>>,
    /// Asynchronous registration (see `asset_jobs`). These own the pending and
    /// terminal states of runtime cache misses; `models`/`saber_models` above
    /// keep the synchronous path's results (previews, `cg_asyncAssets 0`).
    async_models: AssetRegistry<PlayerModelAsset>,
    async_static_models: AssetRegistry<SaberModelAsset>,
    asset_source: Arc<AssetSource>,
    load_shared: Arc<ModelLoadShared>,
    /// Per-presenter opt-out of asynchronous registration (tests/tools that
    /// need results on the very next call). `cg_asyncAssets` is the global switch.
    async_loading: bool,
    entities: HashMap<u16, EntityPlayerState>,
    /// Presentation-only entities (race ghosts, future auxiliary players) that
    /// are not part of the authoritative snapshot list but still own persistent
    /// Ghoul2 animation/model state across frames.
    external_live_entities: HashSet<u16>,
    /// Some(owner) means App supplied a connection-owned slot for this frame;
    /// Some(None) means there is no local player (e.g. demo playback).
    /// None retains the standalone/tool presenter's historical fallback.
    local_body_owner: Option<Option<usize>>,
    /// Lightweight post-Ghoul2 soft-tissue secondary motion. Stock `_humanoid`
    /// models auto-compile chest/glute masks.
    jiggle: AsyncJiggleSystem,
    /// Source 1 Studio pane has its own physics history, separate from world entities.
    preview_source_jiggles: HashMap<String, jka_assets::source1_jiggle::SourceJiggleAnimator>,
    /// cg_hairPhysics: 0 off, 1 authored only, 2 authored and promoted native GLM hair,
    /// 3 authored springs + native GLM hair as CPU cloth (else as 2).
    hair_physics_mode: u8,
    /// The local player's body. A change rebuilds the cached player models.
    jiggle_remesh: JiggleRemeshTuning,
    remote_body_customization: crate::ui::settings::video::RemoteBodyCustomization,
    /// Experimental presentation-only cloth on authored cape/cloak/robe surfaces.
    cloth: AsyncClothSystem,
    cloth_weather_wind: Option<crate::ocean::AtmosphericWind>,
    cloth_body_templates: HashMap<(String, usize, Vec<usize>), Vec<(usize, ClothCapsule)>>,
    /// Densified cloth topology per authored GLM surface, keyed by the
    /// surface's base mesh key (model path, LOD, surface, sidedness, shape).
    /// `None` records a surface that is already fine enough.
    cloth_remeshes: HashMap<crate::renderer::MeshKey, Option<Arc<cloth::ClothRemesh>>>,
    /// r_clothSolver 1: static garments for the renderer's GPU cloth, keyed
    /// by model/LOD/surface set and built once off the render thread.
    cloth_gpu_garments: HashMap<Arc<str>, cloth::ClothGpuGarmentSlot>,
    /// Broadsword-compatible presentation seam backed by Rapier.
    ragdolls: RagdollWorld,
    test_body_model: Option<Arc<PlayerModelAsset>>,
    physics_reference: Option<Box<physics_reference::PhysicsReference>>,
    physics_reference_map: crate::cgame::ragdoll::PhysicsMapMesh,
    /// Vanilla entityState does not transmit forceGripEntityNum. Preserve the
    /// last target per active gripper and reacquire with OpenJK's 256-unit
    /// view trace when needed. The local victim uses the exact playerState
    /// forceGripCripple flag supplied by App.
    force_grip_targets: HashMap<u16, u16>,
    force_gripped_entities: HashSet<u16>,
    /// Short-lived, event-correlated candidates. Remote entityState does not
    /// transmit PMF_TIME_KNOCKBACK, so we confirm these against an
    /// authoritative trajectory-velocity discontinuity before ragdolling.
    pending_impulse_ragdolls: HashMap<u16, PendingImpulseRagdoll>,
    active_impulse_ragdolls: HashMap<u16, ActiveImpulseRagdoll>,
    explosion_impulse_pulses: Vec<ExplosionImpulsePulse>,
    previous_impulse_velocity: HashMap<u16, [f32; 3]>,
    /// Raw torsoAnim (toggle bit preserved) lets repeated Force Push/Pull
    /// gestures be detected even when the animation index itself is unchanged.
    force_gesture_anim: HashMap<u16, i32>,
    thrown_sabers: HashMap<u16, SaberThrowState>,
    /// OpenJK CG_BodyQueueCopy state delivered by reliable `ircg`.
    body_queue_copies: HashMap<u16, BodyQueueCopyState>,
    /// Runtime surface state from authoritative server G2_MODEL_PART entities.
    dismembered: HashMap<u16, HashSet<DismemberPart>>,
    /// Last fully evaluated player/body pose, used to clone the severed Ghoul2
    /// subset at the exact visual frame the server part first appears.
    dismember_source_snaps: HashMap<u16, DismemberSourceSnap>,
    dynamic_gibs_enabled: bool,
    dynamic_gib_sources: HashMap<u16, dynamic_gibs::GibSource>,
    detached_limb_visuals: HashMap<u16, DetachedLimbVisual>,
    /// cg_dismemberStyle 1: saber swings, cut corpse meshes and cut pieces.
    dynamic_cuts: bodies::dynamic_cut::DynamicCuts,
    /// OpenJK clientInfo_t saber blade current/desired lengths.
    saber_blade_lengths: HashMap<SaberBladeLengthKey, SaberBladeLengthState>,
    failed_models: HashMap<String, String>,
    player_diagnostics: HashMap<u16, String>,
    failed_saber_models: HashSet<String>,
    reported_saber_warnings: HashSet<String>,
    reported_saber_diagnostics: HashSet<String>,
    reported_vehicle_fallbacks: HashSet<String>,
    logged_first_draw: bool,
    skinning_mode: Ghoul2SkinningMode,
    /// Profile-only CPU skinning of the *promoted* mesh; never affects live drawing.
    preview_cpu_remesh: bool,
    /// The body Profile drew last, for clicks on it.
    profile_body_pick: Option<previews::BodyPick>,
    profile_highlight: profile_highlight::ProfileHighlight,
    early_frustum_cull: bool,
    /// When true, camera-culled Ghoul2 models may still be submitted as
    /// shadow-only RT casters. Normal RT-off presentation is unchanged.
    rt_shadow_casters_enabled: bool,
    capsule_proxy_enabled: bool,
    capsule_proxy_lowest: bool,
    ao_fields_enabled: bool,
    /// Map-scoped collision clone used only by OpenJK cg_shadows 1. Like the
    /// original CM_Trace call this traces static BSP collision, not entities.
    collision_world: Option<CollisionWorld>,
    // One wet sample per map; expired/reprobed on movement or after 33ms.
    audio_water_depth_sample: Option<([f32; 3], f32, std::time::Instant)>,
    blob_shadow_opacity: f32,
    blob_shadow_contact: bool,
    blob_shadow_npc_mode: u8,
    blob_shadow_instances: Vec<FxGpuSpriteInstance>,
    enemy_ground_markers: bool,
    enemy_ground_marker_instances: Vec<FxGpuSpriteInstance>,
    blob_shadow_texture: Option<Arc<TextureData>>,
    blob_shadow_alpha_mode: DynamicModelAlphaMode,
    blob_shadow_texture_resolved: bool,
    blob_shadow_asset_warned: bool,
    lod_bias: i32,
    /// `r_lodscale` (OpenJK default 5).
    lod_scale: f32,
    /// `r_ghoul2animsmooth`: jaPRO `CBoneCache::SmoothLow` factor, applied to
    /// the final composed bone pose before it reaches GPU skinning,
    /// attachments, and drawing. Defaults to jaPRO's own default of `0.3`.
    /// Only active strictly inside `(0, 1)`, matching jaPRO's
    /// `val>0.0f&&val<1.0f` gate: `0` or `>= 1` disables it, so `1.0` is
    /// "off", not "maximum".
    ghoul2_anim_smooth: f32,
    /// Isolated Profile-preview history for optional jaPRO pose smoothing.
    /// Never shared with live entity state, and invalidated on model/clip or
    /// timeline discontinuities (including switching force demonstrations).
    profile_bone_smooth_history: Option<(String, String, i32, Vec<Matrix3x4>)>,
    /// Render Studio smoothed clip transition: blend the next preview pose
    /// with this other animation sample. Consumed by that one pose.
    pub studio_pose_blend: Option<StudioPoseBlend>,
    /// TaystJK CG_MapTorsoToWeaponFrame's process-wide busy-holster state.
    view_weapon_frame: i32,
    view_weapon_frame_time: i32,
    skinning_pool: rayon::ThreadPool,
}

#[cfg(test)]
#[path = "player_presenter/tests/head_sprite_tests.rs"]
pub mod head_sprite_tests;

#[cfg(test)]
#[path = "player_presenter/tests/tests.rs"]
pub mod tests;
