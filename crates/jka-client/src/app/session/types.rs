//! Session types.
use crate::app::{
    race_ghost, ActiveReward, Arc, BTreeMap, ClientFramePerf, ClientGameState, Cursor, DemoEventStat,
    DemoIndex, DemoReader, DemoTimeline, DynamicModelSurface, EntityEvent, EntityPresenter,
    EventPresenter, ForcedPlayerModels, HashMap, Instant, PlayerPresenter, PresentedEntity,
    ProtocolSnapshot, RewardSpec, ServerMessageDecoder, SessionPhase, SpectatorCameraMode,
    TransientLight, VecDeque,
};

/// One CGame lifetime (OpenJK CL_InitCGame .. CL_ShutdownCGame) fed either by
/// a demo file or by a live connection. Both go through the same snapshot
/// transition, event, and presentation path.
/// Live prediction's display-only provisional state, used by presentation and
/// camera for sub-command-frame smoothness.
pub(in crate::app) struct LivePredictionFrame {
    pub(in crate::app) display: jka_protocol::server::PlayerState,
    pub(in crate::app) committed: jka_protocol::server::PlayerState,
    pub(in crate::app) previous_committed: jka_protocol::server::PlayerState,
    pub(in crate::app) error: [f32; 3],
    pub(in crate::app) command_angles: Option<[i32; 3]>,
    pub(in crate::app) view_forced: bool,
    /// Packet entities CGame no longer draws after prediction (JK2
    /// CG_TouchItem's EF_NODRAW on a predicted pickup).
    pub(in crate::app) hidden_entities: Vec<u16>,
    /// cg.predictedVehicleState while piloting (TaystJK vehicle prediction).
    pub(in crate::app) vehicle: Option<jka_protocol::server::PlayerState>,
    /// Effects/sounds the predicted vehicle code started this frame.
    pub(in crate::app) vehicle_events: Vec<crate::net::PredictedVehicleEvent>,
}

pub(in crate::app) fn snapshot_owns_playerstate_events(
    live: bool,
    local: bool,
    no_predict: bool,
    synchronous_clients: bool,
    player_state: &jka_protocol::server::PlayerState,
) -> bool {
    const PMF_FOLLOW: i32 = 4096;
    local
        || !live
        || no_predict
        || synchronous_clients
        || player_state.field_i32("pm_flags").unwrap_or(0) & PMF_FOLLOW != 0
}

/// TaystJK CG_TransitionPlayerState -> CG_DamageFeedback trigger.
/// `cg.attackerTime` only becomes nonzero when a new damage event with a
/// nonzero count is received; PERS_ATTACKER alone does not mean a hit occurred.
pub(in crate::app) fn attacker_damage_transition(
    old: &jka_protocol::server::PlayerState,
    current: &jka_protocol::server::PlayerState,
) -> bool {
    current.field_i32("damageEvent") != old.field_i32("damageEvent")
        && current.field_i32("damageCount").unwrap_or(0) != 0
}

#[derive(Debug, Clone, Copy, Default)]
pub(in crate::app) struct SiegeExtendedClient {
    pub(in crate::app) health: i32,
    pub(in crate::app) max_health: i32,
    pub(in crate::app) ammo: i32,
    pub(in crate::app) weapon: i32,
    pub(in crate::app) last_updated: i32,
}

pub(in crate::app) struct GameSession {
    /// Main camera suppresses the body; authored mirror views retain it.
    pub(in crate::app) portal_body_enabled: bool,
    pub(in crate::app) portal_body_map_token: Option<usize>,
    pub(in crate::app) portal_body_map_has_authored: bool,
    /// Live sessions take snapshots from `live_snapshots` (filled by the
    /// network pump) instead of the demo reader, and their clock comes from
    /// CL_SetCGameTime rather than the demo timeline.
    pub(in crate::app) live: bool,
    /// In-process `/map`/`/devmap` source. It uses the same streamed snapshot
    /// queue as networking, but has no netchan or client-side predictor.
    pub(in crate::app) local: bool,
    pub(in crate::app) live_snapshots: VecDeque<ProtocolSnapshot>,
    pub(in crate::app) qpath: String,
    pub(in crate::app) source: String,
    pub(in crate::app) reader: DemoReader<Cursor<Arc<[u8]>>>,
    pub(in crate::app) demo_bytes: Arc<[u8]>,
    pub(in crate::app) demo_index: Option<Arc<DemoIndex>>,
    /// `demo_index` still being built beside the map load; playback waits for it.
    pub(in crate::app) pending_demo_index: Option<std::thread::JoinHandle<Option<Arc<DemoIndex>>>>,
    pub(in crate::app) decoder: ServerMessageDecoder,
    pub(in crate::app) messages: usize,
    pub(in crate::app) snapshots: usize,
    pub(in crate::app) phase: SessionPhase,
    pub(in crate::app) gameplay_media_finished: bool,
    pub(in crate::app) gameplay_media_load: Option<super::gameplay_media::GameplayMediaLoad>,
    /// Configstrings registered after the loading screen, loading in the background.
    pub(in crate::app) registered_media: super::gameplay_media::RegisteredMedia,
    pub(in crate::app) map_name: Option<String>,
    pub(in crate::app) pending_snapshot: Option<ProtocolSnapshot>,
    pub(in crate::app) current_snapshot: Option<ProtocolSnapshot>,
    pub(in crate::app) next_snapshot: Option<ProtocolSnapshot>,
    pub(in crate::app) first_server_time: Option<i32>,
    pub(in crate::app) timeline: Option<DemoTimeline>,
    /// Last successfully presented CGame time (`cg.time` in OpenJK/jaPRO).
    pub(in crate::app) cgame_time: i32,
    /// jaPRO `/do`: one pending vstr and its cg.time deadline. Scheduling a
    /// second `/do` replaces the first, matching cg.doVstr/cg.doVstrTime.
    pub(in crate::app) japro_do: Option<(String, i32)>,
    pub(in crate::app) eof: bool,
    pub(in crate::app) seeking_demo: bool,
    /// Presentation-only audio gate used while interactively scrubbing a demo.
    /// Keep the backend alive/cached, but do not feed it transient replay audio.
    pub(in crate::app) suppress_audio: bool,
    /// Remote ET_PLAYER to animate but not submit while faking its first-person POV.
    pub(in crate::app) demo_hidden_view_client: Option<i32>,
    /// Camera mode mirrored from App for non-live demo follow/recorded POV presentation.
    pub(in crate::app) demo_spectator_camera_mode: Option<SpectatorCameraMode>,
    /// Client-side obituary counts used by TaystJK cg_scoreDeaths modes 2/3.
    pub(in crate::app) client_deaths: [i32; 32],
    /// TaystJK cg.attackerTime validity: latched by CG_DamageFeedback upon
    /// a nonzero damageCount and changed damageEvent, on this CGame lifetime.
    pub(in crate::app) attacker_damage_seen: bool,
    /// Accepted events are forwarded to Rhai only after cgame dispatch.
    pub(in crate::app) extension_events: Vec<crate::extensions::GameEvent>,
    /// Dedupes snapshot/prediction damage transitions.
    pub(in crate::app) extension_last_damage: Option<(i32, i32, i32)>,
    pub(in crate::app) player_position: Option<glam::Vec3>,
    /// Presented player's eyes as drawn (renderer space) and JKA view angles (degrees): the local
    /// player, or the followed one when spectating. Feeds the Tidewater dive lamp.
    pub(in crate::app) player_view: Option<([f32; 3], [f32; 3])>,
    /// The other living players' eyes and aims (renderer space, renderer yaw/pitch radians):
    /// their Tidewater dive lamps.
    pub(in crate::app) other_player_views: Arc<Vec<([f32; 3], [f32; 2])>>,
    /// Client-only spawned thick fluid contact; never synthesize server events.
    pub(super) thick_fluid_contact: Option<(i32, Option<crate::river_runtime::FluidKind>)>,
    pub(super) ninja_fire_river_wet: Option<(u64, i32, crate::river_runtime::RiverAudioContact)>,
    pub(in crate::app) ocean_actors: Arc<Vec<crate::ocean::interaction::ActorSample>>,
    pub(in crate::app) grass_actors: Arc<Vec<crate::ocean::interaction::ActorSample>>,
    pub(in crate::app) grass_impacts: Arc<Vec<crate::grass::interaction::GrassImpact>>,
    pub(in crate::app) snow_impacts: Arc<Vec<crate::weather::melt_impacts::MeltImpact>>,
    // Non-player native collider sources exclusively for the Ninja painter.
    pub(in crate::app) ninja_entities: Option<Arc<Vec<jka_river::river_ninja::ActorSample>>>,
    /// The vehicles of this frame, for their water wakes and vortices.
    pub(in crate::app) vehicle_fx: Option<Arc<crate::vehicle_fx::VehicleFrame>>,
    /// japro sailing weapon ripples, emitted into `ninja_entities` as shared-wake points.
    pub(in crate::app) water_impacts: super::water_impacts::WaterImpacts,
    pub(in crate::app) ocean_interaction_enabled: bool,
    pub(in crate::app) ocean_ninja_enabled: bool,
    pub(in crate::app) lake_wakes_enabled: bool,
    pub(in crate::app) water_wake_mode: u8,
    pub(in crate::app) water_wake: super::water_wake::WaterWakeTracker,
    /// Canonical current player, analogous to cg.predictedPlayerState. Computed
    /// once per presentation frame from prediction's provisional display state
    /// or snapshot interpolation, with input-owned view angles applied.
    pub(in crate::app) presented_player_state: Option<jka_protocol::server::PlayerState>,
    /// Live per-frame client-only viewmodel controls; independent of server snapshots.
    pub(in crate::app) view_weapon: crate::camera::ViewWeaponSettings,
    pub(in crate::app) fishing_active: bool,
    /// Grabbing a landed fish: first person with the player's own bare hands.
    pub(in crate::app) fishing_grab: bool,
    /// 0..1 while the camera follows a player under Force Speed (cg_speedTrail 2),
    /// and the server time it was last advanced.
    pub(in crate::app) speed_blur: (f32, i32),
    pub(in crate::app) fishing_wake: Option<crate::ocean::interaction::ActorSample>,
    /// Render-space player eye, JKA view angles, and full animated saber grip.
    pub(in crate::app) fishing_attachment: Option<([f32; 3], [f32; 3], crate::cgame::player_presenter::SaberGrip)>,
    /// cg_fov on the 4:3 baseline, sampled before the session presents weapons.
    pub(in crate::app) view_weapon_world_fov: f32,
    /// TaystJK-style 100 ms crouch eye-height transition, presentation only.
    pub(in crate::app) duck_view_height: super::sampling::DuckViewHeight,
    /// Local EV_NOAMMO eventParms as received, for JK2's CGame decoding.
    pub(in crate::app) pending_raw_out_of_ammo: Vec<i32>,
    /// cg_vehicleAmmoWarning / cg_vehicleAmmoWarningTime (EV_NOAMMO in a vehicle).
    pub(in crate::app) vehicle_ammo_warning: Option<(i32, i32)>,
    /// Client-side TaystJK optical zoom, separate from Pmove's networked zoomFov.
    pub(in crate::app) scope_zoom: super::sampling::ScopeZoomState,
    pub(in crate::app) client_game: ClientGameState,
    /// Live-only, independently clocked remote-player visual snapshot ring.
    pub(in crate::app) remote_smoothing: crate::cgame::remote_smoothing::RemoteSmoothing,
    /// Only fills short gaps between live follow snapshots, before camera damping.
    pub(in crate::app) spectator_follow_hold: super::sampling::SpectatorFollowHold,
    pub(in crate::app) siege_catalog: jka_assets::siege::SiegeCatalog,
    pub(in crate::app) siege_classes: Vec<jka_assets::siege::SiegeClassVisual>,
    /// TaystJK `sxd` teammate stat-viewer cache. Entries are server-time stamped
    /// and are intentionally invalidated by weapon changes in the HUD path.
    pub(in crate::app) siege_extended: [SiegeExtendedClient; 32],
    /// Absolute server/cgame time supplied by `EV_SIEGESPEC` for this viewer.
    pub(in crate::app) siege_respawn_time: i32,
    /// Last announced 3/2/1 value for the current Siege start countdown.
    pub(in crate::app) siege_last_countdown: i32,
    pub(in crate::app) presented_entities: Vec<PresentedEntity>,
    /// TaystJK `cg_permanents`: EF_PERMANENT baselines survive independently
    /// of the snapshot stream and are presented in live and demo sessions.
    pub(in crate::app) permanent_entities: Vec<jka_protocol::gamestate::EntityState>,
    /// The predicted/followed player is intentionally absent from
    /// `presented_entities`; keep the synthesized entity for this frame so
    /// spatial audio can follow it through the final-camera respatialization.
    pub(in crate::app) audio_followed_entity: Option<PresentedEntity>,
    /// Raw CS_PLAYERS configstring the predicted client's saber loadout was last
    /// derived from, with the resulting `cgs.clientinfo[].saber[]` pair.
    pub(in crate::app) predicted_saber_cache:
        Option<(Vec<u8>, [jka_movement::SaberMovementInfo; 2])>,
    /// Client-side forced-model presentation override. Stored on the CGame lifetime so
    /// demo/live/local sessions all use the same visual-only rule.
    pub(in crate::app) forced_player_models: Option<ForcedPlayerModels>,
    pub(in crate::app) player_presenter: PlayerPresenter,
    pub(in crate::app) entity_presenter: EntityPresenter,
    pub(in crate::app) event_presenter: EventPresenter,
    /// EV_NOAMMO for the local player: (weapon to move off, weapon that ran dry).
    pub(in crate::app) pending_out_of_ammo: Vec<(i32, i32)>,
    /// This frame's `CG_StepOffset` / landing dip, added to the render camera's height.
    pub(in crate::app) view_offset_z: f32,
    /// cg_fpls: the player whose head carries this frame's camera, and that eye (render space).
    pub(in crate::app) fpls_view: Option<(u16, [f32; 3])>,
    /// The last item the viewer picked up (icon qpath, when) for the HUD.
    pub(in crate::app) item_pickup: Option<(String, Instant)>,
    /// EV_LOCALTIMER generic timing bar: (started, duration ms).
    pub(in crate::app) timer_bar: Option<(Instant, i32)>,
    /// TaystJK `cg.reward*`: the currently displayed medal and its FIFO.
    pub(in crate::app) reward_active: Option<ActiveReward>,
    pub(in crate::app) reward_queue: VecDeque<RewardSpec>,
    pub(in crate::app) force_flash_until: Option<Instant>,
    /// `cg_entities[item].weapon`: item entities ignore a second pickup for 500 ms.
    pub(in crate::app) item_pickup_until: HashMap<i32, i32>,
    /// Weapons (bg_itemlist giTag) the viewer just picked up, for auto switching.
    pub(in crate::app) pending_weapon_select: Vec<i32>,
    /// cg_screenShake, mirrored from the app.
    pub(in crate::app) screen_shake_level: u8,
    /// jaPRO cgame options mirrored from the app (`cg_stylePlayer`, race timer...).
    pub(in crate::app) japro_cg: crate::japro_cg::JaproCgame,
    /// `cg_raceTimer` speed statistics for the current run.
    pub(in crate::app) race_stats: crate::japro_cg::RaceStats,
    /// The race readout for this frame (`None` outside a timed run).
    pub(in crate::app) race_timer_ui: Option<crate::japro_cg::RaceTimerUi>,
    /// Visual-only recorded race references. Kept as a Vec from day one so
    /// multi-ghost presentation does not require changing session ownership.
    pub(in crate::app) race_ghosts: Vec<race_ghost::RaceGhost>,
    /// Render Studio's local composite actors must survive the presenter's
    /// live-entity cleanup, but do not belong to gameplay's ghost collection.
    pub(in crate::app) studio_external_player_entities: Vec<u16>,
    /// Render Studio "Hide other players": only these clients are presented.
    pub(in crate::app) studio_visible_players: Option<Vec<u16>>,
    /// Studio follow camera is explicitly authored, even when there is no
    /// observer override and studio_presentation_view is None.
    pub(in crate::app) studio_camera_active: bool,
    /// Current Studio observer, supplied before camera-dependent presentation.
    /// Unlike gameplay's previous-frame camera hint, this survives teleports.
    pub(in crate::app) studio_presentation_view: Option<crate::cgame::player_presenter::Ghoul2PresentationView>,
    /// cg_specHud 4 free camera: the App camera (passed as the Ghoul2 view
    /// hint) owns culling/LOD, never the presented playerState's eye.
    pub(in crate::app) app_camera_view: bool,
    pub(in crate::app) race_ghost_alpha: f32,
    /// Exact predicted/followed sample used to compare the live racer against
    /// the synchronized ghost labels on this frame.
    pub(in crate::app) race_ghost_live_sample: Option<race_ghost::RaceGhostVisualSample>,
    /// jaPRO `lagometer`: frame / snapshot sample rings, fed as cgame reads snapshots
    /// and presents frames.
    pub(in crate::app) lagometer: crate::lagometer::Lagometer,
    /// `cg.mMapChange`: the server announced a map change (svc_mapchange).
    pub(in crate::app) map_change: bool,
    /// The open server vote, refreshed every frame.
    pub(in crate::app) vote_ui: Option<crate::vote::VoteUi>,
    /// Debounce state for the spectator "follow fastest" option.
    pub(in crate::app) follow_fastest: crate::japro_cg::FollowFastest,
    pub(in crate::app) sound_presenter: Option<crate::cgame::sound_presenter::SoundPresenter>,
    /// OpenJK FX system driven by CGame (missile trails, impacts, effect events).
    pub(in crate::app) weapon_fx: crate::cgame::weapon_fx::WeaponFx,
    /// Material/texture analysis cache used by inferred legacy-EFX lights.
    pub(in crate::app) fx_light_promoter: crate::fx::light_promotion::FxLightPromoter,
    pub(in crate::app) promote_fx_lights: u8,
    /// This frame's FX primitives, tessellated once the final camera is known.
    pub(in crate::app) fx_draws: crate::fx::system::FxDrawStream,
    pub(in crate::app) fx_runner_draws: Vec<(usize, u16)>,
    pub(in crate::app) fx_runner_cull: crate::fx::runner_cull::RunnerCullScratch,
    pub(in crate::app) gpu_commands: Option<crate::fx::gpu_sparks::GpuSparkCommands>,
    pub(in crate::app) gpu_draw_indices: Vec<(usize, u64)>,
    pub(in crate::app) gpu_pool: crate::fx::gpu_sparks::GpuSparkPool,
    /// Per-ID GPU ownership acknowledged to the worker for next frame.
    pub(in crate::app) gpu_owned: std::collections::HashSet<u64>,
    /// Latest renderer-acknowledged resident pipeline readiness, by alpha mode.
    pub(in crate::app) gpu_ready_modes: Arc<std::sync::atomic::AtomicU16>,
    /// RE_AddLightToScene-style FX lights in renderer coordinates.
    pub(in crate::app) fx_lights: Arc<Vec<TransientLight>>,
    /// Lit saber blades in renderer coordinates; clouds are kept off them.
    pub(in crate::app) fx_blades: Arc<Vec<crate::renderer::CloudForegroundBlade>>,
    pub(in crate::app) fx_surfaces: Arc<Vec<DynamicModelSurface>>,
    /// OpenJK CGame 2D effect stages (currently CG_SaberClashFlare).
    pub(in crate::app) screen_fx: Arc<Vec<crate::fx::draw::ScreenFxDraw>>,
    pub(in crate::app) dynamic_models: Arc<Vec<DynamicModelSurface>>,
    /// This frame's misc_model_static billboards for the renderer's impostor pass.
    pub(in crate::app) static_impostors: Option<Arc<crate::renderer::StaticImpostorFrame>>,
    /// The misc_model_static props missing from `dynamic_models` because the renderer keeps them.
    pub(in crate::app) static_props: Option<Arc<crate::renderer::StaticPropFrame>>,
    pub(in crate::app) client_perf: ClientFramePerf,
    /// CG_Mover inline BSP models for the current presentation frame.
    pub(in crate::app) inline_models: Arc<Vec<crate::renderer::InlineModelInstance>>,
    pub(in crate::app) logged_entity_summary: bool,
    pub(in crate::app) logged_dispatch_summary: bool,
    pub(in crate::app) event_debug_lines: VecDeque<String>,
    pub(in crate::app) event_stats: BTreeMap<EntityEvent, DemoEventStat>,
    pub(in crate::app) event_suppressed_duplicate: u64,
    pub(in crate::app) event_suppressed_zero: u64,
}

#[cfg(test)]
mod attacker_tests {
    use super::attacker_damage_transition;
    use jka_protocol::server::PlayerState;

    #[test]
    fn attacker_damage_feedback_requires_nonzero_changed_event() {
        let old = PlayerState::default();
        let mut next = old.clone();
        assert!(!attacker_damage_transition(&old, &next));
        next.set_field_bits("damageEvent", 1);
        assert!(!attacker_damage_transition(&old, &next));
        next.set_field_bits("damageCount", 25);
        assert!(attacker_damage_transition(&old, &next));
        assert!(!attacker_damage_transition(&next, &next));
    }
}

/// CPU-heavy CGame assets prepared while the challenge/gamestate handshake is
/// still in flight. Sound device creation intentionally remains on the main
/// thread; the expensive VFS/material/presenter work is safe to overlap.
pub(in crate::app) struct LiveCgamePrepared {
    pub(in crate::app) siege_catalog: jka_assets::siege::SiegeCatalog,
    pub(in crate::app) siege_classes: Vec<jka_assets::siege::SiegeClassVisual>,
    pub(in crate::app) player_presenter: PlayerPresenter,
    pub(in crate::app) entity_presenter: EntityPresenter,
    pub(in crate::app) fx_assets: jka_assets::pk3::AssetSearchPath,
    pub(in crate::app) stringed: Option<crate::cgame::stringed::StringEd>,
    pub(in crate::app) elapsed_ms: f64,
}

/// One map load, timed from what the player did (`devmap`, `connect`, the
/// server changing level) to the first frame that shows the map to them.
#[derive(Debug, Clone)]
pub(in crate::app) struct MapVisibleTiming {
    pub(in crate::app) request_id: u64,
    pub(in crate::app) started: Instant,
    pub(in crate::app) joining: bool,
    /// The renderer finished the world, still behind the loading screen.
    pub(in crate::app) world_ready_ms: Option<f64>,
}

#[derive(Debug, Clone)]
pub(in crate::app) struct LiveJoinTiming {
    pub(in crate::app) started: Instant,
    pub(in crate::app) server_info_ms: Option<f64>,
    pub(in crate::app) cgame_ready_ms: Option<f64>,
    pub(in crate::app) gamestate_ms: Option<f64>,
    pub(in crate::app) first_world_frame_ms: Option<f64>,
    /// Name advertised by getinfo; not proof that the BSP has been mounted.
    pub(in crate::app) advertised_map: Option<String>,
    pub(in crate::app) active_ms: Option<f64>,
    pub(in crate::app) prefetched_map: Option<String>,
}

impl LiveJoinTiming {
    pub(in crate::app) fn new() -> Self {
        Self {
            started: Instant::now(),
            server_info_ms: None,
            cgame_ready_ms: None,
            gamestate_ms: None,
            first_world_frame_ms: None,
            advertised_map: None,
            active_ms: None,
            prefetched_map: None,
        }
    }

    pub(in crate::app) fn elapsed_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }
}
