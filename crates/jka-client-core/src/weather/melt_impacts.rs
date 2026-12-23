//! Weapon impacts that melt weather snow (`melt.rs`), taken from the same accepted
//! events as the weapon effects. Presentation only.
use crate::cgame_shared::PresentationEvent;
use glam::Vec3;
use std::sync::atomic::{AtomicU64, Ordering};

/// Kept this long, so that a frame the renderer skips loses none.
const HISTORY_MS: i32 = 1000;
const MAX_IMPACTS: usize = 128;
/// Hole of an explosion next to the splash radius the game gives its weapon.
const SPLASH_SHARE: f32 = 0.28;
const EF_ALT_FIRING: i32 = 1 << 10;

#[derive(Clone, Copy, Debug)]
pub struct MeltImpact {
    /// Rises over the life of the program: the melt mask takes each impact once.
    pub(super) id: u64,
    time_ms: i32,
    /// Render space, Y up.
    pub(super) position: Vec3,
    /// Radius of the hole.
    pub(super) reach: f32,
    /// Melts bit by bit; otherwise the hole is there at once, slush and water.
    pub(super) explosion: bool,
}

/// Hole of a missile's impact, and whether it explodes. Splash radii are the defines of
/// g_weapon.c; bolts without splash go by their damage there. `charge` is generic1.
fn missile(weapon: i32, alt: bool, charge: i32) -> Option<(f32, bool)> {
    let splash = |radius: f32| Some((radius * SPLASH_SHARE, true));
    let bolt = |reach: f32| Some((reach, false));
    match (weapon, alt) {
        // Bryar, old bryar: the charged shot has five levels.
        (4 | 16, true) => bolt(6.0 + 2.0 * charge.clamp(1, 5) as f32),
        (4 | 16, false) => bolt(6.0),
        // Blaster, emplaced gun, turret.
        (5 | 17 | 18, _) => bolt(8.0),
        // Disruptor.
        (6, _) => bolt(12.0),
        // Bowcaster.
        (7, _) => bolt(11.0),
        // Repeater, DEMP 2, flechette.
        (8, false) => bolt(5.0),
        (8, true) => splash(128.0),
        (9, false) => bolt(10.0),
        // Grows with the charge, up to 256.
        (9, true) => splash(128.0),
        (10, false) => bolt(5.0),
        (10, true) => splash(128.0),
        // Rocket, thermal detonator, trip mine, det pack, concussion rifle.
        (11, _) => splash(160.0),
        (12, _) => splash(128.0),
        (13, _) => splash(256.0),
        (14 | 15, _) => splash(200.0),
        _ => None,
    }
}

impl MeltImpact {
    fn new(position: [f32; 3], time_ms: i32, (reach, explosion): (f32, bool)) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let position = Vec3::from_array(crate::scene::render_position(position));
        position.is_finite().then(|| Self { id: NEXT.fetch_add(1, Ordering::Relaxed), time_ms, position, reach, explosion })
    }

    /// A weapon's impact at a map position (`testmelt`).
    pub fn at(position: [f32; 3], time_ms: i32, weapon: i32, alt: bool) -> Option<Self> {
        Self::new(position, time_ms, missile(weapon, alt, 5)?)
    }

    pub fn from_event(event: &PresentationEvent) -> Option<Self> {
        use jka_protocol::entity_event::EntityEvent as E;
        let field = |name| event.state.field_i32(name).unwrap_or(0);
        let mut position = event.position;
        let hole = match event.event {
            E::EV_MISSILE_HIT | E::EV_MISSILE_MISS | E::EV_MISSILE_MISS_METAL =>
                missile(field("weapon"), field("eFlags") & EF_ALT_FIRING != 0, field("generic1"))?,
            E::EV_DISRUPTOR_HIT => (10.0, false),
            // Weapon is set for the main fire, and 0 for the scoped shot.
            E::EV_DISRUPTOR_SNIPER_MISS => (if field("weapon") != 0 { 10.0 } else { 16.0 }, false),
            // A beam without splash, but with the effect of an explosion.
            E::EV_CONC_ALT_IMPACT => (20.0, true),
            E::EV_PLAY_EFFECT => {
                if let [Some(x), Some(y), Some(z)] = ["origin[0]", "origin[1]", "origin[2]"].map(|name| event.state.field_f32(name)) {
                    position = [x, y, z];
                }
                // effectTypes_t: trip mine, det pack, flechette, DEMP 2, then the general ones.
                match event.parm {
                    5 => missile(13, false, 0)?,
                    6 => missile(14, false, 0)?,
                    7 => missile(10, true, 0)?,
                    9 => missile(9, true, 0)?,
                    2 | 3 | 10 => missile(12, false, 0)?,
                    _ => return None,
                }
            }
            _ => return None,
        };
        Self::new(position, event.server_time, hole)
    }
}

/// Drops what every renderer frame has had time to see.
pub fn expire(impacts: &mut Vec<MeltImpact>, now: i32) {
    impacts.retain(|old| old.time_ms <= now && now.saturating_sub(old.time_ms) < HISTORY_MS);
}

pub fn push(impacts: &mut Vec<MeltImpact>, impact: MeltImpact) {
    if impacts.len() >= MAX_IMPACTS { impacts.remove(0); }
    impacts.push(impact);
}
