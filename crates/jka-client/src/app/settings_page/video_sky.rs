//! Setup > Video > Sky, natively: environment rendering mode, sky mode,
//! time of day, sun, moon and atmosphere (egui `egui_sun`,
//! `egui_native_moon`, `egui_native_atmosphere`).
use super::video::act;
use super::{Rows, Value};
use crate::app::egui_menu::VideoSection;
use crate::app::App;
use crate::blue_water_environment::Settings as Sky;
use crate::ui as u;
use crate::ui::color_picker;
use crate::ui::kit::Tone;
use crate::ui::VideoSettings;

/// Times offered in the sun and moon Source row, on the 3..27 hour arc.
const TIME_PRESETS: [(&str, f32); 5] =
    [("Dawn", 5.75), ("Midday", 12.0), ("Sunset", 17.75), ("Dusk", 18.5), ("Midnight", 24.0)];

fn clock(time: f32) -> String {
    let minutes = ((time.rem_euclid(24.0) * 60.0).round() as u32) % (24 * 60);
    let hours = minutes / 60;
    let hh = hours % 12;
    format!("{}:{:02} {}", if hh == 0 { 12 } else { hh }, minutes % 60, if hours < 12 { "AM" } else { "PM" })
}

fn set_aurora_color(app: &mut App, cvar: &str, rgb: [f32; 3]) {
    let [r, g, b] = color_picker::to_bytes(rgb);
    let _ = app.set_console_cvar(cvar, &format!("{r:02x}{g:02x}{b:02x}"));
}

/// Place one moon axis by hand, starting the other from the automatic position.
fn set_moon_axis(app: &mut App, elevation: Option<f32>, azimuth: Option<f32>) {
    let auto = app.automatic_moon();
    app.edit_sky_environment(|s| {
        if !s.moon_custom {
            (s.moon_elevation, s.moon_azimuth) = auto;
            s.moon_custom = true;
        }
        if let Some(n) = elevation { s.moon_elevation = n; }
        if let Some(n) = azimuth { s.moon_azimuth = n; }
    });
    app.enable_sky_relighting();
}

/// Back to riding its arc from the sun angle and phase.
fn reset_moon_position(app: &mut App, _: Value) {
    app.edit_sky_environment(|s| s.moon_custom = false);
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

    /// Only explicit illumination edits on Sky opt into the saved lighting method.
    pub(super) fn enable_sky_relighting(&mut self) {
        if !self.video.sun_override {
            self.set_relighting_mode(self.video.enabled_relighting_mode());
        }
    }

    /// The automatic moon position for the active sun and phase.
    pub(in crate::app) fn automatic_moon(&self) -> (f32, f32) {
        self.automatic_moon_for(&self.video)
    }

    /// The same for other settings, such as a Render Studio frame's.
    pub(in crate::app) fn automatic_moon_for(&self, v: &VideoSettings) -> (f32, f32) {
        let d = VideoSettings::default();
        let custom_sun = (v.sun_override || v.sky_sun_custom)
            && (v.relight_sun_color_mode != 1 || self.map_authored_sun.is_none());
        let (sun_yaw, sun_pitch) = if custom_sun {
            (v.sun_yaw, v.sun_pitch)
        } else {
            self.map_sun_editor_values().map(|(yaw, pitch, _, _)| (yaw, pitch)).unwrap_or((d.sun_yaw, d.sun_pitch))
        };
        let mut celestial = ::blue_water_sky::state::CelestialModel::default();
        celestial.set(f64::from(sun_pitch), f64::from((sun_yaw + 90.0).rem_euclid(360.0)),
            f64::from(v.blue_water_environment.moon_phase));
        let (elevation, azimuth) = ::blue_water_sky::state::angles_of(celestial.moon);
        (elevation as f32, azimuth.rem_euclid(360.0) as f32)
    }

    /// Settings search: reveal developer rows on this page when the match is one.
    pub(in crate::app) fn sky_search_target(&mut self, label: &'static str) -> &'static str {
        let visible = |app: &App| {
            let mut rows = Rows::default();
            app.sky_rows(&mut rows);
            rows.items.iter().any(|item| matches!(&item.kind,
                crate::ui::settings_page::ItemKind::Row { label: row, .. } if row.as_str() == label))
        };
        if visible(self) { return label; }
        let was_visible = self.lighting_developer_visible();
        self.set_lighting_developer_visible(true);
        if visible(self) { return label; }
        self.set_lighting_developer_visible(was_visible);
        "Sky mode"
    }

    fn sky_mode_row(&self, rows: &mut Rows) {
        let v = &self.video;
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
    }

    fn aurora_rows(&self, rows: &mut Rows) {
        use crate::aurora::{Look, Settings, PALETTES};
        let aurora = &self.video.aurora;
        rows.cvar_choice("Aurora", "Northern lights over any sky except Fastsky. Night shows them after dark.",
            "r_aurora", &[("0", "Off"), ("1", "Night"), ("2", "Always")], &aurora.mode.to_string());
        if aurora.mode == 0 { return; }
        rows.cvar_choice("Aurora style", "Curtains: folded sheets with rays. Nimitz: bright bands across the sky. Arc: one soft ribbon. Each style keeps its own settings.",
            "r_auroraStyle", &[("1", "Curtains"), ("2", "Nimitz"), ("3", "Arc")], &aurora.style.to_string());
        let (look, d) = (aurora.look(), Look::DEFAULT);
        let mut slider = |label, help, cvar, value, default, [min, max]: [f32; 2], step| {
            rows.cvar_slider(label, help, cvar, value, min, max, step);
            rows.set_default(Some(Value::Number(default)));
        };
        slider("Aurora brightness", "Brightness of the northern lights.", "r_auroraBrightness", look.brightness, d.brightness, [0.0, Settings::MAX_BRIGHTNESS], 0.05);
        slider("Aurora speed", "0 is frozen, 1 is normal.", "r_auroraSpeed", look.speed, d.speed, [0.0, Settings::MAX_SPEED], 0.05);
        slider("Aurora height", "How tall the rays are.", "r_auroraHeight", look.height, d.height, Settings::HEIGHT, 0.05);
        slider("Aurora direction", "Turns the aurora around the sky, in degrees.", "r_auroraDirection", look.direction, d.direction, [0.0, 360.0], 1.0);
        slider("Aurora horizon fade", "0 reaches the horizon; higher keeps the aurora overhead.", "r_auroraHorizon", look.horizon, d.horizon, [0.0, Settings::MAX_HORIZON], 0.01);
        if aurora.style == 1 {
            let d = Settings::default();
            slider("Aurora amount", "From a few ribbons to a full sky.", "r_auroraAmount", aurora.amount, d.amount, [0.0, 1.0], 0.05);
            slider("Aurora activity", "From calm arcs to a fast, rippling storm.", "r_auroraActivity", aurora.activity, d.activity, [0.0, 1.0], 0.05);
            slider("Aurora ray sharpness", "From a soft glow to crisp streaks.", "r_auroraSharpness", aurora.sharpness, d.sharpness, [0.0, 1.0], 0.05);
        }
        slider("Aurora saturation", "From grey to vivid.", "r_auroraSaturation", look.saturation, d.saturation, [0.0, Settings::MAX_SATURATION], 0.05);
        rows.dropdown(act(|app, value| if let Value::Index(k) = value { let _ = app.set_console_cvar("r_auroraPalette", &k.to_string()); }),
            "Aurora colours", "Natural keeps the style's own colours. Custom adds a lower and an upper colour.",
            "r_auroraPalette", &PALETTES, usize::from(look.palette));
        rows.set_default(Some(Value::Index(0)));
        if usize::from(look.palette) == PALETTES.len() - 1 {
            rows.color(act(|app, value| if let Value::Color(rgb) = value { set_aurora_color(app, "r_auroraLowColor", rgb) }),
                "Aurora lower colour", "Colour at the lower edge.", "r_auroraLowColor", color_picker::from_bytes(look.low), &[]);
            rows.set_default(Some(Value::Color(color_picker::from_bytes(d.low))));
            rows.color(act(|app, value| if let Value::Color(rgb) = value { set_aurora_color(app, "r_auroraHighColor", rgb) }),
                "Aurora upper colour", "Colour at the top of the rays.", "r_auroraHighColor", color_picker::from_bytes(look.high), &[]);
            rows.set_default(Some(Value::Color(color_picker::from_bytes(d.high))));
        }
    }

    pub(super) fn sky_rows(&self, rows: &mut Rows) -> (String, String) {
        if self.studio_graphics_native() {
            self.sky_mode_row(rows);
            return ("Sky".to_owned(), "Sky mode applies to the whole Studio profile. Edit time of day, cloud coverage and moon phase on the Sky track.".to_owned());
        }
        let v = &self.video;
        let developer = self.lighting_developer_visible();
        let d = VideoSettings::default();
        let changed = self.sun_page_changes();
        rows.action(act(|app, _| app.reset_sun_page()), "Sky settings",
            "Saved normally unless a relighting profile is active. Use Looks & profiles to save named looks or choose a map default. Reset all returns this whole page to its shipped values.",
            "Reset all sky settings", false, changed != 0);
        rows.note(&if changed == 0 { "All at defaults".to_owned() } else { format!("{changed} changed from default") },
            if changed == 0 { Tone::Faint } else { Tone::Warning });

        rows.buttons("Save or load all environment relighting as a named look. Lamps, GI, ambient occlusion and shadows are on the Lighting page.", &[
            (act(|app, _| app.video_section = VideoSection::EnvironmentLooks).into(), "Save / load look", false),
            (act(|app, _| app.video_section = VideoSection::Lighting).into(), "Open lighting", false),
        ]);

        self.lighting_developer_switch(rows);
        if !v.sun_override {
            rows.note("Vanilla keeps the original map lighting. Choose another source or edit the lighting here to use the Baked or Live method selected in Lighting.", Tone::Faint);
        }

        self.sky_mode_row(rows);
        self.aurora_rows(rows);
        self.sky_light_rows(rows, developer);
        let ponlai = v.sky_backend == 2 && v.fast_sky == 0 && !v.sky_fractal_override;
        let moon = v.sun_override || v.sky_backend == 1 || ponlai;
        // Settings of the drawn Blue Water / Ponlai sky.
        let atmosphere = ponlai || (v.sky_backend != 2 && (v.sun_override || v.sky_backend == 1));
        if atmosphere {
            rows.cvar_slider("Night sky brightness", "Diffuse night glow in the visible sky, water reflections and environment lighting. Stars and direct moonlight are unchanged.", "r_blueSkyNightSky", v.blue_water_environment.night_sky, 0.0, 1.0, 0.01);
            rows.set_default(Some(Value::Number(Sky::default().night_sky)));
        }
        self.sun_moon_source_rows(rows, &d, moon);
        self.sun_rows(rows, &d, atmosphere);
        self.baked_sunlight_rows(rows, developer);
        if moon {
            self.moon_rows(rows, atmosphere);
        }
        if ponlai {
            self.ponlai_atmosphere_rows(rows);
        } else if v.sky_backend != 2 && (v.sun_override || v.sky_backend == 1) {
            self.atmosphere_rows(rows);
        }
        ("Sky".to_owned(), "World relighting, sky renderer, sun and moon, and atmosphere.".to_owned())
    }

    /// Where the sun and moon come from. Position sliders exist only for Fully custom.
    fn sun_moon_source_rows(&self, rows: &mut Rows, d: &VideoSettings, moon: bool) {
        let v = &self.video;
        rows.section("Sun and moon source");
        let source = v.relight_time_source();
        // While r_skyTimeScale plays, show the moving hour; dragging resumes from the new one.
        let hour = if self.sky_time_scale > 0.0 && v.environment_mode == 1 {
            self.relight_clock_effective.unwrap_or(v.relight_time)
        } else {
            v.relight_time
        };
        // Vanilla disables relighting. Authored relights with the map's sun.
        const AFTER_PRESETS: usize = 2 + TIME_PRESETS.len();
        let options: Vec<&str> = ["Vanilla", "Authored"].into_iter()
            .chain(TIME_PRESETS.iter().map(|&(name, _)| name))
            .chain(["Current time", "Custom time", "Fully custom"])
            .collect();
        let selected = match source {
            _ if !v.sun_override => 0,
            0 => 1,
            2 => TIME_PRESETS.iter().position(|&(_, preset)| (hour - preset).abs() < 1.0 / 120.0)
                .map_or(AFTER_PRESETS + 1, |k| k + 2),
            other => AFTER_PRESETS + other - 1,
        };
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                if k <= 1 {
                    app.sky_time_scale = 0.0;
                    app.sky_time_play_pending = 0.0;
                    app.relight_clock_effective = None;
                    app.set_relighting_time_source(0);
                    if k == 0 {
                        app.video.sky_sun_custom = false;
                        app.set_relighting_mode(0);
                        return;
                    }
                } else if k < AFTER_PRESETS {
                    // Put a hand-placed sun back on the arc before setting the hour.
                    app.set_relighting_time_source(2);
                    app.set_relighting_time(TIME_PRESETS[k - 2].1);
                } else {
                    app.set_relighting_time_source(k - AFTER_PRESETS + 1);
                }
                app.enable_sky_relighting();
            }),
            "Source",
            "Vanilla keeps original map lighting. Authored relights using the map's sun. All non-Vanilla sources use Baked or Live from Lighting. Current time follows the local clock in Live and captures it once in Baked. Custom time sets the hour. Fully custom lets you position the sun and moon.",
            "", &options, selected);
        rows.set_default(Some(Value::Index(0)));
        if !v.sun_override { return; }
        if source == 2 {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.set_relighting_time((n * 60.0).round() / 60.0);
                }),
                "Time",
                "Artistic 24-hour cycle, 3 AM to the next 3 AM. Sunrise 6 AM, noon 12 PM, sunset 6 PM; sun and moon positions update together.",
                "", hour, 3.0, 27.0, 1.0 / 60.0);
            rows.set_default(Some(Value::Number(15.0)));
            rows.display_last(&clock(hour));
        }
        if matches!(source, 1 | 2) && v.environment_mode == 1 {
            rows.cvar_slider("Time speed", "Plays the time of day: 0 off (holds the current hour), 1 real time, 10 = 10x, 60 = one hour per minute. Realtime only; not saved.",
                "r_skyTimeScale", self.sky_time_scale, 0.0, 600.0, 1.0);
            rows.set_default(Some(Value::Number(0.0)));
        }
        if source != 3 {
            return;
        }
        let (map_yaw, map_pitch) = self.map_sun_editor_values()
            .map_or((d.sun_yaw, d.sun_pitch), |(yaw, pitch, _, _)| (yaw, pitch));
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.environment_selected = u::ENV_ROW_SUN_YAW;
                app.set_sun_yaw(n);
            }),
            "Sun yaw / azimuth", "Sun compass direction. q3map sun azimuth: 0° east, 90° north.",
            "", v.sun_yaw, 0.0, 360.0, 0.1);
        rows.set_default(Some(Value::Number(map_yaw)));
        rows.display_last(&format!("{:.1}°", v.sun_yaw));
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.environment_selected = u::ENV_ROW_SUN_PITCH;
                app.set_sun_pitch(n);
            }),
            "Sun pitch / elevation", "Sun height, -90° to +90°. Negative values are below the horizon.",
            "", v.sun_pitch, -90.0, 90.0, 0.1);
        rows.set_default(Some(Value::Number(map_pitch)));
        rows.display_last(&format!("{:.1}°", v.sun_pitch));
        if !moon {
            return;
        }
        let s = &v.blue_water_environment;
        let auto = self.automatic_moon();
        let (elevation, azimuth) = if s.moon_custom { (s.moon_elevation, s.moon_azimuth) } else { auto };
        rows.slider(act(|app, value| if let Value::Number(n) = value { set_moon_axis(app, Some(n), None) }),
            "Moon elevation", "Moon height above the horizon. Follows the sun angle and phase until moved; reset to follow them again.",
            "", elevation, -90.0, 90.0, 0.1);
        rows.display_last(&format!("{elevation:.1}°"));
        rows.reset_by(&format!("{:.1}°", auto.0), act(reset_moon_position));
        rows.slider(act(|app, value| if let Value::Number(n) = value { set_moon_axis(app, None, Some(n)) }),
            "Moon azimuth", "Moon compass direction. Follows the sun angle and phase until moved; reset to follow them again.",
            "", azimuth, 0.0, 360.0, 0.1);
        rows.display_last(&format!("{azimuth:.1}°"));
        rows.reset_by(&format!("{:.1}°", auto.1), act(reset_moon_position));
    }

    fn sun_rows(&self, rows: &mut Rows, d: &VideoSettings, atmosphere: bool) {
        let v = &self.video;
        rows.section("Sun");
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.environment_selected = u::ENV_ROW_SUN_INTENSITY;
                app.set_sun_light_scale(n);
                app.enable_sky_relighting();
            }),
            "Intensity", "Scales the relit direct sunlight. The sun's own intensity still follows the source above; 0 turns sunlight off, 1 leaves it unscaled.",
            "r_sunLighting", v.sun_lighting, 0.0, 4.0, 0.01);
        rows.set_default(Some(Value::Number(d.sun_lighting)));
        rows.display_last(&format!("{:.2}×", v.sun_lighting));
        if atmosphere {
            rows.cvar_slider("Sun size", "Apparent size of the sun's disc and corona. 1 is upstream; sunlight is unchanged.", "r_blueSkySunSize", v.blue_water_environment.sun_size, 0.25, 30.0, 0.05);
            rows.set_default(Some(Value::Number(Sky::default().sun_size)));
        }
        let authored = self.map_sun_editor_values().map(|(_, _, _, rgb)| rgb);
        let shown = match v.relight_sun_color_mode {
            1 => authored.unwrap_or(v.sun_color),
            0 if v.sky_backend == 0 => authored.unwrap_or(v.sun_color),
            _ => v.sun_color,
        };
        rows.color(act(|app, value| if let Value::Color(color) = value {
                app.environment_selected = u::ENV_ROW_SUN_COLOR;
                // A custom color leaves Authored for Fully custom.
                if app.video.relight_time_source() == 0 { app.set_relighting_time_source(3); }
                app.set_sun_color(color);
                app.enable_sky_relighting();
            }),
            "Sun color", "Sun chromaticity, normalized like q3map_sun. Follows the source above until edited; reset to follow it again.",
            "", shown, &[]);
        if v.relight_sun_color_mode == 0 && v.sky_backend != 0 {
            rows.append_help("Automatic: world lighting follows the sky's own solar hue; this color tints the visible sun.");
        }
        rows.reset_by(&crate::ui::color_picker::hex(d.sun_color),
            super::video::VideoId::Reset(crate::app::egui_theme::Reset::Environment(u::ENV_ROW_SUN_COLOR)));
    }

    fn moon_rows(&self, rows: &mut Rows, atmosphere: bool) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Moon");
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.moon_phase = n); app.enable_sky_relighting(); }),
            "Moon phase", "0 and 1 are new moon; 0.5 is full. The automatic moon light follows phase.",
            "", s.moon_phase, 0.0, 1.0, 0.01);
        rows.set_default(Some(Value::Number(e.moon_phase)));
        let locked = !s.moon_intensity_custom;
        let shown = if locked { s.phase_moon_intensity() } else { s.moon_intensity };
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.moon_intensity = n); app.enable_sky_relighting(); }),
            "Moon intensity",
            "Moonlight for direct and atmospheric illumination. Locked, it follows the lunar phase (0 new, 0.8 full); unlock to author 0 to 16 independently. Editing enables world lighting. Water also follows it. Separate from moon disc brightness.",
            "", shown, 0.0, 16.0, 0.01);
        rows.lock_last(act(|app, value| if let Value::Bool(on) = value {
                app.edit_sky_environment(|s| {
                    if !on {
                        s.moon_intensity = s.phase_moon_intensity();
                    }
                    s.moon_intensity_custom = !on;
                });
                if !on { app.enable_sky_relighting(); }
            }),
            locked);
        if atmosphere {
            rows.cvar_slider("Moon size", "Apparent size of the moon's disc and halo. 1 is upstream; moonlight is unchanged.", "r_blueSkyMoonSize", s.moon_size, 0.25, 30.0, 0.05);
            rows.set_default(Some(Value::Number(e.moon_size)));
        }
        let v = &self.video;
        if v.active_relighting_mode() == 1 && v.baked_sun_cache {
            let shown = VideoSettings::shadow_diameter(v.baked_moon_angular_diameter, s.moon_size);
            rows.cvar_slider("Moon shadow softness", "Full angular diameter in degrees. 0 = hard shadows, 0.53 = realistic, 1–4 = artistic softness. Locked, it follows Moon size; unlock to set it independently. Used when the bake is lit by the moon.", "r_bakedMoonAngularDiameter", shown, 0.0, 4.0, 0.01);
            rows.lock_last(act(|app, value| if let Value::Bool(on) = value {
                    app.set_baked_field(|v| v.baked_moon_angular_diameter = if on { -1.0 } else {
                        let shown = VideoSettings::shadow_diameter(-1.0, v.blue_water_environment.moon_size);
                        (shown * 100.0).round() / 100.0
                    });
                    app.publish_ui();
                }),
                v.baked_moon_angular_diameter < 0.0);
        }
    }

    fn ponlai_atmosphere_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Atmosphere");
        rows.dropdown(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.ponlai_weather = k.min(6) as u8) }),
            "Weather", "Sets the sky, light and haze. Choose falling rain separately on the Weather page.",
            "r_ponlaiWeather", &crate::blue_water_environment::PONLAI_WEATHERS, usize::from(s.ponlai_weather.min(6)));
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
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.ponlai_day_fog = on) }),
            "Day fog", "Ponlai's day fog layer under a clear or fair sky (upstream 'day fog'). Recaptures the sky.", "r_ponlaiDayFog", s.ponlai_day_fog);
        rows.set_default(Some(Value::Bool(e.ponlai_day_fog)));
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.ponlai_sea_fog = on) }),
            "Sea fog", "Ponlai's deep sea fog, whatever the sky (upstream 'sea fog'). Recaptures the sky.", "r_ponlaiSeaFog", s.ponlai_sea_fog);
        rows.set_default(Some(Value::Bool(e.ponlai_sea_fog)));
        rows.cvar_slider("Map grade", "Ponlai's display grade in the light on the map, models and players, so they match the sky and the ocean. Fades out indoors. 0% is off, 100% matches the sky.",
            "r_ponlaiMapGrade", s.ponlai_map_grade, 0.0, 1.0, 0.01);
        rows.set_default(Some(Value::Number(e.ponlai_map_grade)));
        rows.display_last(&format!("{:.0}%", s.ponlai_map_grade * 100.0));
        rows.cvar_slider("Sunset distortion", "How strongly the air near the horizon distorts a low sun: flattened, with shimmering stepped edges and a mirrored foot. Grows as the sun sets.",
            "r_ponlaiSunMirage", s.ponlai_sun_mirage, 0.0, 2.0, 0.05);
        rows.set_default(Some(Value::Number(e.ponlai_sun_mirage)));
        rows.display_last(&format!("{:.0}%", s.ponlai_sun_mirage * 100.0));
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
    }

    fn atmosphere_rows(&self, rows: &mut Rows) {
        let s = &self.video.blue_water_environment;
        let e = Sky::default();
        rows.section("Atmosphere");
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
    }
}
