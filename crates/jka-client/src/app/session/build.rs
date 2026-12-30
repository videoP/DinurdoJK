//! Session build.
use crate::app::{App, Arc, EntityPresenter, GameSession, LocalServer, Path, PlayerPresenter, Instant};

/// `App::build_cgame_cpu_assets`: Siege data, player and entity presenters, FX reader.
pub(in crate::app) type CgameCpuAssets = (
    jka_assets::siege::SiegeCatalog,
    Vec<jka_assets::siege::SiegeClassVisual>,
    PlayerPresenter,
    EntityPresenter,
    jka_assets::pk3::AssetSearchPath,
);

/// CGame assets for a local map, built beside the map preparation.
pub(in crate::app) struct LocalCgamePrep {
    request_id: u64,
    pbr: bool,
    allow_asset_overrides: bool,
    assets: std::sync::mpsc::Receiver<Result<CgameCpuAssets, String>>,
}

impl App {
    fn cached_echo_geometry(
        &self,
        name: &str,
        sound: &crate::cgame::sound_presenter::SoundPresenter,
    ) -> Option<jka_audio::EchoGeometryInput> {
        let Some(cache) = self.prepared_map_cache.as_ref() else {
            eprintln!("ACOUSTICS {name}: no prepared map cache; reading the BSP again");
            return None;
        };
        let (token, variant) = cache.map.shader_vfs.as_ref()?;
        if Self::normalized_bsp_name(&cache.label) != Self::normalized_bsp_name(name) {
            eprintln!("ACOUSTICS {name}: prepared map cache is {}; reading the BSP again", cache.label);
            return None;
        }
        if !sound.matches_echo_vfs(name, token, *variant, cache.prepare_options.allow_asset_overrides) {
            // The sound VFS reads the BSP itself, but the clip-map solids
            // are the loaded level's collision world either way.
            let solids = cache.map.echo_geometry.as_ref().and_then(jka_audio::EchoGeometryInput::solids);
            return sound.echo_geometry_input(name).map(|input| input.with_solids(solids));
        }
        cache.map.echo_geometry.clone()
    }

    pub(in crate::app) fn build_cgame_cpu_assets(
        base: &Path,
        game: Option<&Path>,
        pbr: bool,
        allow_asset_overrides: bool,
    ) -> Result<
        CgameCpuAssets,
        String,
    > {
        Self::build_cgame_cpu_assets_cancellable(
            base,
            game,
            pbr,
            allow_asset_overrides,
            &std::sync::atomic::AtomicBool::new(false),
        )
    }

    /// `build_cgame_cpu_assets` for speculative workers: `cancel` is checked
    /// between the expensive stages so a superseded prep (for example the base
    /// prep started at connect before infoResponse named a mod) stops competing
    /// with the map loader for CPU and archive IO.
    pub(in crate::app) fn build_cgame_cpu_assets_cancellable(
        base: &Path,
        game: Option<&Path>,
        pbr: bool,
        allow_asset_overrides: bool,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<
        CgameCpuAssets,
        String,
    > {
        let cancelled = || {
            cancel
                .load(std::sync::atomic::Ordering::Relaxed)
                .then(|| "CGame prep superseded".to_owned())
        };
        let open = || {
            jka_assets::pk3::AssetSearchPath::open_game(base, game).map(|mut assets| {
                assets.set_allow_asset_overrides(allow_asset_overrides);
                assets
            })
        };
        if let Some(error) = cancelled() { return Err(error); }
        let mut assets = open().map_err(|error| format!("ASSET PATH ERROR: {error}"))?;
        let siege_catalog = jka_assets::siege::load_siege_catalog(&mut assets)
            .map_err(|error| format!("SIEGE DATA LOAD ERROR: {error}"))?;
        let siege_classes = siege_catalog.visuals();
        devprintln!(
            1,
            "CGAME: loaded {} Siege classes, {} teams, {} maps",
            siege_catalog.classes.len(), siege_catalog.teams.len(), siege_catalog.maps.len()
        );
        if let Some(error) = cancelled() { return Err(error); }
        // One authoritative VFS snapshot for all three presenters. A fork is
        // cheap and preserves package order, override policy and pure rules.
        let entity_assets = assets.fork();
        let fx_assets = assets.fork();
        let mut player_presenter = PlayerPresenter::new(assets, pbr)
            .map_err(|error| format!("PLAYER ASSET ERROR: {error}"))?;
        if jka_assets::pk3::configured_filesystem_roots(base).active_jk2.is_some() {
            player_presenter.use_jk2_saber_defaults();
        }
        if let Some(error) = cancelled() { return Err(error); }
        let shaders = player_presenter.shader_definitions_for(pbr);
        let entity_presenter = EntityPresenter::new_with_shared_shaders(entity_assets, pbr, shaders)
            .map_err(|error| format!("ENTITY ASSET ERROR: {error}"))?;
        if let Some(error) = cancelled() { return Err(error); }
        Ok((siege_catalog, siege_classes, player_presenter, entity_presenter, fx_assets))
    }

    /// CL_InitCGame's asset side: Siege classes and the player, entity, FX
    /// and sound presenters for a new CGame (demo or live).
    pub(in crate::app) fn build_game_session(
        &self,
        qpath: String,
        source: String,
        demo_bytes: Vec<u8>,
    ) -> Result<GameSession, String> {
        self.build_game_session_with_game(qpath, source, demo_bytes, self.game.as_deref(), None)
    }

    /// CGame of a demo whose map request `request_id` is already running. That
    /// request also started the asset side. The index reads the whole recording
    /// and nothing needs it before playback, so it stays off this thread.
    pub(in crate::app) fn build_demo_session(
        &mut self, qpath: String, source: String, demo_bytes: Vec<u8>, request_id: Option<u64>,
    ) -> Result<GameSession, String> {
        let demo_bytes: Arc<[u8]> = Arc::from(demo_bytes);
        let recording = Arc::clone(&demo_bytes);
        let indexing = std::thread::Builder::new().name("jka-demo-index".into())
            .spawn(move || GameSession::index_recording(&recording)).ok();
        let demo_index = if indexing.is_some() { None } else { GameSession::index_recording(&demo_bytes) };
        let prepared = request_id.and_then(|id| self.take_local_cgame_prep(id));
        let game = self.game.clone();
        let mut session = self.build_recorded_session(
            qpath, source, demo_bytes, demo_index, game.as_deref(), prepared)?;
        session.pending_demo_index = indexing;
        Ok(session)
    }

    pub(in crate::app) fn build_game_session_with_game(
        &self, qpath: String, source: String, demo_bytes: Vec<u8>, game: Option<&Path>,
        prepared: Option<CgameCpuAssets>,
    ) -> Result<GameSession, String> {
        let demo_index = GameSession::index_recording(&demo_bytes);
        self.build_recorded_session(qpath, source, Arc::from(demo_bytes), demo_index, game, prepared)
    }

    fn build_recorded_session(
        &self, qpath: String, source: String, demo_bytes: Arc<[u8]>,
        demo_index: Option<Arc<crate::app::DemoIndex>>, game: Option<&Path>,
        prepared: Option<CgameCpuAssets>,
    ) -> Result<GameSession, String> {
        let (siege_catalog, siege_classes, player_presenter, entity_presenter, fx_assets) = match prepared {
            Some(prepared) => prepared,
            None => Self::build_cgame_cpu_assets(
                &self.base,
                game,
                self.video.pbr,
                self.video.allow_asset_overrides,
            )?,
        };
        let mut session = GameSession::new_with_recording(
            qpath,
            source,
            demo_bytes,
            demo_index,
            siege_catalog,
            siege_classes,
            player_presenter,
            entity_presenter,
            crate::cgame::weapon_fx::WeaponFx::new(fx_assets),
            self.forced_player_models.clone(),
        );
        self.configure_game_session(&mut session, game, true);
        Ok(session)
    }

    /// Studio builds CPU assets/indexing on a worker, then installs owner-thread
    /// settings and audio here. Its map comes from its own loader, never gameplay.
    pub(in crate::app) fn configure_game_session(
        &self, session: &mut GameSession, game: Option<&Path>, inherit_map: bool,
    ) {
        session.water_wake_mode = self.video.water_wake;
        jka_river::river_ninja::set_impact_strength(self.video.water_impact_strength);
        session.ocean_ninja_enabled = jka_ninja::INCLUDED && self.video.ocean && self.video.ocean_settings.ninja_wake_requested();
        session.lake_wakes_enabled = self.video.water_wake == 2 && self.video.ocean && self.video.ocean_settings.backend == 3 && self.video.ocean_settings.interaction && self.video.ocean_settings.interaction_strength > 0.0;
        session.ocean_interaction_enabled = self.video.ocean && self.video.ocean_settings.interaction && self.video.water_wake == 2;
        session.set_fx_light_promotion_catalog(Arc::clone(&self.fx_light_promotion_catalog));
        session
            .weapon_fx
            .set_modern_sabers(self.video.modern_sabers);
        session.weapon_fx.set_saber_core_mode(self.video.saber_core_mode);
        session
            .weapon_fx
            .set_saber_impact_fx(self.video.saber_impact_fx);
        session.weapon_fx.set_saber_marks(self.video.saber_marks);
        session.weapon_fx.set_mark_count(self.video.mark_count as usize);
        if inherit_map { session
            .weapon_fx
            .set_collision_world(self.map_collision.clone());
        session
            .weapon_fx
            .set_mark_surfaces(self.map_mark_surfaces.clone());
        session.weapon_fx.set_inline_model_bounds(Arc::clone(&self.map_inline_model_bounds));
        session.weapon_fx.set_inline_model_glass_faces(Arc::clone(&self.map_inline_model_glass_faces)); }
        session.weapon_fx.set_runner_culling(self.video.fx_occlusion == 1 || crate::ninja_fire_debug::promotion_enabled());
        self.configure_session_presenters(session, inherit_map);
        if self.audio.game.blood != 0 && (!inherit_map || session.phase != crate::app::SessionPhase::WaitingForMap) {
            if let Err(error) = session.weapon_fx.reload_blood_assets(&self.base, game) {
                log::warn!("[BLOOD] {error}");
            }
        }
        session
            .client_game
            .set_predicted_event_correction(self.network.correct_predicted_events);
        self.attach_session_sound_presenter(session, game, inherit_map);
    }

    /// Settings and map state of the player and entity presenters.
    fn configure_session_presenters(&self, session: &mut GameSession, inherit_map: bool) {
        if inherit_map {
            session.entity_presenter.set_static_models(Arc::clone(&self.map_static_models));
        }
        session.entity_presenter.set_static_md3_instances(self.video.static_md3_instances);
        session.entity_presenter.set_static_md3_bvh(self.video.static_md3_bvh);
        session.entity_presenter.set_static_md3_pvs_fallback(self.video.static_md3_pvs_fallback);
        session.entity_presenter.set_occlusion_stats(self.video.occlusion_stats);
        if inherit_map {
            session.player_presenter.set_collision_world(self.map_collision.clone());
        }
        self.apply_session_motion_fx_settings(session);
        self.apply_session_fx_lod_and_client_options(session);
        if inherit_map {
            if let Err(error) = session.player_presenter.set_physics_map_mesh(&self.map_physics_collision) {
                eprintln!("RAPIER MAP COLLISION ERROR: {error}");
            }
        }
    }

    /// The running session still draws models with the materials of the other
    /// `r_pbr` value: it outlives the `vid_restart` that applies the change.
    pub(in crate::app) fn session_materials_stale(&self) -> bool {
        self.game_session.as_ref()
            .is_some_and(|session| session.entity_presenter.shader_definitions_for(self.video.pbr).is_none())
    }

    /// Give a session kept across a map rebuild presenters for the current
    /// `r_pbr`. Game state, effects and sound do not depend on it and stay.
    pub(in crate::app) fn refresh_session_materials(&mut self, request_id: u64) {
        if !self.session_materials_stale() { return; }
        let assets = match self.take_local_cgame_prep(request_id) {
            Some(assets) => Ok(assets),
            None => Self::build_cgame_cpu_assets(
                &self.base, self.game.as_deref(), self.video.pbr, self.video.allow_asset_overrides),
        };
        let (_, _, player, entity, _) = match assets {
            Ok(assets) => assets,
            Err(error) => {
                eprintln!("PBR CHANGE: keeping the old model materials: {error}");
                return;
            }
        };
        let Some(mut session) = self.game_session.take() else { return; };
        session.player_presenter = player;
        session.entity_presenter = entity;
        session.dynamic_models = Arc::new(Vec::new());
        session.static_props = None;
        session.fx_light_promoter.invalidate_materials();
        self.configure_session_presenters(&mut session, true);
        session.player_presenter.set_shader_remaps(self.shader_remaps.clone());
        session.entity_presenter.set_shader_remaps(self.shader_remaps.clone());
        self.game_session = Some(session);
    }

    pub(in crate::app) fn load_local_saber_movement(
        &self,
    ) -> Result<[jka_movement::SaberMovementInfo; 2], String> {
        let mut assets =
            jka_assets::pk3::AssetSearchPath::open_game(&self.base, self.game.as_deref())
                .map_err(|error| format!("LOCAL SABER ASSET PATH ERROR: {error}"))?;
        assets.set_allow_asset_overrides(self.video.allow_asset_overrides);
        let definitions = jka_assets::saber::load_saber_definitions(&mut assets)
            .map_err(|error| format!("LOCAL SABER DEFINITION ERROR: {error}"))?;
        Ok(crate::local_server::saber_movement_loadout(
            &definitions,
            [
                &self.solo_client_info.saber_name,
                &self.solo_client_info.saber2_name,
            ],
            true,
        ))
    }

    /// Start the asset side of a local map's CGame while its map prepares.
    pub(in crate::app) fn start_local_cgame_prep(&mut self, request_id: u64) {
        let (base, game) = (self.base.clone(), self.game.clone());
        let (pbr, allow_asset_overrides) = (self.video.pbr, self.video.allow_asset_overrides);
        let (tx, assets) = std::sync::mpsc::sync_channel(1);
        let spawned = std::thread::Builder::new().name("jka-local-cgame-prep".into()).spawn(move || {
            let _ = tx.send(Self::build_cgame_cpu_assets(&base, game.as_deref(), pbr, allow_asset_overrides));
        });
        self.local_cgame_prep = spawned.is_ok()
            .then_some(LocalCgamePrep { request_id, pbr, allow_asset_overrides, assets });
    }

    /// The assets prepared for `request_id`, unless the settings or mounted
    /// packages they were built from changed. The caller then builds them itself.
    pub(in crate::app) fn take_local_cgame_prep(&mut self, request_id: u64) -> Option<CgameCpuAssets> {
        let prep = self.local_cgame_prep.take().filter(|prep| prep.request_id == request_id
            && prep.pbr == self.video.pbr && prep.allow_asset_overrides == self.video.allow_asset_overrides)?;
        let assets = prep.assets.recv().ok()?.ok()?;
        let mounted = jka_assets::pk3::AssetSearchPath::open_game(&self.base, self.game.as_deref()).ok()?;
        (assets.4.index_token() == mounted.index_token()).then_some(assets)
    }

    /// Build CGame for the in-process one-client server. The local authority
    /// publishes decoded snapshots/configstrings at the same boundary as the
    /// network decoder, so presentation/FX never needs a solo-only branch.
    pub(in crate::app) fn build_local_game_session(
        &self,
        server: &LocalServer,
        prepared: Option<CgameCpuAssets>,
    ) -> Result<GameSession, String> {
        let mut session = self.build_game_session_with_game(
            format!("local:{}", server.map_name()),
            "in-process local server".to_owned(),
            Vec::new(),
            self.game.as_deref(),
            prepared,
        )?;
        session.live = true;
        session.local = true;
        session.map_name = Some(server.map_name().to_owned());
        // The generic session constructor runs before the local server's map
        // name is available. Initialize authored acoustics now, rather than
        // leaving a local game with an empty EAL state until the next map load.
        if let Some(sound) = session.sound_presenter.as_mut() {
            let geometry = self.cached_echo_geometry(server.map_name(), sound);
            sound.set_prepared_eal_map(server.map_name(), geometry, self.map_collision.as_ref());
        }
        session
            .client_game
            .reset_gamestate(server.configstrings(), 0);
        Ok(session)
    }

    /// Enqueue the latest authoritative local state exactly where a decoded
    /// `svc_snapshot` would enter a network GameSession.
    pub(in crate::app) fn push_local_snapshot(&mut self, force: bool) {
        // Keep the local authority on the same ordering as CL_ParseServerMessage:
        // reliable server commands are made visible to CGame before the snapshot
        // that advances `server_command_num` and executes them.
        if !self.game_session.as_ref().is_some_and(|session| session.local) {
            return;
        }
        let (commands, snapshot) = {
            let Some(server) = self.local_server.as_mut() else { return };
            let snapshot = server.take_snapshot(force);
            let commands = server.drain_server_commands();
            (commands, snapshot)
        };
        let session = self
            .game_session
            .as_mut()
            .expect("local game session checked above");
        for command in commands {
            session.client_game.queue_server_command(command);
        }
        let Some(snapshot) = snapshot else { return };
        if session.live_snapshots.len() >= 128 {
            session.live_snapshots.pop_front();
        }
        session.snapshots = session.snapshots.saturating_add(1);
        if matches!(crate::cgame::remote_smoothing::mode(), 2..=5) {
            session.remote_smoothing.receive(&snapshot, Instant::now());
        }
        session.live_snapshots.push_back(snapshot);
    }

    pub(in crate::app) fn sync_local_client_info(&mut self) {
        self.solo_client_info.female = self.network.sex.as_bytes().first()
            .is_some_and(|byte| byte.eq_ignore_ascii_case(&b'f'));
        let saber_movement = self.load_local_saber_movement();
        let value = {
            let Some(server) = self.local_server.as_mut() else {
                return;
            };
            server.set_client_info(&self.solo_client_info);
            match saber_movement {
                Ok(sabers) => {
                    if let Err(error) = server.set_saber_movement_info(sabers) {
                        eprintln!("LOCAL SABER MOVEMENT UPDATE ERROR: {error}");
                    }
                }
                Err(error) => eprintln!("{error}"),
            }
            server.player_configstring().map(|value| value.to_vec())
        };
        if let (Some(value), Some(session)) = (
            value,
            self.game_session.as_mut().filter(|session| session.local),
        ) {
            session
                .client_game
                .set_configstring(crate::cgame::CS_PLAYERS, value);
        }
    }

    pub(in crate::app) fn apply_session_motion_fx_settings(&self, session: &mut GameSession) {
        session
            .player_presenter
            .set_head_look_mode(self.head_look);
        session.player_presenter.set_swim_tilt(self.swim_tilt);
        session.player_presenter.set_swim_turn_bank(self.swim_turn_bank);
        session.player_presenter.set_move_lean(self.move_lean);
        session.player_presenter.set_jk2_lean_fix(self.jk2_lean_fix);
        session
            .player_presenter
            .set_saber_team_colors(self.saber_team_colors);
        session
            .player_presenter
            .set_saber_staff_multi_color(self.saber_staff_multi_color);
        session.weapon_fx.set_saber_trail(self.saber_trail);
        session.player_presenter.set_speed_trail(self.speed_trail);
        session.player_presenter.set_force_protect_style(self.force_protect_style);
        session.player_presenter.set_force_absorb_style(self.force_absorb_style);
        session.player_presenter.set_always_show_absorb(self.always_show_absorb);
        session.player_presenter.set_force_rage_style(self.force_rage_style);
        session.player_presenter.set_force_grip_style(self.force_grip_style);
        session.player_presenter.set_force_boon_style(self.force_boon_style);
        session.weapon_fx.set_simulated_projectiles(self.simulated_projectiles);
        session.weapon_fx.set_fx_fps_settings(
            self.video.fx_fps, self.video.fx_fps_scope, self.video.fx_fps_game,
        );
        session.weapon_fx.set_fx_physics(self.video.fx_physics);
    }

    pub(in crate::app) fn apply_session_fx_lod_and_client_options(&self, session: &mut GameSession) {
        session.weapon_fx.set_fx_lod(
            self.video.fx_lod,
            self.video.fx_count_scale,
            self.video.fx_lod_scale,
        );
        session.weapon_fx.set_fx_smoke_duration_scale(self.video.fx_smoke_duration_scale);
        session.promote_fx_lights = self.video.promote_fx_lights;
        session.apply_client_options(
            self.screen_shake,
            self.audio.game,
            self.video.footprints,
            self.japro_cg,
            self.network.plugin_disable,
        );
    }

    pub(in crate::app) fn attach_live_sound_presenter(&self, session: &mut GameSession) {
        self.attach_session_sound_presenter(session, self.game.as_deref(), true);
    }

    fn attach_session_sound_presenter(&self, session: &mut GameSession, game: Option<&Path>, inherit_map: bool) {
        match jka_assets::pk3::AssetSearchPath::open_game(&self.base, game) {
            Ok(assets) => {
                let mut sound = crate::cgame::sound_presenter::SoundPresenter::new(
                    assets,
                    self.audio.mix_khz,
                    self.audio.may_use_steam(),
                    self.audio.steam_audio_binaural,
                    self.audio.steam_audio_environmental,
                );
                sound.set_steam_audio_hrtf_interpolation(self.audio.steam_audio_hrtf_interpolation);
                sound.set_eal_hrtf_enabled(self.audio.eal_hrtf);
                sound.set_echofield_settings(self.audio.echofield_settings);
                sound.set_positional_audio(self.audio.positional_audio, self.audio.eal_fallback, self.audio.acoustic_data_eal, None);
                sound.set_eal_debug_mode(self.audio.eal_debug_mode);
                let (effects, voice, separation) = self.effective_audio_mix();
                sound.set_mix(effects, voice, separation);
                sound.set_game_sounds(self.audio.game);
                sound.set_music_volume(self.effective_music_volume());
                sound.set_emote_music_volume(self.effective_emote_music_volume());
                sound.set_underwater_mode(self.audio.underwater);
                sound.set_river_volume(self.audio.river_volume);
                sound.set_water_sound_settings(self.audio.water_sounds);
                sound.set_ambient_volume(self.audio.ambient_volume);
                sound.set_underwater_oceans(&self.authored_oceans);
                if inherit_map { sound.set_inline_model_midpoints(Arc::clone(&self.map_inline_model_midpoints)); }
                if inherit_map { sound.set_steam_audio_map(
                    self.steam_audio_acoustic_mesh.clone(),
                    self.steam_audio_bake.clone(),
                ); }
                if let Some(map_name) = session.map_name.as_deref() {
                    let geometry = self.cached_echo_geometry(map_name, &sound);
                    sound.set_prepared_eal_map(map_name, geometry, if inherit_map { self.map_collision.as_ref() } else { None });
                }
                session.sound_presenter = Some(sound);
            }
            Err(error) => eprintln!("AUDIO ASSET PATH UNAVAILABLE: {error}"),
        }
    }
}
