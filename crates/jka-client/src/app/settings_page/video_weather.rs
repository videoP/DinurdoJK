//! Setup > Video > Weather, natively: shared wind, fog, aerial perspective and
//! r_we weather.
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

fn fog_amount(value: f32) -> String {
    if value <= 0.001 { "Off".to_owned() } else { percent(value) }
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

        rows.section("Wind");
        rows.note("One atmospheric wind shared by clouds, rain, grass, ocean chop, spray and foam streaks.", Tone::Faint);
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.set_weather_wind_custom(k == 1) }),
            "Wind source",
            "Map authored follows the wind the map or server sets, and a default breeze where it sets none. Custom uses your own.",
            "r_weatherWindCustom", &["Map authored", "Custom"], usize::from(v.weather_wind_custom));
        rows.set_default(Some(Value::Index(usize::from(d.weather_wind_custom))));
        if v.weather_wind_custom {
            self.custom_wind_rows(rows, &d);
        }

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
        let fog_text = |strength: f32| if strength <= 0.001 { "Map default".to_owned() } else { format!("{strength:.2}Ãƒâ€”") };
        rows.display_last(&fog_text(v.fog_strength));
        rows.reset_by(&fog_text(d.fog_strength), reset_env(u::ENV_ROW_FOG_STRENGTH));
        rows.choice(act(|app, value| if let Value::Index(k) = value { app.set_fog_color(k == 1, app.video.fog_color) }),
            "Fog color",
            "Map authored keeps the colors the mapper chose. Custom recolors all map fog, including fog in pits and rooms. Shows only where there is fog: raise Fog strength on maps without their own.",
            "r_fogColorMode", &["Map authored", "Custom"], usize::from(v.fog_color_custom));
        rows.set_default(Some(Value::Index(usize::from(d.fog_color_custom))));
        if v.fog_color_custom {
            rows.subsettings(|rows| {
                rows.color(act(|app, value| if let Value::Color(rgb) = value { app.set_fog_color(true, rgb) }),
                    "Custom fog color", "Color of fully opaque fog.",
                    "r_fogColor", v.fog_color, &[u::FOG_COLOR_DEFAULT, [0.45, 0.5, 0.55], [0.75, 0.6, 0.4]]);
                rows.reset_by(&crate::ui::color_picker::hex(d.fog_color), act(|app, _| app.set_fog_color(true, u::FOG_COLOR_DEFAULT)));
            });
        }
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
        let authored = format!("Map authored ({})", self.world_effects.authored_weather_type().label());
        let labels: Vec<&str> = std::iter::once(authored.as_str()).chain(WeatherType::ALL.iter().map(|w| w.label())).collect();
        let selected = v.weather_type
            .and_then(|choice| WeatherType::ALL.iter().position(|w| *w == choice))
            .map_or(0, |index| index + 1);
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                let choice = k.checked_sub(1).and_then(|index| WeatherType::ALL.get(index).copied());
                if (k == 0 || choice.is_some()) && choice != app.video.weather_type {
                    app.environment_selected = u::ENV_ROW_RAIN;
                    app.set_weather_choice(choice);
                }
            }),
            "Weather type",
            "Active particle weather. Map authored shows what the map or server sets (named in brackets); any other choice overrides it. The settings below follow the weather on screen.",
            "r_we", &labels, selected);
        rows.reset_by(&authored, reset_env(u::ENV_ROW_RAIN));
        let current = self.effective_weather_type();
        // Snow, sand and acid rain have no airborne dust specks or gust wisps.
        if !matches!(current, WeatherType::Snow | WeatherType::Sand | WeatherType::AcidRain) {
            rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_wind_visuals(n) }),
                "Wind visuals",
                "Airborne dust and gust wisps. Camera-centred specks and sparse wisps; off by default, independent of Weather type. Driven by the atmospheric wind; sheltered areas are suppressed by the weather heightfield.",
                "r_windVisuals", v.wind_visuals, 0.0, 1.0, 0.01);
            rows.display_last(&percent(v.wind_visuals));
            rows.reset_by(&percent(d.wind_visuals), reset_env(u::ENV_ROW_WIND_VISUALS));
        }
        if matches!(current, WeatherType::LightRain | WeatherType::Rain | WeatherType::HeavyRain) {
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.set_baked_field(|v| v.rain_fog = n.clamp(0.0, crate::weather::fog::SNOW_FOG_MAX));
                }), "Override map fog with rain fog",
                "Light, regular and heavy rain share this setting. Outdoor volumetric fog replaces all of the map's fog. 0% keeps the map's fog. Fog mode, strength and color do not apply.",
                "r_rainFog", v.rain_fog, 0.0, crate::weather::fog::SNOW_FOG_MAX, 0.05);
            rows.display_last(&fog_amount(v.rain_fog));
            rows.reset_by(&fog_amount(d.rain_fog), act(|app, _| app.set_baked_field(|v| v.rain_fog = VideoSettings::default().rain_fog)));
        } else if current == WeatherType::AcidRain {
            rows.color(act(|app, value| if let Value::Color(rgb) = value {
                    app.set_baked_field(|v| v.acid_rain_color = rgb);
                    app.publish_ui();
                }), "Acid rain color",
                "Color of the drops and splashes, the fumes, and the water on the lens. Presets: default yellow-green, the retail drop green.",
                "r_acidRainColor", v.acid_rain_color, &[u::ACID_RAIN_COLOR_DEFAULT, u::ACID_RAIN_COLOR_STOCK]);
            rows.reset_by(&crate::ui::color_picker::hex(d.acid_rain_color), act(|app, _| {
                app.set_baked_field(|v| v.acid_rain_color = u::ACID_RAIN_COLOR_DEFAULT);
                app.publish_ui();
            }));
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.set_baked_field(|v| v.acid_rain_fog = n.clamp(0.0, crate::weather::fog::SNOW_FOG_MAX));
                }), "Override map fog with acid fog",
                "In acid rain, volumetric fog in the acid color replaces all of the map's fog. 0% keeps the map's fog. Fog mode, strength and color do not apply.",
                "r_acidRainFog", v.acid_rain_fog, 0.0, crate::weather::fog::SNOW_FOG_MAX, 0.05);
            rows.display_last(&fog_amount(v.acid_rain_fog));
            rows.reset_by(&fog_amount(d.acid_rain_fog), act(|app, _| app.set_baked_field(|v| v.acid_rain_fog = VideoSettings::default().acid_rain_fog)));
            rows.cvar_switch("Acid fumes", "Puffs of fumes blowing past on the weather wind.",
                "r_acidRainFumes", v.acid_rain_fumes);
            rows.reset_by(on_off(d.acid_rain_fumes), act(|app, _| app.set_baked_field(|v| v.acid_rain_fumes = VideoSettings::default().acid_rain_fumes)));
        }
        if current.is_rain() {
            rows.switch(env(u::ENV_ROW_RAIN_GLASS, usize::from(v.rain_glass)), "Rain on lens",
                "Water on the camera itself. Droplets and rivulets refract the finished scene and fade out under shelter; HUD and menus stay undistorted.",
                "r_rainGlass", v.rain_glass);
            rows.reset_by(on_off(d.rain_glass), reset_env(u::ENV_ROW_RAIN_GLASS));
            const BEADS: [(&str, &str); 3] = [("0", "Off"), ("1", "Procedural"), ("2", "Tiled")];
            rows.cvar_choice("Rain beads on walls",
                "Procedural animates individual drops. Tiled samples a repeating normal map with scrolling trails. Both leave glass and puddles unchanged.",
                "r_rainSurfaceBeads", &BEADS, &v.rain_surface_beads.to_string());
            rows.reset_by(BEADS[d.rain_surface_beads as usize].1,
                act(|app, _| app.set_rain_surface_beads(VideoSettings::default().rain_surface_beads)));
            const SPLASHES: [(&str, &str); 4] = [
                ("0", "Off"), ("1", "Classic"), ("2", "BlueWater"), ("3", "Crown"),
            ];
            rows.cvar_choice("Rain splashes",
                "Choose how drops hit surfaces. Classic draws a ring, BlueWater adds ripples, and Crown throws droplets and a rebound jet into the air.",
                "r_rainSplash", &SPLASHES, &v.rain_splash.to_string());
            rows.reset_by(SPLASHES[d.rain_splash as usize].1,
                act(|app, _| app.set_rain_splash(VideoSettings::default().rain_splash)));
            const RIPPLES: [(&str, &str); 4] = [
                ("0", "Off"), ("1", "Capillary"), ("2", "Damped"), ("3", "Spring"),
            ];
            rows.cvar_choice("Lake rain ripples",
                "Bend Lake reflections and refraction at rain impacts. Choose tight capillary rings, spreading damped waves or spring oscillations. Independent of Rain splashes.",
                "r_rainWaterRipples", &RIPPLES, &v.rain_water_ripples.to_string());
            rows.reset_by(RIPPLES[d.rain_water_ripples as usize].1,
                act(|app, _| app.set_rain_water_ripples(VideoSettings::default().rain_water_ripples)));
            self.glass_promotion_row(rows);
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
        if current == WeatherType::Snow {
            self.snow_ground_rows(rows, &d);
        }
        if current == WeatherType::Sand && jka_ninja::INCLUDED {
            self.sand_rows(rows, &d);
        }
        if matches!(current, WeatherType::Fog | WeatherType::HeavyRainFog | WeatherType::LightFog) {
            rows.note("Legacy particle-cloud mode. Use the Fog section above for rendered fog.", Tone::Dim);
        }
        ("Weather".to_owned(), "Shared world wind, fog, precipitation and atmospheric effects.".to_owned())
    }

    /// Wind > Custom: the player's own `r_weatherWind`.
    fn custom_wind_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let wind = self.video.weather_wind;
        let speed = (wind.speed / KNOT).clamp(0.0, 250.0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_wind_speed(n * KNOT) }),
            "Wind speed", "Base atmospheric wind speed in knots.", "", speed, 0.0, 250.0, 1.0);
        rows.display_last(&format!("{speed:.0} kt"));
        rows.reset_by(&format!("{:.0} kt", (d.weather_wind.speed / KNOT).clamp(0.0, 250.0)), reset_env(u::ENV_ROW_WEATHER_WIND_SPEED));
        let direction = wind.direction.rem_euclid(360.0);
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_wind_direction(n) }),
            "Wind direction", "Compass heading the wind blows toward. In degrees.", "", direction, 0.0, 360.0, 1.0);
        rows.display_last(&format!("{direction:.0}Ã‚Â°"));
        rows.reset_by(&format!("{:.0}Ã‚Â°", d.weather_wind.direction.rem_euclid(360.0)), reset_env(u::ENV_ROW_WEATHER_WIND_DIRECTION));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_gust_strength(n) }),
            "Gust strength", "Continuous speed variation of the wind.", "", wind.gust, 0.0, 1.0, 0.01);
        rows.display_last(&percent(wind.gust));
        rows.reset_by(&percent(d.weather_wind.gust), reset_env(u::ENV_ROW_WEATHER_GUST_STRENGTH));
        rows.slider(act(|app, value| if let Value::Number(n) = value { app.set_weather_direction_variation(n) }),
            "Direction variation", "Maximum angular wandering of the wind.", "", wind.shift, 0.0, 180.0, 1.0);
        rows.display_last(&format!("{:.0}Ã‚Â°", wind.shift));
        rows.reset_by(&format!("{:.0}Ã‚Â°", d.weather_wind.shift), reset_env(u::ENV_ROW_WEATHER_DIRECTION_VARIATION));
    }

    /// Fluid Ninja snow: cloud color, weather light, ground coverage, light and color.
    fn snow_ground_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = &self.video;
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.snow_flake_density = n.clamp(0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX));
            }), "Snowflake density",
            "How many snowflakes fall. 100% is the Fluid Ninja blizzard's rate; the snow ground and clouds are unaffected. With Weather light it also dims the sun.",
            "r_snowFlakeDensity", v.snow_flake_density, 0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX, 0.01);
        rows.logarithmic_last();
        rows.display_last(&percent(v.snow_flake_density));
        rows.reset_by(&percent(d.snow_flake_density), act(|app, _| app.set_baked_field(|v| v.snow_flake_density = VideoSettings::default().snow_flake_density)));
        self.flake_strategy_rows(rows);
        self.ground_fog_row(rows, d);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.snow_slope_drift = n.clamp(0.0, crate::ui::SLOPE_DRIFT_MAX));
            }), "Downhill snow drift",
            "How strongly snow drifts downhill on slopes, on top of the wind. Moves the marks in the snow ground. 0% is wind only.",
            "r_snowSlopeDrift", v.snow_slope_drift, 0.0, crate::ui::SLOPE_DRIFT_MAX, 0.05);
        rows.display_last(&percent(v.snow_slope_drift));
        rows.reset_by(&percent(d.snow_slope_drift), act(|app, _| app.set_baked_field(|v| v.snow_slope_drift = VideoSettings::default().snow_slope_drift)));
        self.dust_row(rows, d, "Blowing snowdust",
            "Snowdust in the air: the drifting puffs of TaystJK's fog weather. 0% is off.");
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.snow_fog = n.clamp(0.0, crate::weather::fog::SNOW_FOG_MAX));
            }), "Override map fog with snow fog",
            "While it snows, volumetric fog in the snow color replaces all of the map's fog. 0% keeps the map's fog. More snowflakes make it thicker. Fog mode, strength and color do not apply.",
            "r_snowFog", v.snow_fog, 0.0, crate::weather::fog::SNOW_FOG_MAX, 0.05);
        rows.display_last(&fog_amount(v.snow_fog));
        rows.reset_by(&fog_amount(d.snow_fog), act(|app, _| app.set_baked_field(|v| v.snow_fog = VideoSettings::default().snow_fog)));
        rows.color(act(|app, value| if let Value::Color(rgb) = value {
                app.set_baked_field(|v| v.snow_cloud_color = rgb);
                app.publish_ui();
            }), "Snow cloud color",
            "Color of the low snow clouds blowing over the ground and the blowing snowdust. Replaces their hue and keeps their brightness; white is neutral. Presets: default white-blue, the UE demo's cyan.",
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
                    "Sun color while it snows, for the snow ground and clouds (flakes take the Snow color). Default: the UE Snow level's sun.",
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
                "Color of undisturbed snow. Falling flakes use the same color at full brightness. Trails and thin snow keep the Fluid Ninja density shading relative to it. Presets: default white-blue, the UE demo's snow color.",
                "r_snowGroundColor", v.snow_ground_color, &[u::SNOW_GROUND_COLOR_DEFAULT, u::SNOW_GROUND_COLOR_UE, [0.8, 0.8, 0.8]]);
            rows.reset_by(&crate::ui::color_picker::hex(d.snow_ground_color), act(|app, _| {
                app.set_baked_field(|v| v.snow_ground_color = u::SNOW_GROUND_COLOR_DEFAULT);
                app.publish_ui();
            }));
            rows.cvar_choice("Snow light",
                "Map light keeps the map's own light. Weather light gives it the snow sky color (Snow weather light above) and dims the sun by the snow amount. Relighting adds its own sun on top.",
                "r_snowWeatherLight", &[("0", "Map light"), ("1", "Weather light")],
                &v.snow_weather_light.to_string());
            rows.reset_by("Weather light", act(|app, _| app.set_baked_field(|v| v.snow_weather_light = 1)));
            if v.snow_weather_light != 0 {
                rows.subsettings(|rows| {
                    rows.slider(act(|app, value| if let Value::Number(n) = value {
                            app.set_baked_field(|v| v.snow_sky_contribution = n.clamp(0.0, 1.0));
                        }), "Sky contribution",
                        "How far Weather light follows the sky light reaching each surface. 100%: rooms keep the map's own light. 0%: the whole map is tinted alike.",
                        "r_snowSkyContribution", v.snow_sky_contribution, 0.0, 1.0, 0.01);
                    rows.display_last(&percent(v.snow_sky_contribution));
                    rows.reset_by(&percent(d.snow_sky_contribution), act(|app, _| app.set_baked_field(|v| v.snow_sky_contribution = VideoSettings::default().snow_sky_contribution)));
                });
            }
            rows.cvar_choice("Heat melts snow",
                "Snow near lava, light-emitting surfaces, small glowing lights and lit lightsabers melts. A saber melts it only while it is there, and what it melted fills in again within three minutes. Clear only removes it; Slush & water adds a raised rim, a wet edge and puddles.",
                "r_snowMelt", &[("0", "Off"), ("1", "Clear only"), ("2", "Slush & water")],
                &v.snow_melt.to_string());
            rows.reset_by("Slush & water", act(|app, _| app.set_baked_field(|v| v.snow_melt = VideoSettings::default().snow_melt)));
        });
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

    /// The ground fog, one density for snow and sand.
    fn ground_fog_row(&self, rows: &mut Rows, d: &VideoSettings) {
        let v = self.video.ground_fog;
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.ground_fog = n.clamp(0.0, crate::ui::GROUND_FOG_MAX));
            }), "Ground fog",
            "A low layer of snow or dust over the ground that players push aside. One setting for snow and sand weather. 0% is off.",
            "r_groundFogDensity", v, 0.0, crate::ui::GROUND_FOG_MAX, 0.05);
        rows.display_last(&fog_amount(v));
        rows.reset_by(&fog_amount(d.ground_fog), act(|app, _| app.set_baked_field(|v| v.ground_fog = VideoSettings::default().ground_fog)));
    }

    /// The blowing smoke sprites, one density for snow and sand.
    fn dust_row(&self, rows: &mut Rows, d: &VideoSettings, name: &'static str, help: &'static str) {
        use crate::ui::SmokeDustLook;
        let v = self.video.smoke_dust.density;
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.smoke_dust.density = n.clamp(0.0, SmokeDustLook::DENSITY_MAX));
            }), name, help, "r_dustDensity", v, 0.0, SmokeDustLook::DENSITY_MAX, 0.05);
        rows.display_last(&fog_amount(v));
        rows.reset_by(&fog_amount(d.smoke_dust.density), act(|app, _| app.set_baked_field(|v| v.smoke_dust.density = SmokeDustLook::default().density)));
    }

    /// Fluid Ninja sand: the same parts as `snow_ground_rows`.
    fn sand_rows(&self, rows: &mut Rows, d: &VideoSettings) {
        let (v, d_all, d) = (&self.video.sand, d, &d.sand);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.sand.density = n.clamp(0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX));
            }), "Sand density",
            "How much sand blows past. 100% is the Fluid Ninja sandstorm's rate; the sand ground and clouds are unaffected. With Weather light it also dims the sun.",
            "r_sandDensity", v.density, 0.0, crate::weather::SNOW_FLAKE_DENSITY_MAX, 0.01);
        rows.logarithmic_last();
        rows.display_last(&percent(v.density));
        rows.reset_by(&percent(d.density), act(|app, _| app.set_baked_field(|v| v.sand.density = VideoSettings::default().sand.density)));
        self.flake_strategy_rows(rows);
        self.ground_fog_row(rows, d_all);
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.sand.slope_drift = n.clamp(0.0, crate::ui::SLOPE_DRIFT_MAX));
            }), "Downhill sand drift",
            "How strongly sand drifts downhill on slopes, on top of the wind. Moves the marks in the sand ground. 0% is wind only.",
            "r_sandSlopeDrift", v.slope_drift, 0.0, crate::ui::SLOPE_DRIFT_MAX, 0.05);
        rows.display_last(&percent(v.slope_drift));
        rows.reset_by(&percent(d.slope_drift), act(|app, _| app.set_baked_field(|v| v.sand.slope_drift = VideoSettings::default().sand.slope_drift)));
        self.dust_row(rows, d_all, "Blowing dust",
            "Dust in the air: the drifting puffs of TaystJK's fog weather. 0% is off.");
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.sand.fog = n.clamp(0.0, crate::weather::fog::SNOW_FOG_MAX));
            }), "Override map fog with sand fog",
            "In sand weather, volumetric fog in the sand color replaces all of the map's fog. 0% keeps the map's fog. More blowing sand makes it thicker. Fog mode, strength and color do not apply.",
            "r_sandFog", v.fog, 0.0, crate::weather::fog::SNOW_FOG_MAX, 0.05);
        rows.display_last(&fog_amount(v.fog));
        rows.reset_by(&fog_amount(d.fog), act(|app, _| app.set_baked_field(|v| v.sand.fog = VideoSettings::default().sand.fog)));
        rows.color(act(|app, value| if let Value::Color(rgb) = value {
                app.set_baked_field(|v| v.sand.color = rgb);
                app.publish_ui();
            }), "Sand color",
            "Color of the sand on the ground and in the air: ground fog, blowing dust and sand fog. Trails keep the Fluid Ninja density shading relative to it. Default: the UE demo's sand.",
            "r_sandColor", v.color, &[u::SAND_COLOR_DEFAULT, [0.6, 0.45, 0.28], [0.45, 0.16, 0.07]]);
        rows.reset_by(&crate::ui::color_picker::hex(d.color), act(|app, _| {
            app.set_baked_field(|v| v.sand.color = u::SAND_COLOR_DEFAULT);
            app.publish_ui();
        }));
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.set_baked_field(|v| v.sand.light_strength = n.clamp(0.0, 1.0));
            }), "Sand weather light",
            "How far sand weather shifts the sun and sky toward the colors below. Sand ground, particles and clouds share this light; with relighting Baked or Live the map is relit with it too. 0% keeps the scene's own light.",
            "r_sandLightStrength", v.light_strength, 0.0, 1.0, 0.01);
        rows.display_last(&percent(v.light_strength));
        rows.reset_by(&percent(d.light_strength), act(|app, _| app.set_baked_field(|v| v.sand.light_strength = VideoSettings::default().sand.light_strength)));
        if v.light_strength > 0.0 {
            rows.subsettings(|rows| {
                rows.color(act(|app, value| if let Value::Color(rgb) = value {
                        app.set_baked_field(|v| v.sand.sun_color = rgb);
                        app.publish_ui();
                    }), "Sand sun color",
                    "Sun color in sand weather. Default: the UE Sand level's white sun.",
                    "r_sandSunColor", v.sun_color, &[u::SAND_SUN_COLOR_DEFAULT, [1.0, 0.9, 0.75], [1.0, 0.75, 0.5]]);
                rows.reset_by(&crate::ui::color_picker::hex(d.sun_color), act(|app, _| {
                    app.set_baked_field(|v| v.sand.sun_color = u::SAND_SUN_COLOR_DEFAULT);
                    app.publish_ui();
                }));
                rows.slider(act(|app, value| if let Value::Number(n) = value {
                        app.set_baked_field(|v| v.sand.sun_scale = n.clamp(0.0, 2.0));
                    }), "Sand sun intensity",
                    "Sun brightness in sand weather, relative to the scene's sun.",
                    "r_sandSunScale", v.sun_scale, 0.0, 2.0, 0.01);
                rows.display_last(&percent(v.sun_scale));
                rows.reset_by(&percent(d.sun_scale), act(|app, _| app.set_baked_field(|v| v.sand.sun_scale = VideoSettings::default().sand.sun_scale)));
                rows.color(act(|app, value| if let Value::Color(rgb) = value {
                        app.set_baked_field(|v| v.sand.sky_color = rgb);
                        app.publish_ui();
                    }), "Sand sky color",
                    "Sky light color in sand weather; the sky light keeps its brightness. Default: a sandy tint.",
                    "r_sandSkyColor", v.sky_color, &[u::SAND_SKY_COLOR_DEFAULT, [0.617, 0.651, 0.784], [1.0, 1.0, 1.0]]);
                rows.reset_by(&crate::ui::color_picker::hex(d.sky_color), act(|app, _| {
                    app.set_baked_field(|v| v.sand.sky_color = u::SAND_SKY_COLOR_DEFAULT);
                    app.publish_ui();
                }));
            });
        }
        rows.cvar_switch("Sand ground",
            "Ground open to the sky becomes Fluid Ninja sand in sand weather; it fades softly into the map texture under cover.",
            "r_sandGround", v.ground);
        rows.reset_by(on_off(d.ground), act(|app, _| app.set_baked_field(|v| v.sand.ground = VideoSettings::default().sand.ground)));
        if !v.ground { return; }
        rows.subsettings(|rows| {
            rows.cvar_choice("Sand light",
                "Map light keeps the map's own light. Weather light gives it the sand sky color and dims the sun by the sand amount. Relighting adds its own sun on top.",
                "r_sandWeatherLight", &[("0", "Map light"), ("1", "Weather light")],
                &v.weather_light.to_string());
            rows.reset_by("Weather light", act(|app, _| app.set_baked_field(|v| v.sand.weather_light = 1)));
            if v.weather_light != 0 {
                rows.subsettings(|rows| {
                    rows.slider(act(|app, value| if let Value::Number(n) = value {
                            app.set_baked_field(|v| v.sand.sky_contribution = n.clamp(0.0, 1.0));
                        }), "Sky contribution",
                        "How far Weather light follows the sky light reaching each surface. 100%: rooms keep the map's own light. 0%: the whole map is tinted alike.",
                        "r_sandSkyContribution", v.sky_contribution, 0.0, 1.0, 0.01);
                    rows.display_last(&percent(v.sky_contribution));
                    rows.reset_by(&percent(d.sky_contribution), act(|app, _| app.set_baked_field(|v| v.sand.sky_contribution = VideoSettings::default().sand.sky_contribution)));
                });
            }
        });
    }

    /// Footprints, on the Surface page.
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
