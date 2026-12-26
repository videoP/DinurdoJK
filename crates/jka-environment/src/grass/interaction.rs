//! Shared grass contact history, adapted from Tesseract grass.cpp's bounded
//! impulse list (player owner refresh, released footprints, merge, expiry).
//! Coordinates are render-space JKA units, Y up. Presentation only.
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::sync::Arc;
use crate::ocean::interaction::ActorSample;

pub(super) const MAX_EVENTS: usize = 64;
const PLAYER_RADIUS: f32 = 8.0 * super::TESSERACT_UNIT;
const PLAYER_STEP: f32 = 2.0 * super::TESSERACT_UNIT;
const PLAYER_STRENGTH: f32 = 3.0;
const PLAYER_DISTANCE: f32 = 256.0 * super::TESSERACT_UNIT;
const IMPACT_DISTANCE: f32 = 512.0 * super::TESSERACT_UNIT;
const AFTERWIND_MS: i32 = 1500;
pub const IMPACT_HISTORY_MS: i32 = 3500;
const PLAYER_LIFETIME_MS: i32 = 600;

#[derive(Clone, Copy, Debug)]
pub struct GrassImpact {
    pub time_ms: i32,
    position: Vec3,
    direction: Vec3,
    radius: f32,
    strength: f32,
    explosion: bool,
    /// Sets grass on fire (`r_grassBurning`).
    ignites: bool,
}

impl GrassImpact {
    pub(super) fn position(&self) -> Vec3 { self.position }
    pub(super) fn radius(&self) -> f32 { self.radius }
    pub(super) fn strength(&self) -> f32 { self.strength }
    pub(super) fn ignites(&self) -> bool { self.ignites }
    fn primary_ms(&self) -> i32 { if self.explosion { 2000 } else { 850 } }
    fn lifetime_ms(&self) -> i32 { self.primary_ms() + AFTERWIND_MS }
    fn remaining(&self, now: i32) -> f32 {
        self.strength * (1.0 - now.saturating_sub(self.time_ms).max(0) as f32 / self.lifetime_ms() as f32).max(0.0)
    }
    /// A rocket's explosion at a map position (`testburn`).
    pub fn explosion_at(position: [f32; 3], time_ms: i32) -> Self {
        Self {
            time_ms, position: Vec3::from_array(crate::scene::render_position(position)), direction: Vec3::ZERO,
            radius: 120.0, strength: 1.0, explosion: true, ignites: true,
        }
    }
    pub fn from_event(event: &crate::cgame_shared::PresentationEvent) -> Option<Self> {
        use jka_protocol::entity_event::EntityEvent as E;
        // The same accepted event route used by the weapon FX and water wakes.
        let missile = matches!(event.event, E::EV_MISSILE_HIT | E::EV_MISSILE_MISS | E::EV_MISSILE_MISS_METAL);
        let weapon = event.state.field_i32("weapon").unwrap_or(0);
        let alt = event.state.field_i32("eFlags").unwrap_or(0) & (1 << 10) != 0;
        let explosion = if missile {
            matches!(weapon, 11 | 12 | 13 | 14 | 15) || alt && matches!(weapon, 8 | 10)
        } else {
            matches!(event.event, E::EV_CONC_ALT_IMPACT)
                || event.event == E::EV_PLAY_EFFECT && matches!(event.parm, 2 | 3 | 5 | 6 | 7 | 9 | 10)
        };
        if !missile && !explosion { return None; }
        // Fire starters (user decision): rocket, thermal detonator, trip mine, det pack and
        // the flechette's alternate fire. The last three explode through EV_PLAY_EFFECT.
        let ignites = if missile {
            matches!(weapon, 11..=14) || alt && weapon == 10
        } else {
            event.event == E::EV_PLAY_EFFECT && matches!(event.parm, 5..=7)
        };
        let position = if event.event == E::EV_PLAY_EFFECT {
            match [event.state.field_f32("origin[0]"), event.state.field_f32("origin[1]"), event.state.field_f32("origin[2]")] {
                [Some(x), Some(y), Some(z)] => [x,y,z], _ => event.position,
            }
        } else { event.position };
        let position = Vec3::from_array(crate::scene::render_position(position));
        if !position.is_finite() { return None; }
        let direction = if missile {
            Vec3::from_array(crate::scene::render_position(jka_movement::byte_to_dir(event.parm)))
        } else { Vec3::ZERO };
        Some(Self { time_ms: event.server_time, position, direction,
            radius: if explosion { 120.0 } else { 28.0 },
            strength: if explosion { 1.0 } else { 0.65 }, explosion, ignites })
    }
}

pub fn push_impact(events: &mut Vec<GrassImpact>, impact: GrassImpact) {
    // Merge nearby repeated hits (Tesseract's bullet merge, plus dedupe of
    // JKA's overlapping explosion FX/event notifications).
    if let Some(old) = events.iter_mut().find(|old| old.explosion == impact.explosion
        && (i64::from(impact.time_ms) - i64::from(old.time_ms)).abs() <= if impact.explosion { 100 } else { 250 }
        && old.position.distance_squared(impact.position) <= if impact.explosion { 12.0_f32.powi(2) } else { (16.0 * super::TESSERACT_UNIT).max(impact.radius*0.5).powi(2) }) {
        old.position = (old.position + impact.position) * 0.5;
        old.direction = (old.direction + impact.direction).normalize_or_zero();
        old.time_ms = old.time_ms.max(impact.time_ms);
        old.radius = old.radius.max(impact.radius);
        old.strength = old.strength.max(impact.strength);
        old.ignites |= impact.ignites;
        return;
    }
    if events.len() >= MAX_EVENTS {
        let now = impact.time_ms;
        if let Some((i, weak)) = events.iter().enumerate().min_by(|(_,a),(_,b)| a.remaining(now).total_cmp(&b.remaining(now))) {
            if weak.remaining(now) >= impact.strength { return; }
            events.swap_remove(i);
        }
    }
    events.push(impact);
}

#[derive(Clone, Copy)]
struct Contact {
    owner: Option<u16>, continuity: i32, position: Vec3, direction: Vec3, started: i32, refreshed: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct GrassInteractionGpu {
    // mode (0 blades, 1 tufts), count, alpha cutoff, burn field active
    pub info: [f32; 4],
    pub positions: [[f32; 4]; MAX_EVENTS],
    // xz direction, release age seconds (player), strength
    pub directions: [[f32; 4]; MAX_EVENTS],
    // Upstream ABI: type (0 bullet, 1 blast, 2 contact), age, behavior, lifetime
    pub params: [[f32; 4]; MAX_EVENTS],
    pub cells: [[u32; 4]; 512],
    pub burn_params: [f32; 4],
}

#[derive(Clone, Copy)]
struct Candidate { position: Vec3, radius: f32, direction: Vec3, age: f32, strength: f32, kind: f32, life: f32, speed: f32, release: f32, score: f32 }

#[derive(Default)]
pub(super) struct InteractionState {
    candidates: Vec<Candidate>,
    contacts: Vec<Contact>,
    impacts: Arc<Vec<GrassImpact>>,
    actors: Arc<Vec<ActorSample>>,
    last_time: Option<i32>,
}
impl InteractionState {
    pub(super) fn impacts(&self) -> &[GrassImpact] { &self.impacts }
    pub(super) fn set_sources(&mut self, actors: Arc<Vec<ActorSample>>, impacts: Arc<Vec<GrassImpact>>) {
        self.actors = actors;
        self.impacts = impacts;
    }
    pub(super) fn clear(&mut self) { *self = Self::default(); }
    pub(super) fn frame(&mut self, now: Option<i32>, camera: Vec3, local: Option<Vec3>, tuft: bool, cutoff: f32) -> GrassInteractionGpu {
        let mut gpu = GrassInteractionGpu::zeroed();
        gpu.info = [if tuft { 1.0 } else { 0.0 }, 0.0, cutoff, 0.0];
        let Some(now) = now else {
            self.contacts.clear(); self.last_time = None;
            if let Some(p) = local.filter(|p| p.is_finite()) {
                let p = p - Vec3::Y * 24.0;
                gpu.positions[0] = [p.x, p.y, p.z, PLAYER_RADIUS];
                gpu.directions[0] = [0.0, 0.0, 0.0, PLAYER_STRENGTH];
                gpu.params[0] = [2.0, 0.6, 0.0, 0.6];
                gpu.info[1] = 1.0;
                gpu.index_cells();
            }
            return gpu;
        };
        if self.last_time.is_some_and(|prev| now < prev || now.saturating_sub(prev) > 2000) { self.contacts.clear(); }
        self.last_time = Some(now);
        self.contacts.retain(|c| now.saturating_sub(c.refreshed) < PLAYER_LIFETIME_MS && now >= c.refreshed);
        for actor in self.actors.iter() {
            let position = Vec3::from_array(actor.origin) - Vec3::Y * 24.0;
            if !position.is_finite() || camera.distance_squared(position) > PLAYER_DISTANCE.powi(2) { continue; }
            // Do not refresh a contact with the same stale snapshot after a seek.
            if now.saturating_sub(actor.time_ms) > 250 || actor.time_ms > now.saturating_add(100) { continue; }
            let velocity = Vec3::from_array(actor.velocity.unwrap_or([0.0; 3]));
            let direction = Vec3::new(velocity.x,0.0,velocity.z).normalize_or_zero();
            // Leaving the ground stops new footprints. The vertical tolerance in
            // the shader additionally rejects roots far below the feet.
            if velocity.y.abs() > 100.0 { continue; }
            if let Some(index) = self.contacts.iter().position(|c| c.owner == Some(actor.id)) {
                let c = &mut self.contacts[index];
                if c.continuity != actor.continuity || c.position.distance_squared(position) > 128.0_f32.powi(2) {
                    *c = Contact { owner: Some(actor.id), continuity: actor.continuity, position, direction, started: now, refreshed: now };
                    continue;
                }
                if c.position.distance_squared(position) < PLAYER_STEP * PLAYER_STEP {
                    c.refreshed = now;
                    if direction.length_squared() > 0.0 { c.direction = direction; }
                    continue;
                }
                c.owner = None; // leave a fading footprint; create a new active one
            }
            if self.contacts.len() >= MAX_EVENTS {
                if let Some((i,_)) = self.contacts.iter().enumerate().min_by_key(|(_,c)| (c.owner.is_some(),c.refreshed)) { self.contacts.swap_remove(i); }
            }
            self.contacts.push(Contact { owner: Some(actor.id), continuity: actor.continuity, position, direction, started: now, refreshed: now });
        }
        // Match upstream's shared remaining-strength priority, rather than
        // starving player contacts whenever the weapon queue is full.
        let candidates = &mut self.candidates;
        candidates.clear();
        for impact in self.impacts.iter() {
            let age = now.saturating_sub(impact.time_ms) as f32 * 0.001;
            let life = impact.lifetime_ms() as f32 * 0.001;
            let limit = if impact.explosion { IMPACT_DISTANCE } else { PLAYER_DISTANCE };
            if age < 0.0 || age >= life || camera.distance(impact.position) - impact.radius > limit { continue; }
            let score = impact.remaining(now);
            if score <= 0.01 { continue; }
            candidates.push(Candidate { position: impact.position, radius: impact.radius, direction: impact.direction,
                age, strength: impact.strength, kind: if impact.explosion { 1.0 } else { 0.0 }, life,
                speed: if impact.explosion { 420.0 / super::TESSERACT_UNIT } else { 0.0 },
                release: 0.0, score });
        }
        for contact in self.contacts.iter() {
            let release = now.saturating_sub(contact.refreshed) as f32 * 0.001;
            let age = now.saturating_sub(contact.started) as f32 * 0.001;
            let score = PLAYER_STRENGTH * (1.0-release/0.6).max(0.0);
            if score <= 0.01 || camera.distance_squared(contact.position) > PLAYER_DISTANCE.powi(2) { continue; }
            candidates.push(Candidate { position: contact.position, radius: PLAYER_RADIUS, direction: contact.direction,
                age, strength: PLAYER_STRENGTH, kind: 2.0, life: 0.6, speed: 0.0, release, score });
        }
        // Timed multiplayer/demo snapshots intentionally have no fallback to
        // camera/player_position: an empty actor set can mean a spectator or corpse.
        candidates.sort_unstable_by(|a,b| b.score.total_cmp(&a.score));
        let n = candidates.len().min(MAX_EVENTS);
        for (i,c) in candidates.iter().take(n).enumerate() {
            gpu.positions[i] = [c.position.x,c.position.y,c.position.z,c.radius];
            gpu.directions[i] = [c.direction.x,c.direction.z,c.release,c.strength];
            gpu.params[i] = [c.kind,c.age,c.speed,c.life];
        }
        gpu.info[1] = n as f32;
        gpu.index_cells();
        gpu
    }
}

impl GrassInteractionGpu {
    // Each impulse touches at most four 256-unit cells (radius <= 120).
    // A 512-entry table keeps the worst-case load below 50 percent.
    fn index_cells(&mut self) {
        for i in 0..self.info[1] as usize {
            let [x, _, z, r] = self.positions[i];
            for cx in (((x-r)/256.0).floor() as i32)..=(((x+r)/256.0).floor() as i32) {
                for cz in (((z-r)/256.0).floor() as i32)..=(((z+r)/256.0).floor() as i32) {
                    let (x,z) = (cx as u32, cz as u32);
                    let mut slot = ((x.wrapping_mul(0x9e3779b1) ^ z.wrapping_mul(0x85ebca6b)) & 511) as usize;
                    for _ in 0..512 {
                        let c = &mut self.cells[slot];
                        if (c[2] | c[3]) == 0 || (c[0] == x && c[1] == z) {
                            c[0] = x; c[1] = z;
                            c[2 + i/32] |= 1u32 << (i%32);
                            break;
                        }
                        slot = (slot+1)&511;
                    }
                }
            }
        }
    }
}
