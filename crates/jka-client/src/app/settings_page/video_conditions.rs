//! Setup > Video > Weather: Conditions (precipitation, and the clouds that can follow it) and
//! the cloud and haze tuning of what they show.
use super::video::{act, VideoId};
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::blue_water_environment::{effective_ponlai_weather, Settings as Sky, PONLAI_WEATHERS};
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


/// Automatic, Clear, then `PONLAI_WEATHERS`: Clear is clouds off, every other choice draws its clouds.
fn cloud_index(v: &VideoSettings) -> usize {
    if v.clouds_auto { 0 }
    else if v.ponlai_clouds { 2 + usize::from(v.blue_water_environment.ponlai_weather.min(6)) }
    else { 1 }
}

/// Storm brings its thunder.
fn pick_clouds(app: &mut App, value: Value) {
    let Value::Index(k) = value else { return };
    app.set_cv("r_clouds", match k { 0 => "auto", 1 => "0", _ => "2" });
    let picked = k.checked_sub(2).map(|w| w.min(PONLAI_WEATHERS.len() - 1) as u8);
    app.set_cv("r_thunderstorm", if picked == Some(5) { "1" } else { "0" });
    if let Some(weather) = picked { app.edit_sky_environment(|s| s.ponlai_weather = weather); }
}

impl App {
    pub(in crate::app) fn ponlai_sky_drawn(&self) -> bool {
        let v = &self.video;
        v.sky_backend == 2 && v.fast_sky == 0 && !v.sky_fractal_override
    }

    fn shown_condition(&self) -> u8 {
        effective_ponlai_weather(self.video.blue_water_environment.ponlai_weather, !self.video.ponlai_clouds)
    }

    /// The Precipitation choice: what the map or server sets, or the player's own.
    pub(super) fn precipitation_row(&self, rows: &mut Rows) {
        let authored = format!("Map / server ({})", self.world_effects.authored_weather_type().label());
        let labels: Vec<&str> = std::iter::once(authored.as_str()).chain(WeatherType::ALL.iter().map(|w| w.label())).collect();
        let selected = self.video.weather_type
            .and_then(|choice| WeatherType::ALL.iter().position(|w| *w == choice))
            .map_or(0, |index| index + 1);
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                let choice = k.checked_sub(1).and_then(|index| WeatherType::ALL.get(index).copied());
                if (k == 0 || choice.is_some()) && choice != app.video.weather_type {
                    app.environment_selected = u::ENV_ROW_RAIN;
                    app.set_weather_choice(choice);
                }
            }),
            "Precipitation",
            "Rain, snow, sand and other falling or blowing weather. Map / server shows what the map or server sets (named in brackets); any other choice overrides it.",
            "r_we", &labels, selected);
        rows.reset_by(&authored, reset_env(u::ENV_ROW_RAIN));
    }

    pub(super) fn cloud_row(&self, rows: &mut Rows) {
        let hidden = self.video.fast_sky != 0;
        let follows = PONLAI_WEATHERS[usize::from(self.effective_weather_type().automatic_clouds())];
        let automatic = format!("Automatic ({follows})");
        let labels: Vec<&str> = [automatic.as_str(), "Clear"].into_iter().chain(PONLAI_WEATHERS).collect();
        rows.dropdown(act(pick_clouds), "Clouds",
            "Sets the clouds, over any sky, with their light and haze for the Ponlai sky and for relighting. Automatic picks them from the precipitation on screen, including what the server sets. Clear has no clouds; Sparse has only thin, high wisps. Picking Storm turns Thunderstorm on.",
            "r_clouds", &labels, cloud_index(&self.video));
        rows.set_default(Some(Value::Index(cloud_index(&VideoSettings::default()))));
        rows.preset_key(R::Environment(u::ENV_ROW_CLOUDS));
        rows.disable_last(hidden);
        if hidden {
            rows.note("Fastsky hides the sky. Choose another sky on the Sky page.", Tone::Dim);
        } else if self.video.ponlai_clouds && !self.ponlai_sky_drawn() {
            rows.note("Clouds overlay the selected sky. Painted clouds in map textures remain visible.", Tone::Dim);
        }
    }

    pub(super) fn mist_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        if self.ponlai_sky_drawn() {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.ponlai_day_fog = on) }),
                "Sea mist", "A thin layer of mist lying on the sea, under a clear, sparse or fair sky.", "r_ponlaiDayFog", s.ponlai_day_fog);
            rows.set_default(Some(Value::Bool(e.ponlai_day_fog)));
        }
        if self.video.ocean {
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.rolling_fog = on) }),
                "Rolling fog", "Fog that rolls in from the ocean, over the shore and everyone on it, and trails off inland. Fog of the map itself turns it off.", "r_rollingFog", s.rolling_fog);
            rows.set_default(Some(Value::Bool(e.rolling_fog)));
        }
    }

    /// Cloud and haze shaping of the current sky.
    pub(super) fn condition_tuning_rows(&self, rows: &mut Rows) {
        if self.video.ponlai_clouds { self.ponlai_cloud_rows(rows); }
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
            "r_ponlaiCloudTop", depth, min_depth, max_depth, 10.0);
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
        if !(self.ponlai_sky_drawn() || self.video.sun_override) || !crate::blue_water_environment::PONLAI_DECKED.contains(&w) { return; }
        rows.section(&format!("{} haze", crate::blue_water_environment::PONLAI_WEATHERS[usize::from(self.shown_condition())]));
        if self.shown_condition() >= 3 {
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

}
