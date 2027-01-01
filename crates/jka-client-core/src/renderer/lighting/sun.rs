//! Lighting sun.
use crate::renderer::{
    Camera, DirectionalSun, EntityAmbientLightingMode, EntitySunRelight, Renderer, Vec3,
    FALLBACK_SUN_COLOR, FALLBACK_SUN_DIRECTION, FALLBACK_SUN_INTENSITY,
};

/// Overcast approximation for the relit (not the authored) sun. Coverage is
/// quantized to the Cloud UI's 5% increments so moving the slider cannot queue
/// a fresh multi-ray lightmap bake for every sub-pixel input change. The residual
/// 8% represents weak directional light penetrating a fully overcast sky; the
/// authored indirect light remains the diffuse sky fill.
pub(in crate::renderer) fn overcast_direct_fraction(coverage_steps: u8) -> f32 {
    let coverage = f32::from(coverage_steps.min(20)) / 20.0;
    1.0 - 0.92 * coverage.powf(1.35)
}

/// What the hour, the clouds and falling rain, snow or sand leave of the map's own ambient and minimum light.
/// The hour is the day/night ratio that the relit lightmaps take (`sky_gain_calibrated` mode 2), never above 1.
/// Its night level is kept in any weather, so rooms with no other light stay readable. Clouds follow Kasten and
/// Czeplak's daylight by cloud cover; the particles' part is the one the rain takes from the light grid.
fn authored_fill_fraction(toward_sun_y: f32, authored_sun_y: f32, cloud_cover: f32, weather_cut: f32) -> f32 {
    const NIGHT: f32 = 0.15;
    const STEPS: f32 = 128.0; // A moving clock rewrites the lightmap for changes that can be seen only.
    let level = |y: f32| {
        let t = ((y + 0.10) / 0.30).clamp(0.0, 1.0);
        0.10 + 0.90 * t * t * (3.0 - 2.0 * t)
    };
    let hour = (level(toward_sun_y) / level(authored_sun_y)).clamp(NIGHT, 1.0);
    let weather = (1.0 - 0.75 * cloud_cover.clamp(0.0, 1.0).powf(3.4)) * (1.0 - 0.6 * weather_cut.clamp(0.0, 1.0));
    ((NIGHT + (hour - NIGHT) * weather) * STEPS).round() / STEPS
}

/// Positive Y means the sunlight travels downward from below the horizon.
/// Twilight starts shortly before sunset and reaches full darkness ~10 degrees
/// below the horizon. Using the existing celestial direction keeps manual time,
/// locked axes and system-time sampling on exactly the same schedule.
pub(in crate::renderer) fn vanilla_sky_night_fraction(sun_travel_y: f32) -> f32 {
    let t = ((sun_travel_y + 0.04) / 0.22).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How strongly the sky lights falling rain and snow, 1 in daylight. `sky_peak`
/// is the brightest linear channel of the skybox average. In stock JKA it is
/// 0.17 or more for day skies and 0.04 or less for night skies, where the haze
/// follows the sky (3x: the haze colour is about a third to a half grey).
/// `night` is the relit night fraction; its gain is the luminance of the vanilla
/// sky's 0.0125/0.01875/0.03 night tone.
fn sky_air_light(sky_peak: Option<f32>, night: f32) -> f32 {
    const NIGHT_GAIN: f32 = 0.0182;
    let sky = sky_peak.map_or(1.0, |peak| {
        let t = ((peak - 0.04) / 0.06).clamp(0.0, 1.0);
        let day = t * t * (3.0 - 2.0 * t);
        let dark = (3.0 * peak).clamp(0.0, 1.0);
        dark + (1.0 - dark) * day
    });
    (sky * (1.0 + (NIGHT_GAIN - 1.0) * night)).max(0.01)
}

impl Renderer {
    /// How far the night has come, 0 in daylight to 1: by the sun, or on a stock
    /// sky by how dark its picture is (`sky_air_light`'s limits). 0 without a sky.
    pub(in crate::renderer) fn night_darkness(&self) -> f32 {
        let Some(world) = self.world.as_ref() else { return 0.0 };
        if self.sun_override || self.sky_backend != 0 {
            return vanilla_sky_night_fraction(self.active_sun().direction[1]);
        }
        if world.primary_skybox.is_none() { return 0.0; }
        let peak = world.sky_average.into_iter().fold(0.0, f32::max);
        let t = ((peak - 0.04) / 0.06).clamp(0.0, 1.0);
        1.0 - t * t * (3.0 - 2.0 * t)
    }

    /// Brightness of outdoor weather fog, following the displayed sky.
    pub(in crate::renderer) fn precipitation_air_light(&self) -> f32 {
        let night = if self.sun_override || self.sky_backend != 0 {
            vanilla_sky_night_fraction(self.active_sun().direction[1])
        } else {
            0.0
        };
        let skybox = self.world.as_ref()
            .filter(|world| self.sky_backend == 0 && world.primary_skybox.is_some())
            .map(|world| world.sky_average.into_iter().fold(0.0, f32::max));
        sky_air_light(skybox, night)
    }

    /// r_fastsky flat color with the same night tone as the vanilla sky shader
    /// (`vanilla_sky_night_tone` in bsp*.wgsl: 35% desaturation, then the
    /// 0.0125/0.01875/0.03 gain at full night). Keep the constants identical.
    /// Gated on Relight world only: fastsky wins over the selected sky, so
    /// `sky_backend` is irrelevant here. Plain clear-color math, no extra pass.
    pub(in crate::renderer) fn fast_sky_clear(&self) -> wgpu::Color {
        let color = crate::renderer::fast_sky_clear_color(self.fast_sky);
        if !self.sun_override {
            return color;
        }
        let night = vanilla_sky_night_fraction(self.active_sun().direction[1]);
        if night <= 0.0 {
            return color;
        }
        let luminance = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
        let night = f64::from(night);
        let tone = |c: f64, gain: f64| {
            (c + (luminance - c) * night * 0.35) * (1.0 + (gain - 1.0) * night)
        };
        wgpu::Color {
            r: tone(color.r, 0.0125),
            g: tone(color.g, 0.01875),
            b: tone(color.b, 0.03),
            a: color.a,
        }
    }

    /// This affects authored vanilla sky only while Relight world is enabled.
    /// With relighting off, JKA sky retains its authored RGB output.
    pub(in crate::renderer) fn vanilla_sky_night_strength(&self) -> f32 {
        if self.sky_backend != 0 || !self.sun_override {
            return 0.0;
        }
        vanilla_sky_night_fraction(self.active_sun().direction[1])
    }

    /// r_skyWorldGainMode inputs shared by every Blue Water world-gain consumer:
    /// [mode, authored toward-sun Y, 1, 0]. The reference is the BSP's own baked
    /// sun (q3map_sun, else the shadow-detected direction, which is searched for
    /// automatically). While that is pending or rejected, assume a daytime map
    /// (60 degrees) rather than leaving the gain flat.
    pub(in crate::renderer) fn sky_gain_calibration(&self) -> [f32; 4] {
        let reference = self.world.as_ref().filter(|world| !world.source_map)
            .and_then(|world| world.sun_bake.baked_direction())
            .map(|sun| -Vec3::from_array(sun.direction).normalize_or_zero().y)
            .filter(|y| y.is_finite());
        let direction_known = self.world.as_ref().filter(|world| !world.source_map)
            .and_then(|world| world.sun_bake.baked_direction())
            .is_some_and(|sun| Vec3::from_array(sun.direction).length_squared() > 1e-6);
        let reference = reference.filter(|_| direction_known);
        const ASSUMED_DAY_TOWARD_SUN_Y: f32 = 0.866;
        [f32::from(self.sky_world_gain_mode.min(2)),
            reference.unwrap_or(ASSUMED_DAY_TOWARD_SUN_Y), 1.0,
            1.0]
    }

    /// Only relit BSPs inherit volumetric cloud coverage. Ordinary JKA
    /// lightmaps/CSM retain their previous lighting without this feature.
    pub(in crate::renderer) fn relight_cloud_coverage_steps(&self) -> u8 {
        if self.sun_override {
            (self.overlay_cloud_cover() * 20.0).round() as u8
        } else {
            0
        }
    }

    /// What clouds and falling snow or sand leave of the relit direct light. The one place
    /// the relit sun is dimmed, so baked, live and model light agree.
    pub(in crate::renderer) fn relight_direct_fraction(&self) -> f32 {
        overcast_direct_fraction(self.relight_cloud_coverage_steps()) * self.relight_weather_fraction()
    }

    /// The same for the sea and the rivers, whether or not the map is relit.
    pub(in crate::renderer) fn water_direct_fraction(&self) -> f32 {
        overcast_direct_fraction((self.overlay_cloud_cover() * 20.0).round() as u8) * self.relight_weather_fraction()
    }

    /// What multiplies the map's own ambient now: `authored_fill_fraction` and, in Live, the hue of Weather light
    /// (sand, snow, rain, acid rain) as far as the particles go. Baked takes that hue per receiver when it composes.
    pub(in crate::renderer) fn relight_fill(&self) -> [f32; 3] {
        if !self.sun_override { return [1.0; 3]; }
        let cut = self.weather_sun_cut();
        let level = authored_fill_fraction(-self.active_sun().direction[1], self.sky_gain_calibration()[1],
            f32::from(self.relight_cloud_coverage_steps()) / 20.0, cut);
        let hue = self.entity_weather_light().filter(|_| cut > 0.0 && self.fully_realtime_world())
            .map_or([1.0; 3], |light| light.hue);
        hue.map(|c| level * (1.0 + (c - 1.0) * cut))
    }

    /// What Weather light (`r_snowWeatherLight`, `r_sandWeatherLight`) leaves of the relit direct light.
    pub(in crate::renderer) fn relight_weather_fraction(&self) -> f32 {
        if self.sun_override { 1.0 - self.weather_sun_cut() } else { 1.0 }
    }

    /// No original RGB survives a zero residual contribution. Keep diagnostic
    /// views available, and leave authored direction recovery for sky gain alone.
    pub(in crate::renderer) fn authored_sun_removal_needed(&self) -> bool {
        self.baked_indirect_scale > 0.0 || self.baked_sun_debug_mode != 0
            || self.lightmap_signal != 0
    }

    /// Preserve the user's subtraction setting as a minimum. A cloud-covered
    /// relit sky cannot retain the hard, authored sunlight that was baked under
    /// clear conditions; remove progressively more of that original direct sun
    /// before adding the soft replacement. Do not mutate the archived cvar.
    pub(in crate::renderer) fn effective_baked_sun_removal(&self) -> f32 {
        if !self.authored_sun_removal_needed() { return 0.0; }
        if self.baked_sun_removal_contour {
            return self.world.as_ref().and_then(|world| world.sun_bake.contour_masks.as_ref()).map_or(0.0, |_| super::original_sun::CONTOUR_MASK_SCALE);
        }
        if self.baked_sun_removal_auto {
            // Pending or low-confidence calibration must not guess: preserve the BSP.
            return self.world.as_ref().and_then(|world| world.sun_bake.auto_strength).unwrap_or(0.0);
        }
        // Live keeps no baked sun cache and never takes the authored sun out.
        let clouds = if self.baked_sun_cache { self.relight_cloud_coverage_steps() } else { 0 };
        self.baked_sun_removal.max(f32::from(clouds) / 20.0)
    }

    /// Feeds the sun-to-head beam shown while the sun angles are edited. The head
    /// is the local player's eye (actor origin + JKA standing view height); the
    /// camera stands in when there is no local player (demos, free camera).
    pub(in crate::renderer) fn update_sun_ray_preview(
        &mut self,
        camera: &Camera,
        player_position: Option<Vec3>,
    ) {
        if !self.debug_volumes.sun_ray_enabled {
            return;
        }
        const STANDING_VIEW_HEIGHT: f32 = 36.0;
        let head = player_position
            .map(|origin| origin + Vec3::Y * STANDING_VIEW_HEIGHT)
            .unwrap_or(camera.position);
        let sun = if self.debug_volumes.sun_ray_authored {
            self.world
                .as_ref()
                .and_then(|world| world.sun_bake.baked_direction())
                .unwrap_or_else(|| self.active_sun())
        } else {
            self.active_sun()
        };
        let light_direction = Vec3::from_array(sun.direction);
        self.debug_volumes.update_sun_ray(
            &self.device,
            &self.queue,
            head,
            light_direction,
            camera.position,
            sun.color,
        );
    }

    /// Visual/atmospheric sun may be customized without touching the BSP's
    /// authored world light and its shadow/ambient reconstruction.
    pub(in crate::renderer) fn active_sun(&self) -> DirectionalSun {
        if self.sun_override || self.sky_sun_custom || self.relight_sun_color_mode == 2 {
            let mut sun = DirectionalSun::from_q3_angles(
                self.resolved_sun_color(),
                self.sun_intensity,
                self.sun_yaw,
                self.sun_pitch,
            );
            // Closed Sky padlocks (nothing customized the sun) and Authored are
            // the map's sun: q3map_sun, else the one detected in its lightmaps.
            if (self.relight_sun_color_mode == 1 || !self.sky_sun_custom) && self.world.is_some() {
                let map = self.authored_sun();
                sun.direction = map.direction;
                sun.intensity = map.intensity;
            }
            return sun;
        }
        self.authored_sun()
    }

    /// The player placed the sun, by hour or by hand: its strength is the one above the air. The map's own sun
    /// (else) is as strong as its author lit the ground.
    fn sun_above_air(&self) -> bool { self.sky_sun_custom && self.relight_sun_color_mode != 1 }

    /// The one rule for how strong a sun of this height and hue is on the ground, whatever sky draws it.
    fn sun_through_air(sun: &DirectionalSun) -> f32 {
        crate::renderer::environment::ponlai::day_curve::sun_at_sea(f64::from(-sun.direction[1]), sun.color.map(f64::from))
    }

    /// `direction` is light travel, so positive Y is below the horizon. Fades across it instead of popping.
    fn sun_risen(sun: &DirectionalSun) -> f32 { (-sun.direction[1] / 0.035).clamp(0.0, 1.0) }

    /// `active_sun` as it reaches the ground, for what is not lit by the relit sun: rain, fog, spray, grass.
    pub(in crate::renderer) fn ground_sun(&self) -> DirectionalSun {
        let mut sun = self.active_sun();
        if self.sun_above_air() { sun.intensity *= Self::sun_risen(&sun) * Self::sun_through_air(&sun); }
        sun
    }

    /// The one sun color (visual and lighting), by r_relightSunColorMode:
    /// Authored = the map's q3map_sun hue (and position, in `active_sun`), Custom = r_sunColor. Automatic is
    /// the map hue while the map keeps its own light under its own sky; the atmosphere takes r_sunColor as its
    /// input and tints illumination in `relit_sun`. No map sun -> r_sunColor.
    pub(in crate::renderer) fn resolved_sun_color(&self) -> [f32; 3] {
        let authored = self.world.as_ref().and_then(|w| w.sun).map(|s| {
            let peak = s.color.into_iter().fold(0.0f32, f32::max);
            if peak > 1e-6 { s.color.map(|c| (c / peak).clamp(0.0, 1.0)) } else { [1.0; 3] }
        });
        match self.relight_sun_color_mode {
            1 => authored.unwrap_or(self.sun_color),
            0 if self.sky_backend == 0 && !self.atmosphere_lights_world() => authored.unwrap_or(self.sun_color),
            _ => self.sun_color,
        }
    }

    /// Original map sun for world lighting when Relight world is disabled. A
    /// map without one takes the direction detected in its lightmap shadows, so
    /// the sky and the character shadows show the same sun.
    pub(in crate::renderer) fn authored_sun(&self) -> DirectionalSun {
        let world = self.world.as_ref();
        world
            .and_then(|world| world.sun)
            .unwrap_or_else(|| DirectionalSun {
                direction: world
                    .and_then(|world| world.sun_bake.shadow_direction())
                    .map_or(FALLBACK_SUN_DIRECTION, |sun| sun.direction),
                color: FALLBACK_SUN_COLOR,
                intensity: FALLBACK_SUN_INTENSITY,
            })
    }

    /// The installed Ponlai snapshot already computed upstream's atmospheric
    /// key hue. Keep the host intensity, direction, and horizon fade unchanged.
    pub(in crate::renderer) fn ponlai_solar_tint(&self, sun: &mut DirectionalSun) {
        if (self.sky_backend != 2 && !self.atmosphere_lights_world()) || sun.direction[1] >= 0.0 { return; }
        if let Some(light) = self.ponlai_relight.light().filter(|light| !light.night) {
            sun.color = light.color.to_array();
        }
    }

    /// Keep the editor's authored sun for the atmosphere and GUI, but stop
    /// injecting real-time sunlight into the BSP after it sets. This does not
    /// alter the map's baked lightmap (which requires baked-sun removal).
    pub(in crate::renderer) fn relit_sun(&self) -> DirectionalSun {
        let mut sun = if self.sun_override { self.active_sun() } else { self.authored_sun() };
        if self.sun_override {
            sun.intensity *= Self::sun_risen(&sun) * self.sun_light_scale;
            // active_sun already carries the resolved color. Automatic lights
            // with the atmosphere's solar hue, whichever skybox is drawn.
            let atmosphere = self.atmosphere_lights_world();
            if self.relight_sun_color_mode == 0 && atmosphere {
                if let Some(light) = self.ponlai_relight.light().filter(|l| !l.night) {
                    sun.color = light.color.to_array();
                }
            }
            let peak = sun.color.into_iter().fold(0.0f32, f32::max);
            if peak > 1e-8 { sun.color = sun.color.map(|c| c.max(0.0) / peak); }
            // The hue alone made a sun at the horizon as strong as at noon: the air dims it too. The atmosphere takes the
            // map's own sun through its air as well (`PonlaiRelight::fill`), and adds its weather's haze.
            if self.sun_above_air() || atmosphere { sun.intensity *= Self::sun_through_air(&sun); }
            if atmosphere {
                sun.intensity *= self.ponlai_relight.sun_haze() * self.blue_water_environment.ponlai_exposure.exp2();
            }
            // Snow weather shifts the relit sun, so the map and the snow share it.
            sun = self.snow_shift_sun(sun);
        }
        sun
    }

    /// Whether the runtime celestial key light (`runtime_sun_radiance.w`) can be
    /// on. Settings-derived only: the sun or moon direction comes from the sun
    /// editor or the map, so this changes only when those settings do.
    pub(in crate::renderer) fn runtime_celestial_enabled(&self) -> bool {
        self.sun_lighting || (self.sun_override && self.blue_water_night())
    }

    pub(in crate::renderer) fn blue_water_night(&self) -> bool {
        // Relighting owns the celestial key, independently of the sky display.
        (self.sun_override || self.sky_backend != 0) && self.active_sun().direction[1] >= 0.0
    }

    /// The direct light used by BSP Relighting, static-sun composition, and
    /// entity-sun replacement. One celestial key light at a time. Moon intensity
    /// uses the native Blue Water intensity units, converted to the same
    /// reference scale as the sun editor (255 Q3 units = native 6.6).
    pub(in crate::renderer) fn relit_celestial(&self) -> DirectionalSun {
        let mut light = self.relit_sun();
        if self.sun_override && self.blue_water_night() {
            light.intensity = 0.0; // No lingering direct sunlight after sunset.
            if let Some(toward_moon) = self.blue_water_moon_toward() {
                light.direction = (-toward_moon).to_array();
                light.color = [0.70, 0.82, 1.0];
                light.intensity = self.blue_water_environment.effective_moon_intensity() * (255.0 / crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY);
                if self.atmosphere_lights_world() {
                    light.intensity *= crate::renderer::environment::ponlai::day_curve::moon_at_sea(f64::from(toward_moon.y));
                }
            }
        }
        // Clouds scatter the celestial key into the diffuse sky. Keep the
        // original indirect lightmap (sky fill), rather than blackening the map.
        light.intensity *= self.relight_direct_fraction();
        light
    }

    /// Moon direction is derived from the SAME position model the Moon editor
    /// displays. `Sky::light()` is not an authoritative moon source: it can
    /// report the selected solar light even after sunset.
    pub(in crate::renderer) fn blue_water_moon_toward(&self) -> Option<Vec3> {
        if !self.blue_water_night() { return None; }
        let (elevation, azimuth) = self.blue_water_moon_angles();
        if elevation <= 0.0 { return None; }
        Some(moon_vector(elevation, azimuth))
    }

    /// The Moon editor's position (degrees), without night or horizon gating.
    pub(in crate::renderer) fn blue_water_moon_angles(&self) -> (f64, f64) {
        let s = self.blue_water_environment.sanitize();
        let (elevation, azimuth) = if s.moon_custom {
            (f64::from(s.moon_elevation), f64::from(s.moon_azimuth))
        } else {
            let [yaw, pitch] = self.active_sun().q3_angles();
            crate::blue_water_environment::moon_angles(f64::from(pitch), f64::from((yaw + 90.0).rem_euclid(360.0)), f64::from(s.moon_phase))
        };
        (elevation, azimuth)
    }

    /// One existing cascade set: at night it follows the moon if moonlight is
    /// enabled and the moon is up, otherwise it keeps the sun. No extra pass.
    pub(in crate::renderer) fn blue_water_moon_shadow_direction(&self) -> Option<Vec3> {
        if !self.sun_override
            || !self.cascaded_shadows_enabled
            || self.blue_water_environment.effective_moon_intensity() <= 0.0
        { return None; }
        self.blue_water_moon_toward().map(|toward| -toward)
    }

    pub(in crate::renderer) fn shadow_celestial_direction(&self) -> Vec3 {
        self.blue_water_moon_shadow_direction().unwrap_or_else(|| {
            Vec3::from_array(self.active_sun().direction).normalize_or_zero()
        })
    }

    /// The scene's key light for the rivers (`scene_sky`).
    pub(in crate::renderer) fn river_scene_sun(&self) -> Option<crate::river_slw::SceneSun> {
        if let Some(light) = self.ponlai_relight.light().filter(|_| self.ponlai_lights_scene()) {
            return crate::river_slw::SceneSun::blue_water(light.direction.to_array(), light.color.to_array(), light.intensity * self.water_direct_fraction());
        }
        let sun = self.map_sky_sun();
        crate::river_slw::SceneSun::classic(sun.direction, sun.color, sun.intensity)
    }

    /// Sun swap for the entity lightgrid: strips the map's baked sun share out of
    /// each probe sample and lights entities with the relit one instead. None
    /// when neither relighting nor (in classic entity lighting) the legacy
    /// switch is on, or the map's sun is unknown.
    pub(in crate::renderer) fn entity_sun_relight(&self) -> Option<EntitySunRelight> {
        // Relit, light volumes too: skin, props and effects read the grid beside them.
        if !self.sun_override && !(self.entity_sun_lighting
            && self.dynamic_model_renderer.entity_ambient_lighting == EntityAmbientLightingMode::BspLightgridClassic)
        {
            return None;
        }
        let world = self.world.as_ref()?;
        let grid = world.entity_light_grid.as_ref()?;
        let map_toward_sun = grid.map_toward_sun()?;
        let sun = self.relit_celestial();
        let toward_sun = Vec3::from_array(sun.direction).normalize_or_zero() * -1.0;
        if toward_sun == Vec3::ZERO {
            return None;
        }
        // Radiance ratio, per channel. The floor keeps a near-zero map channel
        // (a strongly tinted map sun) from exploding the ratio; the probe's
        // baked share is ~0 in that channel too, so the floor costs nothing.
        let radiance = |sun: &DirectionalSun| Vec3::from_array(sun.color) * sun.intensity;
        // What the map's sun gives the probes, so that the relit one reaches models as strong as it does the map.
        let baked = match grid.sun_level() {
            Some(level) => Vec3::from_array(level),
            None => radiance(&world.sun.or_else(|| world.sun_bake.shadow_direction())?),
        };
        let floor = (baked.max_element() * 0.05).max(1e-4);
        let gain = (radiance(&sun) / baked.max(Vec3::splat(floor))).min(Vec3::splat(16.0));
        Some(EntitySunRelight {
            map_toward_sun,
            toward_sun: toward_sun.to_array(),
            gain: gain.to_array(),
        })
    }

    /// A map without a q3map_sun: find the sun in the models' light, so that relighting can take it out. The probes
    /// mostly show it themselves; else it is the one detected in the lightmaps, once it is. Once per map; the
    /// volume is rewritten in place.
    pub(in crate::renderer) fn sync_detected_entity_sun(&mut self) {
        if !self.sun_override { return; }
        let Some(world) = self.world.as_mut().filter(|world| world.unsunned_irradiance.is_some()) else { return; };
        let Some(grid) = world.entity_light_grid.as_mut() else { return; };
        let probed = grid.dominant_sun();
        let Some(sun) = probed.or_else(|| world.sun_bake.shadow_direction()) else { return; };
        let Some((mut volume, intensity)) = world.unsunned_irradiance.take() else { return; };
        grid.estimate_sun_weights(sun.direction, sun.color);
        grid.write_sun_fractions(&mut volume, intensity);
        let gpu = &world._static_light_grid;
        let size = gpu._irradiance_volume_texture.size();
        self.queue.write_texture(gpu._irradiance_volume_texture.as_image_copy(), &volume,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * size.width), rows_per_image: Some(size.height) }, size);
        let view = gpu.irradiance_volume_view.clone();
        // The graded copy holds the old fractions: `sync_entity_map_grade` makes a new one.
        if world.static_sun.weather_light.map_grade.drop_volume() {
            self.dynamic_model_renderer.set_irradiance_view(&self.device, view);
        }
        world.static_sun.weather_light.model_light.invalidate();
        let [yaw, pitch] = sun.q3_angles();
        println!("[BAKED SUN] models: the map's sun is at yaw {yaw:.0}, pitch {pitch:.0} ({}), level {:.0?}",
            if probed.is_some() { "light grid" } else { "lightmaps" }, grid.sun_level().unwrap_or_default());
    }

    /// The original probes remain immutable. Model preparation samples this
    /// one cached replacement in either relighting mode, without relighting
    /// every player's sampled probe again on every frame.
    pub(in crate::renderer) fn sync_entity_lightgrid_relight(&mut self) {
        let relight = if self.sun_override { self.entity_sun_relight() } else { None };
        let sky_gain = self.classic_model_sky_gain();
        if self.sun_bake_deferred && relight.is_some() { return; }
        if let Some(grid) = self.world.as_mut().and_then(|world| world.entity_light_grid.as_mut()) {
            grid.sync_sun_relight(relight.map(|light| (light.map_toward_sun, light.toward_sun, light.gain)));
            grid.sky_gain = sky_gain;
        }
    }
}

#[cfg(test)]
mod overcast_tests {
    use super::overcast_direct_fraction;

    #[test]
    fn overcast_attenuates_sun_without_removing_ambient_fill() {
        assert_eq!(overcast_direct_fraction(0), 1.0);
        assert!(overcast_direct_fraction(10) < 1.0);
        assert!(overcast_direct_fraction(10) > overcast_direct_fraction(20));
        assert!((overcast_direct_fraction(20) - 0.08).abs() < 1e-5);
    }
}

#[cfg(test)]
mod vanilla_sky_night_tests {
    use super::vanilla_sky_night_fraction;

    #[test]
    fn daytime_preserves_original_sky_and_twilight_is_smooth() {
        assert_eq!(vanilla_sky_night_fraction(-0.4), 0.0);
        assert_eq!(vanilla_sky_night_fraction(-0.04), 0.0);
        assert!((vanilla_sky_night_fraction(0.07) - 0.5).abs() < 1e-5);
        assert_eq!(vanilla_sky_night_fraction(0.18), 1.0);
        assert_eq!(vanilla_sky_night_fraction(0.6), 1.0);
    }
}

/// Renderer-space direction toward the moon from the Moon editor's angles.
pub(in crate::renderer) fn moon_vector(elevation: f64, azimuth: f64) -> Vec3 {
    let (e, a) = ((elevation as f32).to_radians(), (azimuth as f32).to_radians());
    Vec3::new(e.cos() * a.sin(), e.sin(), e.cos() * a.cos())
}
