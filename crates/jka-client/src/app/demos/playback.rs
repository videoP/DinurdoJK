//! Demo playback.
use crate::app::{
    charset_glyph_uv, generic_timer_bar, offset_third_person_view, playerstate_vec3,
    probe_demo_gamestate, rendering_spectator_third_person, rendering_third_person, scene, ui, ActiveReward, App, ApplyLatchedScope,
    Arc, ClientGameState, ClothConfig, Cursor, DemoAdvance, DemoCameraSample, DemoFakeView,
    DemoReader, DemoViewMode, Duration, DynamicLightsMode,
    EntityEvent, FrontendPage, FxGeometryMode, GameSession, Ghoul2PresentationView, Instant,
    KeyCode, LivePredictionFrame, MapLoadingState, MissingMapPrompt, OverlayMode, Path,
    PresentationViewer, PresentedEntity, ProtocolSnapshot, RagdollConfig, ServerMessageDecoder,
    SessionPhase, SpectatorCameraMode, ThirdPersonViewInput, UiScoreEntry, UiScoreboard,
    ViewBobInput, ViewLatchMode, DEMO_FREE_SPEEDS, DEMO_FREE_SPEED_DEFAULT_INDEX,
    DEMO_FREE_ALTATTACK_MULTIPLIER, ET_PLAYER, REWARD_BLOB_MS,
    REWARD_ICON_SIZE, REWARD_TIME_MS,
};

use crate::camera::{offset_fighter_view, ThirdPersonCameraState, ThirdPersonSettings, ThirdPersonViewOutput};
use jka_movement::{TraceQuery, TraceResult, TraceWorld};

impl DemoCameraSample {
    fn audio_head(&self) -> Option<[f32; 3]> {
        (self.policy.pm_type != crate::cgame::PM_INTERMISSION)
            .then(|| scene::jka_position(self.eye_position))
    }
}

/// Remaining frames of the `cg_specCamDebug` log; 0 = off (the default).
static SPEC_CAM_DEBUG_FRAMES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[derive(Clone, Copy)]
struct SpecCamLast {
    epoch: Instant,
    wall: Instant,
    frame: u32,
    presentation_ms: f64,
    damp_ms: f64,
}
static SPEC_CAM_LAST: std::sync::Mutex<Option<SpecCamLast>> = std::sync::Mutex::new(None);

// A missing BSP is not an implicit camera collision. Keep worldless movement
// prediction disabled, but still run the ordinary OpenJK third-person camera
// with unobstructed presentation-only traces.
struct WorldlessCameraTrace;

impl TraceWorld for WorldlessCameraTrace {
    fn trace(&mut self, query: TraceQuery) -> TraceResult {
        TraceResult::clear(query.end)
    }

    fn point_contents(&mut self, _point: [f32; 3], _pass_entity: i32) -> i32 {
        0
    }
}

/// CG_Trace as the camera sees it this frame: the BSP plus the solid movers.
fn camera_trace_world<'a>(
    world: Option<&'a mut jka_movement::CollisionWorld>,
    session: Option<&'a GameSession>,
    predictor: &crate::net::Predictor,
    client_num: i32,
    teleported: bool,
) -> Option<crate::net::CameraTraceWorld<'a>> {
    let world = world?;
    let Some(session) = session else {
        return Some(crate::net::CameraTraceWorld::new(world, &[], 0, client_num, &[]));
    };
    // cg.physicsTime: nextSnap's time unless a teleport boundary is involved.
    let current = session.current_snapshot.as_ref();
    let next = session.next_snapshot.as_ref().filter(|next| !teleported
        && current.is_some_and(|current| !crate::cgame::snapshot_discontinuity(current, next)));
    let physics_time = next.or(current).map_or(0, |snapshot| snapshot.server_time);
    let passable = if session.live || session.local { predictor.passable_movers() } else { &[] };
    Some(crate::net::CameraTraceWorld::new(
        world, &session.presented_entities, physics_time, client_num, passable,
    ))
}

#[inline]
fn offset_third_person_view_optional_world<W: TraceWorld>(
    world: Option<&mut W>,
    settings: ThirdPersonSettings,
    state: &mut ThirdPersonCameraState,
    input: ThirdPersonViewInput,
) -> ThirdPersonViewOutput {
    match world {
        Some(world) => offset_third_person_view(world, settings, state, input),
        None => offset_third_person_view(&mut WorldlessCameraTrace, settings, state, input),
    }
}

/// TaystJK `BG_UnrestrainedPitchRoll` for the viewed playerState plus what
/// CG_CalcViewValues / CG_OffsetFighterView then read from the vehicle.
struct FighterView {
    /// cg.predictedVehicleState.viewangles (the presented vehicle's angles).
    angles: [f32; 3],
    camera: jka_assets::vehicle::VehicleCameraDefinition,
}

impl GameSession {
    /// `bg_fighterAltControl` (CVAR_SYSTEMINFO) from the connection's systeminfo.
    pub(in crate::app) fn fighter_alt_control(&self) -> bool {
        self.client_game.configstring(jka_protocol::session::CS_SYSTEMINFO)
            .and_then(|info| jka_protocol::commands::info_value(info, b"bg_fighterAltControl"))
            .and_then(|value| std::str::from_utf8(value).ok())
            .and_then(|value| value.trim().parse::<i32>().ok())
            .is_some_and(|value| value != 0)
    }

    /// The vehicle `vehicle_num` is a VH_FIGHTER (`m_pVehicleInfo->type`).
    pub(in crate::app) fn ridden_fighter(&self, vehicle_num: i32) -> Option<jka_assets::vehicle::VehicleDefinition> {
        self.ridden_vehicle_definition(vehicle_num).filter(|vehicle| {
            vehicle.vehicle_type.as_deref().is_some_and(|kind| kind.eq_ignore_ascii_case("VH_FIGHTER"))
        })
    }

    fn fighter_view(&self, sample: &DemoCameraSample) -> Option<FighterView> {
        // ps->clientNum < MAX_CLIENTS && ps->m_iVehicleNum && fighter && bg_fighterAltControl
        if !(0..32).contains(&sample.client_num) || sample.policy.vehicle_num == 0 || !self.fighter_alt_control() {
            return None;
        }
        let vehicle = self.ridden_fighter(sample.policy.vehicle_num)?;
        let angles = self.presented_entities.iter()
            .find(|entity| i32::from(entity.number) == sample.policy.vehicle_num)?
            .angles;
        Some(FighterView { angles, camera: vehicle.camera })
    }

    /// The yaw of the Rancor holding the viewed player, for
    /// CG_OffsetThirdPersonView ("only possibility for now").
    fn held_by_rancor_yaw(&self) -> Option<f32> {
        let ps = self.presented_player_state()?;
        let holder = crate::cgame::monster_holder(|name| ps.field_i32(name))?;
        self.presented_entities.iter()
            .find(|entity| entity.number == holder
                && entity.state.field_i32("NPC_class") == Some(crate::cgame::CLASS_RANCOR))
            .map(|entity| entity.angles[1])
    }

    pub(in crate::app) fn set_playback_rate(
        &mut self,
        now: Instant,
        rate: f64,
    ) -> Result<(), String> {
        if !rate.is_finite() || rate < 0.0 || rate > 100.0 {
            return Err("DEMO SPEED MUST BE BETWEEN 0 AND 100 (REVERSE NEEDS CHECKPOINTS)".into());
        }
        let timeline = self
            .timeline
            .as_mut()
            .ok_or_else(|| "DEMO PLAYBACK CLOCK WAS NOT INITIALIZED".to_owned())?;
        timeline.set_rate(now, rate);
        if let Some(sound) = &mut self.sound_presenter {
            sound.set_rate(rate as f32);
        }
        Ok(())
    }

    /// Change the UI playback speed without changing pause state. The play/pause
    /// control owns whether time advances; the speed control owns resume speed.
    pub(in crate::app) fn set_playback_speed(
        &mut self,
        now: Instant,
        speed: f64,
    ) -> Result<(), String> {
        if !speed.is_finite() || speed <= 0.0 || speed > 100.0 {
            return Err("DEMO SPEED MUST BE GREATER THAN 0 AND AT MOST 100".into());
        }
        let timeline = self
            .timeline
            .as_mut()
            .ok_or_else(|| "DEMO PLAYBACK CLOCK WAS NOT INITIALIZED".to_owned())?;
        if timeline.rate == 0.0 {
            timeline.resume_rate = speed;
        } else {
            timeline.set_rate(now, speed);
            if let Some(sound) = &mut self.sound_presenter {
                sound.set_rate(speed as f32);
            }
        }
        Ok(())
    }

    pub(in crate::app) fn toggle_pause(&mut self, now: Instant) -> Result<f64, String> {
        let timeline = self
            .timeline
            .as_mut()
            .ok_or_else(|| "DEMO PLAYBACK CLOCK WAS NOT INITIALIZED".to_owned())?;
        timeline.toggle_pause(now);
        if let Some(sound) = &mut self.sound_presenter {
            sound.set_rate(timeline.rate as f32);
        }
        Ok(timeline.rate)
    }

    pub(in crate::app) fn playback_rate(&self) -> Option<f64> {
        self.timeline.map(|timeline| timeline.rate)
    }

    /// Freeze completed demo playback on the final authoritative snapshot instead
    /// of tearing down the CGame session. Keeping the session alive preserves the
    /// rendered world, camera/follow mode, scoreboard and seek controls so the
    /// user can scrub back and resume from the timeline.
    pub(in crate::app) fn hold_demo_end(&mut self, now: Instant) -> Result<(), String> {
        if self.live || self.local {
            return Ok(());
        }
        let final_server_time = self
            .current_snapshot
            .as_ref()
            .map(|snapshot| snapshot.server_time)
            .ok_or_else(|| "DEMO HAS NO FINAL SNAPSHOT".to_owned())?;
        let timeline = self
            .timeline
            .as_mut()
            .ok_or_else(|| "DEMO PLAYBACK CLOCK WAS NOT INITIALIZED".to_owned())?;

        // Clamp away any wall-clock overshoot from the frame that discovered EOF,
        // then pause. set_rate(0) intentionally leaves resume_rate unchanged.
        timeline.seek(now, f64::from(final_server_time));
        timeline.set_rate(now, 0.0);
        if let Some(sound) = &mut self.sound_presenter {
            sound.set_rate(0.0);
        }
        Ok(())
    }

    pub(in crate::app) fn set_audio_suppressed(&mut self, suppressed: bool) {
        if self.suppress_audio == suppressed {
            return;
        }
        self.suppress_audio = suppressed;
        // Stop anything already queued/looping at the boundary. On resume the
        // destination frame rebuilds valid loops and future one-shots normally.
        if let Some(sound) = &mut self.sound_presenter {
            sound.clear();
        }
    }

    pub(in crate::app) fn demo_duration_ms(&self) -> Option<i32> {
        self.demo_index.as_ref().map(|index| index.duration_ms())
    }

    pub(in crate::app) fn demo_elapsed_ms(&self, now: Instant) -> Option<f64> {
        let first = f64::from(self.demo_index.as_ref()?.first_active_server_time?);
        let current = self.timeline?.target_time_ms(now);
        Some((current - first).clamp(0.0, f64::from(self.demo_duration_ms()?.max(0))))
    }

    /// Rebuild the scoreboard from demo-indexed `scores` commands instead of
    /// trying to ask a non-existent historical server for fresh data. Team/top
    /// scores come from the *current* CS_SCORES1/2 state so they remain exact
    /// between sparse recorded scoreboard payloads and after seeks.
    pub(in crate::app) fn demo_scoreboard_ui(
        &self,
        now: Instant,
        score_deaths_mode: i32,
    ) -> Option<UiScoreboard> {
        if self.live {
            return None;
        }
        let elapsed_ms = self.demo_elapsed_ms(now)?.round() as i32;
        let gametype = self.client_game.gametype();
        let limits = self.client_game.match_limits();
        let sample = self.demo_index.as_ref()?.scoreboard_at(elapsed_ms);
        let current_team_scores = [limits.scores1, limits.scores2];
        let team_scores = if self
            .client_game
            .configstring(crate::cgame::CS_SCORES1)
            .is_some()
            || self
                .client_game
                .configstring(crate::cgame::CS_SCORES2)
                .is_some()
        {
            current_team_scores
        } else {
            sample.map_or(current_team_scores, |sample| sample.team_scores)
        };
        let mut entries = sample
            .map(|sample| {
                sample
                    .entries
                    .iter()
                    .map(|entry| {
                        // Client slot is the stable wire identity. If a user
                        // renamed or changed teams after this score payload,
                        // present the current CS_PLAYERS identity while keeping
                        // the score/ping/time values from the recorded command.
                        let current = usize::try_from(entry.client).ok().and_then(|client| {
                            self.client_game.client_info(client, &self.siege_classes)
                        });
                        let counted = usize::try_from(entry.client)
                            .ok()
                            .filter(|&client| client < self.client_deaths.len())
                            .map(|client| self.client_deaths[client]);
                        let deaths = match score_deaths_mode {
                            0 => None,
                            1 => entry.deaths,
                            2 => entry.deaths.or(counted),
                            3 => counted,
                            _ => entry.deaths,
                        };
                        UiScoreEntry {
                            client: entry.client,
                            name: current
                                .as_ref()
                                .map_or_else(|| entry.name.clone(), |info| info.name.clone()),
                            score: entry.score,
                            powerups: entry.powerups,
                            captures: entry.captures,
                            assists: entry.assists,
                            defends: entry.defends,
                            deaths,
                            ping: entry.ping,
                            time: entry.time,
                            team: current.as_ref().map_or(entry.team, |info| info.team),
                            siege_class: current.as_ref().map_or_else(
                                || entry.siege_class.clone(),
                                |info| info.siege_class.clone(),
                            ),
                            siege_icon: None,
                            // Recorded demos do not have a live local ping stream to
                            // validate the spectator-follow heuristic against.
                            spectating_you: false,
                            muted: false,
                            translate_checked: None,
                            translate_source: None,
                            crowned: false,
                            model: String::new(),
                            model_fallback: String::new(),
                            h2h: None,
                            accuracy: entry.accuracy,
                            excellent: entry.excellent,
                            gauntlet: entry.gauntlet,
                            perfect: entry.perfect,
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        // A recorded score payload may be a couple of seconds old. The POV's
        // own PERS_SCORE is carried in every playerState, so refresh that row
        // when it already exists without fabricating ping/time for missing rows.
        if let Some(snapshot) = self.current_snapshot.as_ref() {
            if let Some(client) = snapshot.player_state.field_i32("clientNum") {
                if let Some(entry) = entries.iter_mut().find(|entry| entry.client == client) {
                    if let Some(score) = snapshot.player_state.persistant.first() {
                        entry.score = *score;
                    }
                }
            }
        }

        let scoreboard_icon_paths = if gametype == 7 {
            crate::app::siege::siege_scoreboard_icons(&mut entries, &self.siege_catalog)
        } else {
            Vec::new()
        };
        let show_deaths = score_deaths_mode != 0
            && !matches!(gametype, 3 | 4 | 8)
            && entries.iter().any(|entry| entry.deaths.is_some());
        Some(UiScoreboard {
            team_scores,
            ready_clients: 0,
            team_game: gametype >= 6,
            ctf: gametype == 8,
            siege: gametype == 7,
            siege_win_team: self.client_game.siege_win_team(),
            spectator_scores: matches!(gametype, 3 | 4),
            show_deaths,
            icon_paths: scoreboard_icon_paths,
            entries,
            chrome: Default::default(),
        })
    }

    pub(in crate::app) fn demo_followed_client(&self) -> Option<i32> {
        self.current_snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.player_state.field_i32("clientNum"))
    }

    /// Every connected player of the recording right now (client info
    /// configstrings), flagged when visible in this snapshot.
    pub(in crate::app) fn demo_all_players(&self) -> Vec<(i32, String, bool)> {
        let visible = self.demo_visible_players();
        (0..32usize).filter_map(|c| {
            let name = self.client_game.client_name(c).filter(|n| !n.trim().is_empty())?;
            let client = c as i32;
            Some((client, name, visible.iter().any(|v| v.0 == client)))
        }).collect()
    }

    pub(in crate::app) fn demo_visible_players(&self) -> Vec<(i32, String)> {
        let authoritative = self.demo_followed_client();
        let mut out = Vec::<(i32, String)>::new();
        for client in authoritative.into_iter().chain(
            self.presented_entities
                .iter()
                .filter(|entity| entity.entity_type == ET_PLAYER)
                .map(|entity| i32::from(entity.number)),
        ) {
            if out.iter().any(|(existing, _)| *existing == client) {
                continue;
            }
            let name = usize::try_from(client)
                .ok()
                .and_then(|client| self.client_game.client_info(client, &self.siege_classes))
                .map(|info| info.name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("CLIENT {client}"));
            out.push((client, name));
        }
        out.sort_by_key(|(client, _)| *client);
        out
    }

    pub(in crate::app) fn demo_fake_view(&self, client_num: i32) -> Option<DemoFakeView> {
        let entity = self.presented_entities.iter().find(|entity| {
            entity.entity_type == ET_PLAYER && i32::from(entity.number) == client_num
        })?;
        // Remote demos do not carry another client's playerState/viewheight, so this
        // is intentionally a presentation approximation. Standing eye height is the
        // JKA player-view default; authoritative POV keeps the exact playerState path.
        let mut eye = entity.origin;
        eye[2] += 26.0;
        let eye_position = self.fpls_view
            .filter(|(number, _)| *number == entity.number)
            .map_or_else(|| scene::render_position(eye), |(_, head)| head);
        Some(DemoFakeView {
            client_num,
            native_origin: entity.origin,
            eye_position,
            view_angles: entity.angles,
            velocity: [
                entity.state.field_f32("pos.trDelta[0]").unwrap_or(0.0),
                entity.state.field_f32("pos.trDelta[1]").unwrap_or(0.0),
                entity.state.field_f32("pos.trDelta[2]").unwrap_or(0.0),
            ],
            health: entity.state.field_i32("health").unwrap_or(100),
            weapon: entity.state.field_i32("weapon").unwrap_or(0),
            legs_anim: entity.state.field_i32("legsAnim").unwrap_or(0),
        })
    }

    pub(in crate::app) fn demo_area_mask(&self) -> Option<[u8; 32]> {
        self.current_snapshot
            .as_ref()
            .map(|snapshot| snapshot.area_mask)
    }

    pub(in crate::app) fn reset_demo_stream_for_seek(&mut self) {
        crate::ninja_fire_debug::clear();
        // An active Ocean2 field shares the private Ninja timeline epoch with
        // rivers. Seeking must invalidate it even without river actor capture.
        if jka_river::river_ninja::actor_capture_requested() || jka_ninja::INCLUDED {
            jka_river::river_ninja::invalidate_timeline();
        }
        self.reader = DemoReader::new(Cursor::new(self.demo_bytes.clone()));
        self.decoder = ServerMessageDecoder::new();
        self.messages = 0;
        self.snapshots = 0;
        self.phase = SessionPhase::WaitingForMap;
        self.gameplay_media_finished = false;
        self.gameplay_media_load = None;
        self.registered_media = Default::default();
        self.map_name = None;
        self.pending_snapshot = None;
        self.current_snapshot = None;
        self.next_snapshot = None;
        self.first_server_time = None;
        self.timeline = None;
        self.eof = false;
        self.player_position = None;
        self.player_view = None;
        self.other_player_views = Default::default();
        self.presented_player_state = None;
        self.audio_followed_entity = None;
        self.demo_spectator_camera_mode = None;
        self.client_deaths = [0; 32];
        self.attacker_damage_seen = false;
        self.extension_events.clear();
        self.extension_last_damage = None;
        self.client_game = ClientGameState::new();
        self.siege_extended.fill(super::super::session::types::SiegeExtendedClient::default());
        self.siege_respawn_time = 0;
        self.siege_last_countdown = 0;
        self.presented_entities.clear();
        self.permanent_entities.clear();
        self.event_presenter.clear();
        self.reward_active = None;
        self.reward_queue.clear();
        if let Some(sound) = &mut self.sound_presenter {
            sound.clear();
        }
        self.weapon_fx.reset_for_seek(0);
        self.player_presenter.reset_for_seek();
        self.fx_draws.clear();
        self.fx_runner_draws.clear();
        self.gpu_commands = None;
        self.gpu_draw_indices.clear();
        self.gpu_pool = crate::fx::gpu_sparks::GpuSparkPool::default();
        self.gpu_owned.clear();
        self.weapon_fx.set_gpu_owned(std::collections::HashSet::new());
        self.water_wake.clear();
        self.fx_lights = Arc::new(Vec::new());
        self.fx_blades = Arc::new(Vec::new());
        self.fx_surfaces = Arc::new(Vec::new());
        self.dynamic_models = Arc::new(Vec::new());
        self.static_props = None;
        self.inline_models = Arc::new(Vec::new());
        self.clear_event_stats();
    }

    pub(in crate::app) fn seek_demo(
        &mut self,
        now: Instant,
        elapsed_ms: i32,
    ) -> Result<DemoCameraSample, String> {
        self.seek_demo_reporting(now, elapsed_ms, |_, _| {})
    }

    pub(in crate::app) fn seek_demo_reporting(
        &mut self, now: Instant, elapsed_ms: i32, progress: impl FnMut(u64, u64),
    ) -> Result<DemoCameraSample, String> {
        if self.live {
            return Err("DEMO SEEK IS NOT AVAILABLE FOR LIVE SESSIONS".into());
        }
        self.seeking_demo = true;
        let result = self.seek_demo_inner_reporting(now, elapsed_ms, progress);
        self.seeking_demo = false;
        result
    }

    pub(in crate::app) fn seek_demo_inner(
        &mut self,
        now: Instant,
        elapsed_ms: i32,
    ) -> Result<DemoCameraSample, String> {
        self.seek_demo_inner_reporting(now, elapsed_ms, |_, _| {})
    }

    fn seek_demo_inner_reporting(
        &mut self, now: Instant, elapsed_ms: i32, mut progress: impl FnMut(u64, u64),
    ) -> Result<DemoCameraSample, String> {
        let (first, duration) = {
            let index = self
                .demo_index
                .as_ref()
                .ok_or_else(|| "DEMO TIMELINE INDEX IS UNAVAILABLE".to_owned())?;
            let first = index
                .first_active_server_time
                .ok_or_else(|| "DEMO TIMELINE HAS NO ACTIVE START".to_owned())?;
            (first, index.duration_ms())
        };
        let elapsed_ms = elapsed_ms.clamp(0, duration);
        let target = first.saturating_add(elapsed_ms);
        let total = elapsed_ms.max(1) as u64;
        progress(0, total);
        let (rate, resume_rate) = self
            .timeline
            .map(|timeline| (timeline.rate, timeline.resume_rate))
            .unwrap_or((1.0, 1.0));

        self.reset_demo_stream_for_seek();
        let _map = self.read_until_map()?;
        let _ = self.begin_after_map_load(now)?;

        let mut sampled = 0_u32;
        while self
            .next_snapshot
            .as_ref()
            .is_some_and(|snapshot| target >= snapshot.server_time)
        {
            self.client_game.transition_snapshot(target)?;
            self.current_snapshot = self.next_snapshot.take();
            self.next_snapshot = self.read_next_snapshot()?;
            self.client_game
                .set_next_snapshot(self.next_snapshot.as_ref())?;
            sampled += 1;
            if sampled % 32 == 0 {
                let done = self.current_snapshot.as_ref().map_or(0, |s| s.server_time.saturating_sub(first).max(0)) as u64;
                progress(done.min(total), total);
            }
        }
        progress(total, total);

        // Seeking reconstructs authoritative CGame state, but transient effects
        // from the replay-to-target pass must not burst onto the destination frame.
        // Keep the one persistent client-side statistic TaystJK needs for
        // cg_scoreDeaths 2/3 so seeking does not reset the displayed count.
        for event in self.client_game.drain_presentation_events() {
            if event.event == EntityEvent::EV_OBITUARY {
                if let Some(target) = event
                    .state
                    .field_i32("otherEntityNum")
                    .and_then(|target| usize::try_from(target).ok())
                    .filter(|&target| target < self.client_deaths.len())
                {
                    self.client_deaths[target] = self.client_deaths[target].saturating_add(1);
                }
            }
        }
        let _ = self.client_game.drain_event_check_traces();
        // Replayed server commands are historical at the seek destination. The App
        // reconstructs chat/centerprint explicitly from the indexed demo timeline.
        let _ = self.client_game.drain_notices();
        self.event_presenter.clear();
        if let Some(sound) = &mut self.sound_presenter {
            sound.clear();
            sound.set_rate(rate as f32);
        }
        self.weapon_fx.reset_for_seek(target);
        self.weapon_fx.begin_frame(target);
        self.presented_entities = self.client_game.present_entities_at(f64::from(target))?;
        crate::cgame::append_permanent_entities(
            &mut self.presented_entities,
            &self.permanent_entities,
            target,
        );
        let sample = self
            .update_presented_player_state(f64::from(target), target, true, None, None)
            .ok_or_else(|| "DEMO SEEK TARGET HAS NO CAMERA PLAYERSTATE".to_owned())?;
        self.audio_followed_entity = self.presented_player_state()
            .and_then(crate::cgame::presented_player_state_entity);
        self.player_position = Some(glam::Vec3::from_array(sample.player_position));
        self.player_view = None;
        self.other_player_views = Default::default();
        if let Some(timeline) = &mut self.timeline {
            timeline.seek(now, f64::from(target));
            timeline.rate = rate;
            timeline.resume_rate = resume_rate;
        }
        Ok(sample)
    }

    pub(in crate::app) fn read_until_map(&mut self) -> Result<String, String> {
        loop {
            // A normal JKA gamestate packet ends before the first snapshot, but
            // preserve a snapshot if a compatible producer places both in one
            // server message. The shared decoder has already consumed the whole
            // packet, so dropping that snapshot here would move playback's first
            // visible frame forward by one message.
            if let Some(snapshot) = self.read_next_message()? {
                if self.pending_snapshot.is_none() {
                    self.pending_snapshot = Some(snapshot);
                }
            }
            if let Some(map) = self.map_name.clone().or_else(|| self.decoder.map_name()) {
                self.map_name = Some(map.clone());
                return Ok(map);
            }
            if self.eof {
                return Err(format!(
                    "DEMO REACHED EOF BEFORE GAMESTATE MAP: {}",
                    self.qpath
                ));
            }
        }
    }
}

impl App {
    /// Effective third-person damping for this presentation frame, without
    /// changing the user's archived camera/target damping cvars.
    pub(in crate::app) fn third_person_for_strafehelper(&self) -> crate::camera::ThirdPersonSettings {
        crate::cgame::view::third_person_strafehelper_damping(
            self.third_person, self.strafe_helper.flags,
        )
    }

    pub(in crate::app) fn play_selected_demo(&mut self) {
        self.play_selected_demo_from(None);
    }

    pub(in crate::app) fn play_selected_demo_at(&mut self, elapsed_ms: i32) {
        self.play_selected_demo_from(Some(elapsed_ms.max(0)));
    }

    pub(in crate::app) fn play_selected_demo_from(&mut self, start_elapsed_ms: Option<i32>) {
        // Demo presentation assets are opened before the demo's map request, so
        // apply map-scoped CVAR_LATCH values at this boundary too.
        self.apply_latched_console_cvars(ApplyLatchedScope::MapLoad);
        self.sync_pbr();
        if self.demo_entries.is_empty() {
            self.console_status = "NO DEMO SELECTED".into();
            return;
        }
        self.demo_selected = self.demo_selected.min(self.demo_entries.len() - 1);
        let demo_name = self.demo_entries[self.demo_selected].demo_name.clone();
        let source_game = self.demo_browser_game_path();
        self.play_demo_named_from_source(&demo_name, start_elapsed_ms, source_game, true);
    }

    pub(in crate::app) fn play_demo_named(&mut self, argument: &str) {
        self.play_demo_named_from(argument, None);
    }

    pub(in crate::app) fn play_demo_named_from(
        &mut self,
        argument: &str,
        start_elapsed_ms: Option<i32>,
    ) {
        self.leave_render_studio_for_launch();
        // Console /demo preserves normal JKA lookup semantics: active fs_game
        // shadows base. The browser passes an explicit source directory instead.
        self.play_demo_named_from_source(argument, start_elapsed_ms, self.game.clone(), false);
    }

    pub(in crate::app) fn play_demo_named_from_source(
        &mut self,
        argument: &str,
        start_elapsed_ms: Option<i32>,
        source_game: Option<std::path::PathBuf>,
        source_only: bool,
    ) -> bool {
        self.leave_render_studio_for_launch();
        if self.demo_video_export.is_some() {
            self.cancel_demo_video_export();
        }
        self.demo_export_in_ms = None;
        self.demo_export_out_ms = None;
        let argument = argument.trim().trim_matches('"');
        if argument.is_empty() {
            self.push_console_line("^3demo <demoname>".to_owned());
            return false;
        }
        let mut name = argument.replace('\\', "/");
        if let Some(stripped) = name.strip_prefix("demos/") {
            name = stripped.to_owned();
        }
        let demo_name = name.strip_suffix(".dm_26").unwrap_or(&name).to_owned();
        if demo_name.is_empty()
            || Path::new(&demo_name).components().any(|component| {
                matches!(
                    component,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            })
        {
            self.push_console_line("^1demo name must stay inside demos/".to_owned());
            return false;
        }
        let qpath = format!("demos/{demo_name}.dm_26");
        const MAX_DEMO_FILE_BYTES: usize = 512 * 1024 * 1024;

        // Open through the *current* VFS before disconnecting. This preserves
        // mod-local demo lookup when /demo is issued while connected to that mod.
        println!("DEMO: {qpath}");
        let mut assets = match if source_only {
            let roots = jka_assets::pk3::configured_filesystem_roots(&self.base);
            jka_assets::pk3::AssetSearchPath::open_search_dirs(
                jka_assets::pk3::filesystem_game_layer_dirs(&self.base, source_game.as_deref(), &roots)
            )
        } else {
            jka_assets::pk3::AssetSearchPath::open_game(&self.base, source_game.as_deref())
        } {
            Ok(assets) => assets,
            Err(error) => {
                self.console_status = format!("DEMO ASSET PATH ERROR: {error}");
                self.push_console_line(format!("^1{}", self.console_status));
                return false;
            }
        };
        let asset = match assets.read(&qpath, MAX_DEMO_FILE_BYTES) {
            Ok(Some(asset)) => asset,
            Ok(None) => {
                self.console_status = format!("DEMO NOT FOUND: {qpath}");
                self.push_console_line(format!("^1{}", self.console_status));
                return false;
            }
            Err(error) => {
                self.console_status = format!("DEMO READ ERROR: {error}");
                self.push_console_line(format!("^1{}", self.console_status));
                return false;
            }
        };
        self.play_demo_asset(qpath, asset, start_elapsed_ms)
    }

    /// Play a `.dm_26` supplied as an absolute path (dragged onto the exe or
    /// passed on the command line) rather than found through the VFS.
    pub(in crate::app) fn play_demo_file(&mut self, path: &Path) -> bool {
        self.leave_render_studio_for_launch();
        if self.demo_video_export.is_some() {
            self.cancel_demo_video_export();
        }
        self.demo_export_in_ms = None;
        self.demo_export_out_ms = None;
        const MAX_DEMO_FILE_BYTES: u64 = 512 * 1024 * 1024;
        println!("DEMO FILE: {}", path.display());
        let bytes = match std::fs::metadata(path) {
            Ok(meta) if meta.len() > MAX_DEMO_FILE_BYTES => Err("file is too large".to_owned()),
            Ok(_) => std::fs::read(path).map_err(|error| error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(error) => {
                self.console_status = format!("DEMO READ ERROR: {}: {error}", path.display());
                self.push_console_line(format!("^1{}", self.console_status));
                return false;
            }
        };
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let asset = jka_assets::pk3::Asset { bytes, source: path.to_path_buf() };
        let extension = path.extension().and_then(|value| value.to_str()).unwrap_or("dm_26");
        self.play_demo_asset(format!("demos/{stem}.{extension}"), asset, None)
    }

    fn play_demo_asset(
        &mut self,
        qpath: String,
        mut asset: jka_assets::pk3::Asset,
        start_elapsed_ms: Option<i32>,
    ) -> bool {
        let extension = Path::new(&qpath).extension().and_then(|value| value.to_str()).unwrap_or_default();
        if !(extension.eq_ignore_ascii_case("dm_15") || extension.eq_ignore_ascii_case("dm_16")) {
            return self.play_protocol_26_demo(qpath, asset, start_elapsed_ms, None);
        }
        // A long recording takes seconds to convert. The render thread draws the
        // loading screen meanwhile, as it does while the session is built.
        let started = Instant::now();
        let previous = self.loading.take();
        let map_name = jka_protocol::jk2::demo::first_map_name(&asset.bytes).unwrap_or_default();
        let mut loading = MapLoadingState::new(self.latest_request_id.wrapping_add(1), map_name, self.game.as_deref());
        loading.apply_prepare_options(&self.current_map_prepare_options());
        loading.converting_demo = true;
        self.loading = Some(loading);
        self.publish_ui();
        let playing = match self.convert_jk2_demo(&asset.bytes) {
            Ok((bytes, minor)) => {
                asset.bytes = bytes;
                self.play_protocol_26_demo(qpath, asset, start_elapsed_ms, Some((minor, started)))
            }
            Err(error) => { self.push_console_line(error); false }
        };
        if self.loading.as_ref().is_some_and(|loading| loading.converting_demo) {
            // Rejected before playback took over the loading screen.
            self.loading = previous;
            self.publish_ui();
        }
        playing
    }

    /// The protocol-26 presentation stream and the JK2 1.0x minor version.
    fn convert_jk2_demo(&self, bytes: &[u8]) -> Result<(Vec<u8>, u8), String> {
        let started = Instant::now();
        let conversion = jka_protocol::jk2::presentation::convert_demo(bytes)
            .map_err(|error| format!("^1JK2 demo presentation: {error}"))?;
        let minor = match conversion.version { jka_protocol::jk2::Version::V102 => 2, jka_protocol::jk2::Version::V104 => 4 };
        if let Some(missing) = jka_assets::pk3::missing_jk2_stock_archive(&self.base, &self.fs_roots, minor) {
            return Err(format!("^1JK2 {} requires {missing} in fs_jk2basepath/base or fs_jk2cdpath/base", conversion.version.name()));
        }
        println!("JK2 {} presentation: {} snapshots, {} unmapped events omitted, {:.0} ms; source demo remains unchanged", conversion.version.name(), conversion.snapshots, conversion.omitted_events, started.elapsed().as_secs_f64() * 1000.0);
        Ok((conversion.bytes, minor))
    }

    /// `jk2`: minor version of a converted recording and when its loading began.
    fn play_protocol_26_demo(
        &mut self,
        qpath: String,
        asset: jka_assets::pk3::Asset,
        start_elapsed_ms: Option<i32>,
        jk2: Option<(u8, Instant)>,
    ) -> bool {
        let source = asset.source.display().to_string();
        crate::logging::write_line_with_path(
            crate::logging::Level::Info,
            format_args!("DEMO SOURCE: {source} ({} bytes)", asset.bytes.len()),
            asset.source.clone(),
        );
        let probe = match probe_demo_gamestate(&asset.bytes) {
            Ok(probe) => probe,
            Err(error) => {
                self.console_status = error;
                self.push_console_line(format!("^1{}", self.console_status));
                return false;
            }
        };

        // OpenJK disconnects the old client before pumping the demo to CA_PRIMED,
        // but CA_LOADING/CA_PRIMED always render a loading-information screen. Our
        // old path used the generic "return to main menu" disconnect, which sent
        // UnloadMap and briefly exposed the renderer's no-world fog clear. Tear
        // down authority without touching the currently presented GPU world.
        let transitioning_from_active_session = self.net.is_some()
            || self.game_session.is_some()
            || self.local_server.is_some()
            || !self.front_end;
        if transitioning_from_active_session { self.disconnect_for_demo_transition(); }
        self.clear_session_chatbox();
        self.clear_demo_console_history();
        self.select_demo_asset_game(jk2.map(|(minor, _)| minor));
        if let Err(error) =
            self.set_session_fs_game_preserving_rendered_world(&probe.fs_game, "demo gamestate")
        {
            self.console_status = format!("DEMO FS_GAME ERROR: {error}");
            self.push_console_line(format!("^1{}", self.console_status));
            if transitioning_from_active_session {
                self.disconnect_to_main_menu();
            }
            return false;
        }

        // Demo gamestate references are authoritative for this playback's
        // downloads too. Apply before the BSP and presenter VFS are opened.
        if jka_assets::pk3::set_server_referenced_paks(&probe.referenced_paks) {
            self.pk3_manager_loaded = false;
            self.reset_asset_catalogs_for_game_change();
            self.invalidate_studio_sources();
        }

        // Establish CA_LOADING-equivalent presentation before the expensive CGame
        // asset build. `unknownmap_mp` is resident on the renderer, so the next
        // present is intentional even if presenter/VFS setup takes a while.
        let mut loading = MapLoadingState::new(self.latest_request_id.wrapping_add(1),
            probe.map_name.clone(), self.game.as_deref());
        loading.apply_prepare_options(&self.current_map_prepare_options());
        if let Some((_, started)) = jk2 { loading.started_at = started; }
        self.loading = Some(loading);
        self.console_status = format!("LOADING DEMO MAP {}...",probe.map_name);
        self.publish_ui();

        // The gamestate names the map, so let it load while the CGame is built.
        let early_source = scene::MapSource::Bsp(probe.map_name.clone());
        let early_request = scene::verify_map_source_exists(&self.base, self.game.as_deref(), &early_source)
            .is_ok()
            .then(|| self.request_demo_map(early_source, probe.sub_bsp_names));

        let mut playback = match self.build_demo_session(qpath.clone(), source, asset.bytes, early_request) {
            Ok(playback) => playback,
            Err(error) => {
                self.console_status = error;
                self.push_console_line(format!("^1{}", self.console_status));
                self.loading = None;
                self.disconnect_to_main_menu();
                return false;
            }
        };
        let map_name = match playback.read_until_map() {
            Ok(map_name) => map_name,
            Err(error) => {
                self.console_status = error;
                self.push_console_line(format!("^1{}", self.console_status));
                eprintln!("{}", self.console_status);
                self.loading = None;
                self.disconnect_to_main_menu();
                return false;
            }
        };
        let map_requested = early_request.is_some()
            && Self::normalized_bsp_name(&map_name) == Self::normalized_bsp_name(&probe.map_name);
        if Self::normalized_bsp_name(&map_name) != Self::normalized_bsp_name(&probe.map_name) {
            eprintln!(
                "DEMO GAMESTATE PROBE MAP MISMATCH: probe={} playback={}",
                probe.map_name, map_name
            );
        }
        self.console_status = format!("DEMO GAMESTATE READY: {qpath} -> {map_name}");
        self.push_console_line(format!("^2{}", self.console_status));
        println!("{}", self.console_status);
        // A console-row launch stores its relative timestamp only after all demo
        // open/gamestate work has succeeded, so a failed launch cannot poison the
        // next ordinary /demo command.
        self.demo_launch_seek_ms = start_elapsed_ms.map(|value| value.max(0));
        if map_requested {
            self.game_session = Some(playback);
            return true;
        }
        let map_source = scene::MapSource::Bsp(map_name.clone());
        match scene::verify_map_source_exists(&self.base, self.game.as_deref(), &map_source) {
            Ok(()) => {
                self.game_session = Some(playback);
                self.request_map(map_source);
            }
            Err(error) => {
                self.console_status = format!("DEMO MAP NOT FOUND: {map_name}");
                self.push_console_line(format!(
                    "^3Demo map is not installed locally:^7 {map_name}"
                ));
                self.game_session = Some(playback);
                // The missing-map prompt is the next authoritative screen; do
                // not leave the opaque retained loading UI above the egui dialog.
                self.loading = None;
                self.demo_missing_map_prompt = Some(MissingMapPrompt {
                    map_name,
                    reason: error,
                });
                self.egui_repaint_requested = true;
                self.publish_ui();
            }
        }
        true
    }

    pub(in crate::app) fn choose_demo_missing_map_exit(&mut self) {
        let map_name = self
            .demo_missing_map_prompt
            .take()
            .map(|prompt| prompt.map_name)
            .unwrap_or_else(|| "unknown map".to_owned());
        self.game_session = None;
        self.clear_demo_console_history();
        self.clear_session_chatbox();
        self.live_without_world = false;
        self.demo_without_world = false;
        self.restore_startup_game();
        self.front_end = true;
        self.frontend_page = FrontendPage::PlayDemo;
        self.menu_selected = 0;
        self.set_overlay(OverlayMode::Game);
        self.console_status = format!("DEMO ABORTED - MAP NOT INSTALLED: {map_name}");
        self.push_console_line(format!("^3{}", self.console_status));
        self.publish_snapshot();
        self.publish_ui();
        self.request_frontend_background();
    }

    pub(in crate::app) fn choose_demo_missing_map_continue(&mut self) {
        let Some(prompt) = self.demo_missing_map_prompt.take() else {
            return;
        };
        let map_name = prompt.map_name;
        self.prepare_worldless_session(&map_name);
        self.live_without_world = false;
        self.demo_without_world = true;
        if let Some(playback) = self.game_session.as_mut() {
            let _ = playback
                .player_presenter
                .set_physics_map_mesh(&self.map_physics_collision);
        }
        self.console_status = format!("DEMO PLAYBACK WITHOUT MAP: {map_name}");
        self.push_console_line(format!(
            "^3Continuing demo without BSP geometry:^7 {}",
            prompt.reason
        ));
        self.push_console_line("^3Recorded snapshots, players, camera and FX continue; world geometry and map-dependent presentation may be missing.".to_owned());
        self.start_demo_after_map_load(&map_name);
        self.publish_snapshot();
        self.publish_ui();
    }

    pub(in crate::app) fn start_demo_after_map_load(&mut self, loaded_map: &str) {
        if self
            .game_session
            .as_ref()
            .is_some_and(|session| session.live)
        {
            self.prime_live_session(loaded_map);
            return;
        }
        let should_start = self.game_session.as_ref().is_some_and(|playback| {
            let loaded_qpath = loaded_map
                .strip_suffix(".bsp")
                .or_else(|| loaded_map.strip_suffix(".map"))
                .unwrap_or(loaded_map);
            playback.phase == SessionPhase::WaitingForMap
                && playback
                    .map_name
                    .as_deref()
                    .is_some_and(|map| map.eq_ignore_ascii_case(loaded_qpath))
        });
        if !should_start {
            return;
        }

        if !self.preload_session_combat() { return; }
        let playback = self.game_session.as_mut().expect("checked above");
        if let Some(indexing) = playback.pending_demo_index.take() {
            playback.demo_index = indexing.join().unwrap_or_else(|_| {
                eprintln!("DEMO INDEX WARNING: the indexer panicked");
                None
            });
        }
        // Read after the wait: this starts the demo clock.
        let now = Instant::now();
        let launch_seek_ms = self.demo_launch_seek_ms.take();
        let result = {
            let playback = self.game_session.as_mut().expect("checked above");
            match playback.begin_after_map_load(now) {
                Ok(mut sample) => {
                    let seek_error = if let Some(elapsed_ms) = launch_seek_ms {
                        match playback.seek_demo(now, elapsed_ms) {
                            Ok(seek_sample) => {
                                sample = seek_sample;
                                None
                            }
                            Err(error) => Some(error),
                        }
                    } else {
                        None
                    };
                    if let Some(error) = seek_error {
                        Err(error)
                    } else {
                        Ok((sample, playback.qpath.clone(), playback.source.clone()))
                    }
                }
                Err(error) => Err(error),
            }
        };
        match result {
            Ok((sample, qpath, source)) => {
                // Demo playback is authoritative. Do not run the local movement
                // simulator on top of the recorded playerstate.
                self.local_server = None;
                self.demo_scrub_dragging = false;
                self.demo_speed_dragging = false;
                self.demo_speed_last_click = None;
                self.demo_scrub_fraction = None;
                self.demo_scrub_resume_rate = 1.0;
                self.demo_scrub_last_seek = None;
                self.demo_scrub_last_applied_fraction = None;
                self.demo_view_mode = DemoViewMode::Authoritative;
                self.demo_free_follow_anchor = None;
                self.demo_player_list_scroll = 0;
                self.demo_view_outside_authoritative = false;
                self.demo_free_speed_index = DEMO_FREE_SPEED_DEFAULT_INDEX;
                self.demo_walk_pressed_at = None;
                self.demo_walk_used = false;
                self.demo_previous_held.clear();
                if let Some(elapsed_ms) = launch_seek_ms {
                    self.restore_demo_transients(elapsed_ms, now);
                }
                self.apply_demo_camera(sample);
                // This runs from the WorldUploaded handler, which clears the
                // loading-information screen with its own publish_ui() right
                // after returning here. Without publishing the corrected demo
                // camera now, the render thread keeps drawing from whatever
                // stale camera was live before the map load (e.g. the frontend
                // menu flythrough) until the next regular per-tick snapshot -
                // uncovered by the just-cleared loading screen, that stale view
                // is usually outside the map and exposes the fog clear color.
                self.publish_snapshot();
                self.sync_demo_camera_capture();
                self.previous_tick = now;
                self.console_status = format!(
                    "DEMO PLAYING: {qpath} serverTime={} source={source}",
                    sample.server_time
                );
                self.push_console_line(format!("^2{}", self.console_status));
                println!("{}", self.console_status);
            }
            Err(error) => {
                self.console_status = error;
                self.push_console_line(format!("^1{}", self.console_status));
                eprintln!("{}", self.console_status);
                self.game_session = None;
                self.clear_demo_console_history();
                self.clear_session_chatbox();
            }
        }
    }

    /// `cg_specCamDebug N`: arm a log of the next N rendered spectator-follow
    /// frames (see `log_spectator_camera_debug`). 0 disarms.
    pub(in crate::app) fn arm_spectator_camera_debug(&mut self, frames: u32) {
        SPEC_CAM_DEBUG_FRAMES.store(frames, std::sync::atomic::Ordering::Relaxed);
        SPEC_CAM_LAST.lock().unwrap_or_else(|p| p.into_inner()).take();
        if frames > 0 {
            println!(
                "SPECCAM columns: frame wall_ms wall_dt pres_ms pres_dt damp_clock damp_dt                  snapCur snapNext cmdCur cmdNext remoteMode camMode teleport client |                  rawOrigin presOrigin rawAngles presAngles | idealTarget dampedTarget                  idealLoc dampedLoc | finalOrigin finalAngles (stage order: first jump names the stage)"
            );
        }
    }

    /// One line per rendered spectator-follow frame while armed, to stdout
    /// (latest.log). Stage order: raw snapshot -> presented (interpolated and
    /// smoothed) -> ideal -> damped -> final camera.
    fn log_spectator_camera_debug(&self, sample: &DemoCameraSample, view: &ThirdPersonViewOutput) {
        use std::sync::atomic::Ordering;
        if !sample.following || SPEC_CAM_DEBUG_FRAMES.load(Ordering::Relaxed) == 0 {
            return;
        }
        let Some(session) = self.game_session.as_ref().filter(|session| session.live) else { return };
        let Ok(_) = SPEC_CAM_DEBUG_FRAMES.fetch_update(
            Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(1)) else { return };
        let now = Instant::now();
        let mut last = SPEC_CAM_LAST.lock().unwrap_or_else(|p| p.into_inner());
        let epoch = last.map_or(now, |last| last.epoch);
        let (wall_dt, pres_dt, damp_dt, frame) = last.map_or((0.0, 0.0, 0.0, 0), |last| (
            now.saturating_duration_since(last.wall).as_secs_f64() * 1000.0,
            sample.presentation_time_ms - last.presentation_ms,
            sample.damp_time_ms - last.damp_ms,
            last.frame + 1,
        ));
        *last = Some(SpecCamLast {
            epoch, wall: now, frame,
            presentation_ms: sample.presentation_time_ms, damp_ms: sample.damp_time_ms,
        });
        let (ideal_target, damped_target, ideal_loc, damped_loc, _) =
            self.third_person_camera.debug_snapshot();
        let current = session.current_snapshot.as_ref();
        let next = session.next_snapshot.as_ref();
        let raw = |base: &str| current
            .and_then(|snapshot| snapshot.player_state.field_vec3(base)).unwrap_or([f32::NAN; 3]);
        let presented = |base: &str| session.presented_player_state()
            .and_then(|ps| ps.field_vec3(base)).unwrap_or([f32::NAN; 3]);
        let command = |snapshot: Option<&ProtocolSnapshot>| snapshot
            .and_then(|snapshot| snapshot.player_state.field_i32("commandTime")).unwrap_or(-1);
        let time = |snapshot: Option<&ProtocolSnapshot>| snapshot.map_or(-1, |snapshot| snapshot.server_time);
        let v3 = |v: [f32; 3]| format!("{:.3} {:.3} {:.3}", v[0], v[1], v[2]);
        println!(
            "SPECCAM {frame} {:.3} {wall_dt:.3} {:.3} {pres_dt:.3} {:.3} {damp_dt:.3} {} {} {} {} {} {} {} {} | {} {} {} {} | {} {} {} {} | {} {}",
            now.saturating_duration_since(epoch).as_secs_f64() * 1000.0,
            sample.presentation_time_ms,
            sample.damp_time_ms,
            time(current), time(next), command(current), command(next),
            crate::cgame::remote_smoothing::mode(),
            self.spectator_camera.mode as i32,
            u8::from(sample.teleported),
            sample.client_num,
            v3(raw("origin")), v3(presented("origin")),
            v3(raw("viewangles")), v3(presented("viewangles")),
            v3(ideal_target), v3(damped_target), v3(ideal_loc), v3(damped_loc),
            v3(view.origin), v3(view.angles),
        );
    }

    pub(in crate::app) fn apply_demo_camera(&mut self, mut sample: DemoCameraSample) {
        // Vertical PM_AdjustAngleForWallRunUp repeatedly locks player yaw to BSP
        // plane normals. Suppress camera-only yaw spikes in live play and demos.
        sample.view_angles[1] = self.game_session.as_ref()
            .filter(|session| !session.live)
            .and_then(|session| session.demo_index.as_ref())
            .and_then(|index| index.wallrun_camera_yaw(
                sample.presentation_time_ms, sample.policy.legs_anim, sample.client_num,
                self.wallrun_camera_mode,
            ))
            .unwrap_or_else(|| self.wallrun_camera_yaw.apply(
                sample.view_angles[1], sample.policy.legs_anim, sample.client_num,
                sample.presentation_time_ms, sample.teleported, self.wallrun_camera_mode,
            ));
        self.enforce_server_third_person_angle(sample.velocity);
        self.render_view_latch = ViewLatchMode::Disabled;
        self.camera.clear_first_person_bob();
        let live_follow = sample.following
            && self
                .game_session
                .as_ref()
                .is_some_and(|session| session.live);
        let demo_follow = self
            .game_session
            .as_ref()
            .is_some_and(|session| !session.live)
            && self.demo_view_mode != DemoViewMode::Free;
        let spectator_view = live_follow || demo_follow;
        if sample.teleported && spectator_view {
            self.spectator_camera_state.reset();
            self.third_person_camera.reset();
        }
        self.update_falling_death(&sample);
        let spectator_mode = spectator_view.then_some(self.spectator_camera.mode);
        let render_third_person = match spectator_mode {
            Some(mode) => rendering_spectator_third_person(
                mode, self.fpls_mode != 0, sample.policy.weapon,
            ),
            None => {
                let (settings, first_person_held) = self.view_rule();
                rendering_third_person(settings, first_person_held, sample.policy)
            }
        };
        // Presentation-only fishing camera. Use the real sample for all aim,
        // movement, hand attachments and network state; only camera angles
        // and chase parameters are overridden. Reset damping at transitions.
        let (fishing_view,reset_fishing_camera)=self.fishing.camera_params(
            &sample,render_third_person&&!spectator_view&&sample.policy.health>0
                &&sample.policy.pm_type==0&&sample.policy.vehicle_num==0&&sample.policy.zoom_mode==0&&sample.policy.falling_to_death==0
                &&self.game_session.as_ref().is_some_and(|s|s.local||s.live),
            self.third_person,
        );
        if reset_fishing_camera{self.third_person_camera.reset();}
        // CG_DrawStats -> CG_DrawVehicleHud inputs for this frame (cg.time).
        // CG_DrawActiveFrame: trap->SetUserCmdValue(..., bUseFighterPitch)
        // selects m_pitchVeh for a fighter under bg_fighterAltControl.
        self.fighter_pitch_controls = sample.policy.vehicle_num != 0
            && self.game_session.as_ref().is_some_and(|session| session.fighter_alt_control()
                && session.ridden_fighter(sample.policy.vehicle_num).is_some());
        // CG_CalcViewValues: BG_UnrestrainedPitchRoll renders from the vehicle's
        // viewangles through CG_OffsetFighterView, in first and third person.
        let fighter = self.game_session.as_ref().and_then(|session| session.fighter_view(&sample))
            .filter(|_| spectator_mode != Some(SpectatorCameraMode::Orbit));
        if let Some(fighter) = fighter {
            let mut settings = self.third_person;
            if fighter.camera.override_enabled {
                // "override the horizontal offset with what the vehicle wants it to be"
                settings.horz_offset = fighter.camera.horz_offset;
                settings.vert_offset = fighter.camera.vert_offset;
                settings.pitch_offset = fighter.camera.pitch_offset;
                settings.range = fighter.camera.range;
            }
            let mut trace_world = camera_trace_world(self.map_collision.as_mut(),
                self.game_session.as_ref(), &self.predictor, sample.client_num, sample.teleported);
            let view = match trace_world.as_mut() {
                Some(world) => offset_fighter_view(world, settings, sample.native_origin, fighter.angles, sample.client_num),
                None => offset_fighter_view(&mut WorldlessCameraTrace, settings, sample.native_origin, fighter.angles, sample.client_num),
            };
            self.camera.position = glam::Vec3::from_array(scene::render_position(view.origin));
            self.camera.yaw = view.angles[1].to_radians();
            self.camera.pitch = -view.angles[0].to_radians();
            self.camera.roll = view.angles[2].to_radians();
            self.apply_falling_death_camera(&sample);
            self.update_vehicle_hud(sample.server_time);
            return;
        }
        let latch_input_available = sample.policy.health > 0
            && sample.policy.vehicle_num == 0
            && spectator_mode.is_none()
            // The render-only late latch must not reapply the raw wallrun
            // angle over the stabilized view immediately before drawing.
            && !(self.wallrun_camera_mode != 0
                && super::super::wallrun_camera::is_wall_running(sample.policy.legs_anim))
            && self.subframe_input_view_rotation().is_some();
        if render_third_person {
            let mut third_person = self.third_person_for_strafehelper();
            let mut camera_angles = sample.view_angles;
            if let Some(mode) = spectator_mode {
                third_person.enabled = true;
                match mode {
                    SpectatorCameraMode::FirstPerson | SpectatorCameraMode::ThirdPerson => {
                        third_person.angle = if self.spectator_camera.motion_direction {
                            // TaystJK cg_thirdPersonAngle -1 semantics: use
                            // the followed player's presented velocity directly.
                            -1.0
                        } else {
                            0.0
                        };
                    }
                    SpectatorCameraMode::Orbit => {
                        third_person.angle = 0.0;
                        third_person.range = self.spectator_camera.orbit_range;
                        third_person.camera_damp = 1.0;
                        camera_angles =
                            self.spectator_camera_state.orbit_angles(sample.view_angles);
                    }
                }
            }
            if self.live_buttons.contains("+zoom") {
                // Keep zoom relative to the same baseline as first-person FOV.
                // TaystJK squares cg_thirdPersonRange here, which shifts the
                // chase camera even when cg_fov == cg_zoomFov. Using cg_fov as
                // the reference preserves 1:1 framing for equal FOV settings.
                third_person.range = self.japro_zoom_third_person_range(third_person.range);
            }
            if sample.policy.vehicle_num != 0 {
                // OpenJK bypasses ordinary target/location damping while riding
                // a vehicle, then applies any cameraOverride authored by the
                // resolved ext_data/vehicles/*.veh definition.
                third_person.target_damp = 1.0;
                third_person.camera_damp = 1.0;
                if let Some(vehicle) = self.game_session.as_ref().and_then(|session| {
                    session.ridden_vehicle_definition(sample.policy.vehicle_num)
                }) {
                    let camera = vehicle.camera;
                    if camera.override_enabled {
                        third_person.range = camera.range;
                        third_person.horz_offset = camera.horz_offset;
                        if camera.pitch_dependent_vert_offset {
                            // Match OpenJK's AT-ST-style paired vertical +
                            // pitch hacks when this legacy vehicle flag is set.
                            let pitch = sample.view_angles[0];
                            third_person.pitch_offset = pitch * -0.75;
                            third_person.vert_offset = if pitch > 0.0 {
                                (130.0 - pitch * 10.0).max(-170.0)
                            } else if pitch < 0.0 {
                                (130.0 - pitch * 5.0).min(130.0)
                            } else {
                                30.0
                            };
                        } else {
                            third_person.pitch_offset = camera.pitch_offset;
                            third_person.vert_offset = camera.vert_offset;
                        }
                    } else if vehicle
                        .vehicle_type
                        .as_deref()
                        .is_some_and(|kind| kind.eq_ignore_ascii_case("VH_ANIMAL"))
                    {
                        // OpenJK puts animal riders at zero vertical offset
                        // when the vehicle does not author a cameraOverride.
                        third_person.vert_offset = 0.0;
                    }
                }
            }
            if let Some((settings,angles,_))=fishing_view {third_person=settings;camera_angles=angles;}
            // TaystJK CG_OffsetThirdPersonView: a player in a Rancor's grip is
            // watched from in front of it, 120 units back, whatever their own
            // view angles, health and cg_thirdPersonAngle/PitchOffset say. The
            // client-only orbit camera stays with the spectator.
            let held_yaw = self.game_session.as_ref()
                .filter(|_| spectator_mode != Some(SpectatorCameraMode::Orbit))
                .and_then(GameSession::held_by_rancor_yaw);
            if let Some(yaw) = held_yaw {
                camera_angles = [0.0, yaw + 180.0, 0.0];
                third_person.angle = 0.0;
                third_person.pitch_offset = 0.0;
                third_person.range = 120.0;
            }
            let mut trace_world = camera_trace_world(self.map_collision.as_mut(),
                self.game_session.as_ref(), &self.predictor, sample.client_num, sample.teleported);
            let mut view = offset_third_person_view_optional_world(
                trace_world.as_mut(),
                third_person,
                &mut self.third_person_camera,
                ThirdPersonViewInput {
                    // TaystJK CG_OffsetThirdPersonView freezes the target
                    // focus at gCGFallVector when the player starts falling.
                    // The post-view override below then aims at the moving
                    // player and places the eye at that same frozen origin.
                    origin: self.falling_death.map_or(sample.native_origin, |fall| fall.anchor),
                    view_angles: camera_angles,
                    velocity: sample.velocity,
                    view_height: sample.view_height,
                    // Orbit is spectator-owned. Do not let OpenJK's dead-camera
                    // yaw override replace the local orbit yaw when the followed
                    // player is dead (or a reconstructed demo POV reports 0 HP).
                    // The held camera likewise overrides the dead one.
                    health: if held_yaw.is_some()
                        || spectator_mode == Some(SpectatorCameraMode::Orbit)
                    {
                        sample.policy.health.max(1)
                    } else {
                        sample.policy.health
                    },
                    dead_yaw: sample.dead_yaw,
                    client_num: sample.client_num,
                    time: sample.damp_time_ms,
                    teleported: sample.teleported,
                },
            );
            if let Some((_,_,shoulder))=fishing_view {
                super::super::fishing::fishing_shoulder_view(trace_world.as_mut(),&mut view,shoulder,sample.client_num);
                self.fishing.aim_landing_view(&sample,&mut view);
            }
            self.log_spectator_camera_debug(&sample, &view);
            self.camera.position = glam::Vec3::from_array(scene::render_position(view.origin));
            self.camera.yaw = view.angles[1].to_radians();
            self.camera.pitch = -view.angles[0].to_radians();
            if latch_input_available && fishing_view.is_none() && held_yaw.is_none() {
                if let Some(latch) = view.late_latch {
                    self.render_view_latch = ViewLatchMode::ThirdPerson(latch);
                }
            }
            self.apply_falling_death_camera(&sample);
            self.update_vehicle_hud(sample.server_time);
            return;
        }
        self.camera.position = glam::Vec3::from_array(sample.eye_position);
        self.camera.yaw = sample.view_angles[1].to_radians();
        self.camera.pitch = -sample.view_angles[0].to_radians();
        // CG_OffsetFirstPersonView: bob and velocity tilt affect only the
        // presented camera, not the predicted viewangles or user commands.
        self.camera.apply_first_person_bob(self.view_bob, ViewBobInput {
            angles: sample.view_angles,
            velocity: sample.velocity,
            bob_cycle: sample.bob_cycle,
            pm_flags: sample.pm_flags,
            pm_type: sample.policy.pm_type,
            health: sample.policy.health,
        });
        // cg_fpls 1 and 2 overwrite vieworg with the head bolt: only the bob's angles stay.
        if self.game_session.as_ref().is_some_and(|session| session.fpls_view.is_some()) {
            self.camera.position = glam::Vec3::from_array(sample.eye_position);
        }
        // CG_OffsetFirstPersonView starts from cg.refdef.viewangles, so the
        // playerState roll (e.g. a speeder's lean via PM_SetPMViewAngle) stays.
        self.camera.roll += sample.view_angles[2].to_radians();
        if latch_input_available {
            self.render_view_latch = ViewLatchMode::Direct;
        }
        self.apply_falling_death_camera(&sample);
        self.update_vehicle_hud(sample.server_time);
    }

    pub(in crate::app) fn apply_demo_fake_camera(
        &mut self,
        sample: DemoCameraSample,
        mut fake: DemoFakeView,
    ) {
        self.reset_falling_death();
        fake.view_angles[1] = self.wallrun_camera_yaw.apply(
            fake.view_angles[1], fake.legs_anim, fake.client_num,
            sample.presentation_time_ms, sample.teleported, self.wallrun_camera_mode,
        );
        self.render_view_latch = ViewLatchMode::Disabled;
        self.camera.clear_first_person_bob();
        let render_third_person = rendering_spectator_third_person(
            self.spectator_camera.mode, self.fpls_mode != 0, fake.weapon,
        );
        if !render_third_person {
            self.camera.position = glam::Vec3::from_array(fake.eye_position);
            self.camera.yaw = fake.view_angles[1].to_radians();
            self.camera.pitch = -fake.view_angles[0].to_radians();
        } else {
            let mut third_person = self.third_person_for_strafehelper();
            third_person.enabled = true;
            let mut camera_angles = fake.view_angles;
            match self.spectator_camera.mode {
                SpectatorCameraMode::FirstPerson | SpectatorCameraMode::ThirdPerson => {
                    third_person.angle = if self.spectator_camera.motion_direction {
                        -1.0
                    } else {
                        0.0
                    };
                }
                SpectatorCameraMode::Orbit => {
                    third_person.angle = 0.0;
                    third_person.range = self.spectator_camera.orbit_range;
                    third_person.camera_damp = 1.0;
                    camera_angles = self.spectator_camera_state.orbit_angles(fake.view_angles);
                }
            }
            if self.live_buttons.contains("+zoom") {
                third_person.range = self.japro_zoom_third_person_range(third_person.range);
            }
            let mut trace_world = camera_trace_world(self.map_collision.as_mut(),
                self.game_session.as_ref(), &self.predictor, fake.client_num, sample.teleported);
            let view = offset_third_person_view_optional_world(
                trace_world.as_mut(),
                third_person,
                &mut self.third_person_camera,
                ThirdPersonViewInput {
                    origin: fake.native_origin,
                    view_angles: camera_angles,
                    velocity: fake.velocity,
                    // Remote EntityState has no viewheight/dead_yaw.
                    // 26 is JKA's standing viewheight and matches the
                    // first-person approximation used by demo_fake_view.
                    view_height: 26,
                    // Same rule for reconstructed remote demo POVs: Orbit
                    // owns yaw even if remote health is unavailable/zero.
                    health: if self.spectator_camera.mode == SpectatorCameraMode::Orbit {
                        fake.health.max(1)
                    } else {
                        fake.health
                    },
                    dead_yaw: fake.view_angles[1],
                    client_num: fake.client_num,
                    time: sample.presentation_time_ms,
                    teleported: false,
                },
            );
            self.camera.position =
                glam::Vec3::from_array(scene::render_position(view.origin));
            self.camera.yaw = view.angles[1].to_radians();
            self.camera.pitch = -view.angles[0].to_radians();
        }
    }

    pub(in crate::app) fn demo_point_visible_from_authoritative(
        &self,
        sample: DemoCameraSample,
        target_render: [f32; 3],
    ) -> bool {
        let Some(visibility) = self.map_visibility.as_ref() else {
            return true;
        };
        let mut source = sample.native_origin;
        source[2] += sample.view_height as f32;
        let target = scene::jka_position(target_render);
        let Some(target_cluster) = visibility.cluster_at(target) else {
            return false;
        };
        if !visibility.visible(visibility.cluster_at(source), &[target_cluster]) {
            return false;
        }
        if let (Some(area), Some(mask)) = (
            visibility.area_at(target),
            self.game_session
                .as_ref()
                .and_then(GameSession::demo_area_mask),
        ) {
            if area < 256 && mask[area / 8] & (1 << (area % 8)) != 0 {
                return false;
            }
        }
        true
    }

    pub(in crate::app) fn update_demo_free_camera(&mut self, dt: Duration) {
        // +speed is reserved in demos as a temporary cursor/timeline modifier.
        // While held, suspend free-camera translation; mouse-look is suspended
        // too because sync_demo_camera_capture releases the cursor.
        if self.live_buttons.contains("+speed") {
            return;
        }
        let mut movement = glam::Vec3::ZERO;
        // Noclip/FPS semantics: forward/back follow the complete view vector,
        // including pitch. Strafing remains horizontal and perpendicular to yaw,
        // while +moveup/+movedown are explicit world-up/world-down controls.
        let forward = self.camera.forward();
        let (sin_yaw, cos_yaw) = self.camera.yaw.sin_cos();
        let right = glam::Vec3::new(sin_yaw, 0.0, cos_yaw);
        // movement_keys stores semantic +forward/+back/etc as canonical keys,
        // so rebinding movement still drives demo free spec correctly.
        if self.movement_keys.contains(&KeyCode::KeyW) {
            movement += forward;
        }
        if self.movement_keys.contains(&KeyCode::KeyS) {
            movement -= forward;
        }
        if self.movement_keys.contains(&KeyCode::KeyD) {
            movement += right;
        }
        if self.movement_keys.contains(&KeyCode::KeyA) {
            movement -= right;
        }
        if self.movement_keys.contains(&KeyCode::Space) {
            movement += glam::Vec3::Y;
        }
        if self.movement_keys.contains(&KeyCode::ControlLeft) {
            movement -= glam::Vec3::Y;
        }
        if movement.length_squared() > 0.0 {
            let base_speed =
                DEMO_FREE_SPEEDS[self.demo_free_speed_index.min(DEMO_FREE_SPEEDS.len() - 1)];
            // AltAttack (or an explicit Demo Previous override) boosts while
            // held. Releasing it immediately restores the selected base speed.
            let multiplier = if !self.demo_previous_held.is_empty()
                || (!self.bindings.demo_has_override("demo_previous")
                    && self.live_buttons.contains("+altattack")) {
                DEMO_FREE_ALTATTACK_MULTIPLIER
            } else {
                1.0
            };
            self.camera.position += movement.normalize() * base_speed * multiplier * dt.as_secs_f32();
        }
    }

    pub(in crate::app) fn adjust_demo_free_speed(&mut self, direction: i32) {
        if !self.demo_playback_active() || self.demo_view_mode != DemoViewMode::Free {
            return;
        }
        let last = DEMO_FREE_SPEEDS.len().saturating_sub(1) as i32;
        self.demo_free_speed_index =
            (self.demo_free_speed_index as i32 + direction).clamp(0, last) as usize;
        let speed = DEMO_FREE_SPEEDS[self.demo_free_speed_index];
        self.console_status = format!("DEMO FREE CAMERA SPEED: {speed:.0} U/S");
        self.publish_transient_ui();
    }

    pub(in crate::app) fn apply_demo_view(&mut self, sample: DemoCameraSample) -> (i32, Option<[f32; 3]>) {
        self.demo_view_outside_authoritative = false;
        match self.demo_view_mode {
            DemoViewMode::Authoritative => {
                self.apply_demo_camera(sample);
                (sample.client_num, sample.audio_head())
            }
            DemoViewMode::Follow(client) if client == sample.client_num => {
                self.demo_view_mode = DemoViewMode::Authoritative;
                self.apply_demo_camera(sample);
                (sample.client_num, sample.audio_head())
            }
            DemoViewMode::Follow(client) => {
                let fake = self
                    .game_session
                    .as_ref()
                    .and_then(|session| session.demo_fake_view(client));
                if let Some(fake) = fake.filter(|view| {
                    self.demo_point_visible_from_authoritative(sample, view.eye_position)
                }) {
                    self.apply_demo_fake_camera(sample, fake);
                    (fake.client_num, Some(scene::jka_position(fake.eye_position)))
                } else {
                    self.demo_view_mode = DemoViewMode::Authoritative;
                    self.sync_demo_camera_capture();
                    self.console_status =
                        "DEMO FOLLOW TARGET LEFT RECORDED VISIBILITY; RETURNED TO RECORDED POV"
                            .into();
                    self.apply_demo_camera(sample);
                    (sample.client_num, sample.audio_head())
                }
            }
            DemoViewMode::Free => {
                self.demo_view_outside_authoritative = !self
                    .demo_point_visible_from_authoritative(sample, self.camera.position.to_array());
                (sample.client_num, None)
            }
        }
    }

    pub(in crate::app) fn sync_demo_camera_capture(&mut self) {
        let view_mode = self.demo_view_mode;
        if let Some(session) = self.game_session.as_mut() {
            let before = session.client_game.presentation_client_num();
            session
                .client_game
                .set_presentation_viewer(if session.live || session.local {
                    PresentationViewer::Snapshot
                } else {
                    match view_mode {
                        DemoViewMode::Authoritative => PresentationViewer::Snapshot,
                        DemoViewMode::Follow(client) => PresentationViewer::Client(client),
                        DemoViewMode::Free => PresentationViewer::None,
                    }
                });
            if before != session.client_game.presentation_client_num() {
                // These are viewer-local transients. Never carry the recorder's
                // pickup/timer/reward/no-ammo state across a demo POV switch.
                session.pending_out_of_ammo.clear();
                session.pending_weapon_select.clear();
                session.item_pickup = None;
                session.timer_bar = None;
                session.reward_active = None;
                session.reward_queue.clear();
                session.force_flash_until = None;
            }
        }
        if !self.demo_playback_active() || self.overlay != OverlayMode::None {
            return;
        }
        // Camera input owns the mouse in every demo view. +speed is the one
        // temporary UI modifier: reveal/release the cursor while held so the
        // timeline can be clicked or scrubbed, then recapture on release.
        self.set_capture(!self.live_buttons.contains("+speed")
            && !self.demo_scrub_dragging && !self.demo_speed_dragging);
    }

    pub(in crate::app) fn reset_demo_view_authoritative(&mut self) {
        self.demo_view_mode = DemoViewMode::Authoritative;
        self.demo_free_follow_anchor = None;
        self.demo_view_outside_authoritative = false;
        self.spectator_camera_state.reset();
        self.third_person_camera.reset();
        self.sync_demo_camera_capture();
        self.publish_transient_ui();
    }

    pub(in crate::app) fn enter_demo_free_view(&mut self) {
        if !self.demo_playback_active() || self.demo_view_mode == DemoViewMode::Free {
            return;
        }
        // Remember the POV we detached from so attack/alt-attack in Free Spec
        // advance relative to that player instead of restarting at the recorder.
        self.demo_free_follow_anchor =
            self.game_session
                .as_ref()
                .and_then(|session| match self.demo_view_mode {
                    DemoViewMode::Follow(client) => Some(client),
                    DemoViewMode::Authoritative => session.demo_followed_client(),
                    DemoViewMode::Free => None,
                });
        // Detach from the exact currently rendered first/third/orbit camera.
        // Keeping camera.position/yaw/pitch untouched avoids a visual pop.
        self.demo_view_mode = DemoViewMode::Free;
        self.demo_view_outside_authoritative = false;
        self.spectator_camera_state.reset();
        self.third_person_camera.reset();
        self.sync_demo_camera_capture();
        let speed = DEMO_FREE_SPEEDS[self.demo_free_speed_index];
        self.console_status =
            format!("DEMO CAMERA: FREE Â· {speed:.0} U/S (MOVE BINDS, WEAPNEXT/WEAPPREV SPEED)");
        self.publish_transient_ui();
    }

    /// Jump to a directly selected, currently visible player. The same demo
    /// snapshot/PVS restriction as [ / ] follow applies: arbitrary connected
    /// clients are not necessarily reconstructable from a recorded demo.
    pub(in crate::app) fn follow_demo_client(&mut self, client: i32) {
        // A video export keeps the recorded view; a click to focus the
        // window (attack = next player) must not switch it.
        if self.demo_video_export.is_some() || self.demo_auto_export.is_some() {
            return;
        }
        let Some(session) = self.game_session.as_ref().filter(|session| !session.live) else {
            return;
        };
        let Some((_, name)) = session.demo_visible_players().into_iter()
            .find(|(candidate, _)| *candidate == client) else { return; };
        let Some(authoritative) = session.demo_followed_client() else { return; };
        self.demo_free_follow_anchor = Some(client);
        self.demo_view_outside_authoritative = false;
        self.spectator_camera_state.reset();
        self.third_person_camera.reset();
        if client == authoritative {
            self.demo_view_mode = DemoViewMode::Authoritative;
            self.console_status = format!("DEMO CAMERA: RECORDED POV ({name})");
        } else {
            self.demo_view_mode = DemoViewMode::Follow(client);
            self.console_status = format!("DEMO CAMERA: FAKE POV {name} (CLIENT {client})");
        }
        // POV cycling and direct player clicks keep the selected row in view.
        if let Some(window) = self.window.as_ref() {
            let size = window.inner_size();
            let players = self.game_session.as_ref().map_or_else(Vec::new,
                |s| s.demo_visible_players());
            let selected = players.iter().position(|(id, _)| *id == client).unwrap_or(0);
            if let Some(layout) = crate::ui::demo_timeline_layout(
                size.width, size.height, players.len(), self.demo_player_list_scroll, self.demo_player_list_open,
            ) {
                let visible = layout.player_rows.len();
                if selected < layout.player_start {
                    self.demo_player_list_scroll = selected;
                } else if visible > 0 && selected >= layout.player_start + visible {
                    self.demo_player_list_scroll = selected + 1 - visible;
                }
            }
        }
        self.sync_demo_camera_capture();
        self.publish_transient_ui();
    }

    pub(in crate::app) fn cycle_demo_follow(&mut self, direction: i32) {
        // A video export keeps the recorded view; a click to focus the
        // window (attack = next player) must not switch it.
        if self.demo_video_export.is_some() || self.demo_auto_export.is_some() {
            return;
        }
        let Some(session) = self.game_session.as_ref().filter(|session| !session.live) else {
            return;
        };
        let players = session.demo_visible_players();
        let Some(authoritative) = session.demo_followed_client() else {
            return;
        };
        if players.is_empty() {
            return;
        }
        let current = match self.demo_view_mode {
            DemoViewMode::Follow(client) => client,
            DemoViewMode::Free => self.demo_free_follow_anchor.unwrap_or(authoritative),
            DemoViewMode::Authoritative => authoritative,
        };
        let index = players
            .iter()
            .position(|(client, _)| *client == current)
            .unwrap_or(0) as i32;
        let next_index = (index + direction).rem_euclid(players.len() as i32) as usize;
        let next = players[next_index].0;
        self.follow_demo_client(next);
    }

    /// The current camera as a Ghoul2 LOD/cull view, for presenters that need
    /// screen-size LOD selection.
    pub(in crate::app) fn current_ghoul2_view(&self) -> Option<Ghoul2PresentationView> {
        // Only the pending panorama tick needs omnidirectional presentation.
        // Keep ordinary menu/gameplay LOD and culling unchanged otherwise.
        if self.pending_photo_capture.is_some_and(|options| options.panorama) {
            return None;
        }
        self.window.as_ref().map(|window| {
            let size = window.inner_size();
            let (width,height)=(size.width,size.height);
            let aspect = width.max(1) as f32 / height.max(1) as f32;
            Ghoul2PresentationView::new(
                self.camera.position.to_array(),
                self.camera.forward().to_array(),
                self.camera.fov_y_for_viewport(width, height),
                aspect,
                self.effective_distance_cull(),
            )
        })
    }

    pub(in crate::app) fn tick_demo_playback(
        &mut self,
        now: Instant,
        dt: Duration,
    ) -> Result<DemoAdvance, String> {
        let client_frame_started = Instant::now();
        // Free demo camera owns its own world-space position. Move it before
        // capturing the Ghoul2 presentation view so player frustum culling/LOD
        // and spectator outlines are prepared from the same camera that will be
        // rendered this frame, rather than from the previous free-camera frame.
        // cg_specHud 4 virtual free camera reuses the demo free camera as is.
        if self.demo_playback_active() && self.demo_view_mode == DemoViewMode::Free {
            self.update_demo_free_camera(dt);
        } else if self.spectator_broadcast.free_active() {
            // Live spectator free camera flies like PM_SPECTATOR (friction,
            // acceleration, +altattack turbo) and collides with the world.
            self.update_spectator_free_flight(dt);
        }
        // Player presentation happens inside GameSession::advance, before the
        // final camera is applied for this frame. Pass the current rendered view
        // shape/pose as a hint: advance() replaces its pose with the exact current
        // sample in first person, while third person retains this previous-frame
        // collision/orbit camera because that state lives here in App. Free demo
        // view has already advanced above, so its hint is exact for this frame.
        let mut ghoul2_view = self.current_ghoul2_view();
        if let Some(view) = &mut ghoul2_view {
            let [x, y, z] = view.jka_position();
            view.in_surface_water = self.video.ocean && self.applied_ocean
                && self.authored_oceans.iter().any(|o| {
                    x >= o.mins[0] && x <= o.maxs[0] && y >= o.mins[1] && y <= o.maxs[1]
                        && z >= o.mins[2] && z <= o.height
                });
        }
        let local_frame = self
            .local_server
            .as_ref()
            .map(|server| (server.presentation_time(), server.subframe_view_angles()));
        let demo_view_mode = self.demo_view_mode;
        let free_camera = self.spectator_broadcast.free_active();
        // The network-owned slot remains "us" even when snapshot presentation is
        // following another player. VGS needs both identities: presentation for
        // spatial/listener behavior, connection ownership for our own radio copy.
        let connection_client_num = self
            .net
            .as_ref()
            .and_then(|net| u16::try_from(net.session().client_num()).ok());
        let world_debug_allowed = self.world_visibility_debug_allowed();
        let studio_scene = self.studio_demo_scene_active();
        let weather_wind = self.effective_weather_wind();
        let open_sea_winds = self.open_sea_winds();
        let (view_settings, first_person_held) = self.view_rule();
        let (advance, sample, debug_lines) = {
            let playback = self
                .game_session
                .as_mut()
                .ok_or_else(|| "DEMO PLAYBACK STATE DISAPPEARED".to_owned())?;
            playback
                .client_game
                .set_presentation_viewer(if playback.live || playback.local {
                    PresentationViewer::Snapshot
                } else {
                    match demo_view_mode {
                        DemoViewMode::Authoritative => PresentationViewer::Snapshot,
                        DemoViewMode::Follow(client) => PresentationViewer::Client(client),
                        DemoViewMode::Free => PresentationViewer::None,
                    }
                });
            playback.app_camera_view = free_camera;
            let effective_spectator=self.spectator_camera.mode;
            playback.demo_spectator_camera_mode =
                if playback.live || self.demo_view_mode == DemoViewMode::Free {
                    None
                } else {Some(effective_spectator)};
            // A map without an authored portal must never pay the per-frame
            // model/animation cost for a first-person mirror-only body.
            // Cache the stage scan by immutable prepared-map identity.
            if let Some(map) = self.prepared_map_cache.as_ref().map(|cache| &cache.map) {
                let token = std::sync::Arc::as_ptr(map) as usize;
                if playback.portal_body_map_token != Some(token) {
                    playback.portal_body_map_has_authored = map.batches.iter()
                        .any(|batch| batch.planar_reflection);
                    playback.portal_body_map_token = Some(token);
                }
            } else {
                playback.portal_body_map_token = None;
                playback.portal_body_map_has_authored = false;
            }
            playback.portal_body_enabled = playback.portal_body_map_has_authored
                && self.video.reflection_quality.planar_slot_budget() > 0;
            playback.demo_hidden_view_client = if playback.live ||
                effective_spectator != SpectatorCameraMode::FirstPerson {
                None
            } else {
                match self.demo_view_mode {
                    DemoViewMode::Follow(client) => Some(client),
                    _ => None,
                }
            };
            playback
                .weapon_fx
                .set_modern_sabers(self.video.modern_sabers);
            playback.weapon_fx.set_saber_core_mode(self.video.saber_core_mode);
            playback
                .weapon_fx
                .set_saber_impact_fx(self.video.saber_impact_fx);
            playback.weapon_fx.set_saber_marks(self.video.saber_marks);
            // Collision ownership is map-scoped, not frame-scoped. Rebinding it here
            // used to clear WeaponFx's per-blade wall-contact history every frame,
            // so OpenJK-style saber marks could never connect oldPos -> newPos.
            // build_game_session/map-load paths already install the current world.
            playback.weapon_fx.set_saber_trail(self.saber_trail);
            playback.weapon_fx.set_fx_fps_settings(
                self.video.fx_fps, self.video.fx_fps_scope, self.video.fx_fps_game,
            );
            playback.weapon_fx.set_fx_physics(self.video.fx_physics);
            playback.weapon_fx.set_mark_count(self.video.mark_count as usize);
            playback.weapon_fx.set_fx_lod(
                self.video.fx_lod,
                self.video.fx_count_scale,
                self.video.fx_lod_scale,
            );
            playback.weapon_fx.set_fx_smoke_duration_scale(self.video.fx_smoke_duration_scale);
            playback
                .player_presenter
                .set_skinning_mode(self.video.ghoul2_skinning);
            playback
                .player_presenter
                .set_early_frustum_cull(self.video.ghoul2_early_cull);
            playback
                .entity_presenter
                .set_draw_map_models(!world_debug_allowed || self.video.draw_map_models);
            playback.entity_presenter.set_ao_fields_enabled(
                self.video.ao_fields && self.video.thermal_vision == 0,
            );
            playback.entity_presenter.set_entity_pvs_enabled(self.video.pvs_mode != crate::ui::PvsMode::Off);
            playback.entity_presenter.set_md3_geometry_cache(self.video.md3_geometry_cache);
            playback.entity_presenter.set_impostor_skip_lods(self.video.ocean_settings.reef.skip_lods >= 2);
            // The instanced billboard pass once the renderer has it ready; CPU quads otherwise and in Render Studio
            // (its frames do not carry the impostor list).
            playback.entity_presenter.set_static_impostor_pass(
                crate::renderer::static_impostors_ready() && !studio_scene);
            // Render Studio copies the plain surface list, so it needs the props in it.
            playback.entity_presenter.set_static_prop_buffer(self.video.static_md3_buffer && !studio_scene);
            playback.entity_presenter.set_md3_lod_settings(
                ghoul2_view, self.video.lod_scale, self.video.ghoul2_lod_bias,
                self.video.md3_auto_lod, self.video.md3_lod_debug,
            );
            playback
                .player_presenter
                .set_lod_bias(self.video.ghoul2_lod_bias);
            playback
                .player_presenter
                .set_ghoul2_anim_smooth(self.video.ghoul2_anim_smooth);
            playback
                .player_presenter
                .set_lod_scale(self.video.lod_scale);
            playback.player_presenter.set_hair_physics_mode(self.video.hair_physics);
            Self::apply_video_jiggle_config(&self.video, &mut playback.player_presenter);
            playback.player_presenter.set_cloth_config(ClothConfig {
                enabled: self.video.client_physics && self.video.cloth_physics,
                hz: self.video.client_physics_hz,
                max_substeps: self.video.client_physics_max_substeps,
                body_collision: self.video.cloth_body_collision,
                self_collision: self.video.cloth_self_collision,
                hair_self_collision: self.video.hair_self_collision,
                body_clearance: self.video.cloth_body_clearance,
                air_resistance: self.video.cloth_air_resistance,
                turn_response: self.video.cloth_turn_response,
                animation_influence: self.video.cloth_animation_influence,
                stiffness: self.video.cloth_stiffness,
                damping: self.video.cloth_damping,
                stiffening: self.video.cloth_stiffening,
                wind_velocity: [0.0; 3],
            });
            playback.player_presenter.set_cloth_gpu_solver(self.video.cloth_solver, self.video.cloth_unified);
            playback.player_presenter.set_cloth_wind(
                self.video
                    .cloth_wind
                    .then_some(weather_wind),
            );
            playback.player_presenter.set_ragdoll_config(RagdollConfig {
                physics_enabled: self.video.client_physics || self.video.breakables_enhanced,
                enabled: self.video.client_physics && self.video.ragdolls,
                hz: self.video.client_physics_hz,
                max_substeps: self.video.client_physics_max_substeps,
                ccd: self.video.client_physics_ccd,
                sleeping: self.video.client_physics_sleeping,
                debris_enabled: self.video.client_physics && self.video.physics_debris,
                breakables_enhanced: self.video.breakables_enhanced,
                max_debris: self.video.physics_debris_max.max(if self.video.breakables_enhanced { 768 } else { 0 }),
                debris_lifetime_seconds: self.video.physics_debris_lifetime,
                max_ragdolls: self.video.ragdoll_max,
                lifetime_seconds: self.video.ragdoll_lifetime,
                // cg_dismember controls presentation, not the optional Rapier world.
                dismemberment: self.video.dismemberment,
                dismember_style: self.video.dismember_style,
                max_detached_limbs: self.video.dismember_max,
                detached_limb_lifetime_seconds: self.video.dismember_lifetime,
                self_collision: self.video.ragdoll_self_collision,
                joint_model: self.video.ragdoll_joint_model,
                weapon_impulses: self.video.physics_weapon_impulses,
                explosion_impulses: self.video.physics_explosion_impulses,
                force_impulses: self.video.physics_force_impulses,
                debug: self.video.physics_debug_draw,
                stats: self.video.physics_stats,
            });
            if !playback.player_presenter.has_background_cpu() {
                // Dynamic saber cuts run their mesh work on the shared lane.
                playback.player_presenter.set_background_cpu(self.background_jobs.cpu_handle());
            }
            playback.player_presenter.set_ao_fields_enabled(
                self.video.ao_fields && self.video.thermal_vision == 0,
            );
            let rt_rigid_casters_enabled = self.video.dynamic_lights == DynamicLightsMode::RayTracedHardware
                || crate::renderer::surfel_ray_queries_requested(self.video.active_relighting_mode())
                || (crate::renderer::cached_world_gi_requested(self.video.sun_override,self.video.active_relighting_mode())
                    && crate::renderer::gi_source_enabled(crate::renderer::GI_DYNAMIC));
            let blob_shadow_settings = self.video.player_blob_shadow_settings();
            playback
                .weapon_fx
                .set_rt_lighting(rt_rigid_casters_enabled);
            if let Some(sound) = playback.sound_presenter.as_mut() {
                sound.set_connection_client_num(if playback.live && !playback.local {
                    connection_client_num
                } else {
                    None
                });
                sound.set_own_taunt_replaced(self.live_input.taunt_replaced());
            }
            // Body sliders are local profile settings, NOT camera/follow
            // settings. Recorded demo players and spectated clients must not
            // silently acquire the viewer's body deformation.
            playback.player_presenter.set_local_body_owner(if playback.local {
                Some(0)
            } else if playback.live {
                connection_client_num.map(usize::from)
            } else {
                None
            });
            playback
                .player_presenter
                .set_local_cosmetics(if playback.local {
                    self.network.cosmetics
                } else {
                    0
                });
            playback
                .player_presenter
                .set_sent_cosmetics(if playback.live && !playback.local {
                    self.network.cosmetics
                } else {
                    0
                });
            playback.player_presenter.set_local_global_cosmetics(
                &self.network.global_hat, &self.network.global_cape);
            playback.race_ghost_alpha = self.race_ghost_alpha;
            // Capture the same runtime cg_fov used to present the current scene;
            // cg_fovViewmodel is a separate authored horizontal 4:3 FOV.
            playback.view_weapon = self.view_weapon;
            playback.fishing_active = (playback.local || playback.live) && (self.fishing.active() || self.spearfishing.active());
            playback.fishing_grab = playback.fishing_active && self.fishing.grabbing();
            playback.fishing_wake=if playback.fishing_active && self.video.water_wake!=0 {
                self.fishing.surface_actor()
            }else{None};
            playback.player_presenter.set_fishing_portrait(playback.fishing_active && self.fishing.portrait_requested());
            playback.player_presenter.set_fishing_torso(self.spearfishing.torso().or_else(|| self.fishing.torso()));
            // The hands are needed to grab a fish, whatever cg_fpls says.
            playback.player_presenter.fpls_mode = if playback.fishing_grab { 1 } else { self.fpls_mode };
            playback.player_presenter.set_remote_fishing_owners(if playback.live {self.remote_fishing.mask()}else{0});
            let sling_owner=if playback.local {Some(0)} else if playback.live {connection_client_num.map(|n|n as u16)} else {None};
            playback.player_presenter.set_fish_sling(sling_owner.map(|n|(n,self.fishing.sling())),
                playback.live && self.remote_fishing.receives_trophies());
            if playback.fishing_active { playback.view_weapon.draw_gun = 0; }
            playback.view_weapon_world_fov = self.camera.cg_fov();
            playback.weapon_fx.set_gpu_staging(
                self.video.fx_particle_simulation && self.video.fx_geometry == FxGeometryMode::Gpu
            );
            // Offline exports require exact frame-time EFX and are captured
            // sequentially; interactive playback can reuse completed worker
            // snapshots at cg_fxFPS without waiting on every render frame.
            playback.weapon_fx.set_async_fx_enabled(self.demo_video_export.is_none());
            let (advance, sample) = if playback.local {
                let Some((server_time, angles)) = local_frame else {
                    return Err("LOCAL SESSION HAS NO SERVER AUTHORITY".into());
                };
                if let Some(server) = self.local_server.as_mut() {
                    server.set_foot_bolts(playback.player_presenter.viewer_foot_bolts());
                }
                // Solo step events are stamped with the tick the eye interpolates over.
                let local_command_msec = self
                    .local_server
                    .as_ref()
                    .map_or(8, crate::local_server::LocalServer::latest_command_msec);
                playback
                    .event_presenter
                    .view_kick_mut()
                    .set_step_lead_ms(local_command_msec);
                playback.advance_to(
                    server_time,
                    angles,
                    view_settings,
                    self.spectator_camera,
                    first_person_held,
                    self.cg_debug_events,
                    self.cg_event_workers,
                    ghoul2_view,
                    rt_rigid_casters_enabled,
                    blob_shadow_settings,
                )?
            } else if playback.live {
                let Some(net) = self.net.as_ref() else {
                    return Err("LIVE SESSION HAS NO CONNECTION".into());
                };
                let server_time = net.session().server_time();
                // CG_GetVehicleCamPos: the previous frame's cg.refdef.vieworg.
                let vehicle_cam_pos = scene::jka_position(self.camera.position.to_array());
                let predictor = &mut self.predictor;
                predictor.set_saber_movement(
                    playback.predicted_saber_movement(net.session().client_num()),
                );
                predictor.set_foot_bolts(playback.player_presenter.viewer_foot_bolts());
                predictor.set_vehicle_driver_bolt(playback.player_presenter.viewer_vehicle_driver_bolt());
                predictor.set_vehicle_cam_pos(vehicle_cam_pos);
                let movement = self.map_movement.as_ref();
                let world = &mut self.map_collision;
                let settings = &self.network;
                let simulated_projectiles = self.simulated_projectiles;
                let session = net.session();
                let jk2 = session.jk2_version().is_some();
                let base_path = &self.base;
                let game = self.game.as_deref();
                let provisional = self.live_provisional;
                let entity_graph = self.entity_graph.as_deref();
                let mut predict = |snap: &ProtocolSnapshot,
                                   next: Option<&ProtocolSnapshot>,
                                   entities: &[PresentedEntity],
                                   duel_states: [crate::cgame::PrivateDuelState; 2],
                                   configstrings: &std::collections::BTreeMap<u16, Vec<u8>>| {
                    if jk2 {
                        let Some(world) = world.as_mut() else { return Ok(None) };
                        let native = predictor.jk2.get_or_insert_with(Default::default);
                        let result = native.predict(session, snap, next, server_time, world,
                            entities, settings, provisional, || {
                                let mut assets = jka_assets::pk3::AssetSearchPath::open_game(base_path, game)
                                    .map_err(|e| e.to_string())?;
                                assets.read("models/players/_humanoid/animation.cfg", 39998)
                                    .map_err(|e| e.to_string())?
                                    .map(|asset| asset.bytes)
                                    .ok_or_else(|| "JK2 animation.cfg missing".to_owned())
                            });
                        predictor.misses.extend(native.messages.drain(..));
                        return match result {
                            Ok(frame) => {
                                predictor.clear_failure();
                                Ok(frame.map(|frame| LivePredictionFrame {
                                    display: frame.display,
                                    committed: frame.committed,
                                    previous_committed: frame.previous,
                                    error: [0.0; 3],
                                    command_angles: frame.angles,
                                    view_forced: false,
                                    hidden_entities: frame.hidden,
                                    vehicle: None,
                                    vehicle_events: Vec::new(),
                                }))
                            }
                            Err(error) => {
                                predictor.report_failure(&error);
                                Ok(None)
                            }
                        };
                    }
                    let (Some(movement), Some(world)) = (movement, world.as_mut()) else {
                        return Ok(None);
                    };
                    let input = crate::net::PredictionInput {
                        session,
                        configstrings,
                        snap,
                        next,
                        time: server_time,
                        movement,
                        world,
                        entities,
                        settings,
                        simulated_projectiles,
                        provisional,
                        entity_graph,
                        duel_states,
                    };
                    let previous_committed = predictor
                        .committed()
                        .cloned()
                        .unwrap_or_else(|| snap.player_state.clone());
                    if let Err(error) = predictor.predict(input) {
                        predictor.report_failure(&error);
                        return Ok(None);
                    }
                    predictor.clear_failure();
                    let error = predictor.view_error(server_time, settings.error_decay);
                    let Some(display) = predictor.predicted().cloned() else {
                        return Ok(None);
                    };
                    let committed = predictor.committed().cloned().unwrap_or_else(|| snap.player_state.clone());
                    Ok(Some(LivePredictionFrame {
                        display,
                        committed,
                        previous_committed,
                        error,
                        command_angles: predictor.predicted_command_angles(),
                        view_forced: predictor.view_forced(),
                        hidden_entities: Vec::new(),
                        vehicle: predictor.predicted_vehicle().cloned(),
                        vehicle_events: predictor.take_vehicle_events(),
                    }))
                };
                playback.advance_to_with_prediction(
                    server_time,
                    f64::from(server_time),
                    view_settings,
                    self.spectator_camera,
                    first_person_held,
                    self.cg_debug_events,
                    self.cg_event_workers,
                    ghoul2_view,
                    rt_rigid_casters_enabled,
                    blob_shadow_settings,
                    settings.no_predict,
                    Some(&mut predict),
                    Some(crate::app::PlayerPresentationInput::Remote {
                        angles: self.live_input.view_angles,
                        no_predict: settings.no_predict || jk2,
                    }),
                )?
            } else {
                playback.advance(
                    now,
                    view_settings,
                    self.spectator_camera,
                    first_person_held,
                    self.cg_debug_events,
                    self.cg_event_workers,
                    ghoul2_view,
                    rt_rigid_casters_enabled,
                    blob_shadow_settings,
                )?
            };
            (advance, sample, playback.take_event_debug_lines())
        };
        for line in debug_lines {
            self.push_console_line(line);
        }
        // Reliable server commands/configstring updates were executed by the
        // CGame advance above. Apply renderer shader redirects once at this
        // frame boundary before building the rest of presentation.
        self.process_server_shader_remaps();
        self.process_server_world_effects();
        let (listener_entity, audio_head) = if self
            .game_session
            .as_ref()
            .is_some_and(|session| session.live)
        {
            // The virtual free camera owns the view exactly like demo free
            // camera: no snapshot/prediction sample ever touches it.
            if !self.spectator_broadcast.free_active() {
                self.apply_demo_camera(sample);
            }
            (sample.client_num, sample.audio_head())
        } else {
            self.apply_demo_view(sample)
        };
        // Cinematic strafehelper keeps the exact TaystJK angle/colour decisions,
        // but submits them through the world FX path. Compute before borrowing
        // game_session mutably so current_movement_hud_state can read whichever
        // predicted/followed player is actually driving the HUD this frame.
        let cinematic_strafe_rays = if self.strafe_helper.flags & ui::SHELPER_CINEMATIC != 0
            && !self.video.skip_ui
            && self.loading.is_none()
            && matches!(
                self.overlay,
                OverlayMode::None
                    | OverlayMode::Chat
                    | OverlayMode::Vgs
                    | OverlayMode::HudEdit
                    | OverlayMode::CameraEdit
                    | OverlayMode::MapEdit
            ) {
            let hud = self.current_movement_hud_state();
            crate::strafehelper::strafe_world_rays(&self.strafe_helper, &hud, self.video.fps_cap)
        } else {
            Vec::new()
        };
        // RESTRICT_STRAFETRAIL gates live player traces only. Keep loaded
        // trail files, ghost routes, and race logging independent of the bit.
        self.strafe_trails.set_live_restricted(
            self.server_restrictions()
                .contains(crate::app::restrictions::STRAFE_TRAILS),
        );
        // Use the final camera (including third-person orbit/free/fake follow) for spatial audio.
        if let Some(playback) = &mut self.game_session {
            // FX sprites/lines face the final render view.
            let mut view = crate::fx::draw::FxView::from_camera(&self.camera);
            view.seconds = sample.presentation_time_ms as f32 * 0.001;
            let jk2 = self.live_input.is_jk2() || self.fs_roots.active_jk2.is_some();
            view.set_overbright(self.video.effective_overbright_bits(jk2), jk2, self.video.hdr);
            playback.weapon_fx.set_view(view.origin, view.axis[1]);
            if let Some(window) = self.window.as_ref() {
                let size = window.inner_size();
                let (viewport_width, viewport_height) = (size.width.max(1), size.height.max(1));
                let fov_y = self
                    .camera
                    .fov_y_for_viewport(viewport_width, viewport_height);
                playback.weapon_fx.set_lod_view(
                    view.origin,
                    viewport_height as f32 / (2.0 * (fov_y * 0.5).tan()).max(1e-3),
                );
            }
            let flare = if self.video.saber_flares && crate::fx::render_enabled() {
                let (viewport_width, viewport_height) = self
                    .window
                    .as_ref()
                    .map(|window| {
                        let size = window.inner_size();
                        (size.width.max(1), size.height.max(1))
                    })
                    .unwrap_or((640, 480));
                let flare_fov_y = self
                    .camera
                    .fov_y_for_viewport(viewport_width, viewport_height);
                let flare_fov_x = 2.0
                    * ((flare_fov_y * 0.5).tan() * viewport_width as f32 / viewport_height as f32)
                        .atan();
                playback.weapon_fx.saber_clash_flare(
                    &view,
                    flare_fov_x.to_degrees(),
                    flare_fov_y.to_degrees(),
                )
            } else {
                None
            };
            // jaPRO strafe trails are presentation-only. Loaded CFGs are spatially
            // culled here and then use the normal FxDraw::Line batching path. Live
            // player sampling and race logging are likewise client-side only.
            let trail_time = playback
                .current_snapshot
                .as_ref()
                .map_or(0, |snapshot| snapshot.server_time);
            for entity in &playback.presented_entities {
                if entity.entity_type == ET_PLAYER {
                    self.strafe_trails.sample_player(
                        usize::from(entity.number),
                        entity.origin,
                        trail_time,
                    );
                }
            }
            if let Some(snapshot) = playback.current_snapshot.as_ref() {
                let ps = &snapshot.player_state;
                let own_client = ps.field_i32("clientNum").unwrap_or(sample.client_num);
                if let (Ok(client), Some(origin)) =
                    (usize::try_from(own_client), playerstate_vec3(ps, "origin"))
                {
                    self.strafe_trails.sample_player(client, origin, trail_time);
                    let race_active = playback.client_game.is_japro()
                        && ps.stats[crate::japro_cg::STAT_RACEMODE] != 0
                        && ps.field_i32("duelTime").unwrap_or(0) != 0;
                    self.strafe_trails
                        .log_point_if_active(origin, trail_time, race_active);
                }
            }
            let (trail_viewport_width, trail_viewport_height) = self
                .window
                .as_ref()
                .map(|window| {
                    let size = window.inner_size();
                    (size.width.max(1), size.height.max(1))
                })
                .unwrap_or((640, 480));
            let trail_fov_y = self
                .camera
                .fov_y_for_viewport(trail_viewport_width, trail_viewport_height);
            let trail_tan_half_y = (trail_fov_y * 0.5).tan().max(1e-3);
            let trail_tan_half_x =
                trail_tan_half_y * trail_viewport_width as f32 / trail_viewport_height as f32;
            let trail_view = crate::strafe_trail::TrailView {
                origin: view.origin,
                forward: view.axis[0],
                left: view.axis[1],
                up: view.axis[2],
                tan_half_fov_x: trail_tan_half_x,
                tan_half_fov_y: trail_tan_half_y,
                focal_length_pixels: trail_viewport_height as f32 / (2.0 * trail_tan_half_y),
            };
            let trail_first = playback.fx_draws.len();
            if crate::fx::render_enabled() {
                self.strafe_trails
                    .append_draws(trail_view, trail_time, playback.fx_draws.local_mut());
            }
            playback.client_perf.fx_trail_draws =
                (playback.fx_draws.len() - trail_first).min(u32::MAX as usize) as u32;

            // Two same-hue additive ribbons produce a soft coloured glow with a
            // brighter coloured centre. Deliberately do not submit RGBcore1 (or
            // any white line): Cinematic is saber-ish glow, not a saber blade.
            // RGBglow1 is jaPRO's tintable glow asset and EntityPresenter already
            // synthesizes it from stock JKA saber art when the jaPRO texture is
            // unavailable.
            for ray in cinematic_strafe_rays.iter().filter(|_| crate::fx::render_enabled()) {
                let alpha = ray.color[3].clamp(0.0, 1.0);
                let rgba = |gain: f32| {
                    let channel = |value: f32| {
                        (value.clamp(0.0, 1.0) * alpha * gain * 255.0)
                            .round()
                            .clamp(0.0, 255.0) as u8
                    };
                    [
                        channel(ray.color[0]),
                        channel(ray.color[1]),
                        channel(ray.color[2]),
                        255,
                    ]
                };
                playback.fx_draws.push(crate::fx::system::FxDraw::Line {
                    start: ray.start,
                    end: ray.end,
                    width: ray.width * 2.75,
                    rgba: rgba(0.30),
                    shader: "gfx/effects/sabers/RGBglow1".into(),
                });
                playback.fx_draws.push(crate::fx::system::FxDraw::Line {
                    start: ray.start,
                    end: ray.end,
                    width: ray.width,
                    rgba: rgba(0.90),
                    shader: "gfx/effects/sabers/RGBglow1".into(),
                });
            }
            let ghost_trail_first = playback.fx_draws.len();
            if self.race_ghost_trail && crate::fx::render_enabled() {
                for ghost in &mut playback.race_ghosts {
                    self.strafe_trails.append_prebuilt_draws(
                        &mut ghost.track.strafe_trail,
                        trail_view,
                        playback.fx_draws.local_mut(),
                    );
                }
            }
            playback.client_perf.fx_ghost_trail_draws =
                (playback.fx_draws.len() - ghost_trail_first).min(u32::MAX as usize) as u32;

            // Vanilla/TaystJK water wake: collision sampling is rate-limited
            // per player, while the rendered quad follows interpolation at full FPS.
            // Godot-promoted surfaces are excluded so mode 2 never double-draws.
            if self.video.water_wake == 2 || (self.video.water_wake == 1 && crate::fx::render_enabled()) {
                playback.water_wake.append_draws(
                    self.video.water_wake,
                    sample.presentation_time_ms as i32,
                    &playback.ocean_actors,
                    self.map_collision.as_mut(),
                    if self.video.ocean && self.applied_ocean {
                        &self.promoted_oceans
                    } else { &[] },
                    if self.video.ocean && self.applied_ocean {
                        &self.authored_oceans
                    } else { &[] },
                    playback.fx_draws.local_mut(),
                );
            } else { playback.water_wake.clear(); }
            playback.client_perf.fx_draws =
                u32::try_from(playback.fx_draws.len()).unwrap_or(u32::MAX);
            playback.client_perf.fx_sprites = 0;
            playback.client_perf.fx_oriented_quads = 0;
            playback.client_perf.fx_lines = 0;
            playback.client_perf.fx_quads = 0;
            playback.client_perf.fx_meshes = 0;
            playback.client_perf.fx_cylinders = 0;
            for draw in &playback.fx_draws {
                match draw {
                    crate::fx::system::FxDraw::Sprite { .. }
                    | crate::fx::system::FxDraw::Billboard { .. }
                    | crate::fx::system::FxDraw::SaberGlow { .. } => {
                        playback.client_perf.fx_sprites += 1
                    }
                    crate::fx::system::FxDraw::OrientedQuad { .. } => {
                        playback.client_perf.fx_oriented_quads += 1
                    }
                    crate::fx::system::FxDraw::Line { .. }
                    | crate::fx::system::FxDraw::Lightning { .. }
                    | crate::fx::system::FxDraw::SaberBeam { .. }
                    | crate::fx::system::FxDraw::Rope { .. } => playback.client_perf.fx_lines += 1,
                    crate::fx::system::FxDraw::Quad { .. } => playback.client_perf.fx_quads += 1,
                    crate::fx::system::FxDraw::Mesh { .. }
                    | crate::fx::system::FxDraw::BakedLitMesh { .. }
                    | crate::fx::system::FxDraw::LitMesh { .. } => {
                        playback.client_perf.fx_meshes += 1
                    }
                    crate::fx::system::FxDraw::Cylinder { .. } => {
                        playback.client_perf.fx_cylinders += 1
                    }
                }
            }
            // TaystJK CG_DrawReward advances its FIFO when REWARD_TIME expires
            // and starts the next announcer sound at that exact handoff.
            if playback
                .reward_active
                .is_some_and(|reward| reward.started.elapsed().as_millis() as f32 >= REWARD_TIME_MS)
            {
                playback.reward_active =
                    playback.reward_queue.pop_front().map(|spec| ActiveReward {
                        spec,
                        started: Instant::now(),
                    });
                if !playback.suppress_audio {
                    if let (Some(reward), Some(sound)) =
                        (playback.reward_active, playback.sound_presenter.as_mut())
                    {
                        sound.play_announcer_sound(reward.spec.sound);
                    }
                }
            }

            let fx_tessellate_started = Instant::now();
            let entity_presenter = &mut playback.entity_presenter;
            playback.screen_fx = Arc::new(flare.map_or_else(Vec::new, |flare| {
                entity_presenter
                    .fx_material_stages("gfx/effects/saberFlare")
                    .into_iter()
                    .map(|material| crate::fx::draw::ScreenFxDraw {
                        rect: flare.rect,
                        uv_rect: [0.0, 0.0, 1.0, 1.0],
                        color: flare.color,
                        material,
                        anchor: crate::fx::draw::ScreenFxAnchor::Stretch,
                    })
                    .collect()
            }));
            // CG_DrawGenericTimerBar: the dispenser toss cooldown.
            if let Some((started, duration)) = playback.timer_bar {
                let elapsed = started.elapsed().as_millis() as i32;
                if elapsed >= duration {
                    playback.timer_bar = None;
                } else {
                    let mut draws = playback.screen_fx.as_ref().clone();
                    generic_timer_bar(&mut draws, (duration - elapsed) as f32 / duration as f32);
                    playback.screen_fx = Arc::new(draws);
                }
            }
            // CG_DrawPickupItem: the last picked-up item's icon, faded over 3 s.
            if let Some((icon, started)) = playback.item_pickup.clone() {
                let age = started.elapsed().as_millis() as f32;
                if age >= 3000.0 {
                    playback.item_pickup = None;
                } else {
                    let alpha = if 3000.0 - age < 200.0 {
                        (3000.0 - age) / 200.0
                    } else {
                        1.0
                    };
                    let icons: Vec<_> = entity_presenter
                        .fx_material_stages(&icon)
                        .into_iter()
                        .map(|material| crate::fx::draw::ScreenFxDraw {
                            rect: [585.0, 480.0 - 160.0, 48.0, 48.0],
                            uv_rect: [0.0, 0.0, 1.0, 1.0],
                            color: [1.0, 1.0, 1.0, alpha],
                            material,
                            anchor: crate::fx::draw::ScreenFxAnchor::Right,
                        })
                        .collect();
                    let mut draws = playback.screen_fx.as_ref().clone();
                    draws.extend(icons);
                    playback.screen_fx = Arc::new(draws);
                }
            }
            // TaystJK CG_DrawReward: 3 s FIFO entries, 200 ms blob scale at
            // both ends, repeated medals below ten, and a small charset count
            // once the cumulative award counter reaches double digits.
            if let Some(active) = playback.reward_active {
                let age = active.started.elapsed().as_millis() as f32;
                if age < REWARD_TIME_MS {
                    let remaining = REWARD_TIME_MS - age;
                    let alpha = if remaining < REWARD_BLOB_MS {
                        remaining / REWARD_BLOB_MS
                    } else {
                        1.0
                    };
                    let scale = if age <= REWARD_BLOB_MS {
                        age / REWARD_BLOB_MS
                    } else if remaining <= REWARD_BLOB_MS {
                        remaining / REWARD_BLOB_MS
                    } else {
                        1.0
                    };
                    let icon_size = REWARD_ICON_SIZE * scale.clamp(0.0, 1.0);
                    let y = 56.0 + (REWARD_ICON_SIZE - icon_size) * 0.5;
                    let mut draws = playback.screen_fx.as_ref().clone();
                    let icon_materials = entity_presenter
                        .fx_material_stages_if_present(active.spec.shader)
                        .unwrap_or_else(|| match active.spec.fallback_shader {
                            Some(fallback) => entity_presenter.fx_material_stages(fallback),
                            None => entity_presenter.fx_material_stages(active.spec.shader),
                        });
                    let count = active.spec.count.max(1);
                    if count >= 10 {
                        let x = 320.0 - icon_size * 0.5;
                        for material in &icon_materials {
                            draws.push(crate::fx::draw::ScreenFxDraw {
                                rect: [
                                    x,
                                    y,
                                    (icon_size - 4.0).max(0.0),
                                    (icon_size - 4.0).max(0.0),
                                ],
                                uv_rect: [0.0, 0.0, 1.0, 1.0],
                                color: [1.0, 1.0, 1.0, alpha],
                                material: material.clone(),
                                anchor: crate::fx::draw::ScreenFxAnchor::Center,
                            });
                        }

                        let label = count.to_string();
                        let mut x = (640.0 - 8.0 * label.len() as f32) * 0.5;
                        let charset = entity_presenter.fx_material_stages("gfx/2d/charsgrid_med");
                        for glyph in label.bytes() {
                            let uv_rect = charset_glyph_uv(glyph);
                            for material in &charset {
                                // CG_DrawStringExt's small-font shadow.
                                draws.push(crate::fx::draw::ScreenFxDraw {
                                    rect: [x + 2.0, 106.0, 8.0, 16.0],
                                    uv_rect,
                                    color: [0.0, 0.0, 0.0, alpha],
                                    material: material.clone(),
                                    anchor: crate::fx::draw::ScreenFxAnchor::Center,
                                });
                                draws.push(crate::fx::draw::ScreenFxDraw {
                                    rect: [x, 104.0, 8.0, 16.0],
                                    uv_rect,
                                    color: [1.0, 1.0, 1.0, alpha],
                                    material: material.clone(),
                                    anchor: crate::fx::draw::ScreenFxAnchor::Center,
                                });
                            }
                            x += 8.0;
                        }
                    } else {
                        let mut x = 320.0 - count as f32 * icon_size * 0.5;
                        for _ in 0..count {
                            for material in &icon_materials {
                                draws.push(crate::fx::draw::ScreenFxDraw {
                                    rect: [
                                        x,
                                        y,
                                        (icon_size - 4.0).max(0.0),
                                        (icon_size - 4.0).max(0.0),
                                    ],
                                    uv_rect: [0.0, 0.0, 1.0, 1.0],
                                    color: [1.0, 1.0, 1.0, alpha],
                                    material: material.clone(),
                                    anchor: crate::fx::draw::ScreenFxAnchor::Center,
                                });
                            }
                            x += icon_size;
                        }
                    }
                    playback.screen_fx = Arc::new(draws);
                }
            }

            // GPU residency is a second independent switch: r_fxGeometry gpu
            // continues to work unchanged when this experimental path is off.
            let mut resident_fx_surfaces = Vec::new();
            if crate::fx::render_enabled() && self.video.fx_particle_simulation && self.video.fx_geometry == FxGeometryMode::Gpu {
                // Worker packets carry birth/reset deltas at cg_fxFPS; live
                // resident particles must still draw on EVERY render frame.
                // Otherwise smoke vanishes between FX worker ticks.
                let writes = playback.gpu_commands.take()
                    .map(|commands| playback.gpu_pool.update(&commands, 1800))
                    .unwrap_or_default();
                // Expire and animate against the presentation/demo clock.
                playback.gpu_pool.expire_at(sample.presentation_time_ms as i32);
                let resident_frame = Arc::new(crate::renderer::FxGpuResidentFrame {
                        reset: writes.clear,
                        time_ms: sample.presentation_time_ms as i32,
                        show_saber_impact: self.video.saber_impact_fx,
                        writes: Arc::new(crate::fx::gpu_sparks::encode_gpu_writes(&writes)),
                        ready_modes: Arc::clone(&playback.gpu_ready_modes),
                    });
                    // The worker no longer emits a sprite for acknowledged GPU
                    // owners. Reconstruct *only the candidate*, from its
                    // already resident birth record. This also supplies a real
                    // reference sprite if a compiled pipeline gets invalidated.
                    let cpu_ids: std::collections::HashSet<u64> = playback.gpu_draw_indices
                        .iter().map(|&(_, id)| id).collect();
                    let can_reside = |spawn: &crate::fx::gpu_sparks::GpuSparkSpawn| {
                        crate::fx::gpu_sparks::primitive_eligibility(
                            crate::fx::template::PrimType::Particle,
                            spawn.flags, self.video.fx_physics,
                            0, 0, 0, false, spawn.values_finite(),
                        ).is_ok()
                    };
                    let ready = playback.gpu_ready_modes.load(
                        std::sync::atomic::Ordering::Acquire);
                    // Cache readiness per authored shader, not per particle.
                    // Different flesh, wall and smoke effects use different
                    // blends; waiting for every possible PSO would needlessly
                    // re-run the CPU reference interpolator forever.
                    let mut material_ready = std::collections::HashMap::<String, bool>::new();
                    // Promoted EFX flame layers may have been GPU-resident
                    // *before* the cvar was enabled. Exclude those resident
                    // candidates as soon as NinjaFire ACKs the replacement;
                    // the FX worker returns them to CPU simulation separately.
                    let excluded_fire_ids: std::collections::HashSet<u64> = playback.gpu_pool.iter()
                        .filter_map(|(_, spawn)| {
                            if let crate::fx::system::FxClass::MapRunner(owner) = spawn.class {
                                (crate::ninja_fire_debug::ready_runner(owner)
                                    && crate::ninja_fire_debug::original_flame_shader(&spawn.shader))
                                    .then_some(spawn.id)
                            } else { None }
                        }).collect();
                    let excluded_smoke_ids: std::collections::HashSet<u64> = if crate::ninja_fire_debug::promote_smoke() {
                        playback.gpu_pool.iter().filter_map(|(_, spawn)| {
                            let crate::fx::system::FxClass::MapRunner(owner) = spawn.class else { return None; };
                            crate::ninja_fire_debug::suppresses_smoke(owner, &spawn.shader).then_some(spawn.id)
                        }).collect()
                    } else {
                        Default::default()
                    };
                    let excluded = |id| excluded_fire_ids.contains(id) || excluded_smoke_ids.contains(id);
                    let synthetic: Vec<_> = playback.gpu_pool.iter()
                        .filter(|(_, spawn)| !excluded(&spawn.id)
                            && playback.gpu_owned.contains(&spawn.id)
                            && !cpu_ids.contains(&spawn.id)
                            && can_reside(spawn)
                            && (self.video.saber_impact_fx
                                || spawn.class != crate::fx::system::FxClass::SaberImpact))
                        .map(|(slot, spawn)| {
                            let is_ready = *material_ready
                                .entry(spawn.shader.to_ascii_lowercase())
                                .or_insert_with(|| {
                                    let stages = entity_presenter.fx_material_stages(&spawn.shader);
                                    crate::fx::draw::resident_material_pipelines_ready(&stages, ready)
                                });
                            // Warm shader: no position, angle, color or alpha
                            // calculations on CPU; only the material key is
                            // needed to append an existing resident slot.
                            let draw = if is_ready {
                                crate::fx::system::FxDraw::Sprite { shader_time: 0.0,
                                    origin: [0.0; 3], radius: 0.0, rotation: 0.0,
                                    rgba: [0; 4], shader: spawn.shader.clone(),
                                }
                            } else { spawn.reference_draw_at(sample.presentation_time_ms as i32) };
                            (spawn.id, slot, draw)
                        })
                        .collect();
                    let mut candidate_ids: Vec<(usize, u32, u64)> = playback.gpu_draw_indices
                        .iter().filter_map(|(index, id)| {
                            if excluded(id) { return None; }
                            playback.gpu_pool.slot_for_id(*id)
                                .map(|slot| (*index, slot, *id))
                        })
                        .collect();
                    for (id, slot, draw) in synthetic {
                        let index = playback.fx_draws.len();
                        playback.fx_draws.push(draw);
                        candidate_ids.push((index, slot, id));
                    }
                    let candidates: Vec<_> = candidate_ids.iter()
                        .filter_map(|(index, slot, _)| playback.fx_draws.get(*index)
                            .map(|draw| (*index, *slot, draw)))
                        .collect();
                    let (surfaces, accepted, warm) = crate::fx::draw::tessellate_resident_sprites(
                        &candidates, resident_frame, &view,
                        &mut |shader| entity_presenter.fx_material_stages(shader),
                    );
                    resident_fx_surfaces = surfaces;
                    // A worker is only told to sleep once *every stage* has a
                    // compatible, actually compiled pipeline. Hidden saber
                    // effects keep their owner until they expire, so paused
                    // demo toggles don't accidentally resurrect CPU sprites.
                    let warm: std::collections::HashSet<_> = warm.into_iter().collect();
                    let mut next_owned: std::collections::HashSet<u64> = candidate_ids
                        .iter().filter(|(index, _, _)| warm.contains(index))
                        .map(|&(_, _, id)| id).collect();
                    if !self.video.saber_impact_fx || !excluded_smoke_ids.is_empty() {
                        for (_, spawn) in playback.gpu_pool.iter() {
                            if ((!self.video.saber_impact_fx && spawn.class == crate::fx::system::FxClass::SaberImpact)
                                || excluded_smoke_ids.contains(&spawn.id))
                                && playback.gpu_owned.contains(&spawn.id) && can_reside(spawn) {
                                next_owned.insert(spawn.id);
                            }
                        }
                    }
                    playback.weapon_fx.set_gpu_owned(next_owned.clone());
                    playback.gpu_owned = next_owned;
                    if !accepted.is_empty() {
                        let accepted: std::collections::HashSet<_> = accepted.into_iter().collect();
                        crate::fx::runner_cull::remove_promoted(&mut playback.fx_runner_draws, &accepted);
                        let mut index = 0;
                        playback.fx_draws.retain(|_| {
                            let keep = !accepted.contains(&index);
                            index += 1;
                            keep
                        });
                    }
            } else {
                playback.gpu_commands = None;
                playback.gpu_pool = crate::fx::gpu_sparks::GpuSparkPool::default();
                playback.gpu_owned.clear();
                playback.weapon_fx.set_gpu_owned(std::collections::HashSet::new());
                playback.gpu_ready_modes.store(0, std::sync::atomic::Ordering::Release);
            }
            if crate::ninja_fire_debug::promotion_enabled()
                && !playback.fx_runner_draws.is_empty()
            {
                let accepted: std::collections::HashSet<usize> = playback.fx_runner_draws.iter()
                    .filter_map(|&(index, owner)| {
                        use crate::fx::system::FxDraw;
                        let draw = playback.fx_draws.get(index)?;
                        let shader = match draw {
                            FxDraw::Sprite { shader, .. } | FxDraw::OrientedQuad { shader, .. }
                            | FxDraw::Billboard { shader, .. } => shader.as_ref(),
                            _ => return None,
                        };
                        ((crate::ninja_fire_debug::original_flame_shader(shader)
                            && crate::ninja_fire_debug::ready_runner(owner))
                            || (matches!(draw, FxDraw::Sprite { .. })
                                && crate::ninja_fire_debug::suppresses_smoke(owner, shader)))
                            .then_some(index)
                    })
                    .collect();
                if !accepted.is_empty() {
                    crate::fx::runner_cull::remove_promoted(&mut playback.fx_runner_draws, &accepted);
                    let mut index = 0;
                    playback.fx_draws.retain(|_| {
                        let keep = !accepted.contains(&index);
                        index += 1;
                        keep
                    });
                }
            }
            let fx_geometry_started = Instant::now();
            let mut fx_surfaces = if !crate::fx::render_enabled() {
                Vec::new()
            } else if self.video.fx_occlusion == 1 {
                let mask = playback.fx_runner_cull.mask(
                    &playback.fx_draws, &playback.fx_runner_draws, &view, self.video.occlusion_stats,
                );
                match self.video.fx_geometry {
                    FxGeometryMode::Cpu => {
                        crate::fx::draw::tessellate_masked(&playback.fx_draws, &view, &mut |shader| {
                            entity_presenter.fx_material_stages(shader)
                        }, mask)
                    }
                    FxGeometryMode::CpuWorkers => {
                        crate::fx::draw::tessellate_workers_masked(&playback.fx_draws, &view, &mut |shader| {
                            entity_presenter.fx_material_stages(shader)
                        }, mask)
                    }
                    // Both raster and RT model preparation now consume FX instanced
                    // surfaces (prepare_fx_surface + upload_prepared_fx_sprites).
                    // Do not silently regress to CPU tessellation under RT lights.
                    FxGeometryMode::Gpu => crate::fx::draw::tessellate_gpu_particles_masked(
                        &playback.fx_draws,
                        &view,
                        &mut |shader| entity_presenter.fx_material_stages(shader),
                        mask,
                    ),
                }
            } else {
                // OFF dispatches the unfiltered specialization; no runner bounds/mask work.
                match self.video.fx_geometry {
                    FxGeometryMode::Cpu => {
                        crate::fx::draw::tessellate(&playback.fx_draws, &view, &mut |shader| {
                            entity_presenter.fx_material_stages(shader)
                        })
                    }
                    FxGeometryMode::CpuWorkers => {
                        crate::fx::draw::tessellate_workers(&playback.fx_draws, &view, &mut |shader| {
                            entity_presenter.fx_material_stages(shader)
                        })
                    }
                    // Both raster and RT model preparation now consume FX instanced
                    // surfaces (prepare_fx_surface + upload_prepared_fx_sprites).
                    // Do not silently regress to CPU tessellation under RT lights.
                    FxGeometryMode::Gpu => crate::fx::draw::tessellate_gpu_particles(
                        &playback.fx_draws,
                        &view,
                        &mut |shader| entity_presenter.fx_material_stages(shader),
                    ),
                }
            };
            fx_surfaces.extend(resident_fx_surfaces);
            playback.client_perf.fx_geometry_ms =
                fx_geometry_started.elapsed().as_secs_f64() * 1000.0;
            playback.client_perf.fx_render_surfaces =
                u32::try_from(fx_surfaces.len()).unwrap_or(u32::MAX);
            playback.client_perf.fx_cpu_geom_surfaces = 0;
            playback.client_perf.fx_cpu_vertices = 0;
            playback.client_perf.fx_cpu_indices = 0;
            playback.client_perf.fx_gpu_sprite_batches = 0;
            playback.client_perf.fx_gpu_sprite_instances = 0;
            for surface in &fx_surfaces {
                if let Some(sprites) = surface.fx_gpu_sprites.as_ref() {
                    playback.client_perf.fx_gpu_sprite_batches =
                        playback.client_perf.fx_gpu_sprite_batches.saturating_add(1);
                    playback.client_perf.fx_gpu_sprite_instances = playback
                        .client_perf
                        .fx_gpu_sprite_instances
                        .saturating_add(u32::try_from(sprites.instances.len()).unwrap_or(u32::MAX));
                } else {
                    playback.client_perf.fx_cpu_geom_surfaces =
                        playback.client_perf.fx_cpu_geom_surfaces.saturating_add(1);
                    playback.client_perf.fx_cpu_vertices = playback
                        .client_perf
                        .fx_cpu_vertices
                        .saturating_add(surface.vertices.len() as u64);
                    playback.client_perf.fx_cpu_indices = playback
                        .client_perf
                        .fx_cpu_indices
                        .saturating_add(surface.indices.len() as u64);
                }
            }
            playback.fx_surfaces = Arc::new(fx_surfaces);
            playback.client_perf.fx_tessellate_ms =
                fx_tessellate_started.elapsed().as_secs_f64() * 1000.0;
            let audio_started = Instant::now();
            if !playback.suppress_audio {
                let camera_eye = scene::jka_position(self.camera.position.to_array());
                // s_listenerPosition 1: the ears at the player's head.
                let audio_eye = audio_head
                    .filter(|_| App::listener_at_head())
                    .unwrap_or(camera_eye);
                let water_depth = if playback.sound_presenter.as_ref().is_some_and(|s| s.underwater_enabled()) {
                    let bsp = playback.player_presenter.audio_listener_bsp_water_depth(audio_eye);
                    let river = crate::river_runtime::listener_river_depth(audio_eye);
                    bsp.into_iter().chain(river).reduce(f32::max)
                } else { None };
                if let Some(sound) = &mut playback.sound_presenter {
                    sound.set_open_sea(open_sea_winds, &self.promoted_oceans);
                    let yaw = self.camera.yaw;
                    sound.frame(
                        crate::audio::Listener {
                            entity: listener_entity.max(0) as u16,
                            origin: audio_eye,
                            ahead: [yaw.cos(), yaw.sin(), 0.0],
                            up: [0.0, 0.0, 1.0],
                            left: [-yaw.sin(), yaw.cos(), 0.0],
                        },
                        &playback.presented_entities,
                        playback.audio_followed_entity.as_ref(),
                        water_depth,
                    );
                    if let Some(snapshot) = playback.client_game.current_snapshot() {
                        sound.update_announcer(
                            &playback.client_game,
                            &playback.siege_classes,
                            snapshot.server_time,
                        );
                    }
                }
            }
            playback.client_perf.audio_ms += audio_started.elapsed().as_secs_f64() * 1000.0;
            playback.client_perf.total_ms = client_frame_started.elapsed().as_secs_f64() * 1000.0;
        }
        if self.network.hitch_record {
            self.record_hitch_frame(now, dt);
        }
        if self.network.prediction_debug || self.network.prediction_miss_highlight {
            // Diagnostics are deliberately opt-in. While active, publish the
            // volatile overlay every client frame so a one-frame miss and its
            // 350 ms edge flash cannot be lost between ordinary UI updates.
            self.publish_transient_ui();
        }
        Ok(advance)
    }
}

#[cfg(test)]
mod worldless_camera_tests {
    use super::*;

    fn input() -> ThirdPersonViewInput {
        ThirdPersonViewInput {
            origin: [12.0, 4.0, 30.0],
            view_angles: [0.0, 0.0, 0.0],
            velocity: [0.0; 3],
            view_height: 26,
            health: 100,
            dead_yaw: 0.0,
            client_num: 0,
            time: 1000.0,
            teleported: false,
        }
    }

    #[test]
    fn missing_bsp_keeps_third_person_camera_behind_player() {
        let mut state = ThirdPersonCameraState::default();
        let settings = ThirdPersonSettings::default();
        let view = offset_third_person_view_optional_world::<WorldlessCameraTrace>(
            None, settings, &mut state, input(),
        );
        assert!((view.origin[0] - (12.0 - settings.range)).abs() < 0.001);
        assert!((view.origin[1] - 4.0).abs() < 0.001);
        assert!((view.origin[2] - (30.0 + 26.0 + settings.vert_offset)).abs() < 0.001);
    }

    struct ClippedCameraWorld {
        traces: usize,
    }

    impl TraceWorld for ClippedCameraWorld {
        fn trace(&mut self, query: TraceQuery) -> TraceResult {
            self.traces += 1;
            TraceResult { fraction: 0.0, end: query.start, ..TraceResult::clear(query.end) }
        }

        fn point_contents(&mut self, _point: [f32; 3], _pass_entity: i32) -> i32 {
            0
        }
    }

    #[test]
    fn loaded_bsp_still_uses_camera_collision_traces() {
        let mut world = ClippedCameraWorld { traces: 0 };
        let mut state = ThirdPersonCameraState::default();
        let view = offset_third_person_view_optional_world(
            Some(&mut world), ThirdPersonSettings::default(), &mut state, input(),
        );
        assert_eq!(world.traces, 2);
        assert_eq!(view.origin, [12.0, 4.0, 56.0]);
    }
}
