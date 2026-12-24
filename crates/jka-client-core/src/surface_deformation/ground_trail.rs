//! The marks bodies leave in the Fluid Ninja snow and sand ground: a faint trail under the
//! middle of the body and the places where the feet come down. Only bodies that
//! stand on something leave any. Water wakes (`cg_waterwake`) are a separate system.

use jka_ninja::{SnowContact, SNOW_MAX_CONTACTS};
use jka_river::river_ninja::{timeline_epoch, ActorKind, ActorSample};

const CM_PER_UNIT: f32 = 2.54;
// Sizes of a player, whose hull is 30 units wide; other bodies scale with their hull.
const PLAYER_HALF_WIDTH: f32 = 15.0;
const MARK_RADIUS: f32 = 6.0;
const STRIDE: f32 = 48.0;
const FOOT_LATERAL_OFFSET: f32 = 5.5;
/// An ankle this far above the bottom of the hull or lower is a foot on the ground: it stands
/// at 4 to 5 units in the stock animations and swings at 8 to 20.
const PLANTED_ANKLE: f32 = 5.5;
/// The trail between footfalls: lighter and narrower than a footfall.
const FAINT_RADIUS: f32 = 0.5;
const FAINT_PUSH: f32 = 0.6;
const MIN_MOVING_SPEED: f32 = 8.0;
const TELEPORT_DISTANCE: f32 = 192.0;

/// A body on the ground, as of the last step the sim took.
#[derive(Clone, Copy)]
struct Walker {
    id: u16,
    continuity: i32,
    time_ms: i32,
    position: [f32; 3],
    velocity: [f32; 3],
    since_step: f32,
    /// Side of the next step, 1 = left; for bodies without a skeleton.
    side: f32,
    /// Where the left and right foot stand.
    feet: [Option<[f32; 3]>; 2],
}

#[derive(Default)]
pub(super) struct GroundTrails {
    walkers: Vec<Walker>,
    next: Vec<Walker>,
    contacts: Vec<SnowContact>,
    epoch: u64,
}

impl GroundTrails {
    pub fn clear(&mut self) {
        self.walkers.clear();
        self.next.clear();
        self.contacts.clear();
    }

    pub fn contacts(&self) -> &[SnowContact] { &self.contacts }

    /// The marks since the last `commit` of the bodies between the heights `low` and `high`.
    /// A body in the air is forgotten, so that landing does not draw a line from the take-off.
    pub fn build(&mut self, actors: &[ActorSample], [low, high]: [f32; 2]) {
        let epoch = timeline_epoch();
        if self.epoch != epoch { self.clear(); self.epoch = epoch; }
        self.contacts.clear();
        self.next.clear();
        for actor in actors {
            let finite = actor.origin_map.iter().chain(&actor.mins_map).chain(&actor.maxs_map).all(|v| v.is_finite());
            if actor.kind != ActorKind::Player || !actor.grounded || !finite
                || actor.maxs_map[2] < low || actor.mins_map[2] > high
                || self.next.iter().any(|walker| walker.id == actor.id) { continue; }
            let last = self.walkers.iter().find(|walker| walker.id == actor.id
                && walker.continuity == actor.continuity && walker.time_ms <= actor.time_ms
                && (walker.position[0] - actor.origin_map[0]).hypot(walker.position[1] - actor.origin_map[1]) <= TELEPORT_DISTANCE);
            let walker = mark(actor, last, &mut self.contacts);
            self.next.push(walker);
        }
        self.contacts.truncate(SNOW_MAX_CONTACTS);
    }

    /// The sim took the marks.
    pub fn commit(&mut self) {
        std::mem::swap(&mut self.walkers, &mut self.next);
        self.contacts.clear();
    }
}

fn mark(actor: &ActorSample, last: Option<&Walker>, out: &mut Vec<SnowContact>) -> Walker {
    let position = actor.origin_map;
    let previous = last.map_or(position, |last| last.position);
    let step = [position[0] - previous[0], position[1] - previous[1]];
    let moved = step[0].hypot(step[1]);
    let seconds = last.map_or(0.0, |last| (actor.time_ms - last.time_ms) as f32 * 0.001);
    let velocity = actor.velocity_map_s.filter(|v| v.iter().all(|x| x.is_finite())).unwrap_or_else(|| {
        if seconds > 0.0 { std::array::from_fn(|i| (position[i] - previous[i]) / seconds) } else { [0.0; 3] }
    });
    let mut walker = Walker {
        id: actor.id, continuity: actor.continuity, time_ms: actor.time_ms, position, velocity,
        since_step: last.map_or(0.0, |last| last.since_step),
        side: last.map_or(1.0, |last| last.side),
        feet: [None; 2],
    };
    let Some(last) = last else { return walker };
    let scale = 0.5 * (actor.maxs_map[0] - actor.mins_map[0]) / PLAYER_HALF_WIDTH;
    let moving = velocity[0].hypot(velocity[1]) >= MIN_MOVING_SPEED && moved > 0.001;
    let cm = |p: [f32; 3]| p.map(|v| v * CM_PER_UNIT);
    let mut push = |at: [f32; 3], from: [f32; 3], size: f32, strength: f32| if moving {
        out.push(SnowContact {
            position_cm: cm(at),
            previous_cm: cm(from),
            velocity_cm_s: cm(velocity.map(|v| v * strength)),
            previous_velocity_cm_s: cm(last.velocity.map(|v| v * strength)),
            radius_cm: MARK_RADIUS * scale * size * CM_PER_UNIT,
        });
    };
    push(position, previous, FAINT_RADIUS, FAINT_PUSH);
    let ankles = actor.river_bones.map(|bones| [bones[0], bones[1]])
        .filter(|ankles| ankles.iter().any(Option::is_some));
    if let Some(ankles) = ankles {
        for (i, ankle) in ankles.into_iter().enumerate() {
            let Some(p) = ankle.map(|bone| bone.position_map).filter(|p| p.iter().all(|v| v.is_finite())) else { continue };
            if p[2] - actor.mins_map[2] > PLANTED_ANKLE * scale { continue; }
            // The mark goes with the foot: at a run the stock animations slide a standing foot
            // some 30 units forward, and a mark left where it landed shows behind it.
            push(p, last.feet[i].unwrap_or(p), 1.0, 1.0);
            walker.feet[i] = Some(p);
        }
    } else if moving {
        // No feet to follow: a step to each side in turn, at the pace of a run.
        walker.since_step += moved;
        if walker.since_step >= STRIDE * scale {
            walker.since_step %= STRIDE * scale;
            let offset = FOOT_LATERAL_OFFSET * scale * walker.side / moved;
            let at = [position[0] - step[1] * offset, position[1] + step[0] * offset, position[2]];
            push(at, at, 1.0, 1.0);
            walker.side = -walker.side;
        }
    }
    walker
}

#[cfg(test)]
mod tests {
    use super::*;
    use jka_river::river_ninja::{RiverBone, RIVER_BONE_COUNT};

    fn runner(time_ms: i32, x: f32, grounded: bool) -> ActorSample {
        ActorSample {
            id: 3, kind: ActorKind::Player, continuity: 0, time_ms, origin_map: [x, 0.0, 24.0],
            mins_map: [x - 15.0, -15.0, 0.0], maxs_map: [x + 15.0, 15.0, 64.0],
            velocity_map_s: Some([250.0, 0.0, 0.0]), grounded, river_bones: None,
        }
    }

    fn step(trails: &mut GroundTrails, actor: ActorSample) -> Vec<SnowContact> {
        trails.build(&[actor], [-100.0, 100.0]);
        let contacts = trails.contacts().to_vec();
        trails.commit();
        contacts
    }

    #[test]
    fn only_a_body_on_the_ground_leaves_a_centred_trail() {
        let mut trails = GroundTrails::default();
        assert!(step(&mut trails, runner(0, 0.0, true)).is_empty());
        let marks = step(&mut trails, runner(16, 4.0, true));
        assert_eq!(marks.len(), 1);
        assert_eq!((marks[0].position_cm[0], marks[0].position_cm[1]), (4.0 * CM_PER_UNIT, 0.0));
        assert_eq!(marks[0].previous_cm[0], 0.0);
        assert!(step(&mut trails, runner(32, 8.0, false)).is_empty());
        assert!(step(&mut trails, runner(48, 12.0, true)).is_empty(), "no line from the take-off");
        assert_eq!(step(&mut trails, runner(64, 16.0, true)).len(), 1);
    }

    #[test]
    fn a_mark_is_under_the_foot_while_it_stands() {
        let feet = |x: f32, right: f32| {
            let mut bones = [None; RIVER_BONE_COUNT];
            bones[0] = Some(RiverBone { position_map: [x, 5.0, 4.5], parent_distance_map: 1.0 });
            bones[1] = Some(RiverBone { position_map: [x, -5.0, right], parent_distance_map: 1.0 });
            Some(bones)
        };
        let mut trails = GroundTrails::default();
        step(&mut trails, runner(0, 0.0, true));
        let first = step(&mut trails, ActorSample { river_bones: feet(4.0, 12.0), ..runner(16, 4.0, true) });
        assert_eq!(first.len(), 2, "the faint trail and the left foot; the right is in the air");
        let second = step(&mut trails, ActorSample { river_bones: feet(8.0, 12.0), ..runner(32, 8.0, true) });
        assert_eq!(second[1].position_cm[0], 8.0 * CM_PER_UNIT);
        assert_eq!(second[1].previous_cm, first[1].position_cm);
        let both = step(&mut trails, ActorSample { river_bones: feet(12.0, 4.5), ..runner(48, 12.0, true) });
        assert_eq!(both.len(), 3, "the faint trail and two feet");
    }
}
