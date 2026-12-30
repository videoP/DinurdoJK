//! Post settings.
use crate::renderer::{
    ui, AutoExposureState, CloudHistoryKey, ColorLutPreset, GammaPostUniform, GlowMode, PlanarReflectionMode,
    PostEffects, ReflectionQuality, Renderer,
};

impl Renderer {
    pub(in crate::renderer) fn set_post_effects(&mut self, effects: PostEffects) {
        self.scene_post_effects = Some(effects);
        self.thermal_vision = effects.thermal_vision.min(6);
        let old_glow_mode = self.glow_mode;
        let old_halation = self.halation_enabled;
        let old_auto_exposure_effective = self.effective_auto_exposure_strength() > 0.0;
        let old_bloom_pyramid = self.glow_mode.enabled() || self.halation_enabled;
        let old_authored_glow = self.glow_mode.authored();
        let old_ssao = (self.ssao_enabled, self.ssao_enabled && self.ao_half_res);
        let old_static_bsp_ao_enabled = self.static_bsp_ao_enabled;
        let old_ssr_enabled = self.ssr_enabled;
        let old_resolved_depth_target = self.targets._ssr_visibility_texture.is_some();
        let old_temporal_targets = self.taa_enabled || self.rt_taa_mode > 0;
        let old_reflection_quality = self.reflection_quality;
        let old_reflection_debug = self.reflection_debug_enabled;
        let old_dof_enabled = self.depth_of_field_strength > 0.001;
        let old_motion_blur = self.motion_blur_strength;
        // DLAA and the conventional AA resolves are mutually exclusive. The
        // device check is false on non-NGX devices and non-nvidia-dlss builds.
        let old_dlss_requested = self.dlss_requested;
        self.dlss_requested = effects.dlss && super::super::dlss::device_supported();
        if old_dlss_requested != self.dlss_requested
            || self.dlss_mode != effects.dlss_mode
            || self.dlss_model != effects.dlss_model
        {
            // Releases the NGX history and the DLSS targets. NGX reads the
            // quality mode and model preset only when the feature is created.
            self.dlss_mode = effects.dlss_mode;
            self.dlss_model = effects.dlss_model;
            self.dlss.release();
            self.dlss_failed = false;
        }
        let desired_taa = effects.taa && !self.dlss_requested;
        let desired_smaa = effects.smaa && !desired_taa && !self.dlss_requested;
        let desired_fxaa = effects.fxaa && !desired_taa && !desired_smaa && !self.dlss_requested;
        let taa_changed = self.taa_enabled != desired_taa || old_dlss_requested != self.dlss_requested;
        let rt_taa_changed = self.rt_taa_mode != effects.rt_taa.min(2);
        let smaa_changed = self.smaa_enabled != desired_smaa;
        let color_grade = effects.color_grade.sanitize();
        let split_toning = effects.split_toning.sanitize();
        let lut_strength = if effects.color_lut_strength.is_finite() {
            effects.color_lut_strength.clamp(0.0, 1.0)
        } else {
            self.color_lut_strength
        };
        let mut old_lut_grade = self.color_grade.sanitize();
        old_lut_grade.exposure_ev = 0.0;
        let mut new_lut_grade = color_grade;
        new_lut_grade.exposure_ev = 0.0;
        let grade_changed = (old_lut_grade.lut_active() || new_lut_grade.lut_active())
            && old_lut_grade != new_lut_grade;
        let split_changed = (self.split_toning.active() || split_toning.active())
            && self.split_toning != split_toning;
        let grading_active = new_lut_grade.lut_active() || split_toning.active();
        let mut lut_changed = self.color_lut_preset != effects.color_lut
            || grade_changed
            || split_changed
            || (grading_active && self.color_lut_strength != lut_strength);
        let old_legacy_fog_effective = self.weather.fog.legacy_effective();
        // The Fluid Ninja Sand level runs on the snow weather systems.
        let sand = effects.ninja_sand();
        let snow_enabled = effects.snow || sand;
        let snow_density_scale = if sand { effects.sand_layers as f32 } else { effects.snow_density_scale };
        let snow_level = if sand { jka_ninja::SnowLevel::Sand } else { jka_ninja::SnowLevel::Snow };
        let weather_history_changed = self.weather.rain.enabled != effects.rain
            || self.weather.rain.surface_beads != effects.rain_surface_beads
            || self.weather.rain.splash_mode != effects.rain_splash
            || self.weather.rain.water_ripples != effects.rain_water_ripples
            || self.weather.rain.intensity != effects.rain_intensity
            || (self.weather.rain.density_scale - effects.rain_density_scale).abs() > 0.0005
            || self.weather.rain.tint != effects.rain_tint
            || self.weather.rain.puddle_quality != effects.puddle_quality
            || (self.weather.rain.puddle_scatter - effects.puddle_scatter).abs() > 0.0005
            || self.weather.snow.enabled != snow_enabled
            || self.ninja_snow_volume.level != snow_level
            || (self.weather.snow.density_scale - snow_density_scale).abs() > 0.0005
            || (self.weather.snow.flake_density - effects.snow_flake_density).abs() > 0.0005;
        let new_cloud_resolution = effects.cloud_render_resolution;
        let cloud_resolution_changed = self.cloud_render_resolution != new_cloud_resolution;
        // Anything that changes what the cloud history holds. Built from the
        // post-sanitised values the renderer actually stores, so an input the
        // sanitiser rewrites cannot look "changed" on every frame.
        let cloud_history_key = CloudHistoryKey::of(&effects);
        let cloud_history_changed = self.cloud_history_key.as_ref() != Some(&cloud_history_key);
        self.cloud_history_key = Some(cloud_history_key);
        self.hdr_enabled = effects.hdr || self.hdr_output.is_some();
        self.tone_mapping_strength = effects.tone_mapping.clamp(0.0, 1.0);
        self.tone_mapping_enabled = self.tone_mapping_strength > 0.0;
        if let Some(output) = self.hdr_output.as_mut() {
            output.write_settings(&self.queue, effects.hdr_paper_white, effects.hdr_peak, self.tone_mapping_strength);
        }
        self.auto_exposure_strength = if self.thermal_vision == 6 { 0.0 } else { effects.auto_exposure.clamp(0.0, 1.0) };
        self.auto_exposure_enabled = self.auto_exposure_strength > 0.0;
        // None of the visible-space bloom, SSAO or SSR composites are used by
        // photographic NIR. Avoid their offscreen passes without changing the
        // user's saved video settings (reapplied on the next effects update).
        let photographic_ir = self.thermal_vision == 6;
        self.glow_mode = if (1..=5).contains(&self.thermal_vision) {
            crate::renderer::GlowMode::JkaAuthored
        } else if photographic_ir { crate::renderer::GlowMode::Off } else { effects.glow };
        self.halation_enabled = effects.halation && !photographic_ir;
        if self.glow_mode != old_glow_mode || self.halation_enabled != old_halation {
            // bloom.slang uses one draw-uniform mode for all extraction sources.
            let mode: u32 = match self.glow_mode {
                GlowMode::Off | GlowMode::ModernBloom => 0,
                GlowMode::JkaAuthored if self.halation_enabled => 2,
                GlowMode::JkaAuthored => 1,
                GlowMode::JkaAndBloom => 3,
            };
            self.queue.write_buffer(&self.bloom_mode_buffer, 0, bytemuck::cast_slice(&[mode, 0, 0, 0]));
        }
        self.ssao_enabled = effects.ssao && !photographic_ir;
        let ao_fields_enabled = effects.ao_fields && self.thermal_vision == 0;
        if self.ao_fields_enabled && !ao_fields_enabled {
            self.ao_fields.disable();
        }
        self.ao_fields_enabled = ao_fields_enabled;
        self.ao_models = effects.ao_models;
        self.ao_half_res = effects.ao_half_res;
        self.capsule_shadow_mode = if self.thermal_vision == 0 {
            u8::from(self.cascaded_shadow_mode.character_maps())
        } else {
            0
        };
        self.character_shadow_map_size = u32::from(effects.character_shadow_map_size.clamp(32, 1024));
        self.character_shadow_softness = if effects.character_shadow_softness.is_finite() { effects.character_shadow_softness.clamp(0.0, 4.0) } else { 1.0 };
        self.character_shadow_max_tiles = effects.character_shadow_max_tiles.clamp(1, 64);
        self.character_shadow_blur_quality = effects.character_shadow_blur_quality.min(2);
        self.capsule_shadow_max_lights = effects.capsule_shadow_max_lights.clamp(1, 4);
        self.capsule_shadow_direct_strength = if effects.capsule_shadow_direct_strength.is_finite() { effects.capsule_shadow_direct_strength.clamp(0.0, 3.0) } else { 1.25 };
        self.static_bsp_ao_enabled = effects.static_bsp_ao;
        let old_bake_key = (
            self.static_bsp_ao_samples,
            self.static_bsp_ao_range,
            self.static_bsp_ao_current_cell,
            self.static_bsp_ao_texel,
        );
        self.static_bsp_ao_samples = effects.static_bsp_ao_samples;
        self.static_bsp_ao_texel = crate::ui::static_bsp_ao_texel_value(effects.static_bsp_ao_texel);
        self.static_bsp_ao_range = effects.static_bsp_ao_range;
        self.static_bsp_ao_current_cell = effects.static_bsp_ao_current_cell;
        let bake_quality_changed = old_bake_key
            != (
                self.static_bsp_ao_samples,
                self.static_bsp_ao_range,
                self.static_bsp_ao_current_cell,
                self.static_bsp_ao_texel,
            );
        // Same refresh the removed lightmap-AO restore did on every pass
        // while AO was on; turning AO off also releases the atlas.
        if old_static_bsp_ao_enabled {
            self.sync_baked_brightness_assets();
            if !self.static_bsp_ao_enabled {
                self.release_static_ao_atlas();
            }
        }
        if old_static_bsp_ao_enabled != self.static_bsp_ao_enabled {
            self.request_static_ao(false);
        } else if self.static_bsp_ao_enabled && bake_quality_changed {
            // Caches are keyed by every bake setting, so a change reuses them.
            self.request_static_ao(false);
        }
        self.taa_enabled = desired_taa;
        self.rt_taa_mode = effects.rt_taa.min(2);
        self.smaa_enabled = desired_smaa;
        self.fxaa_enabled = desired_fxaa && !photographic_ir;
        if self.smaa_enabled {
            self.ensure_smaa_target();
        }
        self.contact_shadows_enabled = effects.contact_shadows && !photographic_ir;
        self.weather.fog.mode = effects.fog_mode;
        self.weather.fog.strength = effects.fog_strength.clamp(0.0, ui::MAX_FOG_STRENGTH);
        self.weather.fog.custom_color = (effects.fog_color_custom && effects.fog_mode != ui::FogMode::Off)
            .then_some(effects.fog_color);
        self.weather.fog.snow_fog = None;
        if effects.snow_fog > 0.001 && snow_enabled && snow_density_scale > 0.001 && effects.snow_flake_density.is_finite() {
            // The picked ground colour: flakes are that colour at full brightness,
            // so fog as bright as they are would hide them.
            self.weather.fog.set_snow_fog(effects.snow_ground_color, effects.snow_fog.min(crate::weather::fog::SNOW_FOG_MAX),
                effects.snow_flake_density.min(crate::weather::SNOW_FLAKE_DENSITY_MAX));
        } else if effects.rain && effects.legacy_acid_rain <= 0.0 && effects.rain_fog > 0.001 {
            self.weather.fog.set_snow_fog(
                [0.39, 0.47, 0.57],
                effects.rain_fog.min(crate::weather::fog::SNOW_FOG_MAX),
                1.0,
            );
        } else if effects.acid_rain_fog > 0.001 && effects.rain && effects.legacy_acid_rain > 0.0 {
            // The same outdoor fog as snow and sand, in the rain's colour.
            let color = crate::renderer::ninja_snow_volume::acid_vapour(effects.rain_tint);
            self.weather.fog.set_snow_fog(color.to_array(), effects.acid_rain_fog.min(crate::weather::fog::SNOW_FOG_MAX), 1.0);
        }
        let previous_sun = (self.sun_override, self.sky_sun_custom, self.sun_yaw, self.sun_pitch,
                            self.sun_intensity, self.sun_color);
        let previous_relight_cloud = (self.clouds_enabled, self.cloud_coverage);
        let previous_sky_backend = self.sky_backend;
        let previous_moon = (
            self.blue_water_environment.moon_phase,
            self.blue_water_environment.moon_custom,
            self.blue_water_environment.moon_elevation,
            self.blue_water_environment.moon_azimuth,
            self.blue_water_environment.moon_intensity,
            self.blue_water_environment.moon_intensity_custom,
        );
        let old_relighting_mode = self.relighting_mode;
        let old_runtime_celestial = self.runtime_celestial_enabled();
        self.relighting_mode = effects.relighting_mode.min(3);
        self.sun_override = effects.sun_override;
        self.sky_sun_custom = effects.sky_sun_custom;
        self.sun_yaw = effects.sun_yaw.rem_euclid(360.0);
        self.sun_pitch = effects.sun_pitch.clamp(-90.0, 90.0);
        self.sun_intensity = effects.sun_intensity.max(0.0);
        self.sun_shadow_strength = effects.sun_shadow_strength.clamp(0.0, 1.0);
        let old_sun_lighting = (self.sun_lighting, self.sun_light_scale);
        self.sun_lighting = effects.sun_lighting;
        self.sun_light_scale = effects.sun_light_scale.clamp(0.0, 4.0);
        self.sun_color = effects.sun_color.map(|channel| channel.clamp(0.0, 1.0));
        self.sun_visibility = effects.sun_visibility;
        self.entity_sun_lighting = effects.entity_sun_lighting;
        let old_baked_sun_removal = (self.baked_sun_removal, self.baked_sun_removal_auto, self.baked_sun_removal_contour);
        self.baked_sun_removal = effects.baked_sun_removal.clamp(0.0, 1.0);
        self.baked_sun_removal_auto = effects.baked_sun_removal_auto;
        self.baked_sun_removal_contour = effects.baked_sun_removal_contour;
        self.baked_sun_cache = effects.baked_sun_cache;
        self.baked_sun_angular_diameter = if effects.baked_sun_angular_diameter.is_finite() { effects.baked_sun_angular_diameter.clamp(-1.0, 4.0) } else { -1.0 };
        self.baked_moon_angular_diameter = if effects.baked_moon_angular_diameter.is_finite() { effects.baked_moon_angular_diameter.clamp(-1.0, 4.0) } else { -1.0 };
        self.baked_sun_aa = effects.baked_sun_aa.min(5);
        self.baked_local_method = effects.baked_local_method.min(7);
        self.baked_sky_method = effects.baked_sky_method.min(2);
        self.lightmap_signal = effects.lightmap_signal.min(15);
        self.sun_receiver_normals = effects.sun_receiver_normals.min(2);
        self.sun_terminator = effects.sun_terminator;
        self.sky_world_bake_ab = effects.sky_world_bake_ab.min(1);
        self.sky_world_light_isolation = effects.sky_world_light_isolation;
        self.sky_world_gain_mode = effects.sky_world_gain_mode.min(2);
        self.sky_world_lighting_strength = effects.sky_world_lighting_strength.clamp(0.0, 1.0);
        let old_relight_sun_color_mode = self.relight_sun_color_mode;
        self.relight_sun_color_mode = effects.relight_sun_color_mode.min(2);
        self.relight_sky_color_mode = effects.relight_sky_color_mode.min(2);
        self.relight_sky_color = effects.relight_sky_color.map(|v| if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 });
        // Worker-count changes affect the next bake; do not cancel an active bake.
        let old_baked_sun_shadow_map = self.baked_sun_shadow_map;
        self.baked_sun_shadow_map = effects.baked_sun_shadow_map;
        let old_ambient = (self.relight_ambient_auto, self.relight_ambient);
        self.relight_ambient_auto = effects.relight_ambient_auto;
        self.relight_ambient = effects.relight_ambient.clamp(0.0, 1.0);
        let old_indirect = (self.baked_indirect_scale, self.baked_indirect_saturation,
            self.baked_indirect_power, self.baked_indirect_highlight_preserve,
            self.baked_sun_edge_softness, self.baked_sun_direct_limit);
        self.baked_indirect_scale = effects.baked_indirect_scale.clamp(0.0, 2.0);
        self.baked_indirect_saturation = effects.baked_indirect_saturation.clamp(0.0, 2.0);
        self.baked_indirect_power = effects.baked_indirect_power.clamp(1.0, 4.0);
        self.baked_indirect_highlight_preserve = effects.baked_indirect_highlight_preserve.clamp(0.0, 1.0);
        self.baked_sun_edge_softness = effects.baked_sun_edge_softness.clamp(0.0, 24.0);
        self.baked_sun_direct_limit = effects.baked_sun_direct_limit.clamp(0.0, 0.9);
        // The runtime celestial flag is a compiled variant bit: a sun crossing
        // the horizon or an r_sunLighting change selects the matching program.
        if old_relighting_mode != self.relighting_mode || previous_sun.0 != self.sun_override
            || old_runtime_celestial != self.runtime_celestial_enabled() {
            self.activate_world_pipeline_variant();
        }
        let current_sun = (self.sun_override, self.sky_sun_custom, self.sun_yaw, self.sun_pitch,
                           self.sun_intensity, self.sun_color);
        let solar_uniforms_changed = old_baked_sun_removal != (self.baked_sun_removal, self.baked_sun_removal_auto, self.baked_sun_removal_contour)
            || old_baked_sun_shadow_map != self.baked_sun_shadow_map
            || old_ambient != (self.relight_ambient_auto, self.relight_ambient)
            || old_indirect != (self.baked_indirect_scale, self.baked_indirect_saturation,
                self.baked_indirect_power, self.baked_indirect_highlight_preserve,
                self.baked_sun_edge_softness, self.baked_sun_direct_limit)
            || old_relight_sun_color_mode != self.relight_sun_color_mode
            || previous_sun != current_sun
            || old_relighting_mode != self.relighting_mode
            || old_sun_lighting != (self.sun_lighting, self.sun_light_scale);
        // Defer the lighting uniform upload until AFTER the new sky and moon
        // settings are installed. Otherwise the first slider change writes the
        // previous moon intensity, and moon-only changes may never upload it.
        self.sky_fractal_override = effects.sky_fractal_override;
        self.aurora.settings = effects.aurora.sanitize();
        if self.sky_backend != effects.sky_backend.min(2) {
            self.cloud_history_valid = false;
        }
        self.sky_backend = effects.sky_backend.min(2);
        self.ponlai_hour = if effects.ponlai_hour.is_finite() { effects.ponlai_hour } else { 15.0 };
        self.blue_water_environment = effects.blue_water_environment.sanitize();
        // effective_relighting routes the saved sky strength to the live pass
        // in Realtime; Baked consumes it in composition, and Off disables it.
        let current_moon = (
            self.blue_water_environment.moon_phase,
            self.blue_water_environment.moon_custom,
            self.blue_water_environment.moon_elevation,
            self.blue_water_environment.moon_azimuth,
            self.blue_water_environment.moon_intensity,
            self.blue_water_environment.moon_intensity_custom,
        );
        let cloud_portal_depth = effects.cloud_portal_depth.min(2);
        if self.cloud_portal_depth != cloud_portal_depth {
            self.cloud_history_valid = false;
        }
        self.cloud_portal_depth = cloud_portal_depth;
        self.clouds_enabled = effects.clouds;
        self.ponlai_clouds_enabled = effects.ponlai_clouds;
        let auto_exposure_effective =
            self.effective_auto_exposure_strength() > 0.0;
        if old_auto_exposure_effective != auto_exposure_effective || !auto_exposure_effective {
            self.queue.write_buffer(
                &self.auto_exposure_state_buffer,
                0,
                bytemuck::bytes_of(&AutoExposureState {
                    exposure_ev: 0.0,
                    average_luminance: 1.0,
                    target_ev: 0.0,
                    reserved: 0.0,
                }),
            );
        }
        self.cloud_type = effects.cloud_type;
        self.cloud_quality = effects.cloud_quality.clamp(0.0, 1.0);
        self.cloud_coverage = effects.cloud_coverage.clamp(0.0, 1.0);
        // This upload must follow both cloud fields: relit_celestial() now
        // depends on them, including when Clouds is switched back to Off.
        if solar_uniforms_changed || previous_sky_backend != self.sky_backend
            || previous_moon != current_moon
            || previous_relight_cloud != (self.clouds_enabled, self.cloud_coverage)
        {
            self.update_lighting_settings();
        }
        self.cloud_height = effects
            .cloud_height
            .clamp(ui::CLOUD_HEIGHT_MIN, ui::CLOUD_HEIGHT_MAX);
        self.cloud_thickness = effects
            .cloud_thickness
            .clamp(ui::CLOUD_THICKNESS_MIN, ui::CLOUD_THICKNESS_MAX);
        let atmospheric_wind = effects.weather_wind.sanitize();
        let atmospheric_wind_changed = self.weather_wind != atmospheric_wind;
        self.weather_wind = atmospheric_wind;
        if atmospheric_wind_changed {
            // There is one atmospheric wind for the rendered world. Keep the
            // ocean simulation on the same source even when this value came from
            // a legacy r_we override rather than the user's r_weatherWind cvar.
            let mut ocean_settings = self.ocean_settings;
            ocean_settings.wind = atmospheric_wind;
            self.set_ocean_settings(ocean_settings);
        }
        // Snow, sand and acid rain keep to their smoke puffs and fog.
        let puffs_only = snow_enabled || (effects.rain && effects.legacy_acid_rain > 0.0);
        self.weather.wind_visuals.strength = if !puffs_only && effects.wind_visuals.is_finite() {
            effects.wind_visuals.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.grass_renderer.set_debris(effects.wind_debris);
        // Wet or snowed-over ground stays where it is.
        let dry = !effects.rain && !effects.snow;
        self.weather.ground_debris.set_amount(if dry { effects.wind_debris } else { 0.0 });
        self.update_grass_environment();
        self.cloud_shadows_enabled = effects.cloud_shadows;
        self.cloud_render_resolution = new_cloud_resolution;
        self.cloud_temporal_enabled = effects.cloud_temporal;
        self.cloud_temporal_depth_fix = effects.cloud_temporal_depth_fix;
        self.cloud_shear = effects.cloud_shear;
        self.cloud_base_variation = effects.cloud_base_variation;
        self.cloud_shape_evolution = effects.cloud_shape_evolution;
        self.cloud_terrain_interaction = effects.cloud_terrain_interaction;
        self.cloud_empty_skip = effects.cloud_empty_skip;
        self.cloud_aerial = effects.cloud_aerial;
        if self.cloud_terrain_interaction {
            // Terrain interaction consumes the shared weather heightfield even
            // when rain itself is disabled. Previously this resource was only
            // uploaded by the rain path, leaving the cloud gate inert on dry maps.
            self.ensure_weather_occlusion();
        }
        self.cloud_sky_ambient_enabled = effects.cloud_sky_ambient;
        self.cloud_history_blend = effects.cloud_history_blend;
        self.cloud_motion_reject = effects.cloud_motion_reject;
        self.cloud_history_depth_reject = effects.cloud_history_depth_reject;
        self.cloud_thickness_variation = effects.cloud_thickness_variation;
        self.cloud_size = effects.cloud_size;
        self.weather.rain.enabled = effects.rain;
        self.weather.rain.glass_enabled = effects.rain_glass;
        self.weather.rain.surface_beads = effects.rain_surface_beads;
        self.weather.rain.splash_mode = effects.rain_splash;
        self.weather.rain.water_ripples = effects.rain_water_ripples;
        self.ninja_snow_volume.level = snow_level;
        self.weather.snow.set_level(snow_level);
        self.ninja_snow_volume.placement = super::super::ninja_snow_volume::SnowDriftPlacement::from_cvar(effects.snow_drift);
        self.ninja_snow_volume.ground_fog_density = effects.ground_fog;
        self.ninja_snow_volume.smoke_dust_look = effects.smoke_dust;
        self.ninja_snow_volume.ground = effects.snow_ground;
        self.ninja_snow_volume.weather_light = effects.snow_weather_light.min(1);
        self.ninja_snow_volume.sky_contribution = effects.snow_sky_contribution;
        self.ninja_snow_volume.ground_color = effects.snow_ground_color;
        self.ninja_snow_volume.slope_drift = effects.snow_slope_drift.clamp(0.0, crate::ui::SLOPE_DRIFT_MAX);
        self.ninja_snow_volume.melt = effects.snow_melt.min(2);
        self.ninja_snow_volume.cloud_color = effects.snow_cloud_color;
        self.ninja_snow_volume.light = super::super::ninja_snow_volume::SnowLightShift {
            strength: effects.snow_light_strength,
            sun_color: effects.snow_sun_color,
            sun_scale: effects.snow_sun_scale,
            sky_color: effects.snow_sky_color,
        };
        self.weather.rain.intensity = effects.rain_intensity;
        self.weather.rain.density_scale = if effects.rain_density_scale.is_finite() {
            effects.rain_density_scale.clamp(0.0, crate::world_effects::MAX_PARTICLE_CLOUDS as f32)
        } else {
            1.0
        };
        self.weather.rain.tint = effects.rain_tint.map(|channel| channel.clamp(0.0, 1.0));
        self.weather.rain.acid_strength = effects.legacy_acid_rain.clamp(0.0, 1.0);
        self.weather.rain.acid_fumes = effects.acid_rain_fumes;
        self.weather.rain.weather_light = effects.rain_weather_light;
        self.weather.rain.light_grid = effects.rain_light_grid;
        self.weather.rain.streaks = effects.rain_streaks.clamp(0.0, 2.0);
        self.weather.rain.frozen = effects.rain_frozen;
        self.weather.snow.enabled = snow_enabled;
        self.weather.snow.density_scale = if snow_density_scale.is_finite() {
            snow_density_scale.clamp(0.0, crate::world_effects::MAX_PARTICLE_CLOUDS as f32)
        } else {
            1.0
        };
        self.weather.snow.frozen = if sand { effects.legacy_weather_frozen } else { effects.snow_frozen };
        self.weather.snow.flake_density = if effects.snow_flake_density.is_finite() {
            effects.snow_flake_density.clamp(0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX)
        } else { 1.0 };
        self.weather.snow.flake_batch = effects.snow_flake_batch.clamp(1, 16);
        self.weather.atmosphere.set_space_dust(effects.legacy_space_dust_count, effects.legacy_weather_frozen);
        self.weather.rain.puddle_quality = effects.puddle_quality;
        self.weather.rain.puddle_scatter = effects.puddle_scatter.clamp(0.0, 1.0);
        self.weather.rain.wet_grade = effects.rain_grade.clamp(0.0, 1.0);
        if cloud_history_changed || !self.clouds_enabled {
            self.cloud_history_valid = false;
            self.cloud_history_read_index = 0;
            self.cloud_temporal_frame_index = 0;
        }
        let new_legacy_fog_effective = self.weather.fog.legacy_effective();
        let legacy_fog_pipeline_changed = old_legacy_fog_effective != new_legacy_fog_effective;
        self.weather.fog.write_legacy_control(&self.queue);
        self.sync_surface_fog_color();
        self.sync_self_legacy_fog();
        self.reflection_quality = effects.reflection_quality;
        self.reflection_debug_enabled = effects.reflection_debug;
        self.ssr_enabled = self.reflection_quality.ssr_enabled() && !photographic_ir;
        self.planar_reflection_mode = if photographic_ir || self.reflection_quality == ReflectionQuality::Off {
            PlanarReflectionMode::Off
        } else if self.reflection_quality.promotes_environment_planars() {
            PlanarReflectionMode::Environment
        } else {
            PlanarReflectionMode::Authored
        };
        self.chromatic_aberration_strength = effects.chromatic_aberration.max(0.0);
        self.vignette_enabled = effects.vignette;
        self.film_grain_strength = effects.film_grain_strength.clamp(0.0, 1.0);
        self.motion_blur_strength = if photographic_ir { 0.0 } else { effects.motion_blur_strength.clamp(0.0, 1.0) };
        self.dof_mode = effects.dof_mode;
        self.depth_of_field_strength = if photographic_ir || effects.dof_mode == ui::DofMode::Off {
            0.0
        } else {
            effects.depth_of_field_strength.clamp(0.0, 1.0)
        };
        let old_crt_scope = self.crt_scope;
        self.crt_scope = effects.crt_scope;
        self.crt_style = effects.crt_style;
        self.crt_quality = effects.crt_quality;
        self.crt_reference = effects.crt_reference;
        self.crt_mask = effects.crt_mask;
        self.crt_scanline = effects.crt_scanline.clamp(0.0, 1.0);
        self.crt_sharpness = effects.crt_sharpness.clamp(1.0, 6.0);
        self.crt_mask_intensity = effects.crt_mask_intensity.clamp(0.0, 1.0);
        self.crt_curvature = effects.crt_curvature.clamp(0.0, 0.25);
        self.crt_corner = effects.crt_corner.clamp(0.0, 11.0);
        if self.crt_scope == ui::CrtScope::Off {
            // CRT is genuinely zero-resource when disabled, even after it has
            // previously been used in this session.
            self.crt_resources = None;
        } else {
            self.ensure_crt_resources();
        }
        if old_crt_scope != self.crt_scope {
            rverbose!(1, "CRT: {}", self.crt_scope.label());
        }
        self.dof_quality = effects.dof_quality;
        if (old_motion_blur - self.motion_blur_strength).abs() > 0.001 {
            self.motion_blur_runtime_scale = 0.0;
        }
        if old_dof_enabled != (self.depth_of_field_strength > 0.001) {
            self.dof_focus_valid = false;
        }
        let old_lut_strength = self.color_lut_strength;
        self.color_lut_strength = lut_strength;
        self.color_grade = color_grade;
        self.split_toning = split_toning;
        self.color_lut_effective_strength = if grading_active {
            // Film-LUT intensity and all grading controls are already baked into
            // one cube, so the runtime lookup must be applied at full strength.
            1.0
        } else if effects.color_lut != ColorLutPreset::Off {
            lut_strength
        } else {
            0.0
        };
        self.color_lut_preset = effects.color_lut;
        // Fusing changes the 3D LUT's input domain/format, and partially
        // applied film presets must be blended during baking rather than
        // per pixel. Rebuild when either property changes.
        let wants_fusion = self.should_fuse_jk2_output_lut();
        lut_changed |= wants_fusion != self.jk2_gamma_baked
            || (wants_fusion && old_lut_strength != lut_strength);
        let lut_binding_changed = lut_changed && self.rebuild_color_grading_lut();
        if lut_changed {
            rverbose!(1, "Color LUT: {}", self.color_lut_preset.label());
        }
        self.queue.write_buffer(
            &self.gamma_post_buffer,
            0,
            bytemuck::bytes_of(&GammaPostUniform {
                values: [
                    self.output_gamma(),
                    if self.jk2_gamma_baked { 1.0 } else { self.color_lut_effective_strength },
                    if self.vignette_enabled { 1.0 } else { 0.0 },
                    self.color_grade.exposure_ev,
                ],
                flags: [if self.hdr_enabled { 1.0 } else { 0.0 }, if self.hdr_output.is_some() { 1.0 } else { 0.0 }, f32::from(self.overbright_bits), self.jk2_output_lut_mode()],
            }),
        );
        self.rebuild_frame_plan();
        if taa_changed || rt_taa_changed || smaa_changed || weather_history_changed {
            self.history_valid = false;
            self.taa_frame_index = 0;
            self.history_read_index = 0;
            self.ssr_history_valid = false;
            self.ssr_history_read_index = 0;
            self.ssr_frame_index = 0;
        }
        let bloom_pyramid_changed =
            old_bloom_pyramid != (self.glow_mode.enabled() || self.halation_enabled);
        let authored_glow_resources_changed = old_authored_glow != self.glow_mode.authored();
        let ssao_resources_changed = old_ssao != (self.ssao_enabled, self.ssao_enabled && self.ao_half_res);
        let ssr_resources_changed = old_ssr_enabled != self.ssr_enabled;
        let resolved_depth_changed =
            old_resolved_depth_target != self.needs_resolved_depth_target();
        let temporal_resources_changed =
            old_temporal_targets != (self.taa_enabled || self.rt_taa_mode > 0);
        let reflection_policy_changed = old_reflection_quality != self.reflection_quality;
        let reflection_debug_changed = old_reflection_debug != self.reflection_debug_enabled;
        if reflection_policy_changed {
            self.rebuild_planar_reflection_resources();
            // Planar activity is itself part of the fast/advanced frame-plan
            // decision, so rebuild once more after the resource state is final.
            self.rebuild_frame_plan();
            self.update_lighting_settings();
            self.activate_world_pipeline_variant();
            self.ssr_history_valid = false;
            self.ssr_history_read_index = 0;
            self.ssr_frame_index = 0;
        }
        if reflection_debug_changed {
            self.history_valid = false;
            self.ssr_history_valid = false;
        }
        let dof_resources_changed = old_dof_enabled != (self.depth_of_field_strength > 0.001);
        let scene_format = self.scene_format();
        // `advance_scene_switch` handles a change of format. An earlier
        // settings change can leave existing targets and pipelines on the
        // old format until the pending rebuild runs.
        if self.scene_pipeline_compat != (scene_format, self.msaa_samples)
            || self.targets._scene_texture.format() != scene_format
            || bloom_pyramid_changed
            || authored_glow_resources_changed
            || dof_resources_changed
            || ssao_resources_changed
            || ssr_resources_changed
            || resolved_depth_changed
            || temporal_resources_changed
            || cloud_resolution_changed
        {
            self.request_scene_rebuild();
        } else {
            if legacy_fog_pipeline_changed {
                self.activate_world_pipeline_variant();
            }
            if lut_binding_changed {
                self.rebuild_color_lut_bind_groups();
            }
            self.update_post_uniform();
        }
        self.rebuild_ui();
    }
}
