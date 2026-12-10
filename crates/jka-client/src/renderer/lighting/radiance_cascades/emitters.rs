//! Engine adapter for finite luminous geometry in the RC interval tracer.
//! Explicit radiance units; the legacy attenuation radius is NOT a geometry radius.
use bytemuck::{Pod, Zeroable};
use crate::renderer::TransientLight;

/// Bounded linear scan in the initial implementation. Large particle scenes
/// need an acceleration structure or tiled culling before raising this limit.
pub(in crate::renderer) const MAX_EMITTERS: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(in crate::renderer) struct Emitter {
    pub(super) start_radius: [f32; 4],
    pub(super) end_pad: [f32; 4],
    pub(super) radiance: [f32; 4],
    /// xyz = quad half-axis, w = half height; zero for capsule or point.
    pub(super) quad: [f32; 4],
}
impl Emitter {
    /// Capsule surface with constant outward Lambertian emitted radiance in
    /// linear HDR units; coincident endpoints represent a sphere.
    pub(in crate::renderer) fn new(start: [f32;3], end: [f32;3], radius: f32,
        radiance: [f32;3]) -> Option<Self> {
        if !start.iter().chain(end.iter()).chain(radiance.iter()).all(|x| x.is_finite())
            || !radius.is_finite() || radius <= 0.0 || radiance.iter().any(|&x| x < 0.0)
            || radiance.iter().all(|&x| x == 0.0) { return None; }
        let length = (glam::Vec3::from_array(end) - glam::Vec3::from_array(start)).length();
        let area = 2.0 * std::f32::consts::PI * radius * (length + 2.0 * radius);
        if !area.is_finite() || area <= 0.0 { return None; }
        Some(Self { start_radius:[start[0],start[1],start[2],radius],
            end_pad:[end[0],end[1],end[2],0.0],
            radiance:[radiance[0],radiance[1],radiance[2],0.0], quad:[0.0;4] })
    }
}

/// Artistic conversion from legacy transient light RGB/intensity into emitted
/// radiance, not a physical equivalence to Q3 falloff. Caller supplies calibrated
/// radiance per unit intensity and physical fallback radii in renderer units.
#[derive(Clone, Copy)]
pub(in crate::renderer) struct TransientCalibration {
    pub saber_radius: f32,
    pub point_radius: f32,
    pub radiance_gain: f32,
}

#[derive(Default)]
pub(in crate::renderer) struct EmitterList {
    pub emitters: Vec<Emitter>,
    pub skipped: usize,
}
impl EmitterList {
    /// Input is the existing renderer-space transient list, BEFORE its legacy
    /// light-count truncation. Preserve per-blade color and clipped endpoints
    /// when the FX presenter supplied them; no combined phantom sphere for a
    /// multiblade saber whose endpoint metadata is unavailable. Spot lights
    /// need an angular emission model and are intentionally not converted.
    pub(in crate::renderer) fn from_transients(lights: &[TransientLight], cfg: TransientCalibration) -> Result<Self, &'static str> {
        if ![cfg.saber_radius,cfg.point_radius,cfg.radiance_gain].iter().all(|x| x.is_finite() && *x > 0.0) {
            return Err("RC invalid transient emitter calibration");
        }
        let mut result = Self::default();
        let mut push = |emitter: Option<Emitter>| {
            match emitter {
                Some(e) if result.emitters.len() < MAX_EMITTERS => result.emitters.push(e),
                _ => result.skipped += 1,
            }
        };
        // Reserve the bounded budget for sabers before other transient lights.
        for saber_pass in [true,false] {
            for light in lights {
                let saber = light.kind == crate::fx::system::FxLightKind::Saber;
                if saber != saber_pass { continue; }
                if light.spot.is_some() || !light.intensity.is_finite() || light.intensity <= 0.0 {
                    push(None); continue;
                }
                let radius = if light.source_radius.is_finite() && light.source_radius > 0.0 {
                    light.source_radius
                } else if saber { cfg.saber_radius } else { cfg.point_radius };
                let gain = cfg.radiance_gain * light.intensity;
                if let Some(blades) = light.blade_segments.as_deref().filter(|v| !v.is_empty()) {
                    for blade in blades {
                        let [a,b] = blade.endpoints;
                        // Surface area already accounts for clipped length. Do not
                        // apply legacy aggregate weights to per-area radiance.
                        if blade.weight <= 0.0 || (glam::Vec3::from_array(b)-glam::Vec3::from_array(a)).length_squared() < 0.25 {
                            push(None); continue;
                        }
                        push(Emitter::new(a,b,radius,blade.rgb.map(|c| c*gain)));
                    }
                } else if let Some([a,b]) = light.segment {
                    if saber && (glam::Vec3::from_array(b)-glam::Vec3::from_array(a)).length_squared() < 0.25 {
                        push(None); continue;
                    }
                    push(Emitter::new(a,b,radius,light.color.map(|c| c*gain)));
                } else if !saber {
                    push(Emitter::new(light.position,light.position,radius,light.color.map(|c| c*gain)));
                } else { push(None); }
            }
        }
        Ok(result)
    }
}
