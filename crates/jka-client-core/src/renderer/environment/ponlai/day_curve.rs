//! The sky's brightness by the sun's height: one fixed curve for the dome, the sea, the relit map and the models.
//! Nothing is metered. The engine's own auto exposure and tone curve work on the result like on any other light.
//!
//! Ported from Blue Water's sky (`naval-sky` src/model.rs: `TWILIGHT`, `twilight_lift`, `sky_grade::GAIN`,
//! `sea_level_light`), whose unit is the engine's: the sun above the air is `SUN_REFERENCE_INTENSITY`.
use super::radiometry::Extinction;

/// Ponlai's sun above the air in its own radiance units (11 / 16, Radiometry.ts `SCENE_RADIANCE_SCALE`).
const PONLAI_SUN: f64 = 11.0 / 16.0;
/// Ponlai's radiance to the engine's units.
pub const TO_ENGINE: f64 = crate::blue_water_environment::Settings::SUN_REFERENCE_INTENSITY as f64 / PONLAI_SUN;
/// `sky_grade::GAIN`.
const GAIN: f64 = 1.4;
/// `TWILIGHT`: (sun elevation in degrees, gain), interpolated in log. From the horizon down it is half of Blue Water's
/// lift: Ponlai's sky stands about a stop brighter against its sun, and with the whole lift its zenith was no darker at
/// sunrise than ten minutes later.
const TWILIGHT: [(f64, f64); 7] = [(3.0, 1.0), (0.0, 1.75), (-2.0, 4.2), (-4.0, 10.1), (-6.0, 39.2), (-8.0, 145.5), (-10.0, 336.0)];
/// `sun_grade::FLOOR` and `TINT`: the setting sun on the world never falls under this share of the zenith's sun.
const SUN_FLOOR: f64 = 0.12;
const SUN_TINT: [f64; 3] = [1.0, 0.95, 0.85];
/// `moon_grade::RISEN`: the height (degrees) at which the rising moon lights the world in full.
const MOON_RISEN: f64 = 6.0;
/// What a closed deck or fog leaves of the sky's display level. Not ported: chosen by eye, so that a noon deck is grey.
pub const CLOSED_SKY: f64 = 0.3;
/// Stops that full rain takes off that. Upstream's rain deck keeps its whole sky light where the overcast one is
/// dimmed about 30 times, so without this it is the brightest sky of all. Also by eye.
pub const RAIN_STOPS: f64 = 3.0;
/// The EV Ponlai's night was shown at (full moon, midnight). Its moon and stars are physical, about 2^17 under
/// the day, so they carry their own fixed display level, as Blue Water's do, instead of raising the whole sky's.
const NIGHT_EV: f64 = 19.76;

/// The sun's height (degrees) whose authored sky light and grade hold at every hour: upstream's noon.
pub const REFERENCE_ELEVATION: f64 = 50.0;

fn luma(c: [f64; 3]) -> f64 { 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2] }

fn twilight_lift(elevation: f64) -> f64 {
    if elevation >= TWILIGHT[0].0 { return TWILIGHT[0].1; }
    for pair in TWILIGHT.windows(2) {
        let ((e1, g1), (e0, g0)) = (pair[0], pair[1]);
        if elevation >= e0 { return (g0.ln() + (g1.ln() - g0.ln()) * (elevation - e0) / (e1 - e0)).exp(); }
    }
    TWILIGHT[TWILIGHT.len() - 1].1
}

/// Stops from Ponlai's radiance to the engine's scene light, for a sun `elevation` degrees up.
pub fn sky_ev(elevation: f64) -> f64 { (TO_ENGINE * GAIN * twilight_lift(elevation)).log2() }

/// What the moon's and the stars' radiance is multiplied by so that `sky_ev` shows it as at night, whatever
/// the sun's height.
pub fn night_lift(elevation: f64) -> f64 { (NIGHT_EV - sky_ev(elevation)).exp2() }

/// The share of the sun's light above the air that reaches the ground, for a light whose brightest channel is 1
/// and whose hue is `color` (`sea_level_light`'s level; the caller fades it at the horizon).
pub fn sun_at_sea(toward_sun_y: f64, color: [f64; 3]) -> f32 {
    // The air's luminance by sqrt(height of the sun): asked for several times a frame.
    const STEPS: usize = 256;
    static AIR: std::sync::LazyLock<[f64; STEPS + 1]> = std::sync::LazyLock::new(|| {
        let air = Extinction::from(super::Medium::default());
        std::array::from_fn(|i| luma(air.transmittance_at((i as f64 / STEPS as f64).powi(2), 0.002)))
    });
    let at = toward_sun_y.clamp(0.5_f64.to_radians().sin(), 1.0).sqrt() * STEPS as f64;
    let i = (at as usize).min(STEPS - 1);
    let through = AIR[i] + (AIR[i + 1] - AIR[i]) * (at - i as f64);
    let physical = through / luma(color).max(1e-6);
    let floor = SUN_FLOOR * AIR[STEPS] / luma(SUN_TINT);
    physical.max(floor).min(1.0) as f32
}

/// The share of the moon's light that reaches the ground, by its height (`sea_level_light`'s moon).
pub fn moon_at_sea(toward_moon_y: f64) -> f32 {
    let t = (toward_moon_y.clamp(-1.0, 1.0).asin().to_degrees() / MOON_RISEN).clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twilight_follows_its_table() {
        assert_eq!(twilight_lift(10.0), 1.0);
        assert!((twilight_lift(0.0) - 1.75).abs() < 1e-12);
        assert!((twilight_lift(-6.0) - 39.2).abs() < 1e-9);
        assert_eq!(twilight_lift(-40.0), 336.0);
        assert!((twilight_lift(-1.0) - (1.75f64 * 4.2).sqrt()).abs() < 1e-9);
    }

    #[test]
    fn night_shows_at_one_level() {
        for e in [-30.0, -8.0, -3.0, 0.0] { assert!((night_lift(e).log2() + sky_ev(e) - NIGHT_EV).abs() < 1e-9); }
    }

    #[test]
    fn the_sun_only_gets_brighter_as_it_rises() {
        let levels = [0.5, 2.0, 5.0, 10.0, 25.0, 50.0].map(|e: f64| sun_at_sea(e.to_radians().sin(), [1.0; 3]));
        assert!(levels.windows(2).all(|w| w[0] <= w[1]) && levels[0] > 0.05 && levels[5] > 0.6, "{levels:?}");
    }
}
