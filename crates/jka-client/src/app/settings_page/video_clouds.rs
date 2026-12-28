//! Setup > Video > Clouds. Blue Water and Ponlai cloud controls.
use super::video::{act, env, VideoId};
use super::video_lighting::on_off;
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::blue_water_environment::Settings as Sky;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{CloudRenderResolution, VideoSettings};

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn shape_label(shape: f32) -> String {
    if shape <= 0.0 { "Stratus".to_owned() }
    else if shape >= 1.0 { "Cumulus".to_owned() }
    else { format!("{:.0}% cumulus", 100.0 * shape) }
}

fn reset_env(row: usize) -> VideoId {
    VideoId::Reset(R::Environment(row))
}

const RESOLUTIONS: [CloudRenderResolution; 4] = [
    CloudRenderResolution::Quarter, CloudRenderResolution::Half, CloudRenderResolution::ThreeQuarter, CloudRenderResolution::Full,
];
const RESOLUTION_LABELS: [&str; 4] = ["25%", "50%", "75%", "100%"];
const QUALITY: [&str; 5] = ["Low", "Medium", "High", "Ultra", "Match sky"];
const GENUS: [&str; 8] = ["Automatic weather", "Cumulus", "Stratus", "Cumulonimbus", "Stratocumulus", "Nimbostratus", "Altocumulus", "Altostratus"];
const HIGH_GENUS: [&str; 4] = ["Automatic", "Cirrus", "Cirrostratus", "Cirrocumulus"];

impl App {
    pub(super) fn clouds_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        let on = v.cloud_model() == 1;

        rows.section("Cloud renderer");
        rows.choice(act(|app, value| if let Value::Index(k) = value {
            app.set_cv("r_clouds", &["0", "1", "2"][k.min(2)]);
        }), "Cloud model", "Off, Blue Water, or native Ponlai cached clouds.", "r_clouds", & ["Off", "Blue Water", "Ponlai (cached)"], usize::from(v.cloud_model()));
        rows.set_default(Some(Value::Index(usize::from(d.cloud_model()))));
        if v.cloud_model() == 2 {
            rows.note(if v.fast_sky != 0 {
                "Fastsky hides clouds. Choose a sky on the Sky page to see them."
            } else if v.sky_backend == 2 && !v.sky_fractal_override {
                "Ponlai clouds and cirrus are cached with the sky. Haze controls are on the Sky page."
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
        if v.cloud_model() != 2 {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_cloud_coverage(n) }),
                "Cloud coverage",
                "Fraction of sky filled with clouds. During Relight map, coverage also softens and weakens replacement sunlight and progressively removes the old baked direct sun. Static penumbrae require CSM.",
                "", v.cloud_coverage, 0.0, 1.0, 0.01);
            rows.display_last(&percent(v.cloud_coverage));
            rows.reset_by(&percent(d.cloud_coverage), reset_env(u::ENV_ROW_CLOUD_COVERAGE));
            rows.disable_last(!on);
        }

        rows.section("Render cost");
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

        if on { self.blue_cloud_rows(rows); }
        if v.cloud_model() == 2 { self.ponlai_cloud_rows(rows); }
        ("Clouds".to_owned(), "Cloud renderer and shaping controls.".to_owned())
    }

    /// Upstream Ponlai GUI 'Sky & clouds' and 'Weather' controls; each change recaptures the cached sky.
    fn ponlai_cloud_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        rows.note("Clouds drift with Weather wind. Choose falling rain separately on the Weather page.", Tone::Faint);
        let w = usize::from(s.ponlai_weather.min(6));
        let tune = &s.ponlai_tune;
        let base = crate::blue_water_environment::PonlaiTune::default();
        let name = crate::blue_water_environment::PONLAI_WEATHERS[w];
        let coverage_default = crate::blue_water_environment::PONLAI_COVERAGE[w];
        rows.section("Ponlai clouds");
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                app.edit_sky_environment(|s| s.ponlai_weather = k.min(6) as u8)
            }), "Weather preset", "Native weather preset; each remembers its own coverage and cloud tuning.",
            "r_ponlaiWeather", &crate::blue_water_environment::PONLAI_WEATHERS, w);
        rows.set_default(Some(Value::Index(usize::from(Sky::default().ponlai_weather))));
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_sky_environment(|s| s.ponlai_cloud_cover[usize::from(s.ponlai_weather.min(6))] = n)
            }), "Cloud coverage", "Native coverage for this weather preset. Reset restores its original coverage. Changes recapture the sky.",
            "r_ponlaiCloudCover", s.ponlai_cloud_cover[w], 0.0, 1.0, 0.01);
        rows.display_last(&percent(s.ponlai_cloud_cover[w]));
        rows.reset_by(&percent(coverage_default), act(|app, _| app.edit_sky_environment(|s| {
            let w = usize::from(s.ponlai_weather.min(6));
            s.ponlai_cloud_cover[w] = crate::blue_water_environment::PONLAI_COVERAGE[w];
        })));
        rows.section(&format!("Ponlai {} tuning", name.to_lowercase()));
        macro_rules! tune {
            ($label:expr, $help:literal, $cvar:literal, $field:ident, $lo:expr, $hi:expr, $step:expr, $log:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value {
                        let w = usize::from(app.video.blue_water_environment.ponlai_weather.min(6));
                        app.edit_sky_environment(|s| s.ponlai_tune.$field[w] = n)
                    }),
                    $label, $help, $cvar, tune.$field[w], $lo, $hi, $step);
                rows.set_default(Some(Value::Number(base.$field[w])));
                if $log { rows.logarithmic_last(); }
            };
        }
        if s.ponlai_cloud_cover[w] == 0.0 {
            rows.note("Raise coverage to see the main clouds. Cirrus has its own amount.", Tone::Faint);
        }
        tune!("Cloud density", "How much light the clouds block. Higher values make the clouds more opaque and deepen their shadows.", "r_ponlaiCloudDensity", density, 0.05, 4.0, 0.01, false);
        tune!("Cirrus amount", "Thin, high wisps above the main clouds. Visible even with zero cloud coverage.", "r_ponlaiCirrus", cirrus, 0.0, 1.0, 0.01, false);
        rows.display_last(&percent(tune.cirrus[w]));
        rows.reset_by(&percent(base.cirrus[w]), act(|app, _| app.edit_sky_environment(|s| {
            let w = usize::from(s.ponlai_weather.min(6));
            s.ponlai_tune.cirrus[w] = crate::blue_water_environment::PonlaiTune::default().cirrus[w];
        })));
        tune!("Cloud base (m)", "Bottom of the layer. Changing the base keeps the top fixed where possible.", "r_ponlaiCloudBase", base, 300.0, 6000.0, 10.0, false);
        // Keep the archived top as the source of truth, including old console values.
        let bottom = tune.base[w].clamp(300.0, 6000.0);
        let min_depth = (1500.0 - bottom).max(100.0);
        let max_depth = 10000.0 - bottom;
        let depth = (tune.top[w] - bottom).clamp(min_depth, max_depth);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
            app.edit_sky_environment(|s| {
                let w = usize::from(s.ponlai_weather.min(6));
                s.ponlai_tune.top[w] = (s.ponlai_tune.base[w] + n).clamp(1500.0, 10000.0);
            });
        }), "Cloud thickness (m)", "Vertical space available for clouds. Changes Cloud top while keeping the base fixed.",
            "", depth, min_depth, max_depth, 10.0);
        rows.set_default(Some(Value::Number((base.top[w] - base.base[w]).clamp(min_depth, max_depth))));
        rows.slider(act(|app, value| if let Value::Number(n) = value {
            app.edit_sky_environment(|s| {
                let w = usize::from(s.ponlai_weather.min(6));
                s.ponlai_tune.top[w] = n;
            });
        }), "Cloud top (m)", "Top of the cloud layer. Adjusting this also changes thickness.",
            "r_ponlaiCloudTop", bottom + depth, bottom + min_depth, 10000.0, 10.0);
        rows.set_default(Some(Value::Number(base.top[w].max(bottom + min_depth))));
        tune!("Cloud shape", "Continuous blend from flat Stratus to heaped Cumulus. Reset restores this weather's shape. Type spread adds local variation.", "r_ponlaiCloudType", kind, 0.0, 1.0, 0.01, false);
        rows.display_last(&shape_label(tune.kind[w]));
        rows.reset_by(&shape_label(base.kind[w]), act(|app, _| app.edit_sky_environment(|s| {
            let w = usize::from(s.ponlai_weather.min(6));
            s.ponlai_tune.kind[w] = crate::blue_water_environment::PonlaiTune::default().kind[w];
        })));
        tune!("Type spread", "How much the cloud type varies across the sky (sky.clouds.spread).", "r_ponlaiCloudSpread", spread, 0.0, 1.0, 0.01, false);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_sky_environment(|s| {
                    let w = usize::from(s.ponlai_weather.min(6));
                    let mut km = s.ponlai_tune.draw_distance_km(); km[w] = n;
                    s.ponlai_tune.set_draw_distance_km(km);
                });
            }), "Cloud draw distance (km)", "Maximum detailed cloud march distance. Distant clouds become less opaque before the smooth cutoff.",
            "r_ponlaiCloudDrawDistance", tune.draw_distance_km()[w], 45.0, 200.0, 1.0);
        rows.set_default(Some(Value::Number(base.draw_distance_km()[w])));
        tune!("Horizon cloud coloring", "Strength of additive distant cloud coloration. Preserves the underlying sun/moon glow; 0 disables it.", "r_ponlaiHorizonCloud", horizon_cloud, 0.0, 1.0, 0.01, false);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_sky_environment(|s| s.ponlai_motion_cycles = n.round().clamp(1.0, 12.0) as u8);
            }), "Drift refresh passes", "Samples per pixel when drifting clouds are captured again in the background. GPU cost is proportional; fewer passes give more grain. 12 matches a still sky.",
            "r_ponlaiCloudRefreshPasses", f32::from(s.ponlai_motion_cycles), 1.0, 12.0, 1.0);
        rows.set_default(Some(Value::Number(f32::from(Sky::default().ponlai_motion_cycles))));
        if w >= 2 {
            tune!("Shadow density", "Density of the clouds' shadow (sky.weather.shadowDensity).", "r_ponlaiShadowDensity", shadow_density, 0.02, 1.0, 0.01, true);
        }
    }

    fn blue_cloud_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Blue Water clouds");
        rows.note("Heights are metres above the map's main sea plane.", Tone::Faint);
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
        rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.genus = k.min(GENUS.len() - 1) as u8) }),
            "Native cloud type", "Cloud genus of the main deck. Automatic uses Cumulus in fair weather and starts blending toward a deck above 66% cover.",
            "", &GENUS, usize::from(s.genus).min(GENUS.len() - 1));
        rows.set_default(Some(Value::Index(usize::from(e.genus))));
        macro_rules! cloud {
            ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.$field = n) }),
                    $label, $help, "", s.$field, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(e.$field)));
            };
        }
        cloud!("Cloud base (m)", "Height of the deck's base. Metres above the main sea plane.", altitude, -1000.0, 15000.0, 10.0);
        cloud!("Cloud thickness (m)", "Vertical extent of the deck. In metres.", thickness, 50.0, 12000.0, 10.0);
        cloud!("Horizon coverage", "Cloud cover toward the horizon.", horizon, 0.0, 1.0, 0.01);
        cloud!("Cloud ambient light", "Ambient light inside the clouds.", ambient, 0.0, 3.0, 0.01);
        cloud!("Cloud base shadow", "Darkening of the deck's underside.", base_shadow, 0.0, 1.0, 0.01);
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.high_genus = k.min(3) as u8) }),
            "High clouds", "Genus of the high cloud layer. Automatic picks it from the weather state.",
            "", &HIGH_GENUS, usize::from(s.high_genus.min(3)));
        rows.set_default(Some(Value::Index(usize::from(e.high_genus.min(3)))));
        cloud!("High cloud amount", "Cover of the high cloud layer.", high_amount, 0.0, 1.0, 0.01);
        cloud!("High cloud altitude (m)", "Height of the high cloud layer. In metres.", high_altitude, 2000.0, 20000.0, 10.0);
    }

}
