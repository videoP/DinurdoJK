//! Session advance.
use crate::app::{
    event_debug, event_workers, local_player_alpha, playerstate_vec3, race_ghost,
    attacker_damage_transition, rendering_spectator_third_person, rendering_third_person, scene, snapshot_discontinuity,
    snapshot_owns_playerstate_events, Arc,
    ClientFramePerf, DemoAdvance, DemoCameraSample, EventCheckDisposition, GameSession,
    Ghoul2PresentationView, Instant, LivePredictionFrame, PlayerPresentationInput, PresentedEntity,
    ProtocolSnapshot, SessionPhase, SpectatorCameraMode, SpectatorCameraSettings, ThirdPersonSettings,
    TransientLight,
};

// Only used while r_fxCpuTrace=1. This runs on the client presentation thread;
// reporting is aggregated so println! cannot turn each 3,000-FPS frame into an
// I/O benchmark. All timings cover the actual FX client interval, not GPU FX.
#[derive(Default)]
struct FxCpuTraceWindow {
    since: Option<Instant>,
    frames: u32,
    sum: [f64; 9],
    max: [f64; 9],
    draw_count: u64,
    light_count: u64,
    mesh_count: u64,
    end_frame_draw_count: u64,
    extras_draw_count: u64,
}

std::thread_local! {
    static FX_CPU_WINDOW: std::cell::RefCell<FxCpuTraceWindow> =
        std::cell::RefCell::new(FxCpuTraceWindow::default());
}

fn report_fx_cpu_trace(times: [f64; 9], draws: usize, lights: usize, meshes: usize, end_frame_draws: usize, extras_draws: usize) {
    FX_CPU_WINDOW.with(|slot| {
        let mut window = slot.borrow_mut();
        window.frames += 1;
        for (i, elapsed) in times.into_iter().enumerate() {
            window.sum[i] += elapsed;
            window.max[i] = window.max[i].max(elapsed);
        }
        window.draw_count += draws as u64;
        window.light_count += lights as u64;
        window.mesh_count += meshes as u64;
        window.end_frame_draw_count += end_frame_draws as u64;
        window.extras_draw_count += extras_draws as u64;
        let elapsed = window.since.get_or_insert_with(Instant::now).elapsed();
        if elapsed < std::time::Duration::from_secs(1) { return; }
        let frames = f64::from(window.frames);
        println!(
            "[JKA FX CPU] frames={} avg_ms[present={:.4} requests={:.4} end_frame={:.4} extras={:.4} promotion={:.4} output={:.4}] inner_avg_ms[tick={:.4} marks={:.4} immediate={:.4}] max_ms[present={:.4} requests={:.4} end_frame={:.4} extras={:.4} promotion={:.4} output={:.4}] avg_draws={:.2} avg_lights={:.2} avg_meshes={:.2} source_draws[end_frame={:.2} extras={:.2}]",
            window.frames,
            window.sum[0]/frames, window.sum[1]/frames, window.sum[2]/frames,
            window.sum[3]/frames, window.sum[4]/frames, window.sum[5]/frames,
            window.sum[6]/frames, window.sum[7]/frames, window.sum[8]/frames,
            window.max[0], window.max[1], window.max[2],
            window.max[3], window.max[4], window.max[5],
            window.draw_count as f64 / frames,
            window.light_count as f64 / frames,
            window.mesh_count as f64 / frames,
            window.end_frame_draw_count as f64 / frames,
            window.extras_draw_count as f64 / frames,
        );
        *window = FxCpuTraceWindow::default();
    });
}

impl GameSession {
    pub(in crate::app) fn advance(
        &mut self,
        now: Instant,
        third_person: ThirdPersonSettings,
        spectator_camera: SpectatorCameraSettings,
        first_person_lightsaber: bool,
        debug_events: u8,
        event_workers_enabled: bool,
        ghoul2_view: Option<Ghoul2PresentationView>,
        rt_rigid_casters_enabled: bool,
        blob_shadow_settings: crate::ui::PlayerBlobShadowSettings,
    ) -> Result<(DemoAdvance, DemoCameraSample), String> {
        if self.phase != SessionPhase::Playing {
            return Err("DEMO PLAYBACK ADVANCED BEFORE MAP LOAD".to_owned());
        }
        let presentation_time_ms = self
            .timeline
            .ok_or_else(|| "DEMO PLAYBACK CLOCK WAS NOT INITIALIZED".to_owned())?
            .target_time_ms(now);
        let target_server_time = presentation_time_ms.floor() as i32;
        self.advance_to_with_prediction(
            target_server_time,
            presentation_time_ms,
            third_person,
            spectator_camera,
            first_person_lightsaber,
            debug_events,
            event_workers_enabled,
            ghoul2_view,
            rt_rigid_casters_enabled,
            blob_shadow_settings,
            false,
            None,
            None,
        )
    }

    pub(in crate::app) fn advance_to(
        &mut self,
        target_server_time: i32,
        view_angles: [f32; 3],
        third_person: ThirdPersonSettings,
        spectator_camera: SpectatorCameraSettings,
        first_person_lightsaber: bool,
        debug_events: u8,
        event_workers_enabled: bool,
        ghoul2_view: Option<Ghoul2PresentationView>,
        rt_rigid_casters_enabled: bool,
        blob_shadow_settings: crate::ui::PlayerBlobShadowSettings,
    ) -> Result<(DemoAdvance, DemoCameraSample), String> {
        self.advance_to_with_prediction(
            target_server_time,
            f64::from(target_server_time),
            third_person,
            spectator_camera,
            first_person_lightsaber,
            debug_events,
            event_workers_enabled,
            ghoul2_view,
            rt_rigid_casters_enabled,
            blob_shadow_settings,
            false,
            None,
            Some(PlayerPresentationInput::Local(view_angles)),
        )
    }

    /// Commit authoritative snapshots and their server-command side effects before presentation.
    fn advance_snapshot_phase(&mut self, target_server_time: i32, no_predict: bool) -> Result<bool, String> {
        // CG_ProcessSnapshots: with no nextSnap, try to read one before
        // deciding to extrapolate. Live snapshots arrive between frames.
        if self.next_snapshot.is_none() {
            self.next_snapshot = self.read_next_snapshot()?;
            if self.next_snapshot.is_some() {
                self.client_game
                    .set_next_snapshot(self.next_snapshot.as_ref())?;
            }
        }

        self.player_presenter.prepare_physics_reference(&self.client_game);
        let mut camera_teleported = false;
        while self
            .next_snapshot
            .as_ref()
            .is_some_and(|snapshot| target_server_time >= snapshot.server_time)
        {
            if crate::cgame::player_presenter::physics_reference_enabled() {
                for command in self.client_game.drain_ghoul2_commands() {
                    self.player_presenter.physics_reference_command(command);
                    self.player_presenter.apply_ghoul2_server_command(command);
                }
                self.player_presenter.advance_physics_reference(&self.client_game, &self.siege_classes, target_server_time);
            }
            if let (Some(current), Some(next)) = (&self.current_snapshot, &self.next_snapshot) {
                camera_teleported |= snapshot_discontinuity(current, next);
                // CG_TransitionPlayerState -> CG_DamageFeedback -> cg.attackerTime.
                // Server damageEvent/count already exist in our protocol PlayerState.
                if attacker_damage_transition(&current.player_state, &next.player_state) {
                    self.attacker_damage_seen = true;
                    if !self.seeking_demo {
                        crate::extensions::enqueue_damage(
                            &mut self.extension_events, &mut self.extension_last_damage,
                            &next.player_state, next.server_time,
                        );
                    }
                }
                // TaystJK CG_TransitionSnapshot: when client-side movement
                // prediction does not own the presented playerState, committed
                // snapshots must drive CG_TransitionPlayerState themselves.
                // PMF_FOLLOW is especially important here: Predictor::predict
                // intentionally returns no predicted state while spectating a
                // player, so otherwise their predictable EV_JUMP / EV_FALL /
                // step events never reach the shared event/audio path.
                if snapshot_owns_playerstate_events(
                    self.live,
                    self.local,
                    no_predict,
                    self.client_game.synchronous_clients(),
                    &next.player_state,
                ) {
                    self.client_game.transition_snapshot_player_state(
                        &next.player_state,
                        &current.player_state,
                        next.server_time,
                    )?;
                } else {
                    // OpenJK uses prediction to dispatch these events. Stage
                    // each authoritative G_AddEvent transition until that
                    // CG_TransitionPlayerState call: a render frame may skip
                    // several snapshots or replay no movement command.
                    self.client_game.queue_snapshot_playerstate_external_event(
                        &next.player_state,
                        &current.player_state,
                        next.server_time,
                        (current.snap_flags ^ next.snap_flags) & crate::cgame::SNAPFLAG_SERVERCOUNT != 0,
                    );
                }
            }
            self.client_game.transition_snapshot(target_server_time)?;
            self.current_snapshot = self.next_snapshot.take();
            self.next_snapshot = self.read_next_snapshot()?;
            self.client_game
                .set_next_snapshot(self.next_snapshot.as_ref())?;
            self.player_presenter.prepare_physics_reference(&self.client_game);
        }

        // CG_ExecuteNewServerCommands runs before entity presentation. In
        // OpenJK, reliable ircg/rcg commands mutate Ghoul2 instances before
        // CG_AddPacketEntities sees the corresponding body/respawn state.
        for command in self.client_game.drain_ghoul2_commands() {
            self.player_presenter.physics_reference_command(command);
            self.player_presenter.apply_ghoul2_server_command(command);
        }
        self.player_presenter.advance_physics_reference(&self.client_game, &self.siege_classes, target_server_time);
        for action in self.client_game.drain_audio_server_actions() {
            if let Some(sound) = self.sound_presenter.as_mut() {
                match action {
                    crate::cgame::CgameServerAction::KillLoopSounds { entities } => {
                        for entity in entities {
                            sound.kill_looping_sound(entity);
                        }
                    }
                    crate::cgame::CgameServerAction::RestartMapMusic => {
                        sound.restart_map_music(&self.client_game);
                    }
                    _ => unreachable!("drain_audio_server_actions returned a non-audio action"),
                }
            }
        }

        Ok(camera_teleported)
    }

    /// `predict` is CG_PredictPlayerState: given this frame's snap/nextSnap it
    /// returns cg.predictedPlayerState plus the decaying view error.
    pub(in crate::app) fn advance_to_with_prediction(
        &mut self,
        target_server_time: i32,
        presentation_time_ms: f64,
        third_person: ThirdPersonSettings,
        spectator_camera: SpectatorCameraSettings,
        first_person_lightsaber: bool,
        debug_events: u8,
        event_workers_enabled: bool,
        ghoul2_view: Option<Ghoul2PresentationView>,
        rt_rigid_casters_enabled: bool,
        blob_shadow_settings: crate::ui::PlayerBlobShadowSettings,
        no_predict: bool,
        predict: Option<
            &mut dyn FnMut(
                &ProtocolSnapshot,
                Option<&ProtocolSnapshot>,
                &[PresentedEntity],
                [crate::cgame::PrivateDuelState; 2], // retained snap/nextSnap duel state
                &std::collections::BTreeMap<u16, Vec<u8>>, // current CGame gamestate
            ) -> Result<Option<LivePredictionFrame>, String>,
        >,
        input: Option<PlayerPresentationInput>,
    ) -> Result<(DemoAdvance, DemoCameraSample), String> {
        if self.grass_impacts.iter().any(|e| e.time_ms > target_server_time || target_server_time.saturating_sub(e.time_ms) >= crate::grass::interaction::IMPACT_HISTORY_MS) {
            Arc::make_mut(&mut self.grass_impacts).retain(|e| e.time_ms <= target_server_time && target_server_time.saturating_sub(e.time_ms) < crate::grass::interaction::IMPACT_HISTORY_MS);
        }
        if !self.snow_impacts.is_empty() {
            crate::weather::melt_impacts::expire(Arc::make_mut(&mut self.snow_impacts), target_server_time);
        }
        self.client_perf = ClientFramePerf::default();
        self.player_presenter.begin_perf_frame();
        self.player_presenter
            .set_rt_shadow_casters_enabled(rt_rigid_casters_enabled);
        self.player_presenter
            .begin_blob_shadow_frame(blob_shadow_settings);
        self.client_perf.ghoul2_skinning_mode = self.player_presenter.skinning_mode();
        let snapshot_started = Instant::now();
        let current_time = self
            .current_snapshot
            .as_ref()
            .map(|snapshot| snapshot.server_time)
            .ok_or_else(|| "DEMO HAS NO CURRENT SNAPSHOT".to_owned())?;
        // Live cl.serverTime can trail the newest snapshot right after the
        // first one or a time reset; CG_ProcessSnapshots simply holds there.
        let target_server_time = if self.live {
            target_server_time.max(current_time)
        } else {
            target_server_time
        };
        let presentation_time_ms = if self.live {
            presentation_time_ms.max(f64::from(current_time))
        } else {
            presentation_time_ms
        };
        if target_server_time < current_time {
            return Err(format!(
                "DEMO REVERSE/SEEK REQUIRES CHECKPOINT RESTORE: target {target_server_time} < current snapshot {current_time}"
            ));
        }

        if let (Some(current), Some(next)) = (&self.current_snapshot, &self.next_snapshot) {
            if next.server_time < current.server_time {
                return Err(format!(
                    "DEMO SERVER TIME WENT BACKWARDS: message {} time {} after message {} time {}",
                    next.message_num, next.server_time, current.message_num, current.server_time
                ));
            }
        }

        let camera_teleported = self.advance_snapshot_phase(target_server_time, no_predict)?;

        // FX_AdjustTime: effects spawned by this frame's events and entities
        // start at cg.time.
        self.weapon_fx.begin_frame(target_server_time);
        let combat_visibility_changed = self.weapon_fx.set_hidden_combat_owners(self.client_game.hidden_combat_owners());
        if self.weapon_fx.sync_duel_scope(self.client_game.presentation_duel()) || combat_visibility_changed {
            self.player_presenter.clear_physics_gibs();
        }
        self.presented_entities = self.client_game.present_entities_at_with_smoothing(
            presentation_time_ms, crate::cgame::remote_smoothing::mode() == 1)?;
        // Studio "Hide other players": drop other clients before any
        // presentation, so their bodies, sabers, shadows and sounds all go.
        if let Some(keep) = self.studio_visible_players.as_ref() {
            self.presented_entities.retain(|e| e.entity_type != crate::cgame::ET_PLAYER
                || usize::from(e.number) >= crate::strafe_trail::MAX_CLIENTS || keep.contains(&e.number));
        }
        // TaystJK registers EF_PERMANENT baselines independently of the
        // snapshot stream. Include them before Pmove/CG_BuildSolidList so a
        // server misc_bsp's solid ET_MOVER is predicted as well as rendered.
        // The current snapshot wins when it contains the same entity number.
        // Remote smoothing below only changes player presentation, never the
        // authoritative mover states used for prediction.
        crate::cgame::append_permanent_entities(
            &mut self.presented_entities,
            &self.permanent_entities,
            target_server_time,
        );
        let duel_states = [self.current_snapshot.as_ref(), self.next_snapshot.as_ref()]
            .map(|snapshot| snapshot.map_or_else(crate::cgame::PrivateDuelState::default,
                |snapshot| self.client_game.private_duel_state_for_snapshot(snapshot)));
        let predicted = match (predict, self.current_snapshot.as_ref()) {
            (Some(predict), Some(current)) => predict(
                current,
                self.next_snapshot.as_ref(),
                &self.presented_entities,
                duel_states,
                self.client_game.configstrings(),
            )?,
            _ => None,
        };
        if let Some(prediction) = &predicted {
            // CG_AddPacketEntities runs after prediction and skips EF_NODRAW.
            if !prediction.hidden_entities.is_empty() {
                self.presented_entities.retain(|e| !prediction.hidden_entities.contains(&e.number));
            }
            // TaystJK CG_AddPacketEntities: "add the vehicle I'm riding first",
            // converted from cg.predictedVehicleState.
            if let Some(vehicle) = &prediction.vehicle {
                self.client_game.present_predicted_vehicle(
                    &mut self.presented_entities, &prediction.display, vehicle,
                );
            }
            // trap->FX_PlayEffectID / trap->S_StartSound from predicted
            // vehicle Pmove (PM_VehicleImpact iImpactFX, FighterNPC soundHyper).
            if !self.seeking_demo {
                for event in &prediction.vehicle_events {
                    match event {
                        crate::net::PredictedVehicleEvent::Effect { name, origin, dir } => {
                            self.weapon_fx.play_predicted_effect(name, *origin, *dir);
                        }
                        crate::net::PredictedVehicleEvent::Sound { name, entity, channel, origin } => {
                            let Some(sound) = self.sound_presenter.as_mut() else { continue };
                            let Ok(entity) = u16::try_from(*entity) else { continue };
                            let position = origin.or_else(|| prediction.vehicle.as_ref()
                                .filter(|vehicle| vehicle.field_i32("clientNum") == Some(i32::from(entity)))
                                .and_then(|vehicle| vehicle.field_vec3("origin")))
                                .unwrap_or([0.0; 3]);
                            sound.play_entity_sound(name, entity, *channel, position, origin.is_some());
                        }
                    }
                }
            }
            // Only recorded commands commit predictable events or other discrete state.
            // Unsent render Pmove can never dispatch one-shot audio/effects.
            let now = &prediction.committed;
            let before = &prediction.previous_committed;
            if attacker_damage_transition(before, now) {
                self.attacker_damage_seen = true;
                if !self.seeking_demo {
                    crate::extensions::enqueue_damage(
                        &mut self.extension_events, &mut self.extension_last_damage,
                        now, target_server_time,
                    );
                }
            }
            self.client_game.transition_predicted_player_state(
                now,
                before,
                target_server_time,
            )?;
        }
        // If prediction yielded no committed state (e.g. exhausted command
        // backup, startup or a prediction error), server external events must
        // still be heard. Both paths use the same CGame event dispatcher.
        self.client_game.flush_snapshot_playerstate_external_events()?;
        // Prediction/pmove has already consumed the authoritative entity slice.
        // Only now replace REMOTE visual poses, so collision traces, prediction,
        // usercmds, and gameplay events never inherit an artificial buffer delay.
        // Demos and native modes 0/1 take no history-sampling path.
        if self.live && matches!(crate::cgame::remote_smoothing::mode(), 2..=5) {
            let now = Instant::now();
            self.remote_smoothing.prime(
                self.current_snapshot.as_ref(), self.next_snapshot.as_ref(),
                &self.live_snapshots,
            );
            self.remote_smoothing.apply(presentation_time_ms, now, &mut self.presented_entities);
            self.remote_smoothing.report_if_enabled(now);
        }
        if self.live && crate::cgame::remote_smoothing::mode() <= 1 {
            self.remote_smoothing.report_if_enabled(Instant::now());
        }
        let sample = self
            .update_presented_player_state(
                presentation_time_ms,
                target_server_time,
                camera_teleported,
                predicted.as_ref(),
                input,
            )
            .ok_or_else(|| "DEMO CURRENT SNAPSHOT HAS NO CAMERA PLAYERSTATE".to_owned())?;
        self.client_perf.snapshot_ms = snapshot_started.elapsed().as_secs_f64() * 1000.0;

        // CG_AddEntities adds cg.predictedPlayerEntity separately from packet
        // entities. Audio has the same ownership rule: the local/followed
        // player's loops and entity position must still exist even though
        // present_entities() intentionally skips that packet entity.
        let followed_entity = self
            .presented_player_state()
            .and_then(crate::cgame::presented_player_state_entity);
        self.audio_followed_entity.clone_from(&followed_entity);

        // Presentation needs a renderer view before App::apply_demo_camera runs.
        // First person can use this frame's exact sampled eye immediately. Third
        // person needs collision/orbit state owned by App, so it uses the previous
        // rendered third-person camera as a one-frame hint. Never reuse that hint
        // across a teleport/snapshot discontinuity.
        // `sample` is still sourced from the snapshot playerState in demos even
        // when presentation has detached from that player. Keep camera mode and
        // first-person body ownership separate: fake-follow and freecam must not
        // hide the recorder merely because its playerState supplied the sample.
        let presentation_client = self.client_game.presentation_client_num();
        let sample_owns_camera = presentation_client == Some(sample.client_num);
        let sample_third_person = if self.live && sample.following {
            rendering_spectator_third_person(
                spectator_camera.mode, first_person_lightsaber, sample.policy.weapon,
            )
        } else if let Some(mode) = self.demo_spectator_camera_mode {
            if self.studio_camera_active {
                // Studio owns an explicitly authored camera; cg_fpls must not
                // silently change a cinematic first-person follow shot.
                mode != SpectatorCameraMode::FirstPerson
            } else {
                rendering_spectator_third_person(mode, first_person_lightsaber, sample.policy.weapon)
            }
        } else {
            rendering_third_person(third_person, first_person_lightsaber, sample.policy)
        };
        let mut ghoul2_view = if let Some(view) = self.studio_presentation_view {
            Some(view)
        } else if self.app_camera_view {
            ghoul2_view
        } else if sample.teleported {
            None
        } else if !sample_third_person {
            ghoul2_view.map(|view| {
                let yaw = sample.view_angles[1].to_radians();
                let pitch = -sample.view_angles[0].to_radians();
                let (sy, cy) = yaw.sin_cos();
                let (sp, cp) = pitch.sin_cos();
                view.with_pose(sample.eye_position, [cy * cp, sp, -sy * cp])
            })
        } else {
            ghoul2_view
        };
        self.entity_presenter.update_md3_lod_view(ghoul2_view);
        self.entity_presenter.update_entity_area_mask(
            if self.studio_presentation_view.is_some() { None }
            else { self.current_snapshot.as_ref().map(|snapshot| snapshot.area_mask) },
        );
        let audio_started = Instant::now();
        let audio_eye = scene::jka_position(sample.eye_position);
        let sound = self.sound_presenter.as_ref().filter(|_| !self.suppress_audio);
        let bsp_audio_enabled = sound.is_some_and(|sound| sound.underwater_enabled());
        // OpenJK PM_WaterEvents samples the bottom hull for EV_WATER_TOUCH.
        // Probe just above the sole and share river occupancy with player fire.
        let foot = [sample.native_origin[0], sample.native_origin[1], sample.native_origin[2] - 22.0];
        let reactions = crate::ninja_fire_reactions::enabled();
        let river_contact = if sound.is_some() || reactions || crate::ninja_fire_debug::player_id().is_some()
            || crate::river_runtime::contact_rivers_present()
        {
            crate::river_runtime::listener_water_contact(audio_eye, foot)
        } else {
            None
        };
        if let Some(view) = &mut ghoul2_view {
            view.in_surface_water |= river_contact.is_some_and(|water| water.camera);
        }
        let mut in_lava = false;
        if reactions {
            // The foot probe of a thick fluid says which fluid it is.
            in_lava = self.player_presenter.in_bsp_lava(foot) || river_contact.and_then(|contact| contact.thick_splash())
                .is_some_and(|(kind, _)| kind == crate::river_runtime::FluidKind::Lava);
            let signals = followed_entity.as_ref().filter(|_| sample_owns_camera).map(|entity| crate::ninja_fire_reactions::Signals {
                lava: in_lava,
                water: !in_lava && (self.player_presenter.audio_listener_in_bsp_water(foot)
                    || river_contact.is_some_and(|contact| contact.foot)),
                ..crate::cgame::player_presenter::effects::fire_reaction_signals(entity, target_server_time)
            });
            crate::ninja_fire_reactions::observe(target_server_time, signals);
        }
        let fire_id = if sample_owns_camera && jka_ninja::INCLUDED {
            crate::ninja_fire_debug::pose_id()
        } else {
            None
        };
        let bsp_eye_wet = (bsp_audio_enabled || fire_id.is_some())
            && self.player_presenter.audio_listener_in_bsp_water(audio_eye);
        let river_present = crate::river_runtime::audio_rivers_present();
        // A client-only spawned fluid cannot issue the server's G_PlayEffect
        // event. Use the existing nonblocking foot readback and emit the same
        // named EFX locally, once on entry. Missing samples are not exits.
        let local_thick_fx = sample_owns_camera
            && !sample.following && !sample.teleported && !self.seeking_demo
            && !self.suppress_audio;
        if !local_thick_fx {
            self.thick_fluid_contact = None;
        } else if !crate::river_runtime::contact_rivers_present() {
            // Outside any candidate fluid domain, arm the next entry.
            self.thick_fluid_contact = Some((sample.client_num, None));
        } else if let Some(contact) = river_contact {
            let splash = contact.thick_splash();
            let kind = splash.map(|(kind, _)| kind);
            let previous = self.thick_fluid_contact.replace((sample.client_num, kind));
            if let Some((kind, mut origin)) = splash {
                if previous.is_some_and(|(client, old)| client == sample.client_num && old != Some(kind)) {
                    origin[2] += 1.0;
                    let name = match kind {
                        crate::river_runtime::FluidKind::Slime => "env/acid_splash",
                        crate::river_runtime::FluidKind::Lava => "env/lava_splash",
                        crate::river_runtime::FluidKind::Water => unreachable!("thick contact only"),
                    };
                    self.weapon_fx.player_fx(&crate::cgame::player_presenter::PlayerFxRequest::EffectDir {
                        name: name.to_owned(), origin, dir: [0.0, 0.0, 1.0],
                    });
                }
            }
        }
        self.ninja_fire_river_wet = fire_id.and_then(|id| {
            if !river_present || sample.teleported || self.seeking_demo {
                return None;
            }
            // Bridge gaps between asynchronous reads only for the same wearer.
            river_contact.map(|water| (id, sample.client_num, water)).or_else(|| {
                self.ninja_fire_river_wet.filter(|&(old_id, client, _)| {
                    old_id == id && client == sample.client_num
                })
            })
        });
        let fire_river = self.ninja_fire_river_wet.map(|(_, _, water)| water);
        let fire_submerged = fire_id.is_some() && !in_lava
            && (bsp_eye_wet || fire_river.is_some_and(|water| water.eye));
        let bsp_foot_wet = (fire_id.is_some() || (sound.is_some() && river_contact.is_some()))
            && self.player_presenter.audio_listener_in_bsp_water(foot);
        let cut_fire_wind = fire_id.is_some() && (fire_submerged || bsp_foot_wet
            || fire_river.is_some_and(|water| water.foot || water.camera));
        if !self.suppress_audio {
            if let Some(sound) = &mut self.sound_presenter {
                sound.update_river_foot_contact(river_contact.map(|water| water.foot), river_contact.is_some() && bsp_foot_wet,
                    sample.native_origin, sample.client_num as u16,
                    sample.teleported || self.seeking_demo || sample.following || !river_present);
                sound.update_loops(
                    &self.client_game,
                    &self.siege_classes,
                    &self.presented_entities,
                    followed_entity.as_ref(),
                    sample.client_num as u16,
                    audio_eye,
                    target_server_time,
                    self.presented_player_state.as_ref(),
                    sample.teleported || self.seeking_demo,
                );
                // The listener, sound positions and announcer are placed once
                // a frame after the camera is final (App::tick_demo_playback, live and demo:
                // OpenJK S_Respatialize at cg.refdef.vieworg/viewaxis). Placing
                // them here too, at the eye, moved the listener between eye
                // and third-person camera on every call: each voice's pan
                // flipped every frame, heard as crackle at low s_separation.
            }
        }
        self.client_perf.audio_ms += audio_started.elapsed().as_secs_f64() * 1000.0;

        let events_started = Instant::now();
        // OpenJK's cg_debugEvents only prints accepted CG_EntityEvent cases.
        // Keep level 1 similarly compact; level 2 additionally explains why
        // candidate events were suppressed by CG_CheckEvents.
        let traces = self.client_game.drain_event_check_traces();
        for trace in &traces {
            match trace.disposition {
                EventCheckDisposition::Duplicate => {
                    self.event_suppressed_duplicate =
                        self.event_suppressed_duplicate.saturating_add(1);
                }
                EventCheckDisposition::Zero => {
                    self.event_suppressed_zero = self.event_suppressed_zero.saturating_add(1);
                }
                EventCheckDisposition::Accepted | EventCheckDisposition::NoEvent => {}
            }
        }
        if debug_events >= 2 {
            for trace in &traces {
                if let Some(line) = event_debug::trace_line(trace) {
                    self.push_event_debug_line(line);
                }
            }
        }

        let event_count = self.client_game.presentation_event_count();
        if event_workers_enabled && event_count > 1 {
            let queued_events = self.client_game.drain_presentation_events();
            let sound_prep = self
                .sound_presenter
                .as_ref()
                .map(crate::cgame::sound_presenter::SoundPresenter::prep_data);
            let fx_assets = self.weapon_fx.event_assets();
            let prepared_batch = event_workers::prepare_batch(
                queued_events,
                &self.client_game,
                &self.siege_classes,
                sound_prep,
                fx_assets,
                true,
            );
            self.client_perf.event_prepare_ms = prepared_batch.stats.wall_ms;
            self.client_perf.event_worker_jobs = prepared_batch.stats.jobs;
            self.client_perf.event_worker_threads = prepared_batch.stats.pool_threads;
            self.client_perf.event_worker_parallel = prepared_batch.stats.parallel;

            let prepared_events = prepared_batch.events;
            if !self.suppress_audio {
                if let Some(sound_presenter) = self.sound_presenter.as_mut() {
                    let decode_jobs = sound_presenter.stage_prepared_asset_decodes(
                        prepared_events
                            .iter()
                            .filter(|prepared| {
                                target_server_time.saturating_sub(prepared.event.server_time) <= 250
                            })
                            .filter_map(|prepared| prepared.sound.as_ref()),
                        &self.client_game,
                        &self.siege_classes,
                    );
                    let decoded = event_workers::decode_sound_batch(decode_jobs, true);
                    self.client_perf.event_sound_decode_ms = decoded.stats.wall_ms;
                    self.client_perf.event_sound_decode_jobs = decoded.stats.jobs;
                    self.client_perf.event_sound_decode_parallel = decoded.stats.parallel;
                    sound_presenter.queue_predecoded_assets(decoded.results);
                } else {
                    self.client_perf.event_sound_decode_ms = 0.0;
                    self.client_perf.event_sound_decode_jobs = 0;
                    self.client_perf.event_sound_decode_parallel = false;
                }
            } else {
                self.client_perf.event_sound_decode_ms = 0.0;
                self.client_perf.event_sound_decode_jobs = 0;
                self.client_perf.event_sound_decode_parallel = false;
            }

            for prepared in prepared_events {
                self.dispatch_prepared_event(prepared, target_server_time, debug_events);
            }
        } else {
            // Exact single-thread baseline: no temporary batch allocation. The
            // same pure preparation functions run inline, then side effects are
            // applied immediately in receive-queue order.
            let mut prep_ms = 0.0;
            let mut jobs = 0u32;
            while let Some(event) = self.client_game.pop_presentation_event() {
                let sound_prep = self
                    .sound_presenter
                    .as_ref()
                    .map(crate::cgame::sound_presenter::SoundPresenter::prep_data);
                let fx_assets = self.weapon_fx.event_assets();
                let prep_started = Instant::now();
                let prepared = event_workers::prepare_inline(
                    event,
                    &self.client_game,
                    &self.siege_classes,
                    sound_prep,
                    fx_assets,
                );
                prep_ms += prep_started.elapsed().as_secs_f64() * 1000.0;
                jobs = jobs.saturating_add(1);
                self.dispatch_prepared_event(prepared, target_server_time, debug_events);
            }
            self.client_perf.event_prepare_ms = prep_ms;
            self.client_perf.event_worker_jobs = jobs;
            self.client_perf.event_worker_threads = 0;
            self.client_perf.event_worker_parallel = false;
            self.client_perf.event_sound_decode_ms = 0.0;
            self.client_perf.event_sound_decode_jobs = 0;
            self.client_perf.event_sound_decode_parallel = false;
        }
        self.player_presenter.size_skin_gore_hits();
        if !self.logged_entity_summary {
            let summary = self.client_game.summarize_entities();
            devprintln!(
                2,
                "DEMO ENTITY TYPES: total={} players={} npcs={} movers={} missiles={} items={} eventEntities={} other={}",
                summary.total,
                summary.players,
                summary.npcs,
                summary.movers,
                summary.missiles,
                summary.items,
                summary.event_entities,
                summary.other,
            );
            devprintln!(
                2,
                "DEMO GAME RULES: gametype={} weaponDisable=0x{:08x}",
                self.client_game.gametype(),
                self.client_game.weapon_disable_mask() as u32,
            );
            for entity in self
                .presented_entities
                .iter()
                .filter(|entity| entity.entity_type == crate::cgame::ET_PLAYER)
            {
                let client_num = entity
                    .state
                    .field_i32("clientNum")
                    .unwrap_or(i32::from(entity.number));
                if client_num < 0 {
                    continue;
                }
                match self
                    .client_game
                    .client_info(client_num as usize, &self.siege_classes)
                {
                    Some(info) => devprintln!(
                        2,
                        "  ET_PLAYER entity={} clientNum={} name=\"{}\" model={}/{} glm={} skin={} siegeclass={:?}",
                        entity.number,
                        client_num,
                        crate::logging::jka_color_scope(&info.name, '7'),
                        info.model_name,
                        info.skin_name,
                        info.model_qpath(),
                        info.skin_qpath(),
                        info.siege_class,
                    ),
                    None => devprintln!(
                        2,
                        "  ET_PLAYER entity={} clientNum={} has no CS_PLAYERS configstring",
                        entity.number, client_num
                    ),
                }
            }
            self.logged_entity_summary = true;
        }
        self.client_perf.events_ms = events_started.elapsed().as_secs_f64() * 1000.0;

        self.weapon_fx.update_local_ninja_blood(followed_entity.as_ref().filter(|_| !sample.following));
        self.weapon_fx.disturb_ninja_blood(followed_entity.iter().chain(&self.presented_entities)
            .filter(|entity| !self.client_game.duel_hides_actor(i32::from(entity.number))));
        self.player_position = Some(glam::Vec3::from_array(sample.player_position));
        // Third person only (cg_thirdPerson / spectator mode): the dive lamp then sits at
        // the eye; first person and free-fly use the camera itself.
        self.player_view = sample_third_person.then_some((sample.eye_position, sample.view_angles));
        // Presentation records, once per entity rather than once per model
        // surface. Explicit identity also covers first/third-person prediction.
        let actors = Arc::make_mut(&mut self.grass_actors);
        actors.clear();
        let native_actors = self.ocean_interaction_enabled || self.lake_wakes_enabled || self.water_wake_mode != 0;
        // Shared Ninja wake (river + ocean): cg_waterwake gates it; the ocean
        // consumes the same skeletal joints as rivers.
        jka_river::river_ninja::set_wake_enabled(self.water_wake_mode != 0);
        jka_river::river_ninja::set_ocean_requested(self.ocean_ninja_enabled);
        let ninja_requested = jka_river::river_ninja::actor_capture_requested()
            || self.ocean_ninja_enabled || jka_river::river_ninja::ground_fog_requested();
        // The followed player owns the player-following Ninja fields (Coast, lake wake).
        // A rider has no record of their own: the vehicle carries the fields.
        let ridden_vehicle = self.presented_player_state.as_ref().and_then(|ps| ps.field_i32("m_iVehicleNum"))
            .and_then(|vehicle| u16::try_from(vehicle).ok()).filter(|vehicle| *vehicle != 0);
        jka_river::river_ninja::set_wake_owner((sample.policy.pm_type < 2)
            .then_some(ridden_vehicle.unwrap_or(sample.client_num as u16)));
        // Grass uses these same presentation actors even when water effects are off.
        {
        if sample.policy.pm_type < 2 && self.presented_player_state.as_ref()
            .is_none_or(|ps| ps.field_i32("m_iVehicleNum").unwrap_or(0) == 0) {
            actors.push(crate::ocean::interaction::ActorSample {
                id: sample.client_num as u16, origin: sample.player_position,
                velocity: Some(scene::render_position(sample.velocity)),
                head_height: sample.view_height as f32, time_ms: target_server_time,
                continuity: self.presented_player_state.as_ref().and_then(|ps| ps.field_i32("eFlags")).unwrap_or(0) & 8,
                grounded: self.presented_player_state.as_ref().and_then(|ps| ps.field_i32("groundEntityNum"))
                    .is_some_and(|ground| ground != jka_movement::ENTITY_NONE),
                size: 1.0,
            });
        }
        // Players first: NPCs only take the slots they leave free.
        for entity in [crate::cgame::ET_PLAYER, crate::cgame::ET_NPC].into_iter()
            .flat_map(|kind| self.presented_entities.iter().filter(move |e| e.entity_type == kind)) {
            if actors.len() >= 64 { break; }
            let npc = entity.entity_type == crate::cgame::ET_NPC;
            // On a vehicle (CLASS_VEHICLE) m_iVehicleNum is its pilot, not a seat.
            let vehicle = npc && entity.state.field_i32("NPC_class") == Some(53);
            if actors.iter().any(|a| a.id == entity.number)
                || entity.state.field_i32("eFlags").unwrap_or(0) & 1 != 0
                || !vehicle && entity.state.field_i32("m_iVehicleNum").unwrap_or(0) != 0 { continue; }
            if !npc && self.client_game.client_info(usize::from(entity.number), &self.siege_classes).is_some_and(|info| info.team == 3) { continue; }
            actors.push(crate::ocean::interaction::ActorSample {
                id: entity.number, origin: scene::render_position(entity.origin), head_height: 26.0,
                velocity: match [entity.state.field_f32("pos.trDelta[0]"),entity.state.field_f32("pos.trDelta[1]"),entity.state.field_f32("pos.trDelta[2]")] {
                    [Some(x),Some(y),Some(z)]=>Some(scene::render_position([x,y,z])), _=>None,
                },
                time_ms: target_server_time, continuity: entity.state.field_i32("eFlags").unwrap_or(0) & 8,
                // A field at 0 (the world) is not always sent.
                grounded: entity.state.field_i32("groundEntityNum").unwrap_or(0) != jka_movement::ENTITY_NONE,
                size: 1.0,
            });
        }
        }
        let fishing_wake=self.fishing_wake.map(|mut fish| {
            fish.time_ms=target_server_time;
            fish
        });
        // River contact uses packed CG_ClipMoveToEntities shapes. Fog also
        // accepts presented inline geometry and point tracks for missiles.
        if ninja_requested {
            use crate::cgame::EntityPresentationKind;
            use jka_river::river_ninja::{ActorKind, ActorSample};
            let records = Arc::make_mut(self.ninja_entities.get_or_insert_with(|| Arc::new(Vec::new())));
            records.clear();
            records.extend(actors.iter().map(|a| a.ninja_sample()));
            let wake_enabled = jka_river::river_ninja::wake_enabled();
            let snow_items = jka_river::river_ninja::snow_items_requested();
            const TR_SINE: i32 = 5;
            for entity in &self.presented_entities {
                let kind = match entity.presentation_kind() {
                    // Rancors, vehicles and other NPCs have their own hull, not the player's.
                    EntityPresentationKind::Npc => {
                        if entity.state.field_i32("solid").unwrap_or(0) != 0 {
                            if let Some(record) = records.iter_mut().find(|r| r.id == entity.number && r.kind == ActorKind::Player) {
                                let native = crate::net::solid_entity_from_state(&entity.state, entity.origin, entity.angles, target_server_time);
                                if let jka_movement::EntityClip::Box { mins, maxs, origin } = native.clip {
                                    record.mins_map = std::array::from_fn(|a| origin[a] + mins[a]);
                                    record.maxs_map = std::array::from_fn(|a| origin[a] + maxs[a]);
                                }
                            }
                        }
                        continue;
                    }
                    // func_bobbing (TR_SINE): moored boats and buoys ride the water, they do not plough it.
                    EntityPresentationKind::Mover if entity.state.field_i32("pos.trType") == Some(TR_SINE) => continue,
                    EntityPresentationKind::Mover => ActorKind::Mover,
                    EntityPresentationKind::Missile => ActorKind::Missile,
                    EntityPresentationKind::Item if snow_items && entity.state.field_i32("eFlags").unwrap_or(0) & (1 << 8) == 0 => {
                        // ITEM_RADIUS: a pickup rests this far over its floor.
                        const RADIUS: f32 = 15.0;
                        records.push(ActorSample { id: entity.number, kind: ActorKind::Item,
                            continuity: entity.state.field_i32("eFlags").unwrap_or(0) & 8, time_ms: target_server_time, origin_map: entity.origin,
                            mins_map: entity.origin.map(|v| v - RADIUS), maxs_map: entity.origin.map(|v| v + RADIUS),
                            velocity_map_s: None, grounded: false, river_bones: None });
                        continue;
                    }
                    _ => continue,
                };
                if entity.state.field_i32("solid").unwrap_or(0) == 0 { continue; }
                let (kind, origin, mins_map, maxs_map) = {
                    let native = crate::net::solid_entity_from_state(&entity.state, entity.origin, entity.angles, target_server_time);
                    match native.clip {
                        jka_movement::EntityClip::Box { mins, maxs, origin } => (
                            kind, origin,
                            std::array::from_fn(|a| origin[a] + mins[a]),
                            std::array::from_fn(|a| origin[a] + maxs[a]),
                        ),
                        // A brush model stirs the water only while it travels.
                        jka_movement::EntityClip::InlineModel { index, origin, angles }
                            if wake_enabled && entity.state.field_i32("pos.trType").unwrap_or(0) != 0 => {
                            let Some((mins, maxs)) = self.weapon_fx.inline_model_bounds(index as usize) else { continue };
                            let axis = crate::cgame::weapon_fx::angles_to_axis(angles);
                            let half: [f32; 3] = std::array::from_fn(|i| (maxs[i] - mins[i]) * 0.5);
                            let centre: [f32; 3] = std::array::from_fn(|i| (maxs[i] + mins[i]) * 0.5);
                            let origin = std::array::from_fn(|i| origin[i] + (0..3).map(|j| axis[j][i] * centre[j]).sum::<f32>());
                            let extent: [f32; 3] = std::array::from_fn(|i| (0..3).map(|j| axis[j][i].abs() * half[j]).sum());
                            // Beyond this size one round brush would push the whole wake window.
                            const MAX_WAKE_RADIUS: f32 = 512.0;
                            // Scripts hide models with EF_NODRAW and still move them.
                            const EF_NODRAW: i32 = 1 << 8;
                            let wake = wake_enabled && !matches!(entity.state.field_i32("pos.trType").unwrap_or(0), 0 | TR_SINE)
                                && entity.state.field_i32("eFlags").unwrap_or(0) & EF_NODRAW == 0
                                && extent[0].hypot(extent[1]) <= MAX_WAKE_RADIUS;
                            if !wake { continue; }
                            (ActorKind::Mover, origin,
                                std::array::from_fn(|i| origin[i] - extent[i]),
                                std::array::from_fn(|i| origin[i] + extent[i]))
                        }
                        _ => continue,
                    }
                };
                // Nonlinear trajectory delta is not the instantaneous velocity.
                // Keep it unavailable; the painter can use actual recorded positions.
                let velocity = match entity.state.field_i32("pos.trType") {
                    Some(2) => match [entity.state.field_f32("pos.trDelta[0]"), entity.state.field_f32("pos.trDelta[1]"), entity.state.field_f32("pos.trDelta[2]")] {
                        [Some(x), Some(y), Some(z)] => Some([x, y, z]), _ => None,
                    },
                    _ => None,
                };
                records.push(ActorSample { id: entity.number, kind,
                    continuity: entity.state.field_i32("eFlags").unwrap_or(0) & 8,
                    time_ms: target_server_time, origin_map: origin,
                    mins_map, maxs_map,
                    velocity_map_s: velocity, grounded: false, river_bones: None });
            }
            // japro sailing weapon ripples ride the same records.
            if wake_enabled {
                let (world, sheets) = self.weapon_fx.liquid_queries();
                self.water_impacts.track_projectiles(super::water_impacts::Liquid { world, sheets },
                    &self.presented_entities, target_server_time, &self.client_game);
                let (world, sheets) = self.weapon_fx.liquid_queries();
                self.water_impacts.track_movers(super::water_impacts::Liquid { world, sheets }, records, target_server_time);
                if let Some(fish)=fishing_wake {
                    // Use a moving primitive at the mean water plane. Ninja
                    // uses JKA Z-up map units and bounds, not the render pose.
                    let [x,y,z]=scene::jka_position(fish.origin);
                    let z=z-12.0;
                    let half=14.0*fish.size;
                    records.push(ActorSample{
                        id:fish.id,kind:ActorKind::Impact,continuity:fish.continuity,time_ms:target_server_time,
                        origin_map:[x,y,z],mins_map:[x-half,y-half,z-10.],maxs_map:[x+half,y+half,z+10.],
                        velocity_map_s:fish.velocity.map(scene::jka_position),grounded:false,river_bones:None,
                    });
                }
                self.water_impacts.ripples.append_samples(target_server_time, records);
                records.extend_from_slice(&self.water_impacts.probes);
            } else {
                self.water_impacts.clear();
            }
        } else {
            self.ninja_entities = None;
            self.water_impacts.clear();
        }
        // Ninja-only capture must not activate native ocean or river wakes.
        if let Some(fish)=fishing_wake.filter(|_|native_actors) {
            // Vanilla, lake and ocean wake paths share the water-only list.
            let water=Arc::make_mut(&mut self.ocean_actors);
            water.clear();
            water.extend_from_slice(&self.grass_actors);
            if water.len()<64 {water.push(fish);}
        }else{
            self.ocean_actors = if native_actors { Arc::clone(&self.grass_actors) } else if self.ocean_actors.is_empty() { Arc::clone(&self.ocean_actors) } else { Arc::new(Vec::new()) };
        }
        self.update_race_timer(target_server_time);
        // CG_AddLagometerFrameInfo: cg.time - cg.latestSnapshotTime, where the latest
        // snapshot is the newest one received, not just the newest one read.
        let latest_snapshot_time = self
            .live_snapshots
            .back()
            .map(|snapshot| snapshot.server_time)
            .or_else(|| {
                self.next_snapshot
                    .as_ref()
                    .map(|snapshot| snapshot.server_time)
            })
            .or_else(|| {
                self.current_snapshot
                    .as_ref()
                    .map(|snapshot| snapshot.server_time)
            })
            .unwrap_or(target_server_time);
        self.lagometer
            .add_frame_info(target_server_time, latest_snapshot_time);
        self.vote_ui = crate::vote::read(
            |index| {
                self.client_game
                    .configstring(index)
                    .map(crate::cgame::bytes_to_lossless_ascii)
            },
            target_server_time,
        );

        let followed_entity_num = followed_entity.as_ref().map(|entity| entity.number);
        // forceGripCripple is one of the few exact victim-side grip signals in
        // vanilla playerState. Remote entityState does not transmit
        // forceGripEntityNum, so PlayerPresenter reconstructs those targets
        // from each active gripper's view trace.
        let local_force_gripped = self
            .presented_player_state()
            .is_some_and(|ps| ps.field_i32("fd.forceGripCripple").unwrap_or(0) != 0);
        self.player_presenter.prepare_force_grip_targets(
            &self.presented_entities,
            followed_entity.as_ref(),
            local_force_gripped,
            target_server_time,
        );
        let reserve = self.presented_player_state().and_then(|ps| Some(crate::cgame::player_presenter::ForceReserve {
            client: u16::try_from(ps.field_i32("clientNum")?).ok()?,
            force: ps.field_i32("fd.forcePower")?,
            health: ps.stats[0],
        }));
        self.player_presenter.prepare_force_vitals(
            &self.presented_entities, followed_entity.as_ref(), reserve, target_server_time,
        );
        // PMF_TIME_KNOCKBACK is available only for our local/followed
        // playerState (not for remote entityState). Read the received snapshot,
        // rather than the predicted/display state, for server-owned evidence.
        const PMF_TIME_KNOCKBACK: i32 = 64;
        let local_knockback = self
            .current_snapshot
            .as_ref()
            .is_some_and(|snap| {
                snap.player_state.field_i32("pm_flags").unwrap_or(0) & PMF_TIME_KNOCKBACK != 0
            });
        self.player_presenter.prepare_impulse_ragdolls(
            &self.presented_entities,
            followed_entity.as_ref(),
            local_knockback,
            target_server_time,
        );

        // Broadsword historically advanced ragdoll state immediately before
        // Ghoul2 submission. Keep the same presentation ownership: Rapier is
        // stepped once here, while OpenJK snapshot/pmove state stays untouched.
        // Server EV_DEBRIS was prepared by the same reference FX event path.
        // Promote its existing chunk models into the *same* Rapier world used
        // for ragdolls before the fixed step; if unavailable, keep exact JKA
        // ballistic chunks (for example while the map collider is loading).
        let new_debris = self.weapon_fx.take_debris_spawns();
        if !new_debris.is_empty() {
            let promoted = self.player_presenter
                .spawn_breakable_debris(&new_debris, target_server_time);
            self.weapon_fx.resolve_debris_promotion(promoted);
        }
        for request in self.weapon_fx.take_dynamic_gib_requests() {
            if let Some(specs) = self.player_presenter.build_dynamic_gibs(request, target_server_time) {
                self.weapon_fx.add_dynamic_gibs(specs);
            } else if target_server_time.saturating_sub(request.time) < 250 {
                // A first-seen victim may not have a posed Ghoul2 instance yet.
                self.weapon_fx.retry_dynamic_gib(request);
            } else {
                devprintln!(1, "DYNAMIC GIB: no recent posed model for entity {}", request.entity);
            }
        }
        let new_gibs = self.weapon_fx.take_gib_spawns();
        if !new_gibs.is_empty() {
            let promoted = self.player_presenter
                .spawn_physics_debris(&new_gibs, target_server_time);
            self.weapon_fx.resolve_gib_promotion(promoted);
        }
        // Unlike MD3 gibs, glass keeps its tessellated FX quad presentation.
        // Only the centre/orientation gets handed to Rapier; a capped remainder
        // stays in the legacy FX physics path with no duplicate quads.
        let new_glass = self.weapon_fx.take_glass_spawns();
        if !new_glass.is_empty() {
            let promoted = self.player_presenter
                .spawn_breakable_glass(&new_glass, target_server_time);
            self.weapon_fx.resolve_glass_promotion(promoted);
        }
        let local_hull_height = self.presented_player_state().map_or(40.0, |ps| {
            let crouched = ps.field_i32("pm_flags").unwrap_or(0)
                & (jka_movement::PMF_DUCKED | jka_movement::PMF_ROLLING) != 0;
            if crouched {
                ps.field_i32("crouchheight").filter(|height| *height > 0).unwrap_or(16) as f32
            } else {
                ps.field_i32("standheight").filter(|height| *height > 0).unwrap_or(40) as f32
            }
        });
        self.player_presenter.prepare_corpse_player_contacts(
            &self.presented_entities,
            followed_entity.as_ref(),
            local_hull_height,
            sample.policy.pm_type < 2,
            target_server_time,
        );
        self.player_presenter.update_ragdoll_grab(ghoul2_view);
        self.player_presenter
            .begin_physics_frame(target_server_time);
        // Rapier and legacy fallback gibs feed the same cg_blood 1 fluid
        // emitter. Modes 2 and 3 opt in; mode 1 retains its original effects.
        if self.weapon_fx.blood_gibs_enabled() {
            let blood = self.player_presenter.physics_gib_blood_samples(target_server_time);
            self.weapon_fx.bleed_physics_gibs(&blood);
            let smears = self.player_presenter.physics_gib_smear_samples(target_server_time);
            self.weapon_fx.smear_physics_gibs(&smears);
        }
        // Corpse segments physically displace existing Ninja density, even
        // with cg_blood 1. Force Grip and living ragdolls are excluded.
        if self.weapon_fx.blood_mode_enabled() {
            let smears = self.player_presenter.physics_corpse_smear_samples(target_server_time, self.client_game.presentation_duel());
            self.weapon_fx.smear_physics_corpses(&smears);
        }

        // TaystJK CG_General uses cg.refdef.viewangles for the local E-Web
        // gunner only in first person; snapshot owner angles for everybody else.
        self.entity_presenter.set_emplaced_first_person_view(
            if sample_owns_camera && !sample_third_person {
                followed_entity.as_ref().map(|owner| (owner.number, sample.view_angles))
            } else { None },
        );
        // CG_PlayerState emplacedIndex explicitly names the mounted gun.
        // We suppress the local ET_PLAYER snapshot and some servers omit the
        // occupied-gun marker, so CG_General's reverse owner lookup alone
        // cannot reliably drive Bone02 for the locally controlled E-Web.
        let local_emplaced_gunner = if sample_owns_camera {
            self.presented_player_state().and_then(|ps| {
                if ps.field_i32("weapon") != Some(17) { return None; }
                let gun_num = u16::try_from(ps.field_i32("emplacedIndex")?).ok()?;
                if gun_num == 0 || gun_num >= 1023 { return None; }
                let angles = if sample_third_person {
                    followed_entity.as_ref()?.angles
                } else {
                    sample.view_angles
                };
                Some((gun_num, angles))
            })
        } else { None };
        self.entity_presenter.set_local_emplaced_gunner(local_emplaced_gunner);
        let entity_present_started = Instant::now();
        let (mut dynamic_models, inline_models, dispatch_summary) =
            self.entity_presenter.present_snapshot_entities(
                &self.presented_entities,
                &self.client_game,
                target_server_time,
                &mut self.player_presenter,
                &mut self.weapon_fx,
                rt_rigid_casters_enabled,
            );
        // Client-local jaPRO projectiles share CG_Missile's FX and MD3 path.
        // Match against authoritative missiles first so there is no doubled
        // rocket/model/trail at the hand-off. Disabled = no per-frame work.
        if self.weapon_fx.simulated_projectiles_enabled() {
            let local_missiles = self.weapon_fx.present_simulated_projectiles(
                &self.presented_entities, target_server_time,
            );
            for (id, missile) in local_missiles {
                dynamic_models.extend(self.entity_presenter.present_simulated_missile(id, &missile));
            }
        }
        self.client_perf.entity_present_ms =
            entity_present_started.elapsed().as_secs_f64() * 1000.0;
        self.inline_models = Arc::new(inline_models);
        if !self.logged_dispatch_summary {
            devprintln!(
                2,
                "DEMO ENTITY DISPATCH: general={} movers={} items={} missiles={} npcs={} fx={} other={} renderedSurfaces={}",
                dispatch_summary.general,
                dispatch_summary.movers,
                dispatch_summary.items,
                dispatch_summary.missiles,
                dispatch_summary.npcs,
                dispatch_summary.fx,
                dispatch_summary.other,
                dispatch_summary.rendered_surfaces,
            );
            self.logged_dispatch_summary = true;
        }
        self.player_presenter.set_external_live_entities(
            self.race_ghosts.iter().map(|ghost| ghost.entity_num)
                .chain(self.studio_external_player_entities.iter().copied()),
        );
        // TaystJK CG_BreathPuffs queries S_GetVoiceVolume each frame, and
        // switches 3-second breathing to 300 ms during a spoken voice line.
        // Only the small set of players (plus a synthesized local player) is
        // sampled, and absent audio backends report no active voice.
        let talking = self.sound_presenter.as_ref().map(|sound| {
            self.presented_entities.iter().map(|e| e.number)
                .chain(followed_entity_num)
                .filter(|&id| sound.voice_active(id))
                .collect::<std::collections::HashSet<_>>()
        }).unwrap_or_default();
        let player_present_started = Instant::now();
        if !self.studio_camera_active {
            // Normal demo fake-follow can use the same Ghoul2 surface-only FPLS
            // path as a locally followed saber. Studio has its own shot setting.
            self.player_presenter.studio_fpls = first_person_lightsaber && !self.fishing_active;
        }
        // A fake-follow demo POV uses remote entityState, not the recorder's
        // playerState. If that target draws a saber, suppressing its body for
        // an alleged first-person shot would hide it after the camera has
        // correctly switched to third person.
        let hidden_demo_client = self.demo_hidden_view_client.filter(|&client| {
            self.studio_camera_active || {
                let weapon = self.presented_entities.iter()
                    .find(|entity| entity.entity_type == crate::cgame::ET_PLAYER
                        && i32::from(entity.number) == client)
                    .and_then(|entity| entity.state.field_i32("weapon"))
                    .unwrap_or(0);
                !rendering_spectator_third_person(
                    SpectatorCameraMode::FirstPerson, first_person_lightsaber, weapon,
                )
            }
        });
        let hidden_demo_entity = hidden_demo_client.and_then(|client| u16::try_from(client).ok());
        let first_person = if sample_owns_camera && !sample_third_person {
            followed_entity_num
        } else {
            hidden_demo_entity
        };
        self.player_presenter.set_breath_context(talking, first_person);
        let (blur, last) = self.speed_blur;
        let step = target_server_time.saturating_sub(last).clamp(0, 150) as f32 / 150.0;
        let speeding = followed_entity.as_ref().filter(|_| sample_owns_camera)
            .map_or(0.0, |entity| self.player_presenter.speed_smears(entity));
        self.speed_blur = (if blur < speeding { (blur + step).min(speeding) } else { (blur - step).max(speeding) },
            target_server_time);
        self.fishing_attachment = None;
        self.player_presenter.set_fishing_owner(
            if self.fishing_active && sample_owns_camera && (sample_third_person || self.fishing_grab) { followed_entity_num } else { None });
        dynamic_models.extend(
            self.player_presenter.present_snapshot_players(
                &self.presented_entities,
                &self.client_game,
                &self.siege_classes,
                target_server_time,
                followed_entity_num,
                hidden_demo_entity,
                ghoul2_view,
                self.forced_player_models.as_ref(),
            ),
        );
        dynamic_models.extend(self.player_presenter.present_test_body());
        {
            const EF_DEAD: i32 = 1 << 1;
            const EF_NODRAW: i32 = 1 << 8;
            const PW_CLOAKED: i32 = 11;
            const DEFAULT_VIEWHEIGHT: f32 = 36.0;
            let views = Arc::make_mut(&mut self.other_player_views);
            views.clear();
            // Dead, hidden and cloaked players and spectators show no lamp.
            views.extend(self.presented_entities.iter().filter(|entity| {
                entity.entity_type == crate::cgame::ET_PLAYER
                    && i32::from(entity.number) != sample.client_num as i32
                    && entity.state.field_i32("eFlags").unwrap_or(0) & (EF_DEAD | EF_NODRAW) == 0
                    && entity.state.field_i32("powerups").unwrap_or(0) & (1 << PW_CLOAKED) == 0
                    && !self.client_game.duel_hides_actor(i32::from(entity.number))
                    && self.client_game.client_info(usize::from(entity.number), &self.siege_classes)
                        .is_none_or(|info| info.team != 3)
            }).map(|entity| {
                let [x, y, z] = entity.origin;
                let eyes = self.player_presenter.drawn_head(entity.number, entity.origin)
                    .unwrap_or([x, y, z + DEFAULT_VIEWHEIGHT]);
                (scene::render_position(eyes),
                    [entity.angles[1].to_radians(), -entity.angles[0].to_radians()])
            }));
        }
        // Share CG_Player's actual snapshot-view visibility with every MD3
        // owned by that player; these used to bypass JA+ duelalpha culling.
        let viewer_style = self.player_presenter.style_viewer();
        // TaystJK CG_Player: seeker drones are independent orbiting MD3s;
        // playerState can synthesize a local owner absent from the snapshot.
        dynamic_models.extend(self.entity_presenter.present_seeker_drones(
            &self.presented_entities, followed_entity.as_ref(), target_server_time,
            self.client_game.rendering_intermission(), &viewer_style,
        ));
        // TaystJK CG_Player: boon/enlightenment/ysalamiri and spawn
        // protection are separate MD3 refEntities, not Ghoul2 body tints.
        // Use the same presentation view that selected player LODs; in first
        // person it was replaced above with this frame's exact sampled eye.
        let sphere_view_origin = ghoul2_view
            .map(crate::cgame::player_presenter::Ghoul2PresentationView::jka_position)
            .unwrap_or_else(|| scene::jka_position(sample.eye_position));
        let first_person = followed_entity_num.filter(|_| sample_owns_camera && !sample_third_person);
        dynamic_models.extend(self.entity_presenter.present_player_spheres(
            &self.presented_entities,
            followed_entity.as_ref(),
            &self.client_game,
            sphere_view_origin,
            &viewer_style,
            crate::cgame::entity_presenter::PlayerSphereOptions {
                refraction: self.player_presenter.renders_to_texture(),
                modern_boon: self.player_presenter.force_boon_style() != 0,
                first_person,
            },
        ));
        let boon_ends = self.presented_player_state().and_then(|ps| Some((
            u16::try_from(ps.field_i32("clientNum")?).ok()?,
            crate::cgame::player_presenter::BOON_POWERUPS.map(|powerup| ps.powerups[powerup]),
        )));
        dynamic_models.extend(self.player_presenter.present_force_boons(
            &self.presented_entities, followed_entity.as_ref(), &self.client_game,
            ghoul2_view, first_person, boon_ends, target_server_time,
            &mut |shell| self.entity_presenter.fx_material_stages(shell).into_iter().next()?.texture,
        ));
        // CG_PlayerHitFX: armor-absorbed hits flash a half-shield on the victim
        // (never on your own first-person body).
        dynamic_models.extend(self.entity_presenter.present_shield_hits(
            &self.presented_entities,
            followed_entity.as_ref(),
            target_server_time,
            first_person,
            self.client_game.rendering_intermission(),
            &viewer_style,
        ));
        self.client_perf.player_present_ms =
            player_present_started.elapsed().as_secs_f64() * 1000.0;
        // EternalJK keeps the local Ghoul2 instance active for first-person
        // saber/melee so the attached hilt and blade bolts keep presenting,
        // and cg_fpls picks which body surfaces stay (`fpls_surface_hidden`).
        // Other weapons use the separate CG_AddViewWeapon viewmodel path.
        const WP_MELEE: i32 = 2;
        const WP_SABER: i32 = 3;
        // FPLS also applies when following a saber player: in spectator
        // first-person mode it hides the same surfaces and keeps the saber.
        // With cg_fpls 0 the camera is third person instead.
        // Grabbing a landed fish shows the same body, with any weapon.
        let first_person_saber = sample_owns_camera
            && !sample_third_person
            && (self.fishing_grab || !self.fishing_active
                && first_person_lightsaber
                && matches!(sample.policy.weapon, WP_MELEE | WP_SABER));
        // The snapshot/predicted entity is special only while it actually owns
        // the camera. In demo fake-follow and freecam it is just another world
        // player and must be submitted so spectator outlines (and ordinary world
        // rendering) can see it.
        let render_followed_body = !sample_owns_camera || sample_third_person || first_person_saber;
        let portal_only_body = !render_followed_body && self.portal_body_enabled;
        let followed_started = Instant::now();
        let intermission = sample.policy.pm_type == crate::cgame::PM_INTERMISSION;
        if let Some(entity) = followed_entity.as_ref()
            // TaystJK CG_AddPacketEntities synthesizes predictedPlayerEntity,
            // then dispatches it via CG_AddCEntity. ET_INVISIBLE (notably the
            // PM_SPECTATOR used by NPC-control mods) does NOT invoke CG_Player.
            // Keep the entity for audio/state bookkeeping above; only suppress
            // its visual branch, including sprites, sabers and view weapons.
            .filter(|entity| crate::cgame::predicted_player_dispatches_cg_player(entity))
            .filter(|entity| !crate::cgame::suppressed_during_intermission(intermission, entity))
        {
            let client_num = entity
                .state
                .field_i32("clientNum")
                .unwrap_or(sample.client_num);
            if client_num >= 0 {
                if let Some(mut info) = self
                    .client_game
                    .client_info(client_num as usize, &self.siege_classes)
                {
                    // The synthesized player is owned by playerState. A demo can
                    // retain spectator userinfo while recording an active player
                    // (jaPRO racepack9 does this). Using that stale team here
                    // prevents CG_Player from attaching the recorded weapon.
                    info.team = sample.policy.team;
                    let look_target_origin =
                        if entity.state.field_i32("hasLookTarget").unwrap_or(0) != 0 {
                            let look_target = entity.state.field_i32("lookTarget").unwrap_or(-1);
                            self.presented_entities
                                .iter()
                                .find(|candidate| i32::from(candidate.number) == look_target)
                                .map(|candidate| candidate.origin)
                        } else {
                            None
                        };
                    self.player_presenter.queue_player_sprites(
                        entity,
                        &self.client_game,
                        target_server_time,
                        render_followed_body && !first_person_saber,
                    );
                    let mut body_draws = self.player_presenter.present_player_entity(
                        entity,
                        &info,
                        target_server_time,
                        local_player_alpha(third_person.alpha),
                        look_target_origin,
                        sample.teleported,
                        render_followed_body || portal_only_body,
                        first_person_saber,
                        // Without a view the presenter cannot pick a Ghoul2 LOD,
                        // so the local player's own model would stay at LOD 0.
                        ghoul2_view,
                        sample.policy.pm_type == 0, // PM_NORMAL, never PM_NOCLIP (3).
                    )?;
                    // The dive lamp rides on the head as drawn here, not on the upright game eye.
                    if let (Some(view), Some(head)) =
                        (&mut self.player_view, self.player_presenter.drawn_head(entity.number, entity.origin))
                    {
                        view.0 = scene::render_position(head);
                    }
                    if portal_only_body {
                        for surface in &mut body_draws { surface.portal_only = true; }
                    }
                    dynamic_models.extend(body_draws);
                    // Snapshot players already submit their thrown sabers in
                    // present_snapshot_players. The local/followed player can
                    // instead be synthesized from playerState (and therefore
                    // absent from the packet-entity list), so mirror OpenJK's
                    // CG_Player saberEntityNum path here only for that case.
                    if !self
                        .presented_entities
                        .iter()
                        .any(|candidate| candidate.number == entity.number)
                    {
                        dynamic_models.extend(
                            self.player_presenter.present_thrown_saber_for_player(
                                entity,
                                &info,
                                &self.presented_entities,
                                &self.client_game,
                                target_server_time,
                                local_player_alpha(third_person.alpha),
                            )?,
                        );
                    }
                    // EternalJK/OpenJK CG_AddViewWeapon. First-person guns and
                    // sabers use the _hand.md3 tag path with RF_DEPTHHACK.
                    // Unarmed WP_MELEE intentionally skips the stun-baton MD3
                    // shared with WP_STUN_BATON; the FPLS Ghoul2 path draws
                    // the player's actual hands and arms instead.
                    const TEAM_SPECTATOR: i32 = 3;
                    if sample_owns_camera
                        && self.view_weapon.draw_gun != 0
                        && !sample_third_person
                        && sample.policy.team != TEAM_SPECTATOR
                        && !intermission
                        && sample.policy.zoom_mode == 0
                        && !matches!(
                            jka_movement::animation_name(sample.policy.torso_anim),
                            Some("BOTH_BUTTON_HOLD")
                        )
                    {
                        let (hand_frame, hand_oldframe, hand_backlerp) =
                            self.player_presenter.view_weapon_frames(
                                entity.number,
                                target_server_time,
                                sample.policy.torso_anim,
                                sample.policy.force_hand_extend,
                            );
                        // CG_CalculateWeaponPosition operates in native JKA space.
                        // `sample.eye_position` is already converted to render space,
                        // while present_view_weapon/present_view_md3 performs the
                        // render-space conversion at final vertex submission. Convert
                        // back here so the view weapon is not transformed twice.
                        let mut weapon_view_origin = scene::jka_position(sample.eye_position);
                        weapon_view_origin[2] += self
                            .event_presenter
                            .view_kick()
                            .offset(target_server_time, true);
                        let view_weapon = self.entity_presenter.present_view_weapon(
                            entity.number,
                            sample.policy.weapon,
                            crate::cgame::weapon_fx::weapon_charge(
                                sample.policy.weapon,
                                entity.state.field_i32("modelindex2").unwrap_or(0),
                                entity.state.field_i32("constantLight").unwrap_or(0),
                                target_server_time,
                            ).is_some(),
                            weapon_view_origin,
                            sample.view_angles,
                            sample.velocity,
                            sample.bob_cycle,
                            target_server_time,
                            self.event_presenter
                                .view_kick()
                                .weapon_land_offset(target_server_time),
                            hand_frame,
                            hand_oldframe,
                            hand_backlerp,
                            self.view_weapon,
                            self.view_weapon_world_fov,
                        );
                        match view_weapon {
                            Ok((models, muzzle)) => {
                                dynamic_models.extend(models);
                                if let Some(muzzle) = muzzle {
                                    // TaystJK's view-model `tag_flash` charge effect.
                                    // Source state is the predicted playerState projected
                                    // into the synthesized followed entity.
                                    self.weapon_fx.weapon_charge_sprite(
                                        muzzle,
                                        sample.policy.weapon,
                                        entity.state.field_i32("modelindex2").unwrap_or(0),
                                        entity.state.field_i32("constantLight").unwrap_or(0),
                                    );
                                }
                            }
                            // CG_RegisterWeapon only warns about a missing weapon
                            // model; CG_AddViewWeapon then draws nothing. A missing
                            // asset must not end the session.
                            Err(error) => {
                                static WARNED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
                                let mut warned = WARNED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                                if !warned.contains(&error) {
                                    eprintln!("VIEW WEAPON {}: {error}", sample.policy.weapon);
                                    warned.push(error);
                                }
                            }
                        }
                    }
                }
            }
        }
        self.client_perf.followed_player_ms = followed_started.elapsed().as_secs_f64() * 1000.0;

        // Transfer the evaluated player points into the same actor snapshot
        // used for hydraulic contacts. Do this before presentation-only ghosts.
        if let (Some(bones), Some(records)) = (&self.player_presenter.river_ninja_bones, &mut self.ninja_entities) {
            for record in Arc::make_mut(records) {
                if record.kind == jka_river::river_ninja::ActorKind::Player {
                    record.river_bones = bones.get(&record.id).copied();
                }
            }
        }

        // `/rGhost`: the reference player is presentation-only and is driven by
        // the live player's own duelTime race clock. It never enters collision,
        // prediction, entity dispatch, audio, events, or server-visible state.
        self.race_ghost_live_sample = None;
        if self.live && !self.race_ghosts.is_empty() {
            let ghost_present_started = Instant::now();
            let live_race_clock = self.presented_player_state().map(|player_state| {
                (
                    player_state.field_i32("duelTime").unwrap_or(0),
                    player_state.stats[crate::japro_cg::STAT_RACEMODE] != 0,
                    playerstate_vec3(player_state, "origin"),
                    playerstate_vec3(player_state, "velocity"),
                )
            });
            if let Some((live_duel_time, live_race_mode, live_origin, live_velocity)) =
                live_race_clock
            {
                if live_duel_time > 0 && live_race_mode {
                    if let (Some(origin), Some(velocity)) = (live_origin, live_velocity) {
                        self.race_ghost_live_sample =
                            Some(race_ghost::RaceGhostVisualSample { origin, velocity });
                    }
                }
                let mut ghost_errors = Vec::new();
                for ghost in &mut self.race_ghosts {
                    if let Some((entity, force_reset, _elapsed_ms)) =
                        ghost.sample(live_duel_time, live_race_mode, target_server_time)
                    {
                        match self.player_presenter.present_race_ghost_entity(
                            &entity,
                            &ghost.info,
                            target_server_time,
                            self.race_ghost_alpha,
                            force_reset,
                            ghoul2_view,
                            false, false,
                        ) {
                            Ok(mut draws) => dynamic_models.append(&mut draws),
                            Err(error) => ghost_errors.push(format!(
                                "RACE GHOST presentation {}: {error}",
                                ghost.track.demo_name
                            )),
                        }
                    }
                }
                for error in ghost_errors {
                    self.push_event_debug_line(error);
                }
            } else {
                for ghost in &mut self.race_ghosts {
                    ghost.reset_sync();
                }
            }
            self.client_perf.player_present_ms +=
                ghost_present_started.elapsed().as_secs_f64() * 1000.0;
        }

        if self.fishing_active && sample_owns_camera && (sample_third_person || self.fishing_grab) {
            self.fishing_attachment = self.player_presenter.fishing_hand()
                .map(|hand| (sample.eye_position, sample.view_angles, hand));
        }

        // Grapple lines need the completed Ghoul2 hand pose, including the
        // synthesized local/followed entity. First-person world-body bolts are
        // hidden and do not coincide with the view weapon: start that rope from
        // the camera-side grip instead of making it emerge from behind us.
        // All values stay in native JKA space; no movement state is modified.
        let first_person_hook_source = if sample_owns_camera && !sample_third_person {
            followed_entity_num.map(|owner| {
                let yaw = sample.view_angles[1].to_radians();
                let pitch = sample.view_angles[0].to_radians();
                let forward = [pitch.cos() * yaw.cos(), pitch.cos() * yaw.sin(), -pitch.sin()];
                let right = [yaw.sin(), -yaw.cos(), 0.0];
                let mut eye = scene::jka_position(sample.eye_position);
                for i in 0..3 { eye[i] += forward[i] * 12.0 + right[i] * 7.0; }
                eye[2] -= 8.0;
                (owner, eye)
            })
        } else { None };
        self.weapon_fx.render_grapples(
            &self.presented_entities,
            &self.client_game,
            target_server_time,
            |owner| first_person_hook_source
                .filter(|(camera_owner, _)| *camera_owner == owner)
                .map(|(_, hand)| hand)
                .or_else(|| self.player_presenter.grapple_hand(owner)),
        );
        if let Some(pose) = &mut self.player_presenter.ninja_fire_pose {
            if fire_submerged {
                pose.emitting = false;
            }
            pose.suppress_wind = cut_fire_wind;
        }
        let cosmetics = self.player_presenter.drain_cosmetic_draws();
        if !cosmetics.is_empty() {
            self.entity_presenter.set_material_eye(sphere_view_origin);
            dynamic_models.extend(self.entity_presenter.present_cosmetics(cosmetics));
        }
        // CG_DrawMiscStaticModels: client-placed map props, culled to the view.
        dynamic_models.extend(self.entity_presenter.present_static_models(ghoul2_view));
        self.static_impostors = self.entity_presenter.take_static_impostors();
        self.static_props = self.entity_presenter.take_static_props();
        if let Some(blob_shadows) = self.player_presenter.finish_blob_shadow_frame() {
            dynamic_models.push(blob_shadows);
        }
        if let Some(markers) = self.player_presenter.finish_enemy_ground_marker_frame() {
            dynamic_models.push(markers);
        }
        let fx_started = Instant::now();
        let fx_cpu_trace = crate::cgame::weapon_fx::fx_cpu_trace_enabled();
        let mut fx_cpu_times = [0.0; 9];
        let mut fx_cpu_stage = fx_started;
        dynamic_models.extend(self.event_presenter.present(target_server_time));
        self.view_offset_z = self
            .event_presenter
            .view_kick()
            .offset(target_server_time, !render_followed_body);
        self.player_presenter.finish_saber_gore(target_server_time, &dynamic_models);
        if let Some(reference) = self.player_presenter.physics_reference_overlay(target_server_time) {
            dynamic_models.push(reference);
        }
        if fx_cpu_trace {
            fx_cpu_times[0] = fx_cpu_stage.elapsed().as_secs_f64() * 1000.0;
            fx_cpu_stage = Instant::now();
        }
        // Force-power visuals CG_Player queued for this frame.
        for request in self.player_presenter.drain_fx_requests() {
            self.weapon_fx.player_fx(&request);
        }
        // CG_PlayerFootsteps: the sound, dust and print of each footfall the
        // animations found. The local solo player's snow belongs to Snowflow.
        let stages = self.player_presenter.footstep_stages();
        // JK2 CG_FootStep: boot or clank, no dust or prints.
        for step in self.player_presenter.drain_jk2_footsteps() {
            use crate::cgame::footsteps::{self as steps, Jk2Stage};
            if !stages.sounds {
                continue;
            }
            if self.suppress_audio {
                self.player_presenter.jk2_footstep_diag_mut().count(Jk2Stage::AudioSuppressed);
                continue;
            }
            let played = self.sound_presenter.as_mut().map(|sound| {
                let kind = if step.metal { steps::Jk2StepKind::Metal } else { steps::Jk2StepKind::Boot };
                let variant = steps::jk2_sound_variant(step.entity, target_server_time);
                let path = steps::jk2_step_sound(kind, variant);
                let played = sound.play_footstep(&path, step.entity, step.position);
                (played, path)
            });
            let diag = self.player_presenter.jk2_footstep_diag_mut();
            match played {
                Some((true, path)) => {
                    diag.count(Jk2Stage::Submitted);
                    diag.line(target_server_time, || format!("ent={} submitted {path}", step.entity));
                }
                Some((false, path)) => {
                    diag.count(Jk2Stage::SoundFailed);
                    diag.line(target_server_time, || format!("ent={} FAILED to submit {path}", step.entity));
                }
                None => diag.count(Jk2Stage::SoundFailed),
            }
        }
        if crate::cgame::footsteps::debug_level() > 0 {
            let audio = self.sound_presenter.as_ref().and_then(|sound| sound.info())
                .map(|info| (info.active_voices, info.max_voices, info.channel_replacements, info.capacity_kicks));
            self.player_presenter.jk2_footstep_diag_mut().summary(target_server_time, || audio);
        }
        for impact in self.player_presenter.drain_footsteps() {
            if stages.sounds && !self.suppress_audio {
                if let Some(sound) = &mut self.sound_presenter {
                    let variant =
                        crate::cgame::footsteps::sound_variant(&impact, target_server_time);
                    let step = crate::cgame::footsteps::material_step(impact.material);
                    sound.play_footstep(
                        &step.sound.path(impact.foot.heavy(), variant),
                        impact.entity,
                        impact.position,
                    );
                }
            }
            self.weapon_fx
                .footstep(&impact, stages, self.local && impact.entity < 32);
        }
        // FX_AddScheduledEffects + FX_Add after every CGame submission.
        self.weapon_fx.set_fx_light_promotion_level(self.promote_fx_lights);
        if fx_cpu_trace {
            fx_cpu_times[1] = fx_cpu_stage.elapsed().as_secs_f64() * 1000.0;
            fx_cpu_stage = Instant::now();
        }
        let storm = (crate::fx::system::force_lightning_style() == 8 && crate::fx::render_enabled())
            .then_some(crate::cgame::weapon_fx::StormScene {
                models: &dynamic_models, entities: &self.presented_entities,
                followed: followed_entity.as_ref(), game: &self.client_game,
            });
        let mut fx_frame = self.weapon_fx.end_frame_in_scene(storm);
        // Emitters with an attached model submit ordinary refEntities.
        if crate::fx::render_enabled() && !fx_frame.models.is_empty() {
            dynamic_models.extend(self.entity_presenter.present_fx_models(&fx_frame.models));
        }
        self.dynamic_models = Arc::new(dynamic_models);
        let shared_fx_count = fx_frame.shared_draws.as_ref().map_or(0, |draws| draws.len());
        let fx_end_frame_draws = if fx_cpu_trace { shared_fx_count + fx_frame.draws.len() } else { 0 };
        if fx_cpu_trace {
            fx_cpu_times[2] = fx_cpu_stage.elapsed().as_secs_f64() * 1000.0;
            fx_cpu_times[6..9].copy_from_slice(&self.weapon_fx.end_frame_cpu_ms());
            fx_cpu_stage = Instant::now();
        }
        (self.client_perf.fx_worker_wait_ms, self.client_perf.fx_worker_update_ms) =
            self.weapon_fx.worker_frame_timings_ms();
        (self.client_perf.fx_worker_ticks, self.client_perf.fx_worker_deferred,
         self.client_perf.fx_worker_age_ms, self.client_perf.fx_worker_in_flight,
         self.client_perf.fx_snapshot_clone_ms) =
            self.weapon_fx.worker_cadence_stats();
        // A Decal{} with ghoul2decals may also mark an animated character.
        // This is a model-space projection, not an extra billboard in the FX pass.
        if crate::fx::render_enabled() {
            self.player_presenter.add_authored_ghoul2_decals(
                &fx_frame.ghoul2_decals, &self.presented_entities, &self.client_game, target_server_time,
            );
        }

        let (emote_draws, emote_lights) = self.player_presenter.drain_emote_fx();
        fx_frame.draws.extend(emote_draws);
        fx_frame.draws.extend(self.player_presenter.pod_binder_draws(target_server_time));
        self.vehicle_fx = self.player_presenter.vehicle_fx_samples(target_server_time);
        fx_frame.lights.extend(emote_lights);
        // CG_EntityEffects runs once per presented entity on every cgame frame,
        // irrespective of the optional EFX promotion setting.
        fx_frame.lights.extend(self.presented_entities.iter().filter_map(
            crate::cgame::weapon_fx::WeaponFx::constant_entity_light,
        ));
        fx_frame.draws.extend(self.player_presenter.physics_glass_draws(target_server_time));
        // TaystJK only shakes the camera belonging to the charging player.
        // Charge glow is intentionally independent of cg_screenShake.
        if sample_owns_camera && self.screen_shake_level >= 2 {
            if let Some(ps) = self.presented_player_state() {
                if let Some(intensity) = crate::cgame::weapon_fx::weapon_charge_shake(
                    ps.field_i32("weapon").unwrap_or(0),
                    ps.field_i32("weaponstate").unwrap_or(0),
                    ps.field_i32("weaponChargeTime").unwrap_or(0),
                    target_server_time,
                ) {
                    self.event_presenter.add_camera_shake(intensity, 100);
                }
            }
        }
        if self.screen_shake_level >= 1 {
            let view = scene::jka_position(sample.eye_position);
            for shake in &fx_frame.shakes {
                self.event_presenter.do_camera_shake(
                    view,
                    shake.origin,
                    shake.intensity,
                    shake.radius,
                    shake.time_ms,
                );
            }
        }
        let fx_extras_draws = if fx_cpu_trace {
            (shared_fx_count + fx_frame.draws.len()).saturating_sub(fx_end_frame_draws)
        } else { 0 };
        if fx_cpu_trace {
            fx_cpu_times[3] = fx_cpu_stage.elapsed().as_secs_f64() * 1000.0;
            fx_cpu_stage = Instant::now();
        }
        let projectile_emitters = self.weapon_fx.take_projectile_light_requests();
        if self.promote_fx_lights == 2 {
            // Effects' animated primitive draws can expire between fxFPS ticks.
            // The live missile position is sampled per presentation frame.
            // Resolve all material evidence using the map-worker's catalog.
            let mut anchored = Vec::new();
            for (effect, origin, _direction) in projectile_emitters {
                if let Some(candidate) = self.fx_light_promoter.projectile_candidate(&effect, origin) {
                    anchored.push(candidate);
                }
            }
            // A live projectile emitter supersedes nearby trail samples from
            // the same shader. The existing spatial merge remains unchanged.
            fx_frame.auto_light_candidates.retain(|trail| {
                !anchored.iter().any(|current| {
                    current.shader.eq_ignore_ascii_case(&trail.shader)
                        && current.kind == trail.kind
                        && current.origin.iter().zip(trail.origin).map(|(a, b)| (*a - b) * (*a - b)).sum::<f32>() < 120.0 * 120.0
                })
            });
            fx_frame.auto_light_candidates.extend(anchored);
        }
        if self.promote_fx_lights > 0 {
            let promoter = &mut self.fx_light_promoter;
            let presenter = &mut self.entity_presenter;
            let mut resolve = |shader: &str| presenter.fx_material_stages(shader);
            let promoted = promoter.promote(
                &fx_frame.auto_light_candidates, &mut resolve, target_server_time, self.promote_fx_lights,
            );
            fx_frame.lights.extend(promoted);
            if fx_frame.lights.len() > 1 {
                crate::fx::light_promotion::prioritize_runtime_lights(&mut fx_frame.lights);
            }
        }
        if crate::fx::diagnostics::enabled() {
            use crate::fx::diagnostics as diag;
            diag::set(diag::PROMOTION_LEVEL, self.promote_fx_lights as u64);
            diag::add(diag::FX_DRAW_TOTAL, (shared_fx_count + fx_frame.draws.len()) as u64);
            diag::add(diag::FX_DRAW_LINES, fx_frame.shared_draws.iter().flat_map(|draws| draws.iter())
                .chain(fx_frame.draws.iter())
                .filter(|draw| matches!(draw, crate::fx::system::FxDraw::Line { .. } | crate::fx::system::FxDraw::Rope { .. })).count() as u64);
            diag::report_if_due();
        }
        if !crate::fx::render_enabled() {
            // Presentation-only A/B: preserve FX scheduler state, authored
            // audio/camera shakes and persistent marks while suppressing ALL
            // output that reaches the renderer, including FX-derived lighting.
            fx_frame.draws.clear();
            fx_frame.shared_draws = None;
            fx_frame.draw_overrides.clear();
            fx_frame.blades.clear();
            fx_frame.lights.clear();
            fx_frame.auto_light_candidates.clear();
            fx_frame.gpu_sprite_draw_indices.clear();
            fx_frame.gpu_sparks = None;
            fx_frame.runner_draws.clear();
        }
        if fx_cpu_trace {
            fx_cpu_times[4] = fx_cpu_stage.elapsed().as_secs_f64() * 1000.0;
            fx_cpu_stage = Instant::now();
        }
        let fx_draw_count = fx_frame.shared_draws.as_ref().map_or(0, |draws| draws.len()) + fx_frame.draws.len();
        let fx_light_count = fx_frame.lights.len();
        let fx_mesh_count = if fx_cpu_trace {
            fx_frame.shared_draws.iter().flat_map(|draws| draws.iter())
                .chain(fx_frame.draws.iter())
                .filter(|draw| matches!(draw, crate::fx::system::FxDraw::Mesh { .. })).count()
        } else { 0 };
        self.gpu_commands = fx_frame.gpu_sparks.take();
        self.gpu_draw_indices = std::mem::take(&mut fx_frame.gpu_sprite_draw_indices);
        self.fx_runner_draws = fx_frame.runner_draws;
        self.fx_draws = crate::fx::system::FxDrawStream::from_parts(
            fx_frame.shared_draws.take(), std::mem::take(&mut fx_frame.draw_overrides),
            std::mem::take(&mut fx_frame.draws),
        );
        // At very high frame rates an idle map was allocating/dropping two
        // Arc<Vec<..>> headers on every client frame even with no saber blades
        // or FX lights. Existing snapshots may still own the prior Arc; keep
        // that same immutable empty Arc instead of allocating a new one.
        if !fx_frame.blades.is_empty() || !self.fx_blades.is_empty() {
            self.fx_blades = Arc::new(
                fx_frame.blades.iter().map(|blade| crate::renderer::CloudForegroundBlade {
                    start: scene::render_position(blade.start),
                    end: scene::render_position(blade.end),
                    radius: blade.radius,
                }).collect(),
            );
        }
        if !fx_frame.lights.is_empty() || !self.fx_lights.is_empty() {
            self.fx_lights = Arc::new(
                fx_frame.lights.iter().filter_map(TransientLight::from_fx).collect(),
            );
        }
        if !self.suppress_audio {
            if let Some(sound) = &mut self.sound_presenter {
                for fx_sound in &fx_frame.sounds {
                    sound.play_fx_sound(&fx_sound.qpath, fx_sound.origin, fx_sound.entity, fx_sound.channel);
                }
            }
        }
        self.client_perf.fx_ms = fx_started.elapsed().as_secs_f64() * 1000.0;
        if fx_cpu_trace {
            fx_cpu_times[5] = fx_cpu_stage.elapsed().as_secs_f64() * 1000.0;
            report_fx_cpu_trace(fx_cpu_times, fx_draw_count, fx_light_count, fx_mesh_count,
                fx_end_frame_draws, fx_extras_draws);
        }
        let ghoul2 = self.player_presenter.perf_stats();
        self.client_perf.ghoul2_pose_ms = ghoul2.pose_ms;
        self.client_perf.ghoul2_motion_pose_ms = ghoul2.motion_pose_ms;
        self.client_perf.ghoul2_skin_ms = ghoul2.skin_ms;
        self.client_perf.ghoul2_bolt_ms = ghoul2.bolt_ms;
        self.client_perf.ghoul2_pose_evals = ghoul2.pose_evals;
        self.client_perf.ghoul2_motion_pose_evals = ghoul2.motion_pose_evals;
        self.client_perf.ghoul2_bolt_queries = ghoul2.bolt_queries;
        self.client_perf.ghoul2_surfaces = ghoul2.surfaces_skinned;
        self.client_perf.ghoul2_vertices = ghoul2.vertices_skinned;
        self.client_perf.ghoul2_frustum_tests = ghoul2.frustum_tests;
        self.client_perf.ghoul2_frustum_culled = ghoul2.frustum_culled;
        self.client_perf.ghoul2_lod_counts = ghoul2.lod_counts;
        self.client_perf.dynamic_surfaces =
            u32::try_from(self.dynamic_models.len()).unwrap_or(u32::MAX);
        self.client_perf.dynamic_vertices = self
            .dynamic_models
            .iter()
            .map(|surface| surface.vertex_count() as u64)
            .sum();
        self.client_perf.dynamic_indices = self
            .dynamic_models
            .iter()
            .map(|surface| surface.index_count() as u64)
            .sum();
        if let Some(props) = self.static_props.as_ref() {
            self.client_perf.dynamic_surfaces += props.opaque_count as u32;
            self.client_perf.dynamic_vertices += props.vertices;
            self.client_perf.dynamic_indices += props.indices;
        }

        let completed = self.eof
            && self.next_snapshot.is_none()
            // Once App freezes the demo at EOF, subsequent render frames should
            // simply keep presenting that final snapshot rather than repeatedly
            // reporting completion. Seeking backwards and resuming makes rate > 0
            // again, so reaching EOF later still produces one completion edge.
            && self.timeline.is_some_and(|timeline| timeline.rate > 0.0)
            && self
                .current_snapshot
                .as_ref()
                .is_some_and(|snapshot| target_server_time >= snapshot.server_time);
        // OpenJK assigns cg.time from the CGame frame's serverTime. Keep the
        // successful frame time for jaPRO asynchronous commands such as `/do`.
        self.cgame_time = target_server_time;
        // TaystJK CG_Player replaces cg.refdef.vieworg with the head bolt under
        // cg_fpls 1 and 2, dropping the step, landing and bob offsets already in it.
        // Studio shots keep their authored camera.
        let mut sample = sample;
        self.fpls_view = self.player_presenter.take_fpls_view_origin()
            .filter(|_| !self.studio_camera_active)
            .map(|(number, eye)| (number, scene::render_position(eye)));
        if let Some((number, eye)) = self.fpls_view {
            self.view_offset_z = 0.0;
            if first_person_saber && followed_entity_num == Some(number) {
                sample.eye_position = eye;
            }
        }
        Ok((
            if completed {
                DemoAdvance::Completed
            } else {
                DemoAdvance::Running
            },
            sample,
        ))
    }
}
