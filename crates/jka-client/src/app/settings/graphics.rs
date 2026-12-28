//! Settings graphics.
use crate::app::{
    scene, ui, App, CloudRenderResolution, CloudType, ColorLutPreset, CrtMask, CrtQuality, CrtReferenceResolution, CrtScope, CrtStyle, CullDebugMode,
    DofMode, DofQuality, DynamicLightsMode, DynamicShadowsMode,
    EntityAmbientLightingMode, FogMode, FootprintMode, FxGeometryMode,
    Ghoul2BatchMode, Ghoul2SkinningMode, GlowMode, Instant, PlanarReflectionDebugMode, PostEffects,
    PuddleQuality, PvsMode, RainIntensity, ReflectionQuality, RenderCommand, VsyncMode,
};

impl App {
    pub(in crate::app) fn set_gamma_method(&mut self, method: crate::gamma::GammaMethod) {
        self.video.gamma_method = method;
        self.sync_gamma_method();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_gamma(&mut self, gamma: f32) {
        self.video.gamma = gamma.clamp(0.5, 3.0);
        self.video.sync_linked_brightness();
        self.render_command(RenderCommand::SetGamma(self.video.gamma));
        if self.video.gamma_method.is_hardware() {
            self.gamma_slider_changed();
        }
        // Unlocked sliders are expressed relative to the master, so their
        // effective multiplier changes whenever the master moves.
        self.sync_brightness_scales();
        self.refresh_frontend_cache_for_gamma();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_draw_slicks(&mut self, enabled: bool) {
        self.video.draw_slicks = enabled;
        self.sync_debug_volumes();
        self.console_status = format!("DRAW SLICKS: {}", if enabled { "ON" } else { "OFF" });
    }

    pub(in crate::app) fn sync_debug_volumes(&mut self) {
        self.render_command(RenderCommand::SetDebugVolumes {
            triggers: self.video.draw_triggers,
            clips: self.video.draw_clip_brushes,
            slicks: self.video.draw_slicks,
        });
        self.publish_ui();
    }

    /// `r_drawEntities`: re-upload only when enabled/map/mover positions change.
    pub(in crate::app) fn set_draw_entities(&mut self, enabled: bool) {
        if self.video.draw_entities != enabled {
            self.entity_marker_cache = None;
        }
        self.video.draw_entities = enabled;
        if !enabled {
            self.render_command(RenderCommand::SetEntityMarkers(None));
        }
        self.publish_ui();
    }

    /// Pushes the effective model / dynamic-light multipliers to the renderer.
    pub(in crate::app) fn sync_brightness_scales(&mut self) {
        self.render_command(RenderCommand::SetModelBrightness(
            self.video.effective_model_brightness(),
        ));
        self.render_command(RenderCommand::SetDynamicLightBrightness(
            self.video.effective_dynamic_light_brightness(),
        ));
    }

    pub(in crate::app) fn set_model_brightness(&mut self, value: f32) {
        self.video.model_brightness = value.clamp(0.5, 3.0);
        // Dragging a linked slider implicitly detaches it from the master.
        self.video.model_brightness_locked = false;
        self.sync_brightness_scales();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_model_brightness_locked(&mut self, locked: bool) {
        self.video.model_brightness_locked = locked;
        self.video.sync_linked_brightness();
        self.sync_brightness_scales();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_dynamic_light_brightness(&mut self, value: f32) {
        self.video.dynamic_light_brightness = value.clamp(0.5, 3.0);
        self.video.dynamic_light_brightness_locked = false;
        self.sync_brightness_scales();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_dynamic_light_brightness_locked(&mut self, locked: bool) {
        self.video.dynamic_light_brightness_locked = locked;
        self.video.sync_linked_brightness();
        self.sync_brightness_scales();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_chromatic_aberration_strength(&mut self, strength: f32) {
        self.video.chromatic_aberration = strength.max(0.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_film_grain_strength(&mut self, strength: f32) {
        self.video.film_grain_strength = strength.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// Plays the game's own splash effects for footsteps and landings the renderer
    /// found in standing water: `env/water_splash` (droplets and a wake ring) for
    /// a step, `env/water_impact` (the big bodyfall splash) for a landing.
    pub(in crate::app) fn play_water_splashes(
        &mut self,
        splashes: &[crate::weather::wake::WaterSplash],
    ) {
        let Some(session) = self.game_session.as_mut() else {
            return;
        };
        for splash in splashes {
            let mut origin = scene::jka_position(splash.position);
            origin[2] += 1.0;
            let name = if splash.landing {
                "env/water_impact"
            } else {
                "env/water_splash"
            };
            session
                .weapon_fx
                .player_fx(&crate::cgame::player_presenter::PlayerFxRequest::Effect {
                    name,
                    origin,
                    // Forward is the surface normal (up in JKA space).
                    axis: [[0.0, 0.0, 1.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]],
                });
        }
    }

    pub(in crate::app) fn set_puddle_scatter(&mut self, amount: f32) {
        self.video.puddle_scatter = amount.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_rain_surface_beads(&mut self, mode: u8) {
        self.video.rain_surface_beads = mode.min(2);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_rain_splash(&mut self, mode: u8) {
        self.video.rain_splash = mode.min(1);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_rain_water_ripples(&mut self, mode: u8) {
        self.video.rain_water_ripples = mode.min(3);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_rain_grade(&mut self, strength: f32) {
        self.video.rain_grade = strength.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn sync_rain_optimizations(&mut self) {
        self.render_command(RenderCommand::SetRainOptimizations {
            fast_post: self.video.rain_fast_post,
            water_field: self.video.rain_water_field,
            fast_vertex: self.video.rain_fast_vertex,
            lean_depth: self.video.rain_lean_depth,
            static_depth: self.video.rain_static_depth,
            opaque_depth: self.video.rain_opaque_depth,
            lean_models: self.video.rain_lean_models,
            lean_post: self.video.rain_lean_post,
        });
        self.publish_ui();
    }

    pub(in crate::app) fn set_tone_mapping_strength(&mut self, strength: f32) {
        self.video.tone_mapping = strength.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_auto_exposure_strength(&mut self, strength: f32) {
        self.video.auto_exposure = strength.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// 0 off, 1 balanced (whole-image metering), 2 sky-referenced (Blue Water eye).
    /// Off and balanced clear the sky-referenced flag, so the choice survives
    /// switching skies instead of being re-enabled by the default.
    pub(in crate::app) fn set_auto_exposure_mode(&mut self, mode: u8) {
        self.video.blue_water_environment.filmic = mode == 2;
        match mode {
            0 => self.video.auto_exposure = 0.0,
            1 if self.video.auto_exposure <= 0.0 => self.video.auto_exposure = 1.0,
            _ => {}
        }
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_motion_blur_strength(&mut self, strength: f32) {
        self.video.motion_blur_strength = strength.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_depth_of_field_strength(&mut self, strength: f32) {
        self.video.depth_of_field_strength = strength.clamp(0.0, 1.0);
        // Preserve legacy r_depthOfField and slider behavior for users who
        // adjust intensity without first choosing a mode.
        if self.video.depth_of_field_strength > 0.001 && self.video.dof_mode == DofMode::Off {
            self.video.dof_mode = DofMode::On;
        }
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_dlss_mode(&mut self, mode: crate::ui::DlssMode) {
        self.video.dlss_mode = mode;
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_dlss_model(&mut self, model: crate::ui::DlssModel) {
        self.video.dlss_model = model;
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_dof_mode(&mut self, mode: DofMode) {
        self.video.dof_mode = mode;
        // A fresh installation starts with zero intensity. Selecting a visible
        // mode should immediately produce visible DOF without a second step.
        if mode != DofMode::Off && self.video.depth_of_field_strength <= 0.001 {
            self.video.depth_of_field_strength = 0.45;
        }
        self.crosshair_scan_at = Instant::now() - std::time::Duration::from_secs(1);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn cycle_dof_quality(&mut self, direction: i32) {
        let current = DofQuality::ALL
            .iter()
            .position(|quality| *quality == self.video.dof_quality)
            .unwrap_or(1) as i32;
        let next = (current + direction).rem_euclid(DofQuality::ALL.len() as i32) as usize;
        self.video.dof_quality = DofQuality::ALL[next];
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    fn commit_crt_settings(&mut self) {
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_crt_scope(&mut self, scope: CrtScope) {
        self.video.crt_scope = scope;
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_style(&mut self, style: CrtStyle) {
        self.video.crt_style = style;
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_quality(&mut self, quality: CrtQuality) {
        self.video.crt_quality = quality;
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_reference(&mut self, reference: CrtReferenceResolution) {
        self.video.crt_reference = reference;
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_mask(&mut self, mask: CrtMask) {
        self.video.crt_mask = mask;
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_scanline(&mut self, value: f32) {
        self.video.crt_scanline = value.clamp(0.0, 1.0);
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_sharpness(&mut self, value: f32) {
        self.video.crt_sharpness = value.clamp(1.0, 6.0);
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_mask_intensity(&mut self, value: f32) {
        self.video.crt_mask_intensity = value.clamp(0.0, 1.0);
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_curvature(&mut self, value: f32) {
        self.video.crt_curvature = value.clamp(0.0, 0.25);
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_crt_corner(&mut self, value: f32) {
        self.video.crt_corner = value.clamp(0.0, 11.0);
        self.commit_crt_settings();
    }

    pub(in crate::app) fn set_color_lut_strength(&mut self, strength: f32) {
        self.video.color_lut_strength = strength.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_color_lut(&mut self, preset: ColorLutPreset) {
        self.video.color_lut = preset;
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_fog_strength(&mut self, strength: f32) {
        self.video.fog_strength = strength.clamp(0.0, ui::MAX_FOG_STRENGTH);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_fog_color(&mut self, custom: bool, color: [f32; 3]) {
        self.video.fog_color_custom = custom;
        self.video.fog_color = color.map(|v| v.clamp(0.0, 1.0));
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn map_sun_editor_values(&self) -> Option<(f32, f32, f32, [f32; 3])> {
        self.map_authored_sun.map(|sun| {
            let [yaw, pitch] = sun.q3_angles();
            let max_channel = sun.color.into_iter().fold(0.0_f32, f32::max);
            let color = if max_channel > 1e-6 {
                sun.color
                    .map(|channel| (channel / max_channel).clamp(0.0, 1.0))
            } else {
                [1.0, 1.0, 1.0]
            };
            (yaw, pitch, sun.intensity, color)
        })
    }

    pub(in crate::app) fn set_sun_override(&mut self, enabled: bool, seed_from_map: bool) {
        if enabled && !self.video.sun_override && seed_from_map && !self.sun_custom_initialized && !self.video.sky_sun_custom {
            if let Some((yaw, pitch, intensity, color)) = self.map_sun_editor_values() {
                self.video.sun_yaw = yaw;
                self.video.sun_pitch = pitch;
                self.video.sun_intensity = intensity;
                self.video.sun_color = color;
            }
        }
        if enabled {
            self.sun_custom_initialized = true;
            // The relighting renderer now resolves the needed CSM mode without
            // mutating the saved quality-preset or ordinary shadow selection.
        }
        self.video.sun_override = enabled;
        // Disabling keeps the stored choice (active_relighting_mode() reports 0
        // while off) so Fully Realtime survives a Relight world off/on cycle.
        if enabled {
            self.video.relighting_mode = self.video.enabled_relighting_mode();
        }
        if !enabled {
            self.baked_sun_debug_view = 0;
            self.sun_ray_until = None;
        }
        self.sync_sun_ray();
        self.sync_added_map_lights();
        self.sync_map_light_simulation();
        self.sync_cascaded_shadows();
        self.sync_post_effects();
        // The same master gate is used by r_relightMap and
        // the menu; enable live clock tracking on either entry path.
        if enabled && self.video.relight_match_system_time && self.video.active_relighting_mode() >= 2 {
            self.sync_relighting_system_clock(false, true);
        }
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_relighting_mode(&mut self, mode: u8) {
        if mode != 0 {
            // 1 Baked, 2 Live; the sky follows the same choice.
            let mode = mode.min(2);
            self.video.environment_mode = u8::from(mode == 2);
            self.video.relighting_mode = mode;
        }
        self.set_sun_override(mode != 0, mode != 0);
    }

    /// One shared Baked/Realtime choice, even if world relighting is off.
    pub(in crate::app) fn set_environment_mode(&mut self, mode: u8) {
        self.video.environment_mode = mode.min(1);
        if self.video.sun_override {
            self.video.relighting_mode = self.video.enabled_relighting_mode();
        }
        if self.video.environment_mode == 1 && self.video.relight_match_system_time {
            self.sync_relighting_system_clock(false, true);
        }
        // Baked needs entity cascades for the static bake; Realtime needs full
        // world cascades. Switching modes must reselect them even if Relight
        // world was already on before a preset changed cg_shadows.
        self.sync_cascaded_shadows();
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// Computed sun values only affect axes whose time lock remains enabled.
    pub(in crate::app) fn automatic_relighting_sun(&self, hour: f32) -> (f32, f32, f32) {
        let authored = self.map_sun_editor_values();
        let defaults = crate::ui::VideoSettings::default();
        let noon_intensity = authored.map_or(defaults.sun_intensity, |sun| sun.2);
        let noon_yaw = authored.map_or(defaults.sun_yaw, |sun| sun.0);
        let arc = relighting_celestial_arc(hour, noon_yaw);
        // The relit sun follows the sky that draws it: under the Ponlai sky (r_skyBackend 2) its
        // height is upstream DayCycle.ts `sunElevation` (noon 52 degrees,
        // asin(sin 52 cos((h - 12) / 24 tau))), so an hour shows upstream's sky for that hour; the
        // map's arc keeps the yaw. Otherwise the artistic arc (noon 60 degrees).
        let (elevation, noon_elevation) = if self.video.sky_backend == 2 {
            const NOON: f32 = 52.0;
            ((NOON.to_radians().sin() * ((hour - 12.0) / 24.0 * std::f32::consts::TAU).cos()).asin().to_degrees(), NOON)
        } else {
            (arc.sun_elevation, 60.0)
        };
        let daylight = (elevation.to_radians().sin() / noon_elevation.to_radians().sin()).clamp(0.0, 1.0);
        (arc.sun_yaw, elevation, noon_intensity * daylight)
    }

    fn manual_sun_intensity(&self) -> f32 {
        let noon = self.map_sun_editor_values().map_or(crate::ui::VideoSettings::default().sun_intensity, |sun| sun.2);
        noon * (self.video.sun_pitch.to_radians().sin() / 60_f32.to_radians().sin()).clamp(0.0, 1.0)
    }

    /// The relit sun follows the sky that draws it (Ponlai's DayCycle sun, else the artistic arc):
    /// a sky backend change reapplies the current hour.
    pub(in crate::app) fn reapply_relighting_sun_for_sky(&mut self) {
        if self.video.sky_sun_custom {
            self.apply_relighting_celestial_time(self.relight_clock_effective.unwrap_or(self.video.relight_time));
        }
    }

    /// Apply one point on the existing artistic sun/moon arc. The caller chooses
    /// whether it is a user edit (archived) or a sampled OS clock (transient).
    pub(in crate::app) fn apply_relighting_celestial_time(&mut self, hour: f32) {
        let (yaw, pitch, intensity) = self.automatic_relighting_sun(hour);
        if self.video.sun_time_locks & crate::ui::VideoSettings::SUN_LOCK_YAW != 0 {
            self.video.sun_yaw = yaw;
        }
        if self.video.sun_time_locks & crate::ui::VideoSettings::SUN_LOCK_PITCH != 0 {
            self.video.sun_pitch = pitch;
        }
        // A hand-placed sun has no hour: its brightness follows its elevation.
        self.video.sun_intensity = if self.video.sun_time_locks & crate::ui::VideoSettings::SUN_LOCK_PITCH != 0 {
            intensity
        } else {
            self.manual_sun_intensity()
        };
        // Leave manually overridden moon angles alone; Blue Water derives
        // automatic lunar angles from the effective sun and selected phase.
        self.video.sky_sun_custom = true;
        self.sun_custom_initialized = true;
    }

    /// Sky page sun and moon source; see `VideoSettings::relight_time_source`.
    pub(in crate::app) fn set_relighting_time_source(&mut self, source: usize) {
        if source == self.video.relight_time_source() { return; }
        let follow = crate::ui::VideoSettings::SUN_LOCK_YAW | crate::ui::VideoSettings::SUN_LOCK_PITCH;
        self.video.relight_match_system_time = source == 1;
        self.relight_clock_effective = None;
        if source == 3 {
            // Hold the moon where it is: phase and sun edits should not move it.
            if !self.video.blue_water_environment.moon_custom {
                let (elevation, azimuth) = self.automatic_moon();
                let moon = &mut self.video.blue_water_environment;
                (moon.moon_elevation, moon.moon_azimuth, moon.moon_custom) = (elevation, azimuth, true);
            }
            self.leave_authored_sun_position();
            self.video.sun_time_locks &= !follow;
            self.video.sun_intensity = self.manual_sun_intensity();
            self.video.sky_sun_custom = true;
            self.sun_custom_initialized = true;
        } else {
            self.video.relight_sun_color_mode = u8::from(source == 0);
            self.video.blue_water_environment.moon_custom = false;
            self.video.sun_time_locks |= follow;
            if source != 0 {
                let hour = if source == 1 {
                    use chrono::Timelike;
                    let now = chrono::Local::now();
                    let hour = system_clock_relighting_hour(now.hour(), now.minute());
                    self.relight_clock_effective = Some(hour);
                    hour
                } else {
                    self.video.relight_time
                };
                self.apply_relighting_celestial_time(hour);
            }
        }
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// Manual adjustment takes back control from Match system time.
    pub(in crate::app) fn set_relighting_time(&mut self, hour: f32) {
        if !hour.is_finite() { return; }
        if self.video.relight_sun_color_mode == 1 { self.video.relight_sun_color_mode = 0; }
        let hour = hour.clamp(3.0, 27.0);
        self.video.relight_time = hour;
        self.video.relight_match_system_time = false;
        self.relight_clock_effective = None;
        self.apply_relighting_celestial_time(hour);
        self.touch_sun_ray();
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_relighting_match_system_time(&mut self, enabled: bool) {
        if self.video.relight_match_system_time == enabled { return; }
        self.video.relight_match_system_time = enabled;
        if enabled && self.video.relight_sun_color_mode == 1 { self.video.relight_sun_color_mode = 0; }
        // In Baked, toggling does NOT rebuild the current map's lighting.
        // In Realtime, changing the source should be effective immediately.
        self.relight_clock_effective = None;
        if enabled {
            if self.video.environment_mode == 1 {
                self.sync_relighting_system_clock(false, true);
            }
            // In Baked, choosing the clock does not touch this map's bake.
        } else {
            // Turning off the clock explicitly restores the archived manual
            // time, rather than leaving the last system-clock sun in place.
            self.apply_relighting_celestial_time(self.video.relight_time);
            self.sync_post_effects();
        }
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// The clock source is the local OS wall clock, not UTC or a simulated
    /// game time. 00:00-02:59 maps to 24:00-26:59 on the existing 3..27 arc.
    /// Realtime is polled at most once a second and applied once per minute;
    /// Baked is only sampled at the MapPrepared -> LoadMap boundary.
    pub(in crate::app) fn sync_relighting_system_clock(&mut self, at_map_load: bool, force: bool) {
        if !self.video.relight_match_system_time {
            return;
        }
        if !at_map_load && self.video.environment_mode != 1 {
            return;
        }
        if !force && !at_map_load && self.relight_clock_last_poll.elapsed() < std::time::Duration::from_secs(1) {
            return;
        }
        self.relight_clock_last_poll = Instant::now();
        use chrono::Timelike;
        let local_now = chrono::Local::now();
        let hour = system_clock_relighting_hour(local_now.hour(), local_now.minute());
        if !force && !at_map_load && self.relight_clock_effective == Some(hour) {
            return;
        }
        self.apply_relighting_celestial_time(hour);
        self.relight_clock_effective = Some(hour);
        // Map upload sends the complete current settings after the new map's
        // authored sun is assigned. Avoid sending a redundant earlier bake.
        if !at_map_load {
            self.sync_post_effects();
            self.publish_ui();
        }
    }

    /// `r_skyTimeScale` playback in Realtime: advances the transient effective hour
    /// (never the archived r_relightTime) along the 3..27 arc, applied at ~30 Hz.
    pub(in crate::app) fn tick_relighting_time_play(&mut self, dt_seconds: f32) {
        self.sky_time_play_pending += dt_seconds.clamp(0.0, 0.25);
        if self.sky_time_play_pending < 1.0 / 30.0 {
            return;
        }
        let advance = self.sky_time_play_pending * self.sky_time_scale / 3600.0;
        self.sky_time_play_pending = 0.0;
        let mut hour = self.relight_clock_effective.unwrap_or(self.video.relight_time) + advance;
        if !(3.0..27.0).contains(&hour) {
            hour = 3.0 + (hour - 3.0).rem_euclid(24.0);
        }
        self.apply_relighting_celestial_time(hour);
        self.relight_clock_effective = Some(hour);
        self.sync_post_effects();
        // The menu only needs the moving sun at a low rate; the OS-clock poll
        // timer is idle while playback overrides it.
        if self.relight_clock_last_poll.elapsed() >= std::time::Duration::from_millis(250) {
            self.relight_clock_last_poll = Instant::now();
            self.publish_ui();
        }
    }

    /// Shows the sun-to-head beam for a moment; called on every yaw/pitch edit and
    /// kept alive by `egui_sun` while a slider is still held.
    pub(in crate::app) fn touch_sun_ray(&mut self) {
        self.sun_ray_preview_mode = 0;
        self.sun_ray_until = Some(Instant::now() + std::time::Duration::from_millis(1200));
        self.sync_sun_ray();
    }

    /// Shows the authored map sun and extraction diagnostic while its slider is
    /// being dragged. A nonzero selected view stays pinned in the menu.
    pub(in crate::app) fn touch_baked_sun_debug(&mut self) {
        self.sun_ray_preview_mode = if self.baked_sun_debug_view == 0 {
            1
        } else {
            self.baked_sun_debug_view
        };
        self.sun_ray_until = Some(Instant::now() + std::time::Duration::from_millis(1200));
        self.sync_sun_ray();
    }

    /// Sends the selected sun/debug view when it changes or expires.
    pub(in crate::app) fn sync_sun_ray(&mut self) {
        let timed = self
            .sun_ray_until
            .is_some_and(|until| Instant::now() < until);
        if !timed {
            self.sun_ray_until = None;
        }
        let debug_mode = if timed {
            Some(self.sun_ray_preview_mode)
        } else if self.baked_sun_debug_view != 0 {
            Some(self.baked_sun_debug_view)
        } else {
            None
        };
        let want = debug_mode.is_some();
        let mode = debug_mode.unwrap_or(0);
        if want != self.sun_ray_sent || (want && mode != self.sun_ray_sent_mode) {
            self.sun_ray_sent = want;
            self.sun_ray_sent_mode = mode;
            self.render_command(RenderCommand::SetSunRayPreview {
                enabled: want,
                debug_mode: mode,
            });
        }
    }

    /// Moving the sun while Authored leaves it for Custom, starting from the
    /// map's position so the untouched axis does not jump.
    fn leave_authored_sun_position(&mut self) {
        if self.video.relight_sun_color_mode != 1 { return; }
        if let Some((yaw, pitch, _, _)) = self.map_sun_editor_values() {
            self.video.sun_yaw = yaw;
            self.video.sun_pitch = pitch;
            self.video.sun_time_locks &= !(crate::ui::VideoSettings::SUN_LOCK_YAW | crate::ui::VideoSettings::SUN_LOCK_PITCH);
        }
        if let Some(sun) = self.map_authored_sun { self.video.sun_intensity = sun.intensity; }
        self.video.relight_sun_color_mode = 0;
    }

    pub(in crate::app) fn set_sun_yaw(&mut self, yaw: f32) {
        self.leave_authored_sun_position();
        self.video.sun_yaw = yaw.rem_euclid(360.0);
        self.video.sun_time_locks &= !crate::ui::VideoSettings::SUN_LOCK_YAW;
        self.video.sky_sun_custom = true;
        self.sun_custom_initialized = true;
        self.touch_sun_ray();
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_sun_pitch(&mut self, pitch: f32) {
        self.leave_authored_sun_position();
        self.video.sun_pitch = pitch.clamp(-90.0, 90.0);
        self.video.sun_time_locks &= !crate::ui::VideoSettings::SUN_LOCK_PITCH;
        self.video.sun_intensity = self.manual_sun_intensity();
        self.video.sky_sun_custom = true;
        self.sun_custom_initialized = true;
        self.touch_sun_ray();
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_sun_intensity(&mut self, intensity: f32) {
        self.video.sun_intensity = intensity.max(0.0);
        self.video.sun_time_locks &= !crate::ui::VideoSettings::SUN_LOCK_INTENSITY;
        self.video.sky_sun_custom = true;
        self.sun_custom_initialized = true;
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_sun_light_scale(&mut self, scale: f32) {
        self.video.sun_lighting = scale.clamp(0.0, 4.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_sun_color(&mut self, color: [f32; 3]) {
        self.video.sun_color = color.map(|channel| channel.clamp(0.0, 1.0));
        // Editing the color overrides what the time source would pick.
        self.leave_authored_sun_position();
        self.video.relight_sun_color_mode = 2;
        self.video.sky_sun_custom = true;
        self.sun_custom_initialized = true;
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn effective_distance_cull(&self) -> f32 {
        let scale = self.video.distance_cull_scale;
        if scale <= 0.001 {
            self.map_distance_cull
        } else {
            self.map_distance_cull * scale
        }
    }

    pub(in crate::app) fn apply_distance_cull(&mut self) {
        self.camera
            .set_distance_cull(self.effective_distance_cull());
    }

    pub(in crate::app) fn set_distance_cull_scale(&mut self, scale: f32) {
        self.video.distance_cull_scale = scale.clamp(0.0, ui::MAX_DISTANCE_CULL_SCALE);
        self.apply_distance_cull();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// Exactly `N` finite whitespace-separated numbers, for vector-valued cvars.
    pub(in crate::app) fn parse_cvar_floats<const N: usize>(
        name: &str,
        value: &str,
    ) -> Result<[f32; N], String> {
        let error = || format!("{name}: expected {N} finite numbers");
        let mut out = [0.0_f32; N];
        let mut words = value.split_whitespace();
        for slot in &mut out {
            *slot = words
                .next()
                .and_then(|word| word.parse::<f32>().ok())
                .filter(|number| number.is_finite())
                .ok_or_else(error)?;
        }
        if words.next().is_some() {
            return Err(error());
        }
        Ok(out)
    }

    pub(in crate::app) fn set_cloud_quality(&mut self, value: f32) {
        self.video.cloud_quality = value.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_cloud_coverage(&mut self, value: f32) {
        self.video.cloud_coverage = value.clamp(0.0, 1.0);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// Commit one CLOUD TUNING row. Every row on that page is either a toggle
    /// or a 0..1 slider, so one entry point covers keyboard, mouse and reset.
    pub(in crate::app) fn apply_cloud_tuning(
        &mut self,
        row: usize,
        toggle: bool,
        slider: Option<f32>,
    ) {
        let set = |value: Option<f32>, current: f32| value.unwrap_or(current).clamp(0.0, 1.0);
        match row {
            ui::CLOUD_ROW_TEMPORAL_DEPTH_FIX => {
                if toggle {
                    self.video.cloud_temporal_depth_fix = !self.video.cloud_temporal_depth_fix;
                }
            }
            ui::CLOUD_ROW_SHEAR => {
                self.video.cloud_shear = set(slider, self.video.cloud_shear);
            }
            ui::CLOUD_ROW_BASE_VARIATION => {
                self.video.cloud_base_variation = set(slider, self.video.cloud_base_variation);
            }
            ui::CLOUD_ROW_SHAPE_EVOLUTION => {
                if toggle {
                    self.video.cloud_shape_evolution = !self.video.cloud_shape_evolution;
                }
            }
            ui::CLOUD_ROW_TERRAIN_INTERACTION => {
                if toggle {
                    self.video.cloud_terrain_interaction = !self.video.cloud_terrain_interaction;
                }
            }
            ui::CLOUD_ROW_EMPTY_SKIP => {
                if toggle {
                    self.video.cloud_empty_skip = !self.video.cloud_empty_skip;
                }
            }
            ui::CLOUD_ROW_AERIAL => {
                self.video.cloud_aerial = set(slider, self.video.cloud_aerial);
            }
            ui::CLOUD_ROW_SKY_AMBIENT => {
                if toggle {
                    self.video.cloud_sky_ambient = !self.video.cloud_sky_ambient;
                }
            }
            ui::CLOUD_ROW_HISTORY_BLEND => {
                self.video.cloud_history_blend = set(slider, self.video.cloud_history_blend);
            }
            ui::CLOUD_ROW_MOTION_REJECT => {
                self.video.cloud_motion_reject = set(slider, self.video.cloud_motion_reject);
            }
            ui::CLOUD_ROW_THICKNESS_VARIATION => {
                self.video.cloud_thickness_variation =
                    set(slider, self.video.cloud_thickness_variation);
            }
            ui::CLOUD_ROW_SIZE => {
                self.video.cloud_size = set(slider, self.video.cloud_size);
            }
            _ => {
                if toggle {
                    self.video.cloud_history_depth_reject = !self.video.cloud_history_depth_reject;
                }
            }
        }
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_cloud_height(&mut self, value: f32) {
        self.video.cloud_height = value.clamp(ui::CLOUD_HEIGHT_MIN, ui::CLOUD_HEIGHT_MAX);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_cloud_thickness(&mut self, value: f32) {
        self.video.cloud_thickness = value.clamp(ui::CLOUD_THICKNESS_MIN, ui::CLOUD_THICKNESS_MAX);
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// Set the player's own wind; doing so selects custom wind.
    pub(in crate::app) fn set_weather_wind(&mut self, wind: crate::ocean::AtmosphericWind) {
        self.video.weather_wind = wind.sanitize();
        self.video.weather_wind_custom = true;
        self.apply_weather_wind();
    }

    pub(in crate::app) fn set_weather_wind_custom(&mut self, custom: bool) {
        self.video.weather_wind_custom = custom;
        self.apply_weather_wind();
    }

    fn apply_weather_wind(&mut self) {
        // OceanSettings retains the simulation-facing copy, but Weather is the
        // only authored/UI source. Keep every ocean instance on the same wind.
        self.video.ocean_settings.wind = self.effective_weather_wind();
        self.sync_post_effects();
        self.render_command(RenderCommand::SetOceanSettings(self.effective_ocean_settings()));
        self.publish_authored_oceans();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn set_weather_wind_speed(&mut self, value: f32) {
        let mut wind = self.effective_weather_wind();
        wind.speed = value;
        self.set_weather_wind(wind);
    }

    pub(in crate::app) fn set_weather_wind_direction(&mut self, value: f32) {
        let mut wind = self.effective_weather_wind();
        wind.direction = value.rem_euclid(360.0);
        self.set_weather_wind(wind);
    }

    pub(in crate::app) fn set_weather_gust_strength(&mut self, value: f32) {
        let mut wind = self.effective_weather_wind();
        wind.gust = value;
        self.set_weather_wind(wind);
    }

    pub(in crate::app) fn set_weather_direction_variation(&mut self, value: f32) {
        let mut wind = self.effective_weather_wind();
        wind.shift = value;
        self.set_weather_wind(wind);
    }

    pub(in crate::app) fn set_wind_visuals(&mut self, strength: f32) {
        self.video.wind_visuals = if strength.is_finite() { strength.clamp(0.0, 1.0) } else { 0.0 };
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn sync_post_effects(&self) {
        let legacy_rain = self.world_effects.rain_override();
        let legacy_snow = self.world_effects.snow_override();
        let legacy_atmosphere = self.world_effects.atmosphere_override();
        let weather_wind = self.effective_weather_wind();
        // Dust and gust wisps have no place in snow or acid rain.
        let weather = self.effective_weather_type();
        let wind_visuals = if matches!(weather, crate::world_effects::WeatherType::Snow | crate::world_effects::WeatherType::AcidRain) {
            0.0
        } else {
            self.video.wind_visuals
        };
        let effective = self.video.effective_relighting();
        let effects = PostEffects {
            view_projection: self.video.view_projection,
            view_projection_strength: self.video.view_projection_strength,
            thermal_vision: self.video.thermal_vision,
            hdr: self.video.hdr,
            hdr_paper_white: self.video.hdr_paper_white,
            hdr_peak: self.video.hdr_peak,
            auto_exposure: self.video.auto_exposure,
            tone_mapping: self.video.tone_mapping,
            glow: self.video.glow,
            halation: self.video.halation,
            ssao: self.video.ssao,
            ao_fields: self.video.ao_fields,
            character_shadow_map_size: self.video.character_shadow_map_size,
            character_shadow_softness: self.video.character_shadow_softness,
            character_shadow_max_tiles: self.video.character_shadow_max_tiles,
            character_shadow_blur_quality: self.video.character_shadow_blur_quality,
            capsule_shadow_max_lights: self.video.capsule_shadow_max_lights,
            capsule_shadow_direct_strength: self.video.capsule_shadow_direct_strength,
            static_bsp_ao: self.video.static_bsp_ao,
            static_bsp_ao_texel: self.video.static_bsp_ao_texel,
            static_bsp_ao_samples: self.video.static_bsp_ao_samples,
            static_bsp_ao_strength: self.video.static_bsp_ao_strength,
            static_bsp_ao_range: self.video.static_bsp_ao_range,
            static_bsp_ao_current_cell: self.video.static_bsp_ao_current_cell,
            fxaa: self.video.fxaa,
            smaa: self.video.smaa,
            taa: self.video.taa,
            dlss: self.video.dlss,
            dlss_mode: self.video.dlss_mode,
            dlss_model: self.video.dlss_model,
            rt_taa: self.video.rt_taa,
            contact_shadows: self.video.contact_shadows && self.video.dynamic_shadows.menu_mode() == DynamicShadowsMode::Realistic,
            fog_mode: self.video.fog_mode,
            fog_strength: self.video.fog_strength,
            fog_color_custom: self.video.fog_color_custom,
            fog_color: self.video.fog_color,
            relighting_mode: self.video.active_relighting_mode(),
            sun_override: self.video.sun_override,
            sky_sun_custom: self.video.sky_sun_custom,
            sun_yaw: self.video.sun_yaw,
            sun_pitch: self.video.sun_pitch,
            sun_intensity: self.video.sun_intensity,
            sun_shadow_strength: self.video.sun_shadow_strength,
            sun_lighting: effective.sun_lighting > 0.0,
            sun_light_scale: effective.sun_lighting,
            sun_color: self.video.sun_color,
            sun_visibility: self.video.sun_visibility,
            entity_sun_lighting: self.video.effective_entity_sun_lighting(),
            baked_sun_removal: effective.baked_sun_removal,
            baked_sun_removal_auto: effective.baked_sun_removal_auto,
            baked_sun_removal_contour: effective.baked_sun_removal_contour,
            baked_sun_cache: effective.baked_sun_cache,
            baked_sun_aa: self.video.baked_sun_aa,
            baked_local_method: self.bench_bake_methods().0,
            baked_sky_method: self.bench_bake_methods().1,
            baked_sun_angular_diameter: self.video.baked_sun_angular_diameter,
            baked_moon_angular_diameter: self.video.baked_moon_angular_diameter,
            lightmap_signal: self.video.lightmap_signal,
            sun_receiver_normals: self.video.sun_receiver_normals,
            sun_terminator: self.video.sun_terminator,
            sky_world_bake_ab: self.video.effective_sky_world_bake(),
            sky_world_light_isolation: effective.sky_world_light_isolation,
            sky_world_gain_mode: effective.sky_world_gain_mode,
            sky_world_lighting_strength: effective.sky_world_lighting_strength,
            relight_sun_color_mode: effective.relight_sun_color_mode,
            relight_sky_color_mode: effective.relight_sky_color_mode,
            relight_sky_color: effective.relight_sky_color,
            baked_sun_shadow_map: self.video.baked_sun_shadow_map,
            baked_sun_edge_softness: self.video.baked_sun_edge_softness,
            baked_sun_direct_limit: self.video.baked_sun_direct_limit,
            baked_indirect_scale: effective.baked_indirect_scale,
        relight_ambient_auto: effective.relight_ambient_auto,
        relight_ambient: effective.relight_ambient,
            baked_indirect_saturation: effective.baked_indirect_saturation,
            baked_indirect_power: effective.baked_indirect_power,
            baked_indirect_highlight_preserve: effective.baked_indirect_highlight_preserve,
            sky_fractal_override: self.video.sky_fractal_override,
            aurora: self.video.aurora,
            sky_backend: self.video.sky_backend,
            ponlai_hour: self.relight_clock_effective.unwrap_or(self.video.relight_time),
        blue_water_environment: effective.blue_water_environment,
            cloud_portal_depth: self.video.cloud_portal_depth,
            clouds: self.video.cloud_model() == 1,
            ponlai_clouds: self.video.cloud_model() == 2,
            cloud_type: self.video.cloud_type,
            cloud_quality: self.video.cloud_quality,
            cloud_coverage: self.video.cloud_coverage,
            cloud_height: self.video.cloud_height,
            cloud_thickness: self.video.cloud_thickness,
            weather_wind,
            wind_visuals,
            cloud_shadows: self.video.cloud_shadows,
            cloud_render_resolution: self.video.cloud_render_resolution,
            cloud_temporal: self.video.cloud_temporal,
            cloud_temporal_depth_fix: self.video.cloud_temporal_depth_fix,
            cloud_shear: self.video.cloud_shear,
            cloud_base_variation: self.video.cloud_base_variation,
            cloud_shape_evolution: self.video.cloud_shape_evolution,
            cloud_terrain_interaction: self.video.cloud_terrain_interaction,
            cloud_empty_skip: self.video.cloud_empty_skip,
            cloud_aerial: self.video.cloud_aerial,
            cloud_sky_ambient: self.video.cloud_sky_ambient,
            cloud_history_blend: self.video.cloud_history_blend,
            cloud_motion_reject: self.video.cloud_motion_reject,
            cloud_history_depth_reject: self.video.cloud_history_depth_reject,
            cloud_thickness_variation: self.video.cloud_thickness_variation,
            cloud_size: self.video.cloud_size,
            rain: legacy_rain.is_some(),
            rain_intensity: legacy_rain.map_or(self.video.rain_intensity, |rain| rain.intensity),
            rain_density_scale: legacy_rain.map_or(1.0, |rain| rain.density_scale),
            rain_tint: legacy_rain.map_or([1.0; 3], |rain| {
                if self.world_effects.acid_rain_strength() > 0.0 { self.video.acid_rain_color } else { rain.tint }
            }),
            rain_frozen: legacy_rain.is_some_and(|rain| rain.frozen),
            snow: legacy_snow.is_some(),
            snow_density_scale: legacy_snow.map_or(1.0, |snow| snow.density_scale),
            snow_frozen: legacy_snow.is_some_and(|snow| snow.frozen),
            sand_layers: legacy_atmosphere.sand_layers,
            legacy_space_dust_count: legacy_atmosphere.space_dust_count,
            legacy_weather_frozen: legacy_atmosphere.frozen,
            legacy_acid_rain: self.world_effects.acid_rain_strength(),
            rain_fog: self.video.rain_fog,
            acid_rain_fog: self.video.acid_rain_fog,
            acid_rain_fumes: self.video.acid_rain_fumes,
            rain_glass: self.video.rain_glass,
            rain_surface_beads: self.video.rain_surface_beads,
            rain_splash: self.video.rain_splash,
            rain_water_ripples: self.video.rain_water_ripples,
            snow_drift: self.video.snow_drift,
            snow_fog: self.video.snow_fog,
            snow_ground: self.video.snow_ground,
            snow_weather_light: self.video.snow_weather_light,
            snow_sky_contribution: self.video.snow_sky_contribution,
            snow_ground_color: self.video.snow_ground_color,
            snow_slope_drift: self.video.snow_slope_drift,
            snow_melt: self.video.snow_melt,
            snow_cloud_color: self.video.snow_cloud_color,
            ground_fog: self.video.ground_fog,
            smoke_dust: self.video.smoke_dust,
            snow_flake_density: self.video.snow_flake_density,
            snow_flake_batch: self.video.snow_flake_batch,
            snow_light_strength: self.video.snow_light_strength,
            snow_sun_color: self.video.snow_sun_color,
            snow_sun_scale: self.video.snow_sun_scale,
            snow_sky_color: self.video.snow_sky_color,
            puddle_quality: self.video.puddle_quality,
            puddle_scatter: self.video.puddle_scatter,
            rain_grade: self.video.rain_grade,
            // Planar eligibility changes BSP batching/topology, so the renderer
            // runs the best quality the loaded map was prepared to serve.
            reflection_quality: self.effective_reflection_quality(),
            reflection_debug: self.video.reflection_debug,
            chromatic_aberration: self.video.chromatic_aberration,
            vignette: self.video.vignette,
            film_grain_strength: self.video.film_grain_strength,
            motion_blur_strength: self.video.motion_blur_strength,
            depth_of_field_strength: self.video.depth_of_field_strength,
            dof_mode: self.video.dof_mode,
            crt_scope: self.video.crt_scope,
            crt_style: self.video.crt_style,
            crt_quality: self.video.crt_quality,
            crt_reference: self.video.crt_reference,
            crt_mask: self.video.crt_mask,
            crt_scanline: self.video.crt_scanline,
            crt_sharpness: self.video.crt_sharpness,
            crt_mask_intensity: self.video.crt_mask_intensity,
            crt_curvature: self.video.crt_curvature,
            crt_corner: self.video.crt_corner,
            dof_quality: self.video.dof_quality,
            color_lut: self.video.color_lut,
            color_lut_strength: self.video.color_lut_strength,
            color_grade: self.video.color_grade,
            split_toning: self.video.split_toning,
        }.with_weather_level(&self.video.sand);
        self.render_command(RenderCommand::SetPostEffects(effects));
    }

    /// Synchronize the effective world-flare enable to the render thread.
    /// No saber overlay is affected by either world-flare cvar.
    pub(in crate::app) fn sync_world_flares(&self) {
        self.render_command(RenderCommand::SetWorldFlares {
            mode: self.video.world_flare_mode(),
            enhanced_intensity: self.video.flare_enhanced_intensity,
            enhanced_core: self.video.flare_enhanced_core,
            enhanced_wash: self.video.flare_enhanced_wash,
            enhanced_locality: self.video.flare_enhanced_locality,
        });
    }

    pub(in crate::app) fn sync_gpu_visibility(&self) {
        self.render_command(RenderCommand::SetGpuVisibility {
            gpu_driven: self.video.gpu_driven,
            hiz_occlusion: self.video.hiz_occlusion,
        });
    }

    pub(in crate::app) fn sync_dynamic_lighting(&self) {
        self.render_command(RenderCommand::SetDynamicLighting(self.video.dynamic_lights));
        self.render_command(RenderCommand::SetDynamicLightDebug(
            self.video.dynamic_light_debug,
        ));
        self.render_command(RenderCommand::SetRtSamples(self.video.rt_samples));
        self.render_command(RenderCommand::SetDynamicLightFalloff(
            self.video.dynamic_light_falloff,
        ));
        self.render_command(RenderCommand::SetRtTraceRate(
            self.video.rt_trace_rate,
        ));
    }

    pub(in crate::app) fn sync_classic_world_lighting(&self) {
        self.render_command(RenderCommand::SetClassicWorldLighting {
            fullbright: !self.video.world_lighting,
            vertex_light: self.video.vertex_lighting,
            lightmap_only: self.video.lightmap_only,
        });
    }

    pub(in crate::app) fn sync_map_light_simulation(&self) {
        self.render_command(RenderCommand::SetMapLightSimulation(
            self.video.effective_relighting().map_light_simulation,
        ));
    }

    pub(in crate::app) fn sync_entity_ambient_lighting(&self) {
        self.render_command(RenderCommand::SetEntityAmbientLighting(
            self.video.entity_ambient_lighting,
        ));
    }

    pub(in crate::app) fn sync_added_map_lights(&self) {
        self.render_command(RenderCommand::SetAddedMapLightSources(
            self.video.added_map_light_sources(),
            self.video.added_map_light_strengths(),
            self.video.glow_light_estimate,
        ));
    }

    pub(in crate::app) fn sync_lamp_shadow_sources(&self) {
        self.render_command(RenderCommand::SetLampShadowSources(self.video.baked_local_sources));
    }

    pub(in crate::app) fn sync_tinted_glass_debug(&self) {
        self.render_command(RenderCommand::SetTintedGlassDebug(self.video.tinted_glass_debug));
    }

    pub(in crate::app) fn sync_tinted_glass(&self) {
        self.render_command(RenderCommand::SetTintedGlass(self.video.tinted_glass));
    }

    pub(in crate::app) fn sync_local_light_shadows(&self) {
        self.render_command(RenderCommand::SetLocalLightShadows(
            self.video.local_light_shadows,
        ));
    }

    pub(in crate::app) fn sync_pbr(&self) {
        self.render_command(RenderCommand::SetMaterialMapDebug(self.video.material_map_debug));
        self.render_command(RenderCommand::SetPbrSettings {
            enabled: self.video.pbr,
            cubemaps: self.video.pbr_cubemaps,
            deluxe_mapping: self.video.deluxe_mapping,
            deluxe_specular: self.video.deluxe_specular,
        });
    }

    pub(in crate::app) fn sync_cascaded_shadows(&self) {
        self.render_command(RenderCommand::SetShadowMapSize(self.video.shadow_map_size));
        self.render_command(RenderCommand::SetCascadedShadows(
            self.video.effective_shadow_mode(),
        ));
        // The optional screen-space contact pass follows the same master mode.
        self.sync_post_effects();
    }

    pub(in crate::app) fn sync_cull_debug(&self) {
        self.render_command(RenderCommand::SetCullDebug(self.video.cull_debug));
    }

    pub(in crate::app) fn sync_planar_reflection_debug(&self) {
        self.render_command(RenderCommand::SetPlanarReflectionDebug(
            self.video.planar_reflection_debug,
        ));
    }

    pub(in crate::app) fn change_video_setting(&mut self, direction: i32) {
        match self.video_selected {
            ui::VIDEO_ROW_FULLSCREEN => self.cycle_fullscreen(direction),
            ui::VIDEO_ROW_RESOLUTION => self.cycle_resolution(direction),
            ui::VIDEO_ROW_VSYNC => {
                let index = VsyncMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.vsync)
                    .unwrap_or(0);
                let next = (index as i32 + direction).rem_euclid(VsyncMode::ALL.len() as i32);
                self.video.vsync = VsyncMode::ALL[next as usize];
                self.render_command(RenderCommand::SetVsync(self.video.vsync));
                self.mark_config_dirty();
                // Entering FAST on DX12 can make the standing cap unreachable.
                self.set_fps_cap(self.video.fps_cap);
            }
            ui::VIDEO_ROW_MAX_FRAME_LATENCY => {
                let next = (self.video.max_frame_latency as i32 + direction - 1).rem_euclid(3) + 1;
                self.set_max_frame_latency(next as u32);
            }
            ui::VIDEO_ROW_FPS_CAP => self.begin_fps_cap_edit(),
            ui::VIDEO_ROW_BRIGHTNESS => self.set_gamma(self.video.gamma + direction as f32 * 0.05),
            ui::VIDEO_ROW_ANTI_ALIASING => self.cycle_anti_aliasing(direction),
            ui::VIDEO_ROW_TEXTURE_FILTER => self.cycle_texture_filter(direction),
            ui::VIDEO_ROW_PICMIP => {
                self.latched_console_cvars.remove("r_picmip");
                // Menu quality runs low -> high; r_picmip runs high -> low.
                const VALUES: [u32; 5] = [4, 3, 2, 1, 0];
                let current = VALUES
                    .iter()
                    .position(|value| *value == self.video.picmip.min(4))
                    .unwrap_or(0) as i32;
                let next = (current + direction).rem_euclid(VALUES.len() as i32) as usize;
                self.video.picmip = VALUES[next];
                self.render_command(RenderCommand::SetPicmip(self.video.picmip));
                self.console_status = format!(
                    "TEXTURE QUALITY: r_picmip {} - APPLY VIDEO SETTINGS TO RELOAD THE CURRENT MAP",
                    self.video.picmip
                );
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_DETAIL_TEXTURES => {
                self.video.detail_textures = !self.video.detail_textures;
                self.render_command(RenderCommand::SetDetailTextures(self.video.detail_textures));
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_PVS => {
                const MODES: [PvsMode; 4] =
                    [PvsMode::Off, PvsMode::Minimal, PvsMode::Full, PvsMode::Auto];
                let current = MODES
                    .iter()
                    .position(|mode| *mode == self.video.pvs_mode)
                    .unwrap_or(3) as i32;
                let next = (current + direction).rem_euclid(MODES.len() as i32) as usize;
                self.video.pvs_mode = MODES[next];
                self.render_command(RenderCommand::SetPvsMode(self.video.pvs_mode));
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_DISTANCE_CULL => {
                self.set_distance_cull_scale(
                    self.video.distance_cull_scale + direction as f32 * 0.5,
                );
            }
            ui::VIDEO_ROW_GPU_DRIVEN => {
                self.video.gpu_driven = !self.video.gpu_driven;
                self.sync_gpu_visibility();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_HIZ => {
                self.video.hiz_occlusion = !self.video.hiz_occlusion;
                self.sync_gpu_visibility();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_ENTITY_AMBIENT_LIGHTING => {
                let current = EntityAmbientLightingMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.entity_ambient_lighting)
                    .unwrap_or(0) as i32;
                let next = (current + direction)
                    .rem_euclid(EntityAmbientLightingMode::ALL.len() as i32)
                    as usize;
                self.video.entity_ambient_lighting = EntityAmbientLightingMode::ALL[next];
                self.sync_entity_ambient_lighting();
                self.mark_config_dirty();
                self.console_status = format!(
                    "ENTITY AMBIENT LIGHTING: {}",
                    self.video.entity_ambient_lighting.label()
                );
            }
            ui::VIDEO_ROW_PBR => {
                self.latched_console_cvars.remove("r_pbr");
                self.video.pbr = !self.video.pbr;
                self.mark_config_dirty();
                self.console_status = if self.map_prepare_restart_required() {
                    format!(
                        "PHYSICALLY BASED RENDERING (PBR): {} - MATERIAL SOURCE CHANGES ON APPLY / VID_RESTART",
                        if self.video.pbr { "ON" } else { "OFF" }
                    )
                } else {
                    format!(
                        "PHYSICALLY BASED RENDERING (PBR): {}",
                        if self.video.pbr { "ON" } else { "OFF" }
                    )
                };
            }
            ui::VIDEO_ROW_ASSET_OVERRIDES => {
                self.latched_console_cvars.remove("fs_allowassetoverrides");
                let mode = (i32::from(self.video.asset_override_mode()) + direction).rem_euclid(3) as u8;
                self.video.set_asset_override_mode(mode);
                self.mark_config_dirty();
                self.console_status = format!(
                    "ALLOW ASSET OVERRIDES: {}{}",
                    match mode {
                        2 => "ON",
                        1 => "ONLY FOR PBR - RETAIL ASSETS PROTECTED UNLESS AN ADDON SHIPS PBR MAPS",
                        _ => "OFF - RETAIL ASSETS PROTECTED",
                    },
                    if self.map_prepare_restart_required() {
                        " - APPLY VIDEO SETTINGS OR RUN VID_RESTART"
                    } else {
                        ""
                    }
                );
            }
            ui::VIDEO_ROW_GEN_NORMAL_MAPS => {
                self.latched_console_cvars.remove("r_gennormalmaps");
                self.video.gen_normal_maps = !self.video.gen_normal_maps;
                self.mark_config_dirty();
                if self.map_prepare_restart_required() {
                    self.console_status =
                        "GENERATED NORMAL MAPS: PRESS APPLY VIDEO SETTINGS OR RUN VID_RESTART"
                            .into();
                }
            }
            ui::VIDEO_ROW_POM => {
                // r_pom is a live/session-only cvar, not an archived video setting.
                self.video.pom = !self.video.pom;
                self.render_command(RenderCommand::SetPom(self.video.pom));
                self.console_status = format!("PARALLAX OCCLUSION MAPPING: {}", if self.video.pom { "ON" } else { "OFF" });
            }
            ui::VIDEO_ROW_PBR_CUBEMAPS => {
                self.video.pbr_cubemaps = !self.video.pbr_cubemaps;
                self.sync_pbr();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_DELUXE_MAPPING => {
                self.video.deluxe_mapping = !self.video.deluxe_mapping;
                self.sync_pbr();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_DELUXE_SPECULAR => {
                self.video.deluxe_specular =
                    (self.video.deluxe_specular + direction as f32 * 0.1).clamp(0.0, 1.0);
                self.sync_pbr();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_WORLD_LIGHTING | ui::VIDEO_ROW_VERTEX_LIGHTING => {
                let current = if !self.video.world_lighting {
                    0
                } else if self.video.vertex_lighting {
                    1
                } else {
                    2
                };
                let next = (current as i32 + direction).rem_euclid(3) as usize;
                self.set_world_lighting_quality(next);
            }
            ui::VIDEO_ROW_LIGHTMAP_ONLY => {
                self.video.lightmap_only = !self.video.lightmap_only;
                self.sync_classic_world_lighting();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_DYNAMIC_LIGHTS => {
                let current = DynamicLightsMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.dynamic_lights)
                    .unwrap_or(0) as i32;
                let next =
                    (current + direction).rem_euclid(DynamicLightsMode::ALL.len() as i32) as usize;
                self.video.dynamic_lights = DynamicLightsMode::ALL[next];
                self.sync_dynamic_lighting();
                self.mark_config_dirty();
                if matches!(
                    self.video.dynamic_lights,
                    DynamicLightsMode::RayTracedHardware
                ) {
                    self.console_status = "DYNAMIC LIGHTS: HARDWARE RT DIRECT LIGHTING (FORWARD+ FALLBACK IF UNAVAILABLE)".into();
                }
            }
            ui::VIDEO_ROW_DYNAMIC_LIGHT_DEBUG => {
                self.video.dynamic_light_debug = !self.video.dynamic_light_debug;
                self.render_command(RenderCommand::SetDynamicLightDebug(
                    self.video.dynamic_light_debug,
                ));
                self.console_status = format!(
                    "DYNAMIC LIGHT DEBUG VIEW: {}",
                    if self.video.dynamic_light_debug { "ON" } else { "OFF" }
                );
            }
            ui::VIDEO_ROW_PROMOTE_FX_LIGHTS => {
                self.video.promote_fx_lights = (i32::from(self.video.promote_fx_lights) + direction).rem_euclid(3) as u8;
                if let Some(session) = self.game_session.as_mut() {
                    session.promote_fx_lights = self.video.promote_fx_lights;
                }
                self.mark_config_dirty();
                self.console_status = format!(
                    "FX LIGHT PROMOTION: {}",
                    match self.video.promote_fx_lights { 0 => "OFF", 1 => "CONSERVATIVE", _ => "AGGRESSIVE" }
                );
            }
            ui::VIDEO_ROW_BAKED_LOCAL_GLOW => { self.video.baked_local_sources ^= 1; self.sync_lamp_shadow_sources(); self.mark_config_dirty(); }
            ui::VIDEO_ROW_BAKED_LOCAL_ADDITIVE => { self.video.baked_local_sources ^= 2; self.sync_lamp_shadow_sources(); self.mark_config_dirty(); }
            ui::VIDEO_ROW_BAKED_LOCAL_EMISSIVE => { self.video.baked_local_sources ^= 4; self.sync_lamp_shadow_sources(); self.mark_config_dirty(); }
            ui::VIDEO_ROW_BAKED_LOCAL_SURFACELIGHT => { self.video.baked_local_sources ^= 8; self.sync_lamp_shadow_sources(); self.mark_config_dirty(); }
            ui::VIDEO_ROW_BAKED_LOCAL_FX => { self.video.baked_local_sources ^= 16; self.sync_lamp_shadow_sources(); self.mark_config_dirty(); }
            ui::VIDEO_ROW_BAKED_LOCAL_FLARES => { self.video.baked_local_sources ^= 32; self.sync_lamp_shadow_sources(); self.mark_config_dirty(); }
            ui::VIDEO_ROW_PROMOTE_SHADER_GLOW => {
                self.video.promote_shader_glow = (i32::from(self.video.promote_shader_glow) + direction).rem_euclid(crate::ui::MAP_LIGHT_GAINS.len() as i32) as u8;
                self.sync_added_map_lights();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_PROMOTE_SHADER_ADDITIVE => {
                self.video.promote_shader_additive = (i32::from(self.video.promote_shader_additive) + direction).rem_euclid(crate::ui::MAP_LIGHT_GAINS.len() as i32) as u8;
                self.sync_added_map_lights();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_PROMOTE_SHADER_EMISSIVE => {
                self.video.promote_shader_emissive = (i32::from(self.video.promote_shader_emissive) + direction).rem_euclid(crate::ui::MAP_LIGHT_GAINS.len() as i32) as u8;
                self.sync_added_map_lights();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_GLOW_LIGHT_ESTIMATE => {
                self.video.glow_light_estimate = (i32::from(self.video.glow_light_estimate) + direction).rem_euclid(4) as u8;
                self.sync_added_map_lights();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_MAP_LIGHT_SIMULATION => {
                self.video.map_light_simulation = !self.video.map_light_simulation;
                self.sync_map_light_simulation();
                self.mark_config_dirty();
                self.console_status = format!(
                    ".MAP LIGHT SIMULATION: {}",
                    if self.video.map_light_simulation {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
            ui::VIDEO_ROW_MODERN_SABERS => {
                let styles = crate::fx::system::SABER_STYLES.len() as i32 + 1;
                let style = (i32::from(self.video.modern_sabers) + direction).rem_euclid(styles);
                let _ = self.set_console_cvar("r_modernSabers", &style.to_string());
            }
            ui::VIDEO_ROW_SABER_CORE_MODE => {
                let mode = (self.video.saber_core_mode as i32 + direction).rem_euclid(4);
                let _ = self.set_console_cvar("r_saberCoreMode", &mode.to_string());
            }
            ui::VIDEO_ROW_FLARES => {
                self.video.flares = (self.video.world_flare_mode() as i32 + direction).rem_euclid(3) as u8;
                self.video.world_flares = false;
                self.sync_world_flares();
                self.mark_config_dirty();
                self.console_status = format!("WORLD FLARES: {}", self.video.world_flare_mode_label());
            }
            ui::VIDEO_ROW_SABER_FLARES => {
                self.video.saber_flares = !self.video.saber_flares;
                self.mark_config_dirty();
                self.console_status =
                    format!("SABER FLARES: {}", if self.video.saber_flares { "ON" } else { "OFF" });
            }
            ui::VIDEO_ROW_SABER_IMPACT_FX => {
                self.video.saber_impact_fx = !self.video.saber_impact_fx;
                if let Some(session) = self.game_session.as_mut() {
                    session
                        .weapon_fx
                        .set_saber_impact_fx(self.video.saber_impact_fx);
                }
                self.mark_config_dirty();
                self.console_status = format!(
                    "SABER IMPACT EFFECTS: {}",
                    if self.video.saber_impact_fx {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
            ui::VIDEO_ROW_SABER_MARKS => {
                let current = ui::SaberMarkMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.saber_marks)
                    .unwrap_or(1) as i32;
                let next =
                    (current + direction).rem_euclid(ui::SaberMarkMode::ALL.len() as i32) as usize;
                self.video.saber_marks = ui::SaberMarkMode::ALL[next];
                if let Some(session) = self.game_session.as_mut() {
                    session.weapon_fx.set_saber_marks(self.video.saber_marks);
                }
                self.mark_config_dirty();
                self.console_status = format!(
                    "SABER MARKS: {}",
                    self.video.saber_marks.label().to_ascii_uppercase()
                );
            }
            ui::VIDEO_ROW_EMISSIVE_AREA_LIGHTS => {
                self.video.emissive_area_lights = (i32::from(self.video.emissive_area_lights) + direction).rem_euclid(crate::ui::MAP_LIGHT_GAINS.len() as i32) as u8;
                self.sync_added_map_lights();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_AMBIENT_OCCLUSION => {
                let index = match self.video.ambient_occlusion_mode() { 1 | 2 => 1, 3 => 2, _ => 0 };
                self.video.set_ambient_occlusion_mode([0, 2, 3][(index + direction).rem_euclid(3) as usize]);
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_DYNAMIC_SHADOWS => {
                let current = DynamicShadowsMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.dynamic_shadows)
                    .unwrap_or(0) as i32;
                let next =
                    (current + direction).rem_euclid(DynamicShadowsMode::ALL.len() as i32) as usize;
                self.video.dynamic_shadows = DynamicShadowsMode::ALL[next];
                self.video.cascaded_shadows =
                    self.video.dynamic_shadows.is_csm();
                self.sync_cascaded_shadows();
                self.mark_config_dirty();
                if self.video.dynamic_shadows == DynamicShadowsMode::Blob {
                    self.console_status =
                        "DYNAMIC SHADOWS: BLOB - OPENJK CG_SHADOWS 1 DROP SHADOWS".to_string();
                } else if self.video.dynamic_shadows == DynamicShadowsMode::EntityMap {
                    self.console_status =
                        "DYNAMIC SHADOWS: ENTITY MAP - PLAYERS/NPCS CAST FROM THE BAKED LIGHTGRID DIRECTION".to_string();
                }
            }
            ui::VIDEO_ROW_LOCAL_LIGHT_SHADOWS => {
                self.video.local_light_shadows = !self.video.local_light_shadows;
                self.sync_local_light_shadows();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_CONTACT_SHADOWS => {
                self.video.contact_shadows = !self.video.contact_shadows;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_SSR => {
                let current = ReflectionQuality::ALL
                    .iter()
                    .position(|quality| *quality == self.video.reflection_quality)
                    .unwrap_or(4) as i32;
                let next = (current + direction).clamp(0, ReflectionQuality::ALL.len() as i32 - 1)
                    as usize;
                self.video.reflection_quality = ReflectionQuality::ALL[next];
                self.reflection_quality_changed();
            }
            ui::VIDEO_ROW_PLANAR_REFLECTIONS => {
                self.video.reflection_debug = !self.video.reflection_debug;
                self.sync_post_effects();
            }
            ui::VIDEO_ROW_PLANAR_REFLECTION_DEBUG => {
                let current = PlanarReflectionDebugMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.planar_reflection_debug)
                    .unwrap_or(0) as i32;
                let next = (current + direction)
                    .rem_euclid(PlanarReflectionDebugMode::ALL.len() as i32)
                    as usize;
                self.video.planar_reflection_debug = PlanarReflectionDebugMode::ALL[next];
                self.sync_planar_reflection_debug();
            }
            ui::VIDEO_ROW_HDR => {
                let next = if self.video.hdr_mode() == 0 { "1" } else { "0" };
                let _ = self.cvar_set_r_hdr("r_hdr", next);
                if self.map_prepare_restart_required() {
                    self.console_status =
                        "HDR / FLOAT LIGHTMAP FORMAT: PRESS APPLY VIDEO SETTINGS OR RUN VID_RESTART".into();
                }
            }
            ui::VIDEO_ROW_FLOAT_LIGHTMAP => {
                self.latched_console_cvars.remove("r_floatlightmap");
                self.video.float_lightmap = !self.video.float_lightmap;
                self.mark_config_dirty();
                if self.map_prepare_restart_required() {
                    self.console_status =
                        "FLOAT LIGHTMAPS: PRESS APPLY VIDEO SETTINGS OR RUN VID_RESTART".into();
                }
            }
            ui::VIDEO_ROW_TONE_MAPPING => self.set_tone_mapping_strength(
                self.video.tone_mapping + direction as f32 * 0.05,
            ),
            ui::VIDEO_ROW_AUTO_EXPOSURE => self.set_auto_exposure_strength(
                self.video.auto_exposure + direction as f32 * 0.05,
            ),
            ui::VIDEO_ROW_GLOW => {
                let current = GlowMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.glow)
                    .unwrap_or(0) as i32;
                let next = (current + direction).rem_euclid(GlowMode::ALL.len() as i32) as usize;
                self.video.glow = GlowMode::ALL[next];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_MOTION_BLUR => self.set_motion_blur_strength(
                self.video.motion_blur_strength + direction as f32 * 0.05,
            ),
            ui::VIDEO_ROW_DEPTH_OF_FIELD => self.set_depth_of_field_strength(
                self.video.depth_of_field_strength + direction as f32 * 0.05,
            ),
            ui::VIDEO_ROW_DOF_QUALITY => self.cycle_dof_quality(direction),
            ui::VIDEO_ROW_CRT_STYLE => {
                let current = CrtStyle::ALL.iter().position(|v| *v == self.video.crt_style).unwrap_or(0) as i32;
                let next = (current + direction).rem_euclid(CrtStyle::ALL.len() as i32) as usize;
                self.set_crt_style(CrtStyle::ALL[next]);
            }
            ui::VIDEO_ROW_CRT_SCOPE => {
                let current = CrtScope::ALL.iter().position(|v| *v == self.video.crt_scope).unwrap_or(0) as i32;
                let next = (current + direction).rem_euclid(CrtScope::ALL.len() as i32) as usize;
                self.set_crt_scope(CrtScope::ALL[next]);
            }
            ui::VIDEO_ROW_CRT_QUALITY => {
                let current = CrtQuality::ALL.iter().position(|v| *v == self.video.crt_quality).unwrap_or(0) as i32;
                let next = (current + direction).rem_euclid(CrtQuality::ALL.len() as i32) as usize;
                self.set_crt_quality(CrtQuality::ALL[next]);
            }
            ui::VIDEO_ROW_CRT_REFERENCE => {
                let current = CrtReferenceResolution::ALL.iter().position(|v| *v == self.video.crt_reference).unwrap_or(0) as i32;
                let next = (current + direction).rem_euclid(CrtReferenceResolution::ALL.len() as i32) as usize;
                self.set_crt_reference(CrtReferenceResolution::ALL[next]);
            }
            ui::VIDEO_ROW_CRT_MASK => {
                let current = CrtMask::ALL.iter().position(|v| *v == self.video.crt_mask).unwrap_or(1) as i32;
                let next = (current + direction).rem_euclid(CrtMask::ALL.len() as i32) as usize;
                self.set_crt_mask(CrtMask::ALL[next]);
            }
            ui::VIDEO_ROW_CRT_SCANLINE => self.set_crt_scanline(self.video.crt_scanline + direction as f32 * 0.05),
            ui::VIDEO_ROW_CRT_SHARPNESS => self.set_crt_sharpness(self.video.crt_sharpness + direction as f32 * 0.25),
            ui::VIDEO_ROW_CRT_MASK_INTENSITY => self.set_crt_mask_intensity(self.video.crt_mask_intensity + direction as f32 * 0.05),
            ui::VIDEO_ROW_CRT_CURVATURE => self.set_crt_curvature(self.video.crt_curvature + direction as f32 * 0.01),
            ui::VIDEO_ROW_CRT_CORNER => self.set_crt_corner(self.video.crt_corner + direction as f32 * 0.5),
            ui::VIDEO_ROW_HALATION => {
                self.video.halation = !self.video.halation;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_CHROMATIC_ABERRATION => {
                let step = if self.video.chromatic_aberration < 1.0 {
                    0.05
                } else if self.video.chromatic_aberration < 10.0 {
                    0.5
                } else {
                    5.0
                };
                self.set_chromatic_aberration_strength(
                    self.video.chromatic_aberration + direction as f32 * step,
                );
            }
            ui::VIDEO_ROW_VIGNETTE => {
                self.video.vignette = !self.video.vignette;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_FILM_GRAIN => self
                .set_film_grain_strength(self.video.film_grain_strength + direction as f32 * 0.05),
            ui::VIDEO_ROW_COLOR_LUT => {
                let all = ColorLutPreset::all();
                let current = all
                    .iter()
                    .position(|preset| *preset == self.video.color_lut)
                    .unwrap_or(0) as i32;
                let next = (current + direction).rem_euclid(all.len() as i32) as usize;
                self.set_color_lut(all[next]);
            }
            ui::VIDEO_ROW_LUT_STRENGTH => {
                self.set_color_lut_strength(self.video.color_lut_strength + direction as f32 * 0.05)
            }
            ui::VIDEO_ROW_WIREFRAME => {
                if self.wireframe_supported {
                    self.video.wireframe_mask = if self.video.wireframe_mask == 0 {
                        ui::wireframe::MAP
                    } else {
                        0
                    };
                    self.render_command(RenderCommand::SetWireframeMask(self.video.wireframe_mask));
                    self.mark_config_dirty();
                } else {
                    self.console_status = "WIREFRAME OVERLAY IS NOT SUPPORTED BY THIS GPU".into();
                }
            }
            ui::VIDEO_ROW_CULL_DEBUG => {
                let next=(self.video.cull_debug.index() as i32 + direction).rem_euclid(CullDebugMode::ALL.len() as i32) as usize;
                self.video.cull_debug = CullDebugMode::ALL[next];
                self.sync_cull_debug();
            }
            ui::VIDEO_ROW_DRAW_FPS => {
                self.video.draw_fps =
                    crate::performance::overlay::step_preset(self.video.draw_fps, direction);
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_DEVELOPER_TOOLS => {
                self.video.developer_level =
                    ((i32::from(self.video.developer_level) + direction).rem_euclid(4)) as u8;
                self.video.developer_tools = self.video.developer_level != 0;
                crate::logging::set_developer_level(self.video.developer_level);
                if !self.video.developer_tools {
                    self.forget_trace();
                    self.render_command(RenderCommand::ClearSurfaceInspection);
                }
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_RENDERER_VERBOSE => {
                self.video.renderer_verbose =
                    ((i32::from(self.video.renderer_verbose) + direction).rem_euclid(4)) as u8;
                crate::logging::set_renderer_verbose_level(self.video.renderer_verbose);
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_PERF_TRACE => {
                self.video.perf_trace = !self.video.perf_trace;
                self.render_command(RenderCommand::SetPerfTrace(self.video.perf_trace));
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_GPU_TIMINGS => {
                self.video.gpu_timings = !self.video.gpu_timings;
                self.render_command(RenderCommand::SetGpuTimings(self.video.gpu_timings));
            }
            ui::VIDEO_ROW_FX_GEOMETRY => {
                let current = FxGeometryMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.fx_geometry)
                    .unwrap_or(0) as i32;
                let next =
                    (current + direction).rem_euclid(FxGeometryMode::ALL.len() as i32) as usize;
                self.video.fx_geometry = FxGeometryMode::ALL[next];
                self.mark_config_dirty();
                self.console_status = format!("FX GEOMETRY: {}", self.video.fx_geometry.label());
            }
            ui::VIDEO_ROW_FX_PHYSICS => {
                const MODES: [u32; 3] = [
                    crate::fx::FX_PHYSICS_OFF,
                    crate::fx::FX_PHYSICS_AUTHORED,
                    crate::fx::FX_PHYSICS_ALL,
                ];
                let current = MODES
                    .iter()
                    .position(|mode| *mode == self.video.fx_physics)
                    .unwrap_or(1) as i32;
                self.video.fx_physics =
                    MODES[(current + direction).rem_euclid(MODES.len() as i32) as usize];
                self.apply_fx_physics();
                self.mark_config_dirty();
                self.console_status = format!(
                    "FX PHYSICS: {}",
                    crate::fx::physics_label(self.video.fx_physics)
                );
            }
            ui::VIDEO_ROW_FX_LOD => {
                const MODES: [u32; 3] = [
                    crate::fx::FX_LOD_OFF,
                    crate::fx::FX_LOD_AUTHORED,
                    crate::fx::FX_LOD_ADAPTIVE,
                ];
                let current = MODES
                    .iter()
                    .position(|mode| *mode == self.video.fx_lod)
                    .unwrap_or(2) as i32;
                self.video.fx_lod =
                    MODES[(current + direction).rem_euclid(MODES.len() as i32) as usize];
                self.apply_fx_lod();
                self.mark_config_dirty();
                self.console_status =
                    format!("FX LOD: {}", crate::fx::lod_label(self.video.fx_lod));
            }
            ui::VIDEO_ROW_DRAW_TRIGGERS => {
                self.video.draw_triggers = !self.video.draw_triggers;
                self.sync_debug_volumes();
                self.console_status = format!(
                    "DRAW TRIGGERS: {}",
                    if self.video.draw_triggers {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
            ui::VIDEO_ROW_DRAW_CLIP_BRUSHES => {
                self.video.draw_clip_brushes = !self.video.draw_clip_brushes;
                self.sync_debug_volumes();
                self.console_status = format!(
                    "DRAW CLIP BRUSHES: {}",
                    if self.video.draw_clip_brushes {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
            ui::VIDEO_ROW_DRAW_SLICKS => self.set_draw_slicks(!self.video.draw_slicks),
            ui::VIDEO_ROW_DRAW_ENTITIES => {
                self.set_draw_entities(!self.video.draw_entities);
                self.console_status = format!(
                    "DRAW ENTITIES: {}",
                    if self.video.draw_entities {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
            ui::VIDEO_ROW_DRAW_MAP_MODELS => {
                self.video.draw_map_models = !self.video.draw_map_models;
                self.mark_config_dirty();
                self.console_status = format!(
                    "MAP MODELS: {}",
                    if self.video.draw_map_models {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
            ui::VIDEO_ROW_FX_ZERO_ALPHA_DISCARD => {
                self.video.fx_zero_alpha_discard = !self.video.fx_zero_alpha_discard;
                self.render_command(RenderCommand::SetFxZeroAlphaDiscard(
                    self.video.fx_zero_alpha_discard,
                ));
                self.mark_config_dirty();
                self.console_status = format!(
                    "FX ZERO-ALPHA DISCARD: {}",
                    if self.video.fx_zero_alpha_discard {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
            ui::VIDEO_ROW_GHOUL2_SKINNING => {
                let current = Ghoul2SkinningMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.ghoul2_skinning)
                    .unwrap_or(0) as i32;
                let next =
                    (current + direction).rem_euclid(Ghoul2SkinningMode::ALL.len() as i32) as usize;
                self.video.ghoul2_skinning = Ghoul2SkinningMode::ALL[next];
                self.mark_config_dirty();
                self.console_status =
                    format!("GHOUL2 SKINNING: {}", self.video.ghoul2_skinning.label());
            }
            ui::VIDEO_ROW_GHOUL2_LOD_BIAS => {
                self.video.ghoul2_lod_bias = (self.video.ghoul2_lod_bias + direction).clamp(0, 8);
                self.render_command(RenderCommand::SetBspModelLod {
                    scale: self.video.lod_scale, bias: self.video.ghoul2_lod_bias, debug: self.video.md3_lod_debug,
                    enabled: self.video.md3_auto_lod && self.video.bsp_model_lod,
                });
                self.mark_config_dirty();
                self.console_status = format!("MODEL LOD BIAS: {}", self.video.ghoul2_lod_bias);
            }
            ui::VIDEO_ROW_GHOUL2_BATCH_DRAWS => {
                let current = Ghoul2BatchMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.ghoul2_batch_draws)
                    .unwrap_or(1) as i32;
                let next =
                    (current + direction).rem_euclid(Ghoul2BatchMode::ALL.len() as i32) as usize;
                self.video.ghoul2_batch_draws = Ghoul2BatchMode::ALL[next];
                self.render_command(RenderCommand::SetGhoul2BatchDraws(
                    self.video.ghoul2_batch_draws,
                ));
                self.mark_config_dirty();
                self.console_status = format!(
                    "GHOUL2 BATCH DRAWS: {}",
                    self.video.ghoul2_batch_draws.label()
                );
            }
            ui::VIDEO_ROW_GHOUL2_EARLY_CULL => {
                self.video.ghoul2_early_cull = !self.video.ghoul2_early_cull;
                self.mark_config_dirty();
                self.console_status = format!(
                    "GHOUL2 EARLY CULL: {}",
                    if self.video.ghoul2_early_cull {
                        "ON"
                    } else {
                        "OFF"
                    }
                );
            }
            ui::VIDEO_ROW_RENDER_BACKEND => self.cycle_renderer_backend(direction),
            ui::VIDEO_ROW_GPU_ADAPTER => {
                self.latched_console_cvars.remove("r_gpuadapter");
                self.video.gpu_adapter = (i32::from(self.video.gpu_adapter) + direction).rem_euclid(4) as u8;
                self.mark_config_dirty();
            },
            ui::VIDEO_ROW_BAKED_AO_SAMPLES => {
                const VALUES: [u32; 5] = [8, 16, 32, 64, 128];
                let current = VALUES
                    .iter()
                    .position(|&v| v == self.video.static_bsp_ao_samples)
                    .unwrap_or(2) as i32;
                self.video.static_bsp_ao_samples =
                    VALUES[(current + direction).rem_euclid(VALUES.len() as i32) as usize];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_BAKED_AO_RESOLUTION => {
                let values = ui::STATIC_BSP_AO_TEXELS;
                let current = values
                    .iter()
                    .position(|&v| v == self.video.static_bsp_ao_texel)
                    .unwrap_or(2) as i32;
                self.video.static_bsp_ao_texel =
                    values[(current + direction).rem_euclid(values.len() as i32) as usize];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_BAKED_AO_STRENGTH => {
                const VALUES: [u32; 4] = [25, 50, 75, 100];
                let current = VALUES
                    .iter()
                    .position(|&v| v == self.video.static_bsp_ao_strength)
                    .unwrap_or(2) as i32;
                self.video.static_bsp_ao_strength =
                    VALUES[(current + direction).rem_euclid(VALUES.len() as i32) as usize];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_BAKED_AO_RANGE => {
                const VALUES: [u32; 4] = [50, 100, 150, 200];
                let current = VALUES
                    .iter()
                    .position(|&v| v == self.video.static_bsp_ao_range)
                    .unwrap_or(1) as i32;
                self.video.static_bsp_ao_range =
                    VALUES[(current + direction).rem_euclid(VALUES.len() as i32) as usize];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_BAKED_AO_CURRENT_CELL => {
                self.video.static_bsp_ao_current_cell = !self.video.static_bsp_ao_current_cell;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::VIDEO_ROW_VID_RESTART if self.video_restart_required() => {
                self.apply_video_settings();
                return;
            }
            ui::VIDEO_ROW_VID_RESTART => {}
            _ => {}
        }
        self.publish_ui();
    }

    pub(in crate::app) fn set_environment_quality_segment(&mut self, row: usize, target: usize) {
        self.environment_selected = row;
        match row {
            ui::ENV_ROW_CLOUD_RENDER_RESOLUTION => {
                const VALUES: [CloudRenderResolution; 4] = [
                    CloudRenderResolution::Quarter,
                    CloudRenderResolution::Half,
                    CloudRenderResolution::ThreeQuarter,
                    CloudRenderResolution::Full,
                ];
                let Some(value) = VALUES.get(target).copied() else {
                    return;
                };
                if self.video.cloud_render_resolution != value {
                    self.video.cloud_render_resolution = value;
                    self.sync_post_effects();
                    self.mark_config_dirty();
                }
            }
            ui::ENV_ROW_FOOTPRINTS => {
                let Some(value) = FootprintMode::ALL.get(target).copied() else {
                    return;
                };
                if self.video.footprints != value {
                    self.video.footprints = value;
                    self.render_command(RenderCommand::SetFootprintMode(self.video.footprints));
                    self.footprints_chosen();
                    self.mark_config_dirty();
                }
            }
            _ => return,
        }
        self.publish_ui();
    }

    /// Gate the existing promoted-water player interactions without erasing
    /// the user's ocean/lake preferences. Regular uses the JKA shader on
    /// unpromoted water; only Enhanced enables promoted mesh interactions.
    /// RenderCommand carries canonical
    /// (unresolved) settings: Renderer::set_ocean_settings resolves exactly once.
    /// Otherwise Hybrid transparency multipliers would be applied twice.
    pub(in crate::app) fn effective_ocean_settings(&self) -> crate::ocean::OceanSettings {
        let mut settings = self.video.ocean_settings;
        settings.interaction &= self.video.water_wake == 2;
        // A single strength setting drives all supported backends. Lake wakes
        // has a [0,10] gain range; keep its legacy stored preference intact.
        settings.lake.wake_strength = if settings.interaction {
            settings.interaction_strength.clamp(0.0, 10.0)
        } else { 0.0 };
        // A map (jaPRO) ocean drives the shared Blue Water/Hybrid simulation:
        // those backends have one FFT for every pool, so the map's waves are
        // the shared waves.
        if let (Some(ocean), Some(sea)) = (self.authored_oceans.first(), self.hybrid_sailing_sea()) {
            ocean.apply_to_hybrid(&sea, &mut settings);
        }
        settings
    }

    /// The map ocean's sea (`BG_SailingSea`, the waves physics floats in) when
    /// it drives the shared Blue Water/Hybrid simulation: those backends have
    /// one FFT for every pool, so the map's waves are the shared waves.
    pub(in crate::app) fn hybrid_sailing_sea(&self) -> Option<jka_movement::SailingSea> {
        let settings = &self.video.ocean_settings;
        if settings.backend != 2 {
            return None;
        }
        jka_movement::sailing_sea(self.authored_oceans.first()?.index)
    }

    /// Sends the map sea's physics waves to the renderer's FFT when they change
    /// (a preset, the weather, or the backend switching to/from Hybrid).
    pub(in crate::app) fn publish_sailing_sea(&mut self) {
        let sea = self.hybrid_sailing_sea();
        if sea != self.sailing_sea_published {
            self.sailing_sea_published = sea.clone();
            self.render_command(RenderCommand::SetSailingSea(sea.map(std::sync::Arc::new)));
            self.render_command(RenderCommand::SetOceanSettings(self.effective_ocean_settings()));
        }
    }

    /// Single ocean selector. No promotion uses the existing resource-off path,
    /// so stock BSP/JKA water returns rather than an invisible promoted mesh.
    /// `r_oceanType`: 0 off, else backend + 1.
    pub(in crate::app) fn ocean_type(&self) -> u8 {
        if !self.video.ocean { 0 } else { self.video.ocean_settings.backend + 1 }
    }

    pub(in crate::app) fn set_ocean_type(&mut self, ocean_type: u8) {
        // 1 and 2 are not types of their own (2 is an alias for Hybrid).
        let ocean_type = if matches!(ocean_type, 1 | 2) { 3 } else { ocean_type.min(5) };
        let enabled = ocean_type != 0;
        if enabled {
            self.video.ocean_settings.backend = ocean_type - 1;
        }
        self.video.ocean = enabled;
        if let Some(session) = self.game_session.as_mut() {
            session.ocean_ninja_enabled = jka_ninja::INCLUDED && self.video.ocean && self.video.ocean_settings.ninja_wake_requested();
            session.ocean_interaction_enabled = enabled
                && self.video.ocean_settings.interaction && self.video.water_wake == 2;
        }
        // Prepare settings before enabling: this also switches the simulation
        // when both backends happen to already have GPU resources.
        self.commit_ocean_settings();
        if !enabled || self.applied_ocean {
            self.render_command(RenderCommand::SetOceanEnabled(enabled));
        } else {
            self.console_status = "OCEAN: PRESS APPLY VIDEO SETTINGS TO ENABLE PROMOTION".into();
        }
    }

    /// Brings loaded or edited ocean settings to their effective form: shared
    /// wind and sanitized ranges.
    pub(in crate::app) fn normalize_ocean_settings(&mut self) {
        self.video.ocean_settings.wind = self.effective_weather_wind();
        self.video.ocean_settings = self.video.ocean_settings.sanitize();
    }

    pub(in crate::app) fn commit_ocean_settings(&mut self) {
        if let Some(session) = self.game_session.as_mut() {
            if self.video.ocean_settings.marine_fish <= 0.0 {
                if let Some(sound) = session.sound_presenter.as_mut() { sound.stop_marine_sounds(); }
            }
            session.lake_wakes_enabled = self.video.water_wake == 2 && self.video.ocean && self.video.ocean_settings.backend == 3 && self.video.ocean_settings.interaction && self.video.ocean_settings.interaction_strength > 0.0;
            session.ocean_ninja_enabled = jka_ninja::INCLUDED && self.video.ocean && self.video.ocean_settings.ninja_wake_requested();
            session.ocean_interaction_enabled = self.video.ocean
                && self.video.ocean_settings.interaction && self.video.water_wake == 2;
        }
        self.normalize_ocean_settings();
        self.render_command(RenderCommand::SetOceanSettings(self.effective_ocean_settings()));
        self.publish_authored_oceans();
        self.mark_config_dirty();
        self.publish_ui();
    }

    pub(in crate::app) fn publish_authored_oceans(&mut self) {
        let mut oceans = self.authored_oceans.clone();
        // A map ocean keeps the map's wind (jaPRO misc_dynamic_weather, which
        // the server owns); only oceans without one take the local wind.
        let wind = self.effective_weather_wind();
        for ocean in oceans.iter_mut().filter(|ocean| !ocean.server_wind) {
            ocean.wind = wind;
        }
        self.render_command(RenderCommand::SetAuthoredOceans(oceans));
    }

    pub(in crate::app) fn refresh_authored_oceans(&mut self) {
        use crate::ocean::authoring::{AuthoredOcean, CS_OCEANS, CS_WEATHER};
        let mut oceans = if self.game_session.is_none() {
            self.map_authored_oceans.clone()
        } else {
            Vec::new()
        };
        let mut map_wind_changed = false;
        if let Some(session) = &self.game_session {
            // jaPRO sailing prediction runs the server's own analytic ocean;
            // push each changed CS_SAILING_OCEANS string into the native BG state.
            for index in 0..8 {
                let bytes = session.client_game.configstring(CS_OCEANS + index as u16);
                if bytes != self.sailing_ocean_states[index].as_deref() {
                    self.sailing_ocean_states[index] = bytes.map(<[u8]>::to_vec);
                    if let Some(bytes) = bytes {
                        jka_movement::sailing_apply_ocean_state(index, bytes);
                    }
                }
            }
            // The map wind (misc_dynamic_weather) shapes the sea's spectrum.
            for index in 0..self.sailing_weather_states.len() {
                let bytes = session.client_game.configstring(CS_WEATHER + index as u16);
                if bytes != self.sailing_weather_states[index].as_deref() {
                    self.sailing_weather_states[index] = bytes.map(<[u8]>::to_vec);
                    map_wind_changed = true;
                    if let Some(bytes) = bytes {
                        jka_movement::sailing_apply_weather_state(index, bytes);
                    }
                }
            }
            for index in 0..8 {
                let Some(bytes) = session.client_game.configstring(CS_OCEANS + index as u16) else {
                    continue;
                };
                if let Some(mut ocean) = AuthoredOcean::parse(index, bytes) {
                    if let Some(weather) = session
                        .client_game
                        .configstring(CS_WEATHER + ocean.weather as u16)
                    {
                        ocean.apply_weather(weather);
                    }
                    oceans.push(ocean);
                }
            }
        }
        if oceans != self.authored_oceans {
            self.authored_oceans = oceans;
            if let Some(sound) = self.game_session.as_mut().and_then(|session| session.sound_presenter.as_mut()) {
                sound.set_underwater_oceans(&self.authored_oceans);
            }
            self.publish_authored_oceans();
            // Blue Water/Hybrid take the map ocean through the shared settings.
            self.render_command(RenderCommand::SetOceanSettings(self.effective_ocean_settings()));
            map_wind_changed = true;
        }
        if map_wind_changed && !self.video.weather_wind_custom {
            self.sync_post_effects();
        }
        self.publish_sailing_sea();
        if let Some(net) = &self.net {
            self.render_command(RenderCommand::SetOceanTime(
                net.session().server_time() as f32 * 0.001,
            ));
        } else if let Some(time) = self
            .game_session
            .as_ref()
            .and_then(|s| s.timeline.as_ref())
            .map(|t| t.target_time_ms(Instant::now()))
        {
            self.render_command(RenderCommand::SetOceanTime(time as f32 * 0.001));
        }
    }

    /// `sailingdebug`: line from the predicted head straight down to the
    /// predicted (server-physics) ocean surface, plus crosses for what Hybrid's
    /// analytic swell draws. Rebuilt every tick while on; a few vertices.
    pub(in crate::app) fn update_sailing_debug(&mut self) {
        if !self.sailing_debug {
            return;
        }
        let Some(ps) = self.predictor.predicted() else { return };
        let origin = [
            ps.field_f32("origin[0]").unwrap_or(0.0),
            ps.field_f32("origin[1]").unwrap_or(0.0),
            ps.field_f32("origin[2]").unwrap_or(0.0),
        ];
        let command_time = ps.field_i32("commandTime").unwrap_or(0);
        let eye = [origin[0], origin[1], origin[2] + ps.field_i32("viewheight").unwrap_or(0) as f32];
        let render_time = self.net.as_ref().map(|net| net.session().server_time()).unwrap_or(command_time);
        let mut mesh = jka_assets::bsp::DebugVolumeMesh::default();
        let cross = |mesh: &mut jka_assets::bsp::DebugVolumeMesh, z: f32, arm: f32, color: [u8; 4]| {
            mesh.push_line([eye[0] - arm, eye[1], z], [eye[0] + arm, eye[1], z], color);
            mesh.push_line([eye[0], eye[1] - arm, z], [eye[0], eye[1] + arm, z], color);
        };
        const YELLOW: [u8; 4] = [0xFF, 0xE0, 0x20, 0xFF];
        const MAGENTA: [u8; 4] = [0xFF, 0x30, 0xFF, 0xFF];
        // Server physics: the native BG surface prediction swims in.
        let physics_here = jka_movement::sailing_wave_height(eye[0], eye[1], command_time);
        if let Some(surface) = physics_here {
            mesh.push_line(eye, [eye[0], eye[1], surface], YELLOW);
            cross(&mut mesh, surface, 64.0, YELLOW);
        }
        // Console readout, twice a second: player vs physics at the player's XY,
        // and rendered (GPU probe) vs physics at the camera's XY and render clock.
        let now = Instant::now();
        if self.sailing_debug_print.is_none_or(|last| now.duration_since(last).as_millis() >= 500) {
            self.sailing_debug_print = Some(now);
            let fmt = |v: Option<f32>| v.map_or("-".to_owned(), |v| format!("{v:.0}"));
            let diff = |a: Option<f32>, b: Option<f32>| fmt(a.zip(b).map(|(a, b)| a - b));
            let drawn = crate::ocean::authoring::SAILING_DEBUG_DRAWN.lock().ok().and_then(|slot| *slot);
            let (camera, drawn_at_camera) = drawn.map_or((None, None), |(c, d)| (Some(c), d));
            let physics_at_camera = camera.and_then(|c| jka_movement::sailing_wave_height(c[0], c[1], render_time));
            self.push_console_line(format!(
                "SAILING player feet={:.0} eye={:.0} physics_surface={} eye-surface={} | camera ({}) drawn={} physics={} drawn-physics={} | t_cmd={} t_render={}",
                origin[2] - 24.0, eye[2], fmt(physics_here), diff(Some(eye[2]), physics_here),
                camera.map_or("-".to_owned(), |c| format!("{:.0} {:.0}", c[0], c[1])),
                fmt(drawn_at_camera), fmt(physics_at_camera), diff(drawn_at_camera, physics_at_camera),
                command_time, render_time,
            ));
            // Per-tile significant heights as drawn; physics sums big + medium,
            // so only the small (fine chop) tile is drawn without physics.
            if let Some((heights, blend)) = crate::ocean::authoring::SAILING_DEBUG_TILES.lock().ok().and_then(|slot| *slot) {
                let units = crate::ocean::OCEAN_UNITS_PER_METER;
                let hs = heights.map(|h| h * units * blend);
                self.push_console_line(format!(
                    "SAILING tiles Hs (as drawn, blend {blend:.2}): big={:.0}u medium={:.0}u small={:.0}u (not in physics, ~{:.0}u RMS) | map sea waves={}",
                    hs[0], hs[1], hs[2], hs[2] / 4.0,
                    self.sailing_sea_published.as_ref().map_or(0, |sea| sea.waves.len()),
                ));
            }
            // What Hybrid is actually drawing with (after any map ocean replaced
            // the menu values), so devmap and server can be compared line by line.
            let s = self.effective_ocean_settings();
            let swell = s.hybrid_swell;
            let bw = s.blue_water_waves;
            self.push_console_line(format!(
                "SAILING hybrid source={} | swell amp={:.0}u len={:.0}u steep={:.2} dir={:.0} speed={:.0} absolute={} | fft_blend={:.2} | fft Hs={:.2}m peak_len={:.1}m chop={:.2} wind={:.1}m/s dir={:.0} | long={} medium={} medium_detail={:.2} small_detail={:.2}",
                if self.authored_oceans.is_empty() { "menu" } else { "map" },
                swell.amplitude, swell.wavelength, swell.steepness, swell.direction, swell.speed, s.hybrid_swell_absolute,
                s.hybrid_fft_blend,
                bw.height, bw.wavelength, bw.choppiness, bw.wind_speed, bw.direction,
                s.long_waves, s.medium_waves, s.medium_wave_detail, s.small_wave_detail,
            ));
        }
        // The physics surface at the render clock (magenta): where the drawn
        // water should be when the two agree.
        if let Some(surface) = jka_movement::sailing_wave_height(eye[0], eye[1], render_time) {
            cross(&mut mesh, surface, 48.0, MAGENTA);
        }
        self.render_command(RenderCommand::SetEntityMarkers(Some(mesh)));
    }

    pub(in crate::app) fn change_environment_setting(&mut self, direction: i32) {
        match self.environment_selected {
            ui::ENV_ROW_FOG_MODE => {
                self.video.fog_mode = match self.video.fog_mode {
                    FogMode::Off => FogMode::LegacyDrawFog1,
                    FogMode::LegacyDrawFog1 => FogMode::LegacyDrawFog2,
                    FogMode::LegacyDrawFog2 => FogMode::Volumetric,
                    FogMode::Volumetric => FogMode::Off,
                };
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_FOG_STRENGTH => {
                self.set_fog_strength(self.video.fog_strength + direction as f32 * 0.5);
            }
            ui::ENV_ROW_BLUE_SKY_AERIAL => {
                self.video.blue_water_environment.aerial_perspective =
                    !self.video.blue_water_environment.aerial_perspective;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_CLOUDS => {
                self.video.clouds = !self.video.clouds;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_CLOUD_TYPE => {
                let current = CloudType::ALL
                    .iter()
                    .position(|kind| *kind == self.video.cloud_type)
                    .unwrap_or(0) as i32;
                let next = (current + direction).rem_euclid(CloudType::ALL.len() as i32) as usize;
                self.video.cloud_type = CloudType::ALL[next];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_CLOUD_QUALITY => {
                self.set_cloud_quality(self.video.cloud_quality + direction as f32 * 0.05)
            }
            ui::ENV_ROW_CLOUD_COVERAGE => {
                self.set_cloud_coverage(self.video.cloud_coverage + direction as f32 * 0.05)
            }
            ui::ENV_ROW_CLOUD_HEIGHT => {
                self.set_cloud_height(self.video.cloud_height + direction as f32 * 128.0)
            }
            ui::ENV_ROW_CLOUD_THICKNESS => {
                self.set_cloud_thickness(self.video.cloud_thickness + direction as f32 * 128.0)
            }
            ui::ENV_ROW_WEATHER_WIND_SPEED => {
                self.set_weather_wind_speed(self.effective_weather_wind().speed + direction as f32 * 5.0 * 0.514_444 * crate::ocean::OCEAN_UNITS_PER_METER)
            }
            ui::ENV_ROW_WEATHER_WIND_DIRECTION => self.set_weather_wind_direction(
                self.effective_weather_wind().direction + direction as f32 * 15.0,
            ),
            ui::ENV_ROW_WEATHER_GUST_STRENGTH => self
                .set_weather_gust_strength(self.effective_weather_wind().gust + direction as f32 * 0.05),
            ui::ENV_ROW_WEATHER_DIRECTION_VARIATION => self.set_weather_direction_variation(
                self.effective_weather_wind().shift + direction as f32 * 5.0,
            ),
            ui::ENV_ROW_WIND_VISUALS => {
                self.set_wind_visuals(self.video.wind_visuals + direction as f32 * 0.1)
            }
            ui::ENV_ROW_CLOUD_SHADOWS => {
                self.video.cloud_shadows = !self.video.cloud_shadows;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_CLOUD_RENDER_RESOLUTION => {
                let current = CloudRenderResolution::ALL
                    .iter()
                    .position(|mode| *mode == self.video.cloud_render_resolution)
                    .unwrap_or(1) as i32;
                let next = (current + direction).rem_euclid(CloudRenderResolution::ALL.len() as i32)
                    as usize;
                self.video.cloud_render_resolution = CloudRenderResolution::ALL[next];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_CLOUD_TEMPORAL => {
                self.video.cloud_temporal = !self.video.cloud_temporal;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_RAIN => {
                // Step through "Map authored" (0), then every weather type.
                let all = crate::world_effects::WeatherType::ALL;
                let current = self.video.weather_type.map_or(0, |choice| {
                    all.iter().position(|weather| *weather == choice).map_or(0, |index| index + 1)
                }) as i32;
                let next = (current + direction).rem_euclid(all.len() as i32 + 1) as usize;
                self.set_weather_choice(next.checked_sub(1).map(|index| all[index]));
            }
            ui::ENV_ROW_RAIN_GLASS => {
                self.video.rain_glass = !self.video.rain_glass;
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_RAIN_INTENSITY => {
                let current = RainIntensity::ALL
                    .iter()
                    .position(|intensity| *intensity == self.video.rain_intensity)
                    .unwrap_or(1) as i32;
                let next =
                    (current + direction).rem_euclid(RainIntensity::ALL.len() as i32) as usize;
                self.video.rain_intensity = RainIntensity::ALL[next];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_PUDDLE_WATER => {
                let current = PuddleQuality::ALL
                    .iter()
                    .position(|quality| *quality == self.video.puddle_quality)
                    .unwrap_or(1) as i32;
                let next =
                    (current + direction).rem_euclid(PuddleQuality::ALL.len() as i32) as usize;
                self.video.puddle_quality = PuddleQuality::ALL[next];
                self.sync_post_effects();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_PUDDLE_SCATTER => {
                self.set_puddle_scatter(self.video.puddle_scatter + direction as f32 * 0.05)
            }
            ui::ENV_ROW_RAIN_GRADE => {
                self.set_rain_grade(self.video.rain_grade + direction as f32 * 0.05)
            }
            ui::ENV_ROW_RAIN_FAST_POST => {
                self.video.rain_fast_post = !self.video.rain_fast_post;
                self.sync_rain_optimizations();
            }
            ui::ENV_ROW_RAIN_WATER_FIELD => {
                self.video.rain_water_field = !self.video.rain_water_field;
                self.sync_rain_optimizations();
            }
            ui::ENV_ROW_RAIN_FAST_VERTEX => {
                self.video.rain_fast_vertex = !self.video.rain_fast_vertex;
                self.sync_rain_optimizations();
            }
            ui::ENV_ROW_RAIN_LEAN_DEPTH => {
                self.video.rain_lean_depth = !self.video.rain_lean_depth;
                self.sync_rain_optimizations();
            }
            ui::ENV_ROW_RAIN_STATIC_DEPTH => {
                self.video.rain_static_depth = !self.video.rain_static_depth;
                self.sync_rain_optimizations();
            }
            ui::ENV_ROW_RAIN_OPAQUE_DEPTH => {
                self.video.rain_opaque_depth = !self.video.rain_opaque_depth;
                self.sync_rain_optimizations();
            }
            ui::ENV_ROW_RAIN_LEAN_MODELS => {
                self.video.rain_lean_models = !self.video.rain_lean_models;
                self.sync_rain_optimizations();
            }
            ui::ENV_ROW_RAIN_LEAN_POST => {
                self.video.rain_lean_post = !self.video.rain_lean_post;
                self.sync_rain_optimizations();
            }
            ui::ENV_ROW_FOOTPRINTS => {
                let current = FootprintMode::ALL
                    .iter()
                    .position(|mode| *mode == self.video.footprints)
                    .unwrap_or(2) as i32;
                let next =
                    (current + direction).rem_euclid(FootprintMode::ALL.len() as i32) as usize;
                self.video.footprints = FootprintMode::ALL[next];
                self.render_command(RenderCommand::SetFootprintMode(self.video.footprints));
                self.footprints_chosen();
                self.mark_config_dirty();
            }
            ui::ENV_ROW_GRASS => {
                self.video.grass = !self.video.grass;
                // The grass GPU/map data is retained while disabled, so OFF is
                // always instant and ON is instant when this renderer started
                // with grass resources available.
                if !self.video.grass || self.applied_grass {
                    self.render_command(RenderCommand::SetGrassEnabled(self.video.grass));
                }
                self.mark_config_dirty();
                self.console_status = if self.video.grass && !self.applied_grass {
                    "PROCEDURAL GRASS: ON (PRESS APPLY VIDEO SETTINGS OR RUN VID_RESTART)".into()
                } else {
                    format!(
                        "PROCEDURAL GRASS: {} (APPLIED LIVE)",
                        if self.video.grass { "ON" } else { "OFF" }
                    )
                };
            }
            ui::ENV_ROW_OCEAN => {
                self.video.ocean = !self.video.ocean;
                if let Some(session) = self.game_session.as_mut() {
                    session.lake_wakes_enabled = self.video.water_wake == 2 && self.video.ocean && self.video.ocean_settings.backend == 3 && self.video.ocean_settings.interaction && self.video.ocean_settings.interaction_strength > 0.0;
                    session.ocean_ninja_enabled = jka_ninja::INCLUDED && self.video.ocean && self.video.ocean_settings.ninja_wake_requested();
                    session.ocean_interaction_enabled = self.video.ocean
                && self.video.ocean_settings.interaction && self.video.water_wake == 2;
                }
                // OFF releases the FFT resources immediately. If the current
                // world already carries its promoted ocean clipmap, ON can also
                // be restored live without rebuilding the renderer.
                if !self.video.ocean || self.applied_ocean {
                    self.render_command(RenderCommand::SetOceanEnabled(self.video.ocean));
                }
                self.mark_config_dirty();
                self.console_status = if self.video.ocean && !self.applied_ocean {
                    "SIMULATED OCEAN: ON (PRESS APPLY VIDEO SETTINGS OR RUN VID_RESTART)".into()
                } else {
                    format!(
                        "SIMULATED OCEAN: {} (APPLIED LIVE)",
                        if self.video.ocean { "ON" } else { "OFF" }
                    )
                };
            }
            ui::ENV_ROW_CLOUD_TUNING => {
                self.cloud_tuning_open = true;
                self.cloud_tuning_selected = 0;
                self.publish_ui();
            }
            ui::ENV_ROW_OCEAN_SETTINGS => {
                self.ocean_settings_open = true;
                self.ocean_selected = 0;
            }
            ui::ENV_ROW_VID_RESTART if self.video_restart_required() => {
                self.apply_video_settings();
                return;
            }
            _ => {}
        }
        self.publish_ui();
    }
}

/// Synthetic 24-hour solar/lunar arc in JKA yaw/elevation conventions.
/// Moon position is independent of the phase slider.
#[derive(Debug, Clone, Copy)]
struct RelightingCelestialArc {
    sun_yaw: f32,
    sun_elevation: f32,
    moon_azimuth: f32,
    moon_elevation: f32,
}

pub(in crate::app) fn system_clock_relighting_hour(local_hour: u32, local_minute: u32) -> f32 {
    let hour = local_hour as f32 + local_minute as f32 / 60.0;
    if local_hour < 3 { hour + 24.0 } else { hour }
}

fn relighting_celestial_arc(hour: f32, noon_sun_yaw: f32) -> RelightingCelestialArc {
    let time = hour.rem_euclid(24.0);
    let sun_yaw = (noon_sun_yaw + (time - 12.0) * 15.0).rem_euclid(360.0);
    // Sunrise 06:00, solar noon 12:00, sunset 18:00, midnight below horizon.
    // Blue Water uses a sky azimuth convention rotated +90 degrees from Q3 yaw.
    let sun_elevation = 60.0 * ((time - 6.0) * std::f32::consts::PI / 12.0).sin();
    RelightingCelestialArc {
        sun_yaw,
        sun_elevation,
        moon_azimuth: (sun_yaw + 270.0).rem_euclid(360.0),
        moon_elevation: -sun_elevation,
    }
}

#[cfg(test)]
mod relighting_clock_tests {
    use super::{relighting_celestial_arc, system_clock_relighting_hour};

    #[test]
    fn local_clock_wraps_midnight_to_the_existing_three_am_arc() {
        assert_eq!(system_clock_relighting_hour(0, 0), 24.0);
        assert_eq!(system_clock_relighting_hour(2, 30), 26.5);
        assert_eq!(system_clock_relighting_hour(3, 0), 3.0);
        assert_eq!(system_clock_relighting_hour(15, 15), 15.25);
    }

    #[test]
    fn midnight_moon_visible_noon_sun_visible_and_day_wraps() {
        let noon = relighting_celestial_arc(12.0, 70.0);
        assert!((noon.sun_yaw - 70.0).abs() < 0.01);
        assert!((noon.sun_elevation - 60.0).abs() < 0.01);
        assert!(noon.moon_elevation < 0.0);
        let midnight = relighting_celestial_arc(24.0, 70.0);
        assert!(midnight.sun_elevation < 0.0);
        assert!(midnight.moon_elevation > 0.0);
        let start = relighting_celestial_arc(3.0, 70.0);
        let end = relighting_celestial_arc(27.0, 70.0);
        assert!((start.sun_yaw - end.sun_yaw).abs() < 0.01);
        assert!((start.sun_elevation - end.sun_elevation).abs() < 0.01);
        assert!((start.moon_azimuth - end.moon_azimuth).abs() < 0.01);
    }
}
