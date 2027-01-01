//! Input.
use crate::app::{
    keybinds, App, Arc, BindKey, CursorGrabMode, DemoViewMode, ElementState, FrontendPage, HashSet,
    Duration, Instant, KeyCode, KeyEvent, MouseButton, OverlayMode, RenderCommand,
};

/// TaystJK samples mouse4/5 every other engine frame. That would run hundreds
/// or thousands of times per second against DinurdoJK's uncapped renderer;
/// approximate its normal 125 FPS cadence using a 16ms monotonic interval.
const MOUSE_REPEAT_INTERVAL: Duration = Duration::from_millis(16);

fn mouse_repeat_enabled(mode: u8, button: u8) -> bool {
    match (mode, button) {
        (1..=2, 4) | (1, 5) => true,
        _ => false,
    }
}

#[cfg(test)]
mod mouse_repeat_tests {
    use super::mouse_repeat_enabled;

    #[test]
    fn matches_taystjk_mouse4_mouse5_modes() {
        assert!(!mouse_repeat_enabled(0, 4));
        assert!(!mouse_repeat_enabled(0, 5));
        assert!(mouse_repeat_enabled(1, 4));
        assert!(mouse_repeat_enabled(1, 5));
        assert!(mouse_repeat_enabled(2, 4));
        assert!(!mouse_repeat_enabled(2, 5));
        assert!(!mouse_repeat_enabled(2, 1));
    }
}

impl App {
    /// Connection/download dialogs are drawn even when the normal gameplay
    /// overlay is None (for example, after a server map change). They must own
    /// the OS pointer just like an ordinary egui menu does.
    pub(in crate::app) fn connection_modal_active(&self) -> bool {
        self.server_password_prompt.is_some()
            || self.missing_map_prompt.is_some()
            || self.demo_missing_map_prompt.is_some()
            || self.live_download.is_some()
            || self.live_join_ui.is_some()
            || self.net.as_ref().is_some_and(|net| {
                net.state() != jka_protocol::session::ConnectionState::Active
                    || self.game_session.as_ref().is_none_or(|session| {
                        session.phase != crate::app::SessionPhase::Playing
                    })
            })
    }

    /// The visible UI pointer is optionally confined to our focused client
    /// area. Turning confinement off (or Alt+Tab, minimize, renderer restart)
    /// releases the OS clip. Gameplay and Studio relative grabs are independent.
    pub(in crate::app) fn sync_visible_cursor_grab(&mut self) {
        if self.captured || self.render_studio.navigation.looking {
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        let size = window.inner_size();
        let should_confine = self.in_confine_cursor
            && self.window_focused
            && !self.renderer_restart_suspended
            && !super::lifecycle::headless()
            && size.width > 0
            && size.height > 0;
        let confined = should_confine
            && window.set_cursor_grab(CursorGrabMode::Confined).is_ok();
        if !confined {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
        }
        self.mouse_grab_mode = if confined { "ui-confined" } else { "none" };
        window.set_cursor_visible(true);
    }

    pub(in crate::app) fn set_capture(&mut self, captured: bool) {
        // A focus regain, left click, or set_overlay(None) must not re-lock the
        // cursor while a map/download modal is open over live gameplay.
        let captured = captured
            && !self.renderer_restart_suspended
            && self.video_confirmation.is_none()
            && self.native_dialog.view.is_none()
            && self.pending_video_confirmation.is_none()
            && !super::lifecycle::headless()
            && matches!(self.overlay, OverlayMode::None | OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial)
            && self.window_focused
            && !self.connection_modal_active()
            && !self.scoreboard_cursor_active();
        if !captured {
            self.noclip_primary_down = false;
            self.noclip_alt_down = false;
        }
        if self.captured == captured {
            // A focus change or egui pass can alter the OS cursor state even
            // when the gameplay-capture flag itself has not changed.
            if captured {
                if let Some(window) = &self.window { window.set_cursor_visible(false); }
            } else {
                self.sync_visible_cursor_grab();
            }
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        if captured {
            // On Windows a Locked grab starts at the current *screen* cursor
            // position. After Alt+Tab (particularly to another monitor), that
            // position can be outside our client rect and the subsequent click
            // goes to the other monitor. Move inside BEFORE the grab, regardless
            // of windowed / borderless / Vulkan exclusive fullscreen. Doing
            // this at the capture transition also covers non-focus restore
            // paths (menus, mouse re-entry, and display-mode transitions).
            let size = window.inner_size();
            if size.width > 0 && size.height > 0 {
                let center = crate::app::PhysicalPosition::new(
                    (size.width / 2) as i32,
                    (size.height / 2) as i32,
                );
                if let Err(error) = window.set_cursor_position(center) {
                    eprintln!("Mouse capture: cursor recenter failed: {error}");
                }
            }
            let grab_mode = if window.set_cursor_grab(CursorGrabMode::Locked).is_ok() {
                Some("locked")
            } else if window.set_cursor_grab(CursorGrabMode::Confined).is_ok() {
                Some("confined")
            } else {
                None
            };
            if let Some(grab_mode) = grab_mode {
                window.set_cursor_visible(false);
                self.captured = true;
                self.mouse_grab_mode = grab_mode;
            } else if matches!(self.overlay, OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial) {
                // No cursor even if the platform cannot lock/confine it; raw
                // motion still drives the wheel while the window has focus.
                window.set_cursor_visible(false);
                self.captured = true;
                self.mouse_grab_mode = "none";
            } else {
                self.captured = false;
                self.mouse_grab_mode = "none";
                self.sync_visible_cursor_grab();
            }
        } else {
            self.captured = false;
            self.sync_visible_cursor_grab();
        }
    }

    /// OpenJK/TaystJK `in_restart` equivalent for Winit's persistent input backend.
    /// SDL's IN_Shutdown/IN_Init becomes an unconditional native cursor release,
    /// an input-state reset, then a fresh grab when the active input owner wants
    /// one. The Winit event loop itself must not be destroyed or recreated here.
    pub(in crate::app) fn restart_input_subsystem(&mut self) {
        // Studio's free-look acquires its cursor separately from gameplay.
        // Release that ownership before touching the underlying window.
        let studio_looking = self.render_studio.navigation.looking;
        if studio_looking {
            self.set_studio_mouse_look(false);
        }

        // Don't rely on `self.captured`: recovering from an OS grab that is out
        // of sync with our cached flag is one reason to run in_restart.
        if let Some(window) = self.window.as_ref() {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            window.set_cursor_visible(true);
        }
        self.captured = false;
        self.mouse_grab_mode = "none";

        // Key_ClearStates / IN_Shutdown: clear every held owner, including
        // manually issued +commands and synthesized input sources. Releasing
        // only physical key binds would leave those kbuttons stuck.
        let was_scores = self.scores_showing;
        let was_demo_modifier = self.live_buttons.contains("+speed");
        let was_zoomed = self.live_buttons.contains("+zoom");
        self.keys.clear();
        self.mouse_buttons_down.clear();
        self.mouse_repeat_next = [None; 2];
        self.demo_walk_pressed_at = None;
        self.demo_walk_used = false;
        self.demo_previous_held.clear();
        self.modifiers = Default::default();
        self.live_buttons.clear();
        self.live_button_sources.clear();
        self.sync_button_transitions(was_scores, was_demo_modifier, was_zoomed);
        self.live_input.cancel_pending_actions();
        self.last_mouse_motion_at = None;
        self.last_simulated_mouse_input = None;
        self.render_studio.navigation.raw_delta = [0.0; 2];
        self.japro_flipkick_moveup = false;
        if let Some(player) = self.local_server.as_mut() {
            // Drop unsent solo input pulses without resetting the player/map.
            player.pause();
        }

        // IN_Init: let the current input owner restore capture. Executing the
        // command in the console/menu must NOT grab the cursor behind the UI.
        if studio_looking {
            self.set_studio_mouse_look(true);
        } else if self.demo_playback_active() {
            self.sync_demo_camera_capture();
        } else {
            self.set_capture(true);
        }
        self.push_console_line("^2in_restart:^7 input restarted".to_owned());
    }

    /// Enter the single Profile experience. Both front-end and in-game routes
    /// use this same initialization; studio/old tab names are command aliases.
    pub(in crate::app) fn open_profile_studio(&mut self, tab: Option<&str>) {
        self.profile_selected_section = match tab {
            Some("emotes") => 5,
            Some("force") => 2,
            Some("visibility") | Some("cosmetics") => 1, // Legacy routes now open Look.
            _ => 1, // Look includes sabers and the player name.
        };
        self.profile_studio_started = Instant::now();
        self.profile_studio_last_frame = Instant::now();
        self.profile_studio_spin_velocity = 0.0;
        self.profile_studio_camera = super::ProfileStudioCamera::default();
        self.profile_preview_yaw = 180.0;
        self.profile_preview_zoom = 1.0;
        self.profile_studio_head_look = [0.0; 2];
        self.profile_studio_world_anchors = [None; 5];
        self.profile_studio_cosmetic_group = 0;
        self.profile_preview_key = None;
        self.begin_asset_preview_player_presenter();
    }

    pub(in crate::app) fn sync_profile_preview_mode(&mut self, active: bool) {
        // A stage emote_gallery owns the isolated preview until it finishes.
        let active = active || self.emote_gallery_camera().is_some();
        if self.profile_preview_active == active {
            return;
        }
        // Only commit a selected model when the entire Profile menu closes,
        // not while clicking tiles, switching Profile sections, or pressing APPLY.
        // This route is shared by ESC, Back, top-level tabs, and uipage.
        if !active {
            crate::emotes::stop();
            self.menu_emote_sound = None;
            if let Some(model) = self.profile_model_staged.take() {
                if !model.eq_ignore_ascii_case(&self.solo_client_info.model_cvar()) {
                    if let Err(error) = self.set_console_cvar("model", &model) {
                        self.console_status = error;
                    }
                }
            }
            // TaystJK's Force menu runs `uiScript setForce same` on close;
            // closing Profile likewise applies edits not yet sent by APPLY.
            if self.profile_has_pending_changes() {
                self.apply_profile_changes();
            }
        }
        self.profile_preview_active = active;
        if active {
            self.profile_name_input = self.network.name.clone();
            self.profile_preview_started = Instant::now();
        }
        self.profile_force_preview_pending = None;
        self.profile_force_preview_active = None;
        self.profile_force_preview_started = Instant::now();
        self.profile_preview_key = None;
        self.asset_preview_viewport_key = None;
        self.render_command(RenderCommand::SetAssetPreviewMode(active));
        self.render_command(RenderCommand::SetAssetPreviewViewport(None));
        if !active {
            self.set_studio_mouse_look(false);
            self.render_studio.navigation.selected = false;
            self.profile_dynamic_models = Arc::new(Vec::new());
        }
    }

    pub(in crate::app) fn set_overlay(&mut self, overlay: OverlayMode) {
        let previous_overlay = self.overlay;
        if previous_overlay == OverlayMode::Chat && overlay != OverlayMode::Chat {
            self.cancel_outgoing_chat_translation();
            self.chat_translation.outgoing_menu = false;
            self.chat_emoji_picker.open = false;
        }
        if previous_overlay != overlay {
            self.set_studio_mouse_look(false);
            self.render_studio.navigation.selected = false;
        }
        let leaving_console =
            self.overlay == OverlayMode::Console && overlay != OverlayMode::Console;
        let toggling_console = self.overlay != overlay
            && (self.overlay == OverlayMode::Console || overlay == OverlayMode::Console);
        // TaystJK Con_ToggleConsole_f calls Con_ClearNotify before changing the
        // console catcher, so console command/output rows do not leak back onto
        // gameplay after opening or closing the solid console.
        if toggling_console {
            self.console_scroll_drag = None;
            self.console_notify.clear();
            self.last_console_notify_refresh = Instant::now();
        }
        // Opening a wheel/menu during a drag must commit and release the mouse
        // transaction before the overlay consumes the physical button-up.
        if previous_overlay == OverlayMode::None && overlay != OverlayMode::None {
            if let Some(button) = self.model_placement.editor_mouse_owned {
                self.placement_release_drag(button);
            }
            self.model_placement.rotating = false;
            self.model_placement.preview_rotation = None;
        }
        // Closing an asset browser without picking an asset resumes edit mode.
        if overlay == OverlayMode::None
            && matches!(previous_overlay, OverlayMode::ModelPicker | OverlayMode::BmodelPicker)
            && self.model_placement.edit_mode {
            self.model_placement.active = true;
            if !self.model_placement.editor_placing {
                self.model_placement.kind = super::egui_model_placement::PlacementKind::Md3;
            }
        }
        self.overlay = overlay;
        #[cfg(windows)]
        super::alt_codes::set_enabled(matches!(overlay, OverlayMode::Chat | OverlayMode::Console));
        // Console is a temporary input/paint layer over its originating menu.
        // It must not close Profile (which clears the isolated character stage
        // and commits staged model changes), only the menu's actual exit does.
        if overlay != OverlayMode::Console {
            self.sync_profile_preview_mode(
                self.overlay == OverlayMode::Game
                    && if self.front_end {
                        matches!(self.frontend_page, FrontendPage::Profile | FrontendPage::RenderStudio)
                    } else {
                        self.menu_selected == 2
                    },
            );
        }
        self.egui_repaint_requested = true;
        if leaving_console {
            self.console_input.clear();
            self.console_cursor = 0;
            self.console_suggest_origin = None;
            self.console_suggest_picked = false;
            self.clear_console_input_selection();
            self.console_input_last_click = None;
            self.console_input_click_count = 0;
            self.console_input_focused = true;
            self.console_history_index = None;
        }
        if overlay != OverlayMode::Console {
            self.console_search_open = false;
        }
        self.last_mouse_motion_at = None;
        // The wheel is a non-modal overlay over gameplay: opening/closing it
        // must not clear physical keys, release +movement sources, reset the
        // solo command clock, or interrupt a locally held movement key.
        let wheel_gameplay_transition = matches!(
            (previous_overlay, overlay),
            (OverlayMode::None, OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial)
                | (OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial, OverlayMode::None)
        );
        if !wheel_gameplay_transition {
            if let Some(player) = &mut self.local_server {
                player.pause();
            }
        }
        if wheel_gameplay_transition {
            if matches!(overlay, OverlayMode::DevRadial | OverlayMode::EmoteRadial | OverlayMode::ForceRadial) {
                self.set_capture(true);
            } else if self.demo_playback_active() {
                self.sync_demo_camera_capture();
            } else {
                self.set_capture(true);
            }
        } else if overlay != OverlayMode::None {
            // Equivalent to TaystJK Key_ClearStates: menus/console must not
            // leave a gameplay kbutton latched if its physical release is
            // consumed by UI input routing.
            self.release_all_pressed_bindings();
            self.spearfishing.drop_held_input();
            // The rod stays out under chat, console and VGS, so clear its holds too.
            if matches!(overlay, OverlayMode::Chat | OverlayMode::Console | OverlayMode::Vgs) {
                self.fishing_context_keys.clear();
                self.fishing.drop_held_input();
            }
            self.keys.clear();
            self.movement_keys.clear();
            self.mouse_buttons_down.clear();
            self.mouse_repeat_next = [None; 2];
            self.noclip_primary_down = false;
            self.noclip_alt_down = false;
            self.set_capture(false);
        } else if self.demo_playback_active() {
            self.sync_demo_camera_capture();
        } else {
            self.set_capture(true);
        }
        self.publish_ui();
    }

    /// Open or close the `/dev` wheel without losing the overlay that owned
    /// input before it. When invoked in the console, return to what was under
    /// the console, not the console itself.
    pub(in crate::app) fn toggle_dev_radial(&mut self) {
        if self.overlay == OverlayMode::DevRadial {
            self.close_dev_radial();
            return;
        }
        // The Dev bind acts as a Back key while either inspection screen is
        // open. It dismisses that screen without opening a wheel underneath.
        match self.overlay {
            OverlayMode::Trace => {
                self.close_trace_overlay();
                return;
            }
            OverlayMode::EntityGraph | OverlayMode::ShaderRemap | OverlayMode::ModelPicker | OverlayMode::BmodelPicker | OverlayMode::MapMods => {
                self.set_overlay(OverlayMode::None);
                return;
            }
            _ => {}
        }
        self.dev_radial_return_overlay = if self.overlay == OverlayMode::Console {
            self.overlay_after_console()
        } else {
            self.overlay
        };
        // Keep Trace selected on open without letting a one-count mouse
        // twitch swing the wheel to a different sector. This is a virtual
        // stick anchor, not a visible cursor or an input dead zone.
        self.dev_radial_offset = [0.0, -0.28];
        self.set_overlay(OverlayMode::DevRadial);
        // Also capture when invoked from the console/menu, where a normal
        // overlay transition intentionally released gameplay input.
        self.set_capture(true);
    }

    pub(in crate::app) fn close_dev_radial(&mut self) {
        self.set_overlay(self.dev_radial_return_overlay);
    }

    pub(in crate::app) fn controls_page_active(&self) -> bool {
        self.overlay == OverlayMode::Game
            && if self.front_end {
                self.frontend_page == FrontendPage::Controls
            } else {
                self.menu_selected == 3
            }
    }

    pub(in crate::app) fn overlay_after_console(&self) -> OverlayMode {
        if self.front_end && self.overlay_before_console == OverlayMode::None {
            OverlayMode::Game
        } else {
            self.overlay_before_console
        }
    }

    pub(in crate::app) fn frontend_back(&mut self) {
        if self.frontend_quit_confirmation {
            self.frontend_quit_confirmation = false;
            return;
        }
        if !self.front_end {
            return;
        }
        if self.overlay == OverlayMode::Video {
            self.frontend_page = FrontendPage::Main;
            self.set_overlay(OverlayMode::Game);
            return;
        }
        if self.frontend_page == FrontendPage::Profile {
            self.sync_profile_preview_mode(false);
        } else if self.frontend_page == FrontendPage::RenderStudio {
            self.set_studio_mouse_look(false);
            self.render_studio.navigation.selected = false;
            self.cancel_render_studio_export();
            self.studio_cfg_exit();
            self.sync_profile_preview_mode(false);
            self.render_command(RenderCommand::SetAssetPreviewBackground(None));
            self.profile_background_requested = None;
        } else if self.frontend_page == FrontendPage::AssetViewer {
            self.render_command(RenderCommand::SetAssetPreviewMode(false));
            self.render_command(RenderCommand::SetAssetPreviewViewport(None));
            self.asset_preview_viewport_key = None;
            self.clear_asset_preview_runtime();
        }
        self.frontend_page = match self.frontend_page {
            FrontendPage::Main => FrontendPage::Main,
            FrontendPage::Play
            | FrontendPage::Profile
            | FrontendPage::Controls
            | FrontendPage::ChatLogs
            | FrontendPage::DeveloperTools
            | FrontendPage::Screenshots => FrontendPage::Main,
            FrontendPage::ServerBrowser | FrontendPage::SoloGame | FrontendPage::PlayDemo => {
                FrontendPage::Play
            }
            FrontendPage::AssetViewer | FrontendPage::MapViewer | FrontendPage::RenderStudio => FrontendPage::DeveloperTools,
        };
        self.egui_repaint_requested = true;
        self.publish_ui();
    }

    pub(in crate::app) fn mark_config_dirty(&mut self) {
        self.config_dirty = true;
        self.last_config_write = Instant::now();
        // Profile editor and console setters update VideoSettings directly,
        // not NetworkSettings. Detect just this small quantized body snapshot
        // so unrelated rendering changes do not spam userinfo sends.
        let body = crate::profile_wire::BodyWire::from_tuning(self.current_profile_tuning());
        if self.last_profile_wire.as_ref() != Some(&body) {
            self.last_profile_wire = Some(body);
            match self.sync_packed_body_cvar() {
                Ok(()) => self.request_userinfo_send(),
                Err(error) => self.push_console_error(error),
            }
        }
    }

    pub(in crate::app) fn refresh_bound_state(&mut self) {
        let mut movement_keys = HashSet::with_capacity(8);
        for command in &self.live_buttons {
            match command.as_str() {
                "+forward" => {
                    movement_keys.insert(KeyCode::KeyW);
                }
                "+back" => {
                    movement_keys.insert(KeyCode::KeyS);
                }
                "+moveleft" => {
                    movement_keys.insert(KeyCode::KeyA);
                }
                "+moveright" => {
                    movement_keys.insert(KeyCode::KeyD);
                }
                "+moveup" => {
                    movement_keys.insert(KeyCode::Space);
                }
                "+movedown" => {
                    movement_keys.insert(KeyCode::ControlLeft);
                }
                "+speed" => {
                    movement_keys.insert(KeyCode::ShiftLeft);
                }
                _ => {}
            }
        }
        self.movement_keys = movement_keys;
        self.noclip_primary_down = self.live_buttons.contains("+attack");
        self.noclip_alt_down = self.live_buttons.contains("+altattack");
        self.scores_showing = self.live_buttons.contains("+scores");
    }

    fn sync_button_transitions(
        &mut self,
        was_scores_showing: bool,
        was_demo_ui_modifier: bool,
        was_zoomed: bool,
    ) {
        let is_zoomed = self.live_buttons.contains("+zoom");
        if is_zoomed != was_zoomed {
            // TaystJK CG_ZoomDown_f / CG_ZoomUp_f record cg.zoomTime when the
            // held +zoom state changes; keep the same transition epoch here.
            self.japro_zoom_transition_at = Some(Instant::now());
        }
        self.refresh_bound_state();
        if self.demo_playback_active()
            && was_demo_ui_modifier != self.live_buttons.contains("+speed")
        {
            self.sync_demo_camera_capture();
        }
        // Releasing the scores key does not close cursor mode: a double tap
        // pins the board until Escape or another tap.
        if self.scores_showing && !was_scores_showing {
            self.scoreboard_scores_press();
            // TaystJK's CG_ScoresDown_f does not send `score` or clear the
            // cached board during demo playback. Rebuild from the demo index;
            // live play keeps the normal ~2 second score request cadence.
            if !self.refresh_demo_scoreboard(Instant::now()) {
                self.request_scores_if_due(true);
            }
        }
        if self.scores_showing != was_scores_showing {
            self.publish_ui();
        }
    }

    /// Port of TaystJK/OpenJK IN_KeyDown/IN_KeyUp ownership semantics. The
    /// command buffer supplies an internal `@bind:<key>` source for physical
    /// binds; commands typed manually have no source and `-foo` clears all
    /// sources, matching IN_KeyUp's console-un-sticking behavior.
    pub(in crate::app) fn execute_input_button_command(&mut self, command: &str) -> bool {
        let mut words = command.split_whitespace();
        let Some(raw_verb) = words.next() else {
            return false;
        };
        let verb = raw_verb.to_ascii_lowercase();
        let Some(stem) = verb.strip_prefix('+').or_else(|| verb.strip_prefix('-')) else {
            return false;
        };
        if !keybinds::is_supported_button_stem(stem) {
            return false;
        }
        let is_down = verb.starts_with('+');
        let plus_verb = format!("+{stem}");
        let source = words
            .find(|word| word.starts_with("@bind:"))
            .map(str::to_owned);

        if self.fishing_button(&plus_verb, is_down, source.clone()) { return true; }
        if self.spearfishing_button(&plus_verb, is_down, source.clone()) { return true; }

        // TaystJK CG_ZoomDown/Up: while Disruptor alternate singlefire
        // is selected, +zoom is a held altattack, not an FOV change.
        if plus_verb == "+zoom" {
            let redirect_source = format!("@bind:disruptorzoom:{}", source.as_deref().unwrap_or("@manual"));
            if !is_down {
                self.execute_input_button_command(&format!("-altattack {redirect_source}"));
            } else if self.live_input.single_fire_alt
                && self.current_player_state().and_then(|ps| ps.field_i32("weapon")) == Some(6)
            {
                self.execute_input_button_command(&format!("+altattack {redirect_source}"));
                return true;
            }
        }

        // Demo mouse attack bindings are POV controls in this client. Keep the
        // behavior, but execute it at Cbuf time so `wait` also orders it.
        if self.demo_playback_active() && is_down {
            let follow_direction = if plus_verb == "+attack"
                && !self.bindings.demo_has_override("demo_next") {
                Some(1)
            } else if plus_verb == "+altattack"
                && !self.bindings.demo_has_override("demo_previous")
                && self.demo_view_mode != DemoViewMode::Free {
                Some(-1)
            } else {
                None
            };
            if let Some(direction) = follow_direction {
                if !self.live_buttons.contains("+speed") {
                    self.cycle_demo_follow(direction);
                }
                return true;
            }
        }

        let was_scores_showing = self.scores_showing;
        let was_demo_ui_modifier = self.live_buttons.contains("+speed");
        let was_zoomed = self.live_buttons.contains("+zoom");
        let was_active = self.live_buttons.contains(&plus_verb);

        if is_down {
            let source = source.unwrap_or_else(|| "@manual".to_owned());
            let inserted = self
                .live_button_sources
                .entry(plus_verb.clone())
                .or_default()
                .insert(source);
            if !inserted {
                return true;
            }
            if !was_active {
                self.live_buttons.insert(plus_verb.clone());
                crate::audio::latency::note_press();
                // IN_KeyDown wasPressed: a tap shorter than a frame still fires.
                self.live_input.note_pressed(&plus_verb);
                self.live_input.note_movement_button_press(&plus_verb);
                if let Some(player) = &mut self.local_server {
                    if let Some(key) = keybinds::canonical_movement_key(&plus_verb) {
                        player.note_movement_key_press(key);
                    }
                }
                if plus_verb == "+moveup"
                    && !self.bindings.demo_has_override("demo_freecam")
                    && self.demo_playback_active()
                    && self.demo_view_mode != DemoViewMode::Free
                {
                    self.enter_demo_free_view();
                }
            }
            if plus_verb == "+speed" && self.demo_playback_active()
                && !self.bindings.demo_has_override("demo_pause") && !was_active {
                self.demo_walk_pressed_at = Some(Instant::now());
                self.demo_walk_used = false;
            }
        } else if let Some(source) = source {
            let mut remove_entry = false;
            if let Some(sources) = self.live_button_sources.get_mut(&plus_verb) {
                sources.remove(&source);
                remove_entry = sources.is_empty();
            }
            if remove_entry {
                self.live_button_sources.remove(&plus_verb);
                self.live_buttons.remove(&plus_verb);
            }
        } else {
            // TaystJK IN_KeyUp with no key argument is an explicit unstick.
            self.live_button_sources.remove(&plus_verb);
            self.live_buttons.remove(&plus_verb);
        }

        // Walk's inherited demo Pause action is a *tap*, not a hold. This
        // shares the physical Walk binding with the existing hold-to-show-UI
        // behavior without making UI clicks unexpectedly pause the movie.
        let pause_tap = !is_down && plus_verb == "+speed" && was_active
            && !self.live_buttons.contains("+speed") && self.demo_playback_active()
            && !self.bindings.demo_has_override("demo_pause")
            && !self.demo_walk_used
            && self.demo_walk_pressed_at.take().is_some_and(|start|
                start.elapsed().as_millis() <= 230);
        if !is_down && plus_verb == "+speed" {
            self.demo_walk_pressed_at = None;
            self.demo_walk_used = false;
        }
        self.sync_button_transitions(was_scores_showing, was_demo_ui_modifier, was_zoomed);
        if pause_tap { self.toggle_demo_pause_ui(); }
        true
    }

    /// TaystJK CG_SingleFireDown/Up, CG_NorollDown/Up, and CG_GrappleDown/Up.
    /// All synthesized held buttons use separate bind owners so releasing a
    /// helper cannot release the player's actual attack/crouch/use key.
    pub(in crate::app) fn tayst_special_button(&mut self, command: &str) {
        let mut parts = command.split_whitespace();
        let Some(verb) = parts.next() else { return; };
        let verb = verb.to_ascii_lowercase();
        let source = parts.find(|part| part.starts_with("@bind:"))
            .unwrap_or("@manual");
        let kind = verb.trim_start_matches(['+', '-']);
        let owner = format!("@bind:{kind}:{source}");
        let down = verb.starts_with('+');
        match kind {
            "singlefire" => {
                if down {
                    let ps = self.current_player_state();
                    let disruptor = ps.and_then(|ps| ps.field_i32("weapon")) == Some(6);
                    let dead = ps.is_some_and(|ps| ps.stats[0] <= 0);
                    let button = if self.live_input.single_fire_alt && !disruptor && !dead {
                        "+altattack"
                    } else {
                        "+attack"
                    };
                    self.execute_input_button_command(&format!("{button} {owner}"));
                } else {
                    self.execute_input_button_command(&format!("-attack {owner}"));
                    self.execute_input_button_command(&format!("-altattack {owner}"));
                }
            }
            "duck" => {
                let restricted = self.japro_do_restricted() || self.japro_do_race_restricted();
                let commands = if down {
                    if restricted {
                        vec![format!("+speed {owner}"), "wait 2".into(),
                             "-moveup".into(), format!("+movedown {owner}"),
                             format!("-speed {owner}")]
                    } else {
                        vec![format!("+speed {owner}"), "-moveup".into(),
                             "wait 1".into(), format!("+movedown {owner}"),
                             format!("-speed {owner}")]
                    }
                } else if restricted {
                    vec![format!("-movedown {owner}"), format!("-speed {owner}")]
                } else {
                    vec!["wait 1".into(), format!("-movedown {owner}"),
                         format!("-speed {owner}")]
                };
                self.insert_console_commands_front(commands);
            }
            "grapple" => {
                self.execute_input_button_command(&format!("{}button12 {owner}", if down { "+" } else { "-" }));
                if !down && self.active_server_mod() == crate::net::mod_support::ServerMod::Japlus {
                    // JA+ release intentionally sends a brief USE pulse.
                    self.insert_console_commands_front(vec![
                        format!("+use {owner}"), "wait 1".into(), format!("-use {owner}"),
                    ]);
                }
            }
            _ => {}
        }
    }

    /// TaystJK CG_Lowjump_f: one cg frame of +moveup, or a two-frame
    /// legacy wait sequence on jaPRO race / RESTRICT_DO servers.
    pub(in crate::app) fn tayst_lowjump(&mut self) {
        let frames = if self.japro_do_restricted() || self.japro_do_race_restricted() { 2 } else { 1 };
        self.insert_console_commands_front(vec![
            "+moveup @bind:lowjump".into(), format!("wait {frames}"),
            "-moveup @bind:lowjump".into(),
        ]);
    }

    /// CG_ToggleSingleFire_f redirects a currently held singlefire binding
    /// to the other fire button without stealing independently held buttons.
    pub(in crate::app) fn redirect_held_singlefire(&mut self) {
        let sources = ["+attack", "+altattack"].into_iter()
            .filter_map(|button| self.live_button_sources.get(button))
            .flat_map(|owners| owners.iter())
            .filter(|source| source.starts_with("@bind:singlefire:"))
            .cloned()
            .collect::<std::collections::HashSet<_>>();
        let disruptor = self.current_player_state()
            .and_then(|ps| ps.field_i32("weapon")) == Some(6);
        let dead = self.current_player_state().is_some_and(|ps| ps.stats[0] <= 0);
        let next = if self.live_input.single_fire_alt && !disruptor && !dead {
            "+altattack"
        } else { "+attack" };
        for source in sources {
            self.execute_input_button_command(&format!("-attack {source}"));
            self.execute_input_button_command(&format!("-altattack {source}"));
            self.execute_input_button_command(&format!("{next} {source}"));
        }
    }

    /// Whether `code` is currently bound to the `trace` command, so
    /// `route_egui_window_event` can let it fall through to the raw keybind
    /// dispatch instead of being swallowed as "a menu is open" input while
    /// the Trace popup is up — the same key needs to close it again.
    pub(in crate::app) fn key_bound_to_trace(&self, code: KeyCode) -> bool {
        self.bindings
            .get_resolved(
                keybinds::bind_key_for_code(code),
                self.spectator_binding_context(),
            )
            .is_some_and(|binding| keybinds::binding_contains_command(binding, "trace"))
    }

    /// `/emote` uses precisely the same press/release treatment as `/dev`.
    pub(in crate::app) fn toggle_emote_radial(&mut self) {
        if self.overlay == OverlayMode::EmoteRadial {
            self.close_emote_radial();
            return;
        }
        self.dev_radial_return_overlay = if self.overlay == OverlayMode::Console {
            self.overlay_after_console()
        } else {
            self.overlay
        };
        self.emote_radial_category = None;
        self.emote_radial_search = Default::default();
        self.dev_radial_offset = [0.0, -0.28];
        self.set_overlay(OverlayMode::EmoteRadial);
        self.set_capture(true);
    }

    pub(in crate::app) fn close_emote_radial(&mut self) {
        self.emote_radial_category = None;
        self.emote_radial_search = Default::default();
        self.set_overlay(self.dev_radial_return_overlay);
    }

    /// Tab toggles between the nonmodal, mouse-captured wheel and a pinned,
    /// text-focused browser. In search mode nothing typed goes to game binds.
    pub(in crate::app) fn toggle_emote_radial_search(&mut self) {
        if self.overlay != OverlayMode::EmoteRadial { return; }
        if self.emote_radial_search.pinned {
            self.emote_radial_search.pinned = false;
            self.set_capture(true);
        } else {
            // Unlatch held +movement, attack and spectator inputs before
            // switching to the text-input owner; never leave a ghost key held.
            self.release_all_pressed_bindings();
            self.keys.clear();
            self.movement_keys.clear();
            self.mouse_buttons_down.clear();
            self.mouse_repeat_next = [None; 2];
            self.emote_radial_search.pinned = true;
            self.emote_radial_search.request_focus = true;
            self.emote_radial_search.selection = 0;
            self.emote_radial_search.scroll_to_selection = true;
            self.set_capture(false);
        }
        self.egui_repaint_requested = true;
    }

    pub(in crate::app) fn key_bound_to_emote(&self, code: KeyCode) -> bool {
        self.bindings
            .get_resolved(keybinds::bind_key_for_code(code), self.spectator_binding_context())
            .is_some_and(|binding| keybinds::binding_contains_command(binding, "emote"))
    }

    pub(in crate::app) fn mouse_button_bound_to_emote(&self, button: MouseButton) -> bool {
        let number = match button {
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 3,
            MouseButton::Back => 4,
            MouseButton::Forward => 5,
            _ => return false,
        };
        self.bindings
            .get_resolved(BindKey::Mouse(number), self.spectator_binding_context())
            .is_some_and(|binding| keybinds::binding_contains_command(binding, "emote"))
    }

    /// The same key used to open `/dev` must be able to close it while egui
    /// owns the cursor; see `route_egui_window_event` and raw key dispatch.
    pub(in crate::app) fn key_bound_to_dev(&self, code: KeyCode) -> bool {
        self.bindings
            .get_resolved(
                keybinds::bind_key_for_code(code),
                self.spectator_binding_context(),
            )
            .is_some_and(|binding| keybinds::binding_contains_command(binding, "dev"))
    }

    /// Dev can also be bound to a mouse button; its *release* must not
    /// disappear into egui's normal button swallowing path.
    pub(in crate::app) fn mouse_button_bound_to_dev(&self, button: MouseButton) -> bool {
        let number = match button {
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 3,
            MouseButton::Back => 4,
            MouseButton::Forward => 5,
            _ => return false,
        };
        self.bindings
            .get_resolved(BindKey::Mouse(number), self.spectator_binding_context())
            .is_some_and(|binding| keybinds::binding_contains_command(binding, "dev"))
    }

    /// Keep held gameplay buttons responsive while the wheel is up. Unlike
    /// ordinary key dispatch, only '+' commands are allowed here: typing a
    /// non-button command while inspecting a wheel must not open another UI
    /// or activate an unintended tool.
    pub(in crate::app) fn handle_dev_wheel_gameplay_key(
        &mut self,
        code: KeyCode,
        state: ElementState,
        repeat: bool,
    ) {
        let key = keybinds::bind_key_for_code(code);
        if state == ElementState::Released {
            self.keys.remove(&code);
            self.execute_binding_release_from(key, BindKey::Keyboard(code));
            return;
        }
        self.keys.insert(code);
        if repeat {
            return;
        }
        let Some(binding) = self
            .bindings
            .get_resolved(key, self.spectator_binding_context())
            .map(str::to_owned)
        else {
            return;
        };
        let source = format!("@bind:key:{code:?}");
        let presses = keybinds::split_binding_commands(&binding)
            .into_iter()
            .filter(|command| {
                command.split_whitespace().next().is_some_and(|verb| verb.starts_with('+'))
            })
            .map(|command| format!("{command} {source}"))
            .collect();
        self.append_console_commands(presses);
    }

    pub(in crate::app) fn execute_binding_press(&mut self, key: BindKey) {
        self.execute_binding_press_from(key, key);
    }

    /// Demo-only actions replace this physical key's gameplay binding only
    /// during demo playback; an absent override inherits the regular binding.
    fn handle_demo_override(&mut self, key: BindKey, down: bool) -> bool {
        if !self.demo_playback_active() { return false; }
        let Some(command) = self.bindings.get_demo(key).map(str::to_owned) else { return false; };
        match command.as_str() {
            "demo_pause" if down => self.toggle_demo_pause_ui(),
            "demo_next" if down => {
                if !self.live_buttons.contains("+speed") { self.cycle_demo_follow(1); }
            }
            "demo_previous" => {
                if down {
                    if self.demo_previous_held.insert(key)
                        && self.demo_view_mode != DemoViewMode::Free
                        && !self.live_buttons.contains("+speed") {
                        self.cycle_demo_follow(-1);
                    }
                } else {
                    self.demo_previous_held.remove(&key);
                }
            }
            "demo_camera" if down && self.demo_view_mode != DemoViewMode::Free => {
                let next = (self.spectator_camera.mode.as_i32() + 1) % 3;
                let _ = self.set_console_cvar("cg_thirdPerson", &next.to_string());
            }
            "demo_freecam" if down && self.demo_view_mode != DemoViewMode::Free => {
                self.enter_demo_free_view();
            }
            _ => {}
        }
        true
    }

    pub(in crate::app) fn execute_binding_press_from(
        &mut self,
        key: BindKey,
        source_key: BindKey,
    ) {
        self.execute_binding_down_from(key, source_key, false);
    }

    /// OS autorepeat / held-mouse repeat. Plain commands execute again just as
    /// in TaystJK; kbuttons keep their original down source until key-up.
    pub(in crate::app) fn execute_binding_repeat_from(
        &mut self,
        key: BindKey,
        source_key: BindKey,
    ) {
        self.execute_binding_down_from(key, source_key, true);
    }

    // Preserve the physical key as the kbutton owner even when lookup resolves a logical bind.
    fn resolved_binding_with_source(&self, key: BindKey, source_key: BindKey) -> Option<(String, String)> {
        let spectator_context = self.spectator_binding_context();
        let binding = self.bindings.get_resolved(key, spectator_context)?.to_owned();
        let source = match source_key {
            BindKey::Keyboard(code) => format!("@bind:key:{code:?}"),
            _ => format!("@bind:{}", keybinds::key_name(source_key)),
        };
        Some((binding, source))
    }

    fn execute_binding_down_from(&mut self, key: BindKey, source_key: BindKey, repeat: bool) {
        // The equip/stow bind is an escape hatch even if its key also has a
        // fishing-context override. Never toggle repeatedly on OS autorepeat.
        let fishing_toggle = self.bindings.get_resolved(key, self.spectator_binding_context())
            .is_some_and(|binding| binding.trim().eq_ignore_ascii_case("fishing"));
        if fishing_toggle {
            if !repeat && !self.fishing_context_keys.contains_key(&source_key) {
                self.append_console_commands(vec!["fishing".to_owned()]);
            }
            return;
        }
        // Inventory is a normal bind, available with the rod stowed too.
        if self.bindings.get_resolved(key,self.spectator_binding_context())
            .is_some_and(|b|b.trim().eq_ignore_ascii_case("fish_inventory")) {
            if !repeat {self.toggle_fish_inventory();}
            return;
        }
        if self.fishing_context_press(key,source_key,repeat){return;}
        // Demo command overrides are application actions, not repeatable binds.
        if repeat && self.demo_playback_active() && self.bindings.get_demo(key).is_some() {
            return;
        }
        if !repeat && self.handle_demo_override(key, true) { return; }
        let Some((binding, source)) = self.resolved_binding_with_source(key, source_key) else {
            return;
        };
        let mut buffered = Vec::new();
        for command in keybinds::split_binding_commands(&binding) {
            if self.demo_playback_active()
                && self.bindings.demo_has_override("demo_camera")
                && command.eq_ignore_ascii_case("toggle cg_thirdPerson 0 1 2") {
                continue;
            }
            let verb = command.split_whitespace().next().unwrap_or("");
            if verb.starts_with('+') {
                if !repeat { buffered.push(format!("{command} {source}")); }
            } else {
                buffered.push(command.to_owned());
            }
        }
        // TaystJK CL_ParseBinding appends the complete bind to Cbuf, including
        // +commands. That ordering is what makes `+speed; wait 2; +movedown`
        // activate crouch only after the wait has elapsed.
        self.append_console_commands(buffered);
    }

    /// Drive mouse4/5 repetition from elapsed real time, not renderer frames.
    /// Only genuine held buttons that currently belong to gameplay may repeat.
    /// Missed periods are deliberately not backfilled after a hitch.
    pub(in crate::app) fn tick_mouse_repeat(&mut self) {
        // Leave the hot loop almost immediately when no repeatable mouse
        // button is held; even an enabled repeat mode should be negligible.
        if self.in_mouserepeat == 0
            || !(self.mouse_buttons_down.contains(&4) || self.mouse_buttons_down.contains(&5))
            || !self.window_focused || self.front_end
            || self.overlay != OverlayMode::None || self.connection_modal_active()
            || !(self.captured || self.spectator_binding_context())
        {
            return;
        }
        let now = Instant::now();
        let initial_interval = MOUSE_REPEAT_INTERVAL
            + Duration::from_millis(u64::from(self.in_mouserepeat_delay));
        for (index, button) in [(0, 4_u8), (1, 5_u8)] {
            if !mouse_repeat_enabled(self.in_mouserepeat, button)
                || !self.mouse_buttons_down.contains(&button)
            {
                self.mouse_repeat_next[index] = None;
                continue;
            }
            let deadline = self.mouse_repeat_next[index].get_or_insert(now + initial_interval);
            if now >= *deadline {
                *deadline = now + MOUSE_REPEAT_INTERVAL;
                self.execute_binding_repeat_from(BindKey::Mouse(button), BindKey::Mouse(button));
            }
        }
    }

    pub(in crate::app) fn execute_binding_release(&mut self, key: BindKey) {
        self.execute_binding_release_from(key, key);
    }

    pub(in crate::app) fn execute_binding_release_from(
        &mut self,
        key: BindKey,
        source_key: BindKey,
    ) {
        if self.fishing_context_release(source_key){return;}
        if self.handle_demo_override(key, false) { return; }
        let Some((binding, source)) = self.resolved_binding_with_source(key, source_key) else {
            return;
        };
        let releases = keybinds::split_binding_commands(&binding)
            .into_iter()
            .filter_map(|command| {
                let verb = command.split_whitespace().next().unwrap_or("");
                verb.strip_prefix('+')
                    .map(|stem| format!("-{stem} {source}"))
            })
            .collect();
        self.append_console_commands(releases);
    }

    pub(in crate::app) fn execute_binding_tap(&mut self, key: BindKey) {
        self.execute_binding_press(key);
        self.execute_binding_release(key);
    }

    pub(in crate::app) fn release_all_pressed_bindings(&mut self) {
        let keyboard: Vec<_> = self.keys.iter().copied().collect();
        let mouse: Vec<_> = self.mouse_buttons_down.iter().copied().collect();
        for code in keyboard {
            self.execute_binding_release_from(
                keybinds::bind_key_for_code(code),
                BindKey::Keyboard(code),
            );
        }
        for button in mouse {
            self.execute_binding_release(BindKey::Mouse(button));
        }
    }

    pub(in crate::app) fn bind_control_key(&mut self, key: BindKey) {
        let Some(action) = keybinds::control_action(self.controls_selected) else {
            return;
        };
        let command = action.command;
        if keybinds::is_fishing_selection(self.controls_selected) {
            self.bindings.unbind_fishing_command(command);
            self.bindings.set_fishing(key,command);
        } else if keybinds::is_demo_selection(self.controls_selected) {
            self.bindings.unbind_demo_command(command);
            self.bindings.set_demo(key, command);
        } else if keybinds::is_spectator_selection(self.controls_selected) {
            self.bindings.unbind_spectator_command(command);
            self.bindings.set_spectator(key, command);
        } else {
            self.bindings.unbind_command(command);
            self.bindings.set(key, command);
        }
        self.controls_waiting_for_key = false;
        self.refresh_bound_state();
        self.mark_config_dirty();
        self.console_status = format!("BOUND {} TO {}", keybinds::key_name(key), command);
        self.publish_ui();
    }

    pub(in crate::app) fn unbind_selected_control(&mut self) {
        if let Some(action) = keybinds::control_action(self.controls_selected) {
            let command = action.command;
            let changed = if keybinds::is_fishing_selection(self.controls_selected) {
                self.bindings.unbind_fishing_command(command)
            } else if keybinds::is_demo_selection(self.controls_selected) {
                self.bindings.unbind_demo_command(command)
            } else if keybinds::is_spectator_selection(self.controls_selected) {
                self.bindings.unbind_spectator_command(command)
            } else {
                self.bindings.unbind_command(command)
            };
            if changed > 0 {
                self.refresh_bound_state();
                self.mark_config_dirty();
            }
        }
        self.controls_waiting_for_key = false;
        self.publish_ui();
    }


    /// Keyboard for the Game-side menus. egui owns navigation and activation;
    /// only the two things egui cannot do land here: backing out of the menu,
    /// and capturing a raw key/button while rebinding a control.
    pub(in crate::app) fn handle_game_key(&mut self, event: &KeyEvent, code: KeyCode) {
        if event.state != ElementState::Pressed {
            return;
        }

        if self.controls_page_active() && self.controls_waiting_for_key {
            if event.repeat {
                return;
            }
            if code == KeyCode::Escape {
                self.controls_waiting_for_key = false;
                self.egui_repaint_requested = true;
                self.publish_ui();
            } else {
                self.bind_control_key(keybinds::bind_key_for_code(code));
            }
            return;
        }

        if code != KeyCode::Escape {
            return;
        }

        // Render Studio: Esc backs out of the current thing first and only
        // asks before leaving the editor.
        if self.front_end && self.frontend_page == FrontendPage::RenderStudio {
            if !event.repeat {
                self.render_studio_escape();
            }
            return;
        }

        if self.front_end {
            self.frontend_back();
        } else {
            self.set_overlay(OverlayMode::None);
        }
    }
}
