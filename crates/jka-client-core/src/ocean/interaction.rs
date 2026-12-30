//! The bodies that move promoted water, and their speed between presentation samples.
use glam::Vec3;

/// Captured once per presentation update, independently of rendered models.
#[derive(Clone, Copy, Debug)]
pub struct ActorSample {
    pub id: u16,
    pub origin: [f32; 3],
    pub head_height: f32,
    pub time_ms: i32,
    pub continuity: i32,
    /// Native/presentation velocity in render space, when available. Preserve
    /// the pre-contact sample even if movement has already stopped the fall.
    pub velocity: Option<[f32; 3]>,
    /// Standing on something: only then do feet press the grass down.
    pub grounded: bool,
    /// How much water it moves: 1 for a player, by body length for a fish.
    pub size: f32,
}

/// Collision-confirmed contact with an unpromoted BSP liquid surface.
#[derive(Clone, Copy, Debug)]
pub struct VanillaWakeContact {
    pub actor: ActorSample,
    pub plane: f32,
}

impl ActorSample {
    /// Same presentation sample as the hydraulic wake; preserve identity,
    /// timestamp, and missing velocity instead of reconstructing a brush here.
    pub fn ninja_sample(&self) -> jka_river::river_ninja::ActorSample {
        use jka_render_core::coordinates::jka_position;
        let (mins_map, maxs_map, _) = self.jka_hull();
        jka_river::river_ninja::ActorSample {
            id: self.id, kind: jka_river::river_ninja::ActorKind::Player,
            continuity: self.continuity, time_ms: self.time_ms,
            origin_map: jka_position(self.origin), mins_map, maxs_map,
            velocity_map_s: self.velocity.map(jka_position),
            grounded: self.grounded,
            river_bones: None,
        }
    }

    /// The JKA player hull around this actor (bg_public.h: mins -15,-15,-24;
    /// maxs 15,15,40, or 16 crouched) in JKA map units, with its JKA-space
    /// velocity. Shared by every system that treats players as boxes.
    pub fn jka_hull(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        use jka_render_core::coordinates::jka_position;
        let origin = jka_position(self.origin);
        // CROUCH_VIEWHEIGHT is 12, DEFAULT_VIEWHEIGHT 36 (remote records use 26).
        let top = if self.head_height < 20.0 { 16.0 } else { 40.0 };
        let half = 15.0 * self.size;
        (
            [origin[0] - half, origin[1] - half, origin[2] - 24.0],
            [origin[0] + half, origin[1] + half, origin[2] + top],
            self.velocity.map_or([0.0; 3], jka_position),
        )
    }
}

/// Reject discontinuities before deriving velocity. No speed from render FPS.
pub(super) fn movement(previous: ActorSample, current: ActorSample) -> Option<Vec3> {
    let dt = (current.time_ms - previous.time_ms) as f32 * 0.001;
    let delta = Vec3::from_array(current.origin) - Vec3::from_array(previous.origin);
    if current.continuity != previous.continuity
        || !(0.0001..=0.25).contains(&dt)
        || !delta.is_finite()
        || delta.length_squared() > 192.0 * 192.0
    {
        return None;
    }
    Some(delta / dt)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn actor(time_ms: i32, x: f32, y: f32) -> ActorSample {
        ActorSample {
            id: 1,
            origin: [x, y, 0.0],
            head_height: 26.0,
            time_ms,
            continuity: 0,
            velocity: None,
            grounded: true,
            size: 1.0,
        }
    }
    #[test]
    fn idle_and_discontinuities_do_not_inject() {
        assert_eq!(
            movement(actor(0, 0.0, 0.0), actor(20, 0.0, 0.0)),
            Some(Vec3::ZERO)
        );
        assert!(movement(actor(0, 0.0, 0.0), actor(20, 300.0, 0.0)).is_none());
        assert!(movement(actor(20, 0.0, 0.0), actor(0, 2.0, 0.0)).is_none());
        let mut reset = actor(20, 2.0, 0.0);
        reset.continuity = 8;
        assert!(movement(actor(0, 0.0, 0.0), reset).is_none());
    }
    #[test]
    fn speed_uses_presentation_time() {
        assert!(
            (movement(actor(0, 0.0, 0.0), actor(20, 5.0, 0.0)).unwrap().x - 250.0).abs() < 0.01
        );
    }
}
