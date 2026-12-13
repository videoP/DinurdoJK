//! Setup > Video > Clouds: Blue Water cloud methods and tuning.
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
            rows.note(if v.sky_backend == 2 && v.fast_sky == 0 && !v.sky_fractal_override {
                "Ponlai: upstream clouds and cirrus, cached with the sky. Weather controls are below."
            } else { "Ponlai clouds with Vanilla/Blue Water sky are not implemented yet; no substitute clouds are drawn." }, Tone::Dim);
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
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_cloud_coverage(n) }),
            "Cloud coverage",
            "Fraction of sky filled with clouds. During Relight map, coverage also softens and weakens replacement sunlight and progressively removes the old baked direct sun. Static penumbrae require CSM.",
            "", v.cloud_coverage, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.cloud_coverage));
        rows.reset_by(&percent(d.cloud_coverage), reset_env(u::ENV_ROW_CLOUD_COVERAGE));
        rows.disable_last(!on);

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
        let e = Sky::default();
        rows.section("Ponlai weather");
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.ponlai_weather = k.min(3) as u8) }),
            "Weather", "Upstream weather preset: cloud cover, density, light and haze. Fair is the upstream default.",
            "r_ponlaiWeather", &["Clear", "Fair", "Cloudy", "Overcast"], usize::from(s.ponlai_weather.min(3)));
        rows.set_default(Some(Value::Index(usize::from(e.ponlai_weather))));
        rows.note("Wind follows the Weather page wind (speed and direction); each capture freezes it.", Tone::Faint);
        let custom = s.ponlai_cloud_cover >= 0.0;
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.ponlai_cloud_cover = if on { 0.5 } else { -1.0 }) }),
            "Cloud cover override", "Upstream 'cloud cover override': replaces the weather's coverage. Off follows the weather.",
            "", custom);
        rows.set_default(Some(Value::Bool(false)));
        if custom {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.ponlai_cloud_cover = n) }),
                "Cloud cover", "Fraction of the sky the clouds cover.", "r_ponlaiCloudCover", s.ponlai_cloud_cover, 0.0, 1.0, 0.01);
            rows.display_last(&percent(s.ponlai_cloud_cover));
        }
        // Upstream debug tunables (SkyLook.ts / HazeLook.ts), for the selected weather.
        let w = usize::from(s.ponlai_weather.min(3));
        let tune = &s.ponlai_tune;
        let base = crate::blue_water_environment::PonlaiTune::default();
        let name = ["Clear", "Fair", "Cloudy", "Overcast"][w];
        rows.section(&format!("Ponlai {} tuning", name.to_lowercase()));
        rows.note("Upstream's debug tunables for the selected weather (sky.clouds.*, sky.weather.*). Each change recaptures the sky.", Tone::Faint);
        macro_rules! tune {
            ($label:expr, $help:literal, $cvar:literal, $field:ident, $lo:expr, $hi:expr, $step:expr, $log:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value {
                        let w = usize::from(app.video.blue_water_environment.ponlai_weather.min(3));
                        app.edit_sky_environment(|s| s.ponlai_tune.$field[w] = n)
                    }),
                    $label, $help, $cvar, tune.$field[w], $lo, $hi, $step);
                rows.set_default(Some(Value::Number(base.$field[w])));
                if $log { rows.logarithmic_last(); }
            };
        }
        tune!("Cloud base (m)", "Height of the cloud shell's base (sky.clouds.base).", "r_ponlaiCloudBase", base, 300.0, 6000.0, 10.0, false);
        tune!("Cloud top (m)", "Height of the cloud shell's top (sky.clouds.top).", "r_ponlaiCloudTop", top, 1500.0, 10000.0, 10.0, false);
        tune!("Cloud type", "0 layered stratus to 1 heaped cumulus (sky.clouds.type).", "r_ponlaiCloudType", kind, 0.0, 1.0, 0.01, false);
        tune!("Type spread", "How much the cloud type varies across the sky (sky.clouds.spread).", "r_ponlaiCloudSpread", spread, 0.0, 1.0, 0.01, false);
        tune!("Far fade", "Fade of distant clouds toward the horizon (sky.clouds.farFade).", "r_ponlaiCloudFarFade", far_fade, 0.0, 1.0, 0.01, false);
        if crate::blue_water_environment::PONLAI_DECKED.contains(&w) {
            tune!("Shadow density", "Density of the clouds' shadow (sky.weather.shadowDensity).", "r_ponlaiShadowDensity", shadow_density, 0.02, 1.0, 0.01, true);
            tune!("Haze amount", "The weather's haze (sky.weather.haze).", "r_ponlaiHaze", haze, 0.0002, 0.02, 0.0001, true);
            tune!("Haze red scale", "Red extinction of the haze (sky.weather.sigmaRed).", "r_ponlaiHazeSigmaRed", sigma_red, 0.2, 5.0, 0.01, true);
            tune!("Haze blue scale", "Blue extinction of the haze (sky.weather.sigmaBlue).", "r_ponlaiHazeSigmaBlue", sigma_blue, 0.2, 5.0, 0.01, true);
            tune!("Aerosol scale", "Aerosol share of the haze (sky.weather.aerosolScale).", "r_ponlaiAerosolScale", aerosol_scale, 0.1, 30.0, 0.01, true);
            tune!("Aerosol height", "Aerosol scale height (sky.weather.aerosolHeight).", "r_ponlaiAerosolHeight", aerosol_height, 0.2, 10.0, 0.01, true);
            tune!("Haze top scale", "Top of the haze's ground layer (sky.weather.topScale).", "r_ponlaiHazeTopScale", top_scale, 0.1, 5.0, 0.01, true);
            tune!("Haze width scale", "Width of the haze's ground layer (sky.weather.widthScale).", "r_ponlaiHazeWidthScale", width_scale, 0.2, 5.0, 0.01, true);
        } else {
            rows.note("Upstream tunes shadow density and haze for Cloudy and Overcast only.", Tone::Faint);
        }
    }

    fn blue_cloud_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Blue Water clouds");
        rows.note("Heights are metres above the map's main sea plane. Native Blue Water reconstructs a 4×4 temporal pattern.", Tone::Faint);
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
            "Native cloud type", "Cloud genus of the main deck. Automatic weather picks it from the weather state.",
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
