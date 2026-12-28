//! r_tidewaterDiveLamp: a camera-held dive lamp while the eye is under Tidewater water.
//!
//! The lamp is held by the viewed player: their eye and aim (the local player, or the one
//! followed when spectating). In first person that is the camera itself, so the latched
//! camera is used for the lowest latency; free-fly spectating also uses the camera.
//!
//! Port of the "broad off-axis dive lamp, limited by distance" in GLSL Studies
//! `showcases/examples/example-ribbed-wreck.glsl` (`shade()`, torch term):
//! `torch = vec3(2.35,1.81,1.36) * beam * max(dot(n, L), 0)` (that warm white is the default of
//! r_tidewaterDiveLampColor), added to the surface's
//! fill light and multiplied by its albedo. Upstream places the lamp at a fixed point
//! beside its orbit camera; here it rides with the camera, offset to the side and up so
//! relief still shades. The water between the eye and the surface is the existing
//! submerged composite's job (Beer-Lambert per view distance), so lit surfaces keep
//! their red near the camera and turn blue with distance, as upstream does.
//!
//! The lamps travel in the uniform every receiver under Tidewater water already reads
//! (`TidewaterHookParams`), so world, models, corals and fish shade the same lamp per pixel
//! (tidewater/djk_shared/tw_dive_lamp.slang), outside the dynamic-light list. With dynamic lights off
//! that block holds no lamps: the underwater composite brightens the finished picture in the same
//! cones instead (`OceanGpu::tidewater_lamp_overlay`), so only a submerged camera sees them.
//! Other players near the camera carry the same lamp while their eye is under the water
//! (`other_dive_lamps`), with this client's settings.
use glam::Vec3;

/// Brightest channel of the upstream torch at strength 1; r_tidewaterDiveLampColor scales it.
const TORCH_PEAK: f32 = 2.35;
/// Lamp offset from the eye, metres: right, up. Upstream's lamp sits off the view axis.
const OFFSET_RIGHT_M: f32 = 0.3;
const OFFSET_UP_M: f32 = 0.2;
/// A directional beam (spot, never a radial light): full strength inside this share of
/// r_tidewaterDiveLampCone (the beam edge), fading to nothing at the edge.
const INNER_SHARE: f32 = 0.4;
/// Lamps per frame: the viewed player's and the nearest other players' (`DiveLampParams`).
pub(in crate::renderer) const MAX_LAMPS: usize = 4;

/// jka_render_core::Camera::forward for the same yaw/pitch convention (radians).
fn aim([yaw, pitch]: [f32; 2]) -> Vec3 {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    Vec3::new(cy * cp, sp, -sy * cp)
}

#[derive(Clone, Copy, Debug)]
pub(in crate::renderer) struct DiveLamp {
    /// Renderer space (map units).
    pub position: Vec3,
    pub direction: Vec3,
    /// r_tidewaterDiveLampColor times r_tidewaterDiveLamp.
    pub rgb: [f32; 3],
    /// r_tidewaterDiveLampRange in map units.
    pub range: f32,
    pub inner_cos: f32,
    pub outer_cos: f32,
}

impl DiveLamp {
    fn new(eye: Vec3, forward: Vec3, tidewater: &crate::ocean::TidewaterSettings) -> Option<Self> {
        // r_tidewaterFrozen: the underwater composites dim the scene by the light under the
        // slush; the lamp is below it, so it is raised by the same factor to stay as bright.
        let strength = tidewater.dive_lamp / tidewater.ice_light();
        let (range_m, cone_degrees) = (tidewater.dive_lamp_range, tidewater.dive_lamp_cone);
        let u = crate::ocean::OCEAN_UNITS_PER_METER;
        let forward = forward.try_normalize()?;
        if !(strength > 0.0 && range_m > 0.0) || !eye.is_finite() { return None; }
        let right = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(forward).normalize_or_zero();
        Some(Self {
            position: eye + (right * OFFSET_RIGHT_M + up * OFFSET_UP_M) * u,
            direction: forward,
            rgb: tidewater.dive_lamp_color.map(|c| c * TORCH_PEAK * strength),
            range: range_m * u,
            inner_cos: (cone_degrees * INNER_SHARE).to_radians().cos(),
            outer_cos: cone_degrees.to_radians().cos(),
        })
    }
}

/// The lamps for `OceanGpu::tidewater_lamps`, in map units.
pub(in crate::renderer) fn params(lamps: &[DiveLamp]) -> crate::ocean::DiveLampParams {
    let mut out: crate::ocean::DiveLampParams = bytemuck::Zeroable::zeroed();
    for (i, lamp) in lamps.iter().take(MAX_LAMPS).enumerate() {
        out.position[i] = lamp.position.extend(lamp.range).to_array();
        out.direction[i] = lamp.direction.extend(lamp.outer_cos).to_array();
        out.color[i] = [lamp.rgb[0], lamp.rgb[1], lamp.rgb[2], lamp.inner_cos];
    }
    out
}

impl super::Renderer {
    /// The lamp for this frame, or None when it is off or the eye is not under Tidewater water.
    /// Call after this frame's `refresh_water_boxes` (draw.rs runs it early whenever the
    /// ocean renders), so `camera_water_surface` is the current eye.
    pub(in crate::renderer) fn dive_lamp(&self, camera_position: Vec3, camera_forward: Vec3) -> Option<DiveLamp> {
        let tidewater = self.ocean_settings.tidewater;
        if self.ocean_settings.backend != 4 || self.camera_water_surface <= super::NO_WATER_SURFACE {
            return None;
        }
        // Set only in third person (cg_thirdPerson / spectator follow mode): hold the lamp
        // on the player's drawn head and aim it where they look. Otherwise the camera is the eye.
        let (eye, forward) = match self.dive_lamp_view {
            Some((eye, angles)) => (Vec3::from_array(eye), aim(angles)),
            _ => (camera_position, camera_forward),
        };
        DiveLamp::new(eye, forward, &tidewater)
    }

    /// The lamps of the nearest other players whose eye is under Tidewater water, nearest first.
    /// They stay lit with the camera above the water. Lamps further than the water lets the
    /// camera see, plus their own reach, are dropped. Same calling rule as `dive_lamp`.
    pub(in crate::renderer) fn other_dive_lamps(&self, camera_position: Vec3) -> Vec<DiveLamp> {
        let tidewater = self.ocean_settings.tidewater;
        if !self.ocean_enabled || self.ocean_settings.backend != 4 || tidewater.dive_lamp <= 0.0
            || self.other_player_views.is_empty() { return Vec::new(); }
        let Some(world) = self.world.as_ref() else { return Vec::new(); };
        let ready = self.ocean.as_ref().is_some_and(|gpu| gpu.tidewater_medium_ready());
        let reach = self.ocean_settings.underwater_cull_distance_for_medium(ready)
            + tidewater.dive_lamp_range * crate::ocean::OCEAN_UNITS_PER_METER;
        let mut near: Vec<_> = self.other_player_views.iter()
            .map(|&(eye, angles)| (Vec3::from_array(eye).distance(camera_position), eye, angles))
            .filter(|&(distance, eye, _)| distance <= reach
                && self.water_boxes.iter().any(|volume| volume.contains(eye, &world.ocean_masks)))
            .collect();
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(MAX_LAMPS - 1);
        near.into_iter().filter_map(|(_, eye, angles)| DiveLamp::new(Vec3::from_array(eye), aim(angles),
            &tidewater)).collect()
    }
}
