//! Setup > Video > Sky, natively: environment rendering mode, sky mode,
//! time of day, sun, moon and atmosphere (egui `egui_sun`,
//! `egui_native_moon`, `egui_native_atmosphere`).
use super::video::act;
use super::video::act_n;
use super::{Rows, Value};
use crate::app::egui_menu::VideoSection;
use crate::app::App;
use crate::blue_water_environment::Settings as Sky;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::VideoSettings;

const SUN_YAW: u32 = VideoSettings::SUN_LOCK_YAW as u32;
const SUN_PITCH: u32 = VideoSettings::SUN_LOCK_PITCH as u32;
const SUN_INTENSITY: u32 = VideoSettings::SUN_LOCK_INTENSITY as u32;

fn clock(time: f32) -> String {
    let minutes = ((time.rem_euclid(24.0) * 60.0).round() as u32) % (24 * 60);
    let hours = minutes / 60;
    let hh = hours % 12;
    format!("{}:{:02} {}", if hh == 0 { 12 } else { hh }, minutes % 60, if hours < 12 { "AM" } else { "PM" })
}

/// The moon-position padlock: locked, the moon rides its arc from the sun
/// angle and phase; unlocking starts from that automatic position.
fn moon_position_lock(app: &mut App, value: Value) {
    let Value::Bool(on) = value else { return };
    let (elevation, azimuth) = app.automatic_moon();
    app.edit_sky_environment(|s| {
        if !on && !s.moon_custom {
            s.moon_elevation = elevation;
            s.moon_azimuth = azimuth;
        }
        s.moon_custom = !on;
    });
}

impl App {
    /// Edit the Blue Water environment (sky, clouds, weather) as the egui
    /// page does: sanitize, sync and save.
    pub(super) fn edit_sky_environment(&mut self, edit: impl FnOnce(&mut Sky)) {
        let mut s = self.video.blue_water_environment;
        edit(&mut s);
        self.video.blue_water_environment = s.sanitize();
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

    /// The automatic moon position for the active sun and phase.
    fn automatic_moon(&self) -> (f32, f32) {
        let d = VideoSettings::default();
        let (sun_yaw, sun_pitch) = if self.video.sun_override || self.video.sky_sun_custom {
            (self.video.sun_yaw, self.video.sun_pitch)
        } else {
            self.map_sun_editor_values().map(|(yaw, pitch, _, _)| (yaw, pitch)).unwrap_or((d.sun_yaw, d.sun_pitch))
        };
        let mut celestial = ::blue_water_sky::state::CelestialModel::default();
        celestial.set(f64::from(sun_pitch), f64::from((sun_yaw + 90.0).rem_euclid(360.0)),
            f64::from(self.video.blue_water_environment.moon_phase));
        let (elevation, azimuth) = ::blue_water_sky::state::angles_of(celestial.moon);
        (elevation as f32, azimuth.rem_euclid(360.0) as f32)
    }

    pub(super) fn sky_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        let changed = self.sun_page_changes();
        rows.action(act(|app, _| app.reset_sun_page()), "Sky settings",
            "Saved normally unless a relighting profile is active. Use Looks & profiles to save named looks or choose a map default. Reset all returns this whole page to its shipped values.",
            "Reset all sky settings", false, changed != 0);
        rows.note(&if changed == 0 { "All at defaults".to_owned() } else { format!("{changed} changed from default") },
            if changed == 0 { Tone::Faint } else { Tone::Warning });

        rows.buttons("World illumination is configured separately.", &[
            (act(|app, _| app.video_section = VideoSection::Lighting).into(), "Open lighting", false),
        ]);

        rows.section("Sky");
        let sky_mode = if v.fast_sky != 0 { 0 } else if v.sky_fractal_override { 3 } else if v.sky_backend == 1 { 2 } else if v.sky_backend == 2 { 4 } else { 1 };
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.set_cv("r_fastsky", if k == 0 { "1" } else { "0" });
                app.video.sky_backend = match k { 2 => 1, 4 => 2, _ => 0 };
                app.video.sky_fractal_override = k == 3;
                app.reapply_relighting_sun_for_sky();
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
            }),
            "Sky mode",
            "Which sky is drawn behind the map. Fastsky is the flat r_fastsky colour. Vanilla draws authored BSP sky stages. Realistic draws the cached atmosphere; Space replaces BSP sky faces with the fractal renderer. Clouds are chosen separately; relighting and shadows are preserved when the sky mode changes.",
            "r_fastsky", &["Fastsky", "Vanilla", "Blue Water", "Space", "Ponlai (cached)"], sky_mode);
        if v.sky_backend == 2 && v.fast_sky == 0 {
            rows.note("Ponlai cached sky supports SDR and HDR. Choose clouds on the Clouds page and weather under Atmosphere below. SDR caches the original global grade; view-dependent local tone and full-frame effects are not included.", Tone::Dim);
        }
        rows.section("Time of day");
        let matching = v.relight_match_system_time;
        let time = if matching {
            use chrono::Timelike;
            let now = chrono::Local::now();
            crate::app::settings::graphics::system_clock_relighting_hour(now.hour(), now.minute())
        } else {
            v.relight_time
        };
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_relighting_time((n * 60.0).round() / 60.0);
            }),
            "Time",
            "Artistic 24-hour cycle, 3 AM to the next 3 AM. Sunrise 6 AM, noon 12 PM, sunset 6 PM; sun and moon positions update together, while lunar phase and original map lighting stay independently adjustable.",
            "", time, 3.0, 27.0, 1.0 / 60.0);
        rows.set_default(Some(Value::Number(15.0)));
        rows.display_last(&clock(time));
        rows.disable_last(matching);
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.set_relighting_match_system_time(on) }),
            "Match system time",
            "Use the PC's local clock. Realtime follows it; Baked captures it at map load.",
            "", matching);
        if matching && v.environment_mode == 0 {
            rows.note(if self.relight_clock_effective.is_some() {
                "Baked: lighting uses the time captured at map load; the slider shows the current PC clock."
            } else {
                "Baked: the system clock applies at the next map load; the slider shows the current PC clock."
            }, Tone::Dim);
        }
        if v.sky_backend == 0 || v.fast_sky != 0 {
            rows.note("Blue Water Sky gives the clock a matching sunrise, sunset and night sky.", Tone::Dim);
        }

        self.sun_rows(rows, &d);
        let ponlai = v.sky_backend == 2 && v.fast_sky == 0 && !v.sky_fractal_override;
        if v.sun_override || v.sky_backend == 1 || ponlai {
            self.moon_rows(rows);
        }
        if ponlai {
            self.ponlai_atmosphere_rows(rows);
        } else if v.sky_backend != 2 && (v.sun_override || v.sky_backend == 1) {
            self.atmosphere_rows(rows);
        }
        ("Sky".to_owned(), "Sky renderer, sun and moon position, and atmosphere. Map illumination is controlled in Lighting.".to_owned())
    }

    fn sun_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        rows.section("Sun");
        if !v.sky_sun_custom && !v.sun_override {
            rows.note("Showing the map's authored sun. Adjust time or a slider for a custom visual sun without relighting the world.", Tone::Dim);
        }
        rows.buttons("The map's own sun, or jump to related pages.", &[
            (act(|app, _| {
                let d = VideoSettings::default();
                let (yaw, pitch, intensity, color) = app.map_sun_editor_values()
                    .unwrap_or((d.sun_yaw, d.sun_pitch, d.sun_intensity, d.sun_color));
                app.video.sun_yaw = yaw;
                app.video.sun_pitch = pitch;
                app.video.sun_intensity = intensity;
                app.video.sun_color = color;
                app.video.sun_time_locks = 7;
                app.video.sky_sun_custom = false;
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
            }).into(), "Restore map sun", false),
            (act(|app, _| app.video_section = VideoSection::EnvironmentLooks).into(), "Save / load look", false),
        ]);
        let (auto_yaw, auto_pitch, auto_intensity) =
            self.automatic_relighting_sun(self.relight_clock_effective.unwrap_or(v.relight_time));
        let locks = u32::from(v.sun_time_locks);
        let auto = |bit: u32| if locks & bit != 0 { " (Auto)" } else { "" };

        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.environment_selected = u::ENV_ROW_SUN_YAW;
                app.set_sun_yaw(n);
            }),
            "Yaw / azimuth", "Sun compass direction. q3map sun azimuth: 0° east, 90° north. Locked, yaw follows the time of day; unlock for a persistent absolute override, independent of world relighting.",
            "", v.sun_yaw, 0.0, 360.0, 0.1);
        rows.display_last(&format!("{:.1}°{}", v.sun_yaw, auto(SUN_YAW)));
        if locks & SUN_YAW == 0 {
            rows.append_help(&format!("Automatic now: {auto_yaw:.0}°."));
        }
        rows.lock_last(act_n(|app, bit, value| if let Value::Bool(on) = value { app.set_sun_time_lock(bit as u8, on) }, SUN_YAW),
            locks & SUN_YAW != 0);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.environment_selected = u::ENV_ROW_SUN_PITCH;
                app.set_sun_pitch(n);
            }),
            "Pitch / elevation", "Sun height, -90° to +90°. Negative values are below the horizon. Locked, pitch follows the time of day; unlock for a persistent absolute override.",
            "", v.sun_pitch, -90.0, 90.0, 0.1);
        rows.display_last(&format!("{:.1}°{}", v.sun_pitch, auto(SUN_PITCH)));
        if locks & SUN_PITCH == 0 {
            rows.append_help(&format!("Automatic now: {auto_pitch:.0}°."));
        }
        rows.lock_last(act_n(|app, bit, value| if let Value::Bool(on) = value { app.set_sun_time_lock(bit as u8, on) }, SUN_PITCH),
            locks & SUN_PITCH != 0);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.environment_selected = u::ENV_ROW_SUN_INTENSITY;
                app.set_sun_intensity(n);
            }),
            "Intensity", "Sun strength. Locked follows daylight, fading to zero after sunset; unlocked holds a fixed value.",
            "", v.sun_intensity, 0.0, u::SUN_INTENSITY_MAX, 1.0);
        rows.display_last(&format!("{:.0}{}", v.sun_intensity, auto(SUN_INTENSITY)));
        if locks & SUN_INTENSITY == 0 {
            rows.append_help(&format!("Automatic now: {auto_intensity:.0}."));
        }
        rows.lock_last(act_n(|app, bit, value| if let Value::Bool(on) = value { app.set_sun_time_lock(bit as u8, on) }, SUN_INTENSITY),
            locks & SUN_INTENSITY != 0);
        rows.color(act(|app, value| if let Value::Color(color) = value {
                app.environment_selected = u::ENV_ROW_SUN_COLOR;
                app.set_sun_color(color);
            }),
            "Sun color", "Sun chromaticity, normalized like q3map_sun. Affects the visual sun even without relighting.",
            "", v.sun_color, &[]);
        rows.reset_by(&crate::ui::color_picker::hex(d.sun_color),
            super::video::VideoId::Reset(crate::app::egui_theme::Reset::Environment(u::ENV_ROW_SUN_COLOR)));
    }

    fn moon_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Moon");
        rows.note("Relighting uses this moon with every sky mode; Blue Water and Ponlai also draw it. Sky-lightmap diagnostics are under Lighting (developer settings).", Tone::Faint);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.moon_phase = n) }),
            "Moon phase", "0 and 1 are new moon; 0.5 is full. The automatic moon light follows phase, independently of its position lock.",
            "", s.moon_phase, 0.0, 1.0, 0.01);
        rows.set_default(Some(Value::Number(e.moon_phase)));
        let locked = !s.moon_intensity_custom;
        let shown = if locked { s.phase_moon_intensity() } else { s.moon_intensity };
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.moon_intensity = n) }),
            "Moon intensity",
            "Moonlight for direct and atmospheric illumination. Locked, it follows the lunar phase (0 new, 0.8 full); unlock to author 0 to 16 independently. The world needs Relight map; water also follows it. Separate from moon disc brightness.",
            "", shown, 0.0, 16.0, 0.01);
        rows.lock_last(act(|app, value| if let Value::Bool(on) = value {
                app.edit_sky_environment(|s| {
                    if !on {
                        s.moon_intensity = s.phase_moon_intensity();
                    }
                    s.moon_intensity_custom = !on;
                });
            }),
            locked);
        let auto = !s.moon_custom;
        let (elevation, azimuth) = if auto { self.automatic_moon() } else { (s.moon_elevation, s.moon_azimuth) };
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.moon_elevation = n) }),
            "Moon elevation", "Moon height above the horizon. Locked, the moon rides its arc from the sun angle and phase and this is the computed position; unlock to place it manually.",
            "", elevation, -90.0, 90.0, 0.1);
        rows.display_last(&format!("{elevation:.1}°"));
        rows.lock_last(act(moon_position_lock), auto);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.moon_azimuth = n) }),
            "Moon azimuth", "Moon compass direction. Locked, the moon rides its arc from the sun angle and phase and this is the computed position; unlock to place it manually.",
            "", azimuth, 0.0, 360.0, 0.1);
        rows.display_last(&format!("{azimuth:.1}°"));
        rows.lock_last(act(moon_position_lock), auto);
    }

    fn ponlai_atmosphere_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Atmosphere");
        rows.note("Ponlai's upstream weather and haze. Changes recapture the sky and its reflection environment.", Tone::Faint);
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.ponlai_weather = k.min(3) as u8) }),
            "Weather", "Upstream weather preset: cloud cover, density, light and haze. Fair is the upstream default.",
            "r_ponlaiWeather", &["Clear", "Fair", "Cloudy", "Overcast"], usize::from(s.ponlai_weather.min(3)));
        rows.set_default(Some(Value::Index(usize::from(e.ponlai_weather))));
        rows.color(act(|app, value| if let Value::Color(rgb) = value {
                app.edit_sky_environment(|s| s.ponlai_night_tint = rgb);
            }), "Night color grade", "Display white balance for the Ponlai night sky and clouds. White is neutral; black is treated as neutral. Brightness is separate.",
            "r_ponlaiNightTint", s.ponlai_night_tint, &[e.ponlai_night_tint, [1.0; 3]]);
        rows.set_default(Some(Value::Color(e.ponlai_night_tint)));
        rows.cvar_slider("Night color grade strength", "0% removes the night-specific white balance; 100% uses the selected color. No cloud or atmosphere recapture.",
            "r_ponlaiNightTintStrength", s.ponlai_night_tint_strength, 0.0, 1.0, 0.01);
        rows.set_default(Some(Value::Number(e.ponlai_night_tint_strength)));
        rows.display_last(&format!("{:.0}%", s.ponlai_night_tint_strength * 100.0));
        rows.cvar_slider("Night sky brightness", "Additional diffuse night glow for the sky, environment lighting and water; direct moonlight is independent.", "r_blueSkyNightSky", s.night_sky, 0.0, 1.0, 0.01);
        rows.set_default(Some(Value::Number(e.night_sky)));
        rows.cvar_slider("Sun size", "Apparent Ponlai solar disc size. 1 is upstream; direct sunlight is unchanged.", "r_blueSkySunSize", s.sun_size, 0.25, 30.0, 0.05);
        rows.set_default(Some(Value::Number(e.sun_size)));
        rows.cvar_slider("Moon size", "Apparent Ponlai lunar disc size. 1 is upstream; direct moonlight is unchanged.", "r_blueSkyMoonSize", s.moon_size, 0.25, 30.0, 0.05);
        rows.set_default(Some(Value::Number(e.moon_size)));

        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.ponlai_day_fog = on) }),
            "Day fog", "Ponlai's day fog layer under a clear or fair sky (upstream 'day fog'). Recaptures the sky.", "r_ponlaiDayFog", s.ponlai_day_fog);
        rows.set_default(Some(Value::Bool(e.ponlai_day_fog)));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.ponlai_sea_fog = on) }),
            "Sea fog", "Ponlai's deep sea fog, whatever the sky (upstream 'sea fog'). Recaptures the sky.", "r_ponlaiSeaFog", s.ponlai_sea_fog);
        rows.set_default(Some(Value::Bool(e.ponlai_sea_fog)));
        let w = usize::from(s.ponlai_weather.min(3));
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
        if crate::blue_water_environment::PONLAI_DECKED.contains(&w) {
            tune!("Haze amount", "The weather's haze (sky.weather.haze).", "r_ponlaiHaze", haze, 0.0002, 0.02, 0.0001, true);
            tune!("Haze red scale", "Red extinction of the haze (sky.weather.sigmaRed).", "r_ponlaiHazeSigmaRed", sigma_red, 0.2, 5.0, 0.01, true);
            tune!("Haze blue scale", "Blue extinction of the haze (sky.weather.sigmaBlue).", "r_ponlaiHazeSigmaBlue", sigma_blue, 0.2, 5.0, 0.01, true);
            tune!("Aerosol scale", "Aerosol share of the haze (sky.weather.aerosolScale).", "r_ponlaiAerosolScale", aerosol_scale, 0.1, 30.0, 0.01, true);
            tune!("Aerosol height", "Aerosol scale height (sky.weather.aerosolHeight).", "r_ponlaiAerosolHeight", aerosol_height, 0.2, 10.0, 0.01, true);
            tune!("Haze top scale", "Top of the haze's ground layer (sky.weather.topScale).", "r_ponlaiHazeTopScale", top_scale, 0.1, 5.0, 0.01, true);
            tune!("Haze width scale", "Width of the haze's ground layer (sky.weather.widthScale).", "r_ponlaiHazeWidthScale", width_scale, 0.2, 5.0, 0.01, true);
        } else {
            rows.note("Upstream haze tuning is available for Cloudy and Overcast; Clear and Fair use their authored atmosphere.", Tone::Faint);
        }
    }

    fn atmosphere_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Atmosphere");
        rows.note("Shared relighting atmosphere; Blue Water also draws it as the sky. Changes recompute its lookup tables.", Tone::Faint);
        macro_rules! sky {
            ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.$field = n) }),
                    $label, $help, "", s.$field, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(e.$field)));
            };
        }
        sky!("Rayleigh / blue scattering", "How strongly air scatters blue light. Higher gives a bluer daytime sky and redder sunsets.", rayleigh, 0.0, 1.5, 0.01);
        sky!("Atmospheric turbidity", "Haze and aerosol content. Higher is hazier and whiter.", turbidity, 1.0, 10.0, 0.05);
        sky!("Mie / sun aureole", "Strength of the glow around the sun.", mie, 0.0, 2.0, 0.01);
        sky!("Mie directionality", "How tightly the aureole hugs the sun. Higher is a smaller, brighter halo.", mie_g, 0.0, 0.95, 0.01);
        sky!("Multiple scattering", "Light scattered more than once. Brightens the sky away from the sun.", multiple, 0.0, 3.0, 0.01);
        sky!("Night sky brightness", "Shared Blue Water night glow in the visible sky, water reflections and environment lighting. Relight map is required to change baked world lighting. Stars and direct moonlight are unchanged.", night_sky, 0.0, 1.0, 0.01);
        sky!("Sun size", "Apparent size of the sun's disc and corona. 1 is upstream; appearance only.", sun_size, 0.25, 30.0, 0.05);
        sky!("Moon size", "Apparent size of the moon's disc and halo. 1 is upstream; appearance only.", moon_size, 0.25, 30.0, 0.05);
    }
}
