//! Render-time overrides never write cvars or dirty the Studio graphics profile.
use super::App;
use crate::ui::{RainIntensity, VideoSettings};
use jka_studio::environment::{Clip, Property as P, Track, WorldLighting};
use super::settings_page::{CRT_MASKS, CRT_QUALITIES, CRT_REFERENCES, CRT_SCOPES, CRT_STYLES, GLOWS};
use jka_studio::render_studio_lights::StudioEnvironmentKey;

#[derive(Default)]
pub(super) struct EnvironmentUi {
    pub selected: Option<usize>,
    pub solo: Option<Track>,
    pub compare: bool,
    pub clean: bool,
    pub race_start: bool,
    pub looks: bool,
    pub look_drag: Option<usize>,
    pub library: Option<Vec<(String, Vec<Clip>)>>,
    pub look_name: String,
    pub drag: Option<(usize, f64, f64, f64, i8)>,
    pub focus: bool,
    /// A value in the clip inspector is being dragged (Relit shows Live).
    pub live_edit: bool,
}

const UNIT: f32 = crate::ocean::OCEAN_UNITS_PER_METER;

fn light_channel(light: &mut StudioEnvironmentKey, p: P) -> Option<&mut f32> {
    match p {
        P::Sun => Some(&mut light.sun_intensity),
        P::Ambient => Some(&mut light.ambient_intensity),
        _ => {
            for (keys, channels) in [
                (P::SUN_COLOR, &mut light.sun_color),
                (P::FILL_COLOR, &mut light.ambient_color),
                (P::SUN_DIRECTION, &mut light.sun_direction),
            ] {
                if let Some(i) = keys.iter().position(|&key| key == p) {
                    return Some(&mut channels[i]);
                }
            }
            None
        }
    }
}

pub(super) fn read_stage(mut light: StudioEnvironmentKey, p: P) -> Option<f32> {
    light_channel(&mut light, p).copied()
}

fn toward_sun(v: &VideoSettings) -> [f32; 3] {
    let (sy, cy) = v.sun_yaw.to_radians().sin_cos();
    let (sp, cp) = v.sun_pitch.to_radians().sin_cos();
    [cy * cp, sy * cp, sp]
}

pub(super) fn read(v: &VideoSettings, p: P) -> f32 {
    let waves = &v.ocean_settings.blue_water_waves;
    match p {
        P::Sun => v.sun_lighting,
        P::Ambient => v.relight_ambient,
        P::SunR => v.sun_color[0],
        P::SunG => v.sun_color[1],
        P::SunB => v.sun_color[2],
        P::FillR | P::FillG | P::FillB => 1.,
        P::SunX => toward_sun(v)[0],
        P::SunY => toward_sun(v)[1],
        P::SunZ => toward_sun(v)[2],
        P::Shadow => v.sun_shadow_strength,
        P::Hour => v.relight_time,
        P::Cover => v.cloud_coverage,
        P::Moon => v.blue_water_environment.moon_phase,
        P::SunYaw => v.sun_yaw,
        P::SunPitch => v.sun_pitch,
        P::MoonElevation => v.blue_water_environment.moon_elevation,
        P::MoonAzimuth => v.blue_water_environment.moon_azimuth,
        P::SunSize => v.blue_water_environment.sun_size,
        P::MoonSize => v.blue_water_environment.moon_size,
        P::NightSky => v.blue_water_environment.night_sky,
        P::Rain => {
            if v.weather_type == Some(crate::world_effects::WeatherType::Snow) {
                4.
            } else if v.weather_type == Some(crate::world_effects::WeatherType::Sand) {
                5.
            } else if !v.rain {
                0.
            } else {
                match v.rain_intensity {
                    RainIntensity::Light => 1.,
                    RainIntensity::Rain => 2.,
                    RainIntensity::Heavy => 3.,
                }
            }
        }
        P::Wind => v.startup_weather_wind().speed / UNIT,
        P::Gust => v.weather_wind.gust,
        P::WindDirection => v.weather_wind.direction,
        P::Scatter => v.puddle_scatter,
        P::Snow => v.snow_flake_density,
        P::WindVisuals => v.wind_visuals,
        P::Spectrum => v.ocean_settings.blue_water_waves.wind_speed,
        P::Rayleigh => v.blue_water_environment.rayleigh,
        P::Mie => v.blue_water_environment.mie,
        P::ScatterAngle => v.blue_water_environment.mie_g,
        P::Multiple => v.blue_water_environment.multiple,
        P::RainGrade => v.rain_grade,
        P::Height => waves.height,
        P::Chop => waves.choppiness,
        P::Direction => waves.direction,
        P::Length => waves.wavelength,
        P::Foam => v.ocean_settings.foam_gain,
        P::Fog => v.fog_strength,
        P::Haze => v.blue_water_environment.turbidity,
        P::EV => v.color_grade.exposure_ev,
        P::Contrast => v.color_grade.contrast,
        P::Saturation => v.color_grade.saturation,
        P::Vibrance => v.color_grade.vibrance,
        P::Temperature => v.color_grade.temperature,
        P::Tint => v.color_grade.tint,
        P::Shadows => v.color_grade.shadows,
        P::Highlights => v.color_grade.highlights,
        P::Exposure => v.auto_exposure,
        P::Gamma => v.gamma,
        P::Tone => v.tone_mapping,
        P::Lut => crate::ui::ColorLutPreset::all().iter().position(|p| *p == v.color_lut).unwrap_or(0) as f32,
        P::LutStrength => v.color_lut_strength,
        P::SplitStrength => v.split_toning.strength,
        P::SplitBalance => v.split_toning.balance,
        P::ShadowHue => v.split_toning.shadow_hue,
        P::ShadowSaturation => v.split_toning.shadow_saturation,
        P::HighlightHue => v.split_toning.highlight_hue,
        P::HighlightSaturation => v.split_toning.highlight_saturation,
        P::Glow => option_index(&GLOWS, &v.glow),
        P::MotionBlur => v.motion_blur_strength,
        P::Halation => f32::from(u8::from(v.halation)),
        P::Chromatic => v.chromatic_aberration,
        P::Vignette => f32::from(u8::from(v.vignette)),
        P::FilmGrain => v.film_grain_strength,
        P::Infrared => f32::from(v.thermal_vision),
        P::Crt => option_index(&CRT_SCOPES, &v.crt_scope),
        P::CrtStyle => option_index(&CRT_STYLES, &v.crt_style),
        P::CrtReference => option_index(&CRT_REFERENCES, &v.crt_reference),
        P::CrtQuality => option_index(&CRT_QUALITIES, &v.crt_quality),
        P::CrtMask => option_index(&CRT_MASKS, &v.crt_mask),
        P::CrtScanline => v.crt_scanline,
        P::CrtSharpness => v.crt_sharpness,
        P::CrtMaskStrength => v.crt_mask_intensity,
        P::CrtCurvature => v.crt_curvature,
        P::CrtCorner => v.crt_corner,
    }
}

/// A discrete property's value is its option's index in the Post page's list.
fn option_index<T: PartialEq>(options: &[T], value: &T) -> f32 {
    options.iter().position(|o| o == value).unwrap_or(0) as f32
}

fn option_at<T: Copy>(options: &[T], x: f32) -> Option<T> {
    options.get(x.round().max(0.) as usize).copied()
}

impl App {
    fn studio_active_environment(&self, time: f64) -> impl Iterator<Item = (&Clip, f32)> {
        let s = &self.render_studio;
        let preview = s.export.is_none() && s.still.is_none() && s.dm26_capture.is_none();
        s.timeline.environment.iter().filter_map(move |c| {
            if preview && (s.env_ui.compare || s.env_ui.solo.is_some_and(|t| t != c.track)) {
                return None;
            }
            let w = c.weight(time);
            (w > 0.).then_some((c, w))
        })
    }

    // A BSP stage normally uses the map's entity lighting. Only substitute
    // the character rig when a Lighting clip actually authors its channels.
    pub(super) fn studio_actor_lighting_active(&self, time: f64) -> bool {
        self.studio_active_environment(time).any(|(clip, _)| {
            clip.track == Track::Lighting && clip.curves.iter().any(|c| c.property != P::Shadow)
        })
    }

    pub(super) fn studio_scene_light(
        &self,
        time: f64,
    ) -> jka_studio::render_studio_lights::StudioEnvironmentKey {
        let tl = &self.render_studio.timeline;
        // Version 16 projects may already have animated stage lighting.
        // Preserve it underneath the sparse Environment overrides.
        let mut light = tl.scene_lighting.sample(
            time,
            tl.interpolation != super::render_studio_timeline::StudioInterpolation::Linear,
        );
        for (clip, w) in self.studio_active_environment(time) {
            for c in &clip.curves {
                let Some(dest) = light_channel(&mut light, c.property) else {
                    continue;
                };
                *dest += (c.sample(clip.local(time)) - *dest) * w;
            }
        }
        // Opposite keys can interpolate through zero. Never normalize a zero vector in the shader.
        if glam::Vec3::from_array(light.sun_direction).length_squared() < 1e-6 {
            light.sun_direction = StudioEnvironmentKey::default().sun_direction;
        }
        light
    }

    /// Settings the Studio menu hides because the timeline owns them (see
    /// `settings_page::studio::placement`) start every frame at their shipped
    /// defaults. Neither the Studio profile nor gameplay settings leak in;
    /// only Environment clips change them.
    fn studio_owned_defaults(&self, v: &mut VideoSettings) {
        let d = VideoSettings::default();
        // Sky page, except Sky mode (backend, fast sky, fractal), which stays
        // a profile choice. The relighting switch is decided per frame later.
        super::egui_settings::reset_sky_look(v, self.map_sun_editor_values());
        v.relighting_mode = d.relighting_mode;
        v.environment_mode = d.environment_mode;
        v.relight_sky_color = d.relight_sky_color;
        v.relight_sky_color_mode = d.relight_sky_color_mode;
        v.sky_world_lighting_strength = d.sky_world_lighting_strength;
        v.baked_sun_aa = d.baked_sun_aa;
        v.baked_sun_angular_diameter = d.baked_sun_angular_diameter;
        v.baked_moon_angular_diameter = d.baked_moon_angular_diameter;
        v.baked_sun_cache = d.baked_sun_cache;
        v.sun_receiver_normals = d.sun_receiver_normals;
        v.sun_terminator = d.sun_terminator;
        // Lighting track rows (sun strength is part of the Sky look above).
        v.relight_ambient = d.relight_ambient;
        v.relight_ambient_auto = d.relight_ambient_auto;
        v.sun_shadow_strength = d.sun_shadow_strength;
        // Clouds: coverage only.
        v.cloud_coverage = d.cloud_coverage;
        v.blue_water_environment.ponlai_cloud_cover = d.blue_water_environment.ponlai_cloud_cover;
        // Weather page, all of it ("Map authored" by default).
        v.weather_type = d.weather_type;
        v.rain = d.rain;
        v.rain_intensity = d.rain_intensity;
        v.weather_wind = d.weather_wind;
        v.weather_wind_custom = d.weather_wind_custom;
        v.wind_visuals = d.wind_visuals;
        v.rain_glass = d.rain_glass;
        v.rain_surface_beads = d.rain_surface_beads;
        v.rain_splash = d.rain_splash;
        v.rain_water_ripples = d.rain_water_ripples;
        v.rain_grade = d.rain_grade;
        v.puddle_quality = d.puddle_quality;
        v.puddle_scatter = d.puddle_scatter;
        v.snow_cloud_color = d.snow_cloud_color;
        v.acid_rain_color = d.acid_rain_color;
        v.rain_weather_light = d.rain_weather_light;
        v.rain_light_grid = d.rain_light_grid;
        v.rain_streaks = d.rain_streaks;
        v.rain_fog = d.rain_fog;
        v.acid_rain_fog = d.acid_rain_fog;
        v.acid_rain_fumes = d.acid_rain_fumes;
        v.thunderstorm = d.thunderstorm;
        v.tornado = d.tornado;
        v.tornado_look = d.tornado_look;
        v.lightning_rate = d.lightning_rate;
        v.lightning_distance = d.lightning_distance;
        v.lightning_flash = d.lightning_flash;
        v.snow_flake_batch = d.snow_flake_batch;
        v.snow_flake_density = d.snow_flake_density;
        v.snow_ground = d.snow_ground;
        v.snow_ground_color = d.snow_ground_color;
        v.snow_weather_light = d.snow_weather_light;
        v.snow_sky_contribution = d.snow_sky_contribution;
        v.snow_fog = d.snow_fog;
        v.snow_light_strength = d.snow_light_strength;
        v.snow_slope_drift = d.snow_slope_drift;
        v.snow_melt = d.snow_melt;
        v.snow_sky_color = d.snow_sky_color;
        v.snow_sun_color = d.snow_sun_color;
        v.snow_sun_scale = d.snow_sun_scale;
        v.ground_fog = d.ground_fog;
        v.smoke_dust = d.smoke_dust;
        v.sand = d.sand;
        v.fog_mode = d.fog_mode;
        v.fog_strength = d.fog_strength;
        v.fog_color_custom = d.fog_color_custom;
        v.fog_color = d.fog_color;
        v.footprints = d.footprints;
        v.blue_water_environment.aerial_perspective = d.blue_water_environment.aerial_perspective;
        // Ocean: the wave look only; quality stays in the profile.
        let (waves, default_waves) = (&mut v.ocean_settings.blue_water_waves, &d.ocean_settings.blue_water_waves);
        waves.height = default_waves.height;
        waves.direction = default_waves.direction;
        waves.wavelength = default_waves.wavelength;
        waves.choppiness = default_waves.choppiness;
        waves.wind_speed = default_waves.wind_speed;
        v.ocean_settings.foam_gain = d.ocean_settings.foam_gain;
        // Color grade.
        v.color_grade = d.color_grade;
        v.gamma = d.gamma;
        v.tone_mapping = d.tone_mapping;
        v.auto_exposure = d.auto_exposure;
        // Post processing page, except depth of field: the Studio camera
        // lens owns that, and Studio scenes switch the game's DoF off.
        v.color_lut = d.color_lut;
        v.color_lut_strength = d.color_lut_strength;
        v.split_toning = d.split_toning;
        v.glow = d.glow;
        v.motion_blur_strength = d.motion_blur_strength;
        v.halation = d.halation;
        v.chromatic_aberration = d.chromatic_aberration;
        v.vignette = d.vignette;
        v.film_grain_strength = d.film_grain_strength;
        v.thermal_vision = d.thermal_vision;
        v.crt_scope = d.crt_scope;
        v.crt_style = d.crt_style;
        v.crt_reference = d.crt_reference;
        v.crt_quality = d.crt_quality;
        v.crt_mask = d.crt_mask;
        v.crt_scanline = d.crt_scanline;
        v.crt_sharpness = d.crt_sharpness;
        v.crt_mask_intensity = d.crt_mask_intensity;
        v.crt_curvature = d.crt_curvature;
        v.crt_corner = d.crt_corner;
    }

    pub(super) fn studio_scene_video(&self, time: f64) -> VideoSettings {
        let mut v = self.video;
        v.wireframe_mask = 0;
        v.shader_complexity = false;
        v.draw_triggers = false;
        v.draw_clip_brushes = false;
        v.draw_slicks = false;
        v.blue_sky_diag = 0;
        v.contact_shadow_debug = 0;
        v.ssr_debug = 0;
        v.reflection_debug = false;
        v.dynamic_light_debug = false;
        v.material_map_debug = 0;
        v.tinted_glass_debug = 0;
        v.blue_water_environment.cloud_debug = 0;
        self.studio_owned_defaults(&mut v);
        let mut direction = None;
        let mut sun_angles: [Option<f32>; 2] = [None; 2];
        let mut custom_sun_color = false;
        // World lighting is decided once for the frame, never per curve.
        // A Sky clip chooses Off or Relit (later clips win, switching at the
        // fade midpoint); a relighting property also asks for Relit.
        let mut world: Option<WorldLighting> = None;
        let mut animated = false;
        for (clip, w) in self.studio_active_environment(time) {
            if clip.track == Track::Sky && w >= 0.5 {
                world = Some(clip.world);
            }
            if clip.curves.iter().any(|c| c.property.relights()) {
                world.get_or_insert(WorldLighting::Relit);
                // Whole-clip rule: Live for the entire span of a clip whose
                // lighting moves, so a shot never pops from Baked to Live.
                animated |= clip.animates_world();
            }
        }
        for (clip, w) in self.studio_active_environment(time) {
            for c in &clip.curves {
                if matches!(c.property, P::Wind | P::Gust | P::WindDirection)
                    && !v.weather_wind_custom
                {
                    v.weather_wind = v.startup_weather_wind();
                    v.weather_wind_custom = true;
                }
                // Choices (weather, LUT, CRT...) switch at a fade's midpoint.
                if c.property.discrete() && w < 0.5 {
                    continue;
                }
                let base = read(&v, c.property);
                let sample = c.sample(clip.local(time));
                let x = if c.property.discrete() {
                    sample
                } else {
                    base + (sample - base) * w
                };
                match c.property {
                    P::Hour => {
                        v.relight_time = x;
                        v.relight_match_system_time = false;
                        v.sky_sun_custom = true;
                        v.relight_sun_color_mode = 0;
                        (v.sun_yaw, v.sun_pitch, v.sun_intensity) =
                            self.automatic_relighting_sun(x);
                    }
                    P::SunR | P::SunG | P::SunB => {
                        let i = P::SUN_COLOR.iter().position(|&p| p == c.property).unwrap();
                        v.sun_color[i] = x;
                        custom_sun_color = true;
                    }
                    P::SunX | P::SunY | P::SunZ => {
                        let i = P::SUN_DIRECTION
                            .iter()
                            .position(|&p| p == c.property)
                            .unwrap();
                        let d = direction.get_or_insert_with(|| toward_sun(&v));
                        d[i] += (sample - d[i]) * w;
                    }
                    // The BSP ambient setting is scalar. Fill tint is for actors.
                    P::FillR | P::FillG | P::FillB => {}
                    P::Sun => v.sun_lighting = x,
                    P::Ambient => {
                        v.relight_ambient_auto = false;
                        v.relight_ambient = x;
                    }
                    P::Shadow => v.sun_shadow_strength = x,
                    P::Cover => {
                        v.clouds = true;
                        v.cloud_coverage = x;
                        let sky = &mut v.blue_water_environment;
                        sky.ponlai_cloud_cover[sky.ponlai_weather.min(6) as usize] = x;
                    }
                    P::Moon => v.blue_water_environment.moon_phase = x,
                    P::SunYaw => sun_angles[0] = Some(x.rem_euclid(360.)),
                    P::SunPitch => sun_angles[1] = Some(x),
                    P::MoonElevation | P::MoonAzimuth => {
                        // Like the Sky page: the untouched axis starts from
                        // the automatic moon, then both stay as set.
                        if !v.blue_water_environment.moon_custom {
                            let (elevation, azimuth) = self.automatic_moon_for(&v);
                            let s = &mut v.blue_water_environment;
                            (s.moon_elevation, s.moon_azimuth, s.moon_custom) = (elevation, azimuth, true);
                        }
                        let s = &mut v.blue_water_environment;
                        if c.property == P::MoonElevation { s.moon_elevation = x } else { s.moon_azimuth = x.rem_euclid(360.) }
                    }
                    P::SunSize => v.blue_water_environment.sun_size = x,
                    P::MoonSize => v.blue_water_environment.moon_size = x,
                    P::NightSky => v.blue_water_environment.night_sky = x,
                    P::Rain => {
                        use crate::world_effects::WeatherType;
                        v.weather_type = Some(match x.round() as i32 {
                            1 => WeatherType::LightRain,
                            2 => WeatherType::Rain,
                            3 => WeatherType::HeavyRain,
                            4 => WeatherType::Snow,
                            5 => WeatherType::Sand,
                            _ => WeatherType::Clear,
                        });
                        v.rain = (0.5..3.5).contains(&x);
                        v.rain_intensity = if x < 1.5 {
                            RainIntensity::Light
                        } else if x < 2.5 {
                            RainIntensity::Rain
                        } else {
                            RainIntensity::Heavy
                        };
                    }
                    P::Wind => {
                        v.weather_wind_custom = true;
                        v.weather_wind.speed = x * UNIT;
                    }
                    P::Gust => v.weather_wind.gust = x,
                    P::WindDirection => v.weather_wind.direction = x,
                    P::Scatter => v.puddle_scatter = x,
                    P::Snow => v.snow_flake_density = x,
                    P::WindVisuals => v.wind_visuals = x,
                    P::Spectrum => v.ocean_settings.blue_water_waves.wind_speed = x,
                    P::Rayleigh => v.blue_water_environment.rayleigh = x,
                    P::Mie => v.blue_water_environment.mie = x,
                    P::ScatterAngle => v.blue_water_environment.mie_g = x,
                    P::Multiple => v.blue_water_environment.multiple = x,
                    P::RainGrade => v.rain_grade = x,
                    P::Height => v.ocean_settings.blue_water_waves.height = x,
                    P::Chop => v.ocean_settings.blue_water_waves.choppiness = x,
                    P::Direction => v.ocean_settings.blue_water_waves.direction = x,
                    P::Length => v.ocean_settings.blue_water_waves.wavelength = x,
                    P::Foam => v.ocean_settings.foam_gain = x,
                    P::Fog => {
                        v.fog_strength = x;
                        if v.fog_mode == crate::ui::FogMode::Off {
                            v.fog_mode = crate::ui::FogMode::Volumetric;
                        }
                    }
                    P::Haze => v.blue_water_environment.turbidity = x,
                    P::EV => v.color_grade.exposure_ev = x,
                    P::Contrast => v.color_grade.contrast = x,
                    P::Saturation => v.color_grade.saturation = x,
                    P::Vibrance => v.color_grade.vibrance = x,
                    P::Temperature => v.color_grade.temperature = x,
                    P::Tint => v.color_grade.tint = x,
                    P::Shadows => v.color_grade.shadows = x,
                    P::Highlights => v.color_grade.highlights = x,
                    P::Exposure => v.auto_exposure = x,
                    P::Gamma => v.gamma = x,
                    P::Tone => v.tone_mapping = x,
                    P::Lut => {
                        if let Some(preset) = crate::ui::ColorLutPreset::all().get(x.round().max(0.) as usize) {
                            v.color_lut = *preset;
                        }
                    }
                    P::LutStrength => v.color_lut_strength = x,
                    P::SplitStrength => v.split_toning.strength = x,
                    P::SplitBalance => v.split_toning.balance = x,
                    P::ShadowHue => v.split_toning.shadow_hue = x,
                    P::ShadowSaturation => v.split_toning.shadow_saturation = x,
                    P::HighlightHue => v.split_toning.highlight_hue = x,
                    P::HighlightSaturation => v.split_toning.highlight_saturation = x,
                    P::Glow => if let Some(glow) = option_at(&GLOWS, x) { v.glow = glow },
                    P::MotionBlur => v.motion_blur_strength = x,
                    P::Halation => v.halation = x >= 0.5,
                    P::Chromatic => v.chromatic_aberration = x,
                    P::Vignette => v.vignette = x >= 0.5,
                    P::FilmGrain => v.film_grain_strength = x,
                    P::Infrared => v.thermal_vision = x.round().clamp(0., 6.) as u8,
                    P::Crt => if let Some(scope) = option_at(&CRT_SCOPES, x) { v.crt_scope = scope },
                    P::CrtStyle => if let Some(style) = option_at(&CRT_STYLES, x) { v.crt_style = style },
                    P::CrtReference => if let Some(r) = option_at(&CRT_REFERENCES, x) { v.crt_reference = r },
                    P::CrtQuality => if let Some(q) = option_at(&CRT_QUALITIES, x) { v.crt_quality = q },
                    P::CrtMask => if let Some(mask) = option_at(&CRT_MASKS, x) { v.crt_mask = mask },
                    P::CrtScanline => v.crt_scanline = x,
                    P::CrtSharpness => v.crt_sharpness = x,
                    P::CrtMaskStrength => v.crt_mask_intensity = x,
                    P::CrtCurvature => v.crt_curvature = x,
                    P::CrtCorner => v.crt_corner = x,
                }
            }
        }
        // Sky sun angles replace the time-of-day arc; a Lighting sun
        // direction (below) is more explicit still and wins over both.
        if sun_angles.iter().any(Option::is_some) {
            if let Some(yaw) = sun_angles[0] { v.sun_yaw = yaw; }
            if let Some(pitch) = sun_angles[1] { v.sun_pitch = pitch; }
            v.sun_time_locks &= !(VideoSettings::SUN_LOCK_YAW | VideoSettings::SUN_LOCK_PITCH);
            v.sky_sun_custom = true;
            if v.relight_sun_color_mode == 1 {
                v.relight_sun_color_mode = 0;
            }
        }
        // Explicit lighting controls take precedence over the Sky time arc,
        // regardless of which track was added first.
        if let Some(d) = direction.and_then(|d| glam::Vec3::from_array(d).try_normalize()) {
            v.sun_yaw = d.y.atan2(d.x).to_degrees().rem_euclid(360.);
            v.sun_pitch = d.z.clamp(-1., 1.).asin().to_degrees();
            v.sky_sun_custom = true;
            if v.relight_sun_color_mode == 1 {
                v.relight_sun_color_mode = 0;
            }
        }
        if custom_sun_color {
            v.relight_sun_color_mode = 2;
            v.sky_sun_custom = true;
        }
        match world {
            // Relighting is opt-in on the timeline: without a Sky clip or a
            // relighting property, the map keeps its own lighting.
            None | Some(WorldLighting::Off) => v.sun_override = false,
            Some(WorldLighting::Relit) => {
                let s = &self.render_studio;
                // Dragging an inspector value shows Live; releasing it bakes.
                let editing = s.export.is_none() && s.still.is_none() && s.dm26_capture.is_none()
                    && s.env_ui.live_edit
                    && self.egui_ctx.input(|i| i.pointer.primary_down());
                let live = animated || editing;
                v.sun_override = true;
                v.environment_mode = u8::from(live);
                v.relighting_mode = v.enabled_relighting_mode();
            }
        }
        v
    }
}
