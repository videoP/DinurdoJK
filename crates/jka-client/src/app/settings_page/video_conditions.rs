//! Setup > Video > Weather: Conditions (the Ponlai sky's weather, the one place it is picked) and
//! the cloud and haze tuning of what it shows.
use super::video::{act, VideoId};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::blue_water_environment::{effective_ponlai_weather, Settings as Sky, PONLAI_CLOUDY, PONLAI_WEATHERS};
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::VideoSettings;
use crate::world_effects::WeatherType;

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

const GENUS: [&str; 8] = ["Automatic weather", "Cumulus", "Stratus", "Cumulonimbus", "Stratocumulus", "Nimbostratus", "Altocumulus", "Altostratus"];
const HIGH_GENUS: [&str; 4] = ["Automatic", "Cirrus", "Cirrostratus", "Cirrocumulus"];

/// The cloudy conditions need the clouds that draw them; Storm brings its thunder.
fn pick_condition(app: &mut App, value: Value) {
    let Value::Index(k) = value else { return };
    let k = k.min(6) as u8;
    if PONLAI_CLOUDY.contains(&k) && app.video.cloud_model() != 2 {
        app.set_cv("r_clouds", "2");
    }
    app.set_cv("r_thunderstorm", if k == 5 { "1" } else { "0" });
    app.edit_sky_environment(|s| s.ponlai_weather = k);
}

impl App {
    pub(in crate::app) fn ponlai_sky_drawn(&self) -> bool {
        let v = &self.video;
        v.sky_backend == 2 && v.fast_sky == 0 && !v.sky_fractal_override
    }

    /// Conditions drive the Ponlai sky and Ponlai clouds; nothing else reads them.
    fn conditions_apply(&self) -> bool {
        self.ponlai_sky_drawn() || (self.video.fast_sky == 0 && self.video.cloud_model() == 2)
    }

    fn shown_condition(&self) -> u8 {
        effective_ponlai_weather(self.video.blue_water_environment.ponlai_weather, self.video.cloud_model() == 0)
    }

    /// The rain the conditions bring while the Weather type is Match conditions.
    pub(in crate::app) fn condition_weather(&self) -> Option<WeatherType> {
        if !self.conditions_apply() { return None; }
        match self.shown_condition() {
            4 => Some(WeatherType::Rain),
            5 => Some(WeatherType::HeavyRain),
            _ => None,
        }
    }

    pub(super) fn condition_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        let apply = self.conditions_apply();
        rows.section("Conditions");
        rows.dropdown(act(pick_condition), "Conditions",
            "Sets the sky, its light and haze. Cloudy to Storm switch clouds to Ponlai, which draws them. Rain and Storm bring rain while Weather type is Match conditions, and Storm turns Thunderstorm on.",
            "r_ponlaiWeather", &PONLAI_WEATHERS, usize::from(s.ponlai_weather.min(6)));
        rows.set_default(Some(Value::Index(usize::from(e.ponlai_weather))));
        rows.disable_last(!apply);
        if !apply {
            rows.note(if self.video.fast_sky != 0 {
                "Fastsky hides the sky. Choose another sky on the Sky page."
            } else {
                "Needs the Ponlai sky (Sky page) or Ponlai clouds (Environment quality page)."
            }, Tone::Dim);
        } else if self.shown_condition() != s.ponlai_weather.min(6) {
            rows.note("Clouds are off, so the sky and light show Clear.", Tone::Dim);
        }
        if self.ponlai_sky_drawn() {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.ponlai_day_fog = on) }),
                "Day fog", "Ponlai's day fog layer under a clear or fair sky (upstream 'day fog'). Recaptures the sky.", "r_ponlaiDayFog", s.ponlai_day_fog);
            rows.set_default(Some(Value::Bool(e.ponlai_day_fog)));
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.ponlai_sea_fog = on) }),
                "Sea fog", "Ponlai's deep sea fog, whatever the sky (upstream 'sea fog'). Recaptures the sky.", "r_ponlaiSeaFog", s.ponlai_sea_fog);
            rows.set_default(Some(Value::Bool(e.ponlai_sea_fog)));
        }
    }

    /// Cloud and haze shaping of the current sky.
    pub(super) fn condition_tuning_rows(&self, rows: &mut Rows) {
        match self.video.cloud_model() {
            1 => self.blue_cloud_rows(rows),
            2 => self.ponlai_cloud_rows(rows),
            _ => {}
        }
        self.haze_rows(rows);
    }

    /// Upstream Ponlai GUI 'Sky & clouds' and 'Weather' controls; each change recaptures the cached sky.
    fn ponlai_cloud_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let w = usize::from(s.ponlai_weather.min(6));
        let tune = &s.ponlai_tune;
        let base = crate::blue_water_environment::PonlaiTune::default();
        let name = crate::blue_water_environment::PONLAI_WEATHERS[w];
        let coverage_default = crate::blue_water_environment::PONLAI_COVERAGE[w];
        rows.section(&format!("{name} clouds"));
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_sky_environment(|s| s.ponlai_cloud_cover[usize::from(s.ponlai_weather.min(6))] = n)
            }), "Cloud coverage", "Native coverage for this weather preset. Reset restores its original coverage. Changes recapture the sky.",
            "r_ponlaiCloudCover", s.ponlai_cloud_cover[w], 0.0, 1.0, 0.01);
        rows.display_last(&percent(s.ponlai_cloud_cover[w]));
        rows.reset_by(&percent(coverage_default), act(|app, _| app.edit_sky_environment(|s| {
            let w = usize::from(s.ponlai_weather.min(6));
            s.ponlai_cloud_cover[w] = crate::blue_water_environment::PONLAI_COVERAGE[w];
        })));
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
        if w >= 2 {
            tune!("Shadow density", "Density of the clouds' shadow (sky.weather.shadowDensity).", "r_ponlaiShadowDensity", shadow_density, 0.02, 1.0, 0.01, true);
        }
    }

    /// The haze of the decked skies (sky.weather.*), on the Ponlai sky.
    fn haze_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let w = usize::from(self.shown_condition().min(3));
        let tune = &s.ponlai_tune;
        let base = crate::blue_water_environment::PonlaiTune::default();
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
        if !self.ponlai_sky_drawn() || !crate::blue_water_environment::PONLAI_DECKED.contains(&w) { return; }
        rows.section(&format!("{} haze", crate::blue_water_environment::PONLAI_WEATHERS[usize::from(self.shown_condition())]));
        if s.ponlai_weather >= 3 {
            rows.note("Overcast, Rain, Storm and Fog share these haze settings.", Tone::Faint);
        }
        tune!("Haze amount", "The weather's haze (sky.weather.haze).", "r_ponlaiHaze", haze, 0.0002, 0.02, 0.0001, true);
        tune!("Haze red scale", "Red extinction of the haze (sky.weather.sigmaRed).", "r_ponlaiHazeSigmaRed", sigma_red, 0.2, 5.0, 0.01, true);
        tune!("Haze blue scale", "Blue extinction of the haze (sky.weather.sigmaBlue).", "r_ponlaiHazeSigmaBlue", sigma_blue, 0.2, 5.0, 0.01, true);
        tune!("Aerosol scale", "Aerosol share of the haze (sky.weather.aerosolScale).", "r_ponlaiAerosolScale", aerosol_scale, 0.1, 30.0, 0.01, true);
        tune!("Aerosol height", "Aerosol scale height (sky.weather.aerosolHeight).", "r_ponlaiAerosolHeight", aerosol_height, 0.2, 10.0, 0.01, true);
        tune!("Haze top scale", "Top of the haze's ground layer (sky.weather.topScale).", "r_ponlaiHazeTopScale", top_scale, 0.1, 5.0, 0.01, true);
        tune!("Haze width scale", "Width of the haze's ground layer (sky.weather.widthScale).", "r_ponlaiHazeWidthScale", width_scale, 0.2, 5.0, 0.01, true);
    }

    fn blue_cloud_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Blue Water clouds");
        rows.note("Heights are metres above the map's main sea plane.", Tone::Faint);
        let v = &self.video;
        let d = VideoSettings::default();
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_cloud_coverage(n) }),
            "Cloud coverage",
            "Fraction of sky filled with clouds. During Relight map, coverage also softens and weakens replacement sunlight and progressively removes the old baked direct sun. Static penumbrae require CSM.",
            "", v.cloud_coverage, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.cloud_coverage));
        rows.reset_by(&percent(d.cloud_coverage), reset_env(u::ENV_ROW_CLOUD_COVERAGE));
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
