//! Setup > Video > Environment quality: how sky effects are rendered and what they cost. Their
//! look is set on the Sky and Weather pages.
use super::video::{act, env, VideoId};
use super::video_lighting::on_off;
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::blue_water_environment::Settings as Sky;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{CloudRenderResolution, FogMode, PuddleQuality, VideoSettings};

fn reset_env(row: usize) -> VideoId {
    VideoId::Reset(R::Environment(row))
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

const RESOLUTIONS: [CloudRenderResolution; 4] = [
    CloudRenderResolution::Quarter, CloudRenderResolution::Half, CloudRenderResolution::ThreeQuarter, CloudRenderResolution::Full,
];
const RESOLUTION_LABELS: [&str; 4] = ["25%", "50%", "75%", "100%"];
const QUALITY: [&str; 5] = ["Low", "Medium", "High", "Ultra", "Match sky"];
// r_drawfog 0 stays for the console and the Shitter preset; the menu does not offer it.
const FOGS: [FogMode; 3] = [FogMode::LegacyDrawFog1, FogMode::LegacyDrawFog2, FogMode::Volumetric];
const FOG_LABELS: [&str; 3] = ["Legacy 1", "Legacy 2", "Volumetric"];
const PUDDLES: [PuddleQuality; 2] = [PuddleQuality::Standard, PuddleQuality::High];

impl App {
    pub(super) fn environment_quality_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        let on = v.cloud_model() == 1;

        rows.section("Clouds");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
            app.set_cv("r_clouds", &["0", "1", "2"][k.min(2)]);
        }), "Cloud model", "Off, Blue Water, or native Ponlai cached clouds.", "r_clouds", & ["Off", "Blue Water", "Ponlai (cached)"], usize::from(v.cloud_model()));
        rows.set_default(Some(Value::Index(usize::from(d.cloud_model()))));
        if v.cloud_model() == 2 {
            rows.note(if v.fast_sky != 0 {
                "Fastsky hides clouds. Choose a sky on the Sky page to see them."
            } else if v.sky_backend == 2 && !v.sky_fractal_override {
                "Ponlai clouds and cirrus are cached with the sky."
            } else {
                "Ponlai clouds overlay the selected sky. Lighting, fog and reflections follow the sky. Painted clouds in map textures remain visible."
            }, Tone::Dim);
        }
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.video.cloud_portal_depth = k.min(2) as u8;
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
            }),
            "Sky portal depth",
            "How clouds treat sky-portal terrain. Off draws clouds over misc_skyportal geometry. Redraw re-renders the portal view depth-only. Reuse has the portal pass write depth itself (needs MSAA off, otherwise Redraw).",
            "", &["Off", "Redraw", "Reuse"], usize::from(v.cloud_portal_depth.min(2)));
        rows.set_default(Some(Value::Index(usize::from(d.cloud_portal_depth.min(2)))));
        rows.disable_last(!on);
        rows.switch(env(u::ENV_ROW_CLOUD_SHADOWS, usize::from(v.cloud_shadows)), "Cloud shadows",
            "Moving cloud shadows on BSP surfaces.", "r_cloudShadows", v.cloud_shadows);
        rows.reset_by(on_off(d.cloud_shadows), reset_env(u::ENV_ROW_CLOUD_SHADOWS));
        rows.disable_last(!on);
        let current = RESOLUTIONS.iter().position(|r| *r == v.cloud_render_resolution).unwrap_or(1);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.set_environment_quality_segment(u::ENV_ROW_CLOUD_RENDER_RESOLUTION, k);
            }),
            "Render resolution",
            "Cloud buffer size per axis before upscaling. 50% processes a quarter of the cloud pixels; 25% a sixteenth. Lower softens fine detail. Blue Water keeps its 4×4 temporal reconstruction at this resolution; cloud quality is independent of the fixed Ultra sky.",
            "r_cloudRenderResolution", &RESOLUTION_LABELS, current);
        rows.reset_by(RESOLUTION_LABELS[RESOLUTIONS.iter().position(|r| *r == d.cloud_render_resolution).unwrap_or(1)],
            reset_env(u::ENV_ROW_CLOUD_RENDER_RESOLUTION));
        rows.disable_last(!on);

        if on { self.blue_cloud_quality_rows(rows); }
        if v.cloud_model() == 2 {
            let s = &v.blue_water_environment;
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.edit_sky_environment(|s| s.ponlai_motion_cycles = n.round().clamp(1.0, 12.0) as u8);
                }), "Drift refresh passes", "Samples per pixel when drifting clouds are captured again in the background. GPU cost is proportional; fewer passes give more grain. 12 matches a still sky.",
                "r_ponlaiCloudRefreshPasses", f32::from(s.ponlai_motion_cycles), 1.0, 12.0, 1.0);
            rows.set_default(Some(Value::Number(f32::from(Sky::default().ponlai_motion_cycles))));
        }

        rows.section("Fog");
        let current = FOGS.iter().position(|m| *m == v.fog_mode).unwrap_or(FOGS.len());
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&mode) = FOGS.get(k) {
                    app.environment_selected = u::ENV_ROW_FOG_MODE;
                    app.video.fog_mode = mode;
                    app.sync_post_effects();
                    app.mark_config_dirty();
                }
            }),
            "Fog mode",
            "How map fog is drawn. Legacy 1 mirrors OpenJK r_drawfog 1: fog redrawn after all material stages. Legacy 2 mirrors the JKA/OpenJK default: global fog during material stages, local brush fog redrawn. Volumetric marches a froxel grid instead, so fog receives light and shows god rays.",
            "r_drawfog", &FOG_LABELS, current);
        rows.reset_by("Legacy 2", reset_env(u::ENV_ROW_FOG_MODE));
        rows.section("Wind");
        rows.cvar_switch("Foliage wind",
            "Plants sway in the weather wind. Tree leaves, plants and grass cards; applies immediately. Procedural Godot grass keeps its own wind animation.",
            "r_foliageWind", v.foliage_wind);
        rows.preset_key(R::FoliageWind);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_wind_visuals(n) }),
            "Wind visuals",
            "What the wind carries: dust specks, gust wisps, blades torn off Fluid Ninja and Hybrid grass, and sand, dirt, gravel and leaves off ground the map marks as such. Stronger wind lifts more. 0% turns it all off. Snow, sand and acid rain show no specks or wisps; rain and snow keep loose ground down. Wind speed and direction are on the Weather page.",
            "r_windVisuals", v.wind_visuals, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.wind_visuals));
        rows.reset_by(&percent(d.wind_visuals), reset_env(u::ENV_ROW_WIND_VISUALS));
        rows.section("Precipitation");
        let current = PUDDLES.iter().position(|p| *p == v.puddle_quality).unwrap_or(1);
        rows.choice(env(u::ENV_ROW_PUDDLE_WATER, current), "Puddle water",
            "How puddles and wet ground are shaded. High uses the ocean's water response (Fresnel, sun and light glints) and streaked reflections of neon and lit surfaces; the cost is only on wet pixels.",
            "", &["Standard", "High"], current);
        rows.reset_by(["Standard", "High"][PUDDLES.iter().position(|p| *p == d.puddle_quality).unwrap_or(1)],
            reset_env(u::ENV_ROW_PUDDLE_WATER));
        self.flake_strategy_rows(rows);
        if self.has_tornado() {
            const TORNADO: [(&str, &str); 3] = [("0", "Off"), ("1", "Fast"), ("2", "Full")];
            rows.cvar_choice("Tornado", "The map's tornado. Full works out all of its cloud on every frame; Fast looks much the same at a fraction of the cost. A server's wind and its sound stay when off.",
                "r_tornado", &TORNADO, TORNADO[usize::from(self.video.tornado.min(2))].0);
            rows.reset_by(TORNADO[usize::from(d.tornado.min(2))].1, act(|app, _| app.set_baked_field(|v| v.tornado = VideoSettings::default().tornado)));
        }

        // Studio has no Weather page, so its cloud shaping stays here.
        if self.studio_graphics_native() { self.condition_tuning_rows(rows); }
        ("Environment quality".to_owned(), "Cloud, fog, wind and weather rendering methods and their cost.".to_owned())
    }

    fn blue_cloud_quality_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.choice(act(|app, value| if let Value::Index(k) = value {
            app.edit_sky_environment(|s| s.cloud_impostors = k == 1);
        }), "Cloud rendering method",
            "Native is unchanged. Cached panorama raymarches high-resolution HDR cloud textures over several seconds; BSP sky samples the cache with wind advection, approximate shell parallax and crossfades. Initial capture displays clear sky. Not a volumetric near-cloud or fog renderer.",
            "r_blueCloudImpostors", &["Realtime volumetric", "Cached panorama"], usize::from(s.cloud_impostors));
        rows.set_default(Some(Value::Index(usize::from(e.cloud_impostors))));
        if s.cloud_impostors {
            rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                app.edit_sky_environment(|s| s.cloud_panorama_size = [1024, 2048, 4096][k.min(2)]);
            }), "Panorama face resolution", "Independent of frame rate and picmip. Two HDR cubes use 96 MiB at 1K, 384 MiB at 2K, 1.5 GiB at 4K. Higher resolution takes longer to fill at the same budget.",
                "r_blueCloudPanoramaSize", &["1024", "2048", "4096"], match s.cloud_panorama_size { 1024 => 0, 4096 => 2, _ => 1 });
            rows.set_default(Some(Value::Index(1)));
        }
        rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.cloud_quality = k.min(4) as u8) }),
            "Cloud quality",
            "Cloud detail and lighting budget. Independent of render resolution. Low uses coarser steps and simpler shapes; Medium restores fine shapes; High adds turbulence, accurate lighting and light shafts; Ultra uses finer steps and larger shadow maps. Match sky follows the sky quality.",
            "", &QUALITY, usize::from(s.cloud_quality.min(4)));
        rows.set_default(Some(Value::Index(usize::from(e.cloud_quality.min(4)))));
    }

    /// Blizzard and sandstorm particle optimizations, shared by both weathers.
    fn flake_strategy_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        const BATCHES: [u32; 4] = [1, 4, 8, 16];
        let batch = BATCHES.iter().position(|b| *b == v.snow_flake_batch).unwrap_or(0);
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                if let Some(&batch) = BATCHES.get(k) { app.set_baked_field(|v| v.snow_flake_batch = batch); }
            }), "Flake batching",
            "Optimization for heavy snow or sand. Simulates one flake and draws several clustered around it; the number on screen and the drawing cost stay the same. Saves memory only above about 200% snow density (330% sand).",
            "r_snowFlakeBatch", &["Off", "4x", "8x", "16x"], batch);
        rows.reset_by("Off", act(|app, _| app.set_baked_field(|v| v.snow_flake_batch = 1)));
    }
}
