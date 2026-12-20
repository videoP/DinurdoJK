//! r_glowLightEstimate: per-fixture gains for shader-promoted lamps (glow,
//! additive and emissive stages). Mode 0 keeps the texture-statistics value
//! from `materials::shader_light_promotion`, which q3map2-style area scaling
//! (photons = value * area * 0.25) makes weak for a tiny bulb texture.
//!
//! No upstream reference exists for any of these; they are DinurdoJK
//! approximations for A/B testing:
//! - 1: area floor, a fixture emits at least as if it covered `AREA_FLOOR`.
//! - 2: lightgrid fit, the BSP grid's directed light in front of the fixture.
//! - 3: lightmap fit, the original lightmap luxels that see the fixture
//!   (renderer `lighting::glow_estimate`, a background job).
//!
//! Modes 2 and 3 fit `observed = background + slope * response`, where
//! `response` is the -fast q3map2 area-light falloff of a unit-intensity lamp
//! at the fixture (the bake's `lightmap_local::irradiance`), and convert the
//! slope back into the lamp's intensity. They recover whatever light the
//! mapper placed around the glow surface, usually a separate light entity.
use crate::scene::{jka_position, materials, BakedSunEncoding, DynamicLight, DynamicLightFalloff, Vec3};

/// Mode 1: smallest emitting area credited to a fixture (32 x 32 units).
pub(crate) const AREA_FLOOR: f32 = 32.0 * 32.0;
/// Modes 2 and 3 only use evidence this close to the fixture.
pub(crate) const FIT_RADIUS: f32 = 384.0;
/// A fit never raises a fixture beyond this.
pub(crate) const MAX_GAIN: f32 = 1000.0;
const MIN_SAMPLES: usize = 12;
/// A fit explaining less of the variance than this is noise, not a lamp.
const MIN_R2: f64 = 0.05;

const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// Static q3map2-style area fixture inferred from shader stages.
pub(crate) fn is_estimated_fixture(light: &DynamicLight) -> bool {
    light.shader_promotion_mask & materials::SHADER_LIGHT_ALL != 0
        && light.falloff == DynamicLightFalloff::InverseSquare
        && light.surface_lighting
        && light.emitter_normal.iter().any(|v| v.abs() > 1e-6)
}

/// Mode 1. `extra_distance` is the fixture's disc radius, sqrt(area / pi).
pub(crate) fn area_floor_gain(light: &DynamicLight) -> f32 {
    if !is_estimated_fixture(light) { return 1.0; }
    let area = std::f32::consts::PI * light.extra_distance * light.extra_distance;
    if !(area > 0.01) { return 1.0; }
    (AREA_FLOOR / area).clamp(1.0, MAX_GAIN)
}

/// Irradiance of `light` at unit intensity: renderer
/// `lightmap_local::irradiance` (q3map2 -fast area branch), without its
/// envelope cutoff. `normal` None is a lightgrid point (no receiver cosine,
/// as q3map2 LightContributionToPoint).
pub(crate) fn unit_response(light: &DynamicLight, point: Vec3, normal: Option<Vec3>) -> f32 {
    let delta = Vec3::from_array(light.position) - point;
    let distance = delta.length();
    if distance <= 1.0e-4 { return 0.0; }
    let toward = delta / distance;
    let facing = normal.map_or(1.0, |n| n.dot(toward).max(0.0));
    let emitter = Vec3::from_array(light.emitter_normal).normalize_or_zero();
    let cosine = emitter.dot(-toward);
    let emission = if light.emitter_two_sided { cosine.abs() } else { cosine.max(0.0) };
    let spread = (distance * distance + light.extra_distance * light.extra_distance).sqrt().max(16.0);
    facing * emission / (spread * spread)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FitSample {
    pub response: f32,
    /// Observed luminance in lightmap units (compiler photons / 255).
    pub observed: f32,
}

/// Ordinary least squares, then one refit without residuals beyond 2.5
/// robust sigmas (MAD). None when the evidence does not support a lamp.
pub(crate) fn fit_slope(samples: &[FitSample]) -> Option<f32> {
    fn fit(set: &[&FitSample]) -> Option<(f64, f64, f64)> {
        let n = set.len() as f64;
        if set.len() < MIN_SAMPLES { return None; }
        let mr = set.iter().map(|s| f64::from(s.response)).sum::<f64>() / n;
        let mo = set.iter().map(|s| f64::from(s.observed)).sum::<f64>() / n;
        let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
        for s in set {
            let (dr, dobs) = (f64::from(s.response) - mr, f64::from(s.observed) - mo);
            sxx += dr * dr; sxy += dr * dobs; syy += dobs * dobs;
        }
        if !(sxx > 0.0) || !(syy > 0.0) { return None; }
        let slope = sxy / sxx;
        Some((mo - slope * mr, slope, sxy * sxy / (sxx * syy)))
    }
    let all: Vec<_> = samples.iter().filter(|s| s.response.is_finite() && s.observed.is_finite()).collect();
    let (background, slope, _) = fit(&all)?;
    let residual = |s: &FitSample| (f64::from(s.observed) - background - slope * f64::from(s.response)).abs();
    let mut residuals: Vec<f64> = all.iter().map(|s| residual(s)).collect();
    residuals.sort_by(f64::total_cmp);
    let limit = 2.5 * 1.4826 * residuals[residuals.len() / 2].max(1.0e-6);
    let kept: Vec<_> = all.iter().copied().filter(|s| residual(s) <= limit).collect();
    let (_, slope, r2) = fit(&kept).or_else(|| fit(&all))?;
    (slope.is_finite() && r2 >= MIN_R2).then_some(slope.max(0.0) as f32)
}

/// The bake adds `color * intensity * response`; a white-ish unit-length
/// colour therefore contributes `luma(color) * intensity * response`.
pub(crate) fn gain_from_slope(light: &DynamicLight, slope: f32) -> Option<f32> {
    let luma = Vec3::from_array(light.color).max(Vec3::ZERO).dot(LUMA);
    if !(luma > 1.0e-6) || !(light.intensity > 0.0) { return None; }
    Some((slope / luma / light.intensity).clamp(0.0, MAX_GAIN))
}

/// Mode 2: one gain per promoted static fixture, keyed by its position bits
/// and promotion mask (several evidence parts can share a centroid). Grid
/// bytes pass through the same overbright shift and compiler-photon decode
/// as the lightmaps, so the fitted intensity is in lightmap units.
pub(crate) fn lightgrid_gains(
    grid: Option<&jka_assets::bsp::LightGrid>,
    lights: &[DynamicLight],
    encoding: Option<BakedSunEncoding>,
    map_overbright_bits: u8,
    output_overbright_bits: u8,
) -> Vec<([u32; 3], u32, f32)> {
    let Some(grid) = grid.filter(|g| g.cell_count() > 0 && g.size.iter().all(|s| s.abs() > f32::EPSILON)) else {
        return Vec::new();
    };
    let encoding = encoding.unwrap_or(BakedSunEncoding::LINEAR);
    // Directed light (lightmap units) and direction toward the light, in
    // renderer coordinates, trilinear over valid cells (OpenJK weighting).
    let sample = |point: Vec3| -> Option<(f32, Vec3)> {
        let jka = jka_position(point.to_array());
        let mut base = [0usize; 3];
        let mut frac = [0.0f32; 3];
        for axis in 0..3 {
            let g = (jka[axis] - grid.origin[axis]) / grid.size[axis];
            let floor = g.floor();
            if floor < 0.0 || floor as usize + 1 >= grid.bounds[axis] { return None; }
            base[axis] = floor as usize;
            frac[axis] = g - floor;
        }
        let (bx, by) = (grid.bounds[0], grid.bounds[1]);
        let (mut luma, mut direction, mut total) = (0.0f32, Vec3::ZERO, 0.0f32);
        for corner in 0..8usize {
            let mut weight = 1.0;
            let mut cell = [0usize; 3];
            for axis in 0..3 {
                let up = corner & (1 << axis) != 0;
                weight *= if up { frac[axis] } else { 1.0 - frac[axis] };
                cell[axis] = base[axis] + usize::from(up);
            }
            let Some(s) = grid.sample_for_cell(cell[0] + bx * (cell[1] + by * cell[2])) else { continue; };
            if s.styles[0] == 255 { continue; }
            let bytes = super::overbright_rgb(s.direct_light[0], map_overbright_bits, output_overbright_bits);
            luma += weight * encoding.compiled_photons(bytes).dot(LUMA) / 255.0;
            direction += weight * Vec3::from_array(super::lighting::decode_lightgrid_direction(s.lat_long));
            total += weight;
        }
        (total > 0.25).then(|| (luma / total, direction.normalize_or_zero()))
    };
    let mut out = Vec::new();
    let (mut fitted, mut considered) = (0usize, 0usize);
    for light in lights.iter().filter(|l| is_estimated_fixture(l)) {
        considered += 1;
        let p = Vec3::from_array(light.position);
        let n = Vec3::from_array(light.emitter_normal).normalize_or_zero();
        let (t1, t2) = n.any_orthonormal_pair();
        let mut samples = Vec::new();
        for distance in [16.0f32, 32.0, 48.0, 64.0, 96.0, 128.0, 160.0, 192.0, 256.0, 320.0] {
            for (u, v) in [(0.0f32, 0.0f32), (48.0, 0.0), (-48.0, 0.0), (0.0, 48.0), (0.0, -48.0)] {
                let point = p + n * distance + t1 * u + t2 * v;
                if point.distance(p) > FIT_RADIUS { continue; }
                let response = unit_response(light, point, None);
                if response <= 0.0 { continue; }
                let Some((luma, direction)) = sample(point) else { continue; };
                // q3map2 TraceGrid puts a light's d-weighted share in
                // `directed` along the cell's dominant direction.
                let alignment = direction.dot((p - point).normalize_or_zero()).max(0.0);
                samples.push(FitSample { response, observed: luma * alignment });
            }
        }
        if let Some(gain) = fit_slope(&samples).and_then(|slope| gain_from_slope(light, slope)) {
            fitted += 1;
            out.push((light.position.map(f32::to_bits), light.shader_promotion_mask, gain));
        }
    }
    if considered != 0 {
        devprintln!(1, "[GLOW ESTIMATE] lightgrid fit: {fitted} of {considered} promoted fixtures");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> DynamicLight {
        DynamicLight {
            position: [0.0, 0.0, 0.0], color: [1.0 / 3f32.sqrt(); 3], radius: 64.0, intensity: 2.0,
            shadow_power: 1.0, falloff: DynamicLightFalloff::InverseSquare, surface_lighting: true,
            emitter_normal: [0.0, -1.0, 0.0], emitter_two_sided: false, angle_attenuation: true,
            angle_scale: 0.0, extra_distance: 4.0, shader_promotion_mask: materials::SHADER_LIGHT_GLOW,
        }
    }

    #[test]
    fn fit_recovers_a_lamp_over_a_constant_background() {
        let light = fixture();
        let luma = Vec3::from_array(light.color).dot(LUMA);
        let samples: Vec<_> = (1..40).map(|i| {
            let point = Vec3::new((i % 5) as f32 * 20.0, -(i as f32) * 8.0, 0.0);
            let response = unit_response(&light, point, None);
            FitSample { response, observed: 0.2 + 30.0 * luma * response }
        }).collect();
        let gain = fit_slope(&samples).and_then(|s| gain_from_slope(&light, s)).unwrap();
        assert!((gain - 15.0).abs() < 0.01, "{gain}");
    }

    #[test]
    fn area_floor_only_raises_small_promoted_fixtures() {
        let mut light = fixture();
        assert!((area_floor_gain(&light) - AREA_FLOOR / (std::f32::consts::PI * 16.0)).abs() < 1e-3);
        light.extra_distance = 64.0;
        assert_eq!(area_floor_gain(&light), 1.0);
        light.extra_distance = 4.0;
        light.shader_promotion_mask = 0;
        assert_eq!(area_floor_gain(&light), 1.0);
    }
}
