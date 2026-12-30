//! Sky, moon and Ponlai settings shared by menus, config and the render thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub cloud_panorama_rays: u32,
    /// r_ponlaiCloudRefreshPasses: samples per pixel of a wind-driven Ponlai recapture (12 = a still sky's).
    pub ponlai_motion_cycles: u8,
    /// Wind advection multiplier for cached panoramas.
    pub cloud_panorama_wind: f32,
    /// Not archived in the player's configuration.
    pub cloud_freeze: bool,
    pub moon_phase: f32,
    /// Moon world-light intensity in authored units, not the visible disc brightness.
    /// With moon_intensity_custom false, the phase curve selects the effective value.
    pub moon_intensity: f32,
    pub moon_intensity_custom: bool,
    pub moon_custom: bool,
    pub moon_elevation: f32,
    pub moon_azimuth: f32,
    /// Night glow of the sky (0 none, 1 full). Direct moonlight and stars are unchanged.
    pub night_sky: f32,
    /// Display-only night white balance, as normalized RGB ratios and blend strength.
    pub ponlai_night_tint: [f32; 3],
    pub ponlai_night_tint_strength: f32,
    /// Apparent size of the sun's and the moon's discs on the dome (1 upstream). Appearance only.
    pub sun_size: f32,
    /// r_ponlaiSunsetHazeAB bits: 1 the experimental low-sun haze/disc balance (sky-dome shader),
    /// 2 the low-sun exposure hold (frozen_request.rs). Approved solar fixes are always enabled.
    pub ponlai_sunset_haze_ab: u8,
    /// r_ponlaiMapGrade: the light on the map and models takes Ponlai's display grade, as it shows on
    /// an average grey surface, by this much (0 off, 1 full; renderer ponlai/map_grade.rs).
    pub ponlai_map_grade: f32,
    /// Upstream's manual exposure offset (Exposure.ts GUI `offset`), stops, added to the metered EV
    /// and to both bounds of its window. Scales the Ponlai sky (and what reads its EV), not the map.
    pub ponlai_exposure: f32,
    /// r_ponlaiSunMirage: how strongly the air near the horizon distorts the low sun's disc (0 off).
    /// Display only (bsp_display.slang `mirage_direction`): never recaptures the sky.
    pub ponlai_sun_mirage: f32,
    pub moon_size: f32,
    /// Ponlai cached sky (upstream Weather/Settings options): 0 clear, 1 fair, 2 cloudy, 3 overcast, 4 rain, 5 storm, 6 fog.
    pub ponlai_weather: u8,
    /// Indexed by PONLAI_WEATHERS.
    pub ponlai_cloud_cover: [f32; 7],
    pub ponlai_day_fog: bool,
    pub ponlai_sea_fog: bool,
    pub ponlai_tune: PonlaiTune,
}
/// Seven independent cloud profiles. Haze follows the four upstream sky blend rows. Defaults are
/// the exported look tables (sky-look.json cloudSkies/shadowDensity, haze-look.json skyScale);
/// the renderer clamps to upstream's tune ranges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PonlaiTune {
    pub density: [f32; 7],
    pub cirrus: [f32; 7],
    pub base: [f32; 7],
    pub top: [f32; 7],
    pub kind: [f32; 7],
    pub spread: [f32; 7],
    /// Legacy 45–250 km encoding, with an effective 200 km cap. Preserve existing values below the cap.
    pub far_fade: [f32; 7],
    pub horizon_cloud: [f32; 7],
    pub shadow_density: [f32; 7],
    pub haze: [f32; 4],
    pub sigma_red: [f32; 4],
    pub sigma_blue: [f32; 4],
    pub aerosol_scale: [f32; 4],
    pub aerosol_height: [f32; 4],
    pub top_scale: [f32; 4],
    pub width_scale: [f32; 4],
}
impl Default for PonlaiTune {
    fn default() -> Self {
        Self {
            density: [0.8, 0.9, 1.05, 1.6, 2.6, 3.4, 0.85],
            cirrus: [0.3, 0.3, 0.0, 0.0, 0.0, 0.0, 0.4],
            base: [4000.0, 4000.0, 1500.0, 600.0, 600.0, 600.0, 600.0],
            top: [9200.0, 9200.0, 4500.0, 3000.0, 3000.0, 3000.0, 3000.0],
            kind: [1.0, 1.0, 0.9, 0.05, 0.05, 0.05, 0.05],
            spread: [0.0, 0.0, 0.3, 0.1, 0.1, 0.1, 0.1],
            far_fade: [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            horizon_cloud: [0.25; 7],
            shadow_density: [1.0; 7],
            haze: [0.003, 0.003, 0.0021, 0.00974],
            sigma_red: [1.0, 1.0, 1.42, 1.42],
            sigma_blue: [1.0, 1.0, 0.555, 0.555],
            aerosol_scale: [1.0, 1.0, 4.6, 0.82],
            aerosol_height: [1.0, 1.0, 3.09, 3.09],
            top_scale: [1.0, 1.0, 0.79, 0.66],
            width_scale: [1.0, 1.0, 0.62, 1.21],
        }
    }
}
/// Weathers whose shadow density and haze upstream tunes (cloudy, overcast).
pub const PONLAI_DECKED: [usize; 2] = [2, 3];
/// Upstream Weather.ts endpoint coverage, matching the native weather port.
pub const PONLAI_COVERAGE: [f32; 7] = [0.0, 0.32, 0.67, 0.94, 1.0, 1.0, 0.75];
pub const PONLAI_WEATHERS: [&str; 7] = ["Clear", "Fair", "Cloudy", "Overcast", "Rain", "Storm", "Fog"];
/// Cloudy to Storm: conditions that are mostly their clouds.
pub const PONLAI_CLOUDY: std::ops::RangeInclusive<u8> = 2..=5;
/// The condition the Ponlai sky and light show: with clouds off the cloudy ones read Clear, so the
/// light always matches the sky. The selection itself is kept.
pub fn effective_ponlai_weather(weather: u8, clouds_off: bool) -> u8 {
    let weather = weather.min(6);
    if clouds_off && PONLAI_CLOUDY.contains(&weather) { 0 } else { weather }
}
impl PonlaiTune {
    pub fn draw_distance_km(&self) -> [f32; 7] { self.far_fade.map(|f| (250.0 - 205.0 * f.clamp(0.0, 1.0)).min(200.0)) }
    pub fn set_draw_distance_km(&mut self, values: [f32; 7]) {
        self.far_fade = values.map(|km| (250.0 - km.clamp(45.0, 200.0)) / 205.0);
    }
    pub fn sanitize(mut self) -> Self {
        let d = Self::default();
        for i in 0..PONLAI_WEATHERS.len() {
            let limit = |v: f32, default: f32, lo, hi| if v.is_finite() { v.clamp(lo, hi) } else { default };
            self.base[i] = limit(self.base[i], d.base[i], 300.0, 6000.0);
            self.top[i] = limit(self.top[i], d.top[i], 1500.0, 10000.0);
            self.kind[i] = limit(self.kind[i], d.kind[i], 0.0, 1.0);
            self.spread[i] = limit(self.spread[i], d.spread[i], 0.0, 1.0);
            self.density[i] = limit(self.density[i], d.density[i], 0.05, 4.0);
            self.cirrus[i] = limit(self.cirrus[i], d.cirrus[i], 0.0, 1.0);
            self.far_fade[i] = limit(self.far_fade[i], d.far_fade[i], 0.0, 1.0);
            self.horizon_cloud[i] = limit(self.horizon_cloud[i], d.horizon_cloud[i], 0.0, 1.0);
            self.shadow_density[i] = limit(self.shadow_density[i], d.shadow_density[i], 0.02, 1.0);
        }
        for i in 0..4 { if !self.haze[i].is_finite() { self.haze[i] = d.haze[i]; } }
        for i in 0..4 { if !self.sigma_red[i].is_finite() { self.sigma_red[i] = d.sigma_red[i]; } }
        for i in 0..4 { if !self.sigma_blue[i].is_finite() { self.sigma_blue[i] = d.sigma_blue[i]; } }
        for i in 0..4 { if !self.aerosol_scale[i].is_finite() { self.aerosol_scale[i] = d.aerosol_scale[i]; } }
        for i in 0..4 { if !self.aerosol_height[i].is_finite() { self.aerosol_height[i] = d.aerosol_height[i]; } }
        for i in 0..4 { if !self.top_scale[i].is_finite() { self.top_scale[i] = d.top_scale[i]; } }
        for i in 0..4 { if !self.width_scale[i].is_finite() { self.width_scale[i] = d.width_scale[i]; } }
        self
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            cloud_panorama_rays: 8192,
            ponlai_motion_cycles: 4,
            cloud_panorama_wind: 1.0,
            cloud_freeze: false,
            moon_phase: 0.5,
            moon_intensity: Self::FULL_MOON_WORLD_INTENSITY,
            moon_intensity_custom: false,
            moon_custom: false,
            moon_elevation: 35.0,
            moon_azimuth: 180.0,
            night_sky: 0.0,
            ponlai_night_tint: Self::PONLAI_NIGHT_TINT,
            ponlai_night_tint_strength: 1.0,
            sun_size: 1.0,
            ponlai_sunset_haze_ab: 0,
            ponlai_map_grade: 1.0,
            ponlai_exposure: 0.0,
            ponlai_sun_mirage: 1.0,
            moon_size: 1.0,
            ponlai_weather: 1,
            ponlai_cloud_cover: PONLAI_COVERAGE,
            ponlai_day_fog: false,
            ponlai_sea_fog: false,
            ponlai_tune: PonlaiTune::default(),
        }
    }
}
impl Settings {
    /// Default night color picker swatch: #2B313F (RGB ratios, not brightness).
    pub const PONLAI_NIGHT_TINT: [f32; 3] = [43.0 / 255.0, 49.0 / 255.0, 63.0 / 255.0];

    pub fn ponlai_night_grade(self) -> [f32; 4] {
        let [r, g, b] = self.ponlai_night_tint;
        [r, g, b, self.ponlai_night_tint_strength]
    }

    /// Full moonlight and daylight in the light units the sky and the waters share.
    pub const FULL_MOON_WORLD_INTENSITY: f32 = 0.8;
    pub const SUN_REFERENCE_INTENSITY: f32 = 6.6;

    pub fn phase_moon_intensity(self) -> f32 {
        let phase = self.moon_phase.clamp(0.0, 1.0);
        // Illuminated fraction squared: crescent < quarter < full moon.
        let illuminated = 0.5 * (1.0 - (std::f32::consts::TAU * phase).cos());
        Self::FULL_MOON_WORLD_INTENSITY * illuminated * illuminated
    }

    pub fn effective_moon_intensity(self) -> f32 {
        if self.moon_intensity_custom { self.moon_intensity.clamp(0.0, 16.0) }
        else { self.phase_moon_intensity() }
    }

    pub fn sanitize(mut self) -> Self {
        let d = Self::default();
        macro_rules! limit {
            ($f:ident,$a:expr,$b:expr) => {
                self.$f = if self.$f.is_finite() {
                    self.$f.clamp($a, $b)
                } else {
                    d.$f
                };
            };
        }
        self.cloud_panorama_rays = self.cloud_panorama_rays.min(32768) / 64 * 64;
        self.ponlai_motion_cycles = self.ponlai_motion_cycles.clamp(1, 12);
        limit!(cloud_panorama_wind, 0.0, 4.0);
        limit!(moon_phase, 0.0, 1.0);
        limit!(moon_intensity, 0.0, 16.0);
        limit!(moon_elevation, -90.0, 90.0);
        limit!(moon_azimuth, 0.0, 360.0);
        limit!(night_sky, 0.0, 1.0);
        limit!(ponlai_night_tint_strength, 0.0, 1.0);
        for (v, default) in self.ponlai_night_tint.iter_mut().zip(d.ponlai_night_tint) {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { default };
        }
        limit!(ponlai_sun_mirage, 0.0, 2.0);
        limit!(ponlai_map_grade, 0.0, 1.0);
        limit!(sun_size, 0.1, 30.0);
        limit!(moon_size, 0.1, 30.0);
        self.ponlai_weather = self.ponlai_weather.min(6);
        for (i, cover) in self.ponlai_cloud_cover.iter_mut().enumerate() {
            *cover = if cover.is_finite() && *cover >= 0.0 { cover.min(1.0) } else { PONLAI_COVERAGE[i] };
        }
        self.ponlai_tune = self.ponlai_tune.sanitize();
        self
    }
}

/// Where the moon stands (elevation, compass azimuth, degrees) by its phase: along the sun's arc, opposite the sun
/// when full, its orbit tilted off the sun's. As Blue Water's celestialModel.ts `CelestialModel.set`.
pub fn moon_angles(sun_elevation: f64, sun_azimuth: f64, phase: f64) -> (f64, f64) {
    use glam::DVec3;
    const INCLINATION: f64 = 28.0;
    let phase = phase.rem_euclid(1.0);
    let direction = |elevation: f64, azimuth: f64| {
        let (e, a) = (elevation.to_radians(), azimuth.to_radians());
        DVec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos())
    };
    let night = sun_elevation < 0.0;
    let height = sun_elevation.abs();
    let (over, under) = if night { (sun_azimuth + 180.0, sun_azimuth) } else { (sun_azimuth, sun_azimuth + 180.0) };
    let meridian = direction(height, over);
    let pole = direction(90.0 - height, under);
    let west = pole.cross(meridian).normalize();
    let on_arc = |hour: f64| (meridian * hour.cos() + west * hour.sin()).normalize();
    let sun_hour = if night { std::f64::consts::PI } else { 0.0 };
    let sun = on_arc(sun_hour);
    let moon = on_arc(sun_hour - std::f64::consts::TAU * phase);
    let (sin, cos) = INCLINATION.to_radians().sin_cos();
    let moon = (moon * cos - sun.cross(moon) * sin + sun * (sun.dot(moon) * (1.0 - cos))).normalize();
    (moon.y.clamp(-1.0, 1.0).asin().to_degrees(), moon.x.atan2(moon.z).to_degrees())
}

#[cfg(test)]
mod moon_intensity_tests {
    use super::Settings;

    #[test]
    fn automatic_moon_intensity_follows_phase() {
        let mut settings = Settings::default();
        settings.moon_phase = 0.0;
        assert!(settings.effective_moon_intensity().abs() < 1e-6);
        settings.moon_phase = 0.25;
        let quarter = settings.effective_moon_intensity();
        settings.moon_phase = 0.5;
        let full = settings.effective_moon_intensity();
        assert!(quarter > 0.0 && quarter < full);
        assert!((full - Settings::FULL_MOON_WORLD_INTENSITY).abs() < 1e-6);
        settings.moon_intensity_custom = true;
        settings.moon_intensity = 4.0;
        settings.moon_phase = 0.0;
        assert_eq!(settings.effective_moon_intensity(), 4.0);
    }
}
