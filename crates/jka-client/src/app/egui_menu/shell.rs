//! Shell.
use crate::app::egui_menu::{
    confirmation_dialog, rail_group, rail_item, theme, App, ApplyVideoPath, Duration,
    EguiRenderData, ElementState, FrontendPage, Instant, KeyCode, KeyEvent, MapEditor, MouseButton,
    OverlayMode, PhysicalKey, RenderCommand, VideoSection, Window, WindowEvent, CONTENT_MAX_W,
    selected_setup_section, select_setup_section, setup_sections,
    GUTTER, SETUP_TABS, SETUP_TAB_AUDIO, SETUP_TAB_CAMERA, SETUP_TAB_GAME, SETUP_TAB_INTERFACE,
    SETUP_TAB_MOD, SETUP_TAB_PK3, SETUP_TAB_EXTENSIONS, SETUP_TAB_STREAMER, SETUP_TAB_MOVEMENT, SETUP_TAB_NETWORK, SETUP_TAB_VIDEO, TOP_CONTROLS,
    TOP_ITEMS, TOP_PROFILE, TOP_RESUME, TOP_SETUP, TOP_VOTE, TOP_SCREENSHOT,
};

impl App {
    pub(in crate::app) fn reset_egui_for_window(&mut self, window: &Window) {
        self.egui_ctx = egui::Context::default();
        theme::apply(&self.egui_ctx);
        self.egui_state = Some(egui_winit::State::new(
            self.egui_ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        ));
        self.egui_last_frame = Instant::now() - Duration::from_millis(100);
        self.egui_repaint_requested = true;
        self.egui_renderer_active = false;
        self.egui_apply_video_requested = false;
        self.map_edit_toolbar_rect = None;
        self.neon_chrome_sent = None;
        self.load_frontend_scene_cache();
        self.solo_levelshot_texture = None;
        self.solo_levelshot_texture_map = None;
        self.model_placement.thumbnails.clear();
        self.model_placement.thumbnails_pending.clear();
        // egui textures die with the context; drop handles and in-flight keys.
        self.shader_remap_ui.thumbs = Default::default();
        self.chat_emoji_picker.forget_egui_textures();
    }

    /// Console steals input, not the menu's visual layer or 3D preview.
    /// Do not substitute the frontend Main page when a nested menu is behind it.
    pub(in crate::app) fn egui_display_overlay(&self) -> OverlayMode {
        if self.overlay == OverlayMode::Console {
            self.overlay_before_console
        } else {
            self.overlay
        }
    }

    /// egui owns every menu overlay, not just the Video page.
    pub(in crate::app) fn egui_menu_active(&self) -> bool {
        if self.asset_mapping.is_some() {
            // Asset Mapping is native, but the optional floating HL2 console
            // still needs its normal egui frame above the WGPU underlay.
            return self.overlay == OverlayMode::Console && self.console_hl2
                && self.window.is_some() && self.render.is_some();
        }
        // Live connection controls are native Taffy/WGPU, not egui.
        let blocking_download_ui = self.demo_missing_map_prompt.is_some();
        ((self.overlay == OverlayMode::Console && self.console_hl2)
            || blocking_download_ui
            || self.siege_dialog.is_some()
            || matches!(
                self.egui_display_overlay(),
                OverlayMode::Game
                    | OverlayMode::Video
                    | OverlayMode::Vgs
                    | OverlayMode::HudEdit
                    | OverlayMode::CameraEdit
                    | OverlayMode::MapEdit
                    | OverlayMode::EntityGraph
                    | OverlayMode::Trace
                    | OverlayMode::DevRadial
                    | OverlayMode::ModelPicker
                    | OverlayMode::BmodelPicker
                    | OverlayMode::MapMods
                    | OverlayMode::EmoteRadial
                    | OverlayMode::StrafeTrails
                    | OverlayMode::RaceGhosts
                    | OverlayMode::Telemarks
            ))
            && self.video_confirmation.is_none()
            && (self.overlay == OverlayMode::Console && self.console_hl2
                || blocking_download_ui || self.loading.is_none())
            && !self.video.skip_ui
            && self.window.is_some()
            && self.render.is_some()
    }

    /// Whether an egui frame needs to run at all this tick: either a real menu
    /// overlay (`egui_menu_active`) or just the passive `r_drawEntities` label
    /// painter, which must coexist with live gameplay (no menu, no stolen
    /// input) rather than opening anything.
    pub(in crate::app) fn egui_paint_needed(&self) -> bool {
        if self.asset_mapping.is_some() {
            // The page is native; only the shared console and its optional
            // chat context popup need egui.
            return self.egui_menu_active()
                || (self.classic_console_chat_menu_open()
                    && self.window.is_some() && self.render.is_some());
        }
        self.egui_menu_active()
            || self.chat_emoji_picker_visible()
            || (self.classic_console_chat_menu_open()
                && self.video_confirmation.is_none()
                && self.window.is_some()
                && self.render.is_some())
            || (self.model_placement.active
                && self.video_confirmation.is_none()
                && self.loading.is_none()
                && !self.video.skip_ui
                && self.window.is_some()
                && self.render.is_some())
            || ((self.video.draw_entities || crate::app::positional_audio_debug::debug_level() != 0)
                && self.video_confirmation.is_none()
                && self.loading.is_none()
                && !self.video.skip_ui
                && self.window.is_some()
                && self.render.is_some())
    }

    /// The post-apply countdown suspends the menu but still owns the pointer.
    pub(in crate::app::egui_menu) fn egui_confirmation_active(&self) -> bool {
        self.video_confirmation.is_some()
            && !self.video.skip_ui
            && self.window.is_some()
            && self.render.is_some()
    }

    /// Feed winit events to egui. Returns `true` when egui has taken the event.
    ///
    /// A few keys stay application-global (console, screenshot, back-out), and
    /// control rebinding needs the raw winit key/button rather than egui's
    /// logical key, so those events are handed back to the legacy handlers.
    pub(in crate::app) fn route_egui_window_event(&mut self, event: &WindowEvent) -> bool {
        if self.native_update_notice_event(event) { return true; }
        if self.asset_mapping.is_some() {
            if self.overlay == OverlayMode::Console && !self.console_hl2 {
                // Classic console takes keyboard input and pointer selection
                // exactly as on any other page. Do not pass it to path fields.
                return self.route_console_chat_menu_event(event);
            }
            if self.overlay != OverlayMode::Console {
                // Backquote is a global app shortcut, even while a path field
                // has focus. The raw input handler toggles the console.
                if matches!(event, WindowEvent::KeyboardInput {
                    event: KeyEvent {
                        physical_key: PhysicalKey::Code(KeyCode::Backquote), ..
                    }, ..
                }) {
                    return false;
                }
                return self.native_asset_mapping_event(event);
            }
            // HL2 console is handled below by the normal egui console route.
        }
        if self.native_connection_loading_event(event) { return true; }
        if self.native_demo_browser_event(event) { return true; }
        let confirmation = self.egui_confirmation_active();
        // A missing-map/password decision suspends the join handshake. Even
        // with the console open, its buttons must receive pointer/keyboard
        // events or the user has no way to resume the connection.
        let connection_choice = self.server_password_prompt.is_some()
            || self.missing_map_prompt.is_some()
            || self.demo_missing_map_prompt.is_some();
        // Asset Viewer remains rendered behind the legacy console, but the
        // console must retain all keyboard/mouse input while it is open,
        // except while a blocking connection decision is awaiting input.
        if !confirmation && self.overlay == OverlayMode::Console && !self.console_hl2
            && !connection_choice
        {
            // Only the chat translation popup, while open, takes pointer input.
            return self.route_console_chat_menu_event(event);
        }
        // Both consoles use the same editor, selection, clipboard and search
        // handlers. HL2 routes pointer gestures to its own log geometry only.
        // In particular Ctrl+C MUST reach handle_console_key, not egui, since
        // egui has no knowledge of the shared console selection.
        if !confirmation && self.overlay == OverlayMode::Console && self.console_hl2
            && !connection_choice
        {
            if let WindowEvent::CursorMoved { position, .. } = event {
                self.cursor_position = (position.x, position.y);
            }
            if matches!(event, WindowEvent::KeyboardInput { .. }
                | WindowEvent::Ime(..) | WindowEvent::ModifiersChanged(..)) {
                return false;
            }
            if let (Some(window), Some(state)) = (self.window.as_ref(), self.egui_state.as_mut()) {
                let response = state.on_window_event(window, event);
                self.egui_repaint_requested |= response.repaint;
            }
            return matches!(event, WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. });
        }
        // The chat editor still owns all keyboard shortcuts. Only pointer
        // interaction (and text typed into the picker's Search field) goes to
        // egui, so clicking a thumbnail cannot trigger gameplay binds.
        if !confirmation && self.chat_emoji_picker_visible() {
            let search_focused = self.chat_emoji_picker.open && self.egui_ctx.egui_wants_keyboard_input();
            let pointer = matches!(event, WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. });
            let keyboard = search_focused && matches!(event,
                WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(..));
            if pointer || keyboard {
                if let WindowEvent::CursorMoved { position, .. } = event {
                    self.cursor_position = (position.x, position.y);
                }
                if let (Some(window), Some(state)) = (self.window.as_ref(), self.egui_state.as_mut()) {
                    let result = state.on_window_event(window, event);
                    self.egui_repaint_requested |= result.repaint;
                }
                // Escape remains application-owned so it can close the popup.
                if keyboard && matches!(event, WindowEvent::KeyboardInput {
                    event: KeyEvent { physical_key: PhysicalKey::Code(KeyCode::Escape), .. }, ..
                }) { return false; }
                return true;
            }
            // Update egui's Ctrl/Shift state without stealing it from chat.
            if matches!(event, WindowEvent::ModifiersChanged(..)) {
                if let (Some(window), Some(state)) = (self.window.as_ref(), self.egui_state.as_mut()) {
                    let result = state.on_window_event(window, event);
                    self.egui_repaint_requested |= result.repaint;
                }
            }
            return false;
        }
        if !confirmation && !self.egui_menu_active() {
            return false;
        }
        let Some(window) = self.window.as_ref() else {
            return false;
        };
        let Some(state) = self.egui_state.as_mut() else {
            return false;
        };

        // The countdown dialog is pointer-driven in egui, but its Enter/Esc/Y/N
        // shortcuts stay with the legacy handler that owns the timer.
        if confirmation {
            if matches!(event, WindowEvent::KeyboardInput { .. }) {
                return false;
            }
            let response = state.on_window_event(window, event);
            self.egui_repaint_requested |= response.repaint;
            return response.consumed;
        }

        // VGS keyboard ownership is the TaystJK ownerdraw hotkey table rather
        // than egui focus/navigation. Feed every key back to the raw handler;
        // pointer events still belong to the egui-rendered menu.
        if self.overlay == OverlayMode::Vgs && matches!(event, WindowEvent::KeyboardInput { .. }) {
            return false;
        }

        // While capturing a bind, the raw event must reach `bind_control_key`
        // untouched; egui never sees it so it cannot steal focus mid-capture.
        if self.controls_waiting_for_key
            && matches!(
                event,
                WindowEvent::KeyboardInput { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
            )
        {
            return false;
        }

        // In the Dev wheel, physical gameplay keys must reach the raw
        // dispatcher so held WASD/+movement keys remain live and can be
        // released while the wheel is showing. Egui must not swallow them.
        if (self.overlay == OverlayMode::DevRadial
            || (self.overlay == OverlayMode::EmoteRadial && !self.emote_radial_search.pinned))
            && matches!(event, WindowEvent::KeyboardInput { .. })
        {
            return false;
        }

        // Ctrl+C in the Trace popup is an application shortcut: it exports the
        // complete selected diagnostic record, not just selectable egui text.
        // Keep it out of egui so its generic copy handling cannot swallow (or
        // later overwrite) the clipboard payload before `window_event` handles it.
        if self.overlay == OverlayMode::Trace
            && self.modifiers.control_key()
            && matches!(
                event,
                WindowEvent::KeyboardInput {
                    event: KeyEvent {
                        physical_key: PhysicalKey::Code(KeyCode::KeyC),
                        ..
                    },
                    ..
                }
            )
        {
            return false;
        }

        // Studio keeps objects in its own clipboard. egui-winit suppresses the
        // C/V key events and emits no Paste at all when the OS clipboard is
        // empty, so queue the editor commands before that translation.
        if self.overlay == OverlayMode::Game
            && self.frontend_page == FrontendPage::RenderStudio
            && !self.egui_ctx.text_edit_focused()
            && self.modifiers.control_key()
        {
            if let WindowEvent::KeyboardInput { event, .. } = event {
                let command = match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyC) => Some(egui::Event::Copy),
                    PhysicalKey::Code(KeyCode::KeyV) => Some(egui::Event::Paste(String::new())),
                    _ => None,
                };
                if let Some(command) = command {
                    if event.state == ElementState::Pressed && !event.repeat {
                        state.egui_input_mut().events.push(command);
                        self.egui_repaint_requested = true;
                    }
                    return true;
                }
            }
        }

        let response = state.on_window_event(window, event);
        self.egui_repaint_requested |= response.repaint;

        // Safety net: the wheel intercepts button events before this routing
        // path, so no mouse button may leak into an attack or another bind.
        if matches!(self.overlay, OverlayMode::DevRadial | OverlayMode::EmoteRadial)
            && matches!(event, WindowEvent::MouseInput { .. })
        {
            return true;
        }

        // `egui_winit::Response::consumed` is not a reliable hit-test for every
        // pointer-button event. In Map Edit that used to let a toolbar press
        // fall through and start the 3D brush picker underneath (the giveaway
        // was clicking SAVE and seeing "No brush under cursor"). Own presses
        // inside the toolbar explicitly; releases may still reach the raw path
        // so a viewport drag ending over the toolbar can finish cleanly.
        if self.overlay == OverlayMode::MapEdit
            && matches!(
                event,
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    ..
                }
            )
        {
            let pixels_per_point = self.egui_ctx.pixels_per_point().max(0.001);
            let pointer = egui::pos2(
                self.cursor_position.0 as f32 / pixels_per_point,
                self.cursor_position.1 as f32 / pixels_per_point,
            );
            if self
                .map_edit_toolbar_rect
                .is_some_and(|rect| rect.expand(2.0).contains(pointer))
            {
                return true;
            }
        }

        if self.overlay == OverlayMode::MapEdit
            && matches!(
                event,
                WindowEvent::MouseInput {
                    state: ElementState::Released,
                    button: MouseButton::Left,
                    ..
                }
            )
            && self.map_editor.as_ref().is_some_and(MapEditor::is_dragging)
        {
            // A drag that began in the viewport still belongs to the editor if
            // the cursor happens to cross the toolbar before LMB is released.
            return false;
        }

        if let WindowEvent::KeyboardInput { event, .. } = event {
            let PhysicalKey::Code(code) = event.physical_key else {
                return true;
            };
            if code == KeyCode::Escape
                && (self.server_password_prompt.is_some()
                    || self.missing_map_prompt.is_some()
                    || self.demo_missing_map_prompt.is_some()
                    || self.live_download.is_some()
                    || self.live_join_ui.is_some())
            {
                // The missing-map/download flow is modal. Do not let the
                // ordinary in-game Escape handler obscure it.
                return true;
            }
            if matches!(
                code,
                KeyCode::PrintScreen | KeyCode::Backquote | KeyCode::Escape
            ) {
                return false;
            }
            // The key that opened the Trace popup closes it too (same toggle
            // `trace_surface_center` implements), so it has to reach the raw
            // keybind dispatch instead of being swallowed here like any other
            // key while a menu is "open".
            if self.overlay == OverlayMode::Trace
                && event.state == ElementState::Pressed
                && !event.repeat
                && self.key_bound_to_trace(code)
            {
                return false;
            }
            if (self.overlay == OverlayMode::DevRadial && self.key_bound_to_dev(code))
                || (self.overlay == OverlayMode::EmoteRadial && !self.emote_radial_search.pinned
                    && self.key_bound_to_emote(code))
            {
                return false;
            }
            // Everything else belongs to egui while a menu is open.
            return true;
        }

        response.consumed
    }

    pub(in crate::app) fn tick_egui_menu(&mut self) {
        if self.relight_bake_deferred && !self.egui_menu_active() {
            self.relight_bake_deferred = false;
            self.render_command(RenderCommand::SetRelightBakeDeferred(false));
        }
        if !self.front_end { self.release_neon_chrome(); }
        self.poll_server_browser_events();
        self.poll_ui_catalog();
        self.poll_chat_emoji_picker();
        self.tick_shader_remap();
        if self.front_end && self.frontend_page == FrontendPage::PlayDemo {
            self.update_native_demo_browser();
        }
        if self.tick_egui_confirmation() {
            return;
        }
        if !self.egui_paint_needed() {
            if self.egui_renderer_active {
                self.render_command(RenderCommand::SetEgui(None));
                self.egui_renderer_active = false;
            }
            return;
        }

        // The render thread reuses the latest tessellated UI between updates.
        // On the frontend, rebuild at the *same* cap as the renderer: the
        // monitor refresh or com_maxfps, whichever is lower. In particular the
        // animated Profile page must not impose its own 30/60/120 Hz cadence.
        // Gameplay overlays keep the original lightweight ~120 Hz UI throttle.
        // A Render Studio export locks the editor: a ~10 Hz progress view is
        // enough, and each skipped UI build is main-thread time per frame.
        let exporting = self.render_studio.export.is_some();
        let ui_interval = if exporting {
            Duration::from_millis(100)
        } else if self.front_end {
            Duration::from_secs_f64(1.0 / f64::from(self.active_render_fps_cap().max(1)))
        } else {
            Duration::from_millis(8)
        };
        if (!self.egui_repaint_requested || exporting) && self.egui_last_frame.elapsed() < ui_interval {
            return;
        }
        let ui_started = std::time::Instant::now();
        self.run_egui_menu_frame();
        if let Some(export) = self.render_studio.export.as_mut() {
            export.app_cost(crate::app::render_studio_profile::StudioAppCost::Ui,
                ui_started.elapsed().as_secs_f64() * 1000.0);
        }
    }

    pub(in crate::app::egui_menu) fn run_egui_menu_frame(&mut self) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let Some(mut state) = self.egui_state.take() else {
            return;
        };

        // Zoom has to be settled before `take_egui_input`, which derives the
        // frame's screen rect from the context's points-per-pixel.
        let ctx = self.egui_ctx.clone();
        let size = window.inner_size();
        let zoom = theme::zoom_for_height(size.height as f32 / window.scale_factor() as f32);
        if (ctx.zoom_factor() - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
        }
        let raw_input = state.take_egui_input(&window);
        let present_token = self.frontend_stage_token();
        let egui::FullOutput {
            platform_output,
            mut textures_delta,
            shapes,
            pixels_per_point,
            ..
        } = {
            let _activity = crate::thread_activity::activity(
                crate::thread_activity::ThreadSlot::Main,
                crate::thread_activity::Task::UiBuild,
            );
            ctx.run_ui(raw_input, |ui| self.build_egui_menu(ui))
        };
        state.handle_platform_output(&window, platform_output);
        // OS cursor ownership is centralized after egui's platform output.
        // Eg. opening Map Mods and switching to captured ENT edit must not
        // leave the egui arrow visible on top of the crosshair.
        window.set_cursor_visible(!self.captured);
        self.egui_state = Some(state);

        // Applying display/backend changes recreates both the wgpu renderer and
        // egui state. Defer that until Context::run has fully returned so this
        // frame cannot overwrite the freshly-reset egui integration.
        let mut after_paint = None;
        if std::mem::take(&mut self.egui_apply_video_requested) {
            match self.begin_apply_video_settings() {
                Some(ApplyVideoPath::RestartRenderer) => {
                    // The current egui context/renderer are about to be discarded, so
                    // these deltas intentionally have no target. Clear them explicitly
                    // before dropping to satisfy egui's integration contract.
                    textures_delta.clear();
                    self.restart_renderer_internal(true);
                    return;
                }
                // Live display and map-data changes keep the renderer and egui
                // alive, so this frame must still be delivered; apply after it.
                path @ (Some(ApplyVideoPath::LiveDisplay) | Some(ApplyVideoPath::ReprepareMap)) => {
                    after_paint = path;
                }
                None => {}
            }
        }

        let paint_jobs = {
            let _activity = crate::thread_activity::activity(
                crate::thread_activity::ThreadSlot::Main,
                crate::thread_activity::Task::UiTessellate,
            );
            ctx.tessellate(shapes, pixels_per_point)
        };
        if self.front_end {
            crate::startup_timeline::mark(crate::startup_timeline::Milestone::MenuBuilt);
        }
        self.render_command(RenderCommand::SetEgui(Some(EguiRenderData {
            paint_jobs,
            textures_delta,
            pixels_per_point,
            present_token,
        })));
        self.egui_renderer_active = true;
        self.egui_repaint_requested = false;
        self.egui_last_frame = Instant::now();
        match after_paint {
            Some(ApplyVideoPath::LiveDisplay) => self.apply_display_live(true),
            Some(ApplyVideoPath::ReprepareMap) => self.reprepare_map_in_place(),
            _ => {}
        }
    }

    // ------------------------------------------------------------- chrome --

    pub(in crate::app::egui_menu) fn build_egui_menu(&mut self, ui: &mut egui::Ui) {
        // The joining panel and both live connection decisions are painted
        // in the native WGPU pass using Taffy; never layer legacy egui on top.
        // Demo missing-map prompts and the optional HL2 console remain egui.
        let hl2_console = self.overlay == OverlayMode::Console && self.console_hl2
            && self.server_password_prompt.is_none() && self.missing_map_prompt.is_none();
        if !hl2_console && self.demo_missing_map_prompt.is_none()
            && (self.server_password_prompt.is_some() || self.missing_map_prompt.is_some()
                || self.live_join_ui.is_some() || self.live_download.is_some()
                || self.unified_loading_ui().is_some_and(|loading| loading.joining_server))
        {
            return;
        }
        if self.overlay == OverlayMode::Console && self.console_hl2 {
            // Keep the originating setup/profile/game menu behind the floating
            // console, just as the classic console does. It is safe to skip
            // this background on the gameplay and loading screens.
            if self.asset_mapping.is_none() && self.loading.is_none() && !matches!(self.overlay_before_console,
                OverlayMode::None | OverlayMode::Chat | OverlayMode::Console)
            {
                self.build_egui_menu_underlay(ui);
            }
            self.egui_hl2_console(ui.ctx());
            // Demo missing-map decisions still use egui; server connection
            // decisions use the separate native Taffy modal.
            if self.demo_missing_map_prompt.is_some() {
                self.egui_demo_missing_map_dialog(ui);
            }
            return;
        }
        self.build_egui_menu_underlay(ui);
    }

    fn build_egui_menu_underlay(&mut self, ui: &mut egui::Ui) {
        // emote_gallery captures include egui; keep the screen clear.
        if self.emote_gallery_active() {
            return;
        }
        if self.video.draw_entities {
            self.egui_entity_labels(ui);
        }
        self.egui_positional_audio_debug(ui);
        self.egui_console_chat_menu(ui.ctx());
        self.egui_chat_emoji_picker(ui.ctx());
        if !self.egui_menu_active() {
            // Noninteractive developer HUDs must not enter egui's input
            // catcher: mouse look, wheel and attacks are handled explicitly
            // by the placement mode's raw input dispatcher.
            if self.model_placement.active && self.egui_display_overlay() == OverlayMode::None {
                self.egui_model_placement_hud(ui);
            }
            return;
        }
        let painted_overlay = self.egui_display_overlay();
        if self.siege_dialog.is_some() {
            self.egui_siege_dialog(ui);
            return;
        }
        if self.demo_missing_map_prompt.is_some() {
            self.egui_demo_missing_map_dialog(ui);
            return;
        }
        if painted_overlay == OverlayMode::Vgs {
            self.egui_vgs_menu(ui);
            return;
        }
        if painted_overlay == OverlayMode::HudEdit {
            self.egui_hud_editor(ui);
            return;
        }
        if painted_overlay == OverlayMode::CameraEdit {
            self.egui_camera_editor(ui);
            return;
        }
        if painted_overlay == OverlayMode::MapEdit {
            self.egui_map_editor(ui);
            return;
        }
        if painted_overlay == OverlayMode::DevRadial {
            self.egui_dev_radial(ui);
            return;
        }
        if painted_overlay == OverlayMode::ModelPicker {
            self.egui_model_picker(ui);
            return;
        }
        if painted_overlay == OverlayMode::BmodelPicker {
            self.egui_bmodel_picker(ui);
            return;
        }
        if painted_overlay == OverlayMode::MapMods {
            self.egui_map_mods(ui);
            return;
        }
        if painted_overlay == OverlayMode::EmoteRadial {
            self.egui_emote_radial(ui);
            return;
        }
        if painted_overlay == OverlayMode::EntityGraph {
            self.egui_entity_graph(ui);
            return;
        }
        if painted_overlay == OverlayMode::Trace {
            self.egui_trace_menu(ui);
            return;
        }
        if painted_overlay == OverlayMode::StrafeTrails {
            self.egui_strafe_trails(ui);
            return;
        }
        if painted_overlay == OverlayMode::Telemarks {
            self.egui_telemarks(ui);
            return;
        }
        if painted_overlay == OverlayMode::RaceGhosts {
            self.egui_race_ghosts(ui);
            return;
        }
        if self.front_end {
            self.build_egui_frontend_menu(ui);
            return;
        }
        self.egui_top_bar(ui);
        if painted_overlay == OverlayMode::Video {
            self.egui_setup_tabs(ui);
        }
        self.egui_footer(ui);
        self.egui_body(ui);
    }

    pub(in crate::app::egui_menu) fn egui_vgs_menu(&mut self, root: &mut egui::Ui) {
        let menu = self.vgs_menu;
        let mut action = None;
        let area = egui::Area::new(egui::Id::new("tayst_vgs"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(18.0, 28.0))
            .show(root.ctx(), |ui| {
                egui::Frame::new()
                    .fill(theme::PANEL_FILL())
                    .stroke(egui::Stroke::new(1.0_f32, theme::LINE_STRONG()))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_width(250.0);
                        theme::page_title(
                            ui,
                            "VGS",
                            if menu == crate::vgs::Menu::Main {
                                ""
                            } else {
                                menu.title()
                            },
                        );
                        for item in menu.items() {
                            if theme::ghost_button(ui, item.label).clicked() {
                                action = Some(item.action);
                            }
                            ui.add_space(4.0);
                        }
                    });
            });

        // TaystJK's menuDef uses outOfBoundsClick and closes the entire VGS
        // menu, just like Escape. Preserve that rather than inventing a back
        // stack for nested groups.
        let clicked_outside = root.ctx().input(|input| {
            input.pointer.any_pressed()
                && input
                    .pointer
                    .interact_pos()
                    .is_some_and(|pos| !area.response.rect.contains(pos))
        });

        if let Some(action) = action {
            self.activate_vgs_action(action);
        } else if clicked_outside {
            self.vgs_menu = crate::vgs::Menu::Main;
            self.set_overlay(OverlayMode::None);
        }
    }

    pub(in crate::app::egui_menu) fn egui_top_bar(&mut self, root: &mut egui::Ui) {
        let selected = if self.egui_display_overlay() == OverlayMode::Video {
            TOP_SETUP
        } else {
            self.menu_selected
        };
        let shell = self.menu_shell(root.ctx());
        let mut clicked = None;
        super::shell_layout::region(root, "jka_menu_top", shell.header, |ui| {
            let rect = ui.max_rect();
            super::holo::header_backdrop(ui.painter(), rect);
            // The brand in neon tube lettering, as on the Main page's signs.
            let cap = 17.0;
            let brand_left = rect.left() + GUTTER;
            super::holo::neon_text(
                ui.painter(),
                egui::pos2(brand_left, rect.center().y + cap * 0.5),
                "DINURDOJK",
                cap,
                theme::TEXT(),
                0.8,
            );
            let tabs_left = brand_left + super::holo::neon_width("DINURDOJK", cap) + 40.0;
            let tabs = egui::Rect::from_min_max(egui::pos2(tabs_left, rect.top()), rect.max);
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(tabs).layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (index, item) in TOP_ITEMS.iter().enumerate() {
                        if super::holo::tab(ui, item, 15.0, rect.height(), index == selected).clicked() {
                            clicked = Some(index);
                        }
                    }
                },
            );
        });
        if let Some(index) = clicked {
            self.select_top_menu(index);
        }
    }

    pub(in crate::app::egui_menu) fn select_top_menu(&mut self, index: usize) {
        self.controls_waiting_for_key = false;
        if index != TOP_SETUP {
            super::settings_search::clear_query(&self.egui_ctx);
        }
        if index == TOP_PROFILE && (self.menu_selected != TOP_PROFILE || self.overlay != OverlayMode::Game) {
            self.open_profile_studio(None);
        }
        if index == TOP_SETUP {
            self.menu_selected = TOP_SETUP;
            if self.overlay != OverlayMode::Video {
                self.setup_selected = SETUP_TAB_VIDEO;
                self.set_overlay(OverlayMode::Video);
                return;
            }
        } else {
            // Opening the in-game Servers tab defaults to most recently visited.
            // Do not change the separate main-menu browser's sorting behavior.
            if index == 1 && !self.front_end && self.menu_selected != index {
                self.server_browser.sort = crate::server_browser::BrowserSort::LastVisited;
                self.server_browser.sort_ascending = false;
            }
            self.menu_selected = index;
            if self.overlay != OverlayMode::Game {
                self.set_overlay(OverlayMode::Game);
                return;
            }
        }
        self.sync_profile_preview_mode(
            !self.front_end
                && self.overlay == OverlayMode::Game
                && self.menu_selected == TOP_PROFILE,
        );
        self.egui_repaint_requested = true;
        self.publish_ui();
    }

    /// `uipage <name> [tab]`: jump straight to a menu page. A scripting aid
    /// for screenshotting every page (`+uipage setup audio +screenshot`).
    pub(in crate::app) fn open_ui_page(&mut self, args: &[&str]) {
        let name = args.first().map(|word| word.to_ascii_lowercase());
        let tab = args.get(1).map(|word| word.to_ascii_lowercase());
        // Optional video subpage supports unattended settings screenshots:
        // +uipage setup video glass. This uses the same rail destinations.
        if name.as_deref() == Some("setup") && tab.as_deref() == Some("video") {
            if let Some(section_name) = args.get(2) {
                if let Some(&(section, _)) = VideoSection::RENDERING.iter()
                    .chain(VideoSection::ENVIRONMENT.iter()).chain(VideoSection::OPTIMIZATIONS.iter())
                    .chain(VideoSection::DEBUG.iter())
                    .find(|(section, label)| label.eq_ignore_ascii_case(section_name)
                        || format!("{section:?}").eq_ignore_ascii_case(section_name)) {
                    self.video_section = section;
                }
            }
        }
        self.controls_waiting_for_key = false;
        if self.front_end {
            if matches!(name.as_deref(), Some("assetmapping" | "asset-mapping")) {
                self.release_neon_main_menu();
                self.release_neon_chrome();
                self.asset_mapping = Some(crate::app::asset_mapping::AssetMappingState::from_main_menu(&self.fs_roots, &self.base));
                self.publish_ui();
                self.egui_repaint_requested = true;
                return;
            }
            let page = match name.as_deref() {
                Some("main") => FrontendPage::Main,
                Some("play") => FrontendPage::Play,
                Some("servers") => FrontendPage::ServerBrowser,
                Some("solo") => FrontendPage::SoloGame,
                Some("demo") => FrontendPage::PlayDemo,
                Some("profile") | Some("profilestudio") | Some("studio") => {
                    self.open_profile_studio(tab.as_deref());
                    FrontendPage::Profile
                }
                Some("controls") => FrontendPage::Controls,
                Some("movement") => {
                    self.setup_selected = SETUP_TAB_MOVEMENT;
                    self.set_overlay(OverlayMode::Video);
                    return;
                }
                Some("chatlogs") | Some("chatlog") => FrontendPage::ChatLogs,
                Some("devtools") => FrontendPage::DeveloperTools,
                Some("assets") => FrontendPage::AssetViewer,
                Some("pk3") | Some("packages") => FrontendPage::Pk3Manager,
                Some("screenshots") | Some("shots") => FrontendPage::Screenshots,
                Some("maps") => FrontendPage::MapViewer,
                Some("renderstudio") => {
                    self.open_render_studio();
                    self.render_studio_ui_script(&args[1..]);
                    FrontendPage::RenderStudio
                },
                Some("setup") => {
                    self.setup_selected = self.setup_tab_index(tab.as_deref());
                    self.set_overlay(OverlayMode::Video);
                    return;
                }
                _ => {
                    self.console_status =
                        "USAGE: uipage main|play|servers|solo|demo|profile|controls|movement|chatlogs|devtools|assets|screenshots|maps|renderstudio|setup [tab]".into();
                    return;
                }
            };
            if page == FrontendPage::ServerBrowser && self.frontend_page != page {
                self.server_browser.sort = crate::server_browser::BrowserSort::LastVisited;
                self.server_browser.sort_ascending = false;
            }
            self.frontend_page = page;
            self.set_overlay(OverlayMode::Game);
            return;
        }
        match name.as_deref() {
            Some("setup") => {
                self.menu_selected = TOP_SETUP;
                self.setup_selected = self.setup_tab_index(tab.as_deref());
                self.set_overlay(OverlayMode::Video);
            }
            Some("movement") => {
                self.menu_selected = TOP_SETUP;
                self.setup_selected = SETUP_TAB_MOVEMENT;
                self.set_overlay(OverlayMode::Video);
            }
            Some(page @ ("join" | "game" | "resume" | "servers" | "profile" | "profilestudio" | "studio" | "controls" | "vote")) => {
                if matches!(page, "profile" | "profilestudio" | "studio") {
                    self.open_profile_studio(tab.as_deref());
                }
                if page == "servers" && !self.front_end {
                    self.server_browser.sort = crate::server_browser::BrowserSort::LastVisited;
                    self.server_browser.sort_ascending = false;
                }
                self.menu_selected = match page {
                    "join" | "game" | "resume" => TOP_RESUME,
                    "servers" => 1,
                    "profile" | "profilestudio" | "studio" => TOP_PROFILE,
                    "controls" => TOP_CONTROLS,
                    "vote" => TOP_VOTE,
                    "screenshot" => TOP_SCREENSHOT,
                    _ => TOP_RESUME,
                };
                self.set_overlay(OverlayMode::Game);
            }
            _ => {
                self.console_status =
                    "USAGE: uipage join|servers|profile|controls|movement|vote|setup [game|movement|camera|video|audio|network|interface|extensions|streamer|pk3|mod]".into();
            }
        }
    }

    pub(in crate::app::egui_menu) fn setup_tab_index(&self, tab: Option<&str>) -> usize {
        let Some(tab) = tab else {
            return SETUP_TAB_VIDEO;
        };
        if tab.eq_ignore_ascii_case("mod")
            || self
                .ui_mod()
                .is_some_and(|active| active.label().eq_ignore_ascii_case(tab))
        {
            return SETUP_TAB_MOD;
        }
        if tab.eq_ignore_ascii_case("streamer") { return SETUP_TAB_STREAMER; }
        if tab.eq_ignore_ascii_case("pk3") || tab.eq_ignore_ascii_case("pk4")
            || tab.eq_ignore_ascii_case("pk3 manager") || tab.eq_ignore_ascii_case("assets") { return SETUP_TAB_PK3; }
        SETUP_TABS
            .iter()
            .position(|name| name.eq_ignore_ascii_case(tab))
            .unwrap_or(SETUP_TAB_VIDEO)
    }

    pub(in crate::app) fn remembered_in_game_menu_overlay(&mut self) -> OverlayMode {
        // All top-level destinations share the same remembered selection.
        // Setup is the one exception in rendering only: its body lives in the
        // Video overlay, so reopening it must not route through egui_page()'s
        // normal Game-page switch.
        if self.menu_selected == TOP_SETUP {
            return OverlayMode::Video;
        }
        if self.menu_selected >= TOP_ITEMS.len() {
            self.menu_selected = TOP_RESUME;
        }
        OverlayMode::Game
    }

    pub(in crate::app::egui_menu) fn egui_setup_tabs(&mut self, root: &mut egui::Ui) {
        let active_mod = self.ui_mod();
        if self.setup_selected == SETUP_TAB_MOD && active_mod.is_none() {
            self.setup_selected = SETUP_TAB_VIDEO;
        }
        let mut tabs = SETUP_TABS.iter().map(|tab| (*tab).to_owned()).collect::<Vec<_>>();
        if let Some(active) = active_mod {
            tabs.push(active.label().to_uppercase());
        }

        let Some(strip) = self.menu_shell(root.ctx()).tabs else { return };
        super::shell_layout::region(root, "jka_setup_tabs", strip, |ui| {
                let mut clicked = None;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    // Tabs pad their labels by 15 points; land the first
                    // label on GUTTER.
                    ui.add_space(GUTTER - 15.0);
                    for (index, tab) in tabs.iter().enumerate() {
                        if super::holo::tab(ui, tab, 13.5, strip.height(), index == self.setup_selected).clicked() {
                            clicked = Some(index);
                        }
                    }
                });
                let rect = ui.max_rect();
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(rect.left() + GUTTER, rect.bottom() - 1.0),
                        egui::vec2(rect.width() - GUTTER * 2.0, 1.0),
                    ),
                    egui::CornerRadius::ZERO,
                    theme::HAIRLINE(),
                );
                if let Some(index) = clicked {
                    if self.setup_selected != index {
                        self.setup_selected = index;
                        super::settings_search::clear_query(ui.ctx());
                        self.egui_repaint_requested = true;
                        self.publish_ui();
                    }
                }
            });
    }

    pub(in crate::app::egui_menu) fn egui_footer(&mut self, root: &mut egui::Ui) {
        let in_setup = self.egui_display_overlay() == OverlayMode::Video;
        let restart = in_setup && self.video_restart_required();
        let pending_video_changes = if restart {
            self.pending_video_changes()
        } else {
            Vec::new()
        };
        debug_assert_eq!(restart, !pending_video_changes.is_empty());
        // Only prepared map data is staged: Apply reloads the map in place and
        // leaves the renderer and window alone.
        let map_only = restart && !self.display_restart_required()
            && !self.framebuffer_format_restart_pending() && self.map_reprep_wanted();
        let footer = self.menu_shell(root.ctx()).footer;
        super::shell_layout::region(root, "jka_menu_footer", footer, |ui| {
                let rect = ui.max_rect();
                if !self.front_end {
                    ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, theme::RAIL_FILL());
                }
                if !self.front_end {
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(rect.left_top(), egui::vec2(rect.width(), 1.0)),
                        egui::CornerRadius::ZERO, theme::LINE());
                }
                ui.horizontal_centered(|ui| {
                    ui.add_space(GUTTER);
                    let hint = if map_only {
                        "Map changes are staged. Apply Video Settings to reload the map."
                    } else if restart {
                        "Renderer changes are staged. Apply Video Settings to rebuild required resources."
                    } else if self.front_end {
                        "ESC returns to the main menu.  ` opens the console."
                    } else if in_setup {
                        "Settings apply immediately.  ESC closes Setup."
                    } else {
                        "ESC goes back.  ` opens the console."
                    };
                    if !self.front_end {
                        theme::label(ui, theme::plain(hint,11.5,
                            if restart { theme::WARNING() } else { theme::TEXT_FAINT() }));
                    }
                    if restart && !self.front_end {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(GUTTER);
                            let button_text = format!(
                                "APPLY VIDEO SETTINGS ({})",
                                pending_video_changes.len()
                            );
                            let response = theme::primary_button(ui, &button_text).on_hover_ui(|ui| {
                                ui.set_max_width(420.0);
                                theme::glow_label(
                                    ui,
                                    &format!(
                                        "{} pending video {}",
                                        pending_video_changes.len(),
                                        if pending_video_changes.len() == 1 {
                                            "change"
                                        } else {
                                            "changes"
                                        }
                                    ),
                                    12.5,
                                    theme::WARNING(),
                                );
                                ui.add_space(4.0);
                                for change in &pending_video_changes {
                                    theme::glow_label(
                                        ui,
                                        &format!("{} - {}", change.label, change.detail),
                                        11.5,
                                        theme::TEXT_DIM(),
                                    );
                                }
                            });
                            if response.clicked() {
                                self.egui_apply_video_requested = true;
                            }
                        });
                    }
                });
            });
    }

    pub(in crate::app::egui_menu) fn egui_body(&mut self, root: &mut egui::Ui) {
        let in_setup = self.egui_display_overlay() == OverlayMode::Video;
        let on_video = in_setup && self.setup_selected == SETUP_TAB_VIDEO;
        if in_setup {
            if on_video {
                self.egui_video_rail(root);
            } else if !setup_sections(self.setup_selected).is_empty() {
                self.egui_setup_section_rail(root);
            }
        }
        let body = self.menu_shell(root.ctx()).body;
        super::shell_layout::region(root, "jka_menu_body_region", body, |ui| {
                // Keep the Servers page at the same 1480-point canvas used by
                // the front-end browser so the two versions have identical
                // column geometry and interaction positions. Profile remains a
                // full-width special case for its renderer-owned preview.
                let server_page = self.egui_display_overlay() == OverlayMode::Game && self.menu_selected == 1;
                let profile_page =
                    self.egui_display_overlay() == OverlayMode::Game && self.menu_selected == TOP_PROFILE;
                let content_w = if server_page {
                    ui.available_width().min(1480.0)
                } else if profile_page || (self.egui_display_overlay() == OverlayMode::Video && self.setup_selected == SETUP_TAB_PK3) {
                    // The three-pane Package Manager needs the full canvas, but
                    // other Setup pages keep their familiar left column.
                    ui.available_width()
                } else {
                    ui.available_width().min(CONTENT_MAX_W)
                };
                let left = if server_page {
                    ui.max_rect().center().x - content_w * 0.5
                } else {
                    ui.max_rect().left()
                };
                let rect = egui::Rect::from_min_max(
                    egui::pos2(left, ui.max_rect().top()),
                    egui::pos2(left + content_w, ui.max_rect().bottom()),
                );
                // The Video page draws straight over the live scene -- its
                // captions carry their own halo instead (see `theme::glow_text`).
                // Every other page sits on the renderer's blurred backdrop,
                // where a solid panel reads better.
                let profile_preview_page =
                    self.egui_display_overlay() == OverlayMode::Game && self.menu_selected == TOP_PROFILE;
                let frame = if on_video {
                    egui::Frame::new().fill(theme::VIDEO_SCRIM())
                } else if profile_preview_page {
                    // The right half is a renderer-owned 3D viewport; do not cover
                    // it with the normal opaque menu body. The Profile controls
                    // draw their own surface on the left.
                    egui::Frame::new().fill(egui::Color32::TRANSPARENT)
                } else {
                    super::holo::glass()
                };
                // Glass panels float a little off the shell's edges.
                let rect = if on_video || profile_preview_page {
                    rect
                } else {
                    rect.shrink2(egui::vec2(0.0, 10.0)).translate(egui::vec2(if server_page { 0.0 } else { GUTTER }, 0.0))
                };
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .id_salt("jka_menu_body")
                        .max_rect(rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                    |ui| {
                        frame
                            .inner_margin(egui::Margin::symmetric(GUTTER as i8, 18))
                            .show(ui, |ui| {
                                ui.set_width(content_w - GUTTER * 2.0);
                                ui.set_min_height(ui.available_height());
                                self.egui_page(ui);
                            });
                    },
                );
            });
    }

    pub(in crate::app::egui_menu) fn egui_page(&mut self, ui: &mut egui::Ui) {
        if self.egui_display_overlay() == OverlayMode::Video {
            // Video keeps search alongside its pinned quality-preset toolbar.
            // Other Setup pages render the same field above their page title.
            if self.setup_selected != SETUP_TAB_VIDEO && self.setup_selected != SETUP_TAB_PK3 {
                // Package Manager has a dedicated package search spanning both panes.
                let searching = super::settings_search::search_bar(ui);
                ui.add_space(10.0);
                if searching {
                    self.egui_settings_search_results(ui);
                    return;
                }
            }
            match self.setup_selected {
                SETUP_TAB_GAME => self.egui_game_settings(ui),
                SETUP_TAB_MOVEMENT => self.egui_movement_page(ui),
                SETUP_TAB_CAMERA => self.egui_camera_page(ui),
                SETUP_TAB_VIDEO => self.egui_video_page(ui),
                SETUP_TAB_AUDIO => self.egui_audio_page(ui),
                SETUP_TAB_NETWORK => self.egui_network_page(ui),
                SETUP_TAB_INTERFACE => self.egui_interface_page(ui),
                SETUP_TAB_EXTENSIONS => self.egui_extensions_page(ui),
                SETUP_TAB_STREAMER => self.egui_streamer_settings(ui),
                SETUP_TAB_PK3 => self.egui_pk3_manager_page(ui),
                SETUP_TAB_MOD => self.egui_mod_setup_settings(ui),
                _ => unreachable!("setup tab index is bounded by the visible setup tabs"),
            }
            return;
        }

        match self.menu_selected {
            TOP_RESUME => {
                egui::ScrollArea::vertical()
                    .id_salt("jka_join_page")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.egui_resume_page(ui));
            }
            1 => self.egui_server_browser_page(ui),
            TOP_PROFILE => self.egui_profile_studio(ui),
            TOP_CONTROLS => self.egui_controls_page(ui),
            TOP_VOTE => self.egui_vote_page(ui),
            TOP_SCREENSHOT => egui::ScrollArea::vertical().show(ui, |ui| self.egui_photo_capture_page(ui)).inner,
            _ => {}
        }
    }

    // ---------------------------------------------------------- setup rail --

    /// Both the Video rail and the grouped Setup rails use the same clipped
    /// scroll area. The wheel only scrolls the rail when the pointer is over it.
    fn egui_setup_rail_contents(
        root: &mut egui::Ui,
        region_id: &'static str,
        scroll_id: &'static str,
        rail: egui::Rect,
        content: impl FnOnce(&mut egui::Ui),
    ) {
        super::shell_layout::region(root, region_id, rail, |ui| {
            let rect = ui.max_rect();
            ui.painter().rect_filled(rect, egui::CornerRadius::ZERO, theme::RAIL_FILL());
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(rect.right() - 1.0, rect.top()),
                    egui::vec2(1.0, rect.height()),
                ),
                egui::CornerRadius::ZERO,
                theme::LINE(),
            );
            egui::ScrollArea::vertical()
                .id_salt(scroll_id)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width((rect.width() - 1.0).max(1.0));
                    ui.add_space(12.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    content(ui);
                });
        });
    }

    pub(in crate::app::egui_menu) fn egui_setup_section_rail(&mut self, root: &mut egui::Ui) {
        let tab = self.setup_selected;
        let Some(rail) = self.menu_shell(root.ctx()).rail else { return };
        let selected = selected_setup_section(root.ctx(), tab);
        let mut target = None;
        let scroll_id = match tab {
            SETUP_TAB_GAME => "jka_game_rail_scroll",
            SETUP_TAB_AUDIO => "jka_audio_rail_scroll",
            SETUP_TAB_INTERFACE => "jka_interface_rail_scroll",
            _ => "jka_setup_rail_scroll",
        };
        Self::egui_setup_rail_contents(root, "jka_setup_rail", scroll_id, rail, |ui| {
            rail_group(ui, match tab {
                SETUP_TAB_GAME => "GAME",
                SETUP_TAB_AUDIO => "AUDIO",
                SETUP_TAB_INTERFACE => "INTERFACE",
                _ => "SETUP",
            });
            for &(section, label) in setup_sections(tab) {
                if rail_item(ui, label, selected == Some(section)).clicked() {
                    target = Some(section);
                }
            }
        });
        if let Some(section) = target {
            if selected != Some(section) {
                select_setup_section(root.ctx(), section);
                super::settings_search::clear_query(root.ctx());
                self.egui_repaint_requested = true;
                self.publish_ui();
            }
        }
    }

    pub(in crate::app::egui_menu) fn egui_video_rail(&mut self, root: &mut egui::Ui) {
        let mut target = None;
        let Some(rail) = self.menu_shell(root.ctx()).rail else { return };
        Self::egui_setup_rail_contents(root, "jka_video_rail", "jka_video_rail_scroll", rail, |ui| {
            for (title, entries) in [
                ("RENDERING", &VideoSection::RENDERING[..]),
                ("ENVIRONMENT", &VideoSection::ENVIRONMENT[..]),
                ("OPTIMIZATIONS", &VideoSection::OPTIMIZATIONS[..]),
                ("DEBUG", &VideoSection::DEBUG[..]),
            ] {
                rail_group(ui, title);
                for (section, label) in entries.iter().copied() {
                    if rail_item(ui, label, section == self.video_section).clicked() {
                        target = Some(section);
                    }
                }
                ui.add_space(10.0);
            }
        });
        if let Some(section) = target {
            if self.video_section != section {
                self.video_section = section;
                super::settings_search::clear_query(root.ctx());
                self.egui_repaint_requested = true;
                self.publish_ui();
            }
        }
    }

    // --------------------------------------------------------- confirmation --

    /// The post-apply "keep these settings?" countdown. Drawn as its own egui
    /// frame because the rest of the menu is suspended while it is up.
    pub(in crate::app::egui_menu) fn tick_egui_confirmation(&mut self) -> bool {
        if !self.egui_confirmation_active() {
            return false;
        }
        let Some(seconds) = self.video_confirmation_seconds() else {
            return false;
        };
        let Some(window) = self.window.clone() else {
            return false;
        };
        let Some(mut state) = self.egui_state.take() else {
            return false;
        };
        if !self.egui_repaint_requested
            && self.egui_last_frame.elapsed() < Duration::from_millis(33)
        {
            self.egui_state = Some(state);
            return true;
        }

        let raw_input = state.take_egui_input(&window);
        let ctx = self.egui_ctx.clone();
        let mut keep = None;
        let egui::FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            ..
        } = ctx.run_ui(raw_input, |ui| {
            keep = confirmation_dialog(ui.ctx(), seconds);
        });
        state.handle_platform_output(&window, platform_output);
        self.egui_state = Some(state);

        let paint_jobs = ctx.tessellate(shapes, pixels_per_point);
        self.render_command(RenderCommand::SetEgui(Some(EguiRenderData {
            paint_jobs,
            textures_delta,
            pixels_per_point,
            present_token: None,
        })));
        self.egui_renderer_active = true;
        self.egui_repaint_requested = false;
        self.egui_last_frame = Instant::now();

        match keep {
            Some(true) => self.confirm_video_settings(),
            Some(false) => self.revert_video_settings("REJECTED"),
            None => {}
        }
        true
    }
}
