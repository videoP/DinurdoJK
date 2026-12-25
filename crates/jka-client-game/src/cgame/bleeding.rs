//! The single `cg_blood` decision: which server hits open a bleeding wound.
//!
//! Spray, skin wounds, and corpse leaks all follow [`HitBlood`], so a target
//! that cannot bleed is excluded from every one of them.
use jka_assets::vehicle::VehicleDefinitions;
use jka_movement::ENTITY_WORLD;
use jka_protocol::{entity_event::EntityEvent, gamestate::EntityState};

use super::{entity_vec3, ClientGameState, PresentationEvent};
use super::{CLASS_VEHICLE, ET_NPC, ET_PLAYER};

const WP_BRYAR_PISTOL: i32 = 4;
const WP_DEMP2: i32 = 9;
const WP_TURRET: i32 = 18;

/// Farthest a disruptor impact may lie from its victim's box: hitscan hits
/// land where the server's lag compensation had the victim.
const DISRUPTOR_VICTIM_RANGE: f32 = 128.0;

/// teams.h classes for which w_saber.c sends no flesh flag ("don't make
/// 'blood' sparks for droids"), plus CLASS_GALAKMECH.
const DROID_CLASSES: [i32; 14] = [
    1,  // CLASS_ATST
    11, // CLASS_GONK
    16, // CLASS_INTERROGATOR
    23, // CLASS_MARK1
    24, // CLASS_MARK2
    25, // CLASS_GALAKMECH
    29, // CLASS_MOUSE
    32, // CLASS_PROBE
    33, // CLASS_PROTOCOL
    34, // CLASS_R2D2
    35, // CLASS_R5D2
    39, // CLASS_REMOTE
    41, // CLASS_SEEKER
    42, // CLASS_SENTRY
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FleshWound {
    pub victim: Option<u16>,
    pub origin: [f32; 3],
    pub dir: [f32; 3],
    pub count: i32,
}

/// What one entity event means for blood.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HitBlood {
    /// The event's target is a droid or a mechanical vehicle.
    pub bloodless: bool,
    /// A confirmed bleeding hit. Punches, kicks, falls and Force damage only
    /// send EV_PAIN, which never opens a wound.
    pub wound: Option<FleshWound>,
}

/// Droids and walker/speeder/fighter vehicles. Players, organic NPCs,
/// VH_ANIMAL and unknown vehicles bleed.
pub fn is_bloodless(
    game: &ClientGameState,
    vehicles: Option<&VehicleDefinitions>,
    entity: &EntityState,
) -> bool {
    if entity.field_i32("eType") != Some(ET_NPC) {
        return false;
    }
    let class = entity.field_i32("NPC_class").unwrap_or(0);
    if class != CLASS_VEHICLE {
        return DROID_CLASSES.contains(&class);
    }
    let Some(model) = entity.field_i32("modelindex").and_then(|index| game.model_qpath(index)) else {
        return false;
    };
    let Some(name) = model.strip_prefix('$').and_then(|name| name.split('*').next()) else {
        return false;
    };
    vehicles.and_then(|definitions| definitions.get(name))
        .and_then(|definition| definition.vehicle_type.as_deref())
        .is_some_and(|kind| {
            ["VH_WALKER", "VH_SPEEDER", "VH_FIGHTER"].iter()
                .any(|mechanical| kind.eq_ignore_ascii_case(mechanical))
        })
}

/// `otherEntityNum`: the victim of saber, missile and body-mark events.
fn event_victim(event: &PresentationEvent) -> Option<u16> {
    event.state.field_i32("otherEntityNum")
        .filter(|number| (0..ENTITY_WORLD).contains(number))
        .map(|number| number as u16)
}

/// Whether the entity an event names as its target cannot bleed.
pub fn is_bloodless_target(
    event: &PresentationEvent,
    game: &ClientGameState,
    vehicles: Option<&VehicleDefinitions>,
) -> bool {
    event_victim(event).is_some_and(|number| is_bloodless_entity(game, vehicles, number))
}

pub fn is_bloodless_entity(
    game: &ClientGameState,
    vehicles: Option<&VehicleDefinitions>,
    number: u16,
) -> bool {
    game.entities.get(usize::from(number))
        .filter(|cent| cent.current_valid)
        .and_then(|cent| cent.current_state.as_ref())
        .is_some_and(|state| is_bloodless(game, vehicles, state))
}

/// EV_DISRUPTOR_HIT says only that a client was hit, not which one.
fn disruptor_victim(game: &ClientGameState, point: [f32; 3]) -> Option<u16> {
    let others = game.entities.iter()
        .filter(|cent| cent.current_valid)
        .filter_map(|cent| cent.current_state.as_ref())
        .filter(|state| matches!(state.field_i32("eType"), Some(ET_PLAYER | ET_NPC)))
        .filter_map(|state| {
            let solid = state.field_i32("solid").unwrap_or(0);
            Some((state.number, entity_vec3(state, "pos.trBase")?, solid))
        });
    // The followed player is only in the playerstate.
    let own = game.current_snapshot().and_then(|snapshot| {
        let ps = &snapshot.player_state;
        let number = u16::try_from(ps.field_i32("clientNum")?).ok()?;
        let axis = |name| ps.field_f32(name);
        Some((number, [axis("origin[0]")?, axis("origin[1]")?, axis("origin[2]")?], 0))
    });
    others.chain(own)
        .map(|(number, origin, solid)| {
            let offset: [f32; 3] = std::array::from_fn(|i| point[i] - origin[i]);
            (number, box_distance_squared(offset, solid), offset.iter().map(|v| v * v).sum::<f32>())
        })
        .filter(|&(_, outside, _)| outside <= DISRUPTOR_VICTIM_RANGE.powi(2))
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)))
        .map(|(number, ..)| number)
}

/// Squared distance from `offset` (relative to the entity) to its packed
/// `entityState_t.solid` box, or to a player hull when it has none.
fn box_distance_squared(offset: [f32; 3], solid: i32) -> f32 {
    let (radius, down, up) = if solid == 0 { (15.0, 24.0, 40.0) } else {
        ((solid & 255) as f32, ((solid >> 8) & 255) as f32, ((solid >> 16) & 255) as f32 - 32.0)
    };
    let outside = [
        (offset[0].abs() - radius).max(0.0),
        (offset[1].abs() - radius).max(0.0),
        (offset[2] - up).max(-down - offset[2]).max(0.0),
    ];
    outside.iter().map(|v| v * v).sum()
}

pub fn prepare_hit_blood(
    event: &PresentationEvent,
    game: &ClientGameState,
    vehicles: Option<&VehicleDefinitions>,
) -> HitBlood {
    let state = &event.state;
    let weapon = state.field_i32("weapon").unwrap_or(0);
    let impact = |victim| FleshWound {
        victim, origin: event.position, dir: jka_movement::byte_to_dir(event.parm), count: 1,
    };
    let (bloodless, wound) = match event.event {
        EntityEvent::EV_PAIN => (is_bloodless(game, vehicles, state), None),
        // eventParm 0 is a non-flesh target. 3 and 2 are light hits; 1 and the
        // severed-wrist 16 are heavy ones.
        EntityEvent::EV_SABER_HIT => (
            is_bloodless_target(event, game, vehicles),
            (event.parm != 0).then(|| FleshWound {
                victim: event_victim(event),
                origin: super::weapon_fx::saber_event_origin(event),
                dir: super::weapon_fx::saber_event_direction(event),
                count: if matches!(event.parm, 2 | 3) { 1 } else { 3 },
            }),
        ),
        // Real projectiles only: jaPRO also reports its lightning gun and
        // shocklance as event-only EV_MISSILE_HITs. DEMP2 is an ion weapon.
        EntityEvent::EV_MISSILE_HIT => (
            is_bloodless_target(event, game, vehicles),
            (!event.event_only_entity && weapon != WP_DEMP2
                && (WP_BRYAR_PISTOL..=WP_TURRET).contains(&weapon))
                .then(|| impact(event_victim(event))),
        ),
        // Here weapon 1 is the "hit a client" flag, not the stun baton.
        EntityEvent::EV_DISRUPTOR_HIT if weapon == 1 => {
            let victim = disruptor_victim(game, event.position);
            (
                victim.is_some_and(|number| is_bloodless_entity(game, vehicles, number)),
                Some(impact(victim)),
            )
        }
        // Splash and projectile body marks: a skin wound, but no bleeding.
        EntityEvent::EV_GHOUL2_MARK | EntityEvent::EV_MISSILE_MISS => {
            (is_bloodless_target(event, game, vehicles), None)
        }
        _ => return HitBlood::default(),
    };
    HitBlood { bloodless, wound: wound.filter(|_| !bloodless) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jka_protocol::gamestate::ENTITY_FIELDS;

    fn state(number: u16, fields: &[(&str, u32)]) -> EntityState {
        let mut state = EntityState { number, fields: [0; ENTITY_FIELDS.len()] };
        for (name, value) in fields {
            let index = ENTITY_FIELDS.iter().position(|(field, _)| field == name).unwrap();
            state.fields[index] = *value;
        }
        state
    }

    fn event(kind: EntityEvent, parm: i32, event_only: bool, fields: &[(&str, u32)]) -> PresentationEvent {
        PresentationEvent {
            receive_sequence: 1, predicted_fire_command_time: None,
            source_entity_num: 200, entity_num: 200, event: kind, raw_event: kind.as_i32(), parm,
            position: [100.0, 0.0, 0.0], event_only_entity: event_only, server_time: 1_000,
            state: state(200, fields),
        }
    }

    fn game_with(npcs: &[(u16, i32, f32)]) -> ClientGameState {
        let mut game = ClientGameState::new();
        for &(number, class, x) in npcs {
            let cent = game.entity_mut(number).unwrap();
            cent.current_state = Some(state(number, &[
                ("eType", ET_NPC as u32), ("NPC_class", class as u32), ("pos.trBase[0]", x.to_bits()),
            ]));
            cent.current_valid = true;
        }
        game
    }

    const STORMTROOPER: i32 = 44;
    const R2D2: i32 = 34;

    #[test]
    fn droids_never_bleed_from_shots_or_thrown_sabers() {
        let game = game_with(&[(50, STORMTROOPER, 0.0), (51, R2D2, 0.0)]);
        for (victim, bleeds) in [(50, true), (51, false)] {
            let shot = event(EntityEvent::EV_MISSILE_HIT, 0, false, &[("weapon", 5), ("otherEntityNum", victim)]);
            let saber = event(EntityEvent::EV_SABER_HIT, 1, true, &[("otherEntityNum", victim)]);
            for hit in [shot, saber] {
                let blood = prepare_hit_blood(&hit, &game, None);
                assert_eq!(blood.wound.map(|wound| wound.victim), bleeds.then_some(Some(victim as u16)));
                assert_eq!(blood.bloodless, !bleeds);
            }
        }
    }

    #[test]
    fn disruptor_hit_uses_the_nearest_client() {
        let hit = event(EntityEvent::EV_DISRUPTOR_HIT, 0, true, &[("weapon", 1)]);
        let near_droid = game_with(&[(50, STORMTROOPER, 300.0), (51, R2D2, 110.0)]);
        assert_eq!(prepare_hit_blood(&hit, &near_droid, None).wound, None);
        let near_trooper = game_with(&[(50, STORMTROOPER, 110.0), (51, R2D2, 300.0)]);
        assert_eq!(prepare_hit_blood(&hit, &near_trooper, None).wound.unwrap().victim, Some(50));
        // Nobody close: trust the server's client flag.
        assert_eq!(prepare_hit_blood(&hit, &game_with(&[]), None).wound.unwrap().victim, None);
    }

    #[test]
    fn stun_demp2_and_pain_open_no_wound() {
        let game = game_with(&[(50, STORMTROOPER, 0.0)]);
        for hit in [
            event(EntityEvent::EV_MISSILE_HIT, 0, true, &[("weapon", 1)]),
            event(EntityEvent::EV_MISSILE_HIT, 0, false, &[("weapon", WP_DEMP2 as u32), ("otherEntityNum", 50)]),
            event(EntityEvent::EV_PAIN, 10, false, &[("eType", ET_PLAYER as u32)]),
            event(EntityEvent::EV_FALL, 40, false, &[]),
        ] {
            assert_eq!(prepare_hit_blood(&hit, &game, None).wound, None, "{:?}", hit.event);
        }
    }
}
