//! CG_PlayerSplash from TaystJK / OpenJK, with optional low-cost enhanced
//! animation. This is ONLY for collision-backed vanilla liquid, never the
//! Godot-promoted water, which owns its own wake/deformation renderer.
use std::{collections::HashMap, sync::Arc};
use jka_movement::{CollisionWorld, TraceQuery, TraceWorld, ENTITY_NONE};
use crate::{fx::system::FxDraw, ocean::{appearance::PromotedOcean, authoring::AuthoredOcean}};
use crate::ocean::interaction::{ActorSample, VanillaWakeContact};

// surfaceflags.h: JKA CONTENTS_LAVA / WATER / SLIME.
const WATER: i32 = 0x0000_0004;
// CONTENTS_FOG (0x8) is not a liquid; slime is 0x20000.
const LIQUID: i32 = 0x0000_0002 | WATER | 0x0002_0000;
const SOLID: i32 = 0x1;
const SAMPLE_MS: i32 = 50; // max 20 collision polls / second / player
const HALF_QUAD: f32 = 32.0; // exact stock wake quad size

#[derive(Clone, Copy, Default)]
struct Contact {
    checked_at: i32,
    origin: [f32; 3],
    surface_z: Option<f32>,
}

#[derive(Default)]
pub(in crate::app) struct WaterWakeTracker {
    contacts: HashMap<u16, Contact>,
    normal_contacts: Arc<Vec<VanillaWakeContact>>,
    mode: u8,
}

impl WaterWakeTracker {
    pub fn clear(&mut self) {
        self.contacts.clear();
        Arc::make_mut(&mut self.normal_contacts).clear();
    }

    pub fn normal_contacts(&self) -> Arc<Vec<VanillaWakeContact>> {
        Arc::clone(&self.normal_contacts)
    }

    pub fn append_draws(
        &mut self,
        mode: u8,
        time_ms: i32,
        actors: &[ActorSample],
        mut collision: Option<&mut CollisionWorld>,
        promoted: &[PromotedOcean],
        authored: &[AuthoredOcean],
        output: &mut Vec<FxDraw>,
    ) {
        if mode != self.mode { self.clear(); self.mode = mode; }
        Arc::make_mut(&mut self.normal_contacts).clear();
        if mode == 0 { return; }
        // The stock water wake quad is not a lava/acid splash. Thick fluids
        // own their surface wakes and use their own authored EFX on entry.
        let mask = WATER;
        let Some(world) = collision.as_deref_mut() else { return; };
        for actor in actors.iter().take(64) {
            // Simulation actors have render-space coordinates; liquid traces
            // and wake vertices must use original JKA XYZ coordinates.
            let position = crate::scene::jka_position(actor.origin);
            if !position.iter().all(|v| v.is_finite()) { continue; }
            let contact = self.contacts.entry(actor.id).or_insert_with(|| Contact { checked_at: time_ms.saturating_sub(SAMPLE_MS), ..Default::default() });
            let dx = position[0] - contact.origin[0];
            let dy = position[1] - contact.origin[1];
            if time_ms < contact.checked_at || time_ms - contact.checked_at >= SAMPLE_MS
                || dx*dx + dy*dy > 48.0*48.0 || (position[2] - contact.origin[2]).abs() > 8.0
            {
                contact.checked_at = time_ms;
                contact.origin = position;
                contact.surface_z = if mode == 2 {
                    normal_wake_water_surface(world, position, actor.head_height)
                } else {
                    liquid_surface(world, position, mask)
                };
            }
            let Some(z) = contact.surface_z else { continue; };
            // Strictly exclude all promoted/authored water from the legacy FX
            // path; any wave displacements stay owned by the Godot renderer.
            let at_surface = [actor.origin[0], z, actor.origin[2]];
            if promoted.iter().any(|pool| {
                let surface = pool.surface;
                at_surface[0] >= surface.minimum[0] && at_surface[0] <= surface.maximum[0]
                    && at_surface[2] >= surface.minimum[1] && at_surface[2] <= surface.maximum[1]
                    && (z - surface.plane_height).abs() <= 64.0
            }) || authored.iter().any(|body| body.contains_render_point(at_surface)) {
                continue;
            }
            if mode == 2 {
                Arc::make_mut(&mut self.normal_contacts).push(VanillaWakeContact { actor: *actor, plane: z });
                continue; // no FX quad or wake material in Enhanced
            }
            let velocity = actor.velocity.map(crate::scene::jka_position).unwrap_or([0.0;3]);
            let speed = velocity[0].hypot(velocity[1]);
            // Legacy uses the formerly Enhanced animated wake quad.
            let (side, backward, heading) = {
                let normalized_speed = (speed / 320.0).clamp(0.0, 1.0);
                let oscillation = (time_ms as f32 * 0.0035 + f32::from(actor.id)).sin();
                let heading = if speed > 3.0 {
                    [velocity[0]/speed, velocity[1]/speed]
                } else { [0.0, 1.0] };
                (HALF_QUAD * actor.size * (1.0 + 0.08 * oscillation),
                    HALF_QUAD * actor.size * (1.0 + 0.52 * normalized_speed + 0.07 * oscillation),
                    heading)
            };
            let across = [heading[1], -heading[0]];
            let corners = [[-1.0,-1.0],[-1.0,1.0],[1.0,1.0],[1.0,-1.0]];
            let positions = corners.map(|[x,y]| {
                // Motion stretches the texture backward, like a narrow wake.
                let trail = -0.18 * (speed/320.0).clamp(0.0, 1.0)*backward;
                [position[0] + across[0]*x*side + heading[0]*(y*backward+trail),
                 position[1] + across[1]*x*side + heading[1]*(y*backward+trail), z]
            });
            // Keep the authored texture's 0..1 UVs in Legacy mode. Rotating UVs
            // would introduce repeat seams in stock/custom JKA wake assets.
            let uvs = [[0.0,0.0],[0.0,1.0],[1.0,1.0],[1.0,0.0]];
            output.push(FxDraw::Quad {
                positions, uvs, rgba: [255;4], shader: "wake".into(),
            });
        }
        // Prevent stale cache entries from following recycled player ids.
        self.contacts.retain(|_, state| time_ms >= state.checked_at
            && time_ms - state.checked_at < 1000);
    }
}

/// The normal atlas needs the actual surface height rather than the epsilon-shifted
/// trace endpoint used for the legacy quad. Accept shallow wading and swimmers
/// immediately below the surface; don't emit wakes in deep water.
fn normal_wake_water_surface(world: &mut impl TraceWorld, origin: [f32;3], head_height: f32) -> Option<f32> {
    let point = |z| [origin[0], origin[1], origin[2] + z];
    let mut wet = None;
    for offset in [-24.0, -20.0, -12.0, 0.0] {
        let p = point(offset);
        let contents = world.point_contents(p, ENTITY_NONE);
        if contents & WATER != 0 && contents & SOLID == 0 {
            wet = Some(p);
            break;
        }
    }
    let wet = wet?;
    let head = head_height.clamp(0.0, 32.0);
    // The eye can be submerged while the body is still close enough to make
    // a surface wake. A fog brush must never veto a water trace.
    let mut dry = None;
    for offset in [head + 4.0, head + 20.0, 64.0] {
        let p = point(offset);
        let contents = world.point_contents(p, ENTITY_NONE);
        if contents & (SOLID | LIQUID) == 0 {
            dry = Some(p);
            break;
        }
        if contents & SOLID != 0 { break; }
    }
    let hit = world.trace(TraceQuery {
        start: dry?, end: wet, mins: [0.0;3], maxs: [0.0;3],
        pass_entity: ENTITY_NONE, mask: WATER,
    });
    if hit.fraction >= 1.0 || hit.start_solid != 0 || hit.all_solid != 0 { return None; }
    // Collision planes are in JKA coordinates (Z up); CM offsets hit.end
    // by SURFACE_CLIP_EPSILON. Use the plane equation when available.
    let z = if hit.normal[2] > 0.99 && hit.distance.is_finite() {
        (hit.distance - hit.normal[0] * origin[0] - hit.normal[1] * origin[1]) / hit.normal[2]
    } else { hit.end[2] };
    z.is_finite().then_some(z)
}

fn liquid_surface(world: &mut impl TraceWorld, origin: [f32;3], mask: i32) -> Option<f32> {
    let foot = [origin[0], origin[1], origin[2] - 24.0];
    if world.point_contents(foot, ENTITY_NONE) & mask == 0 { return None; }
    let head = [origin[0], origin[1], origin[2] + 32.0];
    if world.point_contents(head, ENTITY_NONE) & (SOLID | LIQUID) != 0 { return None; }
    let hit = world.trace(TraceQuery {
        start: head, end: foot, mins: [0.0;3], maxs: [0.0;3],
        pass_entity: ENTITY_NONE, mask,
    });
    (hit.fraction < 1.0 && hit.end[2].is_finite()).then_some(hit.end[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use jka_movement::TraceResult;
    struct Water;
    impl TraceWorld for Water {
        fn point_contents(&mut self, at: [f32;3], _: i32) -> i32 { if at[2] < 0.0 { LIQUID } else { 0 } }
        fn trace(&mut self, query: TraceQuery) -> TraceResult {
            TraceResult { fraction: (query.start[2]/(query.start[2]-query.end[2])).clamp(0.0,1.0),
                end: [query.start[0],query.start[1],0.0], ..TraceResult::clear(query.end) }
        }
    }
    struct FoggyWater;
    impl TraceWorld for FoggyWater {
        fn point_contents(&mut self, at: [f32;3], _: i32) -> i32 {
            0x8 | if at[2] < -8.0 { SOLID } else if at[2] < 0.0 { WATER } else { 0 }
        }
        fn trace(&mut self, query: TraceQuery) -> TraceResult {
            TraceResult { fraction: 0.5, end: [query.start[0],query.start[1],0.125],
                normal: [0.0,0.0,1.0], distance: 0.0, ..TraceResult::clear(query.end) }
        }
    }
    #[test]
    fn normal_wake_finds_shallow_water_inside_fog_and_exact_plane() {
        // Feet are in the floor, but the next sample is in shallow water.
        assert_eq!(normal_wake_water_surface(&mut FoggyWater, [0.0,0.0,14.0], 26.0), Some(0.0));
        assert_eq!(normal_wake_water_surface(&mut FoggyWater, [0.0,0.0,40.0], 26.0), None);
    }
    #[test]
    fn wake_requires_wading_not_full_submersion() {
        assert_eq!(liquid_surface(&mut Water, [0.0,0.0,12.0], LIQUID), Some(0.0));
        assert_eq!(liquid_surface(&mut Water, [0.0,0.0,40.0], LIQUID), None);
        assert_eq!(liquid_surface(&mut Water, [0.0,0.0,-40.0], LIQUID), None);
    }
}
