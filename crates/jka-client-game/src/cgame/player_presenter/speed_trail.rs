//! TaystJK CG_Player force-speed trail (`cg_speedTrail 1`): two translucent
//! copies of the current animated Ghoul2 refEntity behind the player. Upstream
//! uses no EFX for this.

use std::sync::Arc;

use crate::cgame::PresentedEntity;
use crate::renderer::{DynamicModelAlphaMode, DynamicModelSurface};

/// `SPEED_TRAIL_DISTANCE` in cg_players.c.
const TRAIL_DISTANCE: f32 = 6.0;
/// `shaderRGBA[3]` of reframe_minus1 and reframe_minus2.
const ECHO_ALPHA: [f32; 2] = [100.0 / 255.0, 50.0 / 255.0];

pub(super) fn under_force_speed(entity: &PresentedEntity) -> bool {
    const PW_SPEED: i32 = 10; // bg_public.h powerup_t
    entity.state.field_i32("powerups").unwrap_or(0) & (1 << PW_SPEED) != 0
}

/// `centity_t::frame_minus1` / `frame_minus2`.
#[derive(Clone, Copy)]
pub(in crate::cgame) struct SpeedTrail {
    minus1: [f32; 3],
    minus2: Option<[f32; 3]>,
    /// Last echo displacements from the player, reused by a render frame that
    /// presents the same origin again (more than one frame per millisecond).
    offsets: [Option<[f32; 3]>; 2],
}

impl SpeedTrail {
    pub(super) fn new(origin: [f32; 3]) -> Self {
        Self { minus1: origin, minus2: None, offsets: [None; 2] }
    }

    /// Advances one frame and returns both echo displacements. The history only
    /// gives the direction: the spacing depends on speed, never on frame rate.
    pub(super) fn advance(&mut self, origin: [f32; 3], velocity: [f32; 3]) -> [Option<[f32; 3]>; 2] {
        // `int distVelBase` truncates.
        let distance = (TRAIL_DISTANCE * (length(velocity) * 0.004)).trunc();
        if distance < 1.0 {
            *self = Self::new(origin);
            return [None; 2];
        }
        let Some(back) = direction(self.minus1, origin) else { return self.offsets };
        let first = [0, 1, 2].map(|axis| origin[axis] + back[axis] * distance);
        let second = self.minus2.map(|minus2| {
            let back = direction(minus2, first).unwrap_or([0.0; 3]);
            [0, 1, 2].map(|axis| first[axis] + back[axis] * distance)
        });
        // CG_Player copies the already displaced minus1 into minus2.
        self.minus2 = Some(first);
        self.minus1 = origin;
        self.offsets = [Some(first), second]
            .map(|echo| echo.map(|echo| [0, 1, 2].map(|axis| echo[axis] - origin[axis])));
        self.offsets
    }
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|v| v * v).sum::<f32>().sqrt()
}

/// Unit vector from `origin` to `target`; none when they coincide.
fn direction(target: [f32; 3], origin: [f32; 3]) -> Option<[f32; 3]> {
    let diff = [0, 1, 2].map(|axis| target[axis] - origin[axis]);
    let length = length(diff);
    (length > 0.001).then(|| diff.map(|v| v / length))
}

/// RF_FORCE_ENT_ALPHA copies of everything the player's refEntity owns: body,
/// hilts, held weapon and jetpack. GPU-skinned copies share mesh and bones.
pub(super) fn echo_surfaces(
    draws: &[DynamicModelSurface],
    offsets: [Option<[f32; 3]>; 2],
) -> Vec<DynamicModelSurface> {
    let mut echoes = Vec::new();
    for (offset, alpha) in offsets.into_iter().zip(ECHO_ALPHA) {
        let Some(offset) = offset else { continue };
        let render_offset = crate::scene::render_position(offset);
        for surface in draws {
            if !surface.raster_visible || surface.fx_gpu_sprites.is_some() { continue; }
            // Move only the geometry. Keep the original lighting_origin so both
            // echoes can reuse the player's classic light sample.
            let mut echo = surface.clone();
            echo.alpha_mode = DynamicModelAlphaMode::Blend;
            echo.rt_rigid = None;
            echo.ao_glm = None;
            echo.rt_skinned_key = None;
            echo.authored_glow = false;
            if let Some(gpu) = echo.ghoul2_gpu.as_mut() {
                for axis in 0..3 { gpu.origin[axis] += offset[axis]; }
                gpu.color[3] *= alpha;
            } else {
                echo.vertices = Arc::new(echo.vertices.iter().map(|vertex| {
                    let mut vertex = *vertex;
                    for axis in 0..3 { vertex.position[axis] += render_offset[axis]; }
                    vertex.color[3] *= alpha;
                    vertex
                }).collect());
            }
            echoes.push(echo);
        }
    }
    echoes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 425 ups is int(10.2) = 10 units per echo at any frame rate.
    #[test]
    fn echo_spacing_ignores_frame_rate() {
        for fps in [60.0, 1000.0] {
            let mut trail = SpeedTrail::new([0.0; 3]);
            let mut offsets = [None; 2];
            for frame in 1..5 {
                offsets = trail.advance([425.0 / fps * frame as f32, 0.0, 0.0], [425.0, 0.0, 0.0]);
            }
            assert!((offsets[0].unwrap()[0] + 10.0).abs() < 0.01);
            assert!((offsets[1].unwrap()[0] + 20.0).abs() < 0.01);
        }
    }
}
