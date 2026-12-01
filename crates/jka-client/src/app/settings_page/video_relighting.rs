//! Setup > Video > Relighting and Advanced environment, natively (egui
//! `egui_relighting`, `egui_relighting_advanced`).
use super::video::{act, step, VideoId};
use super::video_lighting::{on_off, vreset};
use super::{Rows, Value};
use crate::app::egui_menu::VideoSection;
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::renderer::{BakedSunAutoStatus, BakedSunDirectionStatus, RenderCommand};
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{DynamicShadowsMode, SunVisibilityMode, VideoSettings};

const VISIBILITY: [SunVisibilityMode; 3] = [SunVisibilityMode::Legacy, SunVisibilityMode::SkyPortals, SunVisibilityMode::Filtered];
const VISIBILITY_LABELS: [&str; 3] = ["Legacy", "Sky portals", "Filtered / High"];

impl App {
    /// A baked-lighting field: write it, then sync like the egui slider.
    fn set_baked_field(&mut self, edit: impl FnOnce(&mut VideoSettings)) {
        edit(&mut self.video);
        self.sync_post_effects();
        self.mark_config_dirty();
    }

    pub(super) fn relighting_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        macro_rules! baked {
            ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_baked_field(|v| v.$field = n) }),
                    $label, $help, "", v.$field, $lo, $hi, 0.01);
                rows.set_default(Some(Value::Number(d.$field)));
            };
        }
        rows.buttons("Related pages.", &[
            (act(|app, _| app.video_section = VideoSection::EnvironmentLooks).into(), "Looks / save & load", false),
            (act(|app, _| app.video_section = VideoSection::Sun).into(), "Sky / time & sun", false),
            (act(|app, _| app.video_section = VideoSection::AdvancedEnvironment).into(), "Advanced environment", false),
        ]);

        rows.section("World illumination");
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.set_sun_override(on, on) }),
            "Relight world",
            "Replace authored outdoor lighting. Off preserves the map's authored illumination while the sky remains freely customizable. On replaces outdoor lighting using the shared Baked/Realtime mode selected on Sky.",
            "", v.sun_override);
        rows.reset_by(on_off(d.sun_override), VideoId::Reset(R::Environment(u::ENV_ROW_SUN_SOURCE)));
        let mode = match v.enabled_relighting_mode() { 1 => "Baked", 2 => "Realtime additive", _ => "Fully realtime" };
        rows.note(&format!("Environment mode: {mode} (set on Sky). Settings are kept while world relighting is off."), Tone::Dim);
        if v.active_relighting_mode() == 3 {
            baked!("Ambient level", "Flat indirect light in Fully realtime. Replaces the discarded lightmap (1.0 = 25% grey before sky gain) and shares the Baked indirect brightness setting. Direct light comes from the live sun/moon and map lights only.", baked_indirect_scale, 0.0, 2.0);
        }
        rows.note(if !v.sun_override {
            "Relighting is off. Authored map lightmaps remain intact; independent sky customization still works."
        } else if v.environment_mode == 0 {
            "Baked: changing time or locked sun controls refreshes affected lightmap caches after dragging. Match system time is sampled once per map load."
        } else {
            "Realtime: world lighting updates live. The Sky page still controls the shared sun and moon."
        }, Tone::Dim);
        if v.sun_override && v.environment_mode == 0 {
            rows.section("Baked light balance");
            rows.note("Residual authored illumination only: textures and output gamma are unchanged.", Tone::Faint);
            baked!("Baked indirect brightness", "Brightness of residual baked light. Separate from gamma and the runtime sun. Default 1.0.", baked_indirect_scale, 0.0, 2.0);
            baked!("Baked indirect saturation", "Saturation of residual baked light. Not textures or dynamic sunlight. Default 1.0.", baked_indirect_saturation, 0.0, 2.0);
            baked!("Baked indirect power", "Night-mode darkening curve. 1.0 unchanged, 2.0 squared, 3.0 cubed; preserves RGB hue by shaping linear luminance. Try 2.5 with brightness 1.0.", baked_indirect_power, 1.0, 4.0);
            baked!("Baked highlight preservation", "Keeps bright baked pools. 0 darkens all baked light with the power curve; 1 preserves high-intensity pools (including likely lamps). Luminance-based, not actual spotlight separation.", baked_indirect_highlight_preserve, 0.0, 1.0);
        }
        ("Relighting".to_owned(), "Enable world illumination from the selected sky and time.".to_owned())
    }

    pub(super) fn advanced_environment_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        macro_rules! baked {
            ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value {
                        app.set_baked_field(|v| v.$field = n);
                        app.touch_baked_sun_debug();
                    }),
                    $label, $help, "", v.$field, $lo, $hi, 0.01);
                rows.set_default(Some(Value::Number(d.$field)));
            };
        }
        let baked_mode = v.active_relighting_mode() == 1;
        let relit = v.sun_override;
        rows.note("Expert controls for sun removal, sky illumination, room protection and experimental map lights. The normal workflow is on Sky and Relighting.", Tone::Dim);
        rows.buttons("Return to Relighting, or restore every advanced relighting value.", &[
            (act(|app, _| app.video_section = VideoSection::Relighting).into(), "Open relighting", false),
            (act(|app, _| app.reset_relighting_page()).into(), "Restore advanced defaults", false),
        ]);
        if !relit {
            rows.note("Enable Relight world on Relighting to preview these. Saved values are kept while it is off.", Tone::Dim);
        }

        rows.section("Sky / sun diagnostics");
        let current = VISIBILITY.iter().position(|m| *m == v.sun_visibility).unwrap_or(0);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&mode) = VISIBILITY.get(k) {
                    app.video.sun_visibility = mode;
                    app.sync_post_effects();
                    app.mark_config_dirty();
                }
            }),
            "Sun visibility",
            "What blocks the sun. Sky portals requires sky along the ray; Filtered also evaluates translucent surfaces with alpha coverage. Affects the selected sky even with world relighting off.",
            "r_sunVisibility", &VISIBILITY_LABELS, current);
        rows.reset_by(VISIBILITY_LABELS[VISIBILITY.iter().position(|m| *m == d.sun_visibility).unwrap_or(0)],
            VideoId::Reset(R::Environment(u::ENV_ROW_SUN_VISIBILITY)));
        if v.sky_backend == 1 {
            rows.cvar_choice("Blue Water cached sky override",
                "Normally leave B: Cached. In Baked, A uses the live sky shader for comparison. Realtime always uses the live shader; native Blue Water clouds and weather can also require it.",
                "r_blueSkyCubeAB", &[("0", "A: Live"), ("1", "B: Cached")], &v.blue_sky_cube_ab.to_string());
        }

        rows.section("Sun replacement");
        rows.note("Sun direction, colour and intensity are edited on Sky. Subtraction removes the old baked sun; live sunlight adds the current sun separately.", Tone::Faint);
        rows.cvar_switch("Add world sunlight",
            "Adds the current sun to world surfaces. Moving casters and optional nearby world shadows use Cascaded Shadow Maps; subtract baked sunlight below to avoid doubling. Realtime mode supplies its own sun/moon light.",
            "r_sunLighting", v.sun_lighting);
        rows.disable_last(!relit || !baked_mode);
        let entity_csm = v.dynamic_shadows == DynamicShadowsMode::CascadedShadowMapsEntities;
        rows.cvar_switch("Realtime nearby world shadows",
            "CSM shadows from nearby map geometry. Blends into baked shadows at the shadow-distance limit; adds ongoing GPU cost. Realtime relighting always includes world casters when CSM is selected.",
            "r_staticWorldCsm", v.static_world_csm);
        rows.disable_last(!relit || !(entity_csm && baked_mode));
        if !entity_csm {
            rows.note("Enable Cascaded Shadow Maps in Lighting to use static-world CSM.", Tone::Faint);
        }
        rows.note("Moving models follow the current sky in Baked and Realtime, keeping room light from the chosen Entity ambient lighting; sun/moon shadows use the selected shadow method.", Tone::Dim);

        rows.section("Baked lighting");
        let authored = self.map_sun_editor_values();
        let detected = self.baked_sun_direction_status;
        let found = matches!(detected, BakedSunDirectionStatus::Found { .. });
        let using_detected = matches!(detected, BakedSunDirectionStatus::Found { using_detected: true, .. });
        let searching = matches!(detected, BakedSunDirectionStatus::Searching);
        let ready = authored.is_some() || found;
        if authored.is_none() && !ready {
            rows.note("No q3map_sun in the current shaders. Detect the original baked sun from lightmap shadow edges below.", Tone::Warning);
        } else if let Some((yaw, pitch, intensity, color)) = authored {
            rows.note("With compiler settings, removal projects the authored sun into the lightmap before exposure; other maps use an estimate.", Tone::Dim);
            rows.note(&format!("Map sun: azimuth {yaw:.1}°  elevation {pitch:.1}°  intensity {intensity:.0}  RGB {:.2} {:.2} {:.2}",
                color[0], color[1], color[2]), Tone::Faint);
        }
        let label = if found { if using_detected { "Sun detected" } else { "Use detected sun" } } else { "Find original sun" };
        rows.action(act(|app, _| {
                app.render_command(RenderCommand::FindBakedSunDirection);
                app.video.baked_sun_removal_auto = true;
                app.video.baked_sun_removal_contour = false;
                app.sync_post_effects();
                app.mark_config_dirty();
            }),
            "Find baked sun direction",
            "One-time search of BSP shadow edges. A low-resolution CPU search across azimuth/elevation with coarse-to-fine refinement; does not change the sky sun. Rebuilds removal masks in the background and keeps the original map if the result is uncertain. With Sky gain calibration C, maps without a q3map_sun run this once automatically and reuse the result.",
            label, false, relit && !using_detected && !searching && !matches!(detected, BakedSunDirectionStatus::Unavailable));
        if authored.is_some() && (found || searching) {
            rows.choice(act(|app, value| if let Value::Index(k) = value {
                    app.render_command(RenderCommand::SelectBakedSunDirection { detected: k == 1 });
                }),
                "Baked sun source",
                "Direction used to remove the old baked sun. Map sun restores the shader-authored direction and recalibrates; Detected reuses the last matching result. Neither changes the live sky sun.",
                "", &["Map sun (authored)", "Detected"], if using_detected { 1 } else if searching { usize::MAX } else { 0 });
            rows.disable_last(!relit);
        }
        match detected {
            BakedSunDirectionStatus::Searching => rows.note("Comparing low-resolution sun shadow candidates (background CPU)...", Tone::Dim),
            BakedSunDirectionStatus::Found { azimuth, elevation, confidence, using_detected } => rows.note(&format!(
                "Baked sun found: azimuth {azimuth:.1}°  elevation {elevation:.1}°  edge fit {confidence:.2}; using the {} direction.",
                if using_detected { "detected" } else { "authored map" }), Tone::Dim),
            BakedSunDirectionStatus::Failed => rows.note("No reliable original sun found (see console). Original lightmap preserved; you can retry.", Tone::Warning),
            _ => {}
        }
        if ready && !v.baked_sun_shadow_map {
            rows.note("Legacy fallback ignores occlusion and can subtract inside baked shadows; choose Shadow map below.", Tone::Warning);
        }
        let removal = if v.baked_sun_removal_contour { 2 } else if v.baked_sun_removal_auto { 1 } else { 0 };
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video.baked_sun_removal_auto = k == 1;
                app.video.baked_sun_removal_contour = k == 2;
                app.sync_post_effects();
                app.mark_config_dirty();
            }),
            "Automatic sunlight removal",
            "How the removal strength is fitted. Auto uses one map-wide strength: the median of local shadow-edge fits, one vote per 128-unit world zone. Contour Guided keeps each zone's own strength and fades between zones, so bounce differences around the map are respected. Both are background-baked and cached; Off uses the manual strength below.",
            "", &["Off", "Auto", "Auto (Contour Guided)"], removal);
        rows.disable_last(!relit || !ready);
        if removal != 0 {
            let status = match self.baked_sun_auto_status {
                BakedSunAutoStatus::Calibrated(strength) => format!("{strength:.2}x (Auto)"),
                BakedSunAutoStatus::ContourGuided => "Zone field ready (local strength per 128-unit zone)".to_owned(),
                BakedSunAutoStatus::Calibrating => "Calibrating...".to_owned(),
                BakedSunAutoStatus::Unavailable => "N/A (insufficient evidence)".to_owned(),
            };
            rows.status(super::Id::None, "Subtract baked sunlight",
                "Map-calibrated removal strength. Auto fits sunlight/shadow contrast on the original lightmaps; turning Auto off restores the saved manual strength.",
                &status, Tone::Dim);
        } else {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.set_baked_field(|v| v.baked_sun_removal = n);
                    app.environment_selected = u::ENV_ROW_BAKED_SUN_REMOVAL;
                    app.touch_baked_sun_debug();
                }),
                "Subtract baked sunlight",
                "Manual removal strength. 0 leaves authored lighting unchanged; 1 removes the predicted direct sun. Relighting with clouds may raise the effective minimum.",
                "", v.baked_sun_removal, 0.0, 1.0, 0.01);
            rows.reset_by(&format!("{:.2}", d.baked_sun_removal), VideoId::Reset(R::Environment(u::ENV_ROW_BAKED_SUN_REMOVAL)));
            rows.disable_last(!relit || !ready);
        }

        rows.section("Sun removal diagnostics");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.baked_sun_debug_view = k.min(2) as u8;
                app.sun_ray_until = None;
                app.sync_sun_ray();
            }),
            "Live preview",
            "Removal heatmap or sun visibility. Auto on drag shows the heatmap while dragging the subtraction slider. Removed amount: black none, bright red more removed. Sun visibility: green reaches the surface, red blocked, blue map not ready or projection failed, amber Legacy without occlusion data. The coloured beam shows the authored map-sun direction and hue.",
            "", &["Auto on drag", "Removed amount", "Sun visibility"], usize::from(self.baked_sun_debug_view.min(2)));
        rows.disable_last(!relit || !ready);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.set_baked_field(|v| v.baked_sun_shadow_map = k == 1);
                app.touch_baked_sun_debug();
            }),
            "Old sun visibility",
            "Fallback visibility without a measured fit. Legacy uses surface facing only. Shadow map uses a cached BSP shadow map and sky-admission map from the authored q3map_sun direction; paired fits follow the original lightmap edges. Does not require CSM.",
            "", &["Legacy", "Shadow map"], usize::from(v.baked_sun_shadow_map));
        rows.set_default(Some(Value::Index(usize::from(d.baked_sun_shadow_map))));
        rows.disable_last(!relit);
        baked!("Old shadow edge softness", "Fallback shadow-map filter radius in texels. Larger softens fallback visibility but may blur detail; paired fits keep the original edges. Default 2.5.", baked_sun_edge_softness, 0.0, 24.0);
        rows.disable_last(!relit);
        baked!("Fallback baked-light fraction", "Safety cap without a reliable fit. 0.48 limits the estimate to 48% of a lightmap sample; paired surfaces use their measured shadow baseline and direct-light bound. Default 0.48.", baked_sun_direct_limit, 0.0, 0.9);
        rows.disable_last(!relit);

        rows.section("Sky illumination");
        rows.note("Cached lightmaps in Baked, live lighting in Realtime; every sky mode shares the illumination and CSM shadows.", Tone::Faint);
        rows.cvar_switch("Protect authored room lighting",
            "Keeps enclosed rooms lit by their own lights. Off uses the original sky multiplier everywhere (including indoors). On estimates daylight dependence from direct sky access and two diffuse bounces: rooms keep local illumination while outdoor shadows follow the sky. With Realtime room protection, static BSP surfaces use the cached sky bake; live CSM remains. An approximation, not full indirect-light separation; needs CSM and the sky bake.",
            "r_skyWorldLightIsolation", v.sky_world_light_isolation);
        rows.disable_last(!relit);
        if v.sky_world_light_isolation {
            rows.cvar_choice("Sky transport preview",
                "White-sky response diagnostic on lightmaps. Direct shows sky access; Bounced follows two diffuse reflections; Total combines them. Brighter means more sky response, not the fraction of authored daylight. Fixed 60% reflectance, no artificial lights; magenta means unavailable. Lightmap-only view hides textures.",
                "r_lightmapSignal", &[("0", "Off"), ("9", "Direct"), ("10", "Bounced"), ("11", "Total")], &v.lightmap_signal.to_string());
            rows.disable_last(!relit);
            if baked_mode && (!v.baked_sun_cache || v.sky_world_bake_ab == 0) {
                rows.note("Baked mode needs B: Sky bake and the baked sun cache for room protection.", Tone::Dim);
            } else if !baked_mode {
                rows.note("Realtime world sky is cached and recomposed when the sky changes (up to once a second); caster shadows stay live.", Tone::Dim);
            }
        }
        rows.cvar_choice("Sky gain calibration",
            "Day/night calibration of map illumination. A: absolute gain. B: daylight approaches authored exposure. C: compares the time of day to the map's authored sunlight (or an assumed daytime reference). Shared by Vanilla and Blue Water.",
            "r_skyWorldGainMode", &[("0", "A: Original"), ("1", "B: Daylight"), ("2", "C: Map time")], &v.sky_world_gain_mode.to_string());
        rows.disable_last(!relit);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_baked_field(|v| v.sky_world_lighting_strength = n) }),
            "Sky world lighting",
            "World brightness from the sky. 0% off, 100% full. Baked updates cached lighting; Realtime uses live lighting with live CSM, or cached sky gain with room protection.",
            "", v.sky_world_lighting_strength, 0.0, 1.0, 0.01);
        rows.set_default(Some(Value::Number(d.sky_world_lighting_strength)));
        rows.display_last(&format!("{:.0}%", v.sky_world_lighting_strength * 100.0));
        rows.disable_last(!relit);
        rows.cvar_choice("Sky approximation in lightmaps",
            "Baked mode only. A: original relighting, no sky gain in lightmaps. B: applies Sky world lighting to BSP lightmaps and eligible vertex-lit surfaces; needs CSM and the baked sun cache. Vanilla uses an analytic sun-elevation approximation; Blue Water uses its atmosphere.",
            "r_skyWorldBakeAB", &[("0", "A: Original"), ("1", "B: Sky bake")], if v.sky_world_bake_ab != 0 { "1" } else { "0" });
        rows.disable_last(!relit || !baked_mode);
        if baked_mode && v.sky_world_bake_ab != 0 && !v.baked_sun_cache {
            rows.note("B needs the baked sun cache (r_bakedSunCache 1). Cascades are managed automatically while relighting.", Tone::Faint);
        }

        rows.section("Entity fixture experiment");
        rows.cvar_choice("Fixture lighting on models",
            "Shadowed fixture accents on models. Session-only; needs Relight map and CSM. B keeps baked entity lighting and adds individually shadowed accents from authored map fixtures on players and lit models; world lightmaps stay intact. Hardware RT keeps its own model receiver. Wait for pipeline compilation before comparing.",
            "r_entityFixtureLightingAB", &[("0", "A: Existing"), ("1", "B: Fixtures")], if v.entity_fixture_lighting_ab { "1" } else { "0" });
        rows.disable_last(!relit);
        if v.entity_fixture_lighting_ab && !v.effective_shadow_mode().is_csm() {
            rows.note("Cascaded Shadow Maps are needed to activate B.", Tone::Faint);
        }
        if v.entity_fixture_lighting_ab && v.dynamic_lights == crate::ui::DynamicLightsMode::RayTracedHardware {
            rows.note("Hardware ray tracing keeps its own model lighting; this experiment applies to raster lighting.", Tone::Faint);
        }

        rows.section("Added map lights");
        rows.note("Each source adds runtime illumination and optional lightmap reconstruction; lamp-shadow sources in Lighting never add light.", Tone::Faint);
        rows.switch(step(u::VIDEO_ROW_PROMOTE_SHADER_GLOW, usize::from(v.promote_shader_glow)), "Shader source: glow stages",
            "Surfaces with the JKA glow marker emit light. Texture colour/energy and actual BSP surface geometry determine the light.",
            "", v.promote_shader_glow);
        rows.reset_by(on_off(d.promote_shader_glow), vreset(u::VIDEO_ROW_PROMOTE_SHADER_GLOW));
        rows.disable_last(!relit);
        rows.switch(step(u::VIDEO_ROW_PROMOTE_SHADER_ADDITIVE, usize::from(v.promote_shader_additive)), "Shader source: additive stages",
            "Visible additive emission stages emit light. GL_ONE GL_ONE or SRC_ALPHA ONE: broader than glow, useful for legacy emissive materials never tagged for Dynamic Glow.",
            "", v.promote_shader_additive);
        rows.reset_by(on_off(d.promote_shader_additive), vreset(u::VIDEO_ROW_PROMOTE_SHADER_ADDITIVE));
        rows.disable_last(!relit);
        rows.switch(step(u::VIDEO_ROW_PROMOTE_SHADER_EMISSIVE, usize::from(v.promote_shader_emissive)), "Shader source: emissive maps",
            "Emissive companion textures emit light. _emissive/_emission/_emit/_glow maps; mostly-black masks are energy/coverage weighted so the surface is not a full-white emitter.",
            "", v.promote_shader_emissive);
        rows.reset_by(on_off(d.promote_shader_emissive), vreset(u::VIDEO_ROW_PROMOTE_SHADER_EMISSIVE));
        rows.disable_last(!relit);
        rows.switch(step(u::VIDEO_ROW_EMISSIVE_AREA_LIGHTS, usize::from(v.emissive_area_lights)), "Authored surface / area lights",
            "Area emitters from q3map_surfacelight. Mapper-authored metadata; shader-driven promotion above is separate, so a surface is never emitted twice.",
            "", v.emissive_area_lights);
        rows.reset_by(on_off(d.emissive_area_lights), vreset(u::VIDEO_ROW_EMISSIVE_AREA_LIGHTS));
        rows.disable_last(!relit);

        ("Advanced environment".to_owned(), "Technical relighting overrides and diagnostic experiments.".to_owned())
    }
}
