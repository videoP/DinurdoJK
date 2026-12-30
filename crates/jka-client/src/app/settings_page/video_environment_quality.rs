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
use crate::ui::{FogMode, PuddleQuality, VideoSettings};

fn reset_env(row: usize) -> VideoId {
    VideoId::Reset(R::Environment(row))
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

// r_drawfog 0 stays for the console and the Shitter preset; the menu does not offer it.
const FOGS: [FogMode; 3] = [FogMode::LegacyDrawFog1, FogMode::LegacyDrawFog2, FogMode::Volumetric];
const FOG_LABELS: [&str; 3] = ["Legacy 1", "Legacy 2", "Volumetric"];
const PUDDLES: [PuddleQuality; 2] = [PuddleQuality::Standard, PuddleQuality::High];

impl App {
    pub(super) fn environment_quality_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();

        rows.section("Clouds");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
            app.set_cv("r_clouds", ["0", "2"][k.min(1)]);
        }), "Cloud model", "Ponlai cached clouds over any sky. They dim and colour the light on the map and the water.", "r_clouds", &["Off", "Ponlai (cached)"], usize::from(v.ponlai_clouds));
        rows.set_default(Some(Value::Index(usize::from(d.ponlai_clouds))));
        if v.ponlai_clouds {
            rows.note(if v.fast_sky != 0 {
                "Fastsky hides clouds. Choose a sky on the Sky page to see them."
            } else if v.sky_backend == 2 && !v.sky_fractal_override {
                "Ponlai clouds and cirrus are cached with the sky."
            } else {
                "Ponlai clouds overlay the selected sky. Lighting, fog and reflections follow the sky. Painted clouds in map textures remain visible."
            }, Tone::Dim);
        }
        if v.ponlai_clouds {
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
