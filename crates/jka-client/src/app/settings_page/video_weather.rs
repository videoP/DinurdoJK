//! Setup > Video > Weather, natively: weather renderer, shared wind, fog,
//! aerial perspective and r_we weather (egui `egui_native_weather`,
//! `egui_weather`, `egui_fog`).
use super::video::{act, env, VideoId};
use super::video_lighting::on_off;
use super::{Rows, Value};
use crate::app::egui_theme::Reset as R;
use crate::app::App;
use crate::blue_water_environment::Settings as Sky;
use crate::ui as u;
use crate::ui::kit::Tone;
use crate::ui::{FogMode, FootprintMode, PuddleQuality, VideoSettings};
use crate::world_effects::WeatherType;

fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.0)
}

fn reset_env(row: usize) -> VideoId {
    VideoId::Reset(R::Environment(row))
}

const KNOT: f32 = 0.514_444 * crate::ocean::OCEAN_UNITS_PER_METER;
const FOGS: [FogMode; 4] = [FogMode::Off, FogMode::LegacyDrawFog1, FogMode::LegacyDrawFog2, FogMode::Volumetric];
const FOG_LABELS: [&str; 4] = ["Off", "Legacy 1", "Legacy 2", "Volumetric"];
const FOOTPRINTS: [FootprintMode; 5] = [
    FootprintMode::Off, FootprintMode::TwoD, FootprintMode::ThreeD, FootprintMode::Ninja, FootprintMode::NinjaComposite,
];
const FOOTPRINT_LABELS: [&str; 5] = ["Off", "2D stamp", "3D + 2D stamp", "Ninja", "Ninja composite"];
const PUDDLES: [PuddleQuality; 2] = [PuddleQuality::Standard, PuddleQuality::High];

impl App {
    pub(super) fn weather_rows(&self, rows: &mut Rows) -> (String, String) {
        let v = &self.video;
        let d = VideoSettings::default();
        let s = &v.blue_water_environment;
        let e = Sky::default();

        rows.section("Weather renderer");
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.edit_sky_environment(|s| s.weather_backend = k.min(2) as u8) }),
            "Weather renderer",
            "Which weather system draws. Saved JKA weather settings are kept when switching.",
            "", &["JKA weather", "Blue Water weather", "Off"], usize::from(s.weather_backend.min(2)));
        rows.set_default(Some(Value::Index(usize::from(e.weather_backend.min(2)))));
        if s.weather_backend == 1 {
            macro_rules! sky {
                ($label:literal, $help:literal, $field:ident, $lo:expr, $hi:expr, $step:expr) => {
                    rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_sky_environment(|s| s.$field = n) }),
                        $label, $help, "", s.$field, $lo, $hi, $step);
                    rows.set_default(Some(Value::Number(e.$field)));
                };
            }
            sky!("Native rainfall", "Blue Water rain amount. Zero disables rain.", rain, 0.0, 1.0, 0.01);
            sky!("Rain fall speed (x)", "Speed of falling rain.", rain_speed, 0.25, 4.0, 0.05);
            sky!("Lightning strikes / minute", "Storm lightning rate. Zero disables lightning.", lightning, 0.0, 30.0, 0.1);
            sky!("Sea fog banks", "Fog banks over the sea. They use native clouds.", fog, 0.0, 1.0, 0.01);
            rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_sky_environment(|s| s.strike_preview = on) }),
                "Hold ground lightning preview",
                "Freezes one ground strike in view. A seeded, branched strike 2.6 km in front of you; off resumes the natural storm. Not saved.",
                "", s.strike_preview);
            sky!("Haze visibility (m)", "Distance visibility of the haze. In metres.", visibility, 200.0, 100000.0, 50.0);
        }

        rows.section("Wind");
        rows.note("One atmospheric wind shared by clouds, rain, grass, ocean chop, spray and foam streaks.", Tone::Faint);
        let wind = v.weather_wind;
        let speed = (wind.speed / KNOT).clamp(0.0, 250.0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_wind_speed(n * KNOT) }),
            "Wind speed", "Base atmospheric wind speed in knots.", "", speed, 0.0, 250.0, 1.0);
        rows.display_last(&format!("{speed:.0} kt"));
        rows.reset_by(&format!("{:.0} kt", (d.weather_wind.speed / KNOT).clamp(0.0, 250.0)), reset_env(u::ENV_ROW_WEATHER_WIND_SPEED));
        let direction = wind.direction.rem_euclid(360.0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_wind_direction(n) }),
            "Wind direction", "Compass heading the wind blows toward. In degrees.", "", direction, 0.0, 360.0, 1.0);
        rows.display_last(&format!("{direction:.0}°"));
        rows.reset_by(&format!("{:.0}°", d.weather_wind.direction.rem_euclid(360.0)), reset_env(u::ENV_ROW_WEATHER_WIND_DIRECTION));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_gust_strength(n) }),
            "Gust strength", "Continuous speed variation of the wind.", "", wind.gust, 0.0, 1.0, 0.01);
        rows.display_last(&percent(wind.gust));
        rows.reset_by(&percent(d.weather_wind.gust), reset_env(u::ENV_ROW_WEATHER_GUST_STRENGTH));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_direction_variation(n) }),
            "Direction variation", "Maximum angular wandering of the wind.", "", wind.shift, 0.0, 180.0, 1.0);
        rows.display_last(&format!("{:.0}°", wind.shift));
        rows.reset_by(&format!("{:.0}°", d.weather_wind.shift), reset_env(u::ENV_ROW_WEATHER_DIRECTION_VARIATION));
        rows.action(act(|app, _| {
                let w = app.video.weather_wind;
                let text = format!("\"windSpeed\" \"{}\"\n\"windAngle\" \"{}\"\n\"windGust\" \"{}\"\n\"windShift\" \"{}\"\n",
                    w.speed, w.direction, w.gust, w.shift);
                if let Err(error) = crate::clipboard::set_text(&text) {
                    app.console_status = error;
                }
            }),
            "Mapper export", "Copies the wind as map entity keys.", "Copy wind keys", false, true);

        rows.section("Fog");
        let current = FOGS.iter().position(|m| *m == v.fog_mode).unwrap_or(0);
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
        rows.reset_to(R::Environment(u::ENV_ROW_FOG_MODE), &["0", "1", "2", "3"]);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_fog_strength(n) }),
            "Fog strength", "Multiplies the map's authored density. Leave at the map default unless a map is unplayably thick.",
            "", v.fog_strength, 0.0, u::MAX_FOG_STRENGTH, 0.05);
        let fog_text = |strength: f32| if strength <= 0.001 { "Map default".to_owned() } else { format!("{strength:.2}×") };
        rows.display_last(&fog_text(v.fog_strength));
        rows.reset_by(&fog_text(d.fog_strength), reset_env(u::ENV_ROW_FOG_STRENGTH));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.environment_selected = u::ENV_ROW_BLUE_SKY_AERIAL;
                app.video.blue_water_environment.aerial_perspective = k == 1;
                app.sync_post_effects();
                app.mark_config_dirty();
                app.publish_ui();
            }),
            "Aerial Perspective (Haze)",
            "Blue Water distance haze on world geometry. Independent of map fog, clouds and Relighting. Off skips both the aerial volume and its costly full-screen color/depth composite. Only visible with Blue Water Sky.",
            "r_blueSkyAerial", &["Off", "On"], usize::from(s.aerial_perspective));
        rows.reset_by(on_off(e.aerial_perspective), reset_env(u::ENV_ROW_BLUE_SKY_AERIAL));

        rows.section("Weather");
        rows.note("World weather authored by r_we. Direct r_we commands keep OpenJK-style additive compatibility.", Tone::Faint);
        let current = self.effective_weather_type();
        let labels: Vec<&str> = WeatherType::ALL.iter().map(|w| w.label()).collect();
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                if let Some(&weather) = WeatherType::ALL.get(k) {
                    if weather != app.effective_weather_type() {
                        app.environment_selected = u::ENV_ROW_RAIN;
                        app.set_weather_type(weather);
                    }
                }
            }),
            "Weather type",
            "Active particle weather. Uses the same world-effect state as r_we; Clear really clears rain, snow, sand and other particle weather.",
            "r_we", &labels, WeatherType::ALL.iter().position(|w| *w == current).unwrap_or(0));
        rows.reset_by(WeatherType::ALL[0].label(), reset_env(u::ENV_ROW_RAIN));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_wind_visuals(n) }),
            "Wind visuals",
            "Airborne dust and gust wisps. Camera-centred specks and sparse wisps; off by default, independent of Weather type. Driven by the atmospheric wind; sheltered areas are suppressed by the weather heightfield.",
            "r_windVisuals", v.wind_visuals, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.wind_visuals));
        rows.reset_by(&percent(d.wind_visuals), reset_env(u::ENV_ROW_WIND_VISUALS));
        if current.is_rain() {
            rows.switch(env(u::ENV_ROW_RAIN_GLASS, usize::from(v.rain_glass)), "Rain on lens",
                "Water on the camera itself. Droplets and rivulets refract the finished scene and fade out under shelter; HUD and menus stay undistorted.",
                "", v.rain_glass);
            rows.reset_by(on_off(d.rain_glass), reset_env(u::ENV_ROW_RAIN_GLASS));
            let current = PUDDLES.iter().position(|p| *p == v.puddle_quality).unwrap_or(1);
            rows.choice(env(u::ENV_ROW_PUDDLE_WATER, current), "Puddle water",
                "How puddles and wet ground are shaded. High uses the ocean's water response (Fresnel, sun and light glints) and streaked reflections of neon and lit surfaces; the cost is only on wet pixels.",
                "", &["Standard", "High"], current);
            rows.reset_by(["Standard", "High"][PUDDLES.iter().position(|p| *p == d.puddle_quality).unwrap_or(1)],
                reset_env(u::ENV_ROW_PUDDLE_WATER));
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_puddle_scatter(n) }),
                "Scattered puddles", "Puddles on large level ground. How readily rain collects on plazas and roads; enclosed basins flood regardless.",
                "", v.puddle_scatter, 0.0, 1.0, 0.01);
            rows.display_last(&percent(v.puddle_scatter));
            rows.reset_by(&percent(d.puddle_scatter), reset_env(u::ENV_ROW_PUDDLE_SCATTER));
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_rain_grade(n) }),
                "Rain color grade", "Wet-weather grade that fades in with rain. Cooler shadows, warmer highlights and richer neon; 0% leaves the picture untouched.",
                "", v.rain_grade, 0.0, 1.0, 0.01);
            rows.display_last(&percent(v.rain_grade));
            rows.reset_by(&percent(d.rain_grade), reset_env(u::ENV_ROW_RAIN_GRADE));
        }
        if current.uses_footprints() {
            self.footprint_row(rows, &d);
        }
        if current == WeatherType::Snow {
            self.snow_ground_rows(rows, &d);
        }
        if matches!(current, WeatherType::Fog | WeatherType::HeavyRainFog | WeatherType::LightFog) {
            rows.note("Legacy r_we particle-cloud mode, kept for compatibility. Use the Fog section above for rendered fog.", Tone::Dim);
        }
        ("Weather".to_owned(), "Shared world wind, fog, precipitation and atmospheric effects.".to_owned())
    }

    /// Fluid Ninja snow: cloud color, weather light, ground coverage, light and color.
    fn snow_ground_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.snow_flake_density = n.clamp(0.0, 2.0));
            }), "Snowflake density",
            "How many snowflakes fall. 100% is the Fluid Ninja blizzard's rate; the snow ground, clouds and haze are unaffected.",
            "r_snowFlakeDensity", v.snow_flake_density, 0.0, 2.0, 0.01);
        rows.display_last(&percent(v.snow_flake_density));
        rows.reset_by(&percent(d.snow_flake_density), act(|app, _| app.set_baked_field(|v| v.snow_flake_density = VideoSettings::default().snow_flake_density)));
        rows.cvar_switch("Snow swirl clouds",
            "The low snow cloud that swirls over the ground around you. Independent of the snowdust veil and the haze. Needs the Ninja build.",
            "r_snowSwirls", v.snow_swirls);
        rows.reset_by(on_off(d.snow_swirls), act(|app, _| app.set_baked_field(|v| v.snow_swirls = VideoSettings::default().snow_swirls)));
        rows.cvar_switch("Snowdust veil cloud",
            "The tall, soft snowdust cloud that hangs beyond the swirls. Independent of the swirl clouds and the haze. Needs the Ninja build.",
            "r_snowDust", v.snow_dust);
        rows.reset_by(on_off(d.snow_dust), act(|app, _| app.set_baked_field(|v| v.snow_dust = VideoSettings::default().snow_dust)));
        rows.cvar_switch("Snow haze",
            "The Fluid Ninja Snow level's height fog while it snows. Independent of the swirl and snowdust clouds. Needs the Ninja build.",
            "r_snowHaze", v.snow_haze);
        rows.reset_by(on_off(d.snow_haze), act(|app, _| app.set_baked_field(|v| v.snow_haze = VideoSettings::default().snow_haze)));
        rows.color(act(|app, value| if let Value::Color(rgb) = value {
                app.set_baked_field(|v| v.snow_cloud_color = rgb);
                app.publish_ui();
            }), "Snow cloud color",
            "Color of the low snow clouds blowing over the ground and the snowdust veil. Replaces their hue and keeps their brightness; white is neutral. Presets: default white-blue, the UE demo's cyan.",
            "r_snowCloudColor", v.snow_cloud_color, &[u::SNOW_CLOUD_COLOR_DEFAULT, u::SNOW_CLOUD_COLOR_UE, [1.0, 1.0, 1.0]]);
        rows.reset_by(&crate::ui::color_picker::hex(d.snow_cloud_color), act(|app, _| {
            app.set_baked_field(|v| v.snow_cloud_color = u::SNOW_CLOUD_COLOR_DEFAULT);
            app.publish_ui();
        }));
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.snow_light_strength = n.clamp(0.0, 1.0));
            }), "Snow weather light",
            "How far snow shifts the sun and sky toward the colors below. Snow ground, flakes and snow clouds share this light; with relighting Baked or Live the map is relit with it too (Baked recomposes once when snow starts or stops). 0% keeps the scene's own light.",
            "r_snowLightStrength", v.snow_light_strength, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.snow_light_strength));
        rows.reset_by(&percent(d.snow_light_strength), act(|app, _| app.set_baked_field(|v| v.snow_light_strength = VideoSettings::default().snow_light_strength)));
        if v.snow_light_strength > 0.0 {
            rows.subsettings(|rows| {
                rows.color(act(|app, value| if let Value::Color(rgb) = value {
                        app.set_baked_field(|v| v.snow_sun_color = rgb);
                        app.publish_ui();
                    }), "Snow sun color",
                    "Sun color while it snows. Default: the UE Snow level's sun.",
                    "r_snowSunColor", v.snow_sun_color, &[u::SNOW_SUN_COLOR_DEFAULT, [1.0, 1.0, 1.0], [1.0, 0.9, 0.75]]);
                rows.reset_by(&crate::ui::color_picker::hex(d.snow_sun_color), act(|app, _| {
                    app.set_baked_field(|v| v.snow_sun_color = u::SNOW_SUN_COLOR_DEFAULT);
                    app.publish_ui();
                }));
                rows.slider(act(|app, value| if let Value::Number(n) = value {
                        app.set_baked_field(|v| v.snow_sun_scale = n.clamp(0.0, 2.0));
                    }), "Snow sun intensity",
                    "Sun brightness while it snows, relative to the scene's sun.",
                    "r_snowSunScale", v.snow_sun_scale, 0.0, 2.0, 0.01);
                rows.display_last(&percent(v.snow_sun_scale));
                rows.reset_by(&percent(d.snow_sun_scale), act(|app, _| app.set_baked_field(|v| v.snow_sun_scale = VideoSettings::default().snow_sun_scale)));
                rows.color(act(|app, value| if let Value::Color(rgb) = value {
                        app.set_baked_field(|v| v.snow_sky_color = rgb);
                        app.publish_ui();
                    }), "Snow sky color",
                    "Sky light color while it snows; the sky light keeps its brightness. Default: the UE Snow level's blue sky light.",
                    "r_snowSkyColor", v.snow_sky_color, &[u::SNOW_SKY_COLOR_DEFAULT, [0.75, 0.85, 1.0], [1.0, 1.0, 1.0]]);
                rows.reset_by(&crate::ui::color_picker::hex(d.snow_sky_color), act(|app, _| {
                    app.set_baked_field(|v| v.snow_sky_color = u::SNOW_SKY_COLOR_DEFAULT);
                    app.publish_ui();
                }));
            });
        }
        rows.cvar_switch("Snow ground",
            "Ground open to the sky becomes Fluid Ninja snow while it snows; it fades softly into the map texture under cover. Needs the Ninja build.",
            "r_snowGround", v.snow_ground);
        rows.reset_by(on_off(d.snow_ground), act(|app, _| app.set_baked_field(|v| v.snow_ground = VideoSettings::default().snow_ground)));
        if !v.snow_ground { return; }
        rows.subsettings(|rows| {
            rows.color(act(|app, value| if let Value::Color(rgb) = value {
                    app.set_baked_field(|v| v.snow_ground_color = rgb);
                    app.publish_ui();
                }), "Snow color",
                "Color of undisturbed snow. Trails and thin snow keep the Fluid Ninja density shading relative to it. Presets: default white-blue, the UE demo's snow color.",
                "r_snowGroundColor", v.snow_ground_color, &[u::SNOW_GROUND_COLOR_DEFAULT, u::SNOW_GROUND_COLOR_UE, [0.8, 0.8, 0.8]]);
            rows.reset_by(&crate::ui::color_picker::hex(d.snow_ground_color), act(|app, _| {
                app.set_baked_field(|v| v.snow_ground_color = u::SNOW_GROUND_COLOR_DEFAULT);
                app.publish_ui();
            }));
            rows.cvar_choice("Snow light",
                "Map light keeps the lightmap's color. Sun & sky keeps its brightness and colors the snow with the snow sun color where sunlit and the snow sky color in shade (the Snow weather light above); Reflection adds a sky sheen. Overcast colors the whole map with the sky light and dims sunlit areas while it snows. Works with relighting Off, Baked or Live.",
                "r_snowGroundLight", &[("0", "Map light"), ("1", "Sun & sky"), ("2", "Sun & sky + reflection"), ("3", "Overcast")],
                &v.snow_ground_light.to_string());
            rows.reset_by("Map light", act(|app, _| app.set_baked_field(|v| v.snow_ground_light = 0)));
        });
    }

    /// Footprints, shared by Weather and Surface.
    pub(super) fn footprint_row(&self, rows: &mut Rows, d: &VideoSettings) {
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
}
