//! Lifecycle.
use crate::app::{
    keybinds, playerstate_vec3, prepared_map_has_ocean_surface, random_unit, scene,
    split_console_script, ui, ActiveEventLoop, App, ApplicationHandler, Arc, BindKey, Camera,
    ClientFramePerf, ConsoleSize, ControlFlow, DemoTimelineHit, DemoViewMode, DeviceEvent,
    Duration, ElementState, FrontendCinematic, FrontendPage, FullscreenMode, InputLatencySample,
    Instant, JoinMode, KeyCode, LiveJoinTiming, LocalServer, MapEditor, ModifiersState, MouseButton,
    MouseScrollDelta, OverlayMode, PerfStats, PhysicalKey, PhysicalPosition, PhysicalSize,
    PreparedMapCache, StartCause, RenderCommand, RenderThread, RendererBackend, ScreenshotOutput,
    ThreadPerfStats, UserEvent, Window, WindowEvent, WindowId, FRONTEND_CAMERA_EYE_HEIGHT,
    MAX_SPECTATOR_ORBIT_RANGE, MIN_SPECTATOR_ORBIT_RANGE,
};

/// `DJK_HEADLESS=1`: offline tools (emote_gallery) render without ever
/// showing or focusing the window, at below-normal process priority.
pub(crate) fn headless() -> bool {
    static HEADLESS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HEADLESS.get_or_init(|| {
        let on = std::env::var("DJK_HEADLESS").is_ok_and(|v| v == "1");
        #[cfg(windows)]
        if on {
            use windows_sys::Win32::System::Threading::{
                BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, SetPriorityClass,
            };
            // SAFETY: both calls take no pointers; the pseudo-handle is always valid.
            unsafe { SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS) };
        }
        on
    })
}

fn show_startup_window(window: &Window) {
    if headless() {
        return;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            Graphics::Gdi::{GetStockObject, BLACK_BRUSH},
            UI::WindowsAndMessaging::{SetClassLongPtrW, GCLP_HBRBACKGROUND},
        };
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = window.window_handle() {
            if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                // Winit has no class background brush. Supply a stock black
                // brush so Windows paints the client area before WGPU is ready.
                // Stock brushes live for the process lifetime; do not delete it.
                unsafe {
                    SetClassLongPtrW(
                        handle.hwnd.get() as *mut std::ffi::c_void,
                        GCLP_HBRBACKGROUND,
                        GetStockObject(BLACK_BRUSH) as isize,
                    );
                }
            }
        }
    }
    window.set_visible(true);
}

impl ApplicationHandler<UserEvent> for App {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        let cause = match cause {
            StartCause::Init => "init",
            StartCause::Poll => "poll",
            StartCause::ResumeTimeReached { .. } => "resume_time_reached",
            StartCause::WaitCancelled { .. } => "wait_cancelled",
        };
        if let Some(render) = &self.render {
            render.record_input_diagnostic_event_loop_turn(
                Instant::now(),
                cause,
                self.window_focused,
                self.captured,
                self.mouse_grab_mode,
            );
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        if headless() {
            self.window_focused = false;
            self.video.fullscreen = FullscreenMode::Windowed;
            self.applied_fullscreen = FullscreenMode::Windowed;
        }
        // Set up placement/fullscreen while hidden, then show the native window
        // before graphics initialization so startup is not console-only.
        let mut attributes = Window::default_attributes()
            .with_title("DinurdoJK")
            .with_visible(false)
            .with_active(!headless())
            .with_inner_size(PhysicalSize::new(
                self.video.resolution[0],
                self.video.resolution[1],
            ));
        if let Some([x, y]) = self.video.window_position {
            attributes = attributes.with_position(PhysicalPosition::new(x, y));
        }
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                eprintln!("Window creation failed: {error}");
                event_loop.exit();
                return;
            }
        };
        #[cfg(windows)]
        super::alt_codes::set_window(&window);
        crate::startup_timeline::mark(crate::startup_timeline::Milestone::WindowCreated);
        // Capture the monitor's desktop size BEFORE entering exclusive mode.
        // The mode switch can change monitor.size(), so this also makes a
        // subsequent return to Desktop reliably use the original desktop size.
        self.desktop_resolution = Self::monitor_desktop_resolution(&window);
        if self.video.resolution_desktop {
            if let Some(resolution) = self.desktop_resolution {
                self.video.resolution = resolution;
            }
        }
        if !self.video.fullscreen.is_windowed() && !headless() {
            if let Err(error) = Self::apply_fullscreen_mode(
                &window,
                self.video.fullscreen,
                self.video.resolution,
                self.video.renderer_backend,
            ) {
                eprintln!("Fullscreen setup failed: {error}; falling back to borderless mode");
                self.video.fullscreen = FullscreenMode::Borderless;
                if let Err(error) = Self::apply_fullscreen_mode(
                    &window, self.video.fullscreen, self.video.resolution, self.video.renderer_backend,
                ) {
                    eprintln!("Borderless setup failed: {error}; falling back to windowed mode");
                    self.video.fullscreen = FullscreenMode::Windowed;
                }
            }
        }
        if self.video.fullscreen.is_windowed() && self.video.window_maximized {
            window.set_maximized(true);
        }
        show_startup_window(&window);
        crate::startup_timeline::mark(crate::startup_timeline::Milestone::WindowShown);
        self.applied_fullscreen = self.video.fullscreen;
        self.applied_renderer_backend = self.video.renderer_backend;
        self.applied_gpu_adapter = self.video.gpu_adapter;
        self.applied_resolution = self.video.resolution;
        self.applied_resolution_desktop = self.video.resolution_desktop;
        self.applied_resolution_mode = self.video.resolution_mode;
        self.applied_grass = self.video.grass;
        self.applied_ocean = self.video.ocean;
        self.applied_reef = self.video.ocean_settings.reef.enabled();
        self.applied_bsp_model_lod = self.video.md3_auto_lod && self.video.bsp_model_lod;
        self.reset_egui_for_window(&window);
        let initial = self.render_snapshot();
        let initial_ui = self.ui_snapshot();
        let render = match RenderThread::spawn(
            window.clone(),
            self.proxy.clone(),
            self.video.renderer_backend,
            initial,
            initial_ui,
            self.base.clone(),
            self.game.clone(),
            "auto".to_owned(),
        ) {
            Ok(render) => render,
            Err(error) => {
                eprintln!("{error}");
                event_loop.exit();
                return;
            }
        };
        self.attach_companion_to_renderer(&render);
        // The startup menu has no gameplay capture, but it should already
        // confine its visible pointer if the new window actually has focus.
        // Do not trust App's optimistic initial window_focused value here.
        self.window_focused = window.has_focus();
        self.window_occluded = false;
        self.window = Some(window);
        self.set_capture(false);
        self.render = Some(render);
        self.profile_background_requested=None;
        self.sync_classic_world_lighting();
        self.previous_tick = Instant::now();
        // A config written before this rule, or by hand, can still say 0. Resolve
        // it now that the window exists and the monitor refresh rate is readable.
        self.set_fps_cap(self.video.fps_cap);
        // Start *CPU-only* map preparation while WGPU initializes. A worker
        // result arriving before the first egui-presented frame is held below;
        // it cannot preempt the first clickable menu with GPU uploads.
        if self.front_end && !self.startup_first_frame_seen && self.asset_mapping.is_none() {
            self.startup_frontend_deferred = self.has_immediate_startup_map()
                && std::env::var_os("JKA_DEFER_STARTUP_MENU_MAP").is_some_and(|value| value == "1");
            if self.startup_frontend_deferred {
                crate::pipeline_jobs::trace_readiness(format_args!("phase=frontend-prep-deferred"));
            } else {
                self.request_frontend_background();
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        let _activity = crate::thread_activity::activity(
            crate::thread_activity::ThreadSlot::Main,
            crate::thread_activity::Task::Event,
        );
        match event {
            UserEvent::FishingWave(sample)=>self.fishing.accept_wave_sample(sample),
            UserEvent::FishPicked(pick)=>self.accept_fish(pick),
            UserEvent::MarineCall(event) => {
                if self.video.ocean_settings.marine_fish > 0.0 {
                    if let Some(sound) = self.game_session.as_mut().and_then(|s| s.sound_presenter.as_mut()) {
                        sound.marine_sound(event);
                    }
                }
            }
            UserEvent::Update(event) => {
                self.handle_update_event(event);
            }
            UserEvent::SavedAccountsReady(result) => {
                // An account edit (possibly a save) may have happened while
                // the worker was enumerating. Never overwrite that newer UI
                // state with a stale snapshot.
                if self.account_editor.is_none() {
                    match result {
                        Ok(accounts) => {
                            self.saved_accounts = accounts;
                            self.account_credential_error = None;
                        }
                        Err(error) => self.account_credential_error = Some(error),
                    }
                    self.egui_repaint_requested = true;
                }
            }
            UserEvent::FrontendSceneCacheReady { path, generation, image } => {
                if self.frontend_scene_cache_generation == generation
                    && self.frontend_scene_cache_path.as_ref() == Some(&path)
                {
                    self.frontend_stage.cache_pending = false;
                    if let Some(image) = image {
                        // The GPU compositor rebuilds its cached-scene bind
                        // group asynchronously. Keep the egui photo visible
                        // until it reports readiness for this specific image.
                        self.neon_menu.renderer_ready = false;
                        // One decoded bitmap feeds the normal egui fallback AND
                        // the WGPU compositor. The copy/upload is on the render
                        // thread, never the UI frame loop.
                        self.render_command(crate::renderer::RenderCommand::SetNeonMenuCache(Some(image.clone())));
                        self.frontend_scene_texture = Some(self.egui_ctx.load_texture(
                            "frontend-scene-snapshot", image, egui::TextureOptions::LINEAR,
                        ));
                        self.egui_repaint_requested = true;
                    }
                }
            }
            UserEvent::FrontendStagePresented(token) => self.on_frontend_stage_presented(token),
            UserEvent::FrontendScenePresented(token) => {
                if self.frontend_scene_token() == Some(token) {
                    if let Some(cinematic) = self.frontend_cinematic.as_mut() {
                        cinematic.scene_presented = Some(token);
                    }
                }
            }
            UserEvent::NeonMenuCompositorReady => {
                self.neon_menu.renderer_ready = true;
                self.egui_repaint_requested = true;
            },
            UserEvent::GammaPrepared(generation) => self.on_gamma_prepared(generation),
            UserEvent::HardwareGamma(status) => self.on_hardware_gamma(status),
            UserEvent::ConsoleCommand(command, accepted) => {
                self.execute_terminal_console_command(command);
                if let Some(accepted) = accepted {
                    let _ = accepted.send(());
                }
            }
            UserEvent::StudioSourceReady {id,error,vram,scenes} => {
                if self.render_studio.bsp_world.as_ref().is_some_and(|world|world.id==id) {
                    self.studio_bsp_ready(id,error);
                } else {self.on_studio_source_ready(id,error,vram,scenes);}
            },
            #[cfg(test)]
            UserEvent::StudioTestScenePresented {..} => {},
            UserEvent::PhotoCaptureProgress(progress) => {
                if self.photo_cancel.as_ref().is_some_and(|c| !c.load(std::sync::atomic::Ordering::Acquire)) {
                    self.console_status = progress.status.clone();
                    self.photo_progress = Some(progress);
                    self.publish_ui();
                }
            }
            UserEvent::PhotoCaptureFinished(result) => {
                self.photo_cancel = None;
                self.photo_progress = None;
                match result {
                    Ok(outputs) => for output in outputs {
                        if let ScreenshotOutput::Saved(path) = output {
                            self.screenshot_catalog_loaded = false;
                            self.screenshot_preview_pending = None;
                            self.console_status = format!("WROTE {}", path.display());
                            self.push_console_path_line(format!("^2{}", self.console_status), path);
                        }
                    },
                    Err(error) => {
                        self.console_status = if error == "Screenshot cancelled" { "SCREENSHOT CANCELLED".into() }
                            else { format!("SCREENSHOT CAPTURE FAILED: {error}") };
                        self.push_console_line(self.console_status.clone());
                    }
                }
                self.publish_ui();
            }
            UserEvent::ScreenshotFinished(result) => {
                match &result {
                    Ok(ScreenshotOutput::Saved(path)) => self.lighting_bench_screenshot(path),
                    Err(_) => self.lighting_bench_capture_error(),
                    _ => {}
                }
                match result {
                    Ok(ScreenshotOutput::FrontendSceneSaved(path)) => {
                        if self.frontend_scene_cache_path.as_ref() == Some(&path) {
                            // Do not pop a just-created cache into the middle of
                            // the cold-start black->live crossfade. It is ready
                            // for the next time this scene is selected.
                            self.push_console_line(format!(
                                "^2MENU SCENE CACHE:^7 {}", path.display()
                            ));
                        }
                    }
                    Ok(ScreenshotOutput::Saved(path)) => {
                        self.screenshot_catalog_loaded = false;
                        self.screenshot_preview_pending = None;
                        self.console_status = format!("WROTE {}", path.display());
                        self.push_console_path_line(format!("^2{}", self.console_status), path);
                    }
                    Ok(ScreenshotOutput::Clipboard) => {
                        self.console_status = "COPIED SCREENSHOT TO CLIPBOARD".into();
                        self.push_console_line(format!("^2{}", self.console_status));
                    }
                    Ok(ScreenshotOutput::VideoFrame {
                        frame_index,
                        width,
                        height,
                        bgra,
                        depth_f32le,
                        timing,
                    }) => {
                        if self.render_studio.still.is_some() {
                            self.on_render_studio_still_frame(frame_index, width, height, bgra, depth_f32le);
                        } else if self.render_studio.export.is_some() {
                            self.on_render_studio_frame(frame_index, width, height, bgra, depth_f32le, timing);
                        } else if self.demo_video_export.is_some() {
                            self.on_demo_video_frame(frame_index, width, height, bgra, depth_f32le);
                        }
                    }
                    Err(error) => {
                        if self.render_studio.export.is_some() || self.render_studio.still.is_some() {
                            self.fail_render_studio_export(format!("frame capture failed: {error}"));
                        } else if self.demo_video_export.is_some() {
                            self.fail_demo_video_export(format!("frame capture failed: {error}"));
                        } else {
                            self.console_status = format!("SCREENSHOT CAPTURE FAILED: {error}");
                            self.push_console_line(format!("^1{}", self.console_status));
                        }
                    }
                }
                self.publish_ui();
            }
            UserEvent::HdrOutputChanged { status, active, available_modes } => {
                let was_native_hdr = self.hdr_output_active;
                self.hdr_output_status = status;
                self.hdr_output_active = active;
                self.hdr_available_modes = available_modes;
                self.hdr_modes_known = true;
                self.demote_unsupported_hdr_output();
                if self.hdr_output_active && self.video.gamma_method.is_hardware() {
                    self.set_gamma_method(crate::gamma::GammaMethod::Shader);
                }
                // A live Windows HDR->SDR transition changes the format of an
                // already allocated FP16 compositor. Rebuild once in SDR so
                // no hidden output submission survives the capability loss.
                if was_native_hdr && !active && !self.video_restart_in_flight() {
                    self.restart_renderer_internal(false);
                    return;
                }
                self.publish_ui();
            }
            UserEvent::RendererReady {
                supported_msaa,
                wireframe_supported,
                hdr_output_status,
                hdr_output_active,
                hdr_available_modes,
                adapter_name,
                adapter_type,
            } => {
                crate::startup_timeline::mark(crate::startup_timeline::Milestone::RendererReady);
                self.reload_studio_gpu_sources();
                // A restarted renderer has no Studio viewer rectangle: clear the
                // send latches so the next UI frame re-sends them. Without this,
                // a vid_restart/mode change left Studio frames rendering (and
                // exporting) as full-window draws with the editor UI in them.
                self.render_studio_world_compositor = None;
                self.asset_preview_viewport_key = None;
                if let Some(size) = self.render_studio.capture_size {
                    self.render_command(RenderCommand::SetStudioExportSize(Some(size)));
                }
                self.active_gpu_name = adapter_name;
                self.active_gpu_type = adapter_type;
                self.hdr_output_status = hdr_output_status;
                self.hdr_output_active = hdr_output_active;
                self.hdr_available_modes = hdr_available_modes;
                self.hdr_modes_known = true;
                self.demote_unsupported_hdr_output();
                // A startup SDR fallback does not allocate the HDR compositor;
                // the applied output must match the renderer, not the request.
                if !self.hdr_output_active
                    && self.applied_hdr_output != 0
                    && self.hdr_available_modes & (1 << self.applied_hdr_output.min(3)) == 0
                {
                    self.applied_hdr_output = 0;
                }
                if self.hdr_output_active && self.video.gamma_method.is_hardware() {
                    self.set_gamma_method(crate::gamma::GammaMethod::Shader);
                }
                self.supported_msaa = supported_msaa;
                self.wireframe_supported = wireframe_supported;
                if !self.supported_msaa.contains(&self.video.msaa_samples) {
                    self.video.msaa_samples = 1;
                    self.mark_config_dirty();
                }
                if !self.wireframe_supported && self.video.wireframe_mask != 0 {
                    self.video.wireframe_mask = 0;
                    self.mark_config_dirty();
                }
                self.console_status = format!(
                    "RENDER THREAD READY | MSAA {:?} | WIREFRAME {}",
                    self.supported_msaa,
                    if self.wireframe_supported {
                        "SUPPORTED"
                    } else {
                        "UNAVAILABLE"
                    }
                );
                self.push_console_line(format!("^2{}", self.console_status));
                self.publish_ui();

                // The native window is already visible during graphics startup.
                // Request its first rendered frame once the renderer is ready.
                if !self.startup_first_frame_seen {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
            }
            UserEvent::CompanionReady { id } => {
                if self
                    .companion
                    .as_ref()
                    .is_some_and(|companion| companion.id.0 == id)
                {
                    self.console_status = "COMPANION WINDOW: READY".into();
                    self.mark_companion_dirty();
                    self.egui_repaint_requested = true;
                }
            }
            UserEvent::CompanionError { id, error } => {
                if self
                    .companion
                    .as_ref()
                    .is_some_and(|companion| companion.id.0 == id)
                {
                    self.console_status = format!("COMPANION WINDOW ERROR: {error}");
                    self.push_console_line(format!("^1{}", self.console_status));
                    self.companion_target_enabled = false;
                }
            }
            UserEvent::SettingsUpdatePresented(serial) => self.on_settings_update_presented(serial),
            UserEvent::MapVisible { request_id, at } => self.on_map_visible(request_id, at),
            UserEvent::SettingsUpdateFinished(serial) => self.on_settings_update_finished(serial),
            UserEvent::RendererRestartLoadingPresented => {
                self.retire_renderer_after_loading_screen();
            }
            UserEvent::VideoDisplayPresented(token) => {
                if self.video_display_present_wait == Some(token) {
                    self.video_display_present_wait = None;
                    self.begin_pending_video_confirmation();
                    self.publish_ui();
                }
            }
            UserEvent::RendererFirstFrame => {
                self.show_window_after_restart();
                crate::startup_timeline::mark(crate::startup_timeline::Milestone::FirstPresent);
                // The main HWND has now presented. Move the already-visible
                // startup console behind it and release queued terminal output.
                crate::startup_console::reveal();
                crate::logging::activate_console_output();
                self.sync_gamma_focus();
                if std::mem::take(&mut self.startup_continued_unpresented)
                    && self.renderer_restart_started.is_none() {
                    // Startup already ran while the window was hidden; this is
                    // its first present, not the end of a renderer restart.
                    return;
                }
                if self.startup_first_frame_seen {
                    if self.front_end || self.live_without_world || self.demo_without_world {
                        self.renderer_restart_loading = false;
                        if let Some(restart_started) = self.renderer_restart_started.take() {
                            let total_ms = restart_started.elapsed().as_secs_f64() * 1000.0;
                            println!(
                                "[VID_RESTART] backend/display restart to first {} frame {:.1} ms",
                                if self.front_end {
                                    "menu"
                                } else {
                                    "worldless live"
                                },
                                total_ms
                            );
                        }
                        self.resume_client_after_video_restart();
                        self.begin_pending_video_confirmation();
                        self.publish_ui();
                    }
                    return;
                }
                self.continue_startup_after_first_frame();
            }
            UserEvent::RendererStartupUnpresented => {
                // Alt+Tab before the first frame: the window is minimized or
                // unfocused and cannot present. Startup must not wait for it.
                if self.startup_first_frame_seen {
                    return;
                }
                println!("[STARTUP] window not presenting (Alt+Tab); continuing startup without the first frame");
                self.startup_continued_unpresented = true;
                self.continue_startup_after_first_frame();
                if !self.startup_first_menu_frame_seen {
                    self.startup_first_menu_frame_seen = true;
                    if let Some(prepared) = self.deferred_frontend_map.take() {
                        let _ = self.proxy.send_event(prepared);
                    }
                }
            }
            UserEvent::RendererFirstMenuFrame => {
                if !self.startup_first_menu_frame_seen {
                    self.startup_first_menu_frame_seen = true;
                    crate::startup_timeline::mark(crate::startup_timeline::Milestone::FirstMenuPresent);
                    crate::startup_timeline::report("first_menu");
                }
                // Sending this back through the normal event path preserves all
                // existing MapPrepared semantics and its request-id rejection.
                if let Some(prepared) = self.deferred_frontend_map.take() {
                    let _ = self.proxy.send_event(prepared);
                }
            }
            UserEvent::WaterSplashes(splashes) => self.play_water_splashes(&splashes),
            UserEvent::VehicleWaterSounds(sounds) => {
                if let Some(sound) = self.game_session.as_mut().and_then(|s| s.sound_presenter.as_mut()) { sound.vehicle_water_sounds(&sounds); }
            }
            UserEvent::RenderStats(stats) => {
                self.accumulate_perf_sample(&stats);
                self.video.msaa_samples = stats.msaa_samples;
                // Renderer statistics are asynchronous telemetry, not a settings
                // acknowledgement. A queued sample can be older than a menu/cvar
                // change, so never let it overwrite the requested VSync state.
                let client = self
                    .game_session
                    .as_ref()
                    .map_or_else(ClientFramePerf::default, |playback| playback.client_perf);
                let previous = self.perf;
                self.perf = PerfStats {
                    history: stats.history,
                    early_submit: stats.early_submit,
                    presentmon: stats.presentmon,
                    vram: stats.vram,
                    ram: (self.video.draw_fps & crate::performance::overlay::CARD != 0)
                        .then(super::process_memory::used_and_installed),
                    main_stages_ms: self.hitch.take_main_stages(),
                    scene: stats.scene,
                    fps: stats.fps,
                    frame_ms: stats.frame_ms,
                    cpu_prepare_ms: stats.cpu_prepare_ms,
                    cpu_acquire_ms: stats.cpu_acquire_ms,
                    cpu_encode_ms: stats.cpu_encode_ms,
                    cpu_submit_ms: stats.cpu_submit_ms,
                    cpu_present_ms: stats.cpu_present_ms,
                    dynamic_model_prepare_ms: stats.dynamic_model_prepare_ms,
                    dynamic_model_surfaces: stats.dynamic_model_surfaces,
                    dynamic_model_vertices: stats.dynamic_model_vertices,
                    dynamic_model_indices: stats.dynamic_model_indices,
                    client_total_ms: client.total_ms,
                    client_snapshot_ms: client.snapshot_ms,
                    client_audio_ms: client.audio_ms,
                    client_events_ms: client.events_ms,
                    client_event_prepare_ms: client.event_prepare_ms,
                    client_event_worker_jobs: client.event_worker_jobs,
                    client_event_worker_threads: client.event_worker_threads,
                    client_event_worker_parallel: client.event_worker_parallel,
                    client_event_sound_decode_ms: client.event_sound_decode_ms,
                    client_event_sound_decode_jobs: client.event_sound_decode_jobs,
                    client_event_sound_decode_parallel: client.event_sound_decode_parallel,
                    client_entity_present_ms: client.entity_present_ms,
                    client_player_present_ms: client.player_present_ms,
                    client_followed_player_ms: client.followed_player_ms,
                    client_fx_ms: client.fx_ms,
                    client_fx_tessellate_ms: client.fx_tessellate_ms,
                    client_fx_draws: client.fx_draws,
                    client_fx_sprites: client.fx_sprites,
                    client_fx_oriented_quads: client.fx_oriented_quads,
                    client_fx_lines: client.fx_lines,
                    client_fx_quads: client.fx_quads,
                    client_fx_meshes: client.fx_meshes,
                    client_fx_cylinders: client.fx_cylinders,
                    client_fx_render_surfaces: client.fx_render_surfaces,
                    client_fx_cpu_geom_surfaces: client.fx_cpu_geom_surfaces,
                    client_fx_cpu_vertices: client.fx_cpu_vertices,
                    client_fx_cpu_indices: client.fx_cpu_indices,
                    client_fx_gpu_sprite_batches: client.fx_gpu_sprite_batches,
                    client_fx_gpu_sprite_instances: client.fx_gpu_sprite_instances,
                    ghoul2_pose_ms: client.ghoul2_pose_ms,
                    ghoul2_motion_pose_ms: client.ghoul2_motion_pose_ms,
                    ghoul2_skin_ms: client.ghoul2_skin_ms,
                    ghoul2_bolt_ms: client.ghoul2_bolt_ms,
                    ghoul2_pose_evals: client.ghoul2_pose_evals,
                    ghoul2_motion_pose_evals: client.ghoul2_motion_pose_evals,
                    ghoul2_bolt_queries: client.ghoul2_bolt_queries,
                    ghoul2_surfaces: client.ghoul2_surfaces,
                    ghoul2_vertices: client.ghoul2_vertices,
                    ghoul2_frustum_tests: client.ghoul2_frustum_tests,
                    ghoul2_frustum_culled: client.ghoul2_frustum_culled,
                    ghoul2_lod_counts: client.ghoul2_lod_counts,
                    gpu_ms: stats.gpu_ms,
                    gpu_depth_ms: stats.gpu_depth_ms,
                    gpu_hiz_ms: stats.gpu_hiz_ms,
                    gpu_cull_ms: stats.gpu_cull_ms,
                    gpu_cluster_ms: stats.gpu_cluster_ms,
                    gpu_world_ms: stats.gpu_world_ms,
                    gpu_fx_sprites_ms: stats.gpu_fx_sprites_ms,
                    gpu_post_ms: stats.gpu_post_ms,
                    gpu_ui_ms: stats.gpu_ui_ms,
                    cull_visible: stats.cull_visible,
                    cull_frustum_rejected: stats.cull_frustum_rejected,
                    cull_hiz_rejected: stats.cull_hiz_rejected,
                    cull_pvs_rejected: stats.cull_pvs_rejected,
                    cull_area_rejected: stats.cull_area_rejected,
                    input_event_to_sim_ms: stats.input_event_to_sim_ms,
                    input_sim_to_render_ms: stats.input_sim_to_render_ms,
                    input_event_to_latch_ms: stats.input_event_to_latch_ms,
                    input_latch_to_submit_ms: stats.input_latch_to_submit_ms,
                    input_latch_to_present_call_ms: stats.input_latch_to_present_call_ms,
                    input_event_to_present_call_ms: stats.input_event_to_present_call_ms,
                    input_event_to_present_call_max_ms: stats.input_event_to_present_call_max_ms,
                    input_latency_samples: stats.input_latency_samples,
                };
                // Latency is only measured while the mouse moves. Keep the last
                // reading (0 samples marks it old) instead of blinking to empty.
                if stats.input_latency_samples == 0 {
                    self.perf.input_event_to_sim_ms = previous.input_event_to_sim_ms;
                    self.perf.input_sim_to_render_ms = previous.input_sim_to_render_ms;
                    self.perf.input_event_to_present_call_ms = previous.input_event_to_present_call_ms;
                    self.perf.input_event_to_present_call_max_ms = previous.input_event_to_present_call_max_ms;
                }
                let shown = std::mem::take(&mut self.threads);
                self.threads = stats.threads.iter().map(|thread| ThreadPerfStats {
                    idle_updates: ThreadPerfStats::next_idle_updates(thread.busy_percent,
                        shown.iter().find(|old| old.id == thread.id).map(|old| old.idle_updates)),
                    id: thread.id,
                    name: thread.name.clone(),
                    task: thread.task,
                    active: thread.active,
                    busy_percent: thread.busy_percent,
                }).collect();
                // Perf/thread counters refresh at 2 Hz. Share the thread array
                // instead of cloning the entire retained UI/console snapshot, and
                // do not send anything when the renderer HUD is not displaying it.
                if crate::performance::overlay::corner(self.video.draw_fps) != 0 {
                    self.publish_telemetry_ui();
                }
            }
            UserEvent::RiverUpdated {id,result} => {
                if let Err(error)=&result { self.push_console_line(format!("^1River {id}: {error}")); }
                self.river_editor.finish(id,result);
                self.egui_repaint_requested=true;
            }
            UserEvent::RiverSourceUpdated {id,controls,source,error} => {
                self.river_editor.finish_live(id,controls,source,error);
                self.egui_repaint_requested=true;
            }
            UserEvent::RendererError(error) => {
                self.settings_update = None;
                // A failed renderer must reveal diagnostics even without a frame.
                crate::startup_console::reveal();
                crate::logging::activate_console_output();
                self.restore_gamma_before_restart();
                self.renderer_restart_started = None;
                self.renderer_restart_loading = false;
                self.video_apply_map_request = None;
                self.pending_world_upload_compression = None;
                self.video_display_present_wait = None;
                self.show_window_after_restart();
                eprintln!("Renderer: {error}");
                self.console_status = format!("RENDERER ERROR: {error}");
                self.push_console_line(format!("^1{}", self.console_status));

                // Without a fallback, unblock input so the user can quit or
                // recover from console rather than being trapped in restart.
                if self.pending_renderer_restart.is_none()
                    && self.pending_video_confirmation.is_none()
                    && self.video_confirmation.is_none()
                {
                    self.resume_client_after_video_restart();
                }
                // A renderer restart can fail asynchronously after RenderThread::spawn
                // has returned (for example a DXGI surface/configuration failure).
                // Do not leave the user staring at a dead renderer until the normal
                // 15-second confirmation timeout expires; restore the last known-good
                // backend/display mode immediately.
                if self.video_confirmation.is_some() || self.pending_video_confirmation.is_some() {
                    self.revert_video_settings("FAILED");
                    return;
                }
                self.publish_ui();
            }
            UserEvent::SurfaceInspected(mut info) => {
                if let Some(info) = &mut info {
                    self.enrich_surface_inspector(info);
                }
                match info {
                    Some(info) => self.push_trace_entry(info),
                    None => {
                        self.surface_inspector = None;
                        self.publish_ui();
                    }
                }
            }
            UserEvent::MapLoadProgress {
                request_id,
                task,
                completed,
                total,
            } => {
                if request_id & super::render_studio_demo::STUDIO_REQUEST_BIT != 0 {
                    self.studio_map_progress(request_id, task, completed, total);
                    return;
                }
                if request_id != self.latest_request_id {
                    return;
                }
                // `tick` publishes it.
                if let Some(loading) = self.loading.as_mut().filter(|loading| loading.request_id == request_id) {
                    loading.update_worker(task, completed, total);
                    loading.note_worker_progress();
                }
            }
            UserEvent::SunBakeProgress { completed, stage } => {
                self.sun_bake_progress = if stage == crate::renderer::SunBakeStage::Off {
                    None
                } else {
                    Some((completed.min(1000), stage))
                };
                self.publish_ui();
            }
            UserEvent::BakedSunDirectionStatus(status) => {
                self.baked_sun_direction_status = status;
                self.publish_ui();
            }
            UserEvent::WaterSurfaceStatus(status) => {
                self.water_surface_status = status;
                if status == crate::runtime::WaterSurfaceStatus::Failed {
                    self.push_console_line(
                        "^1Water quality unavailable:^7 its shaders could not be built. Stock water stays; see latest.log.".to_owned());
                }
                self.egui_repaint_requested = true;
                self.publish_ui();
            }
            UserEvent::OceanPrepared { map_hash, result } => self.finish_ocean_build(map_hash, result),
            UserEvent::BakedSunAutoStatus(status) => {
                self.baked_sun_auto_status = status;
                self.publish_ui();
            }
            UserEvent::WorldGiProgress { progress } => {
                self.world_gi_progress=progress;
                self.publish_ui();
            }
            UserEvent::StaticAoProgress { completed, total } => {
                self.static_ao_progress = if total == 0 || completed >= total {
                    None
                } else {
                    Some((completed, total))
                };
                self.publish_ui();
            }
            UserEvent::SteamAudioScenePrepared {
                request_id,
                map_name,
                result,
            } => {
                if request_id != self.latest_request_id || !self.audio.may_use_steam() {
                    return;
                }
                match result {
                    Ok(prepared) => {
                        let has_background_bake = prepared.bake_request.is_some();
                        self.steam_audio_acoustic_mesh =
                            Some(Arc::clone(&prepared.acoustic_mesh));
                        self.steam_audio_bake = prepared.bake.clone();
                        self.steam_audio_bake_error = None;
                        if !has_background_bake {
                            self.steam_audio_bake_progress = None;
                        }
                        self.latest_prepare_options.steam_audio = true;
                        self.latest_prepare_options.steam_audio_eal_probes = prepared.eal_probes;
                        if let Some(cache) = &mut self.prepared_map_cache {
                            cache.prepare_options.steam_audio = true;
                            cache.prepare_options.steam_audio_eal_probes = prepared.eal_probes;
                            let cached = Arc::make_mut(&mut cache.map);
                            cached.steam_audio_acoustic_mesh =
                                Some(Arc::clone(&prepared.acoustic_mesh));
                            cached.steam_audio_bake = prepared.bake.clone();
                            // The targeted worker owns any live bake request.
                            cached.steam_audio_bake_request = None;
                        }
                        if let Some(sound) = self
                            .game_session
                            .as_mut()
                            .and_then(|session| session.sound_presenter.as_mut())
                        {
                            sound.set_steam_audio_map(
                                Some(Arc::clone(&prepared.acoustic_mesh)),
                                prepared.bake.clone(),
                            );
                        }
                        println!(
                            "{map_name}: Steam Audio current-map acoustic scene attached{}",
                            if prepared.bake.is_some() {
                                " (cached bake loaded)"
                            } else if has_background_bake {
                                " (background bake queued)"
                            } else {
                                ""
                            }
                        );
                    }
                    Err(error) => {
                        self.steam_audio_bake_progress = None;
                        self.steam_audio_bake_error = Some(error.clone());
                        eprintln!(
                            "{map_name}: Steam Audio current-map acoustic preparation failed: {error}"
                        );
                        self.push_console_error(format!(
                            "^1Steam Audio:^7 current-map acoustic preparation failed: {error}"
                        ));
                    }
                }
                self.publish_ui();
            }
            UserEvent::SteamAudioBakeProgress {
                request_id,
                map_name,
                progress,
            } => {
                if request_id != self.latest_request_id {
                    // Its result is discarded when it finishes (Steam Audio's
                    // own cancel is unsafe; see steam_audio::load_or_bake).
                    crate::steam_audio::cancel_background_bake();
                    return;
                }
                if !self.audio.may_use_steam() {
                    return;
                }
                let progress = progress.clamp(0.0, 1.0);
                let first_report = self.steam_audio_bake_progress.is_none();
                self.steam_audio_bake_progress = if progress >= 1.0 {
                    None
                } else {
                    Some(progress)
                };
                self.steam_audio_bake_error = None;
                // Steam Audio reports 0 % more than once; say it once.
                if progress <= f32::EPSILON && first_report {
                    println!(
                        "{map_name}: Steam Audio background bake started; direct current-map acoustics remain active while cached probe data is prepared"
                    );
                }
                self.publish_ui();
            }
            UserEvent::SteamAudioBakeFinished {
                request_id,
                map_name,
                result,
                elapsed_ms,
            } => {
                if request_id != self.latest_request_id {
                    return;
                }
                self.steam_audio_bake_progress = None;
                match result {
                    Ok(data) => {
                        println!(
                            "{map_name}: Steam Audio background bake finished in {:.1} ms: {} probes / {:.2} MiB / {}",
                            elapsed_ms,
                            data.probe_count,
                            data.serialized_bytes() as f64 / (1024.0 * 1024.0),
                            if data.runtime_validated { "validated" } else { "NOT validated" },
                        );
                        if self.audio.may_use_steam() {
                            let data = Arc::new(data);
                            self.steam_audio_bake = Some(Arc::clone(&data));
                            self.steam_audio_bake_error = None;
                            if let Some(cache) = &mut self.prepared_map_cache {
                                let cached = Arc::make_mut(&mut cache.map);
                                cached.steam_audio_bake = Some(Arc::clone(&data));
                                cached.steam_audio_bake_request = None;
                            }
                            if let Some(sound) = self
                                .game_session
                                .as_mut()
                                .and_then(|session| session.sound_presenter.as_mut())
                            {
                                sound.set_steam_audio_map(
                                    self.steam_audio_acoustic_mesh.clone(),
                                    Some(data),
                                );
                            }
                        } else {
                            println!(
                                "{map_name}: Steam Audio bake was cached, but Steam Audio is no longer selected (s_positionalAudio); runtime attachment skipped"
                            );
                        }
                    }
                    Err(error) => {
                        eprintln!("{map_name}: Steam Audio background bake failed: {error}");
                        if self.audio.may_use_steam() {
                            self.steam_audio_bake = None;
                            self.steam_audio_bake_error = Some(error);
                        }
                    }
                }
                self.publish_ui();
            }
            UserEvent::ShaderRemapPrepared {
                request_id, started, name, base_texture_count, result,
            } => {
                if request_id != self.latest_request_id || !self.shader_remap_upload {
                    return; // superseded by a real map load or renderer restart
                }
                // A second command while the worker was resolving targets
                // supersedes its result. Never install stale stage bindings.
                if self.shader_remap_dirty {
                    self.shader_remap_upload = false;
                    if let Err(error) = self.rebuild_shader_remapped_world() {
                        self.push_console_line(format!("^1shader remap: {error}"));
                    }
                    return;
                }
                match result {
                    Ok(plan) => self.render_command(RenderCommand::RemapMap {
                        request_id, started, name, plan, base_texture_count,
                        studio_world: None,
                    }),
                    Err(error) => {
                        self.shader_remap_upload = false;
                        self.push_console_line(format!("^1shader remap: {error}"));
                        self.publish_ui();
                    }
                }
            }
            UserEvent::VoteMapPrewarmed { token, result, elapsed_ms } => {
                if self.vote_map_prewarm.as_ref().is_none_or(|pending| pending.token != token) {
                    if self.vote_map_preload_mode == 3 {
                        self.push_console_line(format!(
                            "[VOTE PREWARM DBG] ignored late CPU result token={token} after {elapsed_ms:.1} ms; active token={:?}",
                            self.vote_map_prewarm.as_ref().map(|pending| pending.token),
                        ));
                    }
                    return;
                }
                match result {
                    Ok(map) => {
                        if let Some(pending) = self.vote_map_prewarm.as_mut() {
                            pending.prepared = Some(Arc::from(map));
                        }
                        if let Some(name) = self.vote_map_prewarm.as_ref().map(|pending| pending.name.clone()) {
                            self.push_console_line(format!("[VOTE PREWARM] CPU seed ready for {name} in {elapsed_ms:.1} ms (no GPU upload)"));
                        }
                    }
                    Err(error) => {
                        self.push_console_line(format!("[VOTE PREWARM] preparation failed: {error}"));
                        self.cancel_vote_map_prewarm();
                    }
                }
            }
            UserEvent::MapPrepared {
                request_id,
                started,
                name,
                mut map,
                fx_light_promotion,
            } => {
                if self.render_studio.bsp_world.as_ref().is_some_and(|world|world.id==request_id) {
                    self.studio_bsp_prepared(request_id,map);
                    return;
                }
                if request_id & super::render_studio_demo::STUDIO_REQUEST_BIT != 0 {
                    self.on_studio_source_prepared(request_id,map,fx_light_promotion);
                    return;
                }
                if request_id != self.latest_request_id {
                    return;
                }
                // Main-thread work between the worker's MapPrepared and the
                // LoadMap hand-off; the render thread is idle until then.
                let prepared_received_ms = started.elapsed().as_secs_f64() * 1000.0;
                let mut prepared_laps = crate::runtime::LapRecorder::started_if(
                    crate::logging::renderer_verbose_enabled(2));
                let frontend_background =
                    self.front_end && self.frontend_background_request_id == Some(request_id);
                if frontend_background {
                    crate::startup_timeline::mark(crate::startup_timeline::Milestone::MapPrepared);
                    if !self.startup_first_menu_frame_seen {
                        // No GPU resource allocation/uploads before the first
                        // usable menu frame. A later gameplay/map request
                        // cancels this using latest_request_id as usual.
                        self.deferred_frontend_map = Some(UserEvent::MapPrepared {
                            request_id, started, name, map, fx_light_promotion,
                        });
                        return;
                    }
                }
                let map_edit_preview = self.map_edit_preview_request_id == Some(request_id);
                if frontend_background {
                    self.fx_light_promotion_catalog = Arc::clone(&fx_light_promotion);
                    self.menu_props = None;
                }
                if !frontend_background && !map_edit_preview {
                    self.fx_light_promotion_catalog = Arc::clone(&fx_light_promotion);
                    // Live-map preparation can overlap the previous CGame. Only
                    // patch a session that already belongs to this prepared map;
                    // a later GameSession construction reads the app catalog.
                    let session_matches_map = self.game_session.as_ref().is_some_and(|session| {
                        session.map_name.as_deref().is_some_and(|map_name| {
                            Self::normalized_bsp_name(map_name)
                                == Self::normalized_bsp_name(&name)
                        })
                    });
                    if session_matches_map {
                        if let Some(session) = self.game_session.as_mut() {
                            session.set_fx_light_promotion_catalog(Arc::clone(&fx_light_promotion));
                        }
                    }
                }
                if let Some(net) = &self.net {
                    use crate::ocean::authoring::{AuthoredOcean, CS_OCEANS, CS_WEATHER};
                    let strings = &net.session().decoder().configstrings;
                    let mut oceans = Vec::new();
                    for index in 0..8 {
                        if let Some(mut ocean) = strings
                            .get(&(CS_OCEANS + index as u16))
                            .and_then(|s| AuthoredOcean::parse(index, s))
                        {
                            if let Some(weather) = strings.get(&(CS_WEATHER + ocean.weather as u16))
                            {
                                ocean.apply_weather(weather);
                            }
                            oceans.push(ocean);
                        }
                    }
                    if !oceans.is_empty() {
                        let map = map.as_mut();
                        // Prepare already built the planes from this BSP's own
                        // markers, inside the PVS plan. Rebuilding them here
                        // empties those planned pieces and appends unplanned
                        // ones, which made the water vanish. Only a map whose
                        // BSP has no markers (server-only oceans) needs them.
                        if map.authored_oceans.is_empty() {
                            scene::append_authored_ocean_planes(
                                &oceans,
                                &mut map.vertices,
                                &mut map.batches,
                                &mut map.pvs_batches,
                            );
                        }
                        map.authored_oceans = oceans;
                    }
                }
                prepared_laps.lap("FX catalog + authored oceans");
                if map_edit_preview {
                    // Source-map preparation rebuilt movement collision from the
                    // same text revision as this render world. Hold it until the
                    // renderer reports WorldUploaded so the player never collides
                    // against geometry that is not the geometry on screen yet.
                    self.map_edit_preview_pending_collision = map.collision.clone();
                    if self.map_edit_preview_pending_collision.is_none() {
                        eprintln!(
                            "Map editor preview {name}: rebuilt source map has no gameplay collision; keeping previous collision world"
                        );
                    }

                    // Do not clone this prepared world into the restart cache on
                    // every mouse gesture. The edit preview is deliberately
                    // transient; cloning the full CPU map here can cost more than
                    // the brush rebuild itself on large source maps.
                    self.triangles = map.triangles;
                    self.render_command(RenderCommand::LoadMap {
                        request_id,
                        started,
                        name,
                        map,
                        studio_world: None,
                    });
                    self.publish_snapshot();
                    return;
                }

                let has_grass = !map.grass_patches.is_empty();
                let has_ocean = self.latest_prepare_options.ocean
                    && prepared_map_has_ocean_surface(map.as_ref());
                let has_acoustics = map.steam_audio_acoustic_mesh.is_some() || map.echo_geometry.is_some();
                if let Some(loading) = &mut self.loading {
                    if loading.request_id == request_id {
                        loading.set_optional_task_presence(
                            crate::thread_activity::Task::MapGrass,
                            has_grass,
                            true,
                        );
                        loading.set_optional_task_presence(
                            crate::thread_activity::Task::MapOcean,
                            has_ocean,
                            false,
                        );
                        loading.set_optional_task_presence(
                            crate::thread_activity::Task::MapAcoustics,
                            has_acoustics,
                            true,
                        );
                    }
                }
                // Baselines include globally sent misc_bsp holders even before
                // the first active snapshot. Reserve their shared-handle copies
                // during the normal upload, avoiding a second upload on join.
                if !frontend_background {
                    let decoder = self
                        .net
                        .as_ref()
                        .map(|net| net.session().decoder())
                        .or_else(|| self.game_session.as_ref().map(|session| &session.decoder));
                    if let Some(decoder) = decoder {
                        let mut counts = std::collections::BTreeMap::new();
                        for entity in decoder.baselines.values() {
                            if entity.field_i32("eType") == Some(crate::cgame::ET_MOVER)
                                && entity.field_i32("solid") == Some(0x00ff_ffff)
                            {
                                if let Some(model) = entity
                                    .field_i32("modelindex")
                                    .and_then(|index| u32::try_from(index).ok())
                                {
                                    *counts.entry(model).or_insert(0) += 1;
                                }
                            }
                        }
                        map.reserve_inline_instances(&counts);
                    }
                }
                // CG_Init applies CS_SHADERSTATE before the first rendered frame.
                // Consume those actions only when this worker result belongs to
                // the cgame that owns them. A speculative live-map prefetch can
                // finish while the previous cgame is still alive; its remap
                // state must never be baked into the prefetched/new world.
                let shader_remap_map_matches_session = !frontend_background
                    && self.game_session.as_ref().is_some_and(|session| {
                        session.map_name.as_deref().is_some_and(|map_name| {
                            Self::normalized_bsp_name(map_name)
                                == Self::normalized_bsp_name(&name)
                        })
                    });
                if shader_remap_map_matches_session {
                    self.consume_server_shader_remaps();
                }

                prepared_laps.lap("loading rows + baselines + remap state");
                let cache_started = Instant::now();
                // Material pixels live on the GPU after upload and are
                // reloadable from their pk3 (verified by content hash), so the
                // cache keeps only the ones CPU work still reads.
                let mut cached = map.as_ref().clone();
                let released = cached.release_reloadable_pixels();
                    self.collision_debug.invalidate();
                    self.prepared_map_cache = Some(PreparedMapCache {
                        label: name.clone(),
                        prepare_options: self.latest_prepare_options,
                        // Keep the authored/unremapped world as the restart source.
                        // Runtime R_RemapShader changes are presentation state, not
                        // a destructive rewrite of this cache.
                        map: Arc::new(cached),
                    });
                rverbose!(
                    2,
                    "Map restart cache: retained prepared CPU map in {:.1} ms ({:.1} MiB of reloadable texture pixels released)",
                    cache_started.elapsed().as_secs_f64() * 1000.0,
                    released as f64 / (1024.0 * 1024.0)
                );
                prepared_laps.lap("restart cache clone");

                // q3map_dinurdoPromoted overrides belong to this map, whichever
                // session owns it; fold them into the same initial upload.
                let ocean_prepared = self.latest_prepare_options.ocean
                    && super::map_loading::prepared_map_has_ocean_surface(map.as_ref());
                let rivers_survive = !(shader_remap_map_matches_session
                    && self.shader_remaps.has_authored_remaps());
                self.install_shader_promotion(map.as_ref(), ocean_prepared, rivers_survive);
                let remap_state = if shader_remap_map_matches_session {
                    self.shader_remaps.clone()
                } else {
                    self.shader_remaps.promotion_only()
                };
                if !remap_state.is_empty() {
                    if let Err(error) = scene::apply_shader_remaps_in_place(
                        map.as_mut(),
                        &self.base,
                        self.game.as_deref(),
                        self.latest_prepare_options,
                        &remap_state,
                    ) {
                        self.push_console_line(format!("^1shader remap: {error}"));
                    }
                }
                prepared_laps.lap("server shader remaps");
                // The unmodified cache was captured above. Only transform the
                // derived render copy; toggling the cvar later recovers the
                // authored two-pass recipe without BSP/asset re-preparation.
                if self.video.stage_collapse_extra {
                    scene::apply_reverse_lightmap_collapse_in_place(map.as_mut());
                }
                prepared_laps.lap("reverse lightmap collapse");
                // Normally a no-op (the worker already fused); a nonzero count
                // means this rebuilt batches and the AUTO 4 plan on the main thread.
                let fusion_changed = if self.video.additive_stage_fusion {
                    scene::fuse_additive_stage_fusion_in_place(map.as_mut())
                } else {
                    scene::expand_additive_stage_fusion_in_place(map.as_mut())
                };
                prepared_laps.lap(if fusion_changed == 0 {
                    "additive fusion check (no-op)"
                } else if self.video.additive_stage_fusion {
                    "additive fusion REBUILD"
                } else {
                    "additive expansion REBUILD"
                });
                scene::apply_bsp_diffuse_lighting_in_place(map.as_mut(), self.video.bsp_diffuse_lighting);
                if shader_remap_map_matches_session {
                    // This upload now represents the complete remap/reset state
                    // observed at MapPrepared. Later server commands can set the
                    // bit again while this upload is in flight.
                    self.shader_remap_dirty = false;
                }
                // What is resident is what this map was prepared with, whichever
                // renderer instance loaded it. Enabling grass/ocean beyond that
                // needs the map prepared again.
                self.applied_grass = self.latest_prepare_options.grass;
                self.applied_ocean = self.latest_prepare_options.ocean;
                self.forget_trace();
                self.entity_graph = map.entity_graph.clone();
                self.entity_marker_cache = None;
                if map.map_file_stats.is_some() {
                    let loose_map = map.source.extension().is_some_and(|extension| {
                        extension.to_string_lossy().eq_ignore_ascii_case("map")
                    });
                    if loose_map {
                        let should_refresh_editor = self.map_editor.as_ref().is_none_or(|editor| {
                            editor.source_path.as_path() != map.source.as_path()
                                || !editor.has_pending_changes()
                        });
                        if should_refresh_editor {
                            match MapEditor::open(&map.source) {
                                Ok(editor) => self.map_editor = Some(editor),
                                Err(error) => {
                                    eprintln!("Source map editor: {error}");
                                    self.map_editor = None;
                                    self.console_status =
                                        format!("MAP EDITOR UNAVAILABLE: {error}");
                                }
                            }
                        }
                    } else {
                        self.map_editor = None;
                        if self.source_map_edit_on_load {
                            self.console_status = format!(
                                "MAP EDITOR: {} is packaged in {}; save-back requires a loose maps/*.map file",
                                name,
                                map.source.display()
                            );
                            self.push_console_path_line(
                                format!("^3{}", self.console_status),
                                map.source.clone(),
                            );
                        }
                    }
                } else {
                    self.map_editor = None;
                    self.source_map_edit_on_load = false;
                }
                if crate::logging::renderer_verbose_enabled(1) {
                    crate::logging::write_line_with_path(
                        crate::logging::Level::Info,
                        format_args!(
                            "{}: {} triangles, {} draw batches, {} textures, {} lightmap pages; source {}",
                            name,
                            map.triangles,
                            map.batches.len(),
                            map.textures.len(),
                            map.lightmap_pages,
                            map.source.display()
                        ),
                        map.source.clone(),
                    );
                }
                if let Some(distance_cull) = map.distance_cull {
                    rverbose!(
                        1,
                        "{}: worldspawn distanceCull {:.0} map units -> zFar cap {:.0}",
                        name,
                        distance_cull,
                        crate::camera::far_distance_for_cull(distance_cull),
                    );
                } else {
                    rverbose!(
                        1,
                        "{}: no worldspawn distanceCull; using JKA default {:.0} -> zFar cap {:.0}",
                        name,
                        crate::camera::DEFAULT_DISTANCE_CULL,
                        crate::camera::far_distance_for_cull(crate::camera::DEFAULT_DISTANCE_CULL),
                    );
                }
                if let Some(stats) = map.map_file_stats {
                    rverbose!(
                        2,
                        "Source .map: {} entities, {} brushes parsed ({} worldspawn + {} func_group static), {} rendered faces, {} runtime/non-static entity brushes skipped, {} patches skipped, {} degenerate faces, {} invalid brushes skipped",
                        stats.entities,
                        stats.brushes,
                        stats.world_brushes,
                        stats.grouped_world_brushes,
                        stats.rendered_faces,
                        stats.skipped_entity_brushes,
                        stats.patches_skipped,
                        stats.degenerate_faces,
                        stats.skipped_brushes,
                    );
                    rverbose!(
                        2,
                        "Source .map runtime prep: {} utility faces dropped, {} spatial chunks, {} geometry groups -> {} WGPU draw batches, spatial batching={}; {} gameplay collision brushes; brush reconstruction {:.2} ms on {} map worker(s)",
                        stats.utility_faces_skipped,
                        stats.spatial_chunks,
                        stats.geometry_groups,
                        stats.draw_batches,
                        stats.spatial_batching,
                        stats.collision_brushes,
                        stats.reconstruction_ms,
                        stats.worker_count,
                    );
                }
                for warning in &map.warnings {
                    if map.map_file_stats.is_some() {
                        println!("Warning: {warning}");
                    } else {
                        rverbose!(1, "Material: {warning}");
                    }
                }
                prepared_laps.lap("editor + map logs");
                self.live_without_world = false;
                self.demo_without_world = false;
                if self.map_name != name {
                    self.promoted_oceans.clear();
                }
                self.map_name = name.clone();
                self.triangles = map.triangles;
                self.map_distance_cull = map
                    .distance_cull
                    .unwrap_or(crate::camera::DEFAULT_DISTANCE_CULL);
                self.map_authored_sun = map.sun;
                self.map_sun_detection_sent = false;
                self.map_authored_sky_light = map.authored_sky_light;
                // Do not apply gameplay map profiles to Studio workspaces or
                // speculative frontend scenery. Restore/apply after the new
                // authored sun is known, before the clock and first upload.
                if !frontend_background && self.render_studio.graphics_gameplay.is_none() && !headless() {
                    self.relighting_profile_map_loaded(&name, request_id);
                }
                // Sample the real clock AFTER assigning this map's authored sun
                // but BEFORE its first sky/lightmap configuration and upload.
                // Baked never follows the clock again during this map session.
                self.sync_relighting_system_clock(true, true);
                if !self.video.relight_match_system_time && self.video.sky_sun_custom {
                    self.apply_relighting_celestial_time(self.video.relight_time);
                }
                self.map_authored_oceans = map.authored_oceans.clone();
                self.map_water_bodies = Arc::clone(&map.water_bodies);
                let lake_wakes = self.lake_wakes_wanted();
                if let Some(session) = self.game_session.as_mut() { session.lake_wakes_enabled = lake_wakes; }
                // jaPRO sailing prediction: this map's markers, then (in
                // refresh_authored_oceans) the server's CS_SAILING_OCEANS state.
                jka_movement::sailing_load(&map.sailing_spawns);
                self.map_vortices = jka_movement::sailing_vortices(&map.sailing_spawns);
                self.tornado = super::tornado::Tornado::for_map(&map.sailing_spawns);
                self.local_vortices.clear();
                self.send_ocean_vortices();
                self.sailing_ocean_states = Default::default();
                self.sailing_weather_states = Default::default();
                self.refresh_authored_oceans();
                self.map_collision = map.collision.clone();
                self.map_mark_surfaces = map.mark_surfaces.clone();
                self.map_static_models = Arc::clone(&map.static_models);
                let stats = map.bsp_stats.as_ref();
                self.map_inline_model_bounds = stats.map_or_else(Default::default, |s| Arc::clone(&s.inline_model_bounds));
                self.map_inline_model_glass_faces = stats.map_or_else(Default::default, |s| Arc::clone(&s.inline_model_glass_faces));
                self.map_inline_model_midpoints = stats.map_or_else(Default::default, |s| Arc::clone(&s.inline_model_midpoints));
                self.map_visibility = map.visibility.clone();
                self.map_physics_collision = map.physics_collision.clone();
                self.physics_mesh_label = self
                    .latest_prepare_options
                    .client_physics
                    .then(|| name.clone());
                self.map_movement = map.movement.clone();
                self.steam_audio_acoustic_mesh = map.steam_audio_acoustic_mesh.clone();
                self.steam_audio_bake = map.steam_audio_bake.clone();
                self.steam_audio_bake_progress = None;
                self.steam_audio_bake_error = None;
                prepared_laps.lap("relighting/sun + map state copies");
                let acoustic_mesh = self.steam_audio_acoustic_mesh.clone();
                let bake = self.steam_audio_bake.clone();
                if let Some(session) = self.game_session.as_mut() {
                    if let Err(error) = session
                        .player_presenter
                        .set_physics_map_mesh(&self.map_physics_collision)
                    {
                        eprintln!("RAPIER MAP COLLISION ERROR: {error}");
                    }
                    session
                        .weapon_fx
                        .set_collision_world(self.map_collision.clone());
                    session
                        .weapon_fx
                        .set_mark_surfaces(self.map_mark_surfaces.clone());
                    session
                        .entity_presenter
                        .set_static_models(Arc::clone(&self.map_static_models));
                    session
                        .player_presenter
                        .set_collision_world(self.map_collision.clone());
                    session
                        .weapon_fx
                        .set_saber_impact_fx(self.video.saber_impact_fx);
                    session.weapon_fx.set_saber_marks(self.video.saber_marks);
                    if let Some(sound) = session.sound_presenter.as_mut() {
                        sound.set_steam_audio_map(acoustic_mesh, bake);
                        sound.set_prepared_eal_map(&name, map.echo_geometry.clone(), map.collision.as_ref());
                    }
                }
                prepared_laps.lap("session collision/physics/audio");
                self.third_person_camera.reset();
                self.solo_dynamic_models = Arc::new(Vec::new());
                if frontend_background {
                    self.preserve_game_state_on_next_map_upload = false;
                    self.local_server = None;
                    self.spawns = map.spawns.clone();
                    self.spawn_index = 0;
                    let stage = scene::menu_stage(&name);
                    if let Some(spawn) = self.spawns.first().copied() {
                        let mut position = spawn.position;
                        position[1] += FRONTEND_CAMERA_EYE_HEIGHT;
                        let mut yaw = spawn.yaw;
                        let mut pitch = (-2.0_f32).to_radians();
                        if let Some(stage) = stage {
                            // Authored staging replaces the spawn-point camera.
                            position = scene::render_position(stage.camera);
                            yaw = stage.camera_yaw.to_radians();
                            pitch = (-stage.camera_pitch).to_radians();
                        }
                        // Preserve the configured gameplay FOV in App::camera;
                        // render_snapshot gives this scene its own fixed FOV.
                        // Replacing the stored value here would overwrite the
                        // console/UI cg_fov getter and the archived setting.
                        self.camera =
                            Camera::new_with_fov(position, yaw, self.camera.cg_fov());
                        self.frontend_cinematic = Some(FrontendCinematic {
                            request_id,
                            stage,
                            scene_submitted: false,
                            scene_presented: None,
                            readiness_started: None,
                            reveal_logged: false,
                            position,
                            yaw,
                            pitch,
                            anim_started: Instant::now(),
                            world_ready_at: None,
                            model_visible_since: None,
                            pose_hold_ms: None,
                            pose_locked_at: None,
                            fade_started: None,
                        });
                    } else {
                        self.frontend_cinematic = None;
                    }
                    self.reset_input_after_world_upload();
                    self.console_status = format!("MAIN MENU BACKGROUND: {name}");
                    println!("Frontend cinematic: loaded {name} with no local player/session");
                    rverbose!(1, "[MENU SCENE] map={name} player={} static_placements={} fx_runners={}",
                        stage.is_none_or(|stage| stage.player),
                        map.static_models.placements.len(), map.fx_runners.len());
                } else if self.preserve_game_state_on_next_map_upload {
                    self.preserve_game_state_on_next_map_upload = false;
                    self.refresh_session_materials(request_id);
                } else if self.game_session.is_some() || self.net.is_some() {
                    // Demo/network sessions already own their authoritative state.
                    // Never create a second local authority while their map uploads.
                    // A live join's prefetched map can finish before the
                    // gamestate session exists; building a throwaway local
                    // server + CGame + collision for it only delays the join.
                    self.local_server = None;
                    self.spawns = map.spawns.clone();
                    self.spawn_index = 0;
                } else {
                    self.spawns = map.spawns.clone();
                    // Same pick JKA makes for a local client's first spawn; the
                    // spectator view and the first Join both use it.
                    self.spawn_index = crate::scene::select_spawn_index(
                        &self.spawns,
                        [0.0; 3],
                        true,
                        random_unit(),
                    )
                    .unwrap_or(0);
                    self.solo_initial_spawn_pending = true;
                    // A local server is a new client connection from the input
                    // layer's point of view. Do not inherit selection or
                    // one-shot button state from a previous game.
                    self.live_input = crate::net::LiveInput::default();
                    self.live_provisional = None;
                    if let Some(spawn) = self.spawns.get(self.spawn_index).copied() {
                        self.camera =
                            Camera::new_with_fov(spawn.position, spawn.yaw, self.camera.cg_fov());
                        let saber_movement =
                            self.load_local_saber_movement().unwrap_or_else(|error| {
                                eprintln!("{error}; using OpenJK default local saber metadata");
                                [
                                    jka_movement::SaberMovementInfo::equipped_default(),
                                    jka_movement::SaberMovementInfo::default(),
                                ]
                            });
                        match LocalServer::new(
                            &name,
                            map.movement.clone(),
                            map.collision.clone(),
                            spawn,
                            &self.solo_client_info,
                            saber_movement,
                            &map.fx_runners,
                            &map.world_effect_registrations,
                            &map.brush_entities,
                            map.worldspawn_music.as_deref(),
                            map.visibility
                                .as_ref()
                                .map(jka_assets::bsp::Visibility::area_locator),
                        ) {
                            Ok(mut server) => {
                                // JK2 local maps use the existing decoded JKA
                                // snapshot authority, not an emulated JK2 game
                                // DLL. Join if the movement assets loaded; if
                                // they did not, spectator is already a noclip
                                // free camera and still allows visual inspection.
                                if self.fs_roots.active_jk2.is_some() {
                                    if server.can_join() {
                                        match server.join(JoinMode::Player, spawn) {
                                            Ok(()) => {
                                                self.solo_initial_spawn_pending = false;
                                                if spawn.fallback {
                                                    if let Err(error) = server.set_noclip(true) {
                                                        self.push_console_line(format!("^3JK2_DEVMAP: noclip unavailable: {error}"));
                                                    }
                                                }
                                            }
                                            Err(error) => self.push_console_line(format!("^3JK2_DEVMAP: using free spectator camera: {error}")),
                                        }
                                    } else {
                                        self.push_console_line("^3JK2_DEVMAP: no compatible local movement assets; using free spectator camera (fly-through).".to_owned());
                                    }
                                    if spawn.fallback {
                                        self.push_console_line("^3JK2_DEVMAP: no deathmatch spawn; using world-center fallback with noclip/freefly.".to_owned());
                                    }
                                }
                                server.set_char_color(self.network.char_color);
                                server.set_mouse_input_settings(self.mouse_input);
                                if let Err(error) =
                                    server.set_command_rate(self.network.command_rate)
                                {
                                    self.console_status = format!("COMMAND RATE ERROR: {error}");
                                }
                                server.camera(&mut self.camera);
                                let prepared = self.take_local_cgame_prep(request_id);
                                match self.build_local_game_session(&server, prepared) {
                                    Ok(mut session) => {
                                        if let Some(snapshot) = server.take_snapshot(true) {
                                            session.snapshots = 1;
                                            session.live_snapshots.push_back(snapshot);
                                        }
                                        devprintln!(
                                            1,
                                            "LOCAL SERVER: shim ready for {} (decoded snapshot/CGame boundary)",
                                            server.map_name()
                                        );
                                        self.local_server = Some(server);
                                        self.game_session = Some(session);
                                    }
                                    Err(error) => {
                                        self.local_server = None;
                                        self.game_session = None;
                                        eprintln!("Local CGame setup: {error}");
                                        self.console_status = format!("LOCAL CGAME ERROR: {error}");
                                    }
                                }
                            }
                            Err(error) => {
                                self.local_server = None;
                                eprintln!("Local server setup: {error}");
                            }
                        }
                        self.apply_pending_screenshot_jump(&name);
                        self.reset_input_after_world_upload();
                    }
                }
                self.local_cgame_prep = None;
                prepared_laps.lap("frontend/local game setup");
                if self.pending_frontend_map_launch {
                    self.pending_frontend_map_launch = false;
                    self.frontend_background_request_id = None;
                    self.frontend_cinematic = None;
                    self.front_end = false;
                    self.frontend_page = FrontendPage::Main;
                    self.menu_selected = 0;
                    self.set_overlay(OverlayMode::None);
                    self.sync_render_fps_cap();
                }
                if self.source_map_edit_on_load {
                    self.source_map_edit_on_load = false;
                    if self.map_editor.is_some() {
                        self.set_overlay(OverlayMode::MapEdit);
                    }
                }
                self.apply_distance_cull();
                self.console_status = format!("UPLOADING {name} TO RENDER THREAD...");
                if let Some(loading) = &mut self.loading {
                    if loading.request_id == request_id {
                        loading.begin_upload();
                    }
                }
                self.publish_ui();
                // A deferred enable (grass/ocean staged while this map lacked the
                // data) was never sent to the renderer; deliver the current
                // choice before the upload so the new world is built with it.
                self.sync_world_flares();
                self.render_command(RenderCommand::SetGrassEnabled(self.video.grass));
                // Apply cg_waterwake gate on every map load / renderer restart,
                // including archived settings loaded before session creation.
                self.normalize_ocean_settings();
                self.render_command(RenderCommand::SetOceanSettings(self.effective_ocean_settings()));
                // The upload builds the reef only when these settings enable it.
                self.applied_reef = self.video.ocean_settings.reef.enabled();
                self.river_editor.clear();
                self.render_command(RenderCommand::SetOceanEnabled(self.video.ocean));
                // The server's weather is already queued; waiting for the first
                // presented frame would recompile the new world for it.
                self.process_server_world_effects();
                // Apply the configured effects before upload so the world is
                // compiled for their scene format on its first upload.
                self.sync_post_effects();
                prepared_laps.lap("UI publish + render settings");
                let studio_world = None;
                self.pending_world_upload_compression = Some((request_id, self.video.texture_compression));
                self.render_command(RenderCommand::LoadMap {
                    request_id,
                    started,
                    name,
                    map,
                    studio_world,
                });
                prepared_laps.lap("LoadMap send");
                if !prepared_laps.laps.is_empty() {
                    rverbose!(2, "[MAP PREPARED HANDLER] request->handler {:.1} ms | main thread {:.1} ms before LoadMap | {}",
                        prepared_received_ms, prepared_laps.total_ms(), prepared_laps.summary(2.0));
                }
                self.publish_snapshot();
            }
            UserEvent::PhysicsMeshReady { label, result } => {
                self.finish_physics_mesh(label, result);
            }
            UserEvent::MapFailed {
                request_id,
                started,
                name,
                error,
            } => {
                if self.render_studio.bsp_world.as_ref().is_some_and(|world|world.id==request_id) {
                    self.studio_bsp_ready(request_id,Some(error));
                    return;
                }
                if request_id & super::render_studio_demo::STUDIO_REQUEST_BIT != 0 {
                    self.on_studio_map_failed(request_id,error);
                    return;
                }
                if request_id != self.latest_request_id {
                    return;
                }
                if self.map_edit_preview_request_id == Some(request_id) {
                    self.map_edit_preview_request_id = None;
                    self.map_edit_preview_pending_collision = None;
                    let needs_newest = self.map_edit_preview_dirty;
                    self.map_edit_preview_dirty = false;
                    let message = format!("Textured brush preview failed: {error}");
                    eprintln!("Map editor preview {name}: {error}");
                    if let Some(editor) = self.map_editor.as_mut() {
                        editor.status = message.clone();
                    }
                    self.console_status = message;
                    // If another drag/external save landed while this failed
                    // document was being built, do not lose it. The existing
                    // preview coalescer should immediately chase the newest
                    // working source just as it does after a successful upload.
                    if needs_newest {
                        self.queue_map_edit_preview();
                    }
                    self.egui_repaint_requested = true;
                    return;
                }
                if self.pending_world_upload_compression.is_some_and(|(id, _)| id == request_id) {
                    self.pending_world_upload_compression = None;
                }
                let failed_apply = self.video_apply_map_request == Some(request_id);
                if failed_apply { self.video_apply_map_request = None; }
                self.pending_frontend_map_launch = false;
                self.preserve_game_state_on_next_map_upload = false;
                self.renderer_restart_started = None;
                self.renderer_restart_loading = false;
                if self.pending_video_confirmation.is_none() && self.video_confirmation.is_none() {
                    self.resume_client_after_video_restart();
                }
                eprintln!(
                    "Map load failed for {name} after {:.1} ms: {error}",
                    started.elapsed().as_secs_f64() * 1000.0
                );
                self.loading = None;
                // It was started for a world that will not arrive.
                if let Some(session) = self.game_session.as_mut() { session.gameplay_media_load = None; }

                if self.front_end && self.frontend_background_request_id == Some(request_id) {
                    self.shader_cache_map_failed(request_id);
                    self.frontend_background_request_id = None;
                    self.frontend_cinematic = None;
                    self.console_status = format!("MAIN MENU - 3D BACKGROUND UNAVAILABLE: {error}");
                    self.push_console_line(format!(
                        "^3Frontend background {name} could not be loaded; keeping the menu usable without it."
                    ));
                    if failed_apply && self.pending_video_confirmation.is_some() {
                        self.revert_video_settings("FAILED");
                    } else { self.publish_ui(); }
                    return;
                }

                let live_map = self
                    .game_session
                    .as_ref()
                    .filter(|session| session.live && !session.local)
                    .and_then(|session| session.map_name.clone());
                if let Some(map_name) = live_map {
                    if self.network.allow_missing_map {
                        self.prime_live_session_without_world(&map_name, &error);
                    } else {
                        self.console_status = format!("MAP LOAD FAILED: {error}");
                        self.push_console_line(format!("^1{}", self.console_status));
                        self.push_console_line(
                            "^3Live session closed cleanly; set cl_allowMissingMap 1 to continue without the BSP."
                                .to_owned(),
                        );
                        self.disconnect_to_main_menu();
                    }
                    return;
                }

                self.game_session = None;
                self.console_status = format!("MAP LOAD FAILED: {error}");
                self.push_console_line(format!("^1{}", self.console_status));
                if self.shader_remap_upload {
                    // Runtime R_RemapShader rebuilds are presentation-only
                    // world swaps. Do not replay real map-load lifecycle work
                    // (demo clocks, join timing, video confirmation, physics,
                    // or map-loaded console noise) after their first frame.
                    self.loading = None;
                    self.shader_remap_upload = false;
                    self.publish_ui();
                    if self.shader_remap_dirty {
                        if let Err(error) = self.rebuild_shader_remapped_world() {
                            self.push_console_line(format!("^1shader remap: {error}"));
                        }
                    }
                    return;
                }
                if self.video_confirmation.is_some() || self.pending_video_confirmation.is_some() {
                    self.revert_video_settings("FAILED");
                    return;
                }
                self.publish_ui();
            }
            UserEvent::WorldFirstPresentedAfterBackground { request_id, name } => {
                if request_id == self.latest_request_id {
                    self.begin_pending_video_confirmation();
                    self.publish_ui();
                    if let Some(timing) = self.live_join_timing.as_mut() {
                        let elapsed = timing.elapsed_ms();
                        timing.first_world_frame_ms = Some(elapsed);
                        rverbose!(1, "[JOIN] connect -> first world frame after Alt+Tab {elapsed:.1} ms ({name})");
                    }
                }
            }
            UserEvent::WorldUploaded {
                presented,
                rc_hit_table_needs_upload,
                request_id,
                name,
                triangles,
                batches,
                upload_ms,
                upload_timings,
                first_frame_ms,
                timings,
                bsp_stats,
            } => {
                if request_id != self.latest_request_id {
                    return;
                }
                self.rc_hit_table_needs_upload = rc_hit_table_needs_upload;
                // The renderer is the authority on what the resident world holds.
                if let Some(built) = upload_timings.built {
                    self.applied_ocean = built.ocean && self.latest_prepare_options.ocean;
                    self.ocean_build = Default::default();
                    self.applied_reef = built.reef;
                    self.applied_bsp_model_lod = built.bsp_model_lod;
                }
                if self.shader_remap_upload {
                    // A resident material-stage update is not a new world. In
                    // particular do not print [MAP LOAD]/LOADED, restart demo
                    // clocks, re-enter map physics, reconfigure UI, or publish
                    // zero-filled BSP upload counters. The remap render command
                    // remains synchronized to the next successful frame.
                    if upload_timings.remap_full_fallback {
                        // Rare material changes that introduce world geometry
                        // still rebuild. The flag must be visible rather than
                        // falsely claiming the resident path succeeded.
                        self.coastal_debug_sent = None;
                        self.river_debug_sent = None;
                        self.shore_source_sent = None;
                        self.promoted_oceans = upload_timings.promoted_oceans.clone();
                        rverbose!(1,
                            "[SHADER REMAP] full compatibility reconstruction {:.2} ms; first visible frame {:.2} ms",
                            upload_ms, first_frame_ms,
                        );
                    } else {
                        rverbose!(1,
                            "[SHADER REMAP] resident update {:.2} ms; first visible frame {:.2} ms; no BSP upload",
                            upload_ms, first_frame_ms,
                        );
                    }
                    self.shader_remap_upload = false;
                    self.publish_ui();
                    if self.shader_remap_dirty {
                        if let Err(error) = self.rebuild_shader_remapped_world() {
                            self.push_console_line(format!("^1shader remap: {error}"));
                        }
                    }
                    return;
                }
                // The GPU world is resident. Remote live maps may complete
                // in the background; restart maps still require presentation.
                if let Some((id, compression)) = self.pending_world_upload_compression {
                    if id == request_id {
                        self.applied_texture_compression = compression;
                        self.pending_world_upload_compression = None;
                    }
                }
                if self.video_apply_map_request == Some(request_id) {
                    self.video_apply_map_request = None;
                }
                if presented { self.renderer_restart_loading = false; }
                // The renderer clears map-relative debug geometry on every
                // upload, including reloads whose promoted descriptors match.
                self.coastal_debug_sent = None;
                self.river_debug_sent = None;
                self.shore_source_sent = None;
                if self.promoted_oceans != upload_timings.promoted_oceans {
                    self.promoted_oceans = upload_timings.promoted_oceans.clone();
                }
                if self.map_edit_preview_request_id == Some(request_id) {
                    if let Some(collision) = self.map_edit_preview_pending_collision.take() {
                        self.map_collision = Some(collision.clone());
                        if let Some(server) = self.local_server.as_mut() {
                            // This swaps only the immutable movement world. Player
                            // position, command time, saber state and server clock
                            // stay exactly where they were.
                            server.replace_collision_world(collision);
                        }
                        if let Some(session) = self.game_session.as_mut() {
                            // Keep presentation traces (saber marks/FX and player
                            // ground traces) on the same collision revision as both
                            // the renderer and the local movement server.
                            session
                                .weapon_fx
                                .set_collision_world(self.map_collision.clone());
                            session
                                .player_presenter
                                .set_collision_world(self.map_collision.clone());
                        }
                    }
                    self.map_edit_preview_request_id = None;
                    let needs_newest = self.map_edit_preview_dirty;
                    self.map_edit_preview_dirty = false;
                    if needs_newest {
                        // The cursor advanced while this world was building. It
                        // is safe to show this intermediate textured state, then
                        // immediately chase the newest snapped brush position.
                        self.queue_map_edit_preview();
                    } else if let Some(editor) = self.map_editor.as_mut() {
                        editor.mark_preview_synced();
                    }
                    self.egui_repaint_requested = true;
                    self.publish_snapshot();
                    self.publish_ui();
                    return;
                }
                let frontend_background_first_frame =
                    self.frontend_background_request_id == Some(request_id);
                if frontend_background_first_frame {
                    crate::startup_timeline::mark(crate::startup_timeline::Milestone::FirstMapPresent);
                    crate::startup_timeline::report("first_map");
                    self.frontend_background_request_id = None;
                    if let Some(cinematic) = self.frontend_cinematic.as_mut() {
                        // The BSP has presented, but the requested Ghoul2 model
                        // can still be an async fallback. Readiness is checked
                        // after the real player presenter submits its geometry.
                        cinematic.world_ready_at = Some(Instant::now());
                    }
                    self.egui_repaint_requested = true;
                }
                let join_first_world = presented && self.live_join_timing.is_some()
                    && (self
                        .live_join_timing
                        .as_ref()
                        .and_then(|timing| timing.prefetched_map.as_deref())
                        .is_some_and(|map| {
                            Self::normalized_bsp_name(map) == Self::normalized_bsp_name(&name)
                        })
                        || self.game_session.as_ref().is_some_and(|session| {
                            session.live
                                && session.map_name.as_deref().is_some_and(|map| {
                                    Self::normalized_bsp_name(map)
                                        == Self::normalized_bsp_name(&name)
                                })
                        }));
                if join_first_world {
                    // A speculative first render does not prove server admission.
                    // The handshake overlay remains until the active snapshot.
                    self.egui_repaint_requested = true;
                    let elapsed = self
                        .live_join_timing
                        .as_ref()
                        .map(LiveJoinTiming::elapsed_ms)
                        .unwrap_or(0.0);
                    if let Some(timing) = self.live_join_timing.as_mut() {
                        timing.first_world_frame_ms = Some(elapsed);
                    }
                    rverbose!(
                        1,
                        "[JOIN] connect -> world ready behind the loading screen {elapsed:.1} ms ({name})"
                    );
                    if crate::logging::renderer_verbose_enabled(1) {
                        self.push_console_line(format!(
                            "^5[JOIN]^7 connect -> world ready behind the loading screen {elapsed:.1} ms"
                        ));
                    }
                }
                if let Some(restart_started) = self.renderer_restart_started.take() {
                    let total_ms = restart_started.elapsed().as_secs_f64() * 1000.0;
                    rverbose!(
                        1,
                        "[VID_RESTART] backend/display restart to first world frame {:.1} ms",
                        total_ms
                    );
                    if crate::logging::renderer_verbose_enabled(1) {
                        self.push_console_line(format!(
                            "^5[VID_RESTART]^7 total {:.1} ms to first world frame",
                            total_ms
                        ));
                    }
                }
                if crate::logging::renderer_verbose_enabled(1) {
                    self.push_console_line(format!(
                        "^5[MAP LOAD]^7 {name} {:.1} ms {} | prep {:.1} | bsp {:.1} | collision {:.1} | shaders {:.1} | textures decode {:.1} | geometry {:.1} | renderer setup {:.1} | workers {}",
                        first_frame_ms,
                        if presented { "world-ready" } else { "background-ready" },
                        timings.prepare_wall_ms,
                        timings.bsp_parse_ms,
                        timings.collision_ms,
                        timings.shader_parse_wall_ms,
                        timings.texture_decode_ms,
                        timings.geometry_ms,
                        upload_ms,
                        timings.worker_count,
                    ));
                }
                // These spans come from different threads and can overlap.
                // This residual includes handshake/event-loop/snapshot scheduling,
                // not just GPU queue or swapchain presentation waits.
                let first_frame_unattributed_ms =
                    (first_frame_ms - timings.prepare_wall_ms - upload_ms).max(0.0);
                if presented && crate::logging::renderer_verbose_enabled(2) {
                    self.push_console_line(format!(
                        "^6[MAP FIRST FRAME]^7 prep wall {:.1} ms | renderer setup {:.1} ms | unaccounted/overlap {:.1} ms (includes connection/UI, NOT GPU wait)",
                        timings.prepare_wall_ms,
                        upload_ms,
                        first_frame_unattributed_ms,
                    ));
                }
                if crate::logging::renderer_verbose_enabled(2) {
                    self.push_console_line(format!(
                        "^6[MAP PREP DETAIL]^7 grass wall {:.1} ms | grass worker CPU {:.1} ms | surface sprites wall {:.1} ms (worker CPU {:.1}) | ocean mesh {:.1} ms | acoustics {:.1} ms | PVS plans {:.1} ms",
                        timings.grass_ms,
                        timings.grass_cpu_ms,
                        timings.surface_sprites_ms,
                        timings.surface_sprites_cpu_ms,
                        timings.ocean_ms,
                        timings.steam_audio_ms,
                        timings.portal_plans_ms,
                    ));
                }
                if crate::logging::renderer_verbose_enabled(2) {
                    self.push_console_line(format!(
                        "^6[MAP PREP STAGES]^7 asset index {:.1} | bsp read {:.1} | movement {:.1} | shader read {:.1} | shader parse wall {:.1} (cpu {:.1}) | lightmaps {:.1} | materials {:.1} | geometry {:.1} | tex preload wall {:.1} (read {:.1}, decode {:.1}, mip {:.1}, {} image(s)) | portal plans {:.1} | generated normals {:.1} ms ({} map(s))",
                        timings.asset_index_ms,
                        timings.bsp_read_ms,
                        timings.movement_ms,
                        timings.shader_read_ms,
                        timings.shader_parse_wall_ms,
                        timings.shader_parse_cpu_ms,
                        timings.lightmap_ms,
                        timings.material_ms,
                        timings.geometry_ms,
                        timings.texture_preload_wall_ms,
                        timings.texture_read_ms,
                        timings.texture_decode_ms,
                        timings.texture_mip_ms,
                        timings.texture_images,
                        timings.portal_plans_ms,
                        timings.generated_normal_ms,
                        timings.generated_normals,
                    ));
                }
                if crate::logging::renderer_verbose_enabled(3) {
                    self.push_console_line(format!(
                        "^6[MAP PREP TIMELINE]^7 loader thread, in order: {}",
                        scene::PREP_PHASES
                            .iter()
                            .zip(timings.phase_ms)
                            .map(|(label, ms)| format!("{label} {ms:.1}"))
                            .collect::<Vec<_>>()
                            .join(" | "),
                    ));
                }
                let detail = timings.geometry_detail_ms;
                if crate::logging::renderer_verbose_enabled(3) {
                    self.push_console_line(format!(
                        "^6[MAP PREP GEOMETRY]^7 dlight surfaces {:.1} | surface walk {:.1} wall (PVS signatures {:.1} CPU summed over threads) | piece pack {:.1} (ordering {:.1} summed over groups) | archive handles opened {} in {:.1} ms (summed over threads)",
                        detail[0],
                        detail[1],
                        detail[2],
                        detail[3],
                        detail[4],
                        timings.archive_opens,
                        timings.archive_open_ms,
                    ));
                }
                if crate::logging::renderer_verbose_enabled(2) {
                    self.push_console_line(format!(
                        "^6[MAP TEXTURE DECODE]^7 tga {} image(s) {:.1} ms | jpg {} image(s) {:.1} ms | png {} image(s) {:.1} ms (CPU summed over workers)",
                        timings.texture_format_images[0],
                        timings.texture_format_decode_ms[0],
                        timings.texture_format_images[1],
                        timings.texture_format_decode_ms[1],
                        timings.texture_format_images[2],
                        timings.texture_format_decode_ms[2],
                    ));
                }
                if crate::logging::renderer_verbose_enabled(2) {
                    self.push_console_line(format!(
                        "^6[OCEAN]^7 promoted water surfaces {}",
                        upload_timings.ocean_water_batches,
                    ));
                }
                if crate::logging::renderer_verbose_enabled(2) || self.vote_map_preload_mode == 3 {
                    self.push_console_line(format!(
                        "^6[MAP CPU/GPU SPLIT]^7 vertex CPU {:.1} / wgpu calls {:.1} ms | material classify {:.1} | BC colour worker {:.1} (wait {:.1}) | BC lightmap worker {:.1} (wait {:.1}) | texture wgpu calls {:.1} | lightmap wgpu calls {:.1} ms; calls include driver CPU time, NOT GPU execution",
                        upload_timings.vertex_cpu_ms,
                        upload_timings.vertex_gpu_calls_ms,
                        upload_timings.texture_classify_ms,
                        upload_timings.texture_encode_cpu_ms,
                        upload_timings.texture_encode_wait_ms,
                        upload_timings.lightmap_encode_cpu_ms,
                        upload_timings.lightmap_encode_wait_ms,
                        upload_timings.texture_gpu_calls_ms,
                        upload_timings.lightmap_gpu_calls_ms,
                    ));
                }
                if crate::logging::renderer_verbose_enabled(2) {
                    let texture_cpu_other_ms = (upload_timings.texture_upload_ms
                        - upload_timings.skybox_average_ms
                        - upload_timings.texture_encode_wait_ms
                        - upload_timings.texture_gpu_calls_ms).max(0.0);
                    self.push_console_line(format!(
                        "^6[MAP SKYBOX AVERAGE]^7 CPU {:.1} ms | {} primary-sky face slot(s), {} unique image(s) | texture other CPU {:.1} ms",
                        upload_timings.skybox_average_ms,
                        upload_timings.skybox_face_references,
                        upload_timings.skybox_unique_images,
                        texture_cpu_other_ms,
                    ));
                }
                let upload_accounted_ms = upload_timings.vertex_buffer_ms
                    + upload_timings.texture_classify_ms
                    + upload_timings.texture_upload_ms
                    + upload_timings.lightmap_upload_ms
                    + upload_timings.reflection_probe_upload_ms
                    + upload_timings.batch_bind_groups_ms
                    + upload_timings.cull_resources_ms
                    + upload_timings.lighting_resources_ms
                    + upload_timings.pipeline_create_ms
                    + upload_timings.visibility_tables_ms
                    + upload_timings.grass_upload_ms
                    + upload_timings.finalize_ms
                    + upload_timings.pre_build_ms
                    + upload_timings.snow_shell_ms
                    + upload_timings.prelude_ms
                    + upload_timings.post_bind_groups_ms
                    + upload_timings.post_misc_ms
                    + upload_timings.frame_plan_ms
                    + upload_timings.variant_ms;
                let upload_other_ms = (upload_ms - upload_accounted_ms).max(0.0);
                if crate::logging::renderer_verbose_enabled(2) || self.vote_map_preload_mode == 3 {
                    self.push_console_line(format!(
                        "^6[MAP RENDER-UPLOAD 2]^7 load_map pre-build {:.1} | snow shell {:.1} | CPU copies (inspector/AO) {:.1} | cull+froxel bind groups {:.1} | videos/lights/AO request/weather/fog {:.1} | planar+frame plan {:.1} | pipeline variant {:.1}",
                        upload_timings.pre_build_ms,
                        upload_timings.snow_shell_ms,
                        upload_timings.prelude_ms,
                        upload_timings.post_bind_groups_ms,
                        upload_timings.post_misc_ms,
                        upload_timings.frame_plan_ms,
                        upload_timings.variant_ms,
                    ));
                }
                if crate::logging::renderer_verbose_enabled(2) || self.vote_map_preload_mode == 3 {
                    self.push_console_line(format!(
                        "^6[MAP RENDER-UPLOAD]^7 vertex {:.1} | textures {:.1} | lightmaps {:.1} | probes {:.1} | batches {:.1} | cull {:.1} | lighting {:.1} | pipelines {:.1} | visibility {:.1} | grass {:.1} | finalize {:.1} | other {:.1}",
                        upload_timings.vertex_buffer_ms,
                        upload_timings.texture_upload_ms,
                        upload_timings.lightmap_upload_ms,
                        upload_timings.reflection_probe_upload_ms,
                        upload_timings.batch_bind_groups_ms,
                        upload_timings.cull_resources_ms,
                        upload_timings.lighting_resources_ms,
                        upload_timings.pipeline_create_ms,
                        upload_timings.visibility_tables_ms,
                        upload_timings.grass_upload_ms,
                        upload_timings.finalize_ms,
                        upload_other_ms,
                    ));
                }
                if (crate::logging::renderer_verbose_enabled(2) || self.vote_map_preload_mode == 3)
                    && !upload_timings.segments.laps.is_empty()
                {
                    // Gap-free laps through the blocking render-thread upload.
                    // The remainder is render-thread work outside load_map
                    // (studio cache eviction, dropping the previous world).
                    let segments = &upload_timings.segments;
                    self.push_console_line(format!(
                        "^6[MAP UPLOAD SEGMENTS]^7 {:.1} ms in {} laps, {:.1} outside load_map | {}",
                        segments.total_ms(),
                        segments.laps.len(),
                        (upload_ms - segments.total_ms()).max(0.0),
                        segments.summary(5.0),
                    ));
                }
                if let (Some(stats), Some(sound)) = (
                    bsp_stats.as_ref(),
                    self.game_session
                        .as_mut()
                        .and_then(|playback| playback.sound_presenter.as_mut()),
                ) {
                    sound.set_inline_model_midpoints(Arc::clone(&stats.inline_model_midpoints));
                }
                if let (Some(stats), Some(playback)) =
                    (bsp_stats.as_ref(), self.game_session.as_mut())
                {
                    playback
                        .weapon_fx
                        .set_inline_model_bounds(Arc::clone(&stats.inline_model_bounds));
                    playback.weapon_fx.set_inline_model_glass_faces(Arc::clone(&stats.inline_model_glass_faces));
                }
                if let Some(stats) = bsp_stats {
                    if crate::logging::renderer_verbose_enabled(2) {
                        self.push_console_line(format!(
                            "^5[MAP STATS]^7 brushes {} | brushsides {} | clipping planes {} | surfaces {} | bsp verts {} | bsp indices {} | render tris {} | batches {} | nodes {} | leaves {} | clusters {}",
                            stats.brushes, stats.brush_sides, stats.planes, stats.surfaces,
                            stats.vertices, stats.indices, triangles, batches, stats.collision_nodes,
                            stats.collision_leaves, stats.pvs_clusters,
                        ));
                    }
                }
                // The loading screen still covers this frame. `MapVisible`
                // reports the load once the player sees the map, unless nobody
                // is watching (Alt+Tab) or nothing covers it (Studio, menu).
                if !presented { self.map_visible_timing = None; }
                if let Some(timing) = self.map_visible_timing.as_mut() {
                    timing.world_ready_ms = Some(timing.started.elapsed().as_secs_f64() * 1000.0);
                } else {
                    self.console_status = format!("{} {name}: {:.3} seconds{}",
                        if upload_timings.studio_world_reused { "RESTORED" } else { "LOADED" },
                        first_frame_ms / 1000.0,
                        if presented { "" } else { " (in the background)" });
                    self.push_console_line(format!("^2{}", self.console_status));
                }
                let completed_loading = self.loading.take();
                // Runtime shader-remap uploads go straight to the render thread
                // and therefore finish here (there is no MapPrepared event).
                self.shader_remap_upload = false;
                // Physics may have been enabled while this map was loading.
                self.ensure_map_physics_mesh();
                // Collision render mesh is genuinely lazy: only a map whose
                // cvar is already ON schedules any extra preparation here.
                if crate::renderer::collision_world_only() {
                    self.ensure_collision_world_mesh();
                }

                if self.game_session.as_ref().is_some_and(|session| {
                    session.live
                        && session.map_name.as_deref().is_some_and(|map| {
                            Self::normalized_bsp_name(map) == Self::normalized_bsp_name(&name)
                        })
                }) && self.front_end
                {
                    self.pending_frontend_map_launch = false;
                    self.front_end = false;
                    self.frontend_page = FrontendPage::Main;
                    self.menu_selected = 0;
                    self.sync_render_fps_cap();
                }

                // OpenJK deliberately avoids advancing a demo across level-load
                // latency. Our equivalent boundary is WorldUploaded: the render
                // thread has produced the first real world frame, so initialize
                // the demo clock from the first snapshot now.
                // A demo loaded behind Alt+Tab starts too, like any other map.
                // Keep the native levelshot and original map rows while the
                // gameplay media barrier runs. World upload is already done.
                self.loading = completed_loading.map(|mut loading| {
                    loading.begin_upload();
                    loading.world_uploaded = true;
                    loading
                });
                self.start_demo_after_map_load(&name);
                if self.game_session.as_ref().is_none_or(|session| session.gameplay_media_load.is_none()) {
                    self.loading = None;
                }
                if self.studio_demo_scene_active() {
                    self.render_command(RenderCommand::SetAssetPreviewMode(false));
                }

                // Restart maps still require a visible frame before restoring
                // gameplay/audio and beginning the keep/revert confirmation.
                if presented { self.resume_client_after_video_restart(); }
                // Start the keep/revert clock only after a real world frame has
                // been rendered. This gives the user the full timeout to inspect
                // the new mode instead of spending it on adapter/device/pipeline
                // creation and map upload.
                if presented { self.begin_pending_video_confirmation(); }
                self.publish_ui();

                // A shader remap can arrive before the pristine world exists or
                // while a prior remap upload is in flight. Collapse all such
                // changes into one fresh cold-path rebuild now that the renderer
                // has completed the current upload.
                if self.shader_remap_dirty {
                    if let Err(error) = self.rebuild_shader_remapped_world() {
                        self.push_console_line(format!("^1shader remap: {error}"));
                    }
                }
            }
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let companion_matches = self
            .companion
            .as_ref()
            .is_some_and(|companion| companion.window.id() == window_id);
        if companion_matches {
            self.handle_companion_window_event(window_id, event);
            return;
        }
        let window_matches = match self.window.as_ref() {
            Some(window) => window.id() == window_id,
            None => false,
        };
        if !window_matches {
            return;
        }
        let _activity = crate::thread_activity::activity(
            crate::thread_activity::ThreadSlot::Main,
            crate::thread_activity::Task::Input,
        );

        // chatQRD without a time covers the stretch with no input at all.
        match &event {
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. } => {
                self.chat_llm.note_input(Instant::now());
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.chat_llm.note_input(Instant::now());
                self.chat_hover_moved((position.x, position.y));
            }
            _ => {}
        }

        if self.route_display_transition_input(&event) {
            return;
        }

        // An open dialog outranks every page, menu and game bind.
        if self.native_dialog_event(&event) {
            return;
        }

        if self.studio_navigation_window_event(&event) { return; }
        if self.scoreboard_cursor_window_event(&event) { return; }
        // The classic console's translation popup is egui drawn over native
        // WGPU. Route its mouse and Escape events before console selection or
        // gameplay binds consume them.
        if self.route_console_chat_menu_event(&event) { return; }

        // The native Shader Remaps page takes pointer input and, while one of
        // its text fields is focused, *every* key (Escape just unfocuses), so
        // a shader path containing a key bound to /dev or the console cannot
        // close the page. Unused keys fall through: Escape and Dev mean Back.
        if self.native_shader_remap_event(&event) {
            return;
        }

        // Pinned search is a modal text-input owner. Process navigation here,
        // before global binds, and send every other keystroke to egui. While
        // it is pinned the original emote key can be released safely.
        if self.overlay == OverlayMode::EmoteRadial {
            if let WindowEvent::KeyboardInput { event: key, .. } = &event {
                if let PhysicalKey::Code(code) = key.physical_key {
                    if key.state == ElementState::Pressed && code == KeyCode::Tab {
                        if !key.repeat { self.toggle_emote_radial_search(); }
                        return;
                    }
                    if self.emote_radial_search.pinned {
                        if self.key_bound_to_emote(code) && key.state == ElementState::Released {
                            self.keys.remove(&code);
                            self.execute_binding_release_from(
                                keybinds::bind_key_for_code(code), BindKey::Keyboard(code));
                        }
                        if key.state == ElementState::Pressed {
                            match code {
                                KeyCode::Escape if !key.repeat => { self.close_emote_radial(); return; }
                                KeyCode::Enter | KeyCode::NumpadEnter if !key.repeat => {
                                    self.activate_emote_radial_search_selection(); return;
                                }
                                KeyCode::ArrowUp => { self.emote_radial_search_move(-1); return; }
                                KeyCode::ArrowDown => { self.emote_radial_search_move(1); return; }
                                _ => {}
                            }
                        }
                        let _ = self.route_egui_window_event(&event);
                        return;
                    }
                } else if self.emote_radial_search.pinned {
                    let _ = self.route_egui_window_event(&event);
                    return;
                }
            }
        }

        // Alt+Enter is an application-level display shortcut. Handle it before
        // egui, chat, console, or any game overlay gets a chance to consume the
        // key event. Trigger once per physical press, not on OS key repeat.
        if let WindowEvent::KeyboardInput { event, .. } = &event {
            if event.state == ElementState::Pressed
                && !event.repeat
                && self.modifiers.alt_key()
                && matches!(
                    event.physical_key,
                    PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter)
                )
            {
                self.toggle_borderless_exclusive();
                return;
            }
        }

        // Keep Alt+Enter strictly one-shot: OS repeat must not fall through
        // to a normal Enter bind while Alt is held.
        if let WindowEvent::KeyboardInput { event, .. } = &event {
            if event.state == ElementState::Pressed && event.repeat
                && self.modifiers.alt_key()
                && matches!(event.physical_key, PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter))
            {
                return;
            }
        }

        // Both inspection pages are dismissible with the Dev bind. Handle
        // keyboard and mouse bindings ahead of egui, which otherwise consumes
        // them on these fullscreen/popup pages. A press only dismisses; it
        // must not also open the wheel or invoke a tool.
        if matches!(self.overlay, OverlayMode::Trace | OverlayMode::EntityGraph | OverlayMode::ShaderRemap) {
            let dismiss = match &event {
                WindowEvent::KeyboardInput { event: key, .. } => {
                    key.state == ElementState::Pressed
                        && !key.repeat
                        && match key.physical_key {
                            PhysicalKey::Code(code) => self.key_bound_to_dev(code),
                            _ => false,
                        }
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    *state == ElementState::Pressed && self.mouse_button_bound_to_dev(*button)
                }
                _ => false,
            };
            if dismiss {
                self.toggle_dev_radial(); // Context-sensitive Back; no wheel opens.
                return;
            }
        }

        // In pinned search the OS cursor and egui own clicks; only release
        // a held emote mouse bind silently (do NOT close the pinned browser).
        if self.overlay == OverlayMode::EmoteRadial && self.emote_radial_search.pinned {
            if let WindowEvent::MouseInput { state: ElementState::Released, button, .. } = &event {
                if self.mouse_button_bound_to_emote(*button) {
                    self.release_radial_mouse_binding(*button);
                }
            }
            if matches!(&event, WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }) {
                let _ = self.route_egui_window_event(&event);
                return;
            }
        }

        // Both wheels own their mouse input before egui/gameplay. A category
        // click stays in the same captured overlay; only a command click commits.
        if self.overlay == OverlayMode::EmoteRadial && !self.emote_radial_search.pinned {
            if let WindowEvent::MouseInput { state, button, .. } = &event {
                if *state == ElementState::Released && self.mouse_button_bound_to_emote(*button) {
                    self.release_radial_mouse_binding(*button);
                    self.close_emote_radial();
                } else if *state == ElementState::Pressed && *button == MouseButton::Left
                    && !self.mouse_button_bound_to_emote(*button)
                {
                    self.activate_emote_radial_selection();
                } else if *state == ElementState::Pressed && *button == MouseButton::Right {
                    self.emote_radial_back();
                }
                return;
            }
        }

        // The Force wheel picks on release of its bind. Left click picks too, so
        // a wheel opened from the console can still commit; right click cancels.
        if self.overlay == OverlayMode::ForceRadial {
            if let WindowEvent::MouseInput { state, button, .. } = &event {
                let bound = self.mouse_button_bound_to_force_wheel(*button);
                match state {
                    ElementState::Released if bound => {
                        self.release_radial_mouse_binding(*button);
                        self.commit_force_radial();
                    }
                    ElementState::Pressed if !bound && *button == MouseButton::Left => self.commit_force_radial(),
                    ElementState::Pressed if !bound && *button == MouseButton::Right => self.close_force_radial(),
                    _ => {}
                }
                return;
            }
        }

        // Developer wheel owns mouse clicks *before* egui/normal game binds.
        // Clicking confirms the current relative-motion selection; releasing
        // the bound mouse button simply dismisses, without performing a tool.
        if self.overlay == OverlayMode::DevRadial {
            if let WindowEvent::MouseInput { state, button, .. } = &event {
                if *state == ElementState::Released && self.mouse_button_bound_to_dev(*button) {
                    self.release_radial_mouse_binding(*button);
                    self.close_dev_radial();
                } else if *state == ElementState::Pressed
                    && *button == MouseButton::Left
                    && !self.mouse_button_bound_to_dev(*button)
                {
                    self.activate_dev_radial_selection();
                }
                // Do not leak other buttons to egui or gameplay. In particular,
                // clicking a non-selected region closes without attacking.
                return;
            }
        }
        // Placement is a camera-captured gameplay mode, not an egui dialog.
        // Consume mouse actions before gameplay bindings (+attack / +altattack)
        // and before spectator demo controls.
        if self.overlay == OverlayMode::None && self.model_placement.active {
            if let WindowEvent::MouseInput { state, button, .. } = &event {
                if *state == ElementState::Released && self.placement_release_drag(*button) {
                    return; // Never leak an editor-owned release into a game bind.
                }
                if *state == ElementState::Pressed {
                    if self.model_placement.edit_mode {
                        // Ctrl+LMB on empty editor space opens the Add browser.
                        // Ctrl+LMB on a hit object still starts vertical drag.
                        // While previewing a new asset, LMB places it first.
                        if *button == MouseButton::Left
                            && self.modifiers.control_key()
                            && !self.model_placement.editor_placing
                            && self.model_placement.hover.is_none()
                            && self.model_placement.bmodel_hover.is_none()
                            && self.model_placement.fx_hover.is_none()
                        {
                            self.open_model_placement_picker();
                            return;
                        }
                        let owned = if self.model_placement.editor_placing {
                            match button {
                                MouseButton::Left => self.placement_click(false),
                                MouseButton::Right => {
                                    self.model_placement.rotating = true;
                                    self.model_placement.preview_rotation = None;
                                    // Own the release even if Esc/Backspace
                                    // interrupts a preview rotation.
                                    self.model_placement.editor_mouse_owned = Some(*button);
                                    true
                                }
                                _ => false,
                            }
                        } else {
                            match button {
                                MouseButton::Left => self.placement_click(false),
                                MouseButton::Middle | MouseButton::Right => self.placement_begin_rotation(*button),
                                _ => false,
                            }
                        };
                        if owned { return; }
                        // Empty-space clicks are gameplay/noclip input, not an
                        // editor operation; pass both press and release through.
                    } else {
                        match button {
                            MouseButton::Left => {
                                if self.placement_click(false) { return; }
                            }
                            MouseButton::Right => {
                                self.model_placement.rotating = true;
                                // Only Alt+RMB (local roll) uses a quaternion;
                                // normal yaw and Shift pitch retain v1 controls.
                                self.model_placement.preview_rotation = None;
                                return;
                            }
                            _ => {}
                        }
                    }
                } else if (!self.model_placement.edit_mode || self.model_placement.editor_placing)
                    && *button == MouseButton::Right {
                    self.model_placement.rotating = false;
                    self.model_placement.preview_rotation = None;
                    return;
                }
            }
        }
        // A click on the demo timeline can be consumed by egui before the
        // gameplay mouse handler sees it. It still cancels Walk's quick-tap
        // Pause interpretation when Walk is held to expose the UI cursor.
        if let WindowEvent::MouseInput { state: ElementState::Pressed, .. } = &event {
            if self.demo_playback_active() && self.live_buttons.contains("+speed") {
                self.demo_walk_used = true;
            }
        }
        if self.route_egui_window_event(&event) {
            return;
        }
        if let WindowEvent::MouseInput { state, button, .. } = &event {
            // Demo playback reuses spectator mouse bindings. +speed temporarily
            // releases the cursor for timeline interaction; non-left spectator
            // buttons may still be explicit controls while that modifier is held.
            let demo_spectator_button =
                self.spectator_binding_context() && !matches!(*button, MouseButton::Left);
            if self.overlay == OverlayMode::None && (self.captured || demo_spectator_button) {
                let down = *state == ElementState::Pressed;
                let button_number = match button {
                    MouseButton::Left => Some(1),
                    MouseButton::Right => Some(2),
                    MouseButton::Middle => Some(3),
                    MouseButton::Back => Some(4),
                    MouseButton::Forward => Some(5),
                    _ => None,
                };
                if let Some(button_number) = button_number {
                    if down {
                        self.mouse_buttons_down.insert(button_number);
                    } else {
                        self.mouse_buttons_down.remove(&button_number);
                    }
                    if let Some(index) = (4..=5).contains(&button_number)
                        .then_some((button_number - 4) as usize)
                    {
                        self.mouse_repeat_next[index] = if down {
                            Some(Instant::now() + crate::app::Duration::from_millis(
                                16 + u64::from(self.in_mouserepeat_delay),
                            ))
                        } else {
                            None
                        };
                    }
                    if down {
                        self.execute_binding_press(BindKey::Mouse(button_number));
                    } else {
                        self.execute_binding_release(BindKey::Mouse(button_number));
                    }
                }
            }
        }

        match event {
            WindowEvent::CloseRequested => self.request_quit(),
            WindowEvent::Resized(size) => {
                self.console_scroll_drag = None;
                if self.pending_renderer_restart.is_none()
                    && !self.display_transition_active()
                    && self.applied_fullscreen.is_windowed()
                    && size.width > 0
                    && size.height > 0
                {
                    self.video.window_maximized = self
                        .window
                        .as_ref()
                        .is_some_and(|window| window.is_maximized());
                    if !self.video.window_maximized {
                        self.video.resolution = [size.width, size.height];
                        self.applied_resolution = [size.width, size.height];
                        self.video.resolution_desktop = false;
                        self.applied_resolution_desktop = false;
                        self.video.resolution_mode = -1;
                        self.applied_resolution_mode = -1;
                    }
                    self.mark_config_dirty();
                }
                self.render_command(RenderCommand::Resize(size));
                self.publish_ui();
            }
            WindowEvent::Moved(position) => {
                self.sync_gamma_monitor();
                if self.pending_renderer_restart.is_none()
                    && !self.display_transition_active()
                    && self.applied_fullscreen.is_windowed()
                    && !self
                        .window
                        .as_ref()
                        .is_some_and(|window| window.is_maximized())
                {
                    self.video.window_position = Some([position.x, position.y]);
                    self.mark_config_dirty();
                }
                if self.front_end {
                    self.sync_render_fps_cap();
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput { event, .. } if self.video_confirmation.is_some() => {
                if event.state != ElementState::Pressed || event.repeat {
                    return;
                }
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                match code {
                    KeyCode::Enter | KeyCode::KeyY => self.confirm_video_settings(),
                    KeyCode::Escape | KeyCode::KeyN => self.revert_video_settings("REJECTED"),
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.controls_page_active() && self.controls_waiting_for_key =>
            {
                let key = match delta {
                    MouseScrollDelta::LineDelta(_, y) if y > 0.0 => Some(BindKey::WheelUp),
                    MouseScrollDelta::LineDelta(_, y) if y < 0.0 => Some(BindKey::WheelDown),
                    MouseScrollDelta::PixelDelta(pos) if pos.y > 0.0 => Some(BindKey::WheelUp),
                    MouseScrollDelta::PixelDelta(pos) if pos.y < 0.0 => Some(BindKey::WheelDown),
                    _ => None,
                };
                if let Some(key) = key {
                    self.bind_control_key(key);
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.overlay == OverlayMode::None && self.model_placement.active =>
            {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y as f32 / 120.0).clamp(-8.0, 8.0),
                };
                if self.model_placement.edit_mode && !self.model_placement.editor_placing {
                    // Scale the selected MD3, not the placement ghost. All
                    // wheel ticks in a burst currently form separate undo units.
                    if amount.is_finite() && amount.abs() > 0.0 {
                        if let Some(crate::app::egui_model_placement::EditSelection::Md3(i)) = self.model_placement.editor_selected {
                            if i < self.model_placement.placed.len() {
                                self.placement_checkpoint();
                                let p = &mut self.model_placement.placed[i];
                                p.scale = (p.scale * (amount * 0.085).exp()).clamp(0.01, 100.0);
                                self.model_placement.placed_dirty = true;
                            }
                        }
                    }
                } else if amount.is_finite() && self.model_placement.kind == crate::app::egui_model_placement::PlacementKind::Md3 {
                    self.model_placement.scale = (self.model_placement.scale
                        * (amount * 0.085).exp()).clamp(0.01, 100.0);
                    self.egui_repaint_requested = true;
                } else if amount.is_finite() && self.model_placement.kind == crate::app::egui_model_placement::PlacementKind::Fx {
                    // An effect has no size: the wheel sets how often it replays.
                    self.model_placement.fx_delay = (self.model_placement.fx_delay
                        * (amount * 0.085).exp()).clamp(50.0, 5000.0);
                    self.egui_repaint_requested = true;
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.overlay == OverlayMode::None
                    && self.captured
                    && self.spectator_orbit_follow_active() =>
            {
                let (amount, key) = match delta {
                    MouseScrollDelta::LineDelta(_, y) if y > 0.0 => (y, Some(BindKey::WheelUp)),
                    MouseScrollDelta::LineDelta(_, y) if y < 0.0 => (y, Some(BindKey::WheelDown)),
                    MouseScrollDelta::PixelDelta(position) if position.y > 0.0 => (
                        (position.y as f32 / 120.0).clamp(-8.0, 8.0),
                        Some(BindKey::WheelUp),
                    ),
                    MouseScrollDelta::PixelDelta(position) if position.y < 0.0 => (
                        (position.y as f32 / 120.0).clamp(-8.0, 8.0),
                        Some(BindKey::WheelDown),
                    ),
                    _ => (0.0, None),
                };
                // Orbit owns the wheel by default, but an explicit spectator
                // override wins. Inherited gameplay wheel binds do not disable
                // orbit zoom.
                if let Some(key) = key {
                    if self.bindings.get_spectator(key).is_some() {
                        self.execute_binding_tap(key);
                        return;
                    }
                }
                if amount.abs() > f32::EPSILON {
                    self.spectator_camera.orbit_range = (self.spectator_camera.orbit_range
                        * (-amount * 0.12).exp())
                    .clamp(MIN_SPECTATOR_ORBIT_RANGE, MAX_SPECTATOR_ORBIT_RANGE);
                    self.mark_config_dirty();
                    self.publish_ui();
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.demo_player_list_hovered() =>
            {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(position) => (position.y as f32 / 48.0).clamp(-8.0, 8.0),
                };
                if amount.abs() > f32::EPSILON {
                    let steps = (amount.abs().ceil() as i32).max(1);
                    self.scroll_demo_player_list(if amount > 0.0 { -steps } else { steps });
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.overlay == OverlayMode::None && self.captured =>
            {
                let key = match delta {
                    MouseScrollDelta::LineDelta(_, y) if y > 0.0 => Some(BindKey::WheelUp),
                    MouseScrollDelta::LineDelta(_, y) if y < 0.0 => Some(BindKey::WheelDown),
                    MouseScrollDelta::PixelDelta(pos) if pos.y > 0.0 => Some(BindKey::WheelUp),
                    MouseScrollDelta::PixelDelta(pos) if pos.y < 0.0 => Some(BindKey::WheelDown),
                    _ => None,
                };
                if let Some(key) = key {
                    let count=if self.fishing.active() && self.bindings.get_fishing(key).is_some(){
                        match delta {MouseScrollDelta::LineDelta(_,y)=>y.abs().round().clamp(1.0,8.0) as u32,_=>1}
                    }else{1};
                    for _ in 0..count{self.execute_binding_tap(key);}
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.overlay == OverlayMode::Console => {
                let rows = match delta {
                    MouseScrollDelta::LineDelta(_, y) => (y * 4.0).round() as i32,
                    MouseScrollDelta::PixelDelta(position) => (position.y / 24.0).round() as i32,
                };
                self.scroll_console(rows);
                self.publish_ui();
            }
            WindowEvent::Occluded(occluded) => {
                self.window_occluded = occluded;
                self.publish_snapshot();
            }
            WindowEvent::Focused(focused) => {
                self.window_focused = focused;
                if focused { self.window_occluded = false; }
                self.publish_snapshot();
                // Focus loss is cancellation, never a tool commit. Otherwise
                // Alt+Tab could leave a hidden/locked wheel stranded.
                if !focused && self.overlay == OverlayMode::DevRadial {
                    self.close_dev_radial();
                } else if !focused && self.overlay == OverlayMode::EmoteRadial {
                    self.close_emote_radial();
                } else if !focused && self.overlay == OverlayMode::ForceRadial {
                    self.close_force_radial();
                }
                if !focused {
                    self.console_scroll_drag = None;
                    self.demo_speed_dragging = false;
                    self.demo_speed_last_click = None;
                }
                self.sync_gamma_focus();
                self.apply_audio_mix();

                if focused && !headless() {
                    if let Some(window) = self.window.as_ref() {
                        // Cancel any outstanding taskbar/dock attention request
                        // as soon as the user returns to the game.
                        window.request_user_attention(None);
                    }
                    // set_capture() recenters before grabbing on *every*
                    // display mode, including borderless and Vulkan exclusive.
                    // Its normal ownership rules still exclude visible UI.
                    if self.overlay == OverlayMode::None {
                        let demo_active = self.demo_playback_active();
                        if demo_active {
                            self.sync_demo_camera_capture();
                        } else {
                            self.set_capture(true);
                        }
                    } else {
                        // Menus, console, Studio, and modal UI also need their
                        // native clip restored after returning from Alt+Tab.
                        self.set_capture(false);
                    }
                    return;
                }

                // True exclusive fullscreen keeps owning the monitor after focus loss
                // unless the window gets out of the way. Match normal game behavior on
                // Alt+Tab; Windows restores it when the user switches back. Entering a
                // fullscreen mode produces a transient focus loss of its own, so skip
                // this while a video change is waiting to be kept or reverted.
                if self.applied_fullscreen == FullscreenMode::Exclusive
                    && self.applied_renderer_backend != RendererBackend::Dx12
                    && !self.video_restart_in_flight()
                {
                    if let Some(window) = self.window.as_ref() {
                        window.set_minimized(true);
                    }
                    self.publish_snapshot();
                }

                self.release_all_pressed_bindings();
                self.keys.clear();
                self.movement_keys.clear();
                self.mouse_buttons_down.clear();
                self.mouse_repeat_next = [None; 2];
                self.noclip_primary_down = false;
                self.noclip_alt_down = false;
                self.modifiers = ModifiersState::empty();
                self.set_capture(false);
                if let Some(player) = &mut self.local_server {
                    player.pause();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = (position.x, position.y);
                if self.overlay == OverlayMode::Console {
                    if let Some(drag) = self.console_scroll_drag {
                        self.console_drag_to(drag, position.y as f32);
                        self.publish_ui();
                        return;
                    }
                    let width = self
                        .window
                        .as_ref()
                        .map_or(0, |window| window.inner_size().width);
                    let hover = ui::console_help_hit(width, position.x, position.y);
                    if hover != self.console_help_hover {
                        self.console_help_hover = hover;
                        self.publish_ui();
                    }
                }
                if self.overlay == OverlayMode::MapEdit {
                    let size = self
                        .window
                        .as_ref()
                        .map(|window| window.inner_size())
                        .unwrap_or_default();
                    let mut changed = false;
                    if let Some(editor) = self.map_editor.as_mut() {
                        changed = editor.update_drag(
                            &self.camera,
                            size.width,
                            size.height,
                            self.cursor_position,
                        );
                    }
                    if changed {
                        self.egui_repaint_requested = true;
                        // Keep the real textured world following the brush while
                        // dragging. Only one source-map rebuild can be in flight;
                        // additional snapped mouse steps collapse into a dirty bit.
                        self.queue_map_edit_preview();
                        self.publish_snapshot();
                    }
                }
                if self.demo_scrub_dragging {
                    self.update_demo_scrub(position.x);
                }
                if self.demo_speed_dragging {
                    self.update_demo_speed_slider(position.x);
                }
                if self.overlay == OverlayMode::Console && !self.console_hl2 && self.console_input_selecting {
                    let width = self.window.as_ref().map_or(0, |window| window.inner_size().width);
                    let col = ui::console_input_x_to_column(width, self.console_scale, position.x);
                    self.console_cursor = self.console_input_byte_at_visible_column(col);
                    self.publish_ui();
                } else if self.overlay == OverlayMode::Console && !self.console_hl2 && self.console_selecting {
                    let size = self
                        .window
                        .as_ref()
                        .map(|window| window.inner_size())
                        .unwrap_or_default();
                    if let Some(point) =
                        self.console_point_at(size.width, size.height, position.x, position.y)
                    {
                        self.console_selection_focus = Some(point);
                        self.publish_ui();
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } if self.controls_page_active() && self.controls_waiting_for_key => {
                let key = match button {
                    MouseButton::Left => Some(BindKey::Mouse(1)),
                    MouseButton::Right => Some(BindKey::Mouse(2)),
                    MouseButton::Middle => Some(BindKey::Mouse(3)),
                    MouseButton::Back => Some(BindKey::Mouse(4)),
                    MouseButton::Forward => Some(BindKey::Mouse(5)),
                    _ => None,
                };
                if let Some(key) = key {
                    self.bind_control_key(key);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.overlay == OverlayMode::MapEdit => {
                let size = self
                    .window
                    .as_ref()
                    .map(|window| window.inner_size())
                    .unwrap_or_default();
                if let Some(editor) = self.map_editor.as_mut() {
                    editor.begin_drag(&self.camera, size.width, size.height, self.cursor_position);
                    self.egui_repaint_requested = true;
                }
                self.publish_snapshot();
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } if self.overlay == OverlayMode::MapEdit => {
                let mut finished_drag = false;
                let preview = if let Some(editor) = self.map_editor.as_mut() {
                    if editor.finish_drag() {
                        finished_drag = true;
                        match editor.working_source_text() {
                            Ok(text) => Some((editor.source_path.clone(), text)),
                            Err(error) => {
                                editor.status =
                                    format!("Could not build textured preview: {error}");
                                None
                            }
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };
                if finished_drag {
                    self.egui_repaint_requested = true;
                }
                if preview.is_some() {
                    self.queue_map_edit_preview();
                }
                self.publish_snapshot();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.overlay == OverlayMode::None && self.demo_playback_active() => {
                match self.demo_timeline_hit(self.cursor_position.0, self.cursor_position.1) {
                    Some(DemoTimelineHit::PlayPause) => self.toggle_demo_pause_ui(),
                    Some(DemoTimelineHit::Track(fraction)) => self.begin_demo_scrub(fraction),
                    Some(DemoTimelineHit::Back) => self.seek_demo_relative(-5000),
                    Some(DemoTimelineHit::Forward) => self.seek_demo_relative(5000),
                    Some(DemoTimelineHit::Recorded) => self.reset_demo_view_authoritative(),
                    Some(DemoTimelineHit::Player(client)) => self.follow_demo_client(client),
                    Some(DemoTimelineHit::TogglePlayerList) => {
                        self.demo_player_list_open = !self.demo_player_list_open;
                        self.publish_transient_ui();
                    },
                    Some(DemoTimelineHit::Speed(fraction)) => self.begin_demo_speed_slider(fraction),
                    None => {}
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } if self.overlay == OverlayMode::None && self.demo_speed_dragging => {
                self.finish_demo_speed_slider();
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } if self.overlay == OverlayMode::None && self.demo_scrub_dragging => {
                self.finish_demo_scrub();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } if self.overlay == OverlayMode::Console && !self.console_hl2 => {
                // Chat rows open the translation menu (an egui popup).
                let size = self
                    .window
                    .as_ref()
                    .map(|window| window.inner_size())
                    .unwrap_or_default();
                if let Some(point) = self.console_point_at(
                    size.width,
                    size.height,
                    self.cursor_position.0,
                    self.cursor_position.1,
                ) {
                    self.open_console_chat_menu(point.line);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.overlay == OverlayMode::Console && !self.console_hl2 => {
                let size = self
                    .window
                    .as_ref()
                    .map(|window| window.inner_size())
                    .unwrap_or_default();
                let pointer = [self.cursor_position.0 as f32, self.cursor_position.1 as f32];
                if pointer[0] >= size.width as f32 - 13.0 {
                    let total = self.console_wrap_layout().rows.len();
                    let bar = ui::console_scrollbar(
                        size.width, size.height, self.console_size, self.console_scale, total, self.console_scroll,
                    );
                    if let Some(drag) = bar.and_then(|bar| bar.grab(pointer, 4.0)) {
                        self.console_scroll_drag = Some(drag);
                        self.console_drag_to(drag, pointer[1]);
                        self.publish_ui();
                        return;
                    }
                }
                if let Some(col) = ui::console_input_hit(
                    size.width, size.height, self.console_size, self.console_scale,
                    self.cursor_position.0, self.cursor_position.1,
                ) {
                    let cursor = self.console_input_byte_at_visible_column(col);
                    self.begin_console_input_selection(cursor);
                } else if self.click_classic_console_translate_checkbox(
                    size.width, size.height, self.cursor_position.0, self.cursor_position.1,
                ) {
                    self.console_selecting = false;
                } else if self.click_console_suggest(
                    size.width,
                    size.height,
                    self.cursor_position.0,
                    self.cursor_position.1,
                ) {
                    self.console_selecting = false;
                } else if let Some(point) = self.console_point_at(
                    size.width,
                    size.height,
                    self.cursor_position.0,
                    self.cursor_position.1,
                ) {
                    if let Some(target) = self.console_path_at(point) {
                        self.console_selecting = false;
                        self.console_selection_anchor = None;
                        self.console_selection_focus = None;
                        self.console_last_click = None;
                        self.console_click_count = 0;
                        let _ = self.reveal_console_path(&target);
                    } else {
                        self.begin_console_selection(point);
                    }
                } else {
                    self.console_selection_anchor = None;
                    self.console_selection_focus = None;
                    self.console_selecting = false;
                    self.console_last_click = None;
                    self.console_click_count = 0;
                }
                self.publish_ui();
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } if self.overlay == OverlayMode::Console && !self.console_hl2 => {
                self.console_scroll_drag = None;
                self.finish_console_selection();
                self.finish_console_input_selection();
                self.publish_ui();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.overlay == OverlayMode::None => {
                if self.demo_playback_active() {
                    self.sync_demo_camera_capture();
                } else {
                    self.set_capture(true);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                // Windows' desktop PrintScreen capture can be stale in Vulkan
                // exclusive fullscreen. Capture the actual WGPU surface instead
                // and replace the clipboard image, but do not write a screenshot
                // file. /screenshot is the explicit file-writing path.
                // Key ownership is remembered at key-down. Even if Tab opens
                // an overlay, the subsequent release still belongs to editing.
                if self.model_placement.editor_keys_owned.contains(&code) {
                    if event.state == ElementState::Released {
                        self.model_placement.editor_keys_owned.remove(&code);
                    }
                    return;
                }
                if self.overlay == OverlayMode::None && self.model_placement.active {
                    if event.state == ElementState::Pressed && !event.repeat {
                        let controlled = match code {
                            KeyCode::Tab => {
                                if self.model_placement.kind == crate::app::egui_model_placement::PlacementKind::Bmodel {
                                    self.open_bmodel_placement_picker();
                                } else { self.open_model_placement_picker(); }
                                true
                            }
                            KeyCode::KeyZ if self.modifiers.control_key() => {
                                self.undo_model_placement(); true
                            }
                            KeyCode::KeyY if self.modifiers.control_key() => {
                                self.redo_model_placement(); true
                            }
                            KeyCode::KeyD if self.modifiers.control_key() && self.model_placement.edit_mode => {
                                self.duplicate_selected_placement(); true
                            }
                            KeyCode::Backspace if self.model_placement.editor_placing => {
                                self.finish_editor_add(); true
                            }
                            KeyCode::Delete | KeyCode::KeyX if self.model_placement.edit_mode
                                && !self.model_placement.editor_placing => {
                                self.delete_hovered_placement(); true
                            }
                            _ => false,
                        };
                        if controlled {
                            self.model_placement.editor_keys_owned.insert(code);
                            return;
                        }
                    }
                }
                if code == KeyCode::PrintScreen {
                    // Trigger on key-up so Windows has already performed its own
                    // PrintScreen clipboard update. Our worker writes the fresh
                    // GPU frame afterwards and therefore wins the clipboard race.
                    if event.state == ElementState::Released {
                        self.request_clipboard_capture();
                    }
                    return;
                }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && code == KeyCode::Backquote
                {
                    let desired_size = if self.modifiers.control_key() {
                        ConsoleSize::Full
                    } else if self.modifiers.shift_key() {
                        ConsoleSize::Half
                    } else {
                        ConsoleSize::Normal
                    };
                    if self.overlay == OverlayMode::Console && self.console_size == desired_size {
                        self.set_overlay(self.overlay_after_console());
                    } else {
                        if self.overlay != OverlayMode::Console {
                            self.overlay_before_console = self.overlay;
                        }
                        self.console_size = desired_size;
                        self.set_overlay(OverlayMode::Console);
                    }
                    return;
                }
                if event.state == ElementState::Pressed
                    && !event.repeat
                    && self.modifiers.control_key()
                    && code == KeyCode::KeyC
                    && matches!(
                        self.overlay,
                        OverlayMode::None
                            | OverlayMode::Game
                            | OverlayMode::Video
                            | OverlayMode::Trace
                            | OverlayMode::StrafeTrails
                            | OverlayMode::ShaderRemap
                            | OverlayMode::RaceGhosts
                            | OverlayMode::Telemarks
                    )
                    && self.surface_inspector.is_some()
                {
                    self.copy_surface_inspector_text();
                    return;
                }
                match self.overlay {
                    OverlayMode::Game => {
                        self.handle_game_key(&event, code);
                        return;
                    }
                    OverlayMode::Chat => {
                        self.handle_chat_key(&event, code);
                        return;
                    }
                    OverlayMode::Console => {
                        self.handle_console_key(&event, code);
                        return;
                    }
                    OverlayMode::Video => {
                        self.handle_video_key(&event, code);
                        return;
                    }
                    OverlayMode::Vgs => {
                        self.handle_vgs_key(&event, code);
                        return;
                    }
                    OverlayMode::HudEdit => {
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == KeyCode::Escape
                        {
                            self.hud_edit_drag_origin = None;
                            self.hud_edit_drag_delta = [0.0, 0.0];
                            self.hud_edit_chat_resize_origin = None;
                            self.hud_edit_chat_resize_corner = None;
                            self.set_overlay(OverlayMode::None);
                        }
                        return;
                    }
                    OverlayMode::CameraEdit => {
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == KeyCode::Escape
                        {
                            self.finish_camera_edit(false);
                        }
                        return;
                    }
                    OverlayMode::EntityGraph => {
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == KeyCode::Escape
                        {
                            self.set_overlay(OverlayMode::None);
                        }
                        return;
                    }
                    OverlayMode::ModelPicker | OverlayMode::BmodelPicker | OverlayMode::MapMods => {
                        if event.state == ElementState::Pressed && !event.repeat
                            && code == KeyCode::Escape {
                            self.set_overlay(OverlayMode::None);
                        }
                        return;
                    }
                    OverlayMode::EmoteRadial => {
                        if self.key_bound_to_emote(code) {
                            if event.state == ElementState::Released {
                                self.keys.remove(&code);
                                self.execute_binding_release_from(
                                    keybinds::bind_key_for_code(code),
                                    BindKey::Keyboard(code),
                                );
                                self.close_emote_radial();
                            }
                        } else if code == KeyCode::Escape && event.state == ElementState::Pressed && !event.repeat {
                            self.emote_radial_back();
                        } else {
                            self.handle_dev_wheel_gameplay_key(code, event.state, event.repeat);
                        }
                        return;
                    }
                    OverlayMode::ForceRadial => {
                        if self.key_bound_to_force_wheel(code) {
                            if event.state == ElementState::Released {
                                self.keys.remove(&code);
                                self.execute_binding_release_from(
                                    keybinds::bind_key_for_code(code),
                                    BindKey::Keyboard(code),
                                );
                                self.commit_force_radial();
                            }
                        } else if code == KeyCode::Escape && event.state == ElementState::Pressed {
                            if !event.repeat { self.close_force_radial(); }
                        } else {
                            self.handle_dev_wheel_gameplay_key(code, event.state, event.repeat);
                        }
                        return;
                    }
                    OverlayMode::DevRadial => {
                        if self.key_bound_to_dev(code) {
                            if event.state == ElementState::Released {
                                self.keys.remove(&code);
                                self.execute_binding_release_from(
                                    keybinds::bind_key_for_code(code),
                                    BindKey::Keyboard(code),
                                );
                                self.close_dev_radial();
                            }
                        } else {
                            self.handle_dev_wheel_gameplay_key(code, event.state, event.repeat);
                        }
                        return;
                    }
                    OverlayMode::Trace => {
                        if event.state == ElementState::Pressed && !event.repeat {
                            if code == KeyCode::Escape {
                                self.close_trace_overlay();
                            } else if self.key_bound_to_trace(code) {
                                // Toggle: `trace_surface_center` closes the
                                // popup when it's already open.
                                self.trace_surface_center();
                            }
                        }
                        return;
                    }
                    OverlayMode::StrafeTrails => {
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == KeyCode::Escape
                        {
                            self.set_overlay(OverlayMode::None);
                        }
                        return;
                    }
                    OverlayMode::ShaderRemap => {
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == KeyCode::Escape
                        {
                            self.set_overlay(OverlayMode::None);
                        }
                        return;
                    }
                    OverlayMode::FishInventory => {
                        if event.state == ElementState::Pressed && !event.repeat
                            && (code == KeyCode::Escape || self.bindings.get_resolved(
                                keybinds::bind_key_for_code(code), self.spectator_binding_context())
                                .is_some_and(|b| b.trim().eq_ignore_ascii_case("fish_inventory"))) {
                            self.set_overlay(OverlayMode::None);
                        }
                        return;
                    }
                    OverlayMode::Telemarks => {
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == KeyCode::Escape
                        {
                            self.set_overlay(OverlayMode::None);
                        }
                        return;
                    }
                    OverlayMode::RaceGhosts => {
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == KeyCode::Escape
                        {
                            self.set_overlay(OverlayMode::None);
                        }
                        return;
                    }
                    OverlayMode::MapEdit => {
                        if event.state == ElementState::Pressed
                            && !event.repeat
                            && code == KeyCode::Escape
                        {
                            if let Some(editor) = self.map_editor.as_mut() {
                                editor.cancel_drag();
                            }
                            self.set_overlay(OverlayMode::None);
                            self.publish_snapshot();
                        }
                        return;
                    }
                    OverlayMode::None => {}
                }

                if self.demo_video_export.is_some()
                    && event.state == ElementState::Pressed
                    && !event.repeat
                {
                    if code == KeyCode::Escape {
                        self.cancel_demo_video_export();
                    }
                    return;
                }

                if self.demo_playback_active()
                    && event.state == ElementState::Pressed
                    && !event.repeat
                {
                    match code {
                        KeyCode::BracketLeft => {
                            self.cycle_demo_follow(-1);
                            return;
                        }
                        KeyCode::BracketRight => {
                            self.cycle_demo_follow(1);
                            return;
                        }
                        KeyCode::Home => {
                            self.reset_demo_view_authoritative();
                            self.console_status = "DEMO CAMERA: RECORDED POV".into();
                            return;
                        }
                        KeyCode::ArrowLeft => {
                            self.seek_demo_relative(-10_000);
                            return;
                        }
                        KeyCode::ArrowRight => {
                            self.seek_demo_relative(10_000);
                            return;
                        }
                        KeyCode::ArrowUp => {
                            self.cycle_demo_speed_ui();
                            return;
                        }
                        KeyCode::ArrowDown => {
                            self.lower_demo_speed_ui();
                            return;
                        }
                        _ => {}
                    }
                }

                match event.state {
                    ElementState::Pressed => {
                        self.keys.insert(code);
                    }
                    ElementState::Released => {
                        self.keys.remove(&code);
                    }
                }
                let bind_key = keybinds::bind_key_for_code(code);
                if event.state == ElementState::Pressed {
                    if code == KeyCode::Escape {
                        if event.repeat { return; }
                        // Editing is persistent, but Escape must still open the
                        // ordinary JKA menu. Roll back only the current drag.
                        if self.model_placement.edit_mode && self.model_placement.editor_drag.is_some() {
                            self.cancel_placement();
                        }
                        let overlay = self.remembered_in_game_menu_overlay();
                        self.set_overlay(overlay);
                        return;
                    }
                    if code == KeyCode::KeyN && self.modifiers.shift_key() {
                        if !event.repeat { self.cycle_spawn(); }
                        return;
                    }
                    if event.repeat {
                        self.execute_binding_repeat_from(bind_key, BindKey::Keyboard(code));
                    } else {
                        self.execute_binding_press_from(bind_key, BindKey::Keyboard(code));
                    }
                } else if event.state == ElementState::Released {
                    // TaystJK CL_KeyUpEvent always emits the `-` half of every
                    // +command in the bind, so held actions cannot stick.
                    self.execute_binding_release_from(bind_key, BindKey::Keyboard(code));
                }
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if !headless() {
            self.handle_device_input(device_id, event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(windows)]
        self.dispatch_windows_alt_codes();
        // Fullscreen/backend restarts are deliberately staged across event-loop
        // turns so Windows can finish changing the HWND/display mode before the
        // next WGPU surface is created.
        self.continue_pending_renderer_restart(event_loop);
        self.sync_companion_window(event_loop);
        self.tick_emote_gallery();
        self.tick();
        self.tick_lighting_bench();
        self.tick_companion_ui();
        let bench_turn = BENCH_TURN_COUNTS.load(std::sync::atomic::Ordering::Relaxed);
        if bench_turn != 0 {
            let period = BENCH_TURN_PERIOD.load(std::sync::atomic::Ordering::Relaxed) as u32;
            let step = BENCH_TURN_STEP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let bench_turn = if period != 0 && (step / period) % 2 == 1 { -bench_turn } else { bench_turn };
            let captured = std::mem::replace(&mut self.captured, true);
            // Dummy ids are only compared/hashed by the handler.
            let device = winit::event::DeviceId::dummy();
            let samples = BENCH_TURN_SAMPLES.load(std::sync::atomic::Ordering::Relaxed);
            for _ in 0..samples {
                let delta = (f64::from(bench_turn) / f64::from(samples), 0.0);
                self.handle_device_input(device, DeviceEvent::MouseMotion { delta });
            }
            self.captured = captured;
        }
        if self.quit_requested {
            self.flush_config();
            if !self.background_jobs.flush_io(Duration::from_millis(500)) {
                eprintln!("Config/background I/O did not finish before quit");
            }
            event_loop.exit();
            return;
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(
            Instant::now() + Duration::from_millis(1),
        ));
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.exit_process();
    }
}

/// `benchturn` synthetic mouse counts per event-loop turn (0 = off).
pub(in crate::app) static BENCH_TURN_COUNTS: std::sync::atomic::AtomicI32 =
    std::sync::atomic::AtomicI32::new(0);
/// `benchturn` reversal period in event-loop turns (0 = keep turning).
pub(in crate::app) static BENCH_TURN_PERIOD: std::sync::atomic::AtomicI32 =
    std::sync::atomic::AtomicI32::new(0);
pub(in crate::app) static BENCH_TURN_SAMPLES: std::sync::atomic::AtomicI32 =
    std::sync::atomic::AtomicI32::new(1);
pub(in crate::app) static BENCH_TURN_STEP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

impl App {
    // Scripted benchmark input shares the captured gameplay path even in
    // offline runs. Real device callbacks remain suppressed when headless.
    fn handle_device_input(&mut self, device_id: winit::event::DeviceId, event: DeviceEvent) {
        if self.demo_video_export.is_some() || self.renderer_restart_suspended {
            return;
        }
        // Mouse look while captured arrives here, not as a window event.
        if self.window_focused && matches!(event, DeviceEvent::MouseMotion { .. } | DeviceEvent::Button { .. }) {
            self.chat_llm.note_input(Instant::now());
        }
        if self.render_studio.navigation.looking {
            if !self.studio_navigation_available() {
                self.set_studio_mouse_look(false);
            } else if let DeviceEvent::MouseMotion { delta } = event {
                self.render_studio.navigation.raw_delta[0] += delta.0 as f32;
                self.render_studio.navigation.raw_delta[1] += delta.1 as f32;
                self.egui_repaint_requested = true;
            }
            return;
        }
        if matches!(self.overlay, OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial) {
            if self.window_focused && (self.overlay != OverlayMode::EmoteRadial
                || !self.emote_radial_search.pinned) {
                if let DeviceEvent::MouseMotion { delta } = event {
                    // Raw relative mouse movement drives a virtual stick.
                    // Clamp its *length*, not X/Y independently: this avoids
                    // building up an off-screen offset that makes switching
                    // segments feel like hunting for the selection again.
                    let dpi = self.window.as_ref().map_or(1.0, |w| w.scale_factor() as f32).max(0.25);
                    // Shared Dev/Emote sensitivity. A small hand
                    // movement can no longer fling the highlight across tools.
                    let scale = 0.004 / dpi;
                    let x = self.dev_radial_offset[0] + delta.0 as f32 * scale;
                    let y = self.dev_radial_offset[1] + delta.1 as f32 * scale;
                    let length = x.hypot(y);
                    let adjust = if length > 1.0 { 1.0 / length } else { 1.0 };
                    self.dev_radial_offset = [x * adjust, y * adjust];
                    self.egui_repaint_requested = true;
                }
            }
            return;
        }
        if self.model_placement.active && self.model_placement.editor_drag.is_some()
            && self.overlay == OverlayMode::None && self.window_focused {
            if let DeviceEvent::MouseMotion { delta } = event {
                self.placement_drag_motion(delta);
            }
            return;
        }
        if self.model_placement.active && self.model_placement.rotating
            && self.overlay == OverlayMode::None && self.window_focused {
            if let DeviceEvent::MouseMotion { delta } = event {
                if self.modifiers.alt_key() {
                    // Keep v2: roll around the preview object's local forward
                    // axis, tracking a quaternion while Alt remains held.
                    let orientation = self.model_placement.preview_rotation.unwrap_or_else(||
                        super::egui_model_placement::placement_orientation(self.model_placement.angles));
                    let next = super::egui_model_placement::placement_rotate_local(
                        orientation, 0.0, 0.0, delta.0 as f32 * 0.20);
                    self.model_placement.preview_rotation = Some(next);
                    self.model_placement.angles =
                        super::egui_model_placement::placement_rotation_angles(next);
                } else {
                    // Keep v1: directly edit yaw or pitch, without local
                    // quaternion composition. Invalidate cached roll when
                    // changing modifiers mid-drag to prevent orientation jumps.
                    self.model_placement.preview_rotation = None;
                    let (pitch, yaw) = if self.modifiers.shift_key() {
                        (-delta.1 as f32 * 0.20, 0.0)
                    } else {
                        (0.0, delta.0 as f32 * 0.20)
                    };
                    self.model_placement.angles =
                        super::egui_model_placement::placement_rotate_yaw_pitch(
                            self.model_placement.angles, pitch, yaw);
                }
                self.egui_repaint_requested = true;
            }
            return;
        }
        if !self.captured || self.overlay != OverlayMode::None {
            return;
        }
        if let DeviceEvent::MouseMotion { delta } = event {
            let event_at = Instant::now();
            let device_id_hash = {
                use std::hash::{Hash, Hasher};
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                device_id.hash(&mut hasher);
                hasher.finish()
            };
            let diag_window_focused = self.window_focused;
            let diag_captured = self.captured;
            let diag_grab_mode = self.mouse_grab_mode;
            if let Some(render) = &self.render {
                render.begin_input_diagnostic_mouse(event_at);
            }
            let camera_motion_handled = if self.spectator_orbit_follow_active() {
                let yaw_degrees =
                    delta.0 as f32 * self.mouse_input.sensitivity * self.mouse_input.yaw;
                let pitch_degrees =
                    delta.1 as f32 * self.mouse_input.sensitivity * self.mouse_input.pitch;
                let fallback = match self.demo_view_mode {
                    DemoViewMode::Follow(client) if self.demo_playback_active() => self
                        .game_session
                        .as_ref()
                        .and_then(|session| session.demo_fake_view(client))
                        .map(|view| view.view_angles),
                    _ => None,
                }
                .or_else(|| {
                    self.game_session
                        .as_ref()
                        .and_then(|session| session.current_snapshot.as_ref())
                        .and_then(|snapshot| playerstate_vec3(&snapshot.player_state, "viewangles"))
                })
                .unwrap_or([0.0; 3]);
                self.spectator_camera_state
                    .apply_orbit_mouse(yaw_degrees, pitch_degrees, fallback);
                true
            } else if (self.demo_playback_active() && self.demo_view_mode == DemoViewMode::Free)
                || self.spectator_broadcast.free_active()
            {
                let yaw_degrees =
                    delta.0 as f32 * self.mouse_input.sensitivity * self.mouse_input.yaw;
                let pitch_degrees =
                    delta.1 as f32 * self.mouse_input.sensitivity * self.mouse_input.pitch;
                self.camera.yaw -= yaw_degrees.to_radians();
                self.camera.pitch = (self.camera.pitch - pitch_degrees.to_radians())
                    .clamp((-89.0_f32).to_radians(), 89.0_f32.to_radians());
                self.publish_snapshot();
                true
            } else {
                false
            };
            if camera_motion_handled {
                if let Some(render) = &self.render {
                    render.finish_input_diagnostic_mouse(
                        event_at,
                        None,
                        Instant::now(),
                        delta.0,
                        delta.1,
                        None,
                        device_id_hash,
                        diag_window_focused,
                        diag_captured,
                        diag_grab_mode,
                    );
                }
                return;
            }
            // A held fly cast moves the rod instead of the view.
            let delta = self
                .fishing
                .rod_mouse(delta, self.mouse_input.sensitivity * self.mouse_input.pitch);
            self.mouse_input_sequence = self.mouse_input_sequence.wrapping_add(1);
            if self.mouse_input_sequence == 0 {
                self.mouse_input_sequence = 1;
            }

            let elapsed = self
                .last_mouse_motion_at
                .replace(event_at)
                .map(|last| event_at.saturating_duration_since(last))
                .unwrap_or(Duration::from_millis(1));
            if self
                .net
                .as_ref()
                .is_some_and(|net| net.state() >= jka_protocol::session::ConnectionState::Primed)
            {
                // Event-rate CL_MouseMove. This only advances cl.viewangles;
                // Pmove/usercmd cadence remains unchanged. The next normal
                // client frame consumes the same viewangles for prediction,
                // while the renderer may expose this real mouse sample to
                // first person or the safe no-trace third-person latch path.
                let simulation_at = Instant::now();
                let (mx, my) = self.mouse_input.scale_mouse(delta, elapsed);
                // CL_MouseMove: cl_bUseFighterPitch ? m_pitchVeh : m_pitch.
                let pitch = if self.fighter_pitch_controls { self.mouse_input.pitch_veh } else { self.mouse_input.pitch };
                self.live_input.apply_mouse(self.mouse_input.yaw * mx, pitch * my);
                let sample = InputLatencySample {
                    sequence: self.mouse_input_sequence,
                    event_at,
                    simulation_at,
                };
                self.last_simulated_mouse_input = Some(sample);
                // Keep the raw input path independent of map collision cost.
                self.publish_live_subframe_view(sample);
                if let Some(render) = &self.render {
                    render.finish_input_diagnostic_mouse(
                        event_at,
                        Some(sample.simulation_at),
                        Instant::now(),
                        delta.0,
                        delta.1,
                        Some(sample.sequence),
                        device_id_hash,
                        diag_window_focused,
                        diag_captured,
                        diag_grab_mode,
                    );
                }
            } else {
                let mut applied = false;
                let mut applied_sample = None;
                if let Some(player) = &mut self.local_server {
                    let simulation_at = Instant::now();
                    player.set_mouse_input_settings(self.mouse_input);
                    player.apply_mouse_look_timed(delta, elapsed);
                    let sample = InputLatencySample {
                        sequence: self.mouse_input_sequence,
                        event_at,
                        simulation_at,
                    };
                    self.last_simulated_mouse_input = Some(sample);
                    applied_sample = Some(sample);
                    applied = true;
                }
                if applied {
                    // OpenJK-forced views still accumulate mouse into future usercmds,
                    // but they do no render-only subframe camera work.
                    let subframe_event_handled = self
                        .local_server
                        .as_ref()
                        .is_some_and(|server| server.view().view_forced != 0)
                        || applied_sample
                            .is_some_and(|sample| self.publish_local_subframe_view(sample));
                    // Snapshot-based Solo gets its authoritative camera from
                    // CGame next tick. The direct presenter immediately returns
                    // for that path and would only republish the stale scene.
                    if !subframe_event_handled && !self.game_session.as_ref().is_some_and(|s| s.local) {
                        // The no-trace third-person latch is unavailable
                        // (for example camera collision/damping). Preserve the
                        // old local fallback and rerun the authoritative CGame
                        // camera rather than approximating through geometry.
                        self.update_solo_player_view_and_presentation();
                        self.publish_snapshot();
                    }
                }
                if let Some(render) = &self.render {
                    render.finish_input_diagnostic_mouse(
                        event_at,
                        applied_sample.map(|sample| sample.simulation_at),
                        Instant::now(),
                        delta.0,
                        delta.1,
                        applied_sample.map(|sample| sample.sequence),
                        device_id_hash,
                        diag_window_focused,
                        diag_captured,
                        diag_grab_mode,
                    );
                }
            }
            if self.network.hitch_record {
                let t = &mut self.hitch.pending;
                t.mouse_events += 1;
                t.mouse_delta[0] += delta.0;
                t.mouse_delta[1] += delta.1;
                t.mouse_ms += event_at.elapsed().as_secs_f32() * 1000.0;
            }
        }
    }

    /// Startup work that waits for the first frame: launch commands, the
    /// startup map/demo and the update check. Runs at the first present, or
    /// without one when the game was Alt+Tabbed away before it ever showed.
    fn continue_startup_after_first_frame(&mut self) {
        self.startup_first_frame_seen = true;
        if self.updater.auto_check && !headless() && !self.video.skip_ui {
            self.check_for_updates(false);
        }
        if self.front_end {
            // A console map request may already own startup, even while
            // front_end remains true during CPU preparation.
            if !self.pending_frontend_map_launch && self.loading.is_none() {
                self.console_status = "MAIN MENU".into();
                self.publish_ui();
            }
            // Frontend prep was already requested in resumed(). Any
            // subsequent +map/+connect cancels the speculative request
            // through the existing monotonically increasing request ID.
            if self.video.skip_ui {
                // A developer who disabled the UI still needs a map;
                // in that case no egui-containing frame can arrive.
                self.startup_first_menu_frame_seen = true;
                if let Some(prepared) = self.deferred_frontend_map.take() {
                    let _ = self.proxy.send_event(prepared);
                }
            }
        } else if self.loading.as_ref().is_some_and(|loading| loading.request_id == 0) {
            // Only the startup map placeholder is waiting for first present.
            // A console devmap can already be loading or playing here.
            let initial_source = self.initial_source.clone();
            self.request_map(initial_source);
            self.console_map_barrier =
                !self.startup_commands.is_empty() || !self.startup_autoexec_deferred.is_empty();
        }
        // While the mandatory recovery UI is open, do not run launch
        // commands that could start a map or connect with missing assets.
        // Save & Restart replays unrelated launch arguments afterward.
        if self.asset_mapping.is_none() {
            let deferred = std::mem::take(&mut self.startup_autoexec_deferred);
            self.append_console_commands(deferred);
            for command in std::mem::take(&mut self.startup_commands) {
                println!("STARTUP COMMAND: {command}");
                self.push_console_command_echo(format!("^7] {command}"));
                self.append_console_commands(split_console_script(&command));
            }
            if let Some(path) = self.startup_demo_file.take() {
                self.play_demo_file(&path);
            }
        }
    }

    fn execute_terminal_console_command(&mut self, command: String) {
        // Route terminal input through the exact in-game console parser while
        // preserving any partially typed line in the graphical console.
        let pending_input = std::mem::replace(&mut self.console_input, command);
        let pending_cursor = std::mem::replace(&mut self.console_cursor, 0);
        let pending_selection = self.console_input_selection_anchor;
        let pending_focus = self.console_input_focused;
        self.console_cursor = self.console_input.len();
        let pending_history_index = self.console_history_index;
        self.execute_console();
        self.console_input = pending_input;
        self.console_cursor = pending_cursor.min(self.console_input.len());
        self.console_input_selection_anchor = pending_selection;
        self.console_input_focused = pending_focus;
        self.console_history_index = pending_history_index;
        self.publish_ui();
    }

    /// Reset held input only on the two world-upload paths that replace local state.
    fn reset_input_after_world_upload(&mut self) {
        self.keys.clear();
        self.movement_keys.clear();
        self.live_buttons.clear();
        self.live_button_sources.clear();
        self.japro_zoom_transition_at = None;
        self.japro_flipkick_frames = 0;
        self.japro_flipkick_jumps = 0;
        self.japro_flipkick_moveup = false;
        self.mouse_buttons_down.clear();
        self.noclip_primary_down = false;
        self.noclip_alt_down = false;
        self.last_mouse_motion_at = None;
        self.previous_tick = Instant::now();
    }

    // Wheel release deliberately does not run ordinary gameplay mouse-repeat handling.
    fn release_radial_mouse_binding(&mut self, button: MouseButton) {
        let number = match button {
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 3,
            MouseButton::Back => 4,
            MouseButton::Forward => 5,
            _ => return,
        };
        self.mouse_buttons_down.remove(&number);
        self.execute_binding_release(BindKey::Mouse(number));
    }

    /// Renderer replacement and video confirmation take priority over all modal input.
    fn route_display_transition_input(&mut self, event: &WindowEvent) -> bool {
        if self.renderer_restart_suspended {
            // Still service native window/display events so wgpu surface
            // replacement and CloseRequested continue working. Ignore ALL
            // gameplay/UI keyboard, mouse and wheel actions (including Alt+Enter).
            if let WindowEvent::Focused(focused) = event {
                self.window_focused = *focused;
                self.sync_gamma_focus();
                self.set_capture(false);
                return true;
            }
            if matches!(event,
                WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::CursorMoved { .. }
                | WindowEvent::ModifiersChanged(..)
            ) {
                return true;
            }
        }

        if self.video_confirmation.is_some()
            && matches!(event,
                WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::CursorMoved { .. }
            )
        {
            // The confirmation dialog owns pointer input. Forward it to
            // egui rather than dropping it, then stop it reaching game binds.
            let _ = self.route_egui_window_event(event);
            return true;
        }
        false
    }

    /// Flush what must survive and end the process without orderly teardown.
    pub(in crate::app) fn exit_process(&mut self) -> ! {
        self.restore_gamma_before_exit();
        self.archive_match();
        self.flush_config();
        if !self.background_jobs.flush_io(Duration::from_millis(500)) {
            eprintln!("Background I/O did not finish before fast exit");
        }
        // Chat logging is the only buffered durable gameplay output. Give its
        // dedicated writer a short bounded window to append the footer/flush
        // before the Windows fast-exit path terminates all worker threads.
        self.chat_log.shutdown(Duration::from_millis(250));
        // CL_Disconnect on quit: tell the server instead of timing out.
        if let Some(mut net) = self.net.take() {
            net.disconnect();
        }

        // The window is already hidden and everything durable is flushed
        // (config, disconnect, demo; latest.log flushes every line). Joining the
        // render thread and dropping the renderer, workers and caches only
        // frees memory the OS reclaims anyway, and cost 200-500 ms of black
        // screen. Exit directly; this also skips the winit teardown race that
        // the orderly shutdown had to work around. TerminateProcess skips even
        // the DLL detach work of a normal exit (about 50 ms faster); Windows
        // restores an exclusive-fullscreen display mode when the process dies.
        #[cfg(windows)]
        {
            extern "system" {
                fn GetCurrentProcess() -> *mut std::ffi::c_void;
                fn TerminateProcess(process: *mut std::ffi::c_void, exit_code: u32) -> i32;
            }
            unsafe { TerminateProcess(GetCurrentProcess(), 0) };
        }
        std::process::exit(0);
    }
}
