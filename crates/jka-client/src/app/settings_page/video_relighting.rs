//! Contextual lighting subsettings, built only for the active feature.
use super::video::{act, modes, step, VideoId};
use super::video_lighting::{on_off, vreset};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::renderer::{BakedSunAutoStatus, BakedSunDirectionStatus, RenderCommand};
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{SunVisibilityMode, VideoSettings};

const VISIBILITY: [SunVisibilityMode; 3] = [SunVisibilityMode::Legacy, SunVisibilityMode::SkyPortals, SunVisibilityMode::Filtered];
const VISIBILITY_LABELS: [&str; 3] = ["Legacy", "Sky portals", "Filtered / High"];

impl App {
    /// A baked-lighting field: write it, then sync like the egui slider.
    pub(super) fn set_baked_field(&mut self, edit: impl FnOnce(&mut VideoSettings)) {
        edit(&mut self.video);
        self.sync_post_effects();
        self.mark_config_dirty();
    }

    /// Sky page: the relighting mode and the map-wide brightness balance.
    pub(super) fn world_lighting_rows(&self, rows: &mut Rows, developer: bool) {
        rows.section("World lighting");
        rows.cvar_choice("World lighting mode",
            "Off keeps the authored JKA lighting. Baked caches relit sun, sky and lamp lighting over the residual lightmap; dragging a sun/time slider previews live shadows and rebakes on release. Live discards the authored lightmap and uses flat ambient plus live sun/moon shadows and lights. Also selects the shared sky update mode.",
            "r_relightMap", &[("0", "Off"), ("1", "Baked"), ("2", "Live")], &self.video.active_relighting_mode().to_string());
        if !self.video.sun_override { return; }
        rows.subsettings(|rows| {
            self.world_brightness_rows(rows, developer);
            self.lighting_developer_switch(rows);
            if developer {
                rows.buttons("Restore relighting defaults (also resets added map lights, baked balance, and nearby world shadows).", &[
                    (act(|app, _| app.reset_relighting_page()).into(), "Restore relighting defaults", false),
                ]);
            }
        });
    }

    /// Brightness controls for the active relighting mode; the rest of the
    /// residual-light balance is developer tuning.
    fn world_brightness_rows(&self, rows: &mut Rows, developer: bool) {
        let v = &self.video;
        let d = VideoSettings::default();
        let mode = v.active_relighting_mode();
        macro_rules! baked {
            ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_baked_field(|v| v.$field = n) }),
                    $label, $help, "", v.$field, $lo, $hi, 0.01);
                rows.set_default(Some(Value::Number(d.$field)));
            };
        }
        if mode == 1 {
            baked!("Original lightmap contribution", "Residual authored lightmap brightness: 0 removes it; 1 preserves it. Generated direct and indirect lighting are independent.", baked_indirect_scale, 0.0, 2.0);
            if v.baked_indirect_scale > 0.0 {
                rows.subsettings(|rows| self.baked_sun_removal_rows(rows, developer));
            }
            if developer {
                baked!("Baked indirect saturation", "Saturation of residual baked light. Not textures or dynamic sunlight. Default 1.0.", baked_indirect_saturation, 0.0, 2.0);
                baked!("Baked indirect power", "Night-mode darkening curve. 1.0 unchanged, 2.0 squared, 3.0 cubed; preserves RGB hue by shaping linear luminance. Try 2.5 with brightness 1.0.", baked_indirect_power, 1.0, 4.0);
                baked!("Baked highlight preservation", "Keeps bright baked pools. 0 darkens all baked light with the power curve; 1 preserves high-intensity pools (including likely lamps). Luminance-based, not actual spotlight separation.", baked_indirect_highlight_preserve, 0.0, 1.0);
            }
        }
        if mode == 1 || mode == 2 {
            rows.cvar_slider("Ambient", "Linear ambient fill with a logarithmic slider for finer dark-scene adjustments. 0 is off, 0.01 is 1%, 1 is full intensity. Click the number to enter an exact value. Locked, it uses the worldspawn's authored map ambient in Baked or Live (r_relightAmbientAuto); unlock for a manual neutral ambient. Independent of GI. Cached credits ambient retained in the original lightmap.", "r_relightAmbient", v.relight_ambient, 0.0, 1.0, 0.0001);
            rows.logarithmic_last();
            rows.lock_cvar_last("r_relightAmbientAuto", v.relight_ambient_auto);
        }
    }

    /// Sky page, Sky section: how much the sky lights the relit world, and in what color.
    pub(super) fn sky_light_rows(&self, rows: &mut Rows, developer: bool) {
        let v = &self.video;
        let d = VideoSettings::default();
        let mode = v.active_relighting_mode();
        if v.sun_override {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_baked_field(|v| v.sky_world_lighting_strength = n) }),
                "Sky world lighting",
                "World brightness from the sky, including the sky light World GI bounces. 0% off, 100% full. Baked updates cached lighting; Realtime uses live lighting with live CSM, or cached sky gain with room protection.",
                "", v.sky_world_lighting_strength, 0.0, 1.0, 0.01);
            rows.set_default(Some(Value::Number(d.sky_world_lighting_strength)));
            rows.display_last(&format!("{:.0}%", v.sky_world_lighting_strength * 100.0));
        }
        // With relighting Off the sky light color still drives the snow light
        // (r_snowGroundLight), so its source and color stay editable.
        if !v.sun_override || mode == 1 || mode == 2 {
            // Sun color source lives with Sun color on the Sky page.
            let authored_sky = self.map_authored_sky_light.map(|rgb| {
                let peak = rgb.into_iter().fold(0.0f32, f32::max);
                if peak > 0.0 { rgb.map(|c| c / peak) } else { [0.0; 3] }
            });
            // On the authored skybox, Automatic and Authored are the same light.
            let vanilla = v.sky_backend == 0;
            let (sources, source): (&[&str], usize) = if vanilla {
                (&["Authored", "Custom"], usize::from(v.relight_sky_color_mode == 2))
            } else {
                (&["Automatic", "Authored", "Custom"], usize::from(v.relight_sky_color_mode))
            };
            rows.choice(act(|app, value| if let Value::Index(k) = value {
                let k = if app.video.sky_backend == 0 && k == 1 { 2 } else { k };
                if k == 2 && app.video.relight_sky_color_mode != 2 && (app.video.relight_sky_color_mode == 1 || app.video.sky_backend == 0) {
                    if let Some(rgb) = app.map_authored_sky_light {
                        let peak = rgb.into_iter().fold(0.0f32, f32::max);
                        app.video.relight_sky_color = if peak > 0.0 { rgb.map(|c| c / peak) } else { [0.0; 3] };
                    }
                }
                app.set_baked_field(|v| v.relight_sky_color_mode = k.min(2) as u8);
            }), "Sky light color source", if vanilla {
                "Authored: the map's compiler sky color, or its skybox's average if none is defined. Custom affects illumination only."
            } else {
                "Automatic: selected sky's native diffuse radiance. Authored: map compiler sky hue, or automatic if absent. Custom affects illumination only."
            },
                "", sources, source);
            rows.set_default(Some(Value::Index(0)));
            let sky_preview = match v.relight_sky_color_mode {
                2 => Some(v.relight_sky_color),
                1 => authored_sky,
                _ if v.sky_backend == 0 => authored_sky,
                _ => None,
            };
            if let Some(rgb) = sky_preview {
                rows.color(act(|app, value| if let Value::Color(rgb) = value {
                    app.set_baked_field(|v| { v.relight_sky_color = rgb; v.relight_sky_color_mode = 2; });
                }), "Sky light color", "Editing switches to Custom; sky intensity and visibility are preserved.", "", rgb, &[]);
                let default = authored_sky.map_or_else(|| (if vanilla { "Authored" } else { "Automatic" }).to_owned(),
                    crate::ui::color_picker::hex);
                rows.reset_by(&default, act(|app, _| {
                    let mode = u8::from(app.map_authored_sky_light.is_some());
                    app.set_baked_field(|v| v.relight_sky_color_mode = mode);
                    app.publish_ui();
                }));
            } else { rows.note(if v.sky_backend == 0 { "This map defines no sky light color; its skybox's average is used." }
                else { "Automatic sky radiance varies by direction; no single RGB swatch." }, Tone::Faint); }
        }
        if developer && v.sun_override {
            self.sky_illumination_developer_rows(rows);
        }
    }

    /// Sky page, Sun section: how the cached sunlight is baked.
    pub(super) fn baked_sunlight_rows(&self, rows: &mut Rows, developer: bool) {
        let v = &self.video;
        if v.active_relighting_mode() != 1 { return; }
        if v.baked_sun_cache {
            let shown = VideoSettings::shadow_diameter(v.baked_sun_angular_diameter, v.blue_water_environment.sun_size);
            rows.cvar_slider("Sun shadow softness", "Full angular diameter in degrees. 0 = hard shadows, 0.53 = realistic, 1–4 = artistic softness. Locked, it follows Sun size; unlock to set it independently. Rebakes cached sunlight; does not blur the lightmap or alter live CSM.", "r_bakedSunAngularDiameter", shown, 0.0, 4.0, 0.01);
            rows.lock_last(act(|app, value| if let Value::Bool(on) = value {
                    app.set_baked_field(|v| v.baked_sun_angular_diameter = if on { -1.0 } else {
                        let shown = VideoSettings::shadow_diameter(-1.0, v.blue_water_environment.sun_size);
                        (shown * 100.0).round() / 100.0
                    });
                    app.publish_ui();
                }),
                v.baked_sun_angular_diameter < 0.0);
        }
        if developer {
            rows.cvar_switch("Cache static sunlight", "Bake supported static BSP sunlight when lighting inputs change; unsupported receivers stay live.", "r_bakedSunCache", v.baked_sun_cache);
            if v.baked_sun_cache {
                rows.subsettings(|rows| {
                    rows.cvar_choice("Baked lighting AA", "Sun/moon and local-light shadow sampling. Adaptive tiles retain fine runtime detail. Resolved modes bake a denser ordinary lightmap with 4×4 or 8×8 edge integration and no runtime fine-tile samples. Density is capped by the existing direct-light texture budgets; higher modes can take longer to bake.", "r_bakedSunAA", &[("0", "Single ray"), ("1", "Edge filter"), ("2", "2×2 adaptive"), ("3", "Adaptive tiles"), ("4", "Resolved 2×"), ("5", "Resolved 8×")], &v.baked_sun_aa.to_string());
                    rows.cvar_choice("Baked lighting receiver normals", "Static bake normal smoothing; does not change dynamic CSM.", "r_bakedSunNormals", &[("0", "Authored"), ("1", "Shared edge"), ("2", "Auto-smooth")], &v.sun_receiver_normals.to_string());
                    rows.cvar_switch("Baked lighting terminator correction", "Offset baked direct-light rays to the smoothed receiver surface. Rebakes.", "r_bakedSunTerminator", v.sun_terminator);
                });
            }
        }
    }

    /// Under Original lightmap contribution: removing the sunlight already baked into it.
    fn baked_sun_removal_rows(&self, rows: &mut Rows, developer: bool) {
        let v = &self.video;
        let d = VideoSettings::default();
        if v.active_relighting_mode() != 1 { return; }
        let relit = true;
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
        let authored = self.map_sun_editor_values();
        let detected = self.baked_sun_direction_status;
        let found = matches!(detected, BakedSunDirectionStatus::Found { .. });
        let using_detected = matches!(detected, BakedSunDirectionStatus::Found { using_detected: true, .. });
        let searching = matches!(detected, BakedSunDirectionStatus::Searching);
        let ready = authored.is_some() || found;
        if authored.is_none() && !ready {
            rows.note("No q3map_sun in the current shaders. Detect the original baked sun from lightmap shadow edges below.", Tone::Warning);
        } else if let (true, Some((yaw, pitch, intensity, color))) = (developer, authored) {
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
            rows.note("Legacy fallback ignores occlusion and can subtract inside baked shadows; choose Shadow map in developer settings.", Tone::Warning);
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

        if developer {
        rows.note("Sun removal diagnostics", Tone::Dim);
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
        if v.baked_sun_shadow_map {
        baked!("Old shadow edge softness", "Fallback shadow-map filter radius in texels. Larger softens fallback visibility but may blur detail; paired fits keep the original edges. Default 2.5.", baked_sun_edge_softness, 0.0, 24.0);
        rows.disable_last(!relit);
        }
        baked!("Fallback baked-light fraction", "Safety cap without a reliable fit. 0.48 limits the estimate to 48% of a lightmap sample; paired surfaces use their measured shadow baseline and direct-light bound. Default 0.48.", baked_sun_direct_limit, 0.0, 0.9);
        rows.disable_last(!relit);

        }
    }

    fn sky_illumination_developer_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        let mode = v.active_relighting_mode();
        let baked_mode = mode == 1;
        let relit = mode != 0;
        if mode != 2 {
        rows.cvar_switch("Protect authored room lighting",
            "Keeps enclosed rooms lit by their own lights. Off uses the original sky multiplier everywhere (including indoors). On estimates daylight dependence from direct sky access and two diffuse bounces: rooms keep local illumination while outdoor shadows follow the sky. With Realtime room protection, static BSP surfaces use the cached sky bake; live CSM remains. An approximation, not full indirect-light separation; needs CSM and the sky bake.",
            "r_skyWorldLightIsolation", v.sky_world_light_isolation);
        rows.disable_last(!relit);
        if v.sky_world_light_isolation {
            rows.cvar_choice("Sky transport preview",
                "White-sky response diagnostic on lightmaps. Direct shows sky access; Bounced follows two diffuse reflections; Total combines them. Brighter means more sky response, not the fraction of authored daylight. Fixed 60% reflectance, no artificial lights; magenta means unavailable. Lightmap-only view hides textures.",
                "r_lightmapSignal", &[("0", "Off"), ("9", "Direct"), ("10", "Bounced"), ("11", "Total")], &v.lightmap_signal.to_string());
            rows.disable_last(!relit);
            if baked_mode && !v.baked_sun_cache {
                rows.note("Baked mode needs the baked sun cache for room protection.", Tone::Dim);
            } else if !baked_mode {
                rows.note("Realtime world sky is cached and recomposed when the sky changes (up to once a second); caster shadows stay live.", Tone::Dim);
            }
        }
        }
        rows.cvar_choice("Sky gain calibration",
            "Day/night calibration of map illumination. A: absolute gain. B: daylight approaches authored exposure. C: compares the time of day to the map's authored sunlight (or an assumed daytime reference). Shared by all sky models. In Cached mode, gain calibrates retained original lightmap illumination, not generated direct or local lights; with no retained lightmap contribution, gain has little effect.",
            "r_skyWorldGainMode", &[("0", "A: Original"), ("1", "B: Daylight"), ("2", "C: Map time")], &v.sky_world_gain_mode.to_string());
        rows.disable_last(!relit);
    }

    pub(super) fn sky_lighting_diagnostics(&self, rows: &mut Rows) {
        let v = &self.video;
        let d = VideoSettings::default();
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

    }

    pub(super) fn gi_detail_rows(&self, rows: &mut Rows, developer: bool, method: u32) {
        if (3..=5).contains(&method) {
        rows.cvar_slider("Surfel rays per frame", "Maximum scheduled bounce rays; excludes validation and shadow rays. Applies to surfel methods 3–5.", "r_surfelRays", self.cv_f("r_surfelRays"), 1.0, 100000.0, 1.0);
        }
        if (4..=5).contains(&method) {
        rows.cvar_slider("Atlas receiver texels per frame", "Maximum receiver texels updated per frame. Applies to atlas methods 4 and 5.", "r_surfelAtlasTexels", self.cv_f("r_surfelAtlasTexels"), 1.0, 262144.0, 1.0);
        }
        if method == 4 {
        rows.cvar_dropdown("Lightmap atlas extent", "Native BSP pages or a packed square atlas. Rebuilds atlas and cache.", "r_surfelAtlasSize", &[("0", "Native BSP"), ("1024", "1024"), ("2048", "2048"), ("4096", "4096"), ("8192", "8192")], &self.cv("r_surfelAtlasSize"));
        }
        if method == 5 {
        rows.cvar_slider("Material atlas density", "Lighting texels per base texture UV repeat. Rebuilds charts and cache.", "r_surfelMaterialDensity", self.cv_f("r_surfelMaterialDensity"), 4.0, 64.0, 1.0);
        }

        if developer && (3..=5).contains(&method) {
            rows.cvar_slider("Surfel placement scale", "World-unit conversion; smaller means denser surfels. Resets cache.", "r_surfelScale", self.cv_f("r_surfelScale"), 0.5, 128.0, 0.1);
        }
    }

    pub(super) fn rt_lighting_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        const TRACE: [(&str, &str); 3] = [
            ("Full", "Fresh dynamic-light shadow rays every frame."),
            ("Half", "Solari importance resampling: trace one local-light sample per two candidates. More noise."),
            ("Quarter", "Solari importance resampling: trace one local-light sample per four candidates. More noise."),
        ];
        rows.cvar_choice("RT ray budget",
            "Shadow rays per receiver. Solari weighted light sampling reduces shadow rays at the material receiver, without a visibility-history pass. Lower budgets add sampling noise. Dynamic lights have a one-sample floor, so a lone point light cannot become cheaper. FPS gains depend on the scene.",
            "r_rtTraceRate", &[("1", "Full"), ("2", "Half"), ("4", "Quarter")], &v.rt_trace_rate.to_string());
        rows.append_help(&modes(&TRACE));

        const TAA: [(&str, &str); 3] = [
            ("Off", "No regional temporal resolve."),
            ("On", "Temporal filtering inside runtime-light influence volumes. Retains MSAA; no extra shadow rays. Also filters textures and FX inside those regions."),
            ("Mask", "Green marks conservative RT light influence volumes; black stays unfiltered. Includes surfaces behind shadow blockers."),
        ];
        rows.cvar_choice("RT regional TAA",
            "Temporal filtering inside RT light volumes. Adds it to the final scene color there. Retains MSAA; enabling disables FXAA and SMAA. Uses full-screen history and depth/motion data, so savings depend on scene coverage.",
            "r_rtTaa", &[("0", "Off"), ("1", "On"), ("2", "Mask")], &v.rt_taa.to_string());
        rows.append_help(&modes(&TAA));
        if v.taa {
            rows.append_help("Inactive while global TAA is enabled: global TAA already filters the scene.");
        }
        rows.disable_last(v.taa);
        const SAMPLES: [(&str, &str); 3] = [
            ("1", "Current ray budget. Fastest; more visible grain."),
            ("2", "Two samples per soft source. Less grain, higher GPU cost."),
            ("4", "Four samples per soft source. Highest quality and GPU cost."),
        ];
        rows.cvar_choice("RT samples",
            "Samples per soft dynamic light. Point lights stay at one ray. TAA can further reduce noise.",
            "r_rtSamples", &[("1", "1"), ("2", "2"), ("4", "4")], &v.rt_samples.to_string());
        rows.append_help(&modes(&SAMPLES));


    }

    pub(super) fn moving_light_debug_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        let d = VideoSettings::default();
        rows.switch(step(u::VIDEO_ROW_DYNAMIC_LIGHT_DEBUG, usize::from(v.dynamic_light_debug)), "Dynamic light debug view",
            "Shows direct local-light footprints. World surfaces become neutral dark gray and normal BSP textures, baked lightmaps/static vertex light, sun, reflections, GI, emissive shading and in-surface weather/fog are bypassed so RGB/intensity footprints are easy to inspect. Runtime FX, enabled map point lights, authored surfacelight emitters and shader-promoted emitters follow their normal source toggles. Session-only; does not alter light data.",
            "", v.dynamic_light_debug);
        rows.reset_by(on_off(d.dynamic_light_debug), vreset(u::VIDEO_ROW_DYNAMIC_LIGHT_DEBUG));

    }
}
