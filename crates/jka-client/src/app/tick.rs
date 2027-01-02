//! Tick.
use crate::app::{
    scene, ui, App, DemoAdvance, Duration, Instant, OverlayMode, RenderCommand, SessionPhase,
};

/// Integrate a continuously differentiable speed ramp rather than simply
/// starting a sine at t=0 (a sine starts with maximum *velocity*).
/// The camera begins with zero velocity/acceleration and reaches full speed
/// gradually over four seconds; no phase discontinuity at the transition.
fn frontend_motion_phase(elapsed: f32) -> f32 {
    const RAMP: f32 = 4.0;
    let elapsed = elapsed.max(0.0);
    if elapsed >= RAMP {
        elapsed - RAMP * 0.5
    } else {
        let t = elapsed / RAMP;
        // Integral of smootherstep(t) = 6t^5 - 15t^4 + 10t^3.
        RAMP * (t.powi(6) - 3.0 * t.powi(5) + 2.5 * t.powi(4))
    }
}

#[cfg(test)]
mod menu_camera_tests {
    use super::frontend_motion_phase;

    #[test]
    fn camera_starts_at_rest_and_reaches_full_speed_smoothly() {
        let dt = 0.001;
        assert!((frontend_motion_phase(dt) - frontend_motion_phase(0.0)) / dt < 0.0001);
        assert!((frontend_motion_phase(4.0) - 2.0).abs() < 0.0001);
        let before = (frontend_motion_phase(4.0) - frontend_motion_phase(4.0 - dt)) / dt;
        let after = (frontend_motion_phase(4.0 + dt) - frontend_motion_phase(4.0)) / dt;
        assert!((before - 1.0).abs() < 0.01);
        assert!((after - 1.0).abs() < 0.01);
    }
}

impl App {
    pub(in crate::app) fn tick_frontend_cinematic(&mut self, now: Instant) {
        if !self.front_end || self.loading.is_some() {
            return;
        }
        let Some(cinematic) = self.frontend_cinematic else {
            return;
        };

        // Keep the camera safely at a real duel spawn and animate only the view.
        // This gives the menu a living 3D background without pathing a camera
        // through BSP walls or requiring gameplay collision/input.
        // The first presented 3D frame is exactly the camera pose saved in the
        // scene cache. Hold that pose through the image->world crossfade, then
        // begin the animation from phase zero (no position or angle jump).
        let seconds = cinematic.fade_started.map_or(0.0, |ready| {
            now.saturating_duration_since(self.frontend_visual_handoff_start(ready) + Duration::from_secs_f32(
                crate::app::egui_menu::FRONTEND_SCENE_FADE_IN_SECS,
            ))
            .as_secs_f32()
        });
        let sway = cinematic.stage.is_none_or(|stage| stage.camera_sway);
        let phase = if sway { frontend_motion_phase(seconds) } else { 0.0 };
        self.camera.position = glam::Vec3::from_array(cinematic.position);
        self.camera.position.y += (phase * 0.32).sin() * 0.65;
        self.camera.yaw = cinematic.yaw + (phase * 0.115).sin() * 0.28;
        self.camera.pitch = cinematic.pitch + (phase * 0.09).sin() * 0.025;

        if cinematic.fade_started.is_some() && !cinematic.reveal_logged
            && self.frontend_scene_handoff(now) >= 1.0
        {
            if let Some(active) = self.frontend_cinematic.as_mut() {
                active.reveal_logged = true;
            }
            crate::startup_timeline::mark(crate::startup_timeline::Milestone::MenuLiveRevealed);
            crate::startup_timeline::report("menu_live_revealed");
        }

        // A broken/missing model must not leave a cold first-run menu black
        // indefinitely; never persist a snapshot without a settled model.
        // A preview may stay open for minutes. Its time must not exhaust this
        // budget and bypass the real scene-present ack immediately on return.
        let scene_active = self.frontend_scene_page_active();
        if let Some(active) = self.frontend_cinematic.as_mut() {
            if !scene_active {
                active.readiness_started = None;
            } else if active.fade_started.is_none() && active.world_ready_at.is_some() {
                let started = *active.readiness_started.get_or_insert(now);
                if now.saturating_duration_since(started) >= Duration::from_secs(5) {
                    active.fade_started = Some(now);
                    self.egui_repaint_requested = true;
                }
            }
        }
    }

    fn poll_extension_hud(&mut self) {
        if self.extensions.poll() {
            self.render_command(RenderCommand::SetExtensionHud(
                self.extensions.placed_widgets(),
                self.extensions.native_hidden,
                self.extension_hud_image_paths(),
                self.extensions.hud_shaders.clone(),
            ));
            if self.overlay == OverlayMode::HudEdit {
                self.egui_repaint_requested = true;
            }
        }
    }

    fn drain_input_and_console_notices(&mut self) {
        let input_diag_notices = self
            .render
            .as_ref()
            .map(|render| render.take_input_diagnostic_notices())
            .unwrap_or_default();
        for line in input_diag_notices {
            self.push_console_line(line);
        }
        let console_changed = self.sync_console_log();
        if console_changed && self.overlay == OverlayMode::Console {
            self.publish_ui();
        }
    }

    fn poll_pre_simulation_updates(&mut self) {
        self.poll_race_ghost_loads();
        self.poll_race_ghost_web();
        self.sync_coastal_debug();
        self.sync_river_debug();
        self.tick_collision_debug();
        self.sync_ocean();
        self.sync_shore_source();
        self.sync_reef();
        self.sync_shader_promotion();
        self.sync_ninja_reactions();
        let trail_lines = self.strafe_trails.poll();
        let trail_changed = !trail_lines.is_empty();
        for line in trail_lines {
            self.push_console_line(line);
        }
        if trail_changed
            && matches!(
                self.overlay,
                OverlayMode::Console | OverlayMode::StrafeTrails
            )
        {
            self.publish_ui();
        }
    }

    pub(in crate::app) fn tick(&mut self) {
        let entered = Instant::now();
        self.studio_cfg_check_exit();
        self.restore_frontend_world_after_studio();
        self.poll_extension_hud();
        self.poll_background_results();
        self.poll_chat_translations();
        self.poll_chat_llm();
        // Still drain map-worker results needed to make the replacement frame,
        // but do not run CGame, local Pmove, demo advancement, audio or network
        // usercmd generation while the graphics subsystem is unavailable.
        if self.renderer_restart_suspended {
            self.previous_tick = Instant::now();
            return;
        }
        self.drain_input_and_console_notices();
        // TaystJK mouse4/5 hold repeats; time-gated so 2000 render FPS
        // cannot spam the command queue. Repeats keep +buttons latched.
        self.tick_mouse_repeat();
        let commands_executed = self.process_console_command_buffer();
        // /vid_restart may have executed inside Cbuf_Execute; stop this very
        // frame before it can send one more +attack or advance local physics.
        if self.renderer_restart_suspended {
            self.previous_tick = Instant::now();
            return;
        }
        // A console `quit` runs here, mid-tick, after request_quit has hidden
        // the window. Running the rest of the frame (UI publish, network, render
        // hand-off) against a hidden exclusive-fullscreen window is what made
        // console quit slower than the menu button. Leave immediately.
        if self.quit_requested {
            return;
        }
        if commands_executed && self.overlay == OverlayMode::Console {
            self.publish_ui();
        }
        self.poll_pre_simulation_updates();
        let _activity = crate::thread_activity::activity(
            crate::thread_activity::ThreadSlot::Main,
            crate::thread_activity::Task::MainTick,
        );
        let now = Instant::now();
        let dt = now.duration_since(self.previous_tick);
        self.previous_tick = now;
        let trace = self.network.hitch_record;
        // Stage laps for the overlay's main thread bar, or for hitch recording.
        let main_split = self.video.draw_fps & crate::performance::overlay::BREAKDOWN != 0;
        let timed = trace || main_split;
        let app_ticks = self.video.draw_fps & crate::performance::overlay::RENDERER != 0;
        let active = self.hitch.finish_interval(now, dt, entered, trace);
        if app_ticks {
            crate::performance::record_app_tick(now, dt.as_secs_f32() * 1000.0, active);
        }
        let mut last = now;
        let mut lap = || {
            let end = Instant::now();
            let ms = end.duration_since(last).as_secs_f32() * 1000.0;
            last = end;
            ms
        };
        // An extremely cheap rolling CPU-frame interval for vote-prewarm
        // admission control. Capture the baseline *before* the vote passes.
        let sample_us = dt.as_micros().min(u32::MAX as u128) as u32;
        let previous_us = self.vote_map_frame_us.load(std::sync::atomic::Ordering::Relaxed);
        let filtered_us = if previous_us == 0 { sample_us } else {
            (u64::from(previous_us) * 7 + u64::from(sample_us)).div_ceil(8) as u32
        };
        self.vote_map_frame_us.store(filtered_us, std::sync::atomic::Ordering::Relaxed);

        // Zero clock work in the default/manual and Baked paths. Only the
        // Realtime opt-in samples the OS clock, and never at render FPS.
        // r_skyTimeScale > 0 plays the Realtime hour and overrides the OS clock.
        let sky_time_playing = self.sky_time_scale > 0.0 && self.video.environment_mode == 1;
        if sky_time_playing {
            self.tick_relighting_time_play(dt.as_secs_f32());
        } else {
            self.sync_relighting_system_clock(false, false);
        }
        // Skies draw live while the hour plays and bake once it holds.
        if self.sky_time_playing_sent != sky_time_playing {
            self.sky_time_playing_sent = sky_time_playing;
            self.render_command(crate::renderer::RenderCommand::SetSkyTimePlaying(sky_time_playing));
        }

        if self.sun_ray_sent {
            self.sync_sun_ray();
        }

        // Loose source-map live reload is developer-only work and remains idle
        // unless a `.map` editor exists. The 10 Hz metadata poll itself is cheap;
        // actual parsing/reconstruction is triggered only after a stable save.
        self.tick_source_map_disk_reload(now);
        self.tick_display_transition(now);
        self.tick_shader_cache_build(now);

        if let Some(confirmation) = self.video_confirmation {
            let remaining = confirmation.deadline.saturating_duration_since(now);
            let seconds = (remaining.as_secs() + if remaining.subsec_nanos() != 0 { 1 } else { 0 })
                .min(u32::MAX as u64) as u32;
            if seconds == 0 {
                self.revert_video_settings("NOT CONFIRMED IN TIME");
                return;
            }
            if seconds != confirmation.shown_seconds {
                if let Some(active) = &mut self.video_confirmation {
                    active.shown_seconds = seconds;
                }
                self.publish_ui();
            }
        }

        self.sync_weather_override();
        self.sync_echofield_weather();
        self.tick_thunderstorm();
        // Multiplayer advances flipkick only when an actual usercmd is authored
        // in tick_network. Render frames can greatly outnumber those commands.
        self.tick_network(dt);
        if self.loading.as_mut().is_some_and(|loading| loading.take_progress_publish(now)) { self.publish_ui(); }
        self.poll_gameplay_media();
        self.poll_registered_media();
        self.tick_japro_userinfo_updates();
        self.tick_demo_scrub_preview(now);
        let studio_scene_started = Instant::now();
        self.tick_render_studio_demo_preview(now);
        if let Some(export) = self.render_studio.export.as_mut() {
            export.app_cost(super::render_studio_profile::StudioAppCost::Scene,
                studio_scene_started.elapsed().as_secs_f64() * 1000.0);
        }
        self.tick_render_studio_audio();
        self.tick_menu_ambience();
        if timed { self.hitch.pending.network = lap(); }

        // `/map`/`/devmap` now runs a tiny authoritative one-client server.
        // Advance that authority first, publish a decoded snapshot, then let
        // the exact same CGame frame used by remote servers consume it below.
        let local_is_playing = self
            .game_session
            .as_ref()
            .is_some_and(|session| session.local && session.phase == SessionPhase::Playing);
        let mut deformation_stamps = Vec::new();
        let mut local_movement_error = None;
        // As on a remote server, the world goes on behind a menu, the console
        // and Alt+Tab: water, fire, movers and weather run on this clock. Only
        // the player's input stops, as in the remote command path.
        if local_is_playing && !self.front_end && self.loading.is_none() {
            let playing = matches!(self.overlay, OverlayMode::None | OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial)
                // Scripted headless captures have no cursor to grab.
                && (self.captured || super::lifecycle::headless());
            let (no_buttons, no_keys) = (std::collections::HashSet::new(), std::collections::HashSet::new());
            // Local play originates the same CL_CreateCmd action payload as
            // remote play. The old offline path only forwarded attack/alt
            // while noclip was enabled, so normal +attack never reached Pmove.
            if let Some(ps) = self
                .game_session
                .as_ref()
                .filter(|session| session.local)
                .and_then(|session| session.current_snapshot.as_ref())
                .map(|snapshot| snapshot.player_state.clone())
            {
                self.live_input.sync_selection(&ps, false);
            }
            self.apply_out_of_ammo_changes();
            // Solo currently authors one input sample per application frame;
            // keep its existing path separate from network-command pacing.
            self.tick_japro_flipkick();
            let command_buttons = crate::net::CommandButtons {
                active: if playing { &self.live_buttons } else { &no_buttons },
                forced_moveup: playing && self.japro_flipkick_moveup,
                idrive: self.network.idrive,
                any_key: playing && (!self.keys.is_empty() || !self.mouse_buttons_down.is_empty()),
                talking: false,
            };
            let local_cmd = crate::net::movement_cmd(&self.live_input.create_cmd(&command_buttons));

            if let Some(server) = &mut self.local_server {
                server.set_idrive(self.network.idrive);
                server.set_mouse_input_settings(self.mouse_input);
                match server.update(dt, if playing { &self.movement_keys } else { &no_keys }, (0.0, 0.0), local_cmd) {
                    Ok(stamps) => deformation_stamps = stamps,
                    Err(error) => local_movement_error = Some(error),
                }
            }
            if timed { self.hitch.pending.server = lap(); }
            if local_movement_error.is_none() {
                self.push_local_snapshot(false);
            }
        }
        if timed { self.hitch.pending.local_snapshot = lap(); }
        if let Some(error) = local_movement_error {
            self.console_status = format!("MOVEMENT ERROR: {error}");
            self.set_overlay(OverlayMode::Game);
        }

        self.poll_demo_auto_export(now);
        let session_is_playing = self
            .game_session
            .as_ref()
            .is_some_and(|playback| playback.phase == SessionPhase::Playing);
        if session_is_playing {
            let advance_result = if self.demo_video_export.is_some() {
                self.tick_demo_video_export(now)
            } else {
                self.tick_demo_playback(now, dt)
            };
            match advance_result {
                Ok(DemoAdvance::Running) => {}
                Ok(DemoAdvance::Completed) => {
                    let summary = self.game_session.as_ref().map(|playback| {
                        format!(
                            "DEMO COMPLETE: {} messages, {} snapshots",
                            playback.messages, playback.snapshots
                        )
                    });
                    if let Some(summary) = summary {
                        println!("{summary}");
                        self.push_console_line(format!("^2{summary}"));
                    }
                    if let Some(playback) = self.game_session.as_mut() {
                        if let Err(error) = playback.hold_demo_end(now) {
                            self.console_status = error;
                            self.push_console_line(format!("^1{}", self.console_status));
                        } else {
                            self.console_status = "DEMO COMPLETE - PAUSED ON FINAL FRAME".into();
                        }
                    }
                    self.publish_transient_ui();
                }
                Err(error) => {
                    self.console_status = error;
                    self.push_console_line(format!("^1{}", self.console_status));
                    eprintln!("{}", self.console_status);
                    if self
                        .game_session
                        .as_ref()
                        .is_some_and(|session| session.live)
                    {
                        // ERR_DROP: a CGame failure ends remote and local live
                        // sessions instead of reviving the legacy solo path.
                        self.disconnect_to_main_menu();
                        return;
                    }
                    self.game_session = None;
                    self.clear_demo_console_history();
                    self.clear_session_chatbox();
                    self.set_overlay(OverlayMode::Game);
                    self.publish_ui();
                }
            }
            if timed {
                let t = &mut self.hitch.pending;
                t.playback = lap();
                if let Some(session) = &self.game_session {
                    let p = &session.client_perf;
                    t.client_ms = [p.snapshot_ms, p.events_ms, p.audio_ms, p.entity_present_ms,
                        p.player_present_ms, p.followed_player_ms, p.fx_ms, p.fx_worker_wait_ms,
                        p.fx_worker_update_ms, p.fx_tessellate_ms, p.fx_snapshot_clone_ms,
                        p.ghoul2_pose_ms, p.ghoul2_skin_ms].map(|v| v as f32);
                    t.fx_draws = p.fx_draws;
                    t.entities = session.presented_entities.len();
                }
            }
            if self.tick_spectator_broadcast(now) {
                self.publish_transient_ui();
            }
            // Non-Siege jaPRO votes with >=5s execution delay send the same
            // EV_SIEGESPEC deadline as the Siege respawn timer. That event is
            // authoritative even when the pass `print` is localized. The
            // target still must have come from the direct CS9 vote command.
            let passed_vote_deadline = self.vote_map_candidate.is_some()
                && self.game_session.as_ref().is_some_and(|session| {
                    session.live && session.client_game.gametype() != 7
                        && session.siege_respawn_time > session.cgame_time.saturating_add(1000)
                });
            if passed_vote_deadline {
                self.on_live_map_vote_deadline();
            }
            // TaystJK reads player state from each CG_Draw2D frame. Our
            // renderer owns a separate thread, so publish only the compact
            // state. No command at all when idle, except the one transition
            // that clears previously active artwork.
            let (zoom_scope, rocket_lock) = self.combat_overlay_state();
            let hack_progress = self.hack_progress_ui();
            let active = zoom_scope.is_some() || rocket_lock.is_some() || hack_progress.is_some();
            if active || self.combat_ui_was_active {
                self.render_command(RenderCommand::SetCombatUi {
                    zoom_scope,
                    rocket_lock,
                    hack_progress,
                });
            }
            self.combat_ui_was_active = active;
            self.drain_cgame_notices();
            if let Some(elapsed_ms) = self.current_demo_elapsed_ms(now) {
                self.sync_demo_console(elapsed_ms.floor() as i32);
            }
            self.drain_siege_server_actions();
            // jaPRO calls CG_DoAsync at the end of each CGame frame, after
            // CG_DrawActive. Queue any due vstr now; it executes next App tick.
            self.tick_japro_do();
            let duel_mini_scores = self.draw_scores == 3
                && self
                    .game_session
                    .as_ref()
                    .is_some_and(|session| session.client_game.gametype() == 3);
            if self.scoreboard_should_show()
                || self.companion_scoreboard_visible()
                || duel_mini_scores
            {
                // Demo scores are indexed locally; the server's pushed duel
                // and intermission score pushes update live boards. Do not
                // issue background `score` requests, which can suppress chat
                // through the server's shared flood-protection interval.
                self.refresh_demo_scoreboard(now);
            }
        } else if self.combat_ui_was_active {
            // Demo stopped/paused, or the live session ended: clear once.
            self.render_command(RenderCommand::SetCombatUi {
                zoom_scope: None,
                rocket_lock: None,
                hack_progress: None,
            });
            self.combat_ui_was_active = false;
        }

        // Keep the JK2 icon-background animation smooth without republishing
        // transient HUD geometry for the whole 1.4s selection dwell time.
        if self.live_input.is_jk2() && self.video.hud_style == 1 {
            let animating = [self.force_select_until, self.weapon_select_until, self.inventory_select_until]
                .into_iter().flatten().any(|until| {
                    let remaining = until.saturating_duration_since(now).as_millis();
                    remaining > 0 && (remaining > 1400 || remaining <= 130)
                });
            if animating {
                self.publish_transient_ui();
            }
        }

        if self.force_select_until.is_some_and(|until| now >= until) {
            self.force_select_until = None;
            self.publish_transient_ui();
        }
        if self.weapon_select_until.is_some_and(|until| now >= until) {
            self.weapon_select_until = None;
            self.publish_transient_ui();
        }
        if self.inventory_select_until.is_some_and(|until| now >= until) {
            self.inventory_select_until = None;
            self.publish_transient_ui();
        }

        if timed { self.hitch.pending.post_playback = lap(); }
        self.tick_water_wetness(now);
        self.refresh_authored_oceans();
        self.tick_tornado();
        self.update_sailing_debug();
        if !session_is_playing {
            self.tick_frontend_cinematic(now);
            self.update_solo_player_view_and_presentation();
        }

        // Like CG_ScanForCrosshairEntity, trace once with the presented
        // entities and latest angles. Mouse events only reproject the reticle.
        if timed { self.hitch.pending.camera = lap(); }
        self.tick_fishing(now);
        self.tick_spearfishing(now);
        self.tick_remote_fishing();
        self.tick_fishing_trophies(now);
        self.update_crosshair_target(now);
        if timed { self.hitch.pending.crosshair = lap(); }
        self.update_model_placement();
        if self.video.depth_of_field_strength > 0.001
            && self.video.dof_mode == ui::DofMode::On && self.video.dof_autofocus {
            if let Some(hit) = self.crosshair_hit_world {
                self.dof_focus_target = self
                    .camera
                    .position
                    .distance(glam::Vec3::from_array(hit))
                    .clamp(32.0, 16_384.0);
            } else if let Some(world) = self.map_collision.as_mut() {
                use jka_movement::TraceWorld;
                let start = scene::jka_position(self.camera.position.to_array());
                let direction = scene::jka_position(self.camera.forward().to_array());
                let end = std::array::from_fn(|axis| start[axis] + direction[axis] * 16_384.0);
                let result = world.trace(jka_movement::TraceQuery {
                    start,
                    mins: [0.0; 3],
                    maxs: [0.0; 3],
                    end,
                    pass_entity: -1,
                    mask: 0x1 | 0x1000,
                });
                let hit = glam::Vec3::from_array(scene::render_position(result.end));
                self.dof_focus_target = self.camera.position.distance(hit).clamp(32.0, 16_384.0);
            }
        }
        for stamp in deformation_stamps {
            crate::surface_deformation::trace_stamp(stamp);
            self.render_command(RenderCommand::AddSurfaceDeformation(stamp));
        }
        // Read-only bridge: accepted events are drained in delivery order; only
        // clone playerstate ~60 Hz, never per render frame. All Rhai work is
        // performed by the extension worker, not App::tick.
        let extension_events = self.game_session.as_mut()
            .map(|session| std::mem::take(&mut session.extension_events))
            .unwrap_or_default();
        self.extensions.queue_events(extension_events);
        if self.extensions.wants_frame(now) {
            let state = self.game_session.as_ref()
                .filter(|session| session.phase == SessionPhase::Playing)
                .map(|session| crate::extensions::GameStateSnapshot {
                    presented: session.presented_player_state()
                        .filter(|ps| ps.field_i32("clientNum") == session.client_game.presentation_client_num())
                        .cloned(),
                    authoritative: session.client_game.presentation_player_state().cloned(),
                    map_name: session.map_name.clone().unwrap_or_default(),
                    server_time: session.cgame_time,
                    viewer_client: session.client_game.presentation_client_num(),
                    is_live: session.live || session.local,
                    is_demo: !session.live && !session.local,
                    screen_size: self.window.as_ref().map_or([0, 0], |w| {
                        let size = w.inner_size();
                        [size.width, size.height]
                    }),
                    // Read only pending selection (not raw STAT_HOLDABLE_ITEM,
                    // which is a bg_itemlist index rather than a holdable tag).
                    inventory_jk2: self.live_input.is_jk2(),
                    selected_inventory: if (session.live || session.local)
                        && session.presented_player_state().is_some_and(|ps| {
                            ps.field_i32("pm_flags").unwrap_or(0) & 4096 == 0
                        })
                        && (session.local || self.net.as_ref().is_some_and(|net| {
                            Some(net.session().client_num()) == session.client_game.presentation_client_num()
                        })) { Some(self.live_input.inventory_select) } else { None },
                    selected_force: if (session.live || session.local)
                        && session.presented_player_state().is_some_and(|ps| {
                            ps.field_i32("pm_flags").unwrap_or(0) & 4096 == 0
                        })
                        && (session.local || self.net.as_ref().is_some_and(|net| {
                            Some(net.session().client_num()) == session.client_game.presentation_client_num()
                        })) { Some(self.live_input.force_select) } else { None },
                    // Never show the local weapon selection when following
                    // another player or during demo playback.
                    selected_weapon: if (session.live || session.local)
                        && !self.live_input.is_jk2()
                        && session.presented_player_state().is_some_and(|ps| {
                            ps.field_i32("pm_flags").unwrap_or(0) & 4096 == 0
                        })
                        && (session.local || self.net.as_ref().is_some_and(|net| {
                            Some(net.session().client_num()) == session.client_game.presentation_client_num()
                        })) { Some(self.live_input.weapon_select) } else { None },
                });
            self.extensions.submit_frame(now, state);
        }
        self.update_player_name_visibility(now);
        self.ensure_inline_instance_capacity();
        let snapshot_started = Instant::now();
        self.dispatch_photo_capture();
        if timed { self.hitch.pending.visibility = lap(); }
        let built = self.publish_snapshot_timed(timed);
        if timed {
            let t = &mut self.hitch.pending;
            let total = lap();
            t.scene_build = built;
            t.scene_publish = (total - built).max(0.0);
            t.scene_at = Some(Instant::now());
        }
        if let Some(export) = self.render_studio.export.as_mut() {
            export.app_cost(super::render_studio_profile::StudioAppCost::Snapshot,
                snapshot_started.elapsed().as_secs_f64() * 1000.0);
        }
        self.queue_demo_video_capture();
        self.tick_render_studio_export();

        let follow_name = self.current_follow_name();
        let game_timer = self.game_timer_text();
        let mini_scores = self.mini_scores_ui();
        let hud_score = self.hud_score_ui();
        let enemy_info = self.enemy_info_ui();
        let race_timer = self
            .game_session
            .as_ref()
            .and_then(|session| session.race_timer_ui.clone());
        let vote_line = self.vote_hud_line();
        let siege_hud = self.siege_hud_ui();
        let team_overlay = self.team_overlay_ui();
        // Flag carrier/status transitions and inventory pickups can change
        // without changing any other transient HUD widget. Test the precise
        // JK2 state instead of republishing the whole HUD every frame.
        let jk2_flags = self.jk2_flags_ui();
        let jk2_inventory = self.jk2_persistent_inventory_ui();
        let powerups = self.powerups_ui();
        self.update_speedometer(now);
        self.update_variometer();
        self.update_lagometer();
        if follow_name != self.follow_name_shown
            || game_timer != self.game_timer_shown
            || mini_scores != self.mini_scores_shown
            || hud_score != self.hud_score_shown
            || enemy_info != self.enemy_info_shown
            || race_timer != self.race_timer_shown
            || vote_line != self.vote_line_shown
            || siege_hud != self.siege_hud_shown
            || team_overlay != self.team_overlay_shown
            || jk2_flags != self.jk2_flags_shown
            || jk2_inventory != self.jk2_inventory_shown
            || powerups != self.powerups_shown
            || self.speedometer_ui != self.speedometer_shown
            || self.lagometer_ui != self.lagometer_shown
        {
            self.follow_name_shown = follow_name;
            self.game_timer_shown = game_timer;
            self.mini_scores_shown = mini_scores;
            self.hud_score_shown = hud_score;
            self.enemy_info_shown = enemy_info;
            self.race_timer_shown = race_timer;
            self.vote_line_shown = vote_line;
            self.siege_hud_shown = siege_hud;
            self.team_overlay_shown = team_overlay;
            self.jk2_flags_shown = jk2_flags;
            self.jk2_inventory_shown = jk2_inventory;
            self.powerups_shown = powerups;
            self.speedometer_shown = self.speedometer_ui.clone();
            self.lagometer_shown = self.lagometer_ui.clone();
            self.publish_transient_ui();
        }
        // The falling-death fade changes at up to 255 small alpha steps in
        // 1.5s. Rebuild only the transient UI on a changed alpha byte; the
        // normal high-FPS gameplay path never pays for this when not falling.
        if !self.game_session.as_ref().is_some_and(|session| session.phase == SessionPhase::Playing) {
            self.reset_falling_death();
        }
        let fall_alpha = self.falling_death_alpha_byte();
        let fall_active = self.falling_death.is_some();
        if fall_alpha != self.falling_death_fade_shown
            || fall_active != self.falling_death_active_shown
        {
            self.falling_death_fade_shown = fall_alpha;
            self.falling_death_active_shown = fall_active;
            self.publish_transient_ui();
        }
        self.tick_follow_fastest(now);

        let refresh_chat = !self.chat_lines.is_empty()
            && now.duration_since(self.last_chat_refresh) >= Duration::from_millis(250);
        if refresh_chat {
            let demo_now = self.current_demo_elapsed_ms(now);
            // Keep lines for the typing view (cg_chatHistoryTime), not just
            // while they are on screen (cg_chatFadeTime).
            let keep_s = self.chat_settings.history_time.max(self.chat_settings.fade_time).max(1.0);
            self.chat_lines
                .retain(|line| match (demo_now, line.demo_elapsed_ms) {
                    (Some(now_ms), Some(created_ms)) => now_ms - created_ms < f64::from(keep_s) * 1000.0,
                    _ => now.saturating_duration_since(line.created) < Duration::from_secs_f32(keep_s),
                });
            self.last_chat_refresh = now;
        }
        let refresh_center = self.center_print.is_some()
            && now.duration_since(self.last_center_refresh) >= Duration::from_millis(50);
        if refresh_center {
            let demo_now = self.current_demo_elapsed_ms(now);
            if self.center_print.as_ref().is_some_and(|print| {
                match (demo_now, print.demo_elapsed_ms) {
                    (Some(now_ms), Some(created_ms)) => now_ms - created_ms >= 3_000.0,
                    _ => now.saturating_duration_since(print.created) >= Duration::from_secs(3),
                }
            }) {
                self.center_print = None;
            }
            self.last_center_refresh = now;
        }
        // TaystJK does not fade notify rows: it stops drawing a row once its age
        // exceeds con_notifytime. Refresh lightly until that boundary passes so
        // expiration does not require rebuilding retained UI every frame.
        let notify_lifetime_ms = f64::from(self.console_notify_time) * 1000.0;
        let demo_now = self.current_demo_elapsed_ms(now);
        let notify_clock_active = self.console_notify.back().is_some_and(|line| {
            if notify_lifetime_ms < 0.0 {
                return false;
            }
            let age_ms = match (demo_now, line.demo_elapsed_ms) {
                (Some(now_ms), Some(created_ms)) => (now_ms - created_ms).max(0.0),
                _ => now.saturating_duration_since(line.created).as_secs_f64() * 1000.0,
            };
            age_ms <= notify_lifetime_ms + 100.0
        });
        let refresh_console_notify = notify_clock_active
            && now.duration_since(self.last_console_notify_refresh) >= Duration::from_millis(50);
        if refresh_console_notify {
            self.last_console_notify_refresh = now;
        }
        let refresh_demo_timeline = self.demo_playback_active()
            && (self.demo_scrub_dragging || self.demo_speed_dragging
                || now.saturating_duration_since(self.last_demo_timeline_refresh)
                    >= Duration::from_millis(16));
        if refresh_demo_timeline {
            self.last_demo_timeline_refresh = now;
        }
        self.tick_match_stats(now);
        self.tick_auto_demo();
        let refresh_chat_anim = self.tick_chat_anim(now);
        let refresh_killfeed = self.tick_killfeed(now);
        let refresh_models = self.tick_model_downloads(now);
        let refresh_scoreboard = self.tick_scoreboard_ui()
            || (refresh_models && self.scoreboard_should_show());
        if refresh_chat || refresh_center || refresh_console_notify || refresh_demo_timeline
            || refresh_killfeed || refresh_scoreboard || refresh_chat_anim
        {
            // Fade/timeline updates are intentionally isolated from retained UI.
            // This avoids cloning console/menu state and rebuilding unrelated HUD
            // geometry at render frequency.
            self.publish_transient_ui();
        }

        if self.video.draw_entities && self.world_visibility_debug_allowed() {
            self.rebuild_entity_markers();
        } else if self.entity_marker_cache.take().is_some() {
            self.render_command(RenderCommand::SetEntityMarkers(None));
        }
        self.tick_settings_update();
        self.tick_egui_menu();

        if self.config_dirty && self.last_config_write.elapsed() >= Duration::from_millis(250) {
            self.queue_config_save();
        }
        if timed { self.hitch.pending.ui_tail = lap(); }
        if timed || app_ticks { self.hitch.pending.active = now.elapsed().as_secs_f32() * 1000.0; }
        if main_split { self.hitch.add_main_stages(); }
    }

    fn sync_coastal_debug(&mut self) {
        let mode = self.coastal_debug_mode;
        let job = self
            .prepared_map_cache
            .as_ref()
            .and_then(|cache| cache.map.coastal_bathymetry.as_ref())
            .cloned();
        let pointer = job
            .as_ref()
            .map_or(0, |job| std::sync::Arc::as_ptr(job) as usize);
        let status = job.as_ref().map_or(2, |job| job.debug_status_tag());
        let key = (pointer, status, mode);
        if self.coastal_debug_sent == Some(key) {
            return;
        }
        let (mesh, lines) = if mode == 0 {
            (None, Vec::new())
        } else if let Some(job) = job {
            job.request_bake();
            job.debug_view(mode, &self.promoted_oceans)
        } else {
            (
                None,
                vec!["No coastal geometry job for this map (enable ocean and load a BSP with promoted water).".into()],
            )
        };
        self.coastal_debug_sent = Some(key);
        self.render_command(RenderCommand::SetCoastalDebugMesh(mesh));
        for line in lines {
            self.push_console_line(line);
        }
    }

    /// `r_riverPromotionDebug`: sends the loaded map's river analysis once per map or change.
    fn sync_river_debug(&mut self) {
        use crate::scene::river_promotion::debug;
        let on = self.river_promotion_debug;
        let rivers = self.prepared_map_cache.as_ref()
            .map(|cache| (std::sync::Arc::clone(&cache.map.river_debug), cache.map.river_promotion_mode));
        let key = (rivers.as_ref().map_or(0, |(rivers, _)| std::sync::Arc::as_ptr(rivers) as usize), on);
        if self.river_debug_sent == Some(key) || on && rivers.is_none() {
            return;
        }
        let shown = rivers.filter(|_| on);
        let mesh = shown.as_ref().and_then(|(rivers, _)| debug::mesh(rivers));
        self.render_command(RenderCommand::SetRiverDebugMesh(mesh));
        if let Some((rivers, mode)) = shown {
            if mode == 0 {
                self.push_console_line("^3This map was loaded with its own rivers:^7 set r_rivers 1 or 2, then vid_restart.".to_owned());
            } else {
                for line in debug::describe(&rivers) {
                    self.push_console_line(line);
                }
            }
        }
        self.river_debug_sent = Some(key);
    }

    /// Promoted water switched on for a map uploaded without its pools: the renderer builds them in the background from
    /// the prepared map and answers with `UserEvent::OceanPrepared`.
    fn sync_ocean(&mut self) {
        use super::display::OceanBuild;
        if self.applied_ocean || !self.video.ocean || self.ocean_build != OceanBuild::Idle
            || self.loading.is_some() || self.shader_remap_upload || self.loaded_map_prepare_options().is_none() {
            return;
        }
        let Some(map) = self.prepared_map_cache.as_ref().map(|cache| std::sync::Arc::clone(&cache.map)) else { return };
        self.ocean_build = OceanBuild::Requested;
        self.render_command(RenderCommand::PrepareOcean(map));
    }

    /// The loaded map now is what it would have been, loaded with the ocean on.
    pub(in crate::app) fn finish_ocean_build(&mut self, map_hash: u64, result: Result<crate::runtime::OceanPrepared, String>) {
        use super::display::OceanBuild;
        if self.ocean_build != OceanBuild::Requested { return; }
        let Some(cache) = self.prepared_map_cache.as_mut().filter(|cache| cache.map.map_hash == map_hash) else {
            self.ocean_build = OceanBuild::Idle;
            return;
        };
        match result {
            Ok(prepared) => {
                let map = std::sync::Arc::make_mut(&mut cache.map);
                map.coastal_bathymetry = prepared.coastal;
                let has_ocean = super::map_loading::prepared_map_has_ocean_surface(map);
                cache.prepare_options.ocean = true;
                self.latest_prepare_options.ocean = true;
                self.applied_ocean = true;
                self.ocean_build = OceanBuild::Idle;
                self.promoted_oceans = prepared.promoted;
                self.coastal_debug_sent = None;
                self.shader_promotion.set_ocean_prepared(has_ocean);
            }
            Err(error) => {
                self.ocean_build = OceanBuild::Failed;
                self.push_console_line(format!("^3Promoted water needs this map loaded again:^7 {error}. Press Apply or run vid_restart."));
            }
        }
        self.egui_repaint_requested = true;
        self.publish_ui();
    }

    /// `r_reef` switched on for a map uploaded without a reef: the renderer builds it in the background from the
    /// prepared map, once the map has its water.
    fn sync_reef(&mut self) {
        if self.applied_reef || !self.video.ocean || !self.video.ocean_settings.reef.enabled()
            || self.loading.is_some() || !self.applied_ocean || self.loaded_map_prepare_options().is_none() {
            return;
        }
        let Some(map) = self.prepared_map_cache.as_ref().map(|cache| std::sync::Arc::clone(&cache.map)) else { return };
        self.applied_reef = true;
        self.render_command(RenderCommand::PrepareReef(map));
    }

    /// Hands the renderer the loaded map's shore bed for the coast effects.
    fn sync_shore_source(&mut self) {
        let source = self.prepared_map_cache.as_ref()
            .and_then(|c| c.map.coastal_bathymetry.as_ref())
            .map(|job| std::sync::Arc::clone(&job.upstream_shore));
        let key = source.as_ref().map_or(0, |s| std::sync::Arc::as_ptr(s) as usize);
        if self.shore_source_sent == Some(key) { return; }
        self.shore_source_sent = Some(key);
        self.render_command(RenderCommand::SetShoreSource(source));
    }
}
