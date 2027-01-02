//! Setup > Video > Environment quality: how sky, water and weather are rendered and what they cost.
//! Their look is set on the Sky, Weather and Water pages. The water blocks are in `video_water_quality.rs`.
use super::video::{act, env, VideoId};
use super::video_lighting::on_off;
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::blue_water_environment::Settings as Sky;
use crate::tornado::TornadoQuality;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{FogMode, FootprintMode, PuddleQuality, VideoSettings};

fn reset_env(row: usize) -> VideoId {
    VideoId::Reset(R::Environment(row))
}

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn tornado_label(quality: TornadoQuality) -> String {
    match quality.bake_hz() {
        Some(hz) => format!("{hz} Hz"),
        None if quality == TornadoQuality::OFF => "Off".to_owned(),
        None => "Realtime".to_owned(),
    }
}

// r_drawfog 0 stays for the console and the Shitter preset; the menu does not offer it.
const FOGS: [FogMode; 3] = [FogMode::LegacyDrawFog1, FogMode::LegacyDrawFog2, FogMode::Volumetric];
const FOG_LABELS: [&str; 3] = ["Legacy 1", "Legacy 2", "Volumetric"];
const PUDDLES: [PuddleQuality; 2] = [PuddleQuality::Standard, PuddleQuality::High];

const FOOTPRINTS: [FootprintMode; 5] = [
    FootprintMode::Off, FootprintMode::TwoD, FootprintMode::ThreeD, FootprintMode::Ninja, FootprintMode::NinjaComposite,
];
const FOOTPRINT_LABELS: [&str; 5] = ["Off", "2D stamp", "3D + 2D stamp", "Ninja", "Ninja composite"];

impl App {
    pub(super) fn environment_quality_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();

        // Studio has no Weather page, so its clouds and mist stay here; its Weather track owns precipitation.
        if self.studio_graphics_native() {
            rows.section("Conditions");
            self.cloud_row(rows);
            self.mist_rows(rows);
        }
        if v.ponlai_clouds {
            rows.section("Clouds");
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
        self.water_quality_rows(rows);
        self.reflection_quality_rows(rows);
        self.underwater_quality_rows(rows);
        self.sea_life_quality_rows(rows);
        self.lava_quality_rows(rows);
        self.snow_quality_rows(rows);
        rows.section("Wind");
        rows.cvar_switch("Foliage wind",
            "Plants sway in the weather wind. Tree leaves, plants and grass cards; applies immediately. Procedural Godot grass keeps its own wind animation.",
            "r_foliageWind", v.foliage_wind);
        rows.preset_key(R::FoliageWind);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_wind_visuals(n) }),
            "Wind visuals",
            "What the wind carries: blades torn off Fluid Ninja and Hybrid grass, and sand, dirt, gravel and leaves off ground the map marks as such. Stronger wind lifts more. 0% turns it all off. Rain and snow keep loose ground down. Wind speed and direction are on the Weather page.",
            "r_windVisuals", v.wind_visuals, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.wind_visuals));
        rows.reset_by(&percent(d.wind_visuals), reset_env(u::ENV_ROW_WIND_VISUALS));
        rows.section("Precipitation");
        let current = PUDDLES.iter().position(|p| *p == v.puddle_quality).unwrap_or(1);
        rows.choice(env(u::ENV_ROW_PUDDLE_WATER, current), "Puddle water",
            "How puddles and wet ground are shaded. High uses the ocean's water response (Fresnel, sun and light glints) and streaked reflections of neon and lit surfaces; the cost is only on wet pixels.",
            "r_puddleQuality", &["Standard", "High"], current);
        rows.reset_by(["Standard", "High"][PUDDLES.iter().position(|p| *p == d.puddle_quality).unwrap_or(1)],
            reset_env(u::ENV_ROW_PUDDLE_WATER));
        self.flake_strategy_rows(rows);
        rows.cvar_slider("Tornado Quality",
            "How often the tornado's cloud and lighting are baked. The funnel keeps moving between updates. Realtime raymarches the full storm every frame. Off keeps server wind and sound.",
            "r_tornadoQuality", v.tornado_quality.value(), 0.0, 1.0, 0.2);
        rows.display_last(&tornado_label(v.tornado_quality));
        rows.reset_by(&tornado_label(d.tornado_quality), act(|app, _| app.set_baked_field(|v| v.tornado_quality = Default::default())));

        if self.studio_graphics_native() { self.condition_tuning_rows(rows); }
        ("Environment quality".to_owned(), "Rendering methods and their cost: sky, fog, water, reflections, lava, snow, wind and weather.".to_owned())
    }

    /// How snow on the ground is made. Its colour and light are on the Weather page.
    fn snow_quality_rows(&self, rows: &mut Rows) {
        let v = &self.video;
        let d = VideoSettings::default();
        let deep = crate::scene::deep_snow::enabled();
        rows.section("Snow");
        rows.cvar_switch("Snow depth",
            "Snow stands over the ground and bodies leave tracks in it, on maps whose shaders give it a depth. Movement keeps the map's own ground. Needs a map reload.",
            "r_deepSnow", deep);
        rows.pending_key("cvar:r_deepsnow");
        rows.cvar_choice("Deep snow surface",
            "What snow with real depth looks like: the map's own texture, or Fluid Ninja's color and drifts with the wobble-fx crust.",
            "r_deepSnowMaterial", &[("0", "Map texture"), ("1", "Baked")],
            &v.deep_snow_material.to_string());
        rows.reset_by("Baked", act(|app, _| app.set_baked_field(|v| v.deep_snow_material = 1)));
        rows.disable_last(!deep);
        let most = crate::scene::deep_snow::Strength::MAX;
        rows.cvar_slider("Snow drifts", "Drifts the wind shaped in snow with real depth. Needs a map reload.",
            "r_deepSnowDrifts", crate::scene::deep_snow::DRIFTS.get(), 0.0, most, 0.1);
        rows.pending_key("cvar:r_deepsnowdrifts");
        rows.disable_last(!deep);
        rows.cvar_slider("Snow glow", "Snow is brighter toward the sun, and blue in deep tracks. For snow with real depth and the ground while it snows.",
            "r_snowGlow", crate::scene::deep_snow::GLOW.get(), 0.0, most, 0.1);
        rows.disable_last(!deep && v.snow_ground == 0);
        rows.cvar_slider("Snow glints", "Crystals that flash in the sun, on snow with real depth and the ground while it snows.",
            "r_snowGlints", crate::scene::deep_snow::GLINTS.get(), 0.0, most, 0.1);
        rows.disable_last(!deep && v.snow_ground == 0);
        rows.cvar_choice("Snow ground",
            "What ground open to the sky turns into while it snows; it fades softly into the map texture under cover. Needs the Ninja build.",
            "r_snowGround", &[("0", "Off"), ("1", "Fluid Ninja"), ("2", "Wobble")], &v.snow_ground.to_string());
        rows.reset_by(["Off", "Fluid Ninja", "Wobble"][usize::from(d.snow_ground.min(2))], act(|app, _| app.set_baked_field(|v| v.snow_ground = VideoSettings::default().snow_ground)));
        self.footprint_row(rows, &d);
    }

    fn footprint_row(&self, rows: &mut Rows, d: &VideoSettings) {
        let current = FOOTPRINTS.iter().position(|m| *m == self.video.footprints).unwrap_or(2);
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                app.set_environment_quality_segment(u::ENV_ROW_FOOTPRINTS, k);
            }),
            "Footprints",
            "Tracks left in snow and sand. The 2D stamp is a decal; 3D also displaces local snow so prints have real depth.",
            "r_footprints", &FOOTPRINT_LABELS, current);
        rows.reset_by(FOOTPRINT_LABELS[FOOTPRINTS.iter().position(|m| *m == d.footprints).unwrap_or(2)],
            reset_env(u::ENV_ROW_FOOTPRINTS));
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
