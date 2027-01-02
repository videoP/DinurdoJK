//! Initialize.
use crate::app::{
    config, hitch, mpsc, normalize_anti_aliasing, quality, scene, server_browser,
    spawn_map_loader, ui, ui_catalog, App, Arc, AssetFilter, BTreeMap, BindKey, Bindings,
    BrowserUiState, Camera, ChatLogRangeFilter, ChatMode, ClientInfo, ConsoleSize,
    DemoConsoleFilter, DemoInspectorTab, DemoViewMode, EntityGraphUi, ShaderRemapUi, SettingsPageUi, EventLoopProxy, ForcedPlayerModels,
    FrontendPage, HashMap, HashSet, Instant, KeyCode, MapLoadingState, ModifiersState, OverlayMode,
    PathBuf, PerfStats, PhysicsMapMesh, ProfileStudioCamera, SpectatorCameraState, ThirdPersonCameraState,
    UserEvent, VecDeque, VideoSection, VideoSettings, ViewLatchMode,
    DEMO_EXPORT_DEFAULT_FPS, DEMO_FREE_SPEED_DEFAULT_INDEX, DemoVideoPreset,
};

fn migrate_portable_config(
    base: &std::path::Path,
    game: Option<&std::path::Path>,
    settings_dir: &std::path::Path,
    config_path: &std::path::Path,
) -> Result<(), String> {
    // First-time relocation must not silently reset an existing user's
    // config. Migrate the old portable config exactly once; all subsequent
    // reads/writes use the new writable root.
    if !config_path.exists() {
        let old_dir = jka_assets::pk3::active_game_directory(base, game);
        let old_config = old_dir.join("DinurdoJK.cfg");
        if old_config.as_path() != config_path && old_config.is_file() {
            std::fs::create_dir_all(settings_dir)
                .map_err(|e| format!("Couldn't create homepath directory: {e}"))?;
            std::fs::copy(&old_config, config_path)
                .map_err(|e| format!("Couldn't migrate {}: {e}", old_config.display()))?;
        }
    }
    Ok(())
}

impl App {
    pub fn new(
        base: PathBuf,
        game: Option<PathBuf>,
        initial_source: scene::MapSource,
        launch_map: bool,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<Self, String> {
        // main.rs configures roots before the index prewarm. Direct App::new
        // callers (unit tests/tooling) retain a portable default.
        let fs_roots = jka_assets::pk3::configured_filesystem_roots(&base);
        let assets_present = super::asset_mapping::jka_assets_present(&base, &fs_roots);
        // Saved roots that failed validation were replaced by defaults at
        // startup; show the screen with the reason even if assets were found.
        let asset_mapping = match super::asset_mapping::startup_notice() {
            Some((message, configured)) => Some(super::asset_mapping::AssetMappingState::from_startup_notice(
                configured, &base, message, assets_present,
            )),
            None => (!assets_present)
                .then(|| super::asset_mapping::AssetMappingState::new(&fs_roots, &base)),
        };
        let missing_retail_assets = !assets_present;
        let map_loader_latest_requested = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let loader_tx = spawn_map_loader(
            base.clone(),
            proxy.clone(),
            Arc::clone(&map_loader_latest_requested),
        )?;
        let log_rx = crate::logging::subscribe();
        let settings_dir = jka_assets::pk3::game_write_directory(&base, game.as_deref());
        let extensions = crate::extensions::Manager::spawn(base.clone(), game.clone())?;
        // External LUTs must be listed before the saved r_colorLut is parsed.
        crate::color_lut::scan_external(&base, game.as_deref());
        crate::startup_timeline::mark(crate::startup_timeline::Milestone::LutScanReady);
        let config_path = settings_dir.join("DinurdoJK.cfg");
        migrate_portable_config(&base, game.as_deref(), &settings_dir, &config_path)?;
        // GI strength is a process-global live cvar. Start from its neutral
        // default before restoring any explicit archived value for this config.
        crate::renderer::set_world_gi_strength(1.0);
        crate::renderer::set_dynamic_gi_strength(1.0);
        let mut video = config::load_video_settings(&config_path);
        // These cvars keep real, independently archived values. Restore the
        // global renderer switches (especially RGB565/D16) before the first
        // renderer/swapchain is constructed, not through a preset replay.
        crate::renderer::set_rgb565_requested(video.rgb565);
        crate::renderer::set_igpu_depth_requested(video.igpu_memory_ab);
        crate::renderer::set_igpu_ab_mode(video.igpu_ab);
        crate::renderer::set_collision_world_only(video.collision_world);
        crate::renderer::set_shitter_precompute_enabled(video.shitter_precompute);
        crate::renderer::set_shitter_sort_enabled(video.shitter_sort);
        crate::renderer::set_competitive_ab_mode(video.competitive_ab);
        crate::logging::set_developer_level(video.developer_level);
        crate::logging::set_renderer_verbose_level(video.renderer_verbose);
        let audio = config::load_audio_settings(&config_path);
        jka_audio::eal_worker::set_vercidium_stronger_obstruction(audio.vercidium_stronger_obstruction);
        crate::ninja_blood::set_enabled(audio.game.blood != 0);
        let mut presentation =
            config::load_client_presentation_settings(&config_path);
        presentation.palette.apply();
        let palette_library = crate::palette::library::Library::load(settings_dir.join("ui-palettes.json"));
        crate::cgame::remote_smoothing::set_mode(presentation.smooth_clients);
        ui::movement_components::normalize(&mut presentation.strafe_helper.flags,
            &mut presentation.japro.speedometer.flags);
        // OpenJK/TaystJK mirror cg_drawTeamOverlay into the read-only CVAR_USERINFO
        // key `teamoverlay`; the server uses it to decide whether to send tinfo.
        presentation.network.team_overlay = presentation.team_overlay.mode > 0;
        let forced_player_models = match ForcedPlayerModels::parse(&presentation.force_model) {
            Ok(parsed) => parsed,
            Err(error) => {
                eprintln!("Ignoring invalid cg_forceModel from config: {error}");
                presentation.force_model = "0".to_owned();
                None
            }
        };
        // AO modes are mutually exclusive so startup/config A/B tests never pay for both.
        if video.static_bsp_ao {
            video.ssao = false;
        }
        // AA is a single user-facing choice. Resolve conflicting MSAA/FXAA/TAA
        // settings so disabled modes do not keep hidden cost.
        let aa_normalized = normalize_anti_aliasing(&mut video);
        let mut bindings = Bindings::load(&config_path);
        // OpenJK's scoreboard is normally on Tab. Preserve an existing Tab bind,
        // but make +scores the default when this config has no Tab assignment.
        let tab = BindKey::Keyboard(KeyCode::Tab);
        if bindings.get(tab).is_none() {
            bindings.set(tab, "+scores");
        }
        crate::startup_timeline::mark(crate::startup_timeline::Milestone::ConfigReady);
        let fps_cap_input = video.fps_cap.to_string();
        let default_video = VideoSettings::default();
        crate::emotes::set_effects_enabled(video.emote_effects);
        crate::renderer::set_lava_enhanced_wake(video.water_wake == 2);
        let sun_custom_initialized = video.sun_override
            || (video.sun_yaw - default_video.sun_yaw).abs() > 0.0001
            || (video.sun_pitch - default_video.sun_pitch).abs() > 0.0001
            || (video.sun_intensity - default_video.sun_intensity).abs() > 0.0001
            || video.sun_color != default_video.sun_color;
        // If no native client config exists yet, persist the effective defaults
        // shortly after startup. Also rewrite
        // configs that stacked multiple AA methods.
        let mut config_dirty = !config_path.is_file() || aa_normalized;
        let fresh_install = !config_path.is_file();
        let initial_label = initial_source.label();
        let initial_loading =
            (launch_map && !missing_retail_assets).then(|| MapLoadingState::new(0, initial_label.clone(), game.as_deref()));
        let front_end = !launch_map || missing_retail_assets;
        let (server_browser_tx, server_browser_rx) = server_browser::spawn()?;
        // Favorites, history and JK2 master lists: per user, not per fs_game.
        let servers_dir = jka_assets::pk3::dinurdojk_directory(&base).join("servers");
        let mut server_browser =
            BrowserUiState::new(&servers_dir, presentation.master_servers.clone())
                .with_internet_cache(&base);
        server_browser.apply_filters_string(&presentation.server_filters);
        let other_server_browsers = [
            server_browser::BrowserProtocol::Jk2_102,
            server_browser::BrowserProtocol::Jk2_104,
        ].map(|protocol| BrowserUiState::new_for_protocol(
            &servers_dir,
            protocol.default_masters().map(str::to_owned),
            protocol,
        ).with_internet_cache(&base));
        let (demo_metadata_tx, demo_metadata_rx) = mpsc::channel();
        let (race_ghost_tx, race_ghost_rx) = mpsc::channel();
        let (race_ghost_web_tx, race_ghost_web_rx) = mpsc::channel();
        let ui_catalog = ui_catalog::UiCatalog::spawn()?;
        let background_jobs = super::background_jobs::BackgroundJobs::spawn()?;
        crate::cpu_job_handle::install(background_jobs.cpu_handle());
        crate::startup_timeline::mark(crate::startup_timeline::Milestone::WorkersReady);
        let (background_result_tx, background_result_rx) = mpsc::channel();
        let mut strafe_trails =
            crate::strafe_trail::Manager::spawn(presentation.strafe_trail.clone())?;
        if presentation.strafe_trail.log_name.trim() != "0"
            && !presentation.strafe_trail.log_name.trim().is_empty()
        {
            if let Err(error) = strafe_trails.set_log_name(
                &jka_assets::pk3::game_write_directory(&base, game.as_deref()),
                &presentation.strafe_trail.log_name,
            ) {
                eprintln!("Ignoring invalid cg_logStrafeTrail from config: {error}");
            }
        }
        let mut windows_timer_resolution = crate::windows_timer::TimerResolutionGuard::default();
        if video.timer_resolution_1ms {
            if let Err(error) = windows_timer_resolution.set_enabled(true) {
                eprintln!("1 ms Windows timer request disabled: {error}");
                video.timer_resolution_1ms = false;
                config_dirty = true;
            }
        }
        // Windows Credential Manager enumeration is optional startup UI data.
        // Do not block window creation on this potentially slow OS call.
        let accounts_proxy = proxy.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("credential-catalog".to_owned())
            .spawn(move || {
                let result = crate::credential_store::list();
                crate::startup_timeline::mark(crate::startup_timeline::Milestone::CredentialsReady);
                let _ = accounts_proxy.send_event(UserEvent::SavedAccountsReady(result));
            })
        {
            eprintln!("Could not start saved-account enumeration: {error}");
        }
        let saved_accounts = Vec::new();
        let account_credential_error = None;
        crate::emotes::start_catalog(&base, game.as_deref());
        // Main-menu sign lettering (Star Jedi outlines). Rare work: one thread.
        {
            let (base, game) = (base.clone(), game.clone());
            let _ = std::thread::Builder::new().name("neon-font".into()).spawn(move || {
                let Ok(mut assets) = jka_assets::pk3::AssetSearchPath::open_game(&base, game.as_deref()) else { return };
                for path in crate::neon_menu::font::OUTLINE_FONT_PATHS {
                    if let Ok(Some(asset)) = assets.read(path, 8 << 20) {
                        match crate::neon_menu::font::install_outline_font(&asset.bytes) {
                            Ok(()) => println!("Neon menu lettering: {path}"),
                            Err(error) => eprintln!("Neon menu lettering {path}: {error}"),
                        }
                        return;
                    }
                }
            });
        }
        let favorites_dir = jka_assets::pk3::game_write_directory(&base, None);
        let emote_wheel = super::emote_wheel::EmoteWheel::load(&favorites_dir);
        let siege_timer_menu = ui::load_mp_timer(&base, game.as_deref());
        if siege_timer_menu.is_none() {
            eprintln!("[JKA HUD] ui/hud.menu has no mp_timer frame/deathtimer; stock siege timer art unavailable");
        }
        let mut app = Self {
            extensions,
            updater: crate::updater::State::load(&settings_dir),
            base,
            fs_roots,
            asset_mapping,
            startup_game: game.clone(),
            game,
            map_name: initial_label.clone(),
            map_editor: None,
            entity_graph: None,
            entity_marker_cache: None,
            collision_debug: Default::default(),
            entity_marker_placement_sig: 0,
            entity_graph_ui: EntityGraphUi::default(),
            source_map_edit_on_load: false,
            map_edit_preview_request_id: None,
            map_edit_preview_pending_collision: None,
            map_edit_preview_dirty: false,
            map_edit_toolbar_rect: None,
            initial_source,
            front_end,
            frontend_page: FrontendPage::Main,
            game_launch_screen: presentation.game_launch_screen,
            simple_main_menu: presentation.simple_main_menu,
            frontend_skip_chrome_fade: presentation.game_launch_screen != config::GameLaunchScreen::Main,
            neon_menu: Default::default(),
            neon_chrome_sent: None,
            frontend_quit_confirmation: false,
            native_dialog: Default::default(),
            solo_maps: Vec::new(),
            jk2_console_maps: Default::default(),
            solo_map_selected: 0,
            solo_catalog_loaded: false,
            solo_catalog_error: None,
            solo_asset_game: None,
            solo_catalog_for: None,
            solo_levelshot_texture: None,
            solo_levelshot_texture_map: None,
            source_maps: Vec::new(),
            source_map_selected: 0,
            source_map_catalog_loaded: false,
            source_map_catalog_error: None,
            source_map_levelshot_texture: None,
            source_map_levelshot_texture_map: None,
            asset_viewer_entries: Vec::new(),
            asset_viewer_cache: None,
            asset_viewer_catalog_loaded: false,
            asset_viewer_catalog_error: None,
            asset_viewer_selected: None,
            asset_viewer_filter: AssetFilter::All,
            asset_viewer_search: String::new(),
            pk3_manager_loaded: false,
            pk3_manager_packages: Vec::new(),
            pk3_manager_disabled: HashSet::new(),
            pk3_manager_search: String::new(),
            pk3_manager_selected: None,
            pk3_manager_entries: Vec::new(),
            pk3_manager_entries_search: String::new(),
            pk3_manager_entries_error: None,
            pk3_manager_status: None,
            downloads_page: Default::default(),
            asset_viewer_folder: String::new(),
            asset_viewer_folder_suggestion: 0,
            asset_viewer_shader_file: String::new(),
            asset_viewer_detail_path: None,
            asset_viewer_detail: None,
            asset_viewer_shader_name: None,
            asset_viewer_model_yaw: 180.0,
            asset_viewer_model_pitch: 0.0,
            asset_viewer_model_zoom: 1.0,
            screenshot_entries: Vec::new(),
            screenshot_catalog_loaded: false,
            pending_photo_capture: None,
            photo_cancel: None,
            photo_progress: None,
            screenshot_catalog_error: None,
            screenshot_selected: None,
            screenshot_search: String::new(),
            screenshot_game_filter: String::new(),
            screenshot_preview_texture: None,
            screenshot_preview_path: None,
            screenshot_preview_pending: None,
            screenshot_preview_error: None,
            pending_screenshot_jump: None,
            startup_screenshot_select: None,
            startup_demo_file: None,
            chat_log_browser_entries: Vec::new(),
            chat_log_browser_catalog_loaded: false,
            chat_log_browser_catalog_error: None,
            chat_log_browser_selected: None,
            chat_log_browser_detail_path: None,
            chat_log_browser_detail: None,
            chat_log_browser_mod_filter: String::new(),
            chat_log_browser_server_filter: String::new(),
            chat_log_browser_search: String::new(),
            chat_log_browser_range: ChatLogRangeFilter::All,
            chat_log_browser_date_from: String::new(),
            chat_log_browser_date_to: String::new(),
            chat_log_browser_show_global: true,
            chat_log_browser_show_team: true,
            chat_log_browser_show_located: true,
            chat_log_browser_show_voice: true,
            chat_log_browser_show_session: true,
            asset_preview_player_presenter: None,
            asset_preview_player_init: None,
            asset_preview_player_error: None,
            asset_preview_entity_presenter: None,
            asset_preview_model_key: None,
            asset_preview_shader_key: None,
            asset_preview_fx: None,
            menu_props: None,
            menu_look_play: false,
            menu_look_oneshot: false,
            asset_preview_viewport_key: None,
            profile_background_requested: None,
            profile_background_available: false,
            profile_background_maps: None,
            profile_models: Vec::new(),
            profile_sabers: Vec::new(),
            profile_catalog_loaded: false,
            profile_catalog_error: None,
            profile_selected_section: 1,
            profile_studio_started: Instant::now(),
            profile_studio_last_frame: Instant::now(),
            profile_studio_spin_velocity: 0.0,
            profile_studio_camera: ProfileStudioCamera::default(),
            profile_studio_head_look: [0.0, 0.0],
            profile_studio_world_anchors: [None; 5],
            profile_studio_cosmetic_group: 0,
            profile_studio_show_saber: true,
            profile_studio_skin_visible: [true; 4],
            profile_model_search: String::new(),
            profile_model_staged: None,
            crosshair_image_textures: HashMap::new(),
            force_icon_textures: HashMap::new(),
            profile_name_input: presentation.network.name.clone(),
            profile_force_preview_pending: None,
            profile_force_preview_active: None,
            profile_force_preview_started: Instant::now(),
            profile_preview_yaw: 180.0,
            profile_preview_zoom: 1.0,
            profile_preview_started: Instant::now(),
            profile_preview_key: None,
            profile_defer_send: false,
            profile_userinfo_pending: false,
            last_profile_wire: None,
            console_buffer_running: false,
            console_userinfo_dirty: false,
            japro_userinfo_update_debounce: 0,
            // TaystJK's modification-count baselines start at -1, so the first
            // active jaPRO CGame frame publishes both mirror cvars once.
            japro_camera_userinfo_dirty: true,
            japro_net_userinfo_dirty: true,
            profile_force_pending: false,
            profile_dynamic_models: Arc::new(Vec::new()),
            profile_preview_active: false,
            render_studio: Default::default(),
            render_studio_world_compositor: None,
            demo_entries: Vec::new(),
            demo_browser_jk2: false,
            jk2_demo_browser: Default::default(),
            demo_catalog_pending: false,
            demo_catalog_generation: 0,
            demo_selected: 0,
            demo_inspector_tab: DemoInspectorTab::default(),
            demo_assets_missing_only: false,
            demo_native_list_scroll: 0,
            demo_scroll_drag: None,
            demo_native_detail_scroll: 0,
            demo_native_folder_open: false,
            demo_native_folder_scroll: 0,
            demo_game_choices: Vec::new(),
            demo_game_filter: String::new(),
            demo_catalog_loaded: false,
            demo_catalog_error: None,
            demo_metadata_cache: BTreeMap::new(),
            demo_metadata_errors: BTreeMap::new(),
            demo_metadata_generation: 0,
            demo_metadata_inflight: HashSet::new(),
            demo_metadata_tx,
            demo_metadata_rx,
            race_ghost_load_generation: 0,
            race_ghost_tx,
            race_ghost_rx,
            race_ghost_alpha: presentation.race_ghost_alpha,
            race_ghost_name: presentation.race_ghost_name,
            race_ghost_trail: presentation.race_ghost_trail,
            race_ghost_velocity_delta: presentation.race_ghost_velocity_delta,
            race_ghost_distance_delta: presentation.race_ghost_distance_delta,
            race_ghost_demo_base_url: presentation.race_ghost_demo_base_url.clone(),
            race_ghost_demo_base_url_input: presentation.race_ghost_demo_base_url.clone(),
            race_ghost_web_generation: 0,
            race_ghost_web_tx,
            race_ghost_web_rx,
            race_ghost_web_courses: Vec::new(),
            race_ghost_web_demos: Vec::new(),
            race_ghost_web_selected_course: None,
            race_ghost_web_suggested_course: None,
            race_ghost_web_active_map: None,
            race_ghost_web_active_style: None,
            race_ghost_web_catalog_pending: false,
            race_ghost_web_demos_pending: false,
            race_ghost_web_pending_demos: HashSet::new(),
            race_ghost_web_error: None,
            ui_catalog,
            strafe_trails,
            strafe_trail_filter: String::new(),
            strafe_trail_name_input: String::new(),
            telemark_ui: Default::default(),
            strafe_trail_log_input: presentation.strafe_trail.log_name.clone(),
            strafe_trail_slot: crate::strafe_trail::DEFAULT_SLOT,
            demo_console_filter: DemoConsoleFilter::All,
            demo_launch_seek_ms: None,
            demo_view_mode: DemoViewMode::Authoritative,
            demo_free_follow_anchor: None,
            demo_player_list_scroll: 0,
            demo_player_list_open: true,
            demo_view_outside_authoritative: false,
            demo_free_speed_index: DEMO_FREE_SPEED_DEFAULT_INDEX,
            demo_walk_pressed_at: None,
            demo_walk_used: false,
            demo_previous_held: HashSet::new(),
            server_browser_tx,
            server_browser_rx,
            server_browser,
            other_server_browsers,
            game_session: None,
            siege_dialog: None,
            siege_round_message: None,
            siege_dialog_return_overlay: OverlayMode::None,
            siege_dialog_opened_overlay: false,
            live_without_world: false,
            demo_without_world: false,
            disconnect_notice: None,
            server_password_prompt: None,
            connection_saved_password: None,
            missing_map_prompt: None,
            demo_missing_map_prompt: None,
            live_missing_map_authorized: false,
            live_auto_download_requested: false,
            live_http_base: None,
            live_download: None,
            live_join_ui: None,
            net: None,
            live_cgame_prep_rx: None,
            live_cgame_prepared: None,
            local_cgame_prep: None,
            live_cgame_prep_cancel: None,
            live_fs_game_hints: HashMap::new(),
            pending_live_gamestate: false,
            rcon: None,
            pending_live_server_commands: VecDeque::new(),
            live_join_timing: None,
            map_visible_timing: None,
            network: presentation.network.clone(),
            saved_accounts,
            account_credential_error,
            account_editor: None,
            show_other_accounts: false,
            japro_cg: presentation.japro,
            camera_edit: None,
            vote_menu: Default::default(),
            server_page: Default::default(),
            live_input: crate::net::LiveInput::default(),
            jk2_forcepowers: None,
            emote_net_rx: crate::emote_net::Receiver::default(),
            live_buttons: HashSet::new(),
            live_button_sources: HashMap::new(),
            predictor: crate::net::Predictor::default(),
            hitch: hitch::HitchRecorder::default(),
            reconnect_target: None,
            demo_recording: None,
            auto_demo: crate::app::demos::auto_record::AutoDemo::new(presentation.auto_record_demo),
            match_history_enabled: presentation.match_history,
            match_history: Default::default(),
            map_movement: None,
            center_print: None,
            last_center_refresh: Instant::now(),
            scoreboard: None,
            scores_showing: false,
            last_scores_request: None,
            spectator_broadcast: Default::default(),
            broadcast_minimap: Default::default(),
            broadcast_bars: Default::default(),
            last_command_at: None,
            next_command_time: None,
            live_provisional: None,
            fighter_pitch_controls: false,
            stringed: None,
            startup_commands: Vec::new(),
            startup_autoexec_deferred: Vec::new(),
            startup_frontend_deferred: false,
            audio,
            menu_emote_sound: None,
            menu_ambience: Default::default(),
            thunderstorm: Default::default(),
            tornado: Default::default(),
            emote_wheel,
            emote_gallery: None,
            emote_gallery_request: None,
            emote_gallery_scene: Arc::new(Vec::new()),
            emote_gallery_menu_seen: None,
            window_focused: true,
            window_occluded: false,
            pending_frontend_map_launch: false,
            frontend_background_request_id: None,
            frontend_cinematic: None,
            frontend_scene_cache_path: None,
            frontend_scene_texture: None,
            frontend_scene_cache_generation: 0,
            frontend_stage: Default::default(),
            deferred_frontend_map: None,
            startup_first_menu_frame_seen: false,
            proxy,
            loader_tx,
            map_loader_latest_requested,
            siege_timer_menu,
            siege_hud_shown: None,
            vote_map_preload_mode: 1,
            vote_map_candidate: None,
            vote_map_prewarm: None,
            vote_map_prewarm_token: 0,
            shader_cache: Default::default(),
            vote_map_frame_us: Arc::new(std::sync::atomic::AtomicU32::new(0)),
            window: None,
            render: None,
            combat_ui_was_active: false,
            startup_first_frame_seen: false,
            startup_continued_unpresented: false,
            camera: Camera::new_with_fov([0.0, 0.0, 0.0], 0.0, presentation.fov),
            render_view_latch: ViewLatchMode::Disabled,
            local_server: None,
            map_collision: None,
            fishing: Default::default(),
            spearfishing: Default::default(),
            fishing_context_keys: Default::default(),
            remote_fishing: Default::default(),
            river_editor: crate::river_authoring::Editor::default(),
            map_mark_surfaces: None,
            map_static_models: Arc::default(),
            map_inline_model_bounds: Arc::default(),
            map_inline_model_glass_faces: Arc::default(),
            map_inline_model_midpoints: Arc::default(),
            map_visibility: None,
            steam_audio_acoustic_mesh: None,
            steam_audio_bake: None,
            steam_audio_bake_progress: None,
            steam_audio_bake_error: None,
            map_physics_collision: PhysicsMapMesh::default(),
            third_person: presentation.third_person,
            spectator_camera: presentation.spectator_camera,
            spectator_camera_state: SpectatorCameraState::default(),
            wallrun_camera_yaw: Default::default(),
            wallrun_camera_mode: 0,
            fpls_mode: presentation.fpls_mode,
            saber_trail: presentation.saber_trail,
            speed_trail: presentation.speed_trail,
            force_protect_style: presentation.force_protect_style,
            force_absorb_style: presentation.force_absorb_style,
            always_show_absorb: presentation.always_show_absorb,
            force_rage_style: presentation.force_rage_style,
            force_grip_style: presentation.force_grip_style,
            force_boon_style: presentation.force_boon_style,
            saber_team_colors: presentation.saber_team_colors,
            saber_staff_multi_color: presentation.saber_staff_multi_color,
            team_overlay: presentation.team_overlay,
            score_deaths: presentation.score_deaths,
            score_spectator_guess: presentation.score_spectator_guess,
            spectator_ping_guesses: [Default::default(); 32],
            draw_scores: presentation.draw_scores,
            draw_score: presentation.draw_score,
            draw_score_x: presentation.draw_score_x,
            draw_score_y: presentation.draw_score_y,
            draw_enemy_info: presentation.draw_enemy_info,
            draw_powerup_icons: presentation.draw_powerup_icons,
            hud_score_shown: None,
            enemy_info_shown: None,
            powerups_shown: Vec::new(),
            mini_scores_shown: None,
            team_overlay_shown: None,
            jk2_flags_shown: Vec::new(),
            jk2_inventory_shown: None,
            cg_debug_events: match super::cvar_registry().find("cg_debugEvents").unwrap().default_value() {
                crate::console::cvars::CvarValue::Int(value) => value as u8, _ => unreachable!(),
            },
            cg_event_workers: match super::cvar_registry().find("cg_eventWorkers").unwrap().default_value() {
                crate::console::cvars::CvarValue::Bool(value) => value, _ => unreachable!(),
            },
            crosshair: presentation.crosshair,
            crosshair_target: ui::UiCrosshairTarget::default(),
            crosshair_hit_world: None,
            crosshair_latch: None,
            crosshair_solids: Vec::new(),
            crosshair_seen: None,
            crosshair_vehicle: None,
            vehicle_hud: None,
            vehicle_hud_images: Vec::new(),
            vehicle_hud_linked: false,
            vhud_flash_time: 0,
            vhud_turbo_flag: false,
            crosshair_scan_at: Instant::now(),
            force_select_until: None,
            weapon_select_until: None,
            inventory_select_until: None,
            player_names: presentation.player_names,
            player_name_visible: [false; 32],
            lead_indicator_visible: [false; 32],
            race_ghost_label_visible: [false; 128],
            player_name_scan_at: Instant::now(),
            follow_name_shown: None,
            game_timer_shown: None,
            race_timer_shown: None,
            vote_line_shown: None,
            movement_keys_hud: presentation.movement_keys,
            strafe_helper: presentation.strafe_helper,
            hud_layout: presentation.hud_layout,
            hud_edit_selected: None,
            hud_edit_extension_selected: None,
            hud_edit_history: Default::default(),
            hud_edit_drag_origin: None,
            hud_edit_drag_delta: [0.0, 0.0],
            hud_edit_chat_resize_origin: None,
            hud_edit_chat_resize_corner: None,
            third_person_camera: ThirdPersonCameraState::default(),
            falling_death: None,
            falling_death_fade_shown: 0,
            falling_death_active_shown: false,
            local_player_presenter: None,
            solo_dynamic_models: Arc::new(Vec::new()),
            solo_client_info: {
                let mut info = ClientInfo::solo_model(&presentation.model);
                info.female = presentation.network.sex.as_bytes().first()
                    .is_some_and(|byte| byte.eq_ignore_ascii_case(&b'f'));
                info
            },
            menu_selected: 0,
            setup_selected: 1,
            keys: HashSet::new(),
            movement_keys: HashSet::new(),
            bindings,
            controls_selected: 0,
            controls_waiting_for_key: false,
            controls_section: 0,
            mouse_buttons_down: HashSet::new(),
            mouse_repeat_next: [None; 2],
            in_mouserepeat: presentation.mouse_repeat_mode,
            in_mouserepeat_delay: presentation.mouse_repeat_delay,
            in_confine_cursor: presentation.confine_cursor,
            modifiers: ModifiersState::empty(),
            captured: false,
            mouse_grab_mode: "none",
            mouse_input: presentation.mouse,
            last_mouse_motion_at: None,
            noclip_primary_down: false,
            noclip_alt_down: false,
            mouse_input_sequence: 0,
            last_simulated_mouse_input: None,
            cursor_position: (0.0, 0.0),
            demo_scrub_dragging: false,
            demo_speed_dragging: false,
            demo_speed_last_click: None,
            demo_scrub_fraction: None,
            demo_scrub_resume_rate: 1.0,
            demo_scrub_last_seek: None,
            demo_scrub_last_applied_fraction: None,
            last_demo_timeline_refresh: Instant::now(),
            demo_export_in_ms: None,
            demo_export_out_ms: None,
            demo_export_preset: DemoVideoPreset::DEFAULT,
            demo_export_fps: DEMO_EXPORT_DEFAULT_FPS,
            demo_export_depth: false,
            demo_auto_export: None,
            demo_video_export: None,
            previous_tick: Instant::now(),
            overlay: OverlayMode::Game,
            overlay_before_console: OverlayMode::Game,
            dev_radial_return_overlay: OverlayMode::Game,
            dev_radial_offset: [0.0; 2],
            model_placement: Default::default(),
            emote_radial_category: None,
            emote_radial_search: Default::default(),
            console_input: String::new(),
            console_cursor: 0,
            console_input_selection_anchor: None,
            console_input_selecting: false,
            console_input_focused: true,
            console_input_last_click: None,
            console_input_click_count: 0,
            console_status: if front_end {
                "MAIN MENU".into()
            } else {
                "STARTING".into()
            },
            console_lines: VecDeque::with_capacity(1024),
            console_line_kinds: VecDeque::with_capacity(1024),
            console_path_links: VecDeque::with_capacity(1024),
            console_chat_ids: VecDeque::with_capacity(1024),
            console_demo_source: VecDeque::with_capacity(1024),
            demo_console_cursor: 0,
            demo_console_pending_chats: VecDeque::new(),
            console_timestamps: presentation.console_timestamps,
            console_notify_time: crate::app::cvar_registry().find("con_notifytime").expect("notify-time definition").entry.default.parse().expect("notify-time default"),
            console_notify_lines: presentation.console_notify_lines,
            console_notify_words: presentation.console_notify_words.clone(),
            console_notify_terms: crate::app::console_state::parse_console_notify_terms(
                &presentation.console_notify_words,
            ),
            console_notify_connect: presentation.console_notify_connect,
            console_notify_vote: presentation.console_notify_vote,
            console_notify_beep: presentation.console_notify_beep,
            console_suggest: presentation.console_suggest,
            chatbox_completion: presentation.chatbox_completion,
            clean_chatbox: presentation.clean_chatbox,
            streamer: presentation.streamer,
            streamer_preview_local: false,
            last_clean_chat_message: None,
            chat_log_enabled: presentation.chat_log,
            chat_log: crate::chat_log::ChatLog::spawn(),
            console_suggest_index: 0,
            console_suggest_picked: false,
            console_suggest_origin: None,
            console_suggest_hidden: false,
            console_map_suggest_cache: std::cell::RefCell::new(None),
            console_arg_suggest_cache: std::cell::RefCell::new(None),
            console_file_catalog_loaded: false,
            console_files: crate::app::frontend::ConsoleFileCatalog::default(),
            console_help_hover: false,
            ui_vgs: presentation.ui_vgs,
            jump_height_shade: presentation.jump_height_shade,
            screen_shake: presentation.screen_shake,
            simulated_projectiles: presentation.simulated_projectiles,
            head_look: presentation.head_look,
            swim_tilt: presentation.swim_tilt,
            swim_turn_bank: presentation.swim_turn_bank,
            move_lean: presentation.move_lean,
            jk2_lean_fix: presentation.jk2_lean_fix,
            force_model: presentation.force_model.clone(),
            forced_player_models,
            japro_zoom_fov: presentation.zoom_fov,
            view_bob: presentation.view_bob,
            view_weapon: presentation.view_weapon,
            japro_zoom_transition_at: None,
            japro_fk_duration: presentation.fk_duration,
            japro_fk_first_jump_duration: presentation.fk_first_jump_duration,
            japro_fk_second_jump_delay: presentation.fk_second_jump_delay,
            japro_flipkick_frames: 0,
            japro_flipkick_jumps: 0,
            japro_flipkick_moveup: false,
            killfeed_settings: presentation.killfeed,
            killfeed: Default::default(),
            muted_clients: Default::default(),
            match_stats: Default::default(),
            scoreboard_settings: presentation.scoreboard,
            chat_settings: presentation.chat,
            chat_anim: Default::default(),
            scoreboard_cursor: Default::default(),
            model_downloads: Default::default(),
            session_joined: None,
            vgs_menu: crate::vgs::Menu::Main,
            log_rx,
            console_history: Default::default(),
            console_history_index: None,
            console_history_draft: Default::default(),
            console_command_buffer: VecDeque::new(),
            console_wait: None,
            console_map_barrier: false,
            perf_sample: None,
            latched_console_cvars: BTreeMap::new(),
            seta_cvars: std::mem::take(&mut presentation.seta_cvars),
            console_reflow: std::cell::RefCell::new(Default::default()),
            console_scroll: 0,
            console_scroll_drag: None,
            console_size: ConsoleSize::Normal,
            console_scale: presentation.console_scale,
            console_hl2: presentation.console_hl2,
            console_hl2_rect: presentation.console_hl2_rect,
            console_hl2_layout: Default::default(),
            console_hl2_scroll_to: None,
            console_hl2_page_delta: 0,
            console_selection_anchor: None,
            console_selection_focus: None,
            console_selecting: false,
            console_last_click: None,
            console_click_count: 0,
            console_search_open: false,
            console_search_input: String::new(),
            console_search_matches: Vec::new(),
            console_search_index: None,
            chat_mode: ChatMode::Global,
            chat_input: String::new(),
            chat_cursor: 0,
            chat_input_selected: false,
            chat_emoji_picker: Default::default(),
            chat_player_completion: None,
            chat_lines: VecDeque::with_capacity(16),
            chat_tabs: Default::default(),
            chat_translation: crate::app::chat_translation::ChatTranslation::new(presentation.chat_translate.clone()),
            chat_llm: crate::app::chat_llm::ChatLlm::new(presentation.chat_llm.clone()),
            last_chat_refresh: Instant::now(),
            console_notify: VecDeque::with_capacity(64),
            last_console_notify_refresh: Instant::now(),
            video_selected: 0,
            video_section: VideoSection::Display,
            environment_selected: 0,
            sun_ray_until: None,
            sun_ray_sent: false,
            sun_ray_preview_mode: 0,
            sun_ray_sent_mode: 0,
            baked_sun_debug_view: 0,
            relight_bake_deferred: false,
            ocean_settings_open: false,
            authored_oceans: Vec::new(),
            map_authored_oceans: Vec::new(),
            map_water_bodies: Default::default(),
            map_vortices: Vec::new(),
            local_vortices: Vec::new(),
            sailing_ocean_states: Default::default(),
            sailing_weather_states: Default::default(),
            sailing_sea_published: None,
            sailing_debug: false,
            sailing_debug_print: None,
            ocean_selected: 0,
            promoted_oceans: Vec::new(),
            ocean_sky_extend: 2,
            ocean_sky_fill: true,
            coastal_debug_mode: 0,
            shore_source_sent: None,
            coastal_debug_sent: None,
            river_promotion_debug: false,
            river_debug_sent: None,
            video,
            relight_clock_effective: None,
            relight_clock_last_poll: Instant::now() - std::time::Duration::from_secs(2),
            sky_time_scale: 0.0,
            sky_time_play_pending: 0.0,
            sky_time_playing_sent: false,
            world_effects: {
                let mut effects = crate::world_effects::LegacyWorldEffects::default();
                effects.force_weather(video.weather_type);
                effects
            },
            gamma_runtime: crate::app::gamma::GammaRuntime::default(),
            windows_timer_resolution,
            quality_preset_selected: None,
            quality_preset_values: Vec::new(),
            applied_weather_override: video.weather_type,
            applied_wind: None,
            applied_frozen: 0.0,
            applied_fullscreen: video.fullscreen,
            applied_renderer_backend: video.renderer_backend,
            applied_gpu_adapter: video.gpu_adapter,
            active_gpu_name: "Initializing...".to_owned(),
            active_gpu_type: "Unknown".to_owned(),
            applied_hdr_output: video.hdr_output,
            hdr_output_status: "Initializing display output...".to_owned(),
            hdr_output_active: false,
            hdr_available_modes: 1,
            hdr_modes_known: false,
            applied_resolution: video.resolution,
            applied_resolution_desktop: video.resolution_desktop,
            applied_resolution_mode: video.resolution_mode,
            desktop_resolution: None,
            applied_grass: video.grass,
            applied_ocean: video.ocean,
            ocean_build: Default::default(),
            applied_reef: video.ocean_settings.reef.enabled(),
            applied_bsp_model_lod: video.md3_auto_lod && video.bsp_model_lod,
            water_surface_status: Default::default(),
            applied_texture_compression: video.texture_compression,
            renderer_restart_loading: false,
            video_apply_map_request: None,
            video_display_present_serial: 0,
            video_display_present_wait: None,
            pending_world_upload_compression: None,
            video_confirmation: None,
            pending_video_confirmation: None,
            pending_renderer_restart: None,
            retiring_render: None,
            window_hidden_for_restart: false,
            supported_msaa: vec![1],
            wireframe_supported: false,
            spawns: Vec::new(),
            spawn_index: 0,
            solo_initial_spawn_pending: false,
            settings_batch_open: false,
            settings_batch_commands: std::cell::RefCell::new(Vec::new()),
            ui_publish_pending: std::cell::Cell::new(false),
            strafe_ground: std::cell::Cell::default(),
            speedometer: crate::speedometer::Speedometer::default(),
            speedometer_ui: None,
            speedometer_shown: None,
            speedometer_clock: Instant::now(),
            speedometer_last_frame: None,
            lagometer_ui: None,
            lagometer_shown: None,
            triangles: 0,
            map_distance_cull: crate::camera::DEFAULT_DISTANCE_CULL,
            map_authored_sun: None,
            map_sun_detection_sent: false,
            map_authored_sky_light: None,
            sun_custom_initialized,
            latest_request_id: 0,
            latest_prepare_options: scene::MapPrepareOptions {
                visual_only: false,
                patch_subdivisions_bits: video.patch_subdivisions.to_bits(),
                patch_stitching: video.patch_stitching,
                picmip: video.picmip,
                grass: video.grass,
                grass_population: crate::grass::GrassPopulation::for_style(video.grass_style()),
                ocean: video.ocean,
                river_promotion: 0,
                river_source: false,
                deep_snow: scene::deep_snow::enabled(),
                deep_snow_drifts: scene::deep_snow::DRIFTS.get().to_bits(),
                client_physics: video.client_physics,
                gen_normal_maps: video.gen_normal_maps,
                hmm: video.hmm,
                relief_heights: video.relief_heights(),
                float_lightmap: video.float_lightmap && (video.hdr || video.hdr_output != 0),
                overbright_bits: video.effective_overbright_bits(false),
                map_overbright_bits: video.effective_map_overbright_bits(false),
                planar_reflections: video.reflection_quality.planar_slot_budget() > 0,
                planar_environment: video.reflection_quality.promotes_environment_planars(),
                omit_environment_stages: video.reflection_quality.omits_environment_stages(),
                source_spatial_batches: video.gpu_driven,
                pbr_materials: video.pbr,
                glass_promotion: crate::materials::glass_promotion_enabled(),
                allow_asset_overrides: video.allow_asset_overrides,
                asset_overrides_pbr_only: video.asset_overrides_pbr_only,
                steam_audio: audio.may_use_steam(),
                steam_audio_unless_eal: audio.steam_audio_unless_eal(),
                steam_audio_eal_probes: audio.steam_audio_eal_probes(),
                echo_acoustics: audio.wants_bsp_acoustics(),
                vercidium_solids: audio.positional_audio == jka_audio::audio::PositionalAudio::Vercidium,
                menu_look: false,
                menu_props: false,
                shitter_world: false,
            },
            prepared_map_cache: None,
            cross_game_map_seed: None,
            fx_light_promotion_catalog: Arc::new(
                crate::fx::light_promotion::FxLightPromotionCatalog::default(),
            ),
            shader_remaps: scene::ShaderRemapState::default(),
            shader_promotion: Default::default(),
            shader_remap_upload: false,
            shader_remap_dirty: false,
            shader_remap_ui: ShaderRemapUi::default(),
            settings_page: SettingsPageUi::default(),
            profile_page: Default::default(),
            physics_mesh_label: None,
            display_transition_until: None,
            loading: initial_loading,
            static_ao_progress: None,
            light_bench: None,
            world_gi_progress: None,
            rc_hit_table_needs_upload: false,
            sun_bake_progress: None,
            baked_sun_auto_status: crate::renderer::BakedSunAutoStatus::Calibrating,
            baked_sun_direction_status: crate::renderer::BakedSunDirectionStatus::Idle,
            preserve_game_state_on_next_map_upload: false,
            renderer_restart_started: None,
            renderer_restart_suspended: false,
            perf: PerfStats::default(),
            threads: Arc::from([]),
            surface_inspector: None,
            trace_menu_entries: Vec::new(),
            trace_menu_selected: None,
            puddle_debug_mode: 0,
            puddle_sky_blend: (
                crate::weather::RAIN_SKY_BLEND_WINDOW,
                crate::weather::RAIN_SKY_BLEND_CEILING,
            ),
            dof_focus_target: 4096.0,
            config_path,
            palette_library,
            relighting_profiles: Default::default(),
            config_dirty,
            background_jobs,
            background_result_tx,
            background_result_rx,
            config_save_generation: 0,
            last_config_write: Instant::now(),
            quit_requested: false,
            fps_cap_input,
            fps_cap_editing: false,
            fps_cap_replace_on_type: false,
            egui_ctx: egui::Context::default(),
            egui_state: None,
            egui_last_frame: Instant::now(),
            egui_repaint_requested: true,
            egui_renderer_active: false,
            egui_apply_video_requested: false,
            settings_update: None,
            settings_update_serial: 0,
            companion: None,
            companion_target_enabled: false,
            companion_scene_target: None,
        };
        // A first run has no opinion yet, so start somewhere that runs well on
        // modest hardware instead of at the engine's uncurated field defaults.
        if fresh_install {
            app.apply_quality_preset(quality::QualityPreset::Low);
        }
        // TaystJK Com_ExecuteCfg: the saved config, then autoexec.cfg, both
        // before the renderer exists. +commands run later and so override them.
        app.restore_seta_cvars();
        app.run_startup_autoexec();
        // Benchmark mode 0 must be selected before the first renderer, not
        // merely before +devmap; avoid compiling a configured mode 5 at startup.
        if crate::slang_runtime::gpl_bench_map().is_some() {
            app.video.fragment_shader_mode = 0;
        }
        // A direct launch can display the loading HUD before request_map runs.
        // Freeze its row set using the final active settings (including a
        // first-run quality preset), just as later map requests do.
        if app.loading.is_some() {
            let options = app.current_map_prepare_options();
            if let Some(loading) = &mut app.loading {
                loading.apply_prepare_options(&options);
            }
        }
        if app.front_end && app.asset_mapping.is_none() {
            app.open_ui_page(&[app.game_launch_screen.page_name()]);
        }
        Ok(app)
    }
}
